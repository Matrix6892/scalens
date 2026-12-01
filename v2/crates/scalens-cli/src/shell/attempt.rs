use super::{
    Result,
    args::Args,
    disk, inbox,
    memory::{self, Ledger},
    packet,
};
use scalens_core::domain::{
    attempt::{self, AttemptOutcome, AttemptRecord, FinishEvidence, Start},
    ledger::Event,
    types::{AttemptId, Millis},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const INTENT: &str = ".finish.json.pending";

fn path(dir: &Path, id: &str) -> Result<PathBuf> {
    let id: AttemptId = id.parse()?;
    let path = dir.join(format!("{id}.json"));
    disk::reject_symlinks(&path)?;
    Ok(path)
}

fn load(dir: &Path, id: &str) -> Result<AttemptRecord> {
    let record: AttemptRecord = serde_json::from_slice(&fs::read(path(dir, id)?)?)?;
    if record.attempt_id.as_str() != id {
        return Err("attempt journal version or attempt_id mismatch".into());
    }
    Ok(record)
}

fn now() -> Result<Millis> {
    Ok(Millis(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis().try_into()?))
}

fn start(dir: &Path, args: &Args) -> Result<AttemptRecord> {
    let (packet, _) = packet::load(args.get("packet")?)?;
    let path = path(dir, &packet.packet().attempt_id)?;
    if path.try_exists()? {
        return Err("attempt already exists; refuse duplicate launch; use attempt recover or a new attempt_id".into());
    }
    let record = attempt::start(
        packet,
        Start {
            project: args.get("project")?.into(),
            task_class: args.opt("task-class").map(str::to_owned),
            worktree: args.opt("worktree").map(str::to_owned),
            started_unix_ms: now()?,
        },
    )?;
    disk::replace(&path, &serde_json::to_vec(&record)?)?;
    Ok(record)
}

fn status(dir: &Path, args: &Args) -> Result<Value> {
    if let Some(id) = args.opt("attempt-id") {
        return Ok(serde_json::to_value(load(dir, id)?)?);
    }
    let mut records = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(id) = entry.file_name().to_str().and_then(|name| name.strip_suffix(".json")) {
            records.push(load(dir, id)?);
        }
    }
    records.sort_by(|a, b| a.attempt_id.cmp(&b.attempt_id));
    Ok(json!({"attempts":records}))
}

fn finalize(dir: &Path, ledger: Ledger, intent: &(AttemptRecord, Event, usize)) -> Result<()> {
    let (record, event, offset) = intent;
    let path = path(dir, &record.attempt_id)?;
    let existing = path.try_exists()?.then(|| load(dir, &record.attempt_id)).transpose()?;
    record.check_pending_intent(event, existing.as_ref())?;
    inbox::check_ledger_event(disk::parent(dir), event)?;
    match ledger.rows.get(*offset) {
        None if ledger.rows.len() == *offset => ledger.append(event)?,
        Some(existing) if existing == event => fs::File::open(disk::parent(dir))?.sync_all()?,
        _ => return Err("pending finish conflicts with ledger".into()),
    }
    if existing.as_ref() != Some(record) {
        disk::replace(&path, &serde_json::to_vec(record)?)?;
    }
    fs::remove_file(dir.join(INTENT))?;
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

// Called with the state lock held. The ledger row index makes replay idempotent.
pub fn replay(state: &Path) -> Result<()> {
    let dir = state.join("attempts");
    let intent = dir.join(INTENT);
    disk::reject_symlinks(&intent)?;
    if intent.try_exists()? {
        let _lock = disk::lock(&dir)?;
        finalize(&dir, Ledger::load(state)?, &serde_json::from_slice(&fs::read(intent)?)?)?;
    }
    Ok(())
}

fn build_finish_event(args: &Args, record: &AttemptRecord, outcome: AttemptOutcome) -> Result<Event> {
    if let Some(file) = args.opt("telemetry-event") {
        if memory::TELEMETRY.split_whitespace().any(|key| args.opt(key).is_some()) {
            return Err("supply --telemetry-event or individual telemetry flags, not both".into());
        }
        let event = serde_json::from_slice(&fs::read(file)?)?;
        record.check_event(&event, outcome)?;
        return Ok(event);
    }
    let mut fields = json!({
        "project":record.project, "model":record.model, "effort":record.effort, "role":record.role,
        "attempt_id":record.attempt_id, "task_class":record.task_class, "outcome":outcome.as_str(),
    });
    memory::fields(args, memory::TELEMETRY, fields.as_object_mut().ok_or("expected object")?)?;
    Ok(serde_json::from_value(fields)?)
}

fn finish(dir: &Path, state: &Path, args: &Args, record: AttemptRecord) -> Result<Value> {
    let outcome = args.get("outcome")?.parse()?;
    let event = build_finish_event(args, &record, outcome)?;
    let gate = args
        .opt("receipt")
        .map(|file| -> Result<_> {
            disk::reject_symlinks(Path::new(file))?;
            Ok(serde_json::from_slice(&fs::read(file)?)?)
        })
        .transpose()?;
    let (record, event) = attempt::finish(record, event, now()?, FinishEvidence::new(outcome, gate)?)?;
    let ledger = Ledger::load(state)?;
    let inbox_match = inbox::check_ledger_event(state, &event)?;
    let offset = if inbox_match {
        ledger.rows.iter().position(|row| row == &event).unwrap_or(ledger.rows.len())
    } else {
        ledger.rows.len()
    };
    let intent = (record, event, offset);
    disk::replace(&dir.join(INTENT), &serde_json::to_vec(&intent)?)?;
    finalize(dir, ledger, &intent)?;
    Ok(serde_json::to_value(intent.0)?)
}

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let state = disk::state_root(args.get("state-dir")?)?;
    let dir = state.join("attempts");
    disk::reject_symlinks(&dir)?;
    disk::mkdir(&dir)?;
    let _state_lock = disk::lock(&state)?;
    replay(&state)?;
    let _lock = disk::lock(&dir)?;
    match sub {
        "start" => Ok(serde_json::to_value(start(&dir, args)?)?),
        "status" => status(&dir, args),
        _ => {
            let id = args.get("attempt-id")?;
            let record = load(&dir, id)?;
            if sub == "finish" {
                return finish(&dir, &state, args, record);
            }
            let mut value = serde_json::to_value(attempt::recover(record)?)?;
            disk::replace(&path(&dir, id)?, &serde_json::to_vec(&value)?)?;
            let reply = value.as_object_mut().ok_or("expected attempt object")?;
            reply.insert("auto_redispatch".into(), json!(false));
            Ok(value)
        }
    }
}

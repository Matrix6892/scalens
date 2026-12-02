use super::{
    Result,
    args::Args,
    close_checked, disk, inbox,
    memory::{self, Ledger},
    packet,
};
use scalens_core::domain::{
    attempt::{self, AttemptOutcome, AttemptRecord, FinishEvidence, Start},
    ledger::Event,
    receipt::GateReceipt,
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
    let file = path(dir, id)?;
    let bytes = disk::read_regular(&file)?
        .ok_or_else(|| format!("missing attempt journal {}", file.display()))?;
    let record: AttemptRecord = serde_json::from_slice(&bytes)?;
    if record.attempt_id.as_str() != id {
        return Err("attempt journal version or attempt_id mismatch".into());
    }
    Ok(record)
}

pub(super) fn now() -> Result<Millis> {
    Ok(Millis(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis().try_into()?))
}

fn build_start(args: &Args) -> Result<(AttemptRecord, Option<Vec<u8>>)> {
    let (packet, _) = packet::load(args.get("packet")?)?;
    let (profile, recipe) = match (args.opt("profile"), args.opt("recipe")) {
        (Some(_), Some(_)) => return Err("supply --recipe or --profile, not both".into()),
        (Some(file), None) => (Some(close_checked::load_profile(file)?.0), None),
        (None, Some(file)) => {
            let (profile, _, canonical) = close_checked::load_recipe(Path::new(file))?;
            (Some(profile), Some(canonical))
        }
        (None, None) => (None, None),
    };
    let mut input = Start {
        project: if recipe.is_some() {
            args.opt("project").or_else(|| profile.as_ref().map(|p| p.project())).ok_or("missing recipe project")?
        } else { args.get("project")? }.into(),
        task_class: args.opt("task-class").map(str::to_owned),
        worktree: args.opt("worktree").map(str::to_owned),
        started_unix_ms: now()?,
        profile_sha256: None,
    };
    if let Some(profile) = profile {
        if input.project != profile.project()
            || input.task_class.as_deref().is_some_and(|class| class != profile.task_class())
        {
            return Err("--project or --task-class mismatches task profile".into());
        }
        input.task_class = Some(profile.task_class().into());
        input.profile_sha256 = Some(profile.digest().clone());
    }
    Ok((attempt::start(packet, input)?, recipe))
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

type Intent = (AttemptRecord, Event, usize, bool);

type StagedFile = (PathBuf, tempfile::NamedTempFile);

#[derive(Default)]
struct StagedCommit {
    ledger: Option<StagedFile>,
    record: Option<StagedFile>,
    inbox: inbox::Staged,
}

fn finalize(dir: &Path, ledger: Ledger, intent: &Intent, staged: StagedCommit) -> Result<()> {
    let (record, event, offset, _) = intent;
    let path = path(dir, &record.attempt_id)?;
    let existing = path.try_exists()?.then(|| load(dir, &record.attempt_id)).transpose()?;
    record.check_pending_intent(event, existing.as_ref())?;
    inbox::check_ledger_event(disk::parent(dir), event)?;
    match ledger.rows.get(*offset) {
        None if ledger.rows.len() == *offset => match staged.ledger {
            Some((dest, file)) => disk::persist(&dest, file)?,
            None => ledger.append(event)?,
        },
        Some(existing) if existing == event => fs::File::open(disk::parent(dir))?.sync_all()?,
        _ => return Err("pending finish conflicts with ledger".into()),
    }
    if existing.as_ref() != Some(record) {
        match staged.record {
            Some((dest, file)) => disk::persist(&dest, file)?,
            None => disk::replace(&path, &serde_json::to_vec(record)?)?,
        }
    }
    inbox::persist(staged.inbox)?;
    fs::remove_file(dir.join(INTENT))?;
    fs::File::open(dir)?.sync_all()?;
    sweep_state(disk::parent(dir));
    Ok(())
}

fn sweep_state(state: &Path) {
    disk::sweep_temp(state, state);
    disk::sweep_temp(state, &state.join("attempts"));
    disk::sweep_temp(state, &state.join("inbox/pending"));
}

// Called with the state lock held. The ledger row index makes replay idempotent.
pub fn replay(state: &Path) -> Result<()> {
    let dir = state.join("attempts");
    let intent = dir.join(INTENT);
    disk::reject_symlinks(&intent)?;
    if intent.try_exists()? {
        let _lock = disk::lock(&dir)?;
        let bytes = disk::read_regular(&intent)?.ok_or("missing pending finish intent")?;
        let intent: Intent = serde_json::from_slice(&bytes).or_else(|_| {
            serde_json::from_slice(&bytes).map(|(record, event, offset)| (record, event, offset, false))
        })?;
        let ledger = Ledger::load(state)?;
        let inbox = if intent.3 { inbox::project(state, &intent.1, &ledger)?.0 } else { None };
        finalize(&dir, ledger, &intent, StagedCommit { inbox, ..StagedCommit::default() })?;
    } else {
        sweep_state(state);
    }
    Ok(())
}

fn build_finish_event(args: &Args, record: &AttemptRecord, outcome: AttemptOutcome) -> Result<Event> {
    if let Some(file) = args.opt("telemetry-event") {
        if memory::TELEMETRY.split_whitespace().any(|key| args.opt(key).is_some()) {
            return Err("supply --telemetry-event or individual telemetry flags, not both".into());
        }
        let bytes = disk::read_regular(Path::new(file))?.ok_or("missing telemetry event")?;
        let event = serde_json::from_slice(&bytes)?;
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

pub(super) fn receipt(args: &Args) -> Result<Option<GateReceipt>> {
    args
        .opt("receipt")
        .map(|file| -> Result<_> {
            let bytes = disk::read_regular(Path::new(file))?.ok_or("missing gate receipt")?;
            Ok(serde_json::from_slice(&bytes)?)
        })
        .transpose()
}

fn finish(dir: &Path, state: &Path, args: &Args, record: AttemptRecord) -> Result<Value> {
    let outcome = args.get("outcome")?.parse()?;
    record.check_unchecked_outcome(outcome)?;
    let event = build_finish_event(args, &record, outcome)?;
    let gate = receipt(args)?;
    let (record, event) = attempt::finish(record, event, now()?, FinishEvidence::new(outcome, gate)?)?;
    let value = serde_json::to_value(&record)?;
    commit(dir, state, record, event, false)?;
    Ok(value)
}

fn commit(
    dir: &Path, state: &Path, record: AttemptRecord, event: Event, emit: bool,
) -> Result<Option<Value>> {
    let path = dir.join(INTENT);
    disk::reject_symlinks(&path)?;
    if path.try_exists()? {
        return Err("pending finish conflict; use attempt status to replay the prior finish".into());
    }
    let ledger = Ledger::load(state)?;
    let inbox_match = inbox::check_ledger_event(state, &event)?;
    let projection = emit.then(|| inbox::project(state, &event, &ledger)).transpose()?;
    let offset = if inbox_match || emit {
        ledger.rows.iter().position(|row| row == &event).unwrap_or(ledger.rows.len())
    } else {
        ledger.rows.len()
    };
    let intent = (record, event, offset, emit);
    let bytes = if emit { serde_json::to_vec(&intent)? }
        else { serde_json::to_vec(&(&intent.0, &intent.1, offset))? };
    let staged = disk::stage(&path, &bytes)?;
    let staged_ledger = (ledger.rows.len() == offset).then(|| ledger.stage_append(&intent.1)).transpose()?;
    let record_path = self::path(dir, &intent.0.attempt_id)?;
    let staged_record = Some((record_path.clone(), disk::stage(&record_path, &serde_json::to_vec(&intent.0)?)?));
    let (staged_inbox, inbox_reply) = match projection {
        Some((file, response)) => (file, Some(response)),
        None => (None, None),
    };
    disk::persist(&path, staged)?;
    finalize(dir, ledger, &intent, StagedCommit { ledger: staged_ledger, record: staged_record, inbox: staged_inbox })?;
    Ok(inbox_reply)
}

pub fn run_close_checked(args: &Args) -> Result<u8> {
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let dir = state.join("attempts");
    disk::reject_symlinks(&dir)?;
    let _state_lock = disk::lock(&state)?;
    let _lock = disk::lock(&dir)?;
    let existing = load(&dir, args.get("attempt-id")?)?;
    let (record, event, verdict) = close_checked::prepare(&dir, args, existing.clone())?;
    record.check_pending_intent(&event, Some(&existing))?;
    close_checked::check_ledger_writable(&state)?;
    let mut value = json!({"attempt": record, "event": event, "qualification": verdict});
    if let Some(response) = commit(&dir, &state, record, event, args.has("emit-inbox"))? {
        value.as_object_mut().ok_or("expected checked close response")?.insert("inbox".into(), response);
    }
    super::write_stdout(args, &value)?;
    Ok(u8::from(!verdict.passed()))
}

pub fn run(sub: &str, args: &Args) -> Result<(Value, u8)> {
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let dir = state.join("attempts");
    disk::reject_symlinks(&dir)?;
    let started = (sub == "start").then(|| build_start(args)).transpose()?;
    disk::mkdir(&dir)?;
    let _state_lock = disk::lock(&state)?;
    replay(&state)?;
    let _lock = disk::lock(&dir)?;
    if let Some((record, recipe)) = started {
        let path = path(&dir, &record.attempt_id)?;
        if path.try_exists()? {
            return Err("attempt already exists; refuse duplicate launch; use attempt recover or a new attempt_id".into());
        }
        if let Some(bytes) = recipe {
            let snapshot = close_checked::recipe_path(&dir, record.profile_sha256.as_ref().ok_or("missing recipe digest")?);
            match disk::read_regular(&snapshot)? {
                Some(existing) if existing == bytes => (),
                Some(_) => return Err("frozen task recipe differs from canonical recipe".into()),
                None => disk::replace(&snapshot, &bytes)?,
            }
        }
        let value = serde_json::to_value(record)?;
        disk::replace(&path, &serde_json::to_vec(&value)?)?;
        return Ok((value, 0));
    }
    if sub == "status" {
        return Ok((status(&dir, args)?, 0));
    }
    let id = args.get("attempt-id")?;
    let record = load(&dir, id)?;
    if sub == "finish" {
        return Ok((finish(&dir, &state, args, record)?, 0));
    }
    let mut value = serde_json::to_value(attempt::recover(record)?)?;
    disk::replace(&path(&dir, id)?, &serde_json::to_vec(&value)?)?;
    let reply = value.as_object_mut().ok_or("expected attempt object")?;
    reply.insert("auto_redispatch".into(), json!(false));
    Ok((value, 0))
}

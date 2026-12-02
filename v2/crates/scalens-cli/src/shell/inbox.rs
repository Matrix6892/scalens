use super::{
    Result,
    args::Args,
    attempt, compiler, disk,
    memory::{self, Ledger},
};
use scalens_core::domain::{
    compiler::Evidence,
    inbox::{self, Coordinator, Incident},
    ledger::Event,
    types::AttemptId,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn incident_path(dir: &Path, id: &str) -> Result<PathBuf> {
    if id.parse::<AttemptId>().is_err() {
        return Err("invalid --incident-id".into());
    }
    let path = dir.join(format!("{id}.json"));
    disk::check_path(&path)?;
    Ok(path)
}

fn load(path: &Path) -> Result<Option<Incident>> {
    let Some(bytes) = disk::read_regular(path)? else {
        return Ok(None);
    };
    let incident: Incident = serde_json::from_slice(&bytes)?;
    let id = incident
        .event
        .incident_id
        .as_deref()
        .ok_or("missing incident id")?;
    if incident_path(disk::parent(path), id)? != path {
        return Err("incident id does not match filename".into());
    }
    Ok(Some(incident))
}

fn pending(dir: &Path) -> Result<Vec<Incident>> {
    disk::check_path(dir)?;
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }
    let mut paths = fs::read_dir(dir)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>>>()?;
    paths.sort();
    paths
        .into_iter()
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .map(|path| load(&path)?.ok_or("pending incident disappeared".into()))
        .collect()
}

fn coordinator(state: &Path) -> Result<Option<Coordinator>> {
    disk::read_regular(&state.join("coordinator.json"))?
        .map(|raw| Ok(serde_json::from_slice(&raw)?))
        .transpose()
}

fn register(state: &Path, a: &Args) -> Result<Value> {
    let thread = a.get("thread-id")?;
    let environment = a.opt("environment-id");
    let record = Coordinator::new(thread.into(), environment.map(str::to_owned))?;
    let path = state.join("coordinator.json");
    disk::check_path(&path)?;
    let bytes = serde_json::to_vec(&record)?;
    disk::replace(&path, &bytes)?;
    Ok(serde_json::to_value(record)?)
}

fn paths(state: &Path) -> (PathBuf, PathBuf) {
    (state.join("inbox/pending"), state.join("inbox/processed"))
}

fn find_incident(state: &Path, id: &str) -> Result<Option<Incident>> {
    if id.parse::<AttemptId>().is_err() {
        return Ok(None);
    }
    let (pending, processed) = paths(state);
    if let Some(incident) = load(&incident_path(&processed, id)?)? {
        return Ok(Some(incident));
    }
    load(&incident_path(&pending, id)?)
}

pub(super) fn find_event(state: &Path, id: &str) -> Result<Option<Event>> {
    Ok(find_incident(state, id)?.map(|incident| incident.event.clone()))
}

pub(super) fn check_ledger_event(state: &Path, event: &Event) -> Result<bool> {
    if let Some(id) = &event.incident_id
        && let Some(existing) = find_incident(state, id)?
        && existing.event.project == event.project
    {
        if existing.event != *event {
            return Err("event conflicts with existing inbox incident".into());
        }
        return Ok(true);
    }
    Ok(false)
}

fn emit(state: &Path, a: &Args) -> Result<Value> {
    let ledger = Ledger::load(state)?;
    let prior = match (a.opt("project"), a.opt("incident-id")) {
        (Some(project), Some(id)) if a.opt("ts") == Some("now") => find_event(state, id)?
            .filter(|e| e.project == project)
            .or_else(|| {
                ledger.rows.iter().find(|r| {
                    r.project == project
                        && r.incident_id.as_deref() == Some(id)
                        && r.attempt_id.as_deref() == a.opt("attempt-id")
                }).cloned()
            }),
        _ => None,
    };
    let mut event = memory::record(a, prior.as_ref())?;
    let id = match event.incident_id.clone() {
        Some(id) => id,
        None => {
            let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            format!(
                "{:x}",
                Sha256::digest(format!("{}:{time}", std::process::id()))
            )
        }
    };
    event.set_incident_id(id.clone());
    let candidate = Incident::new(
        event, a.opt("summary").map(inbox::sanitize_summary),
        a.has("novel"), a.has("record-ledger"),
    )?;
    if candidate.record_ledger {
        ledger_contains(&ledger, &candidate)?;
    }
    let (staged, mut reply, path) = prepare(state, candidate.clone(), &ledger)?;
    persist(staged)?;
    reply.as_object_mut().ok_or("expected inbox response")?.extend([
        ("emitted".into(), json!(path)),
        ("recorded_ledger".into(), json!(record(state, ledger, &candidate)?)),
    ]);
    Ok(reply)
}

pub(super) type Staged = Option<(PathBuf, tempfile::NamedTempFile)>;

pub(super) fn project(state: &Path, event: &Event, ledger: &Ledger) -> Result<(Staged, Value)> {
    let candidate = Incident::new(event.clone(), None, false, false)?;
    ledger_contains(ledger, &candidate)?;
    let (staged, mut reply, path) = prepare(state, candidate, ledger)?;
    if staged.is_none() { fs::File::open(disk::parent(&path))?.sync_all()?; }
    reply.as_object_mut().ok_or("expected inbox response")?.remove("notify_environment");
    Ok((staged, reply))
}

pub(super) fn persist(staged: Staged) -> Result<()> {
    if let Some((path, file)) = staged { disk::persist(&path, file)?; }
    Ok(())
}

fn prepare(state: &Path, candidate: Incident, ledger: &Ledger) -> Result<(Staged, Value, PathBuf)> {
    let id = candidate.event.incident_id.as_deref().ok_or("missing incident id")?;
    let (pending_dir, processed_dir) = paths(state);
    let queue_path = incident_path(&pending_dir, id)?;
    let done_path = incident_path(&processed_dir, id)?;
    let prior = pending(&pending_dir)?;
    let route = coordinator(state)?;
    let (path, staged) = if let Some(existing) = load(&done_path)? {
        if existing != candidate {
            return Err("incident id conflicts with existing incident".into());
        }
        (done_path, None)
    } else if let Some(existing) = load(&queue_path)? {
        if existing != candidate {
            return Err("incident id conflicts with existing incident".into());
        }
        (queue_path, None)
    } else {
        let staged = disk::stage(&queue_path, &serde_json::to_vec(&candidate)?)?;
        (queue_path, Some(staged))
    };
    let notify = inbox::should_notify(&candidate, &ledger.rows, &prior);
    let route = route.filter(|_| notify);
    let ping = notify.then(|| format!("Scalens inbox incident {id}. Review it with inbox list."));
    let reply = json!({"incident_id":id, "should_notify":notify, "suggested_ping":ping,
        "notify_thread":route.as_ref().map(|r| &r.thread_id),
        "notify_environment":route.as_ref().and_then(|r| r.environment_id.as_deref())});
    Ok((staged.map(|file| (path.clone(), file)), reply, path))
}

fn ledger_contains(ledger: &Ledger, incident: &Incident) -> Result<bool> {
    let e = &incident.event;
    let mut found = false;
    for existing in ledger
        .rows
        .iter()
        .filter(|r| r.project == e.project && r.incident_id == e.incident_id)
    {
        if existing != e {
            return Err("incident id conflicts with existing ledger event".into());
        }
        found = true;
    }
    Ok(found)
}

// The pending incident is the durable intent. Retry and drain can complete its append.
fn record(state: &Path, ledger: Ledger, incident: &Incident) -> Result<bool> {
    if !incident.record_ledger {
        return Ok(false);
    }
    if ledger_contains(&ledger, incident)? {
        fs::File::open(state)?.sync_all()?;
    } else {
        ledger.append(&incident.event)?;
    }
    Ok(true)
}

fn drain(state: &Path, a: &Args, incidents: &[Incident]) -> Result<Value> {
    let registry = compiler::registry(a, Some(state))?;
    let tools = compiler::tools(registry.as_deref())?;
    let mut evidence = Evidence::default();
    evidence.events(&Ledger::load(state)?.rows);
    for incident in incidents {
        evidence.event(&incident.event, "", incident.summary.as_deref());
    }
    let mut result = serde_json::to_value(inbox::aggregate(incidents))?;
    if a.has("apply") && !incidents.is_empty() {
        move_to_processed(state, incidents)?;
    }
    result
        .as_object_mut()
        .ok_or("expected inbox aggregate object")?
        .extend([
            ("pending_count".into(), json!(incidents.len())),
            ("drained".into(), json!(a.has("apply"))),
            (
                "tool_suggestions".into(),
                json!(compiler::suggest(&evidence, &tools)),
            ),
            ("incidents".into(), json!(incidents)),
        ]);
    Ok(result)
}

fn move_to_processed(state: &Path, incidents: &[Incident]) -> Result<()> {
    let (pending, processed) = paths(state);
    let mut moves = Vec::new();
    for i in incidents {
        let id = i
            .event
            .incident_id
            .as_deref()
            .ok_or("missing incident id")?;
        let dest = incident_path(&processed, id)?;
        if dest.try_exists()? {
            return Err("processed incident already exists".into());
        }
        moves.push((incident_path(&pending, id)?, dest));
    }
    disk::mkdir(&processed)?;
    for i in incidents.iter().filter(|i| i.record_ledger) {
        record(state, Ledger::load(state)?, i)?;
    }
    for (src, dest) in moves {
        fs::rename(src, dest)?;
    }
    disk::sweep_temp(state, &pending);
    fs::File::open(pending)?.sync_all()?;
    fs::File::open(processed)?.sync_all()?;
    Ok(())
}

pub fn run(sub: &str, a: &Args) -> Result<Value> {
    let state = disk::state_root_opt(a.opt("state-dir"))?;
    if matches!(sub, "emit" | "register") {
        disk::mkdir(&state)?;
    }
    let _lock = state
        .try_exists()?
        .then(|| disk::lock(&state))
        .transpose()?;
    match sub {
        "register" => register(&state, a),
        "emit" => {
            attempt::replay(&state)?;
            emit(&state, a)
        }
        _ => {
            if sub == "drain" { attempt::replay(&state)?; }
            let (dir, _) = paths(&state);
            let incidents = pending(&dir)?;
            if sub == "drain" {
                drain(&state, a, &incidents)
            } else {
                Ok(json!({"pending_count":incidents.len(), "incidents":incidents}))
            }
        }
    }
}

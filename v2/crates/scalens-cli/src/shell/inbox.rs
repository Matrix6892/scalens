use super::{
    Result,
    args::Args,
    attempt, compiler, disk,
    memory::{self, Ledger},
};
use scalens_core::domain::{
    compiler::Evidence,
    inbox::{self, Coordinator, Incident},
    packet::valid_attempt_id,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn incident_path(dir: &Path, id: &str) -> Result<PathBuf> {
    if !valid_attempt_id(id) || matches!(id, "." | "..") {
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
    incident.event.validate()?;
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

fn valid_route_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}

fn coordinator(state: &Path) -> Result<Option<Coordinator>> {
    disk::read_regular(&state.join("coordinator.json"))?
        .map(|raw| {
            let record: Coordinator = serde_json::from_slice(&raw)?;
            if record.version != 1
                || !valid_route_id(&record.thread_id)
                || record
                    .environment_id
                    .as_deref()
                    .is_some_and(|id| !valid_route_id(id))
            {
                return Err("invalid coordinator registration".into());
            }
            Ok(record)
        })
        .transpose()
}

fn register(state: &Path, a: &Args) -> Result<Value> {
    let thread = a.get("thread-id")?;
    let environment = a.opt("environment-id");
    if !valid_route_id(thread) || environment.is_some_and(|id| !valid_route_id(id)) {
        return Err("invalid coordinator thread or environment ID".into());
    }
    let path = state.join("coordinator.json");
    disk::check_path(&path)?;
    let record = Coordinator {
        version: 1,
        thread_id: thread.into(),
        environment_id: environment.map(str::to_owned),
    };
    let bytes = serde_json::to_vec(&record)?;
    disk::replace(&path, &bytes)?;
    Ok(serde_json::to_value(record)?)
}

fn paths(state: &Path) -> (PathBuf, PathBuf) {
    (state.join("inbox/pending"), state.join("inbox/processed"))
}

fn emit(state: &Path, a: &Args) -> Result<Value> {
    let mut event = memory::record(a)?;
    let id = match event.incident_id.take() {
        Some(id) => id,
        None => {
            let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            format!(
                "{:x}",
                Sha256::digest(format!("{}:{time}", std::process::id()))
            )
        }
    };
    event.incident_id = Some(id.clone());
    let (pending_dir, processed_dir) = paths(state);
    let queue_path = incident_path(&pending_dir, &id)?;
    let done_path = incident_path(&processed_dir, &id)?;
    let prior = pending(&pending_dir)?;
    let route = coordinator(state)?;
    let ledger = Ledger::load(state)?;
    let candidate = Incident {
        event,
        summary: a.opt("summary").map(inbox::sanitize_summary),
        novel: a.has("novel"),
        record_ledger: a.has("record-ledger"),
    };
    let (path, incident) = if let Some(existing) = load(&done_path)? {
        if existing != candidate {
            return Err("incident id conflicts with existing incident".into());
        }
        (done_path, existing)
    } else if let Some(existing) = load(&queue_path)? {
        if existing != candidate {
            return Err("incident id conflicts with existing incident".into());
        }
        (queue_path, existing)
    } else {
        disk::replace(&queue_path, &serde_json::to_vec(&candidate)?)?;
        (queue_path, candidate)
    };
    let notify = inbox::should_notify(&incident, &ledger.rows, &prior);
    let recorded = record(state, ledger, &incident)?;
    let route = route.filter(|_| notify);
    let ping = notify.then(|| format!("Scalens inbox incident {id}. Review it with inbox list."));
    Ok(
        json!({"emitted":path, "incident_id":id, "recorded_ledger":recorded,
        "should_notify":notify, "notify_thread":route.as_ref().map(|r| &r.thread_id),
        "notify_environment":route.and_then(|r| r.environment_id), "suggested_ping":ping}),
    )
}

// The pending incident is the durable intent. Retry and drain can complete its append.
fn record(state: &Path, ledger: Ledger, incident: &Incident) -> Result<bool> {
    if !incident.record_ledger {
        return Ok(false);
    }
    let e = &incident.event;
    if let Some(existing) = ledger
        .rows
        .iter()
        .find(|r| r.project == e.project && r.incident_id == e.incident_id)
    {
        if existing != e {
            return Err("incident id conflicts with existing ledger event".into());
        }
        fs::File::open(state)?.sync_all()?;
    } else {
        ledger.append(e)?;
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
    let mut result = inbox::aggregate(incidents);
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
    fs::File::open(pending)?.sync_all()?;
    fs::File::open(processed)?.sync_all()?;
    Ok(())
}

pub fn run(sub: &str, a: &Args) -> Result<Value> {
    let state = disk::state_root(a.get("state-dir")?)?;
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
            let (dir, _) = paths(&state);
            let incidents = pending(&dir)?;
            if sub == "drain" {
                attempt::replay(&state)?;
                drain(&state, a, &incidents)
            } else {
                Ok(json!({"pending_count":incidents.len(), "incidents":incidents}))
            }
        }
    }
}

use super::{Result, args::Args, attempt, disk, kickoff};
use scalens_core::domain::{
    hook::{self, Decision, PreInvocationInput, Session, StopInput, StopRecord},
    kickoff::{Mode, Receipt},
    types::{AttemptId, InputDigest},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

mod tool;

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let input = BufReader::new(io::stdin().lock());
    match sub {
        "pre-invocation" => invocation(serde_json::from_reader(input)?, args),
        "pre-tool" => Ok(serde_json::to_value(
            serde_json::from_reader(input).map_or_else(
                |_| Decision::Deny("Malformed PreToolUse input".into()),
                |input| tool::pre_tool(input, args),
            ),
        )?),
        "post-tool" => {
            if let Ok(input) = serde_json::from_reader(input) {
                drop(tool::post_tool(input, args));
            }
            Ok(json!({}))
        }
        "stop" => Ok(serde_json::to_value(stop(
            serde_json::from_reader(input)?,
            args,
        ))?),
        _ => Err("unknown hook event".into()),
    }
}

fn session_path(state: &Path, conversation: &str) -> PathBuf {
    state
        .join("hooks")
        .join(format!("{}.json", hook::session_key(conversation)))
}

fn stage0_attempt_id(conversation: &str, turn: u64, input: &InputDigest) -> Result<AttemptId> {
    Ok(format!(
        "ambition-stage0-{}",
        InputDigest::hash(&serde_json::to_vec(&(conversation, turn, input))?)
    )
    .parse()?)
}

fn build_request(input: &PreInvocationInput) -> kickoff::Request {
    let project = input
        .cwd
        .as_deref()
        .filter(|cwd| !cwd.trim().is_empty())
        .or_else(|| {
            input
                .workspace_paths
                .first()
                .map(String::as_str)
                .filter(|p| !p.trim().is_empty())
        })
        .unwrap_or(".");
    kickoff::Request {
        project: project.into(),
        mode: Mode::Ambition,
        coordinator: None,
        model: input
            .model_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned),
        effort: None,
        attempt_id: None,
        open_attempt: true,
    }
}

fn record_other_turn(state: &Path, path: &Path, text: &str) -> Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    disk::check_path(path)?;
    let _lock = disk::lock(state)?;
    let Some(bytes) = disk::read_regular(path)? else {
        return Ok(());
    };
    let mut session: Session = serde_json::from_slice(&bytes)?;
    let digest = InputDigest::hash(text.as_bytes());
    if session.last_input_sha256 != digest {
        session.last_input_sha256 = digest;
        disk::replace(path, &serde_json::to_vec(&session)?)?;
    }
    Ok(())
}

fn activate(
    state: &Path,
    path: &Path,
    input: &PreInvocationInput,
    mut request: kickoff::Request,
) -> Result<Option<Receipt>> {
    disk::check_path(path)?;
    let dir = disk::parent(path);
    disk::mkdir(dir)?;
    let _lock = disk::lock(state)?;
    let existing = disk::read_regular(path)?
        .map(|bytes| serde_json::from_slice::<Session>(&bytes))
        .transpose()?;
    let input_sha256 = InputDigest::hash(input.last_user_input.as_bytes());
    if existing
        .as_ref()
        .is_some_and(|session| session.last_input_sha256 == input_sha256)
    {
        return Ok(None);
    }
    let turn = existing.as_ref().map_or(1, |s| s.turn.saturating_add(1));
    let now = attempt::now()?;
    let started_unix_ms = existing
        .as_ref()
        .map(|s| s.started_unix_ms)
        .filter(|&ts| ts > 0)
        .unwrap_or(now.0);
    let attempt_id = stage0_attempt_id(&input.conversation_id, turn, &input_sha256)?;
    let project = kickoff::project_name(&request.project)?;
    let session = Session {
        last_input_sha256: input_sha256,
        attempt_id: attempt_id.clone(),
        project,
        started_unix_ms,
        turn,
    };
    request.attempt_id = Some(attempt_id);
    // Stage the marker first to detect unwritable hook storage before opening an attempt.
    let marker = disk::stage(path, &serde_json::to_vec(&session)?)?;
    let receipt = kickoff::execute_locked(&request, Some(state), true)?;
    disk::persist(path, marker)?;
    Ok(Some(receipt))
}

fn injection(receipt: &Receipt) -> Result<Value> {
    let (message, markdown) = hook::injection(receipt)?;
    Ok(json!({"injectSteps":[{"systemMessage":{
        "systemMessage":message, "metadata":{"user_markdown":markdown}
    }}]}))
}

fn invocation(input: PreInvocationInput, args: &Args) -> Result<Value> {
    if !hook::is_ambition_trigger(&input.last_user_input) {
        if !input.last_user_input.trim().is_empty()
            && let Ok(state) = disk::state_root_opt(args.opt("state-dir"))
        {
            let path = session_path(&state, &input.conversation_id);
            drop(record_other_turn(&state, &path, &input.last_user_input));
        }
        return Ok(json!({}));
    }
    let state = disk::state_root_opt(args.opt("state-dir")).ok();
    let mut request = build_request(&input);
    if let Some(state) = &state {
        let path = session_path(state, &input.conversation_id);
        match activate(state, &path, &input, build_request(&input)) {
            Ok(Some(receipt)) => return injection(&receipt),
            Ok(None) => return Ok(json!({})),
            Err(error) if kickoff::read_only(&error) => (),
            Err(error) => return Err(error),
        }
    }
    if input.invocation_num > 0 {
        return Ok(json!({}));
    }
    let digest = InputDigest::hash(input.last_user_input.as_bytes());
    request.attempt_id = Some(stage0_attempt_id(&input.conversation_id, 1, &digest)?);
    request.open_attempt = false;
    let receipt = match kickoff::execute(&request, state.as_deref()) {
        Ok(receipt) => receipt,
        Err(error) if kickoff::read_only(&error) => kickoff::execute(&request, None)?,
        Err(error) => return Err(error),
    };
    injection(&receipt)
}

fn read_stop_records(state: &Path) -> Result<Vec<StopRecord>> {
    let dir = state.join("attempts");
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }
    disk::check_path(&dir)?;
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Ok(Vec::new());
    }
    let mut records = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        if let Ok(Some(bytes)) = disk::read_regular(&path)
            && let Ok(record) = serde_json::from_slice::<StopRecord>(&bytes)
        {
            records.push(record);
        }
    }
    Ok(records)
}

fn stop(input: StopInput, args: &Args) -> Decision {
    if !input.should_enforce(args.has("enforce-close")) {
        return Decision::Allow;
    }
    let read = || -> Result<Option<(Session, Vec<StopRecord>)>> {
        let state = disk::state_root_opt(args.opt("state-dir"))?;
        let Some(bytes) = disk::read_regular(&session_path(&state, &input.conversation_id))? else {
            return Ok(None);
        };
        let session: Session = serde_json::from_slice(&bytes)?;
        let records = read_stop_records(&state)?;
        Ok(Some((session, records)))
    };
    match read() {
        Ok(Some((session, records))) => hook::stop(&session, &records),
        _ => Decision::Allow,
    }
}

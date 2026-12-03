use super::{Result, args::Args, attempt, disk, kickoff};
use scalens_core::domain::{
    hook::{self, Decision, PreInvocationInput, Session, StopInput, StopRecord},
    kickoff::{Mode, Receipt, STAGE0},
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

fn read_session(path: &Path) -> Result<Option<Session>> {
    Ok(disk::read_unshared_regular(path)?
        .map(|bytes| serde_json::from_slice(&bytes))
        .transpose()?)
}

fn record_other_turn(state: &Path, path: &Path) -> Result<()> {
    if !read_session(path)?.is_some_and(|session| session.last_input_sha256.is_some()) {
        return Ok(());
    }
    // Re-read under the same lock as activation before changing the marker.
    let _lock = disk::lock(state)?;
    if let Some(mut session) = read_session(path)?
        && session.last_input_sha256.take().is_some()
    {
        disk::replace_nosync_unshared(path, &serde_json::to_vec(&session)?)?;
    }
    Ok(())
}

fn activate(
    state: &Path,
    path: &Path,
    input: &PreInvocationInput,
    mut request: kickoff::Request,
) -> Result<Option<Receipt>> {
    disk::check_unshared_regular(path)?;
    let dir = disk::parent(path);
    disk::mkdir(dir)?;
    let _lock = disk::lock(state)?;
    let existing = read_session(path)?;
    let input_sha256 = InputDigest::hash(input.last_user_input.as_bytes());
    if existing
        .as_ref()
        .is_some_and(|session| session.last_input_sha256.as_ref() == Some(&input_sha256))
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
    let project_root = fs::canonicalize(&request.project)?;
    let project = kickoff::project_name(&project_root)?;
    let project_root = project_root
        .into_os_string()
        .into_string()
        .map_err(|_| "expected UTF-8 project path")?;
    request.project.clone_from(&project_root);
    let session = Session {
        last_input_sha256: Some(input_sha256),
        attempt_id: attempt_id.clone(),
        project,
        project_root,
        started_unix_ms,
        turn,
    };
    request.attempt_id = Some(attempt_id);
    // Stage the marker first to detect unwritable hook storage before opening an attempt.
    let marker = disk::stage(path, &serde_json::to_vec(&session)?)?;
    let receipt = kickoff::execute_locked(&request, Some(state), true)?;
    disk::check_unshared_regular(path)?;
    disk::persist(path, marker)?;
    Ok(Some(receipt))
}

fn injection(receipt: &Receipt, emit_user_markdown: bool) -> Result<Value> {
    let (message, markdown) = hook::injection(receipt)?;
    // antigravity-acp can drop the injection when scrubbing string-map metadata.
    let system_message = if emit_user_markdown {
        json!({"systemMessage": message, "metadata": {"user_markdown": markdown}})
    } else {
        json!({"systemMessage": message})
    };
    Ok(json!({"injectSteps": [{"systemMessage": system_message}]}))
}

fn invocation(input: PreInvocationInput, args: &Args) -> Result<Value> {
    if !hook::is_ambition_trigger(&input.last_user_input) {
        if !input.last_user_input.trim().is_empty()
            && let Ok(state) = disk::state_root_opt(args.opt("state-dir"))
        {
            let path = session_path(&state, &input.conversation_id);
            drop(record_other_turn(&state, &path));
        }
        return Ok(json!({}));
    }
    let emit_user_markdown = args.has("emit-user-markdown");
    let state = disk::state_root_opt(args.opt("state-dir")).ok();
    let mut request = build_request(&input);
    if let Some(state) = &state {
        let path = session_path(state, &input.conversation_id);
        match activate(state, &path, &input, request.clone()) {
            Ok(Some(receipt)) => return injection(&receipt, emit_user_markdown),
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
    injection(&receipt, emit_user_markdown)
}

fn canonicalize_existing(path: &str) -> Option<String> {
    fs::canonicalize(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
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
        if let Ok(Some(bytes)) = disk::read_unshared_regular(&path)
            && let Ok(mut record) = serde_json::from_slice::<StopRecord>(&bytes)
        {
            if record.project.contains('/')
                && let Some(project) = canonicalize_existing(&record.project)
            {
                record.project = project;
            }
            if let Some(worktree) = record.worktree.as_deref().and_then(canonicalize_existing) {
                record.worktree = Some(worktree);
            }
            records.push(record);
        }
    }
    Ok(records)
}

fn infer_project_root(input: &StopInput, project: &str) -> Option<String> {
    input
        .cwd
        .iter()
        .chain(&input.workspace_paths)
        .map(String::as_str)
        .chain(["."])
        .filter_map(canonicalize_existing)
        .find(|root| {
            project.is_empty()
                || Path::new(root).file_name().and_then(|name| name.to_str()) == Some(project)
        })
}

fn hydrate_session(session: &mut Session, records: &[StopRecord], input: &StopInput) {
    if !session.project.is_empty()
        && !session.project_root.is_empty()
        && session.started_unix_ms != 0
    {
        return;
    }
    if let Some(stage0) = records
        .iter()
        .find(|r| r.attempt_id == session.attempt_id && r.task_class.as_deref() == Some(STAGE0))
    {
        if session.project.is_empty() && !stage0.project.contains('/') {
            session.project.clone_from(&stage0.project);
        }
        if session.started_unix_ms == 0 {
            session.started_unix_ms = stage0.started_unix_ms;
        }
        if session.project_root.is_empty()
            && let Some(root) = stage0
                .worktree
                .as_deref()
                .filter(|path| !path.is_empty())
                .or_else(|| {
                    stage0
                        .project
                        .contains('/')
                        .then_some(stage0.project.as_str())
                })
        {
            session.project_root = root.into();
        }
    }
    if session.project_root.is_empty() {
        session.project_root = infer_project_root(input, &session.project).unwrap_or_default();
    }
    if session.project.is_empty()
        && let Ok(project) = kickoff::project_name(Path::new(&session.project_root))
    {
        session.project = project;
    }
}

fn stop(input: StopInput, args: &Args) -> Decision {
    if !input.should_enforce(args.has("enforce-close")) {
        return Decision::Allow;
    }
    let read = || -> Result<Option<(Session, Vec<StopRecord>)>> {
        let state = disk::state_root_opt(args.opt("state-dir"))?;
        let Some(mut session) = read_session(&session_path(&state, &input.conversation_id))? else {
            return Ok(None);
        };
        let records = read_stop_records(&state)?;
        hydrate_session(&mut session, &records, &input);
        Ok(Some((session, records)))
    };
    match read() {
        Ok(Some((session, records))) => hook::stop(&session, &records),
        _ => Decision::Allow,
    }
}

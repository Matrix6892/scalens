use super::{Result, args::Args, attempt, disk, kickoff};
use scalens_core::domain::{
    attempt::profile::utc_rfc3339,
    hook::{
        self, Decision, Delegate, Policy, PostToolUseInput, PreInvocationInput, PreToolUseInput,
        Session, StopInput, StopRecord, ToolCall,
    },
    kickoff::{Mode, Receipt},
    types::InputDigest,
};
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, BufReader, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let input = BufReader::new(io::stdin().lock());
    match sub {
        "pre-invocation" => invocation(serde_json::from_reader(input)?, args),
        "pre-tool" => Ok(serde_json::to_value(
            serde_json::from_reader(input).map_or_else(
                |_| Decision::Deny("Malformed PreToolUse input".into()),
                |input| pre_tool(input, args),
            ),
        )?),
        "post-tool" => {
            if let Ok(input) = serde_json::from_reader(input) {
                drop(post_tool(input, args));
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

fn activate(
    state: &Path,
    path: &Path,
    session: &Session,
    request: &kickoff::Request,
) -> Result<Option<Receipt>> {
    disk::check_path(path)?;
    let dir = disk::parent(path);
    disk::mkdir(dir)?;
    let _lock = disk::lock(state)?;
    if let Some(bytes) = disk::read_regular(path)? {
        let existing: Session = serde_json::from_slice(&bytes)?;
        if existing.last_input_sha256 == session.last_input_sha256 {
            return Ok(None);
        }
    }
    // Stage the marker first to detect unwritable hook storage before opening an attempt.
    let marker = disk::stage(path, &serde_json::to_vec(session)?)?;
    let receipt = kickoff::execute_locked(request, Some(state), true)?;
    disk::persist(path, marker)?;
    Ok(Some(receipt))
}

fn trigger_request(input: &PreInvocationInput) -> Result<(Session, kickoff::Request)> {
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
    let input_sha256 = InputDigest::hash(input.last_user_input.as_bytes());
    let attempt_id = format!(
        "ambition-stage0-{}",
        InputDigest::hash(&serde_json::to_vec(&(
            &input.conversation_id,
            &input_sha256
        ))?)
    );
    let session = Session {
        last_input_sha256: input_sha256,
        attempt_id: attempt_id.parse()?,
    };
    let request = kickoff::Request {
        project: project.into(),
        mode: Mode::Ambition,
        coordinator: None,
        model: input
            .model_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned),
        effort: None,
        attempt_id: Some(session.attempt_id.clone()),
        open_attempt: true,
    };
    Ok((session, request))
}

fn injection(receipt: &Receipt) -> Result<Value> {
    let (message, markdown) = hook::injection(receipt)?;
    Ok(json!({"injectSteps":[{"systemMessage":{
        "systemMessage":message, "metadata":{"user_markdown":markdown}
    }}]}))
}

fn invocation(input: PreInvocationInput, args: &Args) -> Result<Value> {
    if !hook::is_ambition_trigger(&input.last_user_input) {
        return Ok(json!({}));
    }
    let state = disk::state_root_opt(args.opt("state-dir")).ok();
    let (session, mut request) = trigger_request(&input)?;
    if let Some(state) = &state {
        let path = session_path(state, &input.conversation_id);
        match activate(state, &path, &session, &request) {
            Ok(Some(receipt)) => return injection(&receipt),
            Ok(None) => return Ok(json!({})),
            Err(error) if kickoff::read_only(&error) => (),
            Err(error) => return Err(error),
        }
    }
    if input.invocation_num > 1 {
        return Ok(json!({}));
    }
    request.open_attempt = false;
    let receipt = match kickoff::execute(&request, state.as_deref()) {
        Ok(receipt) => receipt,
        Err(error) if kickoff::read_only(&error) => kickoff::execute(&request, None)?,
        Err(error) => return Err(error),
    };
    injection(&receipt)
}

fn delegate_sources(call: &ToolCall<Value>) -> Option<[&Value; 4]> {
    let args = call.args.as_ref().unwrap_or(&Value::Null);
    let nested = &args["arguments"];
    let wrapped = call.name == "mcp_tool"
        && (["toolName", "name", "tool"].iter().any(|key| {
            args[key]
                .as_str()
                .is_some_and(|name| name.contains("delegate_task"))
        }) || ([args, nested].iter().any(|v| v.get("task").is_some())
            && [args, nested].iter().any(|v| v.get("target").is_some())));
    (call.name == "delegate_task" || call.name.ends_with("_delegate_task") || wrapped).then_some([
        nested,
        args,
        &nested["target"],
        &args["target"],
    ])
}

fn text_arg(sources: &[&Value], key: &str) -> std::result::Result<Option<String>, String> {
    let mut selected = None;
    for raw in sources.iter().filter_map(|source| source.get(key)) {
        let value = raw
            .as_str()
            .ok_or_else(|| format!("Malformed delegate_task payload: {key} must be a string"))?;
        if selected.is_some_and(|previous| previous != value) {
            return Err(format!(
                "Malformed delegate_task payload: conflicting {key}"
            ));
        }
        selected = Some(value);
    }
    Ok(selected.map(str::to_owned))
}

fn delegate(sources: [&Value; 4]) -> std::result::Result<Delegate, String> {
    let option = |key: &str| {
        sources
            .iter()
            .filter_map(|source| source.get("options"))
            .find_map(|options| {
                options.get(key).or_else(|| {
                    options.as_array()?.iter().find_map(|option| {
                        (option["id"].as_str() == Some(key)).then(|| &option["value"])
                    })
                })
            })
    };
    let reasoning = option("reasoningEffort");
    let effort = sources
        .iter()
        .find_map(|source| source.get("effort"))
        .or_else(|| option("variant"))
        .or(reasoning)
        .and_then(Value::as_str)
        .map(str::to_owned);
    let [nested, args, ..] = sources;
    Ok(Delegate {
        provider: text_arg(&sources, "providerInstanceId")?,
        model: text_arg(&sources, "model")?,
        task: text_arg(&[nested, args], "task")?,
        has_reasoning_effort: reasoning.is_some(),
        effort,
    })
}

fn policy(args: &Args, state: &Path) -> Result<Vec<String>> {
    let mut denied = disk::read_regular(&state.join("hook-policy.json"))?
        .map(|bytes| serde_json::from_slice::<Policy>(&bytes))
        .transpose()?
        .map_or_else(Vec::new, |policy| policy.deny_providers);
    let env = match env::var("SCALENS_DENY_PROVIDERS") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => String::new(),
        Err(error) => return Err(error.into()),
    };
    denied.extend(
        args.opt("deny-providers")
            .into_iter()
            .chain([env.as_str()])
            .flat_map(|list| list.split(|c: char| c == ',' || c.is_whitespace()))
            .filter(|provider| !provider.is_empty())
            .map(str::to_owned),
    );
    Ok(denied)
}

fn privacy_terms(state: &Path) -> Result<Vec<String>> {
    let bytes = disk::read_regular(&state.join("privacy-terms.txt"))?.unwrap_or_default();
    Ok(std::str::from_utf8(&bytes)?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

fn pre_tool(input: PreToolUseInput<Value>, args: &Args) -> Decision {
    let Some(sources) = delegate_sources(&input.tool_call) else {
        return Decision::Allow;
    };
    let delegate = match delegate(sources) {
        Ok(delegate) => delegate,
        Err(reason) => return Decision::Deny(reason),
    };
    let check = || -> Result<Decision> {
        let state = disk::state_root_opt(args.opt("state-dir"))?;
        let denied = policy(args, &state)?;
        let terms = if delegate.training() {
            privacy_terms(&state)?
        } else {
            Vec::new()
        };
        Ok(delegate.check(&denied, terms))
    };
    match check() {
        Ok(decision) => decision,
        Err(_) => {
            Decision::Deny("Scalens hook policy or privacy terms are unavailable or invalid".into())
        }
    }
}

fn post_tool(input: PostToolUseInput<Value, Value>, args: &Args) -> Result<()> {
    let Some(sources) = delegate_sources(&input.tool_call) else {
        return Ok(());
    };
    let delegate = delegate(sources)?;
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let row = json!({
        "ts": utc_rfc3339(attempt::now()?)?,
        "conversation_id": input.conversation_id,
        "tool_id": input.tool_call.id,
        "provider": delegate.provider,
        "model": delegate.model,
        "effort": delegate.effort,
        "error": input.error,
    });
    let mut bytes = serde_json::to_vec(&row)?;
    bytes.push(b'\n');
    append_audit(&state, &bytes)
}

fn append_audit(state: &Path, row: &[u8]) -> Result<()> {
    let dir = state.join("hooks");
    let path = dir.join("dispatch-log.jsonl");
    disk::check_path(&path)?;
    disk::mkdir(&dir)?;
    let _lock = disk::lock(state)?;
    disk::check_path(&path)?;
    if path.try_exists()? {
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file() || meta.nlink() != 1 {
            return Err("expected an unshared regular hook audit file".into());
        }
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&path)?;
    let opened = file.metadata()?;
    let current = fs::symlink_metadata(&path)?;
    disk::check_path(&path)?;
    if !current.is_file()
        || opened.nlink() != 1
        || (opened.dev(), opened.ino()) != (current.dev(), current.ino())
    {
        return Err("hook audit file changed before append".into());
    }
    file.write_all(row)?;
    Ok(())
}

fn stop(input: StopInput, args: &Args) -> Decision {
    if !input.should_enforce(args.has("enforce-close")) {
        return Decision::Allow;
    }
    let read = || -> Result<Option<(Session, StopRecord)>> {
        let state = disk::state_root_opt(args.opt("state-dir"))?;
        let Some(bytes) = disk::read_regular(&session_path(&state, &input.conversation_id))? else {
            return Ok(None);
        };
        let session: Session = serde_json::from_slice(&bytes)?;
        let file = state
            .join("attempts")
            .join(format!("{}.json", session.attempt_id));
        Ok(disk::read_regular(&file)?
            .map(|bytes| Ok::<_, serde_json::Error>((session, serde_json::from_slice(&bytes)?)))
            .transpose()?)
    };
    match read() {
        Ok(Some((session, record))) => hook::stop(&session.attempt_id, &record),
        _ => Decision::Allow,
    }
}

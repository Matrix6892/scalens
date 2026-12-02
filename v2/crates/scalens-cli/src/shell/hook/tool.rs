use super::super::{Result, args::Args, attempt, disk};
use scalens_core::domain::{
    attempt::profile::utc_rfc3339,
    hook::{Decision, Delegate, Policy, PostToolUseInput, PreToolUseInput, ToolCall},
};
use serde_json::{Value, json};
use std::{
    env,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

fn is_delegate_name(name: &str) -> bool {
    name == "delegate_task"
        || name
            .strip_suffix("delegate_task")
            .is_some_and(|prefix| prefix.ends_with(['_', ':', '/', '.']))
}

fn nested_args(args: &Value) -> std::result::Result<Value, String> {
    for key in [
        "Arguments",
        "arguments",
        "args",
        "input",
        "ToolArguments",
        "toolArguments",
    ] {
        if let Some(value) = args.get(key) {
            return match value {
                Value::Object(_) => Ok(value.clone()),
                Value::String(raw) => match serde_json::from_str::<Value>(raw) {
                    Ok(parsed) if parsed.is_object() => Ok(parsed),
                    _ => Err(format!(
                        "Malformed delegate_task payload: {key} must be a JSON object"
                    )),
                },
                Value::Null => Ok(Value::Null),
                Value::Bool(_) | Value::Number(_) | Value::Array(_) => Err(format!(
                    "Malformed delegate_task payload: {key} must be an object"
                )),
            };
        }
    }
    Ok(Value::Null)
}

fn extract_delegate(call: &ToolCall<Value>) -> Option<std::result::Result<Delegate, String>> {
    let args = call.args.as_ref().unwrap_or(&Value::Null);
    let direct = is_delegate_name(&call.name);
    if !direct {
        if !matches!(
            call.name.as_str(),
            "mcp_tool" | "mcp_tool_use" | "call_mcp_tool"
        ) {
            return None;
        }
        let explicit: Vec<&Value> = ["ToolName", "toolName", "tool_name", "name", "tool"]
            .iter()
            .filter_map(|key| args.get(key))
            .collect();
        if !explicit.is_empty() {
            if !explicit
                .iter()
                .any(|val| val.as_str().is_some_and(is_delegate_name))
            {
                return None;
            }
        } else {
            let probe = nested_args(args).unwrap_or(Value::Null);
            let looks_like_delegate = [args, &probe].iter().any(|v| v.get("task").is_some())
                && [args, &probe].iter().any(|v| v.get("target").is_some());
            if !looks_like_delegate {
                return None;
            }
        }
    }
    let nested = match nested_args(args) {
        Ok(value) => value,
        Err(reason) => return Some(Err(reason)),
    };
    Some(delegate([
        &nested,
        args,
        nested.get("target").unwrap_or(&Value::Null),
        args.get("target").unwrap_or(&Value::Null),
    ]))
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
        role: text_arg(&sources, "role")?,
        task: text_arg(&[nested, args], "task")?,
        has_reasoning_effort: reasoning.is_some(),
        effort,
    })
}

fn policy(args: &Args, state: &Path) -> Result<Vec<String>> {
    let mut denied = disk::read_unshared_regular(&state.join("hook-policy.json"))?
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
    let bytes = disk::read_unshared_regular(&state.join("privacy-terms.txt"))?.unwrap_or_default();
    Ok(std::str::from_utf8(&bytes)?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

pub(super) fn pre_tool(input: PreToolUseInput<Value>, args: &Args) -> Decision {
    let Some(parsed) = extract_delegate(&input.tool_call) else {
        return Decision::Allow;
    };
    let delegate = match parsed {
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

fn error_flag(error: Option<&Value>) -> bool {
    match error {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Number(_) | Value::Array(_) | Value::Object(_)) => true,
    }
}

pub(super) fn post_tool(input: PostToolUseInput<Value, Value>, args: &Args) -> Result<()> {
    let Some(parsed) = extract_delegate(&input.tool_call) else {
        return Ok(());
    };
    let delegate = parsed?;
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let row = json!({
        "ts": utc_rfc3339(attempt::now()?)?,
        "conversation_id": input.conversation_id,
        "tool_id": input.tool_call.id,
        "provider": delegate.provider,
        "model": delegate.model,
        "effort": delegate.effort,
        "error": error_flag(input.error.as_ref()),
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
    disk::check_unshared_regular(&path)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&path)?;
    let opened = file.metadata()?;
    let current = disk::check_unshared_regular(&path)?.ok_or("missing hook audit file")?;
    if !opened.is_file()
        || opened.nlink() != 1
        || (opened.dev(), opened.ino()) != (current.dev(), current.ino())
    {
        return Err("hook audit file changed before append".into());
    }
    file.write_all(row)?;
    Ok(())
}

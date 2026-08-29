//! Exact, read-only Codex Luna Worker dispatch with durable attestation.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::tempdir;
use thiserror::Error;
use walkdir::WalkDir;

use super::process;
use super::{read_file, sha256, sha256_file, write_json_new};

pub const MODEL: &str = "gpt-5.6-luna";
pub const CODEX_VERSION: &str = "0.148.0";
pub const RUNNER_VERSION: &str = "orch-native-luna-rust-v1";

const MAX_INPUT: u64 = 64 * 1024 * 1024;
const PROVIDER_OVERRIDE_ENV: &[&str] = &[
    "OPENAI_API_KEY",
    "OPENAI_API_BASE",
    "OPENAI_BASE_URL",
    "OPENAI_ORG_ID",
    "OPENAI_ORGANIZATION",
    "OPENAI_PROJECT_ID",
    "AZURE_OPENAI_API_KEY",
    "AZURE_OPENAI_ENDPOINT",
    "CODEX_API_KEY",
    "CODEX_MODEL",
    "CODEX_OSS_PROVIDER",
    "OLLAMA_HOST",
    "LMSTUDIO_BASE_URL",
];

#[derive(Debug, Error)]
#[error("{0}")]
pub struct LunaError(String);

fn error(message: impl Into<String>) -> LunaError {
    LunaError(message.into())
}

#[derive(Clone, Debug)]
pub struct DispatchRequest {
    pub packet: PathBuf,
    pub context: PathBuf,
    pub skills: Vec<PathBuf>,
    pub gate_bundle: PathBuf,
    pub prompt: PathBuf,
    pub output_schema: PathBuf,
    pub parent_packet_digest: String,
    pub receipt: PathBuf,
    pub reasoning: String,
    pub timeout: Duration,
    pub sessions_root: PathBuf,
    pub codex_binary: PathBuf,
}

#[derive(Debug)]
struct ExecEvidence {
    thread_id: String,
    usage: Value,
    last_agent_message: String,
}

#[derive(Debug)]
struct RolloutEvidence {
    model_provider: String,
    sandbox: String,
    approval_policy: String,
    usage: Value,
    credits: Value,
    rollout_sha256: String,
}

pub fn dispatch(request: &DispatchRequest) -> Result<Value, LunaError> {
    if request.skills.is_empty() {
        return Err(error("at least one frozen skill is required"));
    }
    if request.timeout.is_zero() {
        return Err(error("timeout must be positive"));
    }
    require_digest(&request.parent_packet_digest, "parent_packet_digest")?;
    let files = [
        ("packet", &request.packet, true),
        ("context", &request.context, false),
        ("gate_bundle", &request.gate_bundle, true),
        ("prompt", &request.prompt, false),
        ("output_schema", &request.output_schema, true),
    ];
    let mut bytes = BTreeMap::new();
    for (name, path, json_object) in files {
        let canonical = regular_file(path, name)?;
        let content = read_file(&canonical, MAX_INPUT, name).map_err(error)?;
        if json_object {
            require_json_object(&content, name)?;
        }
        bytes.insert(name, (canonical, content));
    }
    let skills = request
        .skills
        .iter()
        .map(|path| {
            let path = regular_file(path, "skill")?;
            let content = read_file(&path, MAX_INPUT, "skill").map_err(error)?;
            if content.iter().all(u8::is_ascii_whitespace) {
                return Err(error("frozen skills must be non-empty"));
            }
            Ok((path, content))
        })
        .collect::<Result<Vec<_>, LunaError>>()?;
    for name in ["prompt", "context"] {
        if bytes[name].1.iter().all(u8::is_ascii_whitespace) {
            return Err(error("prompt and context must be non-empty"));
        }
    }
    validate_reasoning(&request.reasoning)?;
    let effective_prompt = build_prompt(&bytes, &skills)?;

    let version = checked_run(
        &request.codex_binary,
        &[OsString::from("--version")],
        &[],
        request.timeout,
    )?;
    if text(&version.stdout, "codex version")?.trim() != format!("codex-cli {CODEX_VERSION}") {
        return Err(error("Codex CLI version does not match the frozen route"));
    }
    let login = checked_run(
        &request.codex_binary,
        &[OsString::from("login"), OsString::from("status")],
        &[],
        request.timeout,
    )?;
    let login_lines = [login.stdout.as_slice(), login.stderr.as_slice()]
        .into_iter()
        .filter_map(|raw| {
            let value = String::from_utf8_lossy(raw).trim().to_owned();
            (!value.is_empty()).then_some(value)
        })
        .collect::<Vec<_>>();
    if login_lines != ["Logged in using ChatGPT"] {
        return Err(error("Codex is not authenticated through ChatGPT"));
    }

    let skill_digests = skills
        .iter()
        .map(|(_, content)| sha256(content))
        .collect::<Vec<_>>();
    let bindings = json!({
        "packet_digest": sha256(&bytes["packet"].1),
        "context_digest": sha256(&bytes["context"].1),
        "skill_digest": sha256(&serde_json::to_vec(&skill_digests).map_err(|cause| error(cause.to_string()))?),
        "gate_bundle_digest": sha256(&bytes["gate_bundle"].1),
        "prompt_digest": sha256(&bytes["prompt"].1),
        "effective_prompt_digest": sha256(effective_prompt.as_bytes()),
        "output_schema_digest": sha256(&bytes["output_schema"].1),
        "parent_packet_digest": request.parent_packet_digest,
    });

    let workspace =
        tempdir().map_err(|cause| error(format!("cannot create Worker cell: {cause}")))?;
    let control =
        tempdir().map_err(|cause| error(format!("cannot create control directory: {cause}")))?;
    let before = snapshot(workspace.path())?;
    let result_path = control.path().join("result.json");
    let command = codex_args(
        workspace.path(),
        &bytes["output_schema"].0,
        &result_path,
        &request.reasoning,
    );
    let completed = checked_run(
        &request.codex_binary,
        &command,
        effective_prompt.as_bytes(),
        request.timeout,
    )?;
    let exec = parse_exec_events(text(&completed.stdout, "Codex JSONL")?)?;
    let result_bytes =
        read_file(&result_path, MAX_INPUT, "structured final result").map_err(error)?;
    let result = require_json_object(&result_bytes, "structured final result")?;
    let streamed: Value = serde_json::from_str(&exec.last_agent_message)
        .map_err(|cause| error(format!("streamed final result is not JSON: {cause}")))?;
    if streamed != result {
        return Err(error("streamed and persisted final results differ"));
    }
    let matches = WalkDir::new(&request.sessions_root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.starts_with("rollout-")
                    && name.ends_with(&format!("-{}.jsonl", exec.thread_id))
            })
        })
        .map(|entry| entry.into_path())
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(error(
            "dispatch does not resolve to exactly one durable rollout",
        ));
    }
    let rollout = attest_rollout(
        &matches[0],
        &exec.thread_id,
        workspace.path(),
        &request.reasoning,
    )?;
    if snapshot(workspace.path())? != before {
        return Err(error("Luna changed the disposable read-only Worker cell"));
    }
    let scrubbed = PROVIDER_OVERRIDE_ENV
        .iter()
        .filter(|key| std::env::var_os(key).is_some())
        .copied()
        .collect::<Vec<_>>();
    let receipt = json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "attested",
        "dispatch": {
            "thread_id": exec.thread_id,
            "model": MODEL,
            "reasoning_effort": request.reasoning,
            "cli_version": CODEX_VERSION,
            "auth_route": "chatgpt",
            "model_provider": rollout.model_provider,
            "sandbox": rollout.sandbox,
            "approval_policy": rollout.approval_policy,
        },
        "bindings": bindings,
        "evidence": {
            "rollout_path": matches[0].canonicalize().map_err(|cause| error(cause.to_string()))?,
            "rollout_sha256": rollout.rollout_sha256,
            "stdout_sha256": sha256(&completed.stdout),
            "stderr_sha256": sha256(&completed.stderr),
            "provider_override_keys_scrubbed": scrubbed,
            "workspace_unchanged": true,
            "usage": rollout.usage,
            "terminal_usage": exec.usage,
            "credits": rollout.credits,
        },
        "result": result,
    });
    write_json_new(&request.receipt, &receipt).map_err(error)?;
    Ok(receipt)
}

fn codex_args(workspace: &Path, schema: &Path, result: &Path, effort: &str) -> Vec<OsString> {
    vec![
        "exec".into(),
        "--model".into(),
        MODEL.into(),
        "--config".into(),
        format!("model_reasoning_effort=\"{effort}\"").into(),
        "--config".into(),
        "approval_policy=\"never\"".into(),
        "--sandbox".into(),
        "read-only".into(),
        "--ignore-user-config".into(),
        "--ignore-rules".into(),
        "--output-schema".into(),
        schema.as_os_str().to_owned(),
        "--output-last-message".into(),
        result.as_os_str().to_owned(),
        "--json".into(),
        "--cd".into(),
        workspace.as_os_str().to_owned(),
        "--skip-git-repo-check".into(),
        "-".into(),
    ]
}

fn build_prompt(
    files: &BTreeMap<&str, (PathBuf, Vec<u8>)>,
    skills: &[(PathBuf, Vec<u8>)],
) -> Result<String, LunaError> {
    let mut sections = vec![
        text(&files["prompt"].1, "prompt")?.to_owned(),
        format!(
            "# Frozen Work Packet\n{}",
            text(&files["packet"].1, "packet")?
        ),
        format!(
            "# Frozen context\n{}",
            text(&files["context"].1, "context")?
        ),
    ];
    for (index, (_, content)) in skills.iter().enumerate() {
        sections.push(format!(
            "# Frozen skill contract {}\n{}",
            index + 1,
            text(content, "skill")?
        ));
    }
    Ok(sections.join("\n\n"))
}

fn checked_run(
    binary: &Path,
    args: &[OsString],
    input: &[u8],
    timeout: Duration,
) -> Result<process::ProcessOutput, LunaError> {
    let result = process::run(binary, args, input, timeout, PROVIDER_OVERRIDE_ENV)
        .map_err(|cause| error(cause.to_string()))?;
    if result.timed_out {
        return Err(error(format!(
            "command timed out after {}s",
            timeout.as_secs()
        )));
    }
    if result.return_code != 0 {
        return Err(error(format!(
            "command failed with exit {}; stderr_sha256={}",
            result.return_code,
            sha256(&result.stderr)
        )));
    }
    Ok(result)
}

fn parse_exec_events(stdout: &str) -> Result<ExecEvidence, LunaError> {
    let events = parse_jsonl(stdout.as_bytes(), "Codex JSONL")?;
    let thread_ids = events
        .iter()
        .filter(|event| event["type"] == "thread.started")
        .filter_map(|event| event["thread_id"].as_str().map(str::to_owned))
        .collect::<BTreeSet<_>>();
    let completed = events
        .iter()
        .filter(|event| event["type"] == "turn.completed")
        .collect::<Vec<_>>();
    if thread_ids.len() != 1 || completed.len() != 1 {
        return Err(error(
            "Codex JSONL lacks one dispatch identity or terminal turn",
        ));
    }
    if events
        .iter()
        .any(|event| matches!(event["type"].as_str(), Some("turn.failed" | "error")))
    {
        return Err(error("Codex JSONL contains a failed turn"));
    }
    let usage = completed[0]["usage"].clone();
    require_nonnegative_object(&usage, "Codex terminal usage")?;
    let last_agent_message = events
        .iter()
        .filter(|event| {
            event["type"] == "item.completed" && event["item"]["type"] == "agent_message"
        })
        .filter_map(|event| event["item"]["text"].as_str())
        .next_back()
        .ok_or_else(|| error("Codex JSONL has no final agent message"))?
        .to_owned();
    Ok(ExecEvidence {
        thread_id: thread_ids.into_iter().next().expect("one id"),
        usage,
        last_agent_message,
    })
}

fn attest_rollout(
    path: &Path,
    thread_id: &str,
    workspace: &Path,
    effort: &str,
) -> Result<RolloutEvidence, LunaError> {
    let raw = read_file(path, 1024 * 1024 * 1024, "rollout").map_err(error)?;
    let events = parse_jsonl(&raw, "rollout")?;
    let metadata = events
        .iter()
        .find(|event| event["type"] == "session_meta" && event["payload"]["id"] == thread_id)
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable session identity"))?;
    let context = events
        .iter()
        .rev()
        .find(|event| event["type"] == "turn_context")
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable turn context"))?;
    let token = events
        .iter()
        .rev()
        .find(|event| {
            event["type"] == "event_msg"
                && event["payload"]["type"] == "token_count"
                && event["payload"]["rate_limits"]["credits"].is_object()
        })
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable usage or credit evidence"))?;
    if metadata.get("cli_version").and_then(Value::as_str) != Some(CODEX_VERSION)
        || metadata.get("model_provider").and_then(Value::as_str) != Some("openai")
    {
        return Err(error("rollout CLI or provider identity differs from route"));
    }
    let cwd = metadata
        .get("cwd")
        .and_then(Value::as_str)
        .ok_or_else(|| error("rollout cwd is missing"))?;
    if Path::new(cwd)
        .canonicalize()
        .map_err(|cause| error(cause.to_string()))?
        != workspace
            .canonicalize()
            .map_err(|cause| error(cause.to_string()))?
    {
        return Err(error("rollout cwd is not the disposable Worker cell"));
    }
    if context.get("model").and_then(Value::as_str) != Some(MODEL)
        || context.get("effort").and_then(Value::as_str) != Some(effort)
        || context.get("approval_policy").and_then(Value::as_str) != Some("never")
        || context
            .get("sandbox_policy")
            .and_then(|value| value.get("type"))
            .and_then(Value::as_str)
            != Some("read-only")
    {
        return Err(error(
            "rollout model, reasoning or containment differs from route",
        ));
    }
    if !events
        .iter()
        .any(|event| event["type"] == "event_msg" && event["payload"]["type"] == "task_complete")
    {
        return Err(error("rollout has no terminal task_complete event"));
    }
    let usage = token
        .get("info")
        .and_then(|value| value.get("total_token_usage"))
        .cloned()
        .ok_or_else(|| error("rollout token usage is missing"))?;
    require_nonnegative_object(&usage, "rollout token usage")?;
    let object = usage.as_object().expect("validated object");
    for key in ["input_tokens", "output_tokens", "total_tokens"] {
        if !object.contains_key(key) {
            return Err(error("rollout token usage is incomplete"));
        }
    }
    let credits = token["rate_limits"]["credits"].clone();
    if credits["has_credits"] != false || credits["unlimited"] != false || credits["balance"] != "0"
    {
        return Err(error(
            "rollout usage credits are enabled, nonzero, or unknown",
        ));
    }
    Ok(RolloutEvidence {
        model_provider: "openai".into(),
        sandbox: "read-only".into(),
        approval_policy: "never".into(),
        usage,
        credits,
        rollout_sha256: sha256(&raw),
    })
}

fn parse_jsonl(bytes: &[u8], label: &str) -> Result<Vec<Value>, LunaError> {
    text(bytes, label)?
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            let value: Value = serde_json::from_str(line)
                .map_err(|cause| error(format!("malformed {label} line {}: {cause}", index + 1)))?;
            if !value.is_object() {
                return Err(error(format!(
                    "{label} line {} is not an object",
                    index + 1
                )));
            }
            Ok(value)
        })
        .collect()
}

fn require_nonnegative_object(value: &Value, label: &str) -> Result<(), LunaError> {
    let object = value
        .as_object()
        .ok_or_else(|| error(format!("{label} is missing or invalid")))?;
    if object.values().any(|value| value.as_u64().is_none()) {
        return Err(error(format!("{label} is missing or invalid")));
    }
    Ok(())
}

fn snapshot(root: &Path) -> Result<Vec<(String, String)>, LunaError> {
    let mut result = WalkDir::new(root)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .map(|entry| {
            let entry =
                entry.map_err(|cause| error(format!("cannot inspect Worker cell: {cause}")))?;
            let relative = entry
                .path()
                .strip_prefix(root)
                .map_err(|cause| error(cause.to_string()))?
                .to_string_lossy()
                .into_owned();
            let state = if entry.file_type().is_dir() {
                "dir".into()
            } else if entry.file_type().is_file() {
                sha256_file(entry.path()).map_err(error)?
            } else {
                return Err(error("Worker cell contains a non-file entry"));
            };
            Ok((relative, state))
        })
        .collect::<Result<Vec<_>, LunaError>>()?;
    result.sort();
    Ok(result)
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, LunaError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!("{label} must not be a symlink")));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} file does not exist: {cause}")))?;
    if !path.is_file() {
        return Err(error(format!("{label} must be a regular file")));
    }
    Ok(path)
}

fn require_json_object(bytes: &[u8], label: &str) -> Result<Value, LunaError> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|cause| error(format!("{label} is not valid JSON: {cause}")))?;
    if !value.is_object() {
        return Err(error(format!("{label} must be a JSON object")));
    }
    Ok(value)
}

fn require_digest(value: &str, label: &str) -> Result<(), LunaError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(error(format!("{label} must be a lowercase SHA-256 digest")))
    }
}

fn validate_reasoning(value: &str) -> Result<(), LunaError> {
    if matches!(value, "low" | "medium" | "high" | "xhigh" | "max") {
        Ok(())
    } else {
        Err(error("unsupported Luna reasoning effort"))
    }
}

fn text<'a>(bytes: &'a [u8], label: &str) -> Result<&'a str, LunaError> {
    std::str::from_utf8(bytes).map_err(|cause| error(format!("{label} is not UTF-8: {cause}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasoning_and_parent_digest_fail_closed() {
        assert!(validate_reasoning("max").is_ok());
        assert!(validate_reasoning("ultra").is_err());
        assert!(require_digest(&"a".repeat(64), "parent").is_ok());
        assert!(require_digest("not-a-digest", "parent").is_err());
    }

    #[test]
    fn exec_stream_requires_one_terminal_identity() {
        let stream = concat!(
            "{\"type\":\"thread.started\",\"thread_id\":\"t1\"}\n",
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"{}\"}}\n",
            "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}\n"
        );
        let evidence = parse_exec_events(stream).unwrap();
        assert_eq!(evidence.thread_id, "t1");
        assert!(parse_exec_events("{\"type\":\"turn.completed\",\"usage\":{}}\n").is_err());
    }
}

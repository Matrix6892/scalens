mod support;
#[path = "hooks_qa_regressions/state.rs"]
mod state;

use scalens_core::domain::{kickoff, types::InputDigest};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Stdio},
};
use support::Result;
use tempfile::tempdir;

fn cli(p: &Path, args: &[&str], expected: i32) -> Result<Value> {
    support::cli(p, args, expected)
}

fn start_hook(p: &Path, event: &str, args: &[&str], input: &Value) -> Result<Child> {
    let mut cmd = support::command(p);
    cmd.env_remove("SCALENS_CANONICAL_STATE_DIR")
        .args(["hook", event, "--state-dir", "state", "--json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(input)?)?;
    Ok(child)
}

fn hook_output(child: Child) -> Result<Value> {
    let out = child.wait_with_output()?;
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn hook(p: &Path, event: &str, args: &[&str], input: &Value) -> Result<Value> {
    hook_output(start_hook(p, event, args, input)?)
}

fn tool(name: &str, args: Value) -> Value {
    json!({
        "toolCall": {"id": "call-1", "name": name, "args": args},
        "cwd": ".",
        "conversationId": "conv",
        "modelName": "host-model"
    })
}

#[test]
fn qa01_and_qa08_kickoff_defaults_to_ambition_and_hashes_top_monoliths() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::write(p.join("core.rs"), "// line\n".repeat(351))?;
    let args = ["kickoff", "--project", ".", "--state-dir", "state", "--open-attempt"];
    let first = cli(p, &args, 0)?;
    assert_eq!(first["mode"], "ambition");
    let rec = cli(
        p,
        &["attempt", "status", "--attempt-id", first["attempt_id"].as_str().unwrap(), "--state-dir", "state"],
        0,
    )?;
    assert_eq!(rec["task_class"], "ambition-stage0");

    fs::write(p.join("core.rs"), "// line\n".repeat(700))?;
    let second = cli(p, &args, 0)?;
    assert_eq!(second["scan_summary"]["top_monoliths"][0]["loc"], 700);
    assert_ne!(first["input_sha256"], second["input_sha256"]);
    assert_ne!(first["attempt_id"], second["attempt_id"]);
    Ok(())
}

#[test]
fn qa02_stop_detects_open_wave_started_after_native_activation() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let project = p.file_name().unwrap().to_str().unwrap();
    let trigger = json!({"lastUserInput": "«$scalens Амбициозно» — ускорь ядро", "cwd": p});
    assert!(hook(p, "pre-invocation", &[], &trigger)?.get("injectSteps").is_some());

    let packet = kickoff::packet("wave-normal".parse()?, InputDigest::hash(b"wave"), None, None)?;
    fs::write(p.join("wave.json"), serde_json::to_vec(&packet)?)?;
    cli(
        p,
        &["attempt", "start", "--state-dir", "state", "--packet", "wave.json", "--project", project, "--task-class", "wave"],
        0,
    )?;

    let stop = json!({"fullyIdle": true, "terminationReason": "NO_TOOL_CALL"});
    let res = hook(p, "stop", &["--enforce-close"], &stop)?;
    assert_eq!(res["decision"], "continue");
    assert!(res["reason"].as_str().unwrap().contains("wave-normal"));

    cli(
        p,
        &["attempt", "finish", "--state-dir", "state", "--attempt-id", "wave-normal", "--outcome", "falsified_honest"],
        0,
    )?;
    assert_eq!(hook(p, "stop", &["--enforce-close"], &stop)?, json!({"decision": "allow"}));

    // Unrelated project wave must not block this session.
    let other = kickoff::packet("other-wave".parse()?, InputDigest::hash(b"other"), None, None)?;
    fs::write(p.join("other.json"), serde_json::to_vec(&other)?)?;
    cli(
        p,
        &["attempt", "start", "--state-dir", "state", "--packet", "other.json", "--project", "unrelated-repo", "--task-class", "wave"],
        0,
    )?;
    assert_eq!(hook(p, "stop", &["--enforce-close"], &stop)?, json!({"decision": "allow"}));
    Ok(())
}

#[test]
fn qa03_qa04_qa07_pre_and_post_tool_cover_admit_call_mcp_tool_and_unrelated_wrappers() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();

    // QA-07: Explicitly named unrelated wrapped tool with task/target fields must be allowed.
    let unrelated = tool(
        "mcp_tool",
        json!({"toolName": "update_ticket", "arguments": {"task": {"title": "Index"}, "target": "board"}}),
    );
    assert_eq!(hook(p, "pre-tool", &[], &unrelated)?, json!({"decision": "allow"}));

    // QA-03: Dead endpoints (FC-17) and Terra without max effort (FC-31) must be denied by preflight.
    let dead = tool(
        "call_mcp_tool",
        json!({"ServerName": "t3-code", "ToolName": "delegate_task", "Arguments": {"task": "Check fixture.", "target": {"model": "opencode/step-5-preview"}}}),
    );
    let dead_out = hook(p, "pre-tool", &[], &dead)?;
    assert_eq!(dead_out["decision"], "deny");
    assert!(dead_out["reason"].as_str().unwrap().starts_with("FC-17"));

    let terra_low = tool(
        "delegate_task",
        json!({"task": "Check fixture.", "target": {"model": "terra-4", "options": {"reasoningEffort": "high"}}}),
    );
    let terra_out = hook(p, "pre-tool", &[], &terra_low)?;
    assert_eq!(terra_out["decision"], "deny");
    assert!(terra_out["reason"].as_str().unwrap().starts_with("FC-31"));

    let terra_max = tool(
        "delegate_task",
        json!({"task": "Check fixture.", "target": {"model": "terra-4", "options": {"reasoningEffort": "max"}}}),
    );
    assert_eq!(hook(p, "pre-tool", &[], &terra_max)?, json!({"decision": "allow"}));

    // QA-04: Default Antigravity call_mcp_tool format writes audit row in post-tool.
    let mut call_mcp = tool(
        "call_mcp_tool",
        json!({"ServerName": "t3-code", "ToolName": "delegate_task", "Arguments": {"task": "Review the public fixture.", "target": {"providerInstanceId": "fixture", "model": "local"}}}),
    );
    assert_eq!(hook(p, "pre-tool", &[], &call_mcp)?, json!({"decision": "allow"}));
    assert_eq!(hook(p, "post-tool", &[], &call_mcp)?, json!({}));
    let path = p.join("state/hooks/dispatch-log.jsonl");
    let log = fs::read_to_string(&path)?;
    assert_eq!(log.lines().count(), 1);
    let row: Value = serde_json::from_str(log.trim())?;
    assert_eq!(row["provider"], "fixture");
    assert_eq!(row["model"], "local");
    assert_eq!(row["error"], false);
    let errors = [
        (Value::Null, false),
        (json!(false), false),
        (json!(true), true),
        (json!(" \t"), false),
        (json!("Review the public fixture."), true),
        (json!({"message": "Review the public fixture."}), true),
        (json!([]), true),
        (json!(0), true),
    ];
    for (error, _) in &errors {
        call_mcp["error"] = error.clone();
        assert_eq!(hook(p, "post-tool", &[], &call_mcp)?, json!({}));
    }
    let log = fs::read_to_string(path)?;
    assert!(!log.contains("Review the public fixture."));
    assert_eq!(log.lines().count(), errors.len() + 1);
    for (line, (_, expected)) in log.lines().skip(1).zip(errors) {
        let row: Value = serde_json::from_str(line)?;
        assert_eq!(row["provider"], "fixture");
        assert_eq!(row["model"], "local");
        assert_eq!(row["error"], expected);
    }
    Ok(())
}

#[test]
fn qa05_and_qa06_repeat_trigger_after_baseline_change_and_zero_based_readonly() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let a = json!({"lastUserInput": "«$scalens Амбициозно» — ускорь ядро", "cwd": p});
    let b = json!({"lastUserInput": "$scalens ambitious: measure B", "cwd": p, "invocationNum": 0});

    assert!(hook(p, "pre-invocation", &[], &a)?.get("injectSteps").is_some());
    let marker_path = fs::read_dir(p.join("state/hooks"))?.next().unwrap()?.path();
    let first_id = serde_json::from_slice::<Value>(&fs::read(&marker_path)?)?["attempt_id"]
        .as_str()
        .unwrap()
        .to_owned();
    cli(
        p,
        &["attempt", "finish", "--state-dir", "state", "--attempt-id", &first_id, "--outcome", "falsified_honest"],
        0,
    )?;
    assert!(hook(p, "pre-invocation", &[], &b)?.get("injectSteps").is_some());
    // Repeating A after B and a coverage change must open a fresh turn-scoped attempt cleanly.
    assert!(hook(p, "pre-invocation", &[], &a)?.get("injectSteps").is_some());
    let third_id = serde_json::from_slice::<Value>(&fs::read(&marker_path)?)?["attempt_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(first_id, third_id);

    // Intervening non-empty normal prompt resets dedup so repeating A again re-triggers cleanly.
    let normal = json!({"lastUserInput": "thanks, continue", "cwd": p});
    assert_eq!(hook(p, "pre-invocation", &[], &normal)?, json!({}));
    assert!(hook(p, "pre-invocation", &[], &a)?.get("injectSteps").is_some());

    // QA-06: Read-only fallback injects ONLY at invocationNum 0 (and not 1 or 2).
    let ro = p.join("ro-state");
    fs::create_dir(&ro)?;
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o500))?;
    let ro_effective = tempfile::NamedTempFile::new_in(&ro).is_err();
    if !ro_effective {
        fs::remove_dir(&ro)?;
        fs::write(&ro, [])?;
    }
    let run_ro = |n: u64| -> Result<Value> {
        let mut cmd = support::command(p);
        cmd.env_remove("SCALENS_CANONICAL_STATE_DIR")
            .args(["hook", "pre-invocation", "--state-dir", "ro-state", "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        let payload = json!({"lastUserInput": "$scalens ambitious", "cwd": p, "invocationNum": n});
        child.stdin.take().unwrap().write_all(&serde_json::to_vec(&payload)?)?;
        let out = child.wait_with_output()?;
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        Ok(serde_json::from_slice(&out.stdout)?)
    };
    let r0 = run_ro(0);
    let r1 = run_ro(1);
    let r2 = run_ro(2);
    if ro_effective {
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o700))?;
    } else {
        fs::remove_file(&ro)?;
    }
    assert!(r0?.get("injectSteps").is_some());
    assert_eq!(r1?, json!({}));
    assert_eq!(r2?, json!({}));
    Ok(())
}

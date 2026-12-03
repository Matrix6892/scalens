mod support;

use scalens_core::domain::{kickoff, types::InputDigest};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::{Child, Stdio},
    time::Instant,
};
use support::Result;
use tempfile::tempdir;

fn cli(p: &Path, args: &[&str], expected: i32) -> Result<Value> {
    support::cli(p, args, expected)
}

fn hook_child(p: &Path, event: &str, args: &[&str], input: &Value) -> Result<Child> {
    let mut command = support::command(p);
    command
        .env_remove("SCALENS_CANONICAL_STATE_DIR")
        .env("SCALENS_DENY_PROVIDERS", "env-blocked")
        .args(["hook", event, "--state-dir", "state", "--json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    child.stdin.take().unwrap().write_all(&serde_json::to_vec(input)?)?;
    Ok(child)
}

fn reply(child: Child) -> Result<Value> {
    let output = child.wait_with_output()?;
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn hook(p: &Path, event: &str, args: &[&str], input: &Value) -> Result<Value> {
    reply(hook_child(p, event, args, input)?)
}

fn prompt(p: &Path, conversation: &str, text: &str, invocation: u32) -> Value {
    json!({
        "conversationId": conversation, "workspacePaths": [p], "cwd": p,
        "modelName": "gpt-test", "lastUserInput": text, "invocationNum": invocation,
    })
}

fn step(output: &Value) -> &Value {
    &output["injectSteps"][0]["systemMessage"]
}

fn tool(name: &str, args: Value) -> Value {
    json!({
        "toolCall": {"id":"tool-1","name":name,"args":args},
        "cwd":".","conversationId":"conversation","modelName":"host-model"
    })
}

#[test]
fn kickoff_freezes_baseline_and_reuses_real_attempt() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let project = p.file_name().unwrap().to_str().unwrap();
    fs::write(p.join("big.rs"), "// line\n".repeat(351))?;
    fs::write(p.join("Cargo.toml"), "[workspace]\n")?;
    fs::create_dir(p.join("state"))?;
    let row = json!({"project":project,"model":"gpt-test","effort":"high","role":"reviewer",
        "outcome":"failed","failure_class":"FC-4"});
    fs::write(p.join("state/events.jsonl"), format!("{row}\n"))?;
    let args = [
        "kickoff", "--project", ".", "--state-dir", "state", "--mode", "ambition",
        "--coordinator", "coordinator", "--model", "gpt-test", "--effort", "high",
        "--attempt-id", "frozen", "--open-attempt",
    ];
    let out = cli(p, &args, 0)?;
    assert_eq!(out["project"], project);
    assert_eq!(out["mode"], "ambition");
    assert_eq!(out["attempt_opened"], true);
    assert_eq!(out["admission"]["admitted"], true);
    assert_eq!(out["scan_summary"]["top_monoliths"], json!([{"path":"big.rs","loc":351}]));
    assert_eq!(out["coverage_summary"], json!({"rows":1,"complete_attribution":0,"unknown_fc_count":1}));
    let digest = kickoff::Baseline::new(
        project,
        kickoff::Scan {
            files: 3,
            monoliths: [("big.rs".into(), 351)].into(),
        }
        .into(),
        kickoff::CoverageSummary {
            rows: 1,
            complete_attribution: 0,
            unknown_fc_count: 1,
        },
    )?
    .input_sha256;
    assert_eq!(out["input_sha256"], digest.as_str());
    assert!(out["close_command"].as_str().unwrap().contains("--coordinator 'coordinator'"));
    let path = p.join("state/attempts/frozen.json");
    let original = fs::read(&path)?;
    let status = ["attempt", "status", "--attempt-id", "frozen", "--state-dir", "state"];
    let record = cli(p, &status, 0)?;
    assert_eq!(record["task_class"], "ambition-stage0");
    assert_eq!(record["status"], "started");
    assert_eq!(record["input_sha256"], digest.as_str());
    assert_eq!(cli(p, &args, 0)?, out);
    fs::write(p.join("new.txt"), "new baseline")?;
    cli(p, &args, 2)?;
    assert_eq!(fs::read(path)?, original);
    let args = ["kickoff", "--project", ".", "--state-dir", "state", "--model", "deepseek-test"];
    let blocked = cli(p, &args, 0)?;
    assert_eq!(blocked["admission"]["block_reason"], "BLOCKED_PRIVACY");
    assert_eq!(blocked["attempt_opened"], false);
    Ok(())
}

#[test]
fn normal_prompt_is_a_fast_noop() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut samples = Vec::new();
    let input = prompt(p, "conversation", "Explain $scalens ambitious", 1);
    for _ in 0..15 {
        let start = Instant::now();
        assert_eq!(hook(p, "pre-invocation", &[], &input)?, json!({}));
        samples.push(start.elapsed());
    }
    samples.sort_unstable();
    eprintln!("no-op process latency (15 runs), median {:?}, max {:?}", samples[7], samples[14]);
    assert!(samples[7].as_millis() < 10, "samples: {samples:?}");
    assert!(!p.join("state").exists());
    Ok(())
}

#[test]
fn trigger_injects_frozen_receipt_once_and_opens_attempt() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut samples = Vec::new();
    for text in ["«$scalens Амбициозно»", "scalens амбициозно", "$scalens ambitious"] {
        let mut input = prompt(p, "conversation", text, 1);
        input["cwd"] = Value::Null;
        let start = Instant::now();
        let result = hook(p, "pre-invocation", &[], &input)?;
        samples.push(start.elapsed());
        assert!(step(&result).get("metadata").is_none());
        let message = step(&result)["systemMessage"].as_str().unwrap();
        for item in [
            "[Scalens v3.2 · attempt=", "do not run a second kickoff", "AT_CEILING",
            "EXTREME_HEADROOM", "50,000x", "Frozen baseline", "attempt finish",
        ] {
            assert!(message.contains(item), "{message}");
        }
        let marker: Value =
            serde_json::from_slice(&fs::read(p.join("state/hooks/conversation.json"))?)?;
        let id = marker["attempt_id"].as_str().unwrap();
        assert!(p.join(format!("state/attempts/{id}.json")).is_file());
        input["invocationNum"] = json!(2);
        assert_eq!(hook(p, "pre-invocation", &[], &input)?, json!({}));
    }
    eprintln!("first-trigger process latency on fixture: {samples:?}");
    let input = prompt(p, "markdown", "$scalens ambitious", 1);
    let result = hook(p, "pre-invocation", &["--emit-user-markdown"], &input)?;
    let markdown = step(&result)["metadata"]["user_markdown"].as_str().unwrap();
    assert!(markdown.contains("**Scalens v3.2 Active (Ambition Engine v2)** · `attempt="));
    Ok(())
}

#[test]
fn read_only_hooks_use_invocation_number_and_concurrent_calls_deduplicate() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let hooks = p.join("state/hooks");
    fs::create_dir_all(&hooks)?;
    fs::set_permissions(&hooks, fs::Permissions::from_mode(0o500))?;
    let read_only = tempfile::NamedTempFile::new_in(&hooks).is_err();
    if !read_only {
        // Privileged test runners can write through permission bits.
        fs::remove_dir(&hooks)?;
        fs::write(&hooks, [])?;
    }
    let mut input = prompt(p, "../escaped", "$scalens ambitious", 0);
    let first = hook(p, "pre-invocation", &[], &input);
    input["invocationNum"] = json!(1);
    let second = hook(p, "pre-invocation", &[], &input);
    if read_only {
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o700))?;
    } else {
        fs::remove_file(&hooks)?;
    }
    assert!(step(&first?)["systemMessage"].as_str().unwrap().contains("No durable attempt"));
    assert_eq!(second?, json!({}));
    assert!(!p.join("state/attempts").exists());
    let a = hook_child(p, "pre-invocation", &[], &input)?;
    let b = hook_child(p, "pre-invocation", &[], &input)?;
    let results = [reply(a)?, reply(b)?];
    assert_eq!(results.iter().filter(|out| out.get("injectSteps").is_some()).count(), 1);
    assert_eq!(fs::read_dir(hooks)?.count(), 1);
    assert!(!p.join("state/escaped.json").exists());
    Ok(())
}

#[test]
fn pre_tool_enforces_provider_policy_and_opencode_option_shape() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("state"))?;
    fs::write(
        p.join("state/hook-policy.json"),
        r#"{"deny_providers":["file-blocked"]}"#,
    )?;
    let allow = json!({"decision":"allow"});
    let read = tool("read_file", json!({}));
    assert_eq!(hook(p, "pre-tool", &[], &read)?, allow);
    for provider in ["flag-blocked", "env-blocked", "file-blocked"] {
        let args = json!({"providerInstanceId":provider,"task":"Review the fixture."});
        let input = tool("mcp_t3-code_delegate_task", args);
        let result = hook(p, "pre-tool", &["--deny-providers", "flag-blocked"], &input)?;
        assert_eq!(result["decision"], "deny");
    }
    for options in [
        json!({"reasoningEffort":"max"}),
        json!([{"id":"reasoningEffort","value":"max"}]),
    ] {
        let args = json!({"toolName":"mcp_t3-code_delegate_task","arguments":{
            "task":"Review the fixture.","target":{"providerInstanceId":"some-opencode","options":options}
        }});
        let output = hook(p, "pre-tool", &[], &tool("mcp_tool", args))?;
        assert_eq!(output["reason"], "Use options.variant instead of options.reasoningEffort on OpenCode providers");
    }
    let input = tool(
        "mcp_tool",
        json!({"task":"Review the fixture.","target":{"model":"opencode/test","options":{"variant":"max"}}}),
    );
    assert_eq!(hook(p, "pre-tool", &[], &input)?, allow);
    Ok(())
}

#[test]
fn pre_tool_blocks_private_and_flagged_briefs_in_direct_and_wrapped_calls() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("state"))?;
    fs::write(p.join("state/privacy-terms.txt"), "# test marker\nfixture-secret-term\n")?;
    for (model, text) in [
        ("deepseek/test", "Read /srv/fixtures/notes."),
        ("fixture-free", "Report on /home/fixture/review."),
        ("flint", "Compare fixture-secret-term."),
        ("mimo", "Use private data from this ticket."),
        ("muse", "Inspect the confidential attachment."),
    ] {
        let args = json!({"task":text,"target":{"model":model}});
        let output = hook(p, "pre-tool", &[], &tool("delegate_task", args))?;
        assert_eq!(output["decision"], "deny");
        assert!(output["reason"].as_str().unwrap().starts_with("FC-28"));
    }
    let args = json!({"tool":"delegate_task","arguments":{
        "model":"gpt-test","task":"Do a hole hunt and an adversarial probe."
    }});
    let output = hook(p, "pre-tool", &[], &tool("mcp_tool", args))?;
    let reason = output["reason"].as_str().unwrap();
    assert!(reason.starts_with("FC-8") && reason.contains("hole hunt") && reason.contains("adversarial probe"));
    for args in [json!({"task":1}), json!({}), json!({"task":" "})] {
        let input = tool("delegate_task", args);
        assert_eq!(hook(p, "pre-tool", &[], &input)?["decision"], "deny");
    }
    let args = json!({"name":"delegate_task","arguments":{
        "model":"deepseek/test","task":"Compare fixture.txt against the expected contents."
    }});
    assert_eq!(hook(p, "pre-tool", &[], &tool("mcp_tool", args))?, json!({"decision":"allow"}));
    Ok(())
}

#[test]
fn post_tool_appends_one_audit_row_and_refuses_linked_logs() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let audit = p.join("state/hooks/dispatch-log.jsonl");
    let args = json!({"name":"delegate_task","arguments":{
        "task":"Do not store this brief",
        "target":{"providerInstanceId":"fixture-provider","model":"opencode/test","options":{"variant":"max"}}
    }});
    let mut input = tool("mcp_tool", args);
    input["error"] = json!(false);
    assert_eq!(hook(p, "post-tool", &[], &input)?, json!({}));
    let text = fs::read_to_string(&audit)?;
    assert_eq!(text.lines().count(), 1);
    assert!(!text.contains("Do not store"));
    let mut row: Value = serde_json::from_str(&text)?;
    assert!(row["ts"].as_str().unwrap().ends_with('Z'));
    row.as_object_mut().unwrap().remove("ts");
    assert_eq!(
        row,
        json!({"conversation_id":"conversation","tool_id":"tool-1",
        "provider":"fixture-provider","model":"opencode/test","effort":"max","error":false})
    );
    fs::rename(&audit, p.join("outside.jsonl"))?;
    symlink(p.join("outside.jsonl"), &audit)?;
    assert_eq!(hook(p, "post-tool", &[], &input)?, json!({}));
    assert_eq!(fs::read_to_string(p.join("outside.jsonl"))?, text);
    fs::remove_file(&audit)?;
    fs::hard_link(p.join("outside.jsonl"), &audit)?;
    assert_eq!(hook(p, "post-tool", &[], &input)?, json!({}));
    assert_eq!(fs::read_to_string(p.join("outside.jsonl"))?, text);
    Ok(())
}

#[test]
fn stop_enforces_only_idle_unclosed_wave_attempts() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let enforce = &["--enforce-close"];
    let allow = json!({"decision":"allow"});
    let stage0 = prompt(p, "conversation", "scalens ambitious", 1);
    hook(p, "pre-invocation", &[], &stage0)?;
    let mut input = json!({"conversationId":"conversation","terminationReason":"NO_TOOL_CALL",
        "continuationActive":false,"fullyIdle":true,"cwd":p});
    assert_eq!(hook(p, "stop", enforce, &input)?, allow);
    let packet = kickoff::packet("wave-01".parse()?, InputDigest::hash(b"wave"), None, None)?;
    fs::write(p.join("packet.json"), serde_json::to_vec(&packet)?)?;
    let start = ["attempt", "start", "--state-dir", "state", "--packet", "packet.json",
        "--project", "fixture", "--task-class", "wave"];
    cli(p, &start, 0)?;
    let marker = p.join("state/hooks/conversation.json");
    let mut session: Value = serde_json::from_slice(&fs::read(&marker)?)?;
    session["attempt_id"] = json!("wave-01");
    fs::write(marker, serde_json::to_vec(&session)?)?;
    assert_eq!(hook(p, "stop", &[], &input)?, allow);
    let output = hook(p, "stop", enforce, &input)?;
    assert_eq!(output["decision"], "continue");
    assert!(output["reason"].as_str().unwrap().contains("wave-01"));
    input["continuationActive"] = json!(true);
    assert_eq!(hook(p, "stop", enforce, &input)?, allow);
    input["continuationActive"] = json!(false);
    input["fullyIdle"] = json!(false);
    assert_eq!(hook(p, "stop", enforce, &input)?, allow);
    input["fullyIdle"] = json!(true);
    input["terminationReason"] = json!("ERROR");
    assert_eq!(hook(p, "stop", enforce, &input)?, allow);
    input["terminationReason"] = json!("NO_TOOL_CALL");
    let finish = ["attempt", "finish", "--state-dir", "state", "--attempt-id", "wave-01",
        "--outcome", "falsified_honest"];
    cli(p, &finish, 0)?;
    assert_eq!(hook(p, "stop", enforce, &input)?, allow);
    Ok(())
}

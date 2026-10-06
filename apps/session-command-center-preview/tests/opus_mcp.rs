//! Protocol and tool-boundary checks for the Rust subscription bridge.
//!
//! These tests deliberately avoid Claude Code and network calls. They cover
//! the credential-free E3 fixture and durable workers rejected before preflight.

use serde_json::{Value, json};
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::opus::mcp::{
    MCP_PROTOCOL_VERSION, McpServer, SERVER_NAME, SERVER_VERSION, handle_request,
};
use session_command_center_preview::opus::profile::{
    DelegationInput, FailureCause, Outcome, ProfileStore, StoredEvent,
};
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
}

fn result(response: Value) -> Value {
    response
        .get("result")
        .cloned()
        .expect("JSON-RPC success response")
}

fn tool_text(response: Value) -> Value {
    let result = result(response);
    serde_json::from_str(result["content"][0]["text"].as_str().expect("text content"))
        .expect("tool text is JSON")
}

#[test]
fn implements_initialize_ping_and_notifications() {
    let state = tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "mcp-test-connection",
    );

    let initialized = handle_request(
        &mut server,
        request(
            1,
            "initialize",
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "test-client", "version": "1.0"},
            }),
        ),
    )
    .unwrap();
    assert_eq!(initialized["jsonrpc"], "2.0");
    assert_eq!(initialized["id"], 1);
    assert_eq!(
        initialized["result"]["protocolVersion"],
        MCP_PROTOCOL_VERSION
    );
    assert_eq!(SERVER_NAME, "scalens");
    assert_eq!(initialized["result"]["serverInfo"]["name"], SERVER_NAME);
    assert_eq!(
        initialized["result"]["serverInfo"]["version"],
        SERVER_VERSION
    );
    assert_eq!(
        initialized["result"]["capabilities"]["tools"]["listChanged"],
        false
    );

    assert_eq!(
        handle_request(
            &mut server,
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        ),
        None
    );
    let ping = handle_request(&mut server, request(2, "ping", json!({}))).unwrap();
    assert_eq!(ping, json!({"jsonrpc":"2.0","id":2,"result":{}}));
}

#[test]
fn lists_only_production_tools_when_fixture_is_disabled() {
    let state = tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "mcp-schema-connection",
    );
    server.initialize().unwrap();
    let response = handle_request(&mut server, request(3, "tools/list", json!({}))).unwrap();
    let listed = result(response);
    let names = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        vec![
            "opus_status",
            "get_opus_profile",
            "run_claude_task",
            "record_opus_feedback",
            "finalize_opus_worktree",
            "start_claude_job",
            "get_claude_job",
        ]
    );
    let status = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "opus_status")
        .unwrap();
    assert!(
        status["description"]
            .as_str()
            .unwrap()
            .contains("Pro or Max")
    );
    // Root can see which weekly model window is close to its limit.
    assert!(
        status["description"]
            .as_str()
            .unwrap()
            .contains("subscription_usage.seven_day_models")
    );
    let delegate = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "run_claude_task")
        .unwrap();
    let description = delegate["description"].as_str().unwrap();
    assert!(description.contains("Claude.ai Pro or Max only"));
    assert!(!description.contains("gpt-5.6-sol"));
    assert!(
        description.contains(
            "Root (the host-selected latest Astra in Codex or latest Opus in Claude Code)"
        )
    );
    assert!(description.contains("to the latest Claude Opus by default"));
    // No current model version is written into the tool surface.
    for family in [models::OPUS, models::FABLE, models::ASTRA] {
        assert!(!description.contains(latest(family)), "{family}");
    }
    assert!(description.contains("Root remains the sole reviewer"));
    // Root identity is a host assignment, not a new required wire argument.
    assert_eq!(delegate["inputSchema"]["required"], json!(["task"]));
    assert_eq!(
        delegate["inputSchema"]["properties"]["timeout_seconds"]["default"],
        14_400
    );
    assert_eq!(
        delegate["inputSchema"]["properties"]["timeout_seconds"]["maximum"],
        43_200
    );
    // The families first, then today's exact IDs, all from the registry.
    assert_eq!(
        delegate["inputSchema"]["properties"]["model"]["enum"],
        json!([
            models::OPUS,
            models::FABLE,
            latest(models::OPUS),
            latest(models::FABLE)
        ])
    );
    assert_eq!(
        delegate["inputSchema"]["properties"]["model"]["default"],
        json!(models::OPUS)
    );
    assert!(
        delegate["inputSchema"]["properties"]["model"]["description"]
            .as_str()
            .unwrap()
            .contains("latest Opus by default")
    );
    assert!(
        delegate["inputSchema"]["properties"]
            .get("orchestrator_model")
            .is_none()
    );
}

#[test]
fn profile_tool_returns_legacy_json_text_without_provider_call() {
    let state = tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "mcp-profile-connection",
    );
    server.initialize().unwrap();
    let response = handle_request(
        &mut server,
        request(4, "tools/call", json!({"name":"get_opus_profile"})),
    )
    .unwrap();
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(tool_text(response)["ok"], true);
}

#[test]
fn invalid_call_envelope_uses_jsonrpc_error_and_domain_failure_uses_tool_error() {
    let state = tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "mcp-error-connection",
    );
    server.initialize().unwrap();

    let invalid = handle_request(
        &mut server,
        request(
            5,
            "tools/call",
            json!({"name":"run_claude_task","arguments":{}}),
        ),
    )
    .unwrap();
    assert_eq!(invalid["error"]["code"], -32602);
    assert_eq!(invalid["id"], 5);

    let unknown = handle_request(
        &mut server,
        request(6, "tools/call", json!({"name":"not_a_tool","arguments":{}})),
    )
    .unwrap();
    assert_eq!(unknown["result"]["isError"], true);
    assert_eq!(tool_text(unknown)["error"]["code"], "unknown_tool");

    // The renamed synchronous tool keeps no alias under its retired name.
    let retired = handle_request(
        &mut server,
        request(
            7,
            "tools/call",
            json!({"name":"delegate_to_opus","arguments":{}}),
        ),
    )
    .unwrap();
    assert_eq!(retired["result"]["isError"], true);
    assert_eq!(tool_text(retired)["error"]["code"], "unknown_tool");
}

#[test]
fn fixture_tools_are_gated_and_disconnect_evidence_survives_new_connection() {
    let state = tempdir().unwrap();
    let mut client_a =
        McpServer::with_options(state.path().to_path_buf(), true, false, "e3-client-a");
    client_a.initialize().unwrap();
    let listed = handle_request(&mut client_a, request(7, "tools/list", json!({}))).unwrap();
    let listed = result(listed);
    let names = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(names.contains(&"start_opus_job"));
    assert!(names.contains(&"get_opus_job"));

    let started = tool_text(
        handle_request(
            &mut client_a,
            request(
                8,
                "tools/call",
                json!({
                    "name": "start_opus_job",
                    "arguments": {"request_key":"mcp-e3-key","case_label":"stdio"},
                }),
            ),
        )
        .unwrap(),
    );
    assert_eq!(started["status"], "running");
    let job_id = started["job_id"].as_str().unwrap().to_owned();
    client_a.record_connection_closed().unwrap();

    let mut client_b =
        McpServer::with_options(state.path().to_path_buf(), true, false, "e3-client-b");
    client_b.initialize().unwrap();
    let retrieved = tool_text(
        handle_request(
            &mut client_b,
            request(
                9,
                "tools/call",
                json!({"name":"get_opus_job","arguments":{"job_id":job_id}}),
            ),
        )
        .unwrap(),
    );
    assert_eq!(retrieved["job_id"], job_id);
    assert_eq!(retrieved["events"][2]["type"], "client_disconnected");
    assert_eq!(retrieved["network_used"], false);
    assert_eq!(retrieved["credentials_used"], false);
    assert_eq!(retrieved["provider_cost_usd"], 0);
}

#[test]
fn malformed_jsonrpc_and_unknown_method_keep_protocol_envelopes() {
    let state = tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "mcp-protocol-connection",
    );
    let invalid =
        handle_request(&mut server, json!({"jsonrpc":"1.0","id":1,"method":"ping"})).unwrap();
    assert_eq!(invalid["error"]["code"], -32600);
    assert_eq!(invalid["id"], Value::Null);

    let unknown =
        handle_request(&mut server, request(10, "method/does-not-exist", json!({}))).unwrap();
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(unknown["id"], 10);
}

#[test]
fn real_stdio_process_exposes_the_production_tools() {
    let state = tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "mcp"])
        .env("NODE_ENV", "test")
        .env("OPUS_BRIDGE_STATE_DIR", state.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = format!(
        "{}\n{}\n",
        request(
            11,
            "initialize",
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "rust-stdio-test", "version": "1"},
            }),
        ),
        request(12, "tools/list", json!({})),
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stdio MCP failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], SERVER_NAME);
    let names = responses[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        vec![
            "opus_status",
            "get_opus_profile",
            "run_claude_task",
            "record_opus_feedback",
            "finalize_opus_worktree",
            "start_claude_job",
            "get_claude_job",
        ]
    );
}

fn fresh_stdio_call(state: &std::path::Path, name: &str, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "mcp"])
        .env("NODE_ENV", "test")
        .env("OPUS_BRIDGE_STATE_DIR", state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = format!(
        "{}\n{}\n",
        request(
            1,
            "initialize",
            json!({"protocolVersion": MCP_PROTOCOL_VERSION})
        ),
        request(2, "tools/call", json!({"name":name,"arguments":arguments})),
    );
    // Closing stdin terminates this MCP connection; detached workers must survive.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let response = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    tool_text(response)
}

#[test]
fn detached_job_failure_survives_stdio_disconnect_and_idempotent_resubmission() {
    let state = tempdir().unwrap();
    // Missing task is rejected before credential preflight or provider execution.
    let submission = json!({"request_key":"durable-invalid-request","delegation":{}});
    let started = fresh_stdio_call(state.path(), "start_claude_job", submission.clone());
    let id = started["job_id"].as_str().expect("durable job id");
    assert!(started.get("arguments").is_none());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let terminal = loop {
        let observed = fresh_stdio_call(state.path(), "get_claude_job", json!({"job_id":id}));
        if observed["status"] == "failed" {
            break observed;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "job did not finish: {observed}"
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    assert_eq!(terminal["error"]["code"], "invalid_params");
    assert!(terminal["worker_pid"].as_u64().is_some());
    assert!(terminal["finished_at"].as_str().is_some());
    assert!(terminal.get("arguments").is_none());
    let repeated = fresh_stdio_call(state.path(), "start_claude_job", submission);
    assert_eq!(
        repeated, terminal,
        "same request must return the existing terminal receipt"
    );
    let conflict = fresh_stdio_call(
        state.path(),
        "start_claude_job",
        json!({
            "request_key":"durable-invalid-request","delegation":{"task":"different request"}
        }),
    );
    assert_eq!(conflict["error"]["code"], "request_key_conflict");
    use std::os::unix::fs::PermissionsExt;
    let receipt = state.path().join("jobs").join(format!("{id}.json"));
    assert_eq!(
        std::fs::metadata(receipt).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

/// Root's feedback keeps its own reviewed vocabulary. Experience statuses, the
/// job's delivery status, a settlement status and an unattributed cause are
/// refused by the tool's parser before anything is appended, so none of them can
/// reach the profile journal; only a reviewed verdict is recorded, once. A parser
/// that let such a value through would fail later on the journal instead, as a
/// tool error rather than invalid params, or would append it.
#[test]
fn feedback_records_only_its_own_reviewed_vocabulary() {
    let state = tempdir().unwrap();
    let store = ProfileStore::new(state.path());
    let delegation = store
        .append_delegation(DelegationInput {
            session_id: "feedback-vocabulary-session".into(),
            cwd: "/retained-worktree".into(),
            filesystem_access: "isolated-worktree".into(),
            requested_effort: Some("high".into()),
            effective_effort: Some("xhigh".into()),
            actual_models: vec!["claude-opus-5".into()],
            ..Default::default()
        })
        .unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "feedback-vocabulary-connection",
    );
    server.initialize().unwrap();
    let call = |server: &mut McpServer, id: u64, arguments: Value| {
        handle_request(
            server,
            request(
                id,
                "tools/call",
                json!({"name": "record_opus_feedback", "arguments": arguments}),
            ),
        )
        .unwrap()
    };

    for (id, outcome, cause) in [
        (1, "failed", Value::Null),
        (2, "abandoned", Value::Null),
        (3, "completed", Value::Null),
        (4, "accepted_first_pass", Value::Null),
        (5, "revised", json!("unknown")),
    ] {
        let mut arguments = json!({
            "delegation_id": delegation.delegation_id,
            "outcome": outcome,
            "score": 3,
        });
        if !cause.is_null() {
            arguments["cause"] = cause;
        }
        let response = call(&mut server, id, arguments);
        assert_eq!(response["error"]["code"], -32602, "{outcome}: {response}");
        assert_eq!(
            response["error"]["data"]["code"], "invalid_params",
            "{outcome}"
        );
    }
    assert_eq!(
        store.read_events().unwrap().len(),
        1,
        "a refused verdict reached the journal"
    );

    let recorded = tool_text(call(
        &mut server,
        6,
        json!({"delegation_id": delegation.delegation_id, "outcome": "revised",
            "score": 3, "cause": "brief"}),
    ));
    assert_eq!(recorded["ok"], true);
    let events = store.read_events().unwrap();
    assert_eq!(events.len(), 2);
    match &events[1] {
        StoredEvent::Feedback(feedback) => {
            assert_eq!(feedback.outcome, Outcome::Revised);
            assert_eq!(feedback.cause, Some(FailureCause::Brief));
        }
        other => panic!("unexpected event {other:?}"),
    }
}

#[test]
fn abandoned_running_job_is_persisted_as_interrupted_without_retry() {
    let state = tempdir().unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let directory = state.path().join("jobs");
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join(format!("{id}.json"));
    // A running receipt with no held worker lock represents a worker that died.
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({
            "schema":1, "job_id":id, "status":"running", "arguments":{"task":"must not retry"}
        }))
        .unwrap(),
    )
    .unwrap();
    let recovered = fresh_stdio_call(state.path(), "get_claude_job", json!({"job_id":id}));
    assert_eq!(recovered["status"], "interrupted");
    assert!(recovered.get("arguments").is_none());
    let persisted: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(persisted["status"], "interrupted");
    assert_eq!(persisted["arguments"]["task"], "must not retry");
    assert_eq!(
        fresh_stdio_call(state.path(), "get_claude_job", json!({"job_id":id})),
        recovered
    );
}

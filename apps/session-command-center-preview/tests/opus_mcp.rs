//! Protocol and tool-boundary checks for the Rust subscription bridge.
//!
//! These tests deliberately avoid Claude Code and network calls. The
//! credential-free E3 fixture is the only execution path exercised.

use serde_json::{Value, json};
use session_command_center_preview::opus::mcp::{
    MCP_PROTOCOL_VERSION, McpServer, SERVER_NAME, SERVER_VERSION, handle_request,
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
            "delegate_to_opus",
            "record_opus_feedback",
            "finalize_opus_worktree",
        ]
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
            json!({"name":"delegate_to_opus","arguments":{}}),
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
fn real_stdio_process_exposes_the_five_production_tools() {
    let state = tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_orch"))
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
            "delegate_to_opus",
            "record_opus_feedback",
            "finalize_opus_worktree",
        ]
    );
}

//! Root integration oracle: actual MCP entry honors collector exclusion before preflight.
use fs2::FileExt;
use serde_json::{Value, json};
use session_command_center_preview::opus::mcp::{McpServer, handle_request};
use std::fs::OpenOptions;
#[test]
fn synchronous_entry_refuses_while_collector_holds_stable_lease() {
    let state = tempfile::tempdir().unwrap();
    let mut server = McpServer::with_options(
        state.path().to_path_buf(),
        false,
        false,
        "storage-root-contract",
    );
    server.initialize().unwrap();
    let collector = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(state.path().join("execution.lease"))
        .unwrap();
    collector.try_lock_exclusive().unwrap();
    let response=handle_request(&mut server,json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"delegate_to_opus","arguments":{"task":"fixture cannot reach a provider","model":"claude-opus-5-5","effort":"high","filesystem_access":"none","fanout":"none"}}})).unwrap();
    let body: Value =
        serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        body["error"]["code"], "execution_lease_unavailable",
        "{body}"
    );
}

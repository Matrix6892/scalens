use serde_json::{Value, json};
use session_command_center_preview::opus::{
    execution::ExecutionService, mcp::McpServer, profile::ProfileStore,
};
use std::{fs, process::Command};

#[test]
fn root_application_mcp_and_cli_preserve_the_same_pre_provider_refusals() {
    for args in [
        json!({"task":"root-control","phase":"execution"}),
        json!({"task":7}),
        json!({"task":"root-control","phase":"unknown","prepared_delegation":{}}),
        json!({"task":"root-control","model":"unqualified-model"}),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mut application = ExecutionService::new(ProfileStore::new(&state));
        let error = application.execute(args.as_object().unwrap()).unwrap_err();
        let expected = error.as_json();
        let mut server = McpServer::with_options(state.clone(), false, false, "root-consumer");
        let reply = server.handle_request(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"delegate_to_opus","arguments":args}})).unwrap();
        let mcp_error = if error.code == "invalid_params" {
            reply["error"]["data"].clone()
        } else {
            let body: Value =
                serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap())
                    .unwrap();
            assert_eq!(body["ok"], false);
            body["error"].clone()
        };
        assert_eq!(mcp_error, expected);
        let input = tmp.path().join("request.json");
        fs::write(&input, serde_json::to_vec(&args).unwrap()).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["opus", "execute", "--state-dir"])
            .arg(&state)
            .arg("--request")
            .arg(&input)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let cli: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(cli["ok"], false);
        assert_eq!(cli["error"], expected);
        assert!(
            !state.join("events.jsonl").exists(),
            "no provider attempt was recorded for a malformed request"
        );
        assert!(!state.join("jobs").exists(), "no durable dispatch occurred");
    }
}

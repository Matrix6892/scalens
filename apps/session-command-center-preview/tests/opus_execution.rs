//! One application owner behind every transport (`scalens.execution.v1`).
//!
//! The same delegation argument object reaches `ExecutionService` directly,
//! through the MCP adapter, through the CLI and through a durable job. No
//! provider is reached: every delegation below is refused before credential
//! preflight, so an identical refusal and an untouched state directory show
//! that the transports share one owner and one check order.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value, json};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{self, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::mcp::{self, McpServer, handle_request};
use session_command_center_preview::opus::profile::{
    DelegationEvent, DelegationInput, ProfileStore, StoredEvent,
};
use tempfile::tempdir;

const JOB: &str = "11111111-1111-4111-8111-111111111111";
/// Deliberately not the requested model: only a copy of the observation has it.
const OBSERVED_MODEL: &str = "claude-observed-only";

// ---------------------------------------------------------------- fixtures --

/// An explicit phase bound to an object that is not a PreparedDelegation.
fn invalid_envelope() -> Map<String, Value> {
    let arguments = json!({
        "task": "reliable-cycle-a-fixture",
        "phase": "understanding",
        "prepared_delegation": {"not": "a prepared envelope"},
    });
    arguments.as_object().expect("argument object").clone()
}

/// The refusal the application owner itself returns.
fn application_refusal(arguments: &Map<String, Value>) -> BridgeError {
    let state = tempdir().expect("state");
    let store = ProfileStore::new(state.path());
    store.initialize().expect("initialize");
    let refusal = ExecutionService::new(store)
        .execute(arguments)
        .expect_err("an invalid envelope is refused");
    assert_untouched(state.path());
    refusal
}

/// Nothing ran before the refusal: no journal, lease, worktree or job exists.
fn assert_untouched(state: &Path) {
    let entries: Vec<_> = fs::read_dir(state)
        .expect("state directory")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(entries.is_empty(), "a refused request left {entries:?}");
}

fn tool_json(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().expect("tool text"))
        .expect("tool text is JSON")
}

fn write_job(state: &Path, job: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{JOB}.json"));
    let bytes = serde_json::to_vec(job).expect("job bytes");
    fs::write(&path, bytes).expect("durable record");
    path
}

fn read_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("record bytes")
}

/// Every job record and key index, without the worker heartbeat.
fn job_files(state: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(state.join("jobs"))
        .expect("job directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json") && !name.ends_with(".heartbeat.json"))
        .collect();
    names.sort();
    names
}

fn single_delegation(store: &ProfileStore) -> DelegationEvent {
    match store.read_events().expect("events").as_slice() {
        [StoredEvent::Delegation(event)] => event.clone(),
        other => panic!("expected one recorded attempt, found {other:?}"),
    }
}

/// An initiated call that produced no usable output.
fn initiated_attempt() -> DelegationInput {
    DelegationInput {
        delegation_id: Some("initiated-call".into()),
        session_id: "assigned-session".into(),
        cwd: "/retained-worktree/cell".into(),
        filesystem_access: "isolated-worktree".into(),
        ..Default::default()
    }
}

// --------------------------------------------------- distinguishing case 1 --

/// An invalid prepared envelope is one exact refusal from the application, the
/// MCP adapter and the CLI, and nothing durable exists afterwards.
///
/// MCP keeps its protocol wrapping: a domain refusal is a tool error inside a
/// successful JSON-RPC response. An adapter that repackages the refusal, or an
/// owner that takes the execution lease or runs preflight before it parses the
/// envelope, fails here.
#[test]
fn an_invalid_prepared_envelope_is_one_refusal_from_every_transport() {
    let arguments = invalid_envelope();
    let refusal = application_refusal(&arguments);
    assert_eq!(refusal.code, "prepared_delegation_invalid");
    let expected = json!({"ok": false, "error": refusal.as_json()});

    let state = tempdir().expect("state");
    let mut server = McpServer::with_options(state.path().to_path_buf(), false, false, "parity");
    server.initialize().expect("initialize");
    let call = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": {"name": "delegate_to_opus", "arguments": arguments.clone()},
    });
    let response = handle_request(&mut server, call).expect("response");
    assert_eq!(response["id"], 7);
    assert!(response.get("error").is_none(), "{response}");
    assert_eq!(response["result"]["isError"], true);
    assert_eq!(tool_json(&response["result"]), expected);
    assert_untouched(state.path());

    let state = tempdir().expect("state");
    let input = tempdir().expect("input");
    let request = input.path().join("delegation.json");
    let bytes = serde_json::to_vec(&arguments).expect("request bytes");
    fs::write(&request, bytes).expect("request file");
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "execute", "--state-dir"])
        .arg(state.path())
        .arg("--request")
        .arg(&request)
        .output()
        .expect("scalens");
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: Value = serde_json::from_slice(&output.stdout).expect("structured refusal");
    assert_eq!(printed, expected);
    assert_untouched(state.path());
}

// --------------------------------------------------- distinguishing case 2 --

/// The durable worker calls the same owner: a queued job fails with exactly
/// the refusal the application returns. Replaying that failed job, or a job
/// that is already interrupted or completed, never dispatches it again and
/// leaves its identity and bytes unchanged.
#[test]
fn a_durable_job_records_the_owner_refusal_and_never_dispatches_terminal_work() {
    let arguments = invalid_envelope();
    let refusal = application_refusal(&arguments);

    let state = tempdir().expect("state");
    let queued = json!({
        "schema": 1,
        "job_id": JOB,
        "status": "queued",
        "created_at": "2026-09-22T10:00:00Z",
        "arguments": arguments,
    });
    let path = write_job(state.path(), &queued);
    jobs::run(state.path(), JOB).expect("the worker records the refusal");

    let failed: Value = serde_json::from_slice(&read_bytes(&path)).expect("failed record");
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["job_id"], JOB);
    assert_eq!(failed["arguments"], Value::Object(arguments.clone()));
    assert_eq!(
        failed["error"],
        refusal.as_json(),
        "the worker changed the refusal"
    );
    assert!(
        !state.path().join("events.jsonl").exists(),
        "an attempt was recorded without a provider call"
    );

    let settled = read_bytes(&path);
    let files = job_files(state.path());
    jobs::run(state.path(), JOB).expect("replay");
    assert_eq!(read_bytes(&path), settled, "a failed job ran again");
    assert_eq!(job_files(state.path()), files);

    for (status, terminal) in [
        (
            "interrupted",
            json!({"error": "Worker exited without a terminal receipt."}),
        ),
        ("completed", json!({"result": {"ok": true}})),
    ] {
        let state = tempdir().expect("state");
        let mut job = queued.clone();
        let map = job.as_object_mut().expect("job object");
        map.insert("status".into(), json!(status));
        for (key, value) in terminal.as_object().expect("terminal fields") {
            map.insert(key.clone(), value.clone());
        }
        let path = write_job(state.path(), &job);
        let before = read_bytes(&path);

        jobs::run(state.path(), JOB).unwrap_or_else(|error| panic!("{status}: {error}"));

        assert_eq!(read_bytes(&path), before, "a {status} job ran again");
        assert_eq!(job_files(state.path()), vec![format!("{JOB}.json")]);
        assert!(!state.path().join("events.jsonl").exists(), "{status}");
    }
}

// --------------------------------------------------- distinguishing case 3 --

/// A provider failure keeps its original error and exactly the cost the harness
/// observed through the application owner, and the old MCP path records the
/// very same attempt. An unreported cost stays absent instead of becoming zero.
#[test]
fn a_provider_failure_keeps_its_error_and_observed_cost_on_both_paths() {
    let usage = json!({"input_tokens": 812, "output_tokens": 44, "cache_read_input_tokens": 3});
    let observed = BridgeError::with_detail_values(
        "claude_permission_denied",
        "Claude attempted 2 operation(s) outside the bridge policy.",
        "Review the task boundary.",
        [(
            "observed_cost",
            json!({
                "actual_models": [OBSERVED_MODEL],
                "duration_ms": 4200.0,
                "list_price_estimate_usd": 0.42,
                "token_usage": usage,
            }),
        )],
    );
    let unobserved = BridgeError::new(
        "claude_request_failed",
        "Claude Code exited before returning a result.",
        "Inspect Claude Code status.",
    );

    for original in [observed, unobserved] {
        let reported = original.details.is_some();
        let owner = tempdir().expect("owner state");
        let owner_store = ProfileStore::new(owner.path());
        let from_owner = execution::record_provider_failure(
            &owner_store,
            initiated_attempt(),
            original.clone(),
            "provider_call_after_initiation",
        );
        let adapter = tempdir().expect("adapter state");
        let adapter_store = ProfileStore::new(adapter.path());
        let from_adapter = mcp::record_provider_failure(
            &adapter_store,
            initiated_attempt(),
            original.clone(),
            "provider_call_after_initiation",
        );

        assert_eq!(from_adapter, from_owner);
        assert_eq!(from_owner.code, original.code);
        assert_eq!(from_owner.message, original.message);
        assert_eq!(from_owner.next_action, original.next_action);
        let details = from_owner.details.as_ref().expect("decorated details");
        assert_eq!(details["attempt_cost_recorded"], true);
        assert_eq!(details["observed_cost_reported"], reported);
        assert_eq!(details["rejection_cause"], "unknown");

        let recorded = single_delegation(&owner_store);
        let mut mirrored = single_delegation(&adapter_store);
        mirrored.timestamp = recorded.timestamp.clone();
        assert_eq!(mirrored, recorded);
        let rejection = recorded.rejection.as_ref().expect("rejected attempt");
        assert_eq!(rejection.code, original.code);
        assert_eq!(rejection.stage, "provider_call_after_initiation");
        if reported {
            assert_eq!(recorded.actual_models, vec![OBSERVED_MODEL.to_owned()]);
            assert_eq!(recorded.duration_ms, Some(4200.0));
            assert_eq!(recorded.list_price_estimate_usd, Some(0.42));
            assert_eq!(recorded.token_usage.as_ref(), usage.as_object());
        } else {
            assert!(recorded.actual_models.is_empty());
            assert_eq!(recorded.duration_ms, None);
            assert_eq!(recorded.list_price_estimate_usd, None);
            assert_eq!(recorded.token_usage, None);
        }
    }
}

// --------------------------------------------------------------- ownership --

/// The application and the durable worker are not wrappers around the MCP
/// adapter: a circular wrapper has to name it in one of these sources.
#[test]
fn the_application_and_durable_jobs_never_name_the_mcp_adapter() {
    let sources = [
        include_str!("../src/opus/execution.rs"),
        include_str!("../src/opus/jobs.rs"),
    ];
    for source in sources {
        for adapter in ["mcp::", "super::mcp", "McpServer"] {
            assert!(!source.contains(adapter), "names {adapter}");
        }
    }
}

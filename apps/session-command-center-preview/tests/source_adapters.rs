use std::fs;

use session_command_center_preview::{
    CapabilitySupport, DeepSeekHarnessAdapter, ExecutionState, ProjectRef, SessionOperation,
    SessionSourceAdapter, stable_session_id,
};
use session_command_center_preview::{CodexAdapter, NativeLocator};
use tempfile::tempdir;

#[test]
fn codex_fixture_preserves_identity_lineage_state_and_usage() {
    let root = tempdir().unwrap();
    let project = ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus");
    let path = root.path().join("rollout-child.jsonl");
    fs::write(
        &path,
        concat!(
            r#"{"type":"session_meta","timestamp":"2026-08-16T00:00:00Z","payload":{"id":"child","cwd":"/work/delegate-to-opus","forked_from_id":"parent","model_provider":"openai"}}"#,
            "\n",
            r#"{"type":"turn_context","payload":{"model":"gpt-5.6-sol"}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":120,"cached_input_tokens":80,"output_tokens":30,"reasoning_output_tokens":10}}}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"task_complete"}}"#,
            "\n"
        ),
    )
    .unwrap();

    let adapter = CodexAdapter::new(root.path());
    let records = adapter.discover(&project).unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.locator.native_id(), "child");
    assert_eq!(record.execution, ExecutionState::Completed);
    assert_eq!(record.model.as_deref(), Some("gpt-5.6-sol"));
    assert_eq!(record.usage.unwrap().cached_input_tokens, Some(80));
    assert_eq!(
        record.parent.as_ref(),
        Some(&stable_session_id(&NativeLocator::new("codex", "parent")))
    );
    assert_eq!(
        adapter.capabilities().get(SessionOperation::Resume),
        CapabilitySupport::Unsupported
    );
    assert_eq!(fs::read_to_string(path).unwrap().lines().count(), 4);
}

#[test]
fn codex_schema_drift_is_visible_unknown_instead_of_a_fabricated_success() {
    let root = tempdir().unwrap();
    fs::write(root.path().join("rollout-broken.jsonl"), "{not json}\n").unwrap();
    let project = ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus");

    let record = CodexAdapter::new(root.path())
        .discover(&project)
        .unwrap()
        .remove(0);
    assert_eq!(record.execution, ExecutionState::Unknown);
    assert!(record.attention.unwrap().contains("schema"));
}

#[test]
fn deepseek_fixture_reads_header_parent_depth_model_reasoning_and_usage() {
    let root = tempdir().unwrap();
    let session_dir = root.path().join("project/session-child");
    fs::create_dir_all(&session_dir).unwrap();
    let raw = concat!(
        r#"{"type":"session","version":0,"id":"child","createdAt":1786827059533,"cwd":"/work/delegate-to-opus","parentSession":"parent","origin":"subagent","delegationDepth":1}"#,
        "\n",
        r#"{"type":"request/header","seq":1,"time":2,"data":{"header":{"config":{"provider":"deepseek-official","model":"deepseek-v4-pro","reasoningEffort":"max"}}}}"#,
        "\n",
        r#"{"type":"assistant/message","seq":2,"time":3,"data":{"usage":{"inputTokens":11,"cacheReadTokens":22,"outputTokens":33,"reasoningTokens":44}}}"#,
        "\n",
        r#"{"type":"turn/end","seq":3,"time":4,"data":{"turn":1,"reason":{"kind":"completed"}}}"#,
        "\n"
    );
    let compressed = zstd::stream::encode_all(raw.as_bytes(), 1).unwrap();
    fs::write(session_dir.join("session.jsonl.zstd"), compressed).unwrap();
    let project = ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus");

    let records = DeepSeekHarnessAdapter::new(root.path())
        .discover(&project)
        .unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.locator.provider(), "deepseek-harness");
    assert_eq!(record.execution, ExecutionState::Completed);
    assert_eq!(record.model.as_deref(), Some("deepseek-v4-pro (max)"));
    assert_eq!(record.usage.unwrap().cached_input_tokens, Some(22));
    assert_eq!(
        record.parent.as_ref(),
        Some(&stable_session_id(&NativeLocator::new(
            "deepseek-harness",
            "parent"
        )))
    );
}

#[test]
fn corrupt_deepseek_zstd_is_unknown_and_never_dropped_or_promoted() {
    let root = tempdir().unwrap();
    let session_dir = root.path().join("project/session-corrupt");
    fs::create_dir_all(&session_dir).unwrap();
    fs::write(session_dir.join("session.jsonl.zstd"), b"not-zstd").unwrap();
    let project = ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus");

    let record = DeepSeekHarnessAdapter::new(root.path())
        .discover(&project)
        .unwrap()
        .remove(0);
    assert_eq!(record.execution, ExecutionState::Unknown);
    assert!(record.attention.unwrap().contains("corrupt"));
}

#[test]
fn deepseek_discovery_excludes_known_sessions_from_other_projects() {
    let root = tempdir().unwrap();
    let session_dir = root.path().join("foreign/session");
    fs::create_dir_all(&session_dir).unwrap();
    let raw = concat!(
        r#"{"type":"session","version":0,"id":"foreign","createdAt":1,"cwd":"/work/other","origin":"cli","delegationDepth":0}"#,
        "\n"
    );
    fs::write(
        session_dir.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();

    let records = DeepSeekHarnessAdapter::new(root.path())
        .discover(&ProjectRef::new(
            "delegate-to-opus",
            "/work/delegate-to-opus",
        ))
        .unwrap();
    assert!(records.is_empty());
}

#[test]
fn corrupt_codex_files_with_the_same_stem_remain_distinct() {
    let root = tempdir().unwrap();
    for directory in ["one", "two"] {
        let directory = root.path().join(directory);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("session.jsonl"), "{not json}\n").unwrap();
    }
    let records = CodexAdapter::new(root.path())
        .discover(&ProjectRef::new(
            "delegate-to-opus",
            "/work/delegate-to-opus",
        ))
        .unwrap();
    assert_eq!(records.len(), 2);
    assert_ne!(records[0].stable_id, records[1].stable_id);
    assert!(
        records
            .iter()
            .all(|record| record.project.namespace() == "unassigned")
    );
}

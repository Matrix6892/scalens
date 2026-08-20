use std::fs;

use session_command_center_preview::{
    CodexAdapter, DeepSeekHarnessAdapter, ExecutionState, NativeLocator, ProjectRef,
    SessionOperation, SessionSourceAdapter,
};
use tempfile::tempdir;

fn project() -> ProjectRef {
    ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus")
}

#[cfg(unix)]
#[test]
fn open_rejects_symlinked_source_outside_configured_root() {
    use std::os::unix::fs::symlink;

    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let source = outside.path().join("rollout-secret.jsonl");
    fs::write(
        &source,
        concat!(
            r#"{"type":"session_meta","payload":{"id":"child","cwd":"/work/delegate-to-opus"}}"#,
            "\n"
        ),
    )
    .unwrap();
    symlink(source, root.path().join("rollout-link.jsonl")).unwrap();

    let error = CodexAdapter::new(root.path())
        .open(&NativeLocator::new("codex", "child"))
        .unwrap_err();
    assert_eq!(error.operation, SessionOperation::Open);
}

#[test]
fn deepseek_usage_sums_each_assistant_message_once() {
    let root = tempdir().unwrap();
    let session_dir = root.path().join("project/session-dup");
    fs::create_dir_all(&session_dir).unwrap();
    let raw = concat!(
        r#"{"type":"session","version":0,"id":"dup","cwd":"/work/delegate-to-opus"}"#,
        "\n",
        r#"{"type":"assistant/message","data":{"usage":{"inputTokens":10,"cacheReadTokens":20,"outputTokens":30,"reasoningTokens":5}}}"#,
        "\n",
        r#"{"type":"assistant/message","data":{"usage":{"inputTokens":1,"cacheReadTokens":2,"outputTokens":3,"reasoningTokens":0}}}"#,
        "\n"
    );
    fs::write(
        session_dir.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();

    let usage = DeepSeekHarnessAdapter::new(root.path())
        .discover(&project())
        .unwrap()
        .remove(0)
        .usage
        .unwrap();
    assert_eq!(usage.input_tokens, Some(11));
    assert_eq!(usage.cached_input_tokens, Some(22));
    assert_eq!(usage.output_tokens, Some(33));
    assert_eq!(usage.reasoning_tokens, Some(5));
}

#[test]
fn explicit_interruption_and_native_id_lookup_are_preserved() {
    let root = tempdir().unwrap();
    fs::write(
        root.path().join("rollout-intr.jsonl"),
        concat!(
            r#"{"type":"session_meta","payload":{"id":"intr","cwd":"/work/delegate-to-opus"}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"turn_aborted"}}"#,
            "\n"
        ),
    )
    .unwrap();
    fs::write(
        root.path().join("rollout-two.jsonl"),
        concat!(
            r#"{"type":"session_meta","payload":{"id":"two","cwd":"/work/delegate-to-opus"}}"#,
            "\n",
            r#"{"type":"event_msg","payload":{"type":"task_complete"}}"#,
            "\n"
        ),
    )
    .unwrap();
    let adapter = CodexAdapter::new(root.path());
    let interrupted = adapter.read(&NativeLocator::new("codex", "intr")).unwrap();
    assert_eq!(interrupted.execution, ExecutionState::Interrupted);
    assert_eq!(
        adapter
            .read(&NativeLocator::new("codex", "two"))
            .unwrap()
            .locator
            .native_id(),
        "two"
    );
    assert!(
        adapter
            .read(&NativeLocator::new("codex", "missing"))
            .is_err()
    );
}

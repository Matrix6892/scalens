use session_command_center_preview::{
    CommandCenterApp, ExecutionState, NativeLocator, OpenSourceAction, PreservationState,
    ProjectRef, RawHistoryHandle, SessionRecord, filter_sessions, row_label, stable_session_id,
};

fn session() -> SessionRecord {
    let locator = NativeLocator::new("deepseek-harness", "worker-1");
    SessionRecord {
        stable_id: stable_session_id(&locator),
        locator,
        project: ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus"),
        title: Some("Adapter review".into()),
        workstream: Some("session-preview".into()),
        run: None,
        parent: None,
        execution: ExecutionState::Interrupted,
        preservation: PreservationState::ProviderOnly,
        model: Some("deepseek-v4-pro".into()),
        usage: None,
        raw_history: RawHistoryHandle::OnDisk("/tmp/session.jsonl.zstd".into()),
        attention: Some("needs review".into()),
    }
}

#[test]
fn one_screen_filter_covers_product_fields() {
    let sessions = vec![session()];
    for query in [
        "deepseek",
        "delegate-to-opus",
        "adapter review",
        "session-preview",
        "interrupted",
    ] {
        assert_eq!(filter_sessions(&sessions, query).len(), 1, "{query}");
    }
    assert!(filter_sessions(&sessions, "not-present").is_empty());
    let _app = CommandCenterApp::new(sessions);
}

#[test]
fn row_label_prefers_title_then_workstream_then_native_id() {
    let mut titled = session();
    titled.title = Some("Adapter review".into());
    titled.workstream = Some("cell-1".into());
    assert_eq!(row_label(&titled), "Adapter review");

    let mut workstream_only = session();
    workstream_only.title = None;
    workstream_only.workstream = Some("cell-1".into());
    assert_eq!(row_label(&workstream_only), "cell-1");

    let mut bare = session();
    bare.title = None;
    bare.workstream = None;
    assert_eq!(row_label(&bare), "worker-1");
}

#[test]
fn open_source_uses_argument_vector_without_shell_interpolation() {
    let action = OpenSourceAction::reveal("/tmp/a file; touch nope".as_ref());
    assert_eq!(action.program, "open");
    assert_eq!(action.args, ["-R", "/tmp/a file; touch nope"]);
}

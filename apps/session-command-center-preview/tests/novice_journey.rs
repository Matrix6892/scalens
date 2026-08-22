//! One deterministic novice journey across the read-only Preview's public API:
//! discover, refresh, search, close out work, archive safely, meet guardrails.

use std::fs;
use std::path::Path;

use session_command_center_preview::{
    ActionBlocker, CapabilitySupport, ClosureDraft, ClosureDraftError, CodexAdapter,
    CommandCenterApp, DeepSeekHarnessAdapter, ExecutionState, PreservationState, ProjectRef,
    REFRESH_SOURCES_LABEL, RawHistoryHandle, Registry, RequestedAction, SessionActionPreview,
    SessionOperation, SessionSourceAdapter, SnapshotStore, SourceRefresher, filter_sessions,
    row_label,
};
use tempfile::tempdir;

const PROJECT_ROOT: &str = "/work/delegate-to-opus";
const CODEX_SESSION: &str = "novice-codex-1";
const DEEPSEEK_SESSION: &str = "novice-worker-1";

fn project() -> ProjectRef {
    ProjectRef::new("delegate-to-opus", PROJECT_ROOT)
}

fn write_codex_session(root: &Path, id: &str) {
    fs::write(
        root.join(format!("{id}.jsonl")),
        format!(
            concat!(
                r#"{{"type":"session_meta","payload":{{"id":"{0}","cwd":"{1}"}}}}"#,
                "\n",
                r#"{{"type":"event_msg","payload":{{"type":"task_complete"}}}}"#,
                "\n"
            ),
            id, PROJECT_ROOT,
        ),
    )
    .unwrap();
}

fn write_deepseek_session(root: &Path, id: &str) {
    let session_dir = root.join(format!("project/{id}"));
    fs::create_dir_all(&session_dir).unwrap();
    let raw = format!(
        concat!(
            r#"{{"type":"session","version":0,"id":"{0}","createdAt":1,"cwd":"{1}","origin":"cli","delegationDepth":0}}"#,
            "\n",
            r#"{{"type":"turn/end","data":{{"reason":{{"kind":"completed"}}}}}}"#,
            "\n"
        ),
        id, PROJECT_ROOT,
    );
    fs::write(
        session_dir.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();
}

fn guardrails_hold(adapter: &impl SessionSourceAdapter, label: &str) {
    for operation in [
        SessionOperation::Discover,
        SessionOperation::Read,
        SessionOperation::Open,
    ] {
        assert_eq!(
            adapter.capabilities().require(operation).unwrap(),
            CapabilitySupport::Proven,
            "step 9 — {label} proves {operation:?}"
        );
    }
    for operation in [
        SessionOperation::Resume,
        SessionOperation::Fork,
        SessionOperation::Delete,
    ] {
        let error = adapter
            .capabilities()
            .require(operation)
            .expect_err("step 9 — {label} must answer for the operation");
        assert_eq!(
            error.support(),
            CapabilitySupport::Unsupported,
            "step 9 — {label} declares {operation:?} unsupported"
        );
    }
}

#[test]
fn a_novice_can_find_close_out_and_archive_a_session_without_resuming_forking_or_deleting() {
    let dir = tempdir().unwrap();
    let codex_root = dir.path().join("codex-sessions");
    let deepseek_root = dir.path().join("dsh");
    fs::create_dir_all(&codex_root).unwrap();
    fs::create_dir_all(&deepseek_root).unwrap();
    write_codex_session(&codex_root, CODEX_SESSION);
    write_deepseek_session(&deepseek_root, DEEPSEEK_SESSION);

    let codex_file = codex_root.join(format!("{CODEX_SESSION}.jsonl"));
    let deepseek_file =
        deepseek_root.join(format!("project/{DEEPSEEK_SESSION}/session.jsonl.zstd"));
    let codex_bytes_before = fs::read(&codex_file).unwrap();
    let deepseek_bytes_before = fs::read(&deepseek_file).unwrap();

    let registry_path = dir.path().join("data/registry.sqlite");
    let snapshots_root = dir.path().join("data/snapshots");

    let registry = Registry::open(&registry_path).unwrap();
    let snapshots = SnapshotStore::new(&snapshots_root).unwrap();
    let mut app = CommandCenterApp::with_sources(
        registry.list().unwrap(),
        registry,
        snapshots,
        SourceRefresher::new(project(), &codex_root, &deepseek_root),
    );
    assert!(
        app.records().is_empty(),
        "step 1 — a fresh Preview shows an empty session list"
    );
    assert!(
        app.can_refresh(),
        "step 1 — the Refresh sources control is available"
    );
    assert_eq!(
        REFRESH_SOURCES_LABEL, "Refresh sources",
        "step 1 — the button says what it does"
    );

    assert!(
        app.refresh_sources(),
        "step 2 — pressing Refresh sources imports new work without restarting"
    );
    assert_eq!(
        app.records().len(),
        2,
        "step 2 — the Codex and DeepSeek Harness sessions both appear"
    );
    assert!(
        app.status().contains("Refreshed sources: 2 sessions"),
        "step 2 — the status line counts what was imported: {}",
        app.status()
    );
    for (provider, native_id) in [
        ("codex", CODEX_SESSION),
        ("deepseek-harness", DEEPSEEK_SESSION),
    ] {
        let record = app
            .records()
            .iter()
            .find(|record| {
                record.locator.provider() == provider && record.locator.native_id() == native_id
            })
            .unwrap_or_else(|| panic!("step 2 — the {provider} session is listed"));
        assert_eq!(
            record.project.canonical_root(),
            PROJECT_ROOT,
            "step 2 — discovery is scoped to my project"
        );
        assert_eq!(
            record.execution,
            ExecutionState::Completed,
            "step 2 — the session shows its real end state"
        );
        assert_eq!(
            record.preservation,
            PreservationState::ProviderOnly,
            "step 2 — nothing has been copied out yet"
        );
    }

    assert_eq!(
        filter_sessions(app.records(), "novice").len(),
        2,
        "step 3 — typing a word I remember finds both sessions"
    );
    assert_eq!(
        filter_sessions(app.records(), "completed").len(),
        2,
        "step 3 — the state shown on screen is searchable"
    );
    assert!(
        filter_sessions(app.records(), "running").is_empty(),
        "step 3 — finished work does not masquerade as running"
    );

    let codex_index = app
        .records()
        .iter()
        .position(|record| record.locator.native_id() == CODEX_SESSION)
        .unwrap();
    let deepseek_index = app
        .records()
        .iter()
        .position(|record| record.locator.native_id() == DEEPSEEK_SESSION)
        .unwrap();
    assert_eq!(
        row_label(&app.records()[codex_index]),
        CODEX_SESSION,
        "step 3 — without a title the row shows the real session id"
    );
    assert!(
        app.select_session(codex_index),
        "step 4 — I can open the Codex session's detail view"
    );

    let codex_id = app.records()[codex_index].stable_id.clone();
    assert!(
        app.begin_closure_draft(&codex_id),
        "step 4 — the closure editor opens for the selected session"
    );
    assert_eq!(
        app.closure_draft().unwrap().session_id(),
        &codex_id,
        "step 4 — the draft stays bound to its original session"
    );
    assert!(
        !app.select_session(deepseek_index),
        "step 4 — an open draft blocks switching sessions"
    );
    assert!(
        app.status().contains("discard"),
        "step 4 — the status line says how to proceed: {}",
        app.status()
    );
    assert!(
        app.discard_closure_draft(),
        "step 4 — discarding the draft saves nothing"
    );
    drop(app);

    let mut registry = Registry::open(&registry_path).unwrap();
    let mut draft = ClosureDraft::new(codex_id.clone(), None);
    draft.goal = "Recover the interrupted adapter review".into();
    draft.outcome = "Found the failing contract test and why it failed".into();
    draft.accepted_decisions =
        "Keep provider transcripts immutable\nArchive before touching the registry".into();
    draft.unresolved_work = "Re-run the focused clippy gate".into();
    draft.next_safe_action = "Reopen the worktree and run cargo test".into();
    assert!(
        !draft.can_save(),
        "step 5 — with the review box unchecked, saving stays disabled"
    );
    assert_eq!(
        draft.receipt().unwrap_err(),
        ClosureDraftError::NotReviewed,
        "step 5 — an unreviewed closure cannot be saved"
    );
    draft.reviewed = true;
    assert!(
        draft.can_save(),
        "step 5 — ticking the explicit review box enables saving"
    );
    registry
        .save_closure(&draft.receipt().unwrap())
        .expect("step 5 — the reviewed closure is saved");
    drop(registry);

    let mut registry = Registry::open(&registry_path).unwrap();
    let stored = registry
        .load_closure(&codex_id)
        .unwrap()
        .expect("step 6 — the closure survives a restart");
    assert!(
        stored.reviewed,
        "step 6 — only the reviewed version was stored"
    );
    let hits = registry.search("touching the registry").unwrap();
    assert_eq!(
        hits.len(),
        1,
        "step 6 — full-text search finds the accepted decision"
    );
    assert_eq!(
        hits[0].session.stable_id, codex_id,
        "step 6 — the hit points at the session I closed out"
    );

    let snapshots = SnapshotStore::new(&snapshots_root).unwrap();
    let source_path = match &hits[0].session.raw_history {
        RawHistoryHandle::OnDisk(path) => path.clone(),
        RawHistoryHandle::Snapshot(_) => {
            panic!("step 7 — the provider transcript is still on disk before archiving")
        }
    };
    let snapshot = snapshots
        .capture("codex:novice-codex-1", &source_path)
        .expect("step 7 — archiving first copies the exact transcript bytes");
    registry
        .archive_with_snapshot(&codex_id, &snapshot.digest, snapshot.size_bytes)
        .expect("step 7 — the archive records a durable digest binding");
    assert_eq!(
        registry.list().unwrap().len(),
        1,
        "step 7 — archived work leaves the active list"
    );
    let archived = registry.list_archived().unwrap();
    assert_eq!(archived.len(), 1, "step 7 — exactly one archived session");
    assert_eq!(
        archived[0].preservation,
        PreservationState::Snapshotted,
        "step 7 — the archive is marked snapshotted"
    );
    assert_eq!(
        registry
            .snapshot_binding(&codex_id)
            .unwrap()
            .unwrap()
            .digest,
        snapshot.digest,
        "step 7 — the binding names the exact captured bytes"
    );
    let export = dir.path().join("export.jsonl");
    let exported_bytes = snapshots.export(&snapshot.digest, &export).unwrap();
    assert_eq!(
        exported_bytes,
        codex_bytes_before.len() as u64,
        "step 7 — the export reports the full transcript size"
    );
    assert_eq!(
        fs::read(&export).unwrap(),
        codex_bytes_before,
        "step 7 — the exported snapshot is byte-identical to the provider transcript"
    );
    assert_eq!(
        registry
            .search_archived("touching the registry")
            .unwrap()
            .len(),
        1,
        "step 7 — archived closure memory stays searchable"
    );

    registry
        .unarchive(&codex_id)
        .expect("step 8 — unarchive is the one enabled lifecycle change back");
    let records = registry.list().unwrap();
    assert_eq!(records.len(), 2, "step 8 — the session is visible again");
    let restored = records
        .iter()
        .find(|record| record.stable_id == codex_id)
        .unwrap();
    assert_eq!(
        restored.execution,
        ExecutionState::Completed,
        "step 8 — unarchive changed visibility only; nothing was resumed"
    );
    assert_eq!(
        restored.preservation,
        PreservationState::Snapshotted,
        "step 8 — the snapshot binding survives until cleanup"
    );
    assert_eq!(
        fs::read(&codex_file).unwrap(),
        codex_bytes_before,
        "step 8 — the Codex transcript was never modified"
    );
    assert_eq!(
        fs::read(&deepseek_file).unwrap(),
        deepseek_bytes_before,
        "step 8 — the DeepSeek Harness transcript was never modified"
    );
    drop(registry);

    guardrails_hold(&CodexAdapter::new(&codex_root), "Codex");
    guardrails_hold(
        &DeepSeekHarnessAdapter::new(&deepseek_root),
        "DeepSeek Harness",
    );

    let delete_unknown = SessionActionPreview::evaluate(
        RequestedAction::ProviderDelete,
        ExecutionState::Unknown,
        false,
        true,
        vec![],
    );
    assert!(
        !delete_unknown.allowed,
        "step 9 — deleting an unknown-state session is blocked"
    );
    assert!(
        delete_unknown
            .blockers
            .contains(&ActionBlocker::UnknownState),
        "step 9 — the blocker names the unknown state"
    );
    assert!(
        delete_unknown
            .blockers
            .contains(&ActionBlocker::MissingClosure),
        "step 9 — the blocker names the missing closure"
    );
    assert_eq!(
        delete_unknown.expected_residuals,
        vec!["provider effects disabled in Preview"],
        "step 9 — even a permitted-looking delete keeps provider effects off in the Preview"
    );
    let trash_live = SessionActionPreview::evaluate(
        RequestedAction::MoveToSystemTrash,
        ExecutionState::Running,
        true,
        false,
        vec![],
    );
    assert!(
        trash_live.blockers.contains(&ActionBlocker::LiveSession),
        "step 9 — a live session cannot be moved to system trash"
    );
}

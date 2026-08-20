use std::fs;
use std::time::{Duration, Instant};

use session_command_center_preview::{
    ActionBlocker, ExecutionState, NativeLocator, PreservationState, ProjectRef, RawHistoryHandle,
    Registry, RequestedAction, SessionActionPreview, SessionClosureReceipt, SessionRecord,
    SnapshotStore, stable_session_id,
};
use tempfile::tempdir;

fn record(native_id: &str, title: &str, state: ExecutionState) -> SessionRecord {
    let locator = NativeLocator::new("codex", native_id);
    SessionRecord {
        stable_id: stable_session_id(&locator),
        locator,
        project: ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus"),
        title: Some(title.into()),
        workstream: Some("session-preview".into()),
        run: None,
        parent: None,
        execution: state,
        preservation: PreservationState::ProviderOnly,
        model: Some("gpt-5.6-sol".into()),
        usage: None,
        raw_history: RawHistoryHandle::OnDisk("/provider/session.jsonl".into()),
        attention: None,
    }
}

#[test]
fn registry_keeps_same_title_sessions_distinct_and_searches_closure_memory() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry
        .import(&[
            record("one", "Same title", ExecutionState::Completed),
            record("two", "Same title", ExecutionState::Interrupted),
        ])
        .unwrap();
    registry
        .save_closure(&SessionClosureReceipt {
            session_id: stable_session_id(&NativeLocator::new("codex", "one")),
            goal: "Find old work".into(),
            outcome: "Pinned the adapter contract".into(),
            accepted_decisions: vec!["Use immutable raw snapshots".into()],
            unresolved_work: vec!["Add safe lifecycle preview".into()],
            artifacts: vec!["contract.rs".into()],
            dependencies: vec![],
            next_safe_action: "Build the walking skeleton".into(),
            reviewed: true,
        })
        .unwrap();

    assert_eq!(registry.list().unwrap().len(), 2);
    let hits = registry.search("immutable snapshot").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].session.locator.native_id(), "one");
    assert_eq!(hits[0].session.project.namespace(), "delegate-to-opus");

    registry
        .archive_with_snapshot(&hits[0].session.stable_id, &"a".repeat(64), 25)
        .unwrap();
    assert_eq!(registry.list().unwrap().len(), 1);
    assert_eq!(registry.list_archived().unwrap().len(), 1);
    assert_eq!(registry.search_archived("immutable").unwrap().len(), 1);
    registry.unarchive(&hits[0].session.stable_id).unwrap();
    assert_eq!(registry.list().unwrap().len(), 2);
}

#[test]
fn search_indexes_state_and_lineage() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    let mut child = record("child", "Child", ExecutionState::Interrupted);
    let parent = stable_session_id(&NativeLocator::new("codex", "parent"));
    child.parent = Some(parent.clone());
    registry.import(&[child]).unwrap();

    assert_eq!(registry.search("interrupted").unwrap().len(), 1);
    assert_eq!(registry.search(parent.as_str()).unwrap().len(), 1);
}

#[test]
fn archived_snapshot_binding_survives_reimport_and_unarchive() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("registry.sqlite");
    let digest = "b".repeat(64);
    let id = stable_session_id(&NativeLocator::new("codex", "one"));
    {
        let mut registry = Registry::open(&path).unwrap();
        registry
            .import(&[record("one", "Snapshot me", ExecutionState::Completed)])
            .unwrap();
        registry.archive_with_snapshot(&id, &digest, 42).unwrap();
        registry
            .import(&[record("one", "Rediscovered", ExecutionState::Completed)])
            .unwrap();
    }

    let registry = Registry::open(path).unwrap();
    let archived = registry.list_archived().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].preservation, PreservationState::Snapshotted);
    assert!(matches!(
        archived[0].raw_history,
        RawHistoryHandle::OnDisk(_)
    ));
    assert_eq!(
        registry.snapshot_binding(&id).unwrap().unwrap().digest,
        digest
    );
    registry.unarchive(&id).unwrap();
    assert!(matches!(
        registry.list().unwrap()[0].raw_history,
        RawHistoryHandle::OnDisk(_)
    ));
}

#[test]
fn out_of_range_usage_marks_one_record_without_hiding_the_list() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    let mut hostile = record("hostile", "Hostile usage", ExecutionState::Unknown);
    hostile.usage = Some(session_command_center_preview::TokenUsage {
        input_tokens: Some(u64::MAX),
        ..Default::default()
    });
    registry
        .import(&[record("good", "Good", ExecutionState::Completed), hostile])
        .unwrap();

    let records = registry.list().unwrap();
    assert_eq!(records.len(), 2);
    let hostile = records
        .iter()
        .find(|record| record.locator.native_id() == "hostile")
        .unwrap();
    assert!(
        hostile
            .attention
            .as_deref()
            .unwrap()
            .contains("token count")
    );
    assert!(hostile.usage.is_none());
}

#[test]
fn immutable_snapshot_is_content_addressed_idempotent_exportable_and_cleanupable() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("source.jsonl");
    fs::write(&source, b"immutable provider bytes\n").unwrap();
    let store = SnapshotStore::new(dir.path().join("snapshots")).unwrap();

    let first = store.capture("codex:one", &source).unwrap();
    let second = store.capture("codex:one", &source).unwrap();
    assert_eq!(first.digest, second.digest);
    assert_eq!(first.size_bytes, 25);
    assert_eq!(
        fs::read(&first.path).unwrap(),
        b"immutable provider bytes\n"
    );
    assert_eq!(fs::read(&source).unwrap(), b"immutable provider bytes\n");

    let export = dir.path().join("export.jsonl");
    store.export(&first.digest, &export).unwrap();
    assert_eq!(fs::read(export).unwrap(), b"immutable provider bytes\n");
    let receipt = store.cleanup(&first.digest).unwrap();
    assert_eq!(receipt.removed_bytes, 25);
    assert!(!first.path.exists());
}

#[test]
fn destructive_preview_blocks_unknown_live_missing_closure_and_sole_knowledge() {
    let preview = SessionActionPreview::evaluate(
        RequestedAction::ProviderDelete,
        ExecutionState::Unknown,
        false,
        true,
        vec!["child".into()],
    );
    assert!(!preview.allowed);
    assert!(preview.blockers.contains(&ActionBlocker::UnknownState));
    assert!(preview.blockers.contains(&ActionBlocker::MissingClosure));
    assert!(
        preview
            .blockers
            .contains(&ActionBlocker::SoleKnowledgeOwner)
    );
    assert_eq!(preview.affected_descendants, vec!["child"]);

    let live = SessionActionPreview::evaluate(
        RequestedAction::MoveToSystemTrash,
        ExecutionState::Running,
        true,
        false,
        vec![],
    );
    assert!(live.blockers.contains(&ActionBlocker::LiveSession));

    let archive = SessionActionPreview::evaluate(
        RequestedAction::RegistryArchive,
        ExecutionState::Running,
        false,
        false,
        vec![],
    );
    assert!(
        archive.allowed,
        "registry archive never stops or resumes work"
    );
}

#[test]
fn registry_reopens_with_sessions_closure_and_pending_operation_intact() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("registry.sqlite");
    {
        let mut registry = Registry::open(&path).unwrap();
        registry
            .import(&[record("one", "Replay me", ExecutionState::Completed)])
            .unwrap();
        registry.start_operation("import:codex").unwrap();
    }
    let registry = Registry::open(path).unwrap();
    assert_eq!(registry.list().unwrap().len(), 1);
    assert_eq!(registry.pending_operations().unwrap(), vec!["import:codex"]);
}

#[test]
fn sixty_session_import_and_search_meet_preview_budget() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    let records: Vec<_> = (0..60)
        .map(|index| {
            let state = match index % 4 {
                0 => ExecutionState::Running,
                1 => ExecutionState::Interrupted,
                2 => ExecutionState::Completed,
                _ => ExecutionState::Unknown,
            };
            record(&format!("session-{index}"), "Repeated title", state)
        })
        .collect();

    let import_started = Instant::now();
    registry.import(&records).unwrap();
    assert!(import_started.elapsed() < Duration::from_secs(2));
    assert_eq!(registry.list().unwrap().len(), 60);

    let mut samples = Vec::with_capacity(25);
    for _ in 0..25 {
        let started = Instant::now();
        assert_eq!(registry.search("Repeated").unwrap().len(), 60);
        samples.push(started.elapsed());
    }
    samples.sort();
    assert!(
        samples[23] < Duration::from_millis(100),
        "p95={:?}",
        samples[23]
    );
}

#[test]
fn unreviewed_closure_and_invalid_snapshot_digest_fail_closed() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry
        .import(&[record("one", "Needs review", ExecutionState::Completed)])
        .unwrap();
    let receipt = SessionClosureReceipt {
        session_id: stable_session_id(&NativeLocator::new("codex", "one")),
        goal: "goal".into(),
        outcome: "unreviewed model text".into(),
        accepted_decisions: vec![],
        unresolved_work: vec![],
        artifacts: vec![],
        dependencies: vec![],
        next_safe_action: "review".into(),
        reviewed: false,
    };
    assert!(registry.save_closure(&receipt).is_err());
    assert!(registry.search("unreviewed model text").unwrap().is_empty());

    registry
        .import(&[record("one", "Updated title", ExecutionState::Completed)])
        .unwrap();
    assert_eq!(registry.list().unwrap().len(), 1);
    assert_eq!(
        registry.list().unwrap()[0].title.as_deref(),
        Some("Updated title")
    );

    let store = SnapshotStore::new(dir.path().join("snapshots")).unwrap();
    assert!(store.cleanup("../provider-session").is_err());
    assert!(
        store
            .export("not-a-digest", &dir.path().join("out"))
            .is_err()
    );
}

#[cfg(unix)]
#[test]
fn snapshot_export_and_cleanup_reject_tampered_symlink_entries() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().unwrap();
    let root = dir.path().join("snapshots");
    let store = SnapshotStore::new(&root).unwrap();
    let outside = dir.path().join("outside");
    fs::write(&outside, b"outside bytes").unwrap();
    let digest = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(b"outside bytes"));
    symlink(&outside, root.join(&digest)).unwrap();

    assert!(store.export(&digest, &dir.path().join("export")).is_err());
    assert!(store.cleanup(&digest).is_err());
    assert_eq!(fs::read(outside).unwrap(), b"outside bytes");
}

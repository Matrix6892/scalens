use std::fs;

use session_command_center_preview::{
    ClosureDraft, ClosureDraftError, ExecutionState, NativeLocator, PreservationState, ProjectRef,
    RawHistoryHandle, Registry, SessionClosureReceipt, SessionRecord, StableSessionId,
    stable_session_id,
};
#[cfg(feature = "gui")]
use session_command_center_preview::{CommandCenterApp, SnapshotStore};
use tempfile::tempdir;

fn record(native_id: &str) -> SessionRecord {
    let locator = NativeLocator::new("codex", native_id);
    SessionRecord {
        stable_id: stable_session_id(&locator),
        locator,
        project: ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus"),
        title: Some(format!("Session {native_id}")),
        workstream: None,
        run: None,
        parent: None,
        execution: ExecutionState::Completed,
        preservation: PreservationState::ProviderOnly,
        model: None,
        usage: None,
        raw_history: RawHistoryHandle::OnDisk(format!("/provider/{native_id}.jsonl").into()),
        attention: None,
    }
}

fn receipt(session_id: &StableSessionId) -> SessionClosureReceipt {
    SessionClosureReceipt {
        session_id: session_id.clone(),
        goal: "Find old work".into(),
        outcome: "Pinned the adapter contract".into(),
        accepted_decisions: vec!["Keep immutable raw snapshots".into()],
        unresolved_work: vec!["Wire closure editor tests".into()],
        artifacts: vec!["contract.rs".into()],
        dependencies: vec!["registry.sqlite".into()],
        next_safe_action: "Build the walking skeleton".into(),
        reviewed: true,
    }
}

#[test]
fn blank_or_unreviewed_closure_cannot_become_project_memory() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&[record("one")]).unwrap();
    let id = stable_session_id(&NativeLocator::new("codex", "one"));

    let mut blank = receipt(&id);
    blank.goal = "   ".into();
    let mut unchecked = receipt(&id);
    unchecked.reviewed = false;
    assert!(registry.save_closure(&blank).is_err());
    assert!(registry.save_closure(&unchecked).is_err());
    assert!(registry.load_closure(&id).unwrap().is_none());

    let mut draft = ClosureDraft::new(id, None);
    draft.outcome = "Outcome".into();
    draft.next_safe_action = "Next".into();
    draft.reviewed = true;
    assert_eq!(draft.receipt().unwrap_err(), ClosureDraftError::BlankGoal);
    draft.goal = "Goal".into();
    draft.reviewed = false;
    assert_eq!(draft.receipt().unwrap_err(), ClosureDraftError::NotReviewed);
}

#[test]
fn reviewed_closure_reopens_and_matches_decision_and_unresolved_queries() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("registry.sqlite");
    let id = stable_session_id(&NativeLocator::new("codex", "one"));
    let expected = receipt(&id);
    {
        let mut registry = Registry::open(&path).unwrap();
        registry.import(&[record("one")]).unwrap();
        registry.save_closure(&expected).unwrap();
    }

    let registry = Registry::open(&path).unwrap();
    assert_eq!(registry.load_closure(&id).unwrap(), Some(expected));
    assert_eq!(registry.search("immutable raw snapshots").unwrap().len(), 1);
    assert_eq!(registry.search("closure editor tests").unwrap().len(), 1);
}

#[test]
fn updating_closure_replaces_old_searchable_text() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&[record("one")]).unwrap();
    let id = stable_session_id(&NativeLocator::new("codex", "one"));

    let mut first = receipt(&id);
    first.accepted_decisions = vec!["Use wax seals".into()];
    registry.save_closure(&first).unwrap();
    assert_eq!(registry.search("wax").unwrap().len(), 1);

    let mut second = receipt(&id);
    second.accepted_decisions = vec!["Use laser printing".into()];
    registry.save_closure(&second).unwrap();
    assert!(registry.search("wax").unwrap().is_empty());
    assert_eq!(registry.search("laser printing").unwrap().len(), 1);
}

#[test]
fn line_lists_are_trimmed_without_reordering() {
    let id = stable_session_id(&NativeLocator::new("codex", "one"));
    let draft = ClosureDraft {
        session_id: id,
        goal: " Goal ".into(),
        outcome: " Outcome ".into(),
        accepted_decisions: " first \n\n second\t\nthird ".into(),
        unresolved_work: "\n".into(),
        artifacts: "a\nb".into(),
        dependencies: " one\n two ".into(),
        next_safe_action: " Next ".into(),
        reviewed: true,
    };
    let saved = draft.receipt().unwrap();
    assert_eq!(saved.goal, "Goal");
    assert_eq!(saved.accepted_decisions, vec!["first", "second", "third"]);
    assert!(saved.unresolved_work.is_empty());
    assert_eq!(saved.dependencies, vec!["one", "two"]);
    assert_eq!(saved.next_safe_action, "Next");
}

#[cfg(feature = "gui")]
#[test]
fn draft_for_session_a_blocks_retargeting_to_b() {
    let dir = tempdir().unwrap();
    let data = dir.path().join("data");
    let mut registry = Registry::open(data.join("registry.sqlite")).unwrap();
    registry.import(&[record("a"), record("b")]).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut app = CommandCenterApp::with_storage(registry.list().unwrap(), registry, snapshots);
    let index_a = app
        .records()
        .iter()
        .position(|item| item.locator.native_id() == "a")
        .unwrap();
    let index_b = app
        .records()
        .iter()
        .position(|item| item.locator.native_id() == "b")
        .unwrap();
    let id_a = app.records()[index_a].stable_id.clone();

    assert!(app.select_session(index_a));
    assert!(app.begin_closure_draft(&id_a));
    assert!(!app.select_session(index_b));
    assert_eq!(app.selected(), Some(index_a));
    assert_eq!(app.closure_draft().unwrap().session_id(), &id_a);
    assert!(app.discard_closure_draft());
    assert!(app.select_session(index_b));
}

#[test]
fn saving_closure_does_not_modify_provider_bytes() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("raw.jsonl");
    fs::write(&source, b"provider transcript bytes\n").unwrap();
    let mut session = record("one");
    session.raw_history = RawHistoryHandle::OnDisk(source.clone());
    let id = session.stable_id.clone();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&[session]).unwrap();
    registry.save_closure(&receipt(&id)).unwrap();
    assert_eq!(fs::read(source).unwrap(), b"provider transcript bytes\n");
}

#[cfg(feature = "gui")]
#[test]
fn corrupt_stored_closure_blocks_editing_instead_of_overwriting() {
    use rusqlite::Connection;

    let dir = tempdir().unwrap();
    let data = dir.path().join("data");
    let path = data.join("registry.sqlite");
    let id = stable_session_id(&NativeLocator::new("codex", "one"));
    {
        let mut registry = Registry::open(&path).unwrap();
        registry.import(&[record("one")]).unwrap();
        registry.save_closure(&receipt(&id)).unwrap();
    }
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE closures SET accepted_decisions='not json' WHERE session_id=?1",
            [id.as_str()],
        )
        .unwrap();

    let registry = Registry::open(&path).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut app = CommandCenterApp::with_storage(registry.list().unwrap(), registry, snapshots);
    assert!(app.select_session(0));
    assert!(app.status().contains("Could not read stored closure"));
    assert!(!app.begin_closure_draft(&id));
    assert!(app.closure_draft().is_none());
    assert!(app.status().contains("editing blocked"));
}

#[cfg(feature = "gui")]
use std::fs;
#[cfg(feature = "gui")]
use std::path::{Path, PathBuf};

use session_command_center_preview::{
    AdapterError, ExecutionState, NativeLocator, PreservationState, ProjectRef, RawHistoryHandle,
    Registry, SessionOperation, SessionRecord, apply_refresh, stable_session_id,
};
#[cfg(feature = "gui")]
use session_command_center_preview::{
    CommandCenterApp, REFRESH_SOURCES_LABEL, SnapshotStore, SourceRefresher,
};
use tempfile::tempdir;

const PROJECT_ROOT: &str = "/work/delegate-to-opus";

fn project() -> ProjectRef {
    ProjectRef::new("delegate-to-opus", PROJECT_ROOT)
}

#[cfg(feature = "gui")]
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

#[cfg(feature = "gui")]
fn write_deepseek_session(root: &Path, id: &str) {
    let session_dir = root.join(format!("project/{id}"));
    fs::create_dir_all(&session_dir).unwrap();
    let raw = format!(
        concat!(
            r#"{{"type":"session","version":0,"id":"{0}","createdAt":1,"cwd":"{1}","origin":"cli","delegationDepth":0}}"#,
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

fn provider_record(provider: &str, native_id: &str, title: &str) -> SessionRecord {
    let locator = NativeLocator::new(provider, native_id);
    SessionRecord {
        stable_id: stable_session_id(&locator),
        locator,
        project: project(),
        title: Some(title.into()),
        workstream: None,
        run: None,
        parent: None,
        execution: ExecutionState::Completed,
        preservation: PreservationState::ProviderOnly,
        model: None,
        usage: None,
        raw_history: RawHistoryHandle::OnDisk(
            format!("/provider/{provider}/{native_id}.jsonl").into(),
        ),
        attention: None,
    }
}

#[cfg(feature = "gui")]
fn fixture_roots(dir: &Path) -> (PathBuf, PathBuf) {
    let codex_root = dir.join("codex");
    let deepseek_root = dir.join("dsh");
    fs::create_dir_all(&codex_root).unwrap();
    fs::create_dir_all(&deepseek_root).unwrap();
    (codex_root, deepseek_root)
}

#[cfg(feature = "gui")]
#[test]
fn session_created_after_app_construction_becomes_visible_after_explicit_refresh() {
    let dir = tempdir().unwrap();
    let (codex_root, deepseek_root) = fixture_roots(dir.path());
    write_codex_session(&codex_root, "one");

    let data = dir.path().join("data");
    let mut registry = Registry::open(data.join("registry.sqlite")).unwrap();
    let sources = SourceRefresher::new(project(), &codex_root, &deepseek_root);
    sources.refresh(&mut registry).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut app =
        CommandCenterApp::with_sources(registry.list().unwrap(), registry, snapshots, sources);
    assert_eq!(app.records().len(), 1);

    write_codex_session(&codex_root, "two");

    assert!(app.refresh_sources());
    assert!(
        app.records()
            .iter()
            .any(|record| record.locator.native_id() == "two")
    );
    assert_eq!(app.records().len(), 2);
    assert!(app.status().contains("Refreshed sources: 2 sessions"));
}

#[test]
fn partial_failure_imports_success_and_preserves_prior_registry_rows() {
    let dir = tempdir().unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry
        .import(&[provider_record("codex", "prior", "Prior")])
        .unwrap();

    let outcome = apply_refresh(
        &mut registry,
        Ok(vec![provider_record("codex", "fresh", "Fresh")]),
        Err(AdapterError::unknown(
            SessionOperation::Discover,
            "simulated outage",
        )),
    )
    .unwrap();
    assert_eq!(outcome.imported, 1);
    assert!(outcome.warnings[0].starts_with("DeepSeek Harness"));
    assert!(outcome.warnings[0].contains("simulated outage"));
    assert_eq!(registry.list().unwrap().len(), 2);
}

#[cfg(feature = "gui")]
#[test]
fn archived_snapshot_binding_survives_refresh() {
    let dir = tempdir().unwrap();
    let (codex_root, deepseek_root) = fixture_roots(dir.path());
    write_codex_session(&codex_root, "one");

    let data = dir.path().join("data");
    let registry_path = data.join("registry.sqlite");
    let digest = "c".repeat(64);
    let id = stable_session_id(&NativeLocator::new("codex", "one"));
    {
        let mut registry = Registry::open(&registry_path).unwrap();
        SourceRefresher::new(project(), &codex_root, &deepseek_root)
            .refresh(&mut registry)
            .unwrap();
        registry.archive_with_snapshot(&id, &digest, 42).unwrap();
    }

    let registry = Registry::open(&registry_path).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut app = CommandCenterApp::with_sources(
        registry.list().unwrap(),
        registry,
        snapshots,
        SourceRefresher::new(project(), &codex_root, &deepseek_root),
    );
    assert!(app.refresh_sources());
    assert!(app.records().is_empty());

    let registry = Registry::open(&registry_path).unwrap();
    let archived = registry.list_archived().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].preservation, PreservationState::Snapshotted);
    assert_eq!(
        registry.snapshot_binding(&id).unwrap().unwrap().digest,
        digest
    );
}

#[cfg(feature = "gui")]
#[test]
fn refresh_leaves_provider_source_bytes_unchanged() {
    let dir = tempdir().unwrap();
    let (codex_root, deepseek_root) = fixture_roots(dir.path());
    write_codex_session(&codex_root, "one");
    write_deepseek_session(&deepseek_root, "worker");

    let codex_path = codex_root.join("one.jsonl");
    let deepseek_path = deepseek_root.join("project/worker/session.jsonl.zstd");
    let before_codex = fs::read(&codex_path).unwrap();
    let before_deepseek = fs::read(&deepseek_path).unwrap();

    let data = dir.path().join("data");
    let registry = Registry::open(data.join("registry.sqlite")).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut app = CommandCenterApp::with_sources(
        registry.list().unwrap(),
        registry,
        snapshots,
        SourceRefresher::new(project(), &codex_root, &deepseek_root),
    );
    assert!(app.refresh_sources());
    assert_eq!(app.records().len(), 2);
    assert_eq!(fs::read(&codex_path).unwrap(), before_codex);
    assert_eq!(fs::read(&deepseek_path).unwrap(), before_deepseek);
}

#[cfg(feature = "gui")]
#[test]
fn refresh_action_is_exposed_and_unconfigured_apps_fail_closed() {
    assert_eq!(REFRESH_SOURCES_LABEL, "Refresh sources");

    let mut unconfigured = CommandCenterApp::new(Vec::new());
    assert!(!unconfigured.can_refresh());
    assert!(!unconfigured.refresh_sources());

    let dir = tempdir().unwrap();
    let data = dir.path().join("data");
    let registry = Registry::open(data.join("registry.sqlite")).unwrap();
    let snapshots = SnapshotStore::new(data.join("snapshots")).unwrap();
    let mut storage_only = CommandCenterApp::with_storage(Vec::new(), registry, snapshots);
    assert!(!storage_only.can_refresh());
    assert!(!storage_only.refresh_sources());
}

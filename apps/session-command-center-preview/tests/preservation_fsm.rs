//! Regressions for `scalens.session-preservation.v1`: the typed preservation
//! transition, the validation of persisted bindings, and the Registry-owned
//! archive/cleanup coordinator that Preview actually calls.
//!
//! Each case names the next real consumer — a reopened registry, an export, a
//! second connection — because preserved rows alone never proved that the bytes
//! behind them survived.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;

use session_command_center_preview::{
    ExecutionState, NativeLocator, PreservationState, ProjectRef, RawHistoryHandle, Registry,
    SessionRecord, SnapshotBinding, SnapshotStore, StableSessionId, stable_session_id,
};
use tempfile::tempdir;

const TRANSCRIPT: &[u8] = b"exact provider transcript bytes\n";

fn id(native_id: &str) -> StableSessionId {
    stable_session_id(&NativeLocator::new("codex", native_id))
}

fn source_file(directory: &Path, native_id: &str) -> PathBuf {
    let path = directory.join(format!("{native_id}.jsonl"));
    fs::write(&path, TRANSCRIPT).unwrap();
    path
}

fn record(native_id: &str, source: &Path) -> SessionRecord {
    let locator = NativeLocator::new("codex", native_id);
    SessionRecord {
        stable_id: stable_session_id(&locator),
        locator,
        project: ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus"),
        title: Some(format!("Session {native_id}")),
        workstream: Some("session-preview".into()),
        run: None,
        parent: None,
        execution: ExecutionState::Completed,
        preservation: PreservationState::ProviderOnly,
        model: Some("gpt-6-astra".into()),
        usage: None,
        raw_history: RawHistoryHandle::OnDisk(source.to_path_buf()),
        attention: None,
    }
}

/// Two sessions whose provider transcripts hold identical bytes, so one
/// content-addressed snapshot backs both bindings.
fn shared_source_registry(directory: &Path) -> (Registry, SnapshotStore) {
    let source_a = source_file(directory, "a");
    let source_b = source_file(directory, "b");
    let mut registry = Registry::open(directory.join("registry.sqlite")).unwrap();
    registry
        .import(&[record("a", &source_a), record("b", &source_b)])
        .unwrap();
    let store = SnapshotStore::new(directory.join("snapshots")).unwrap();
    (registry, store)
}

#[test]
fn archived_removal_and_invalid_bindings_refuse_without_corrupting_the_registry() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let source = source_file(directory.path(), "one");
    let mut registry = Registry::open(&path).unwrap();
    registry.import(&[record("one", &source)]).unwrap();
    let one = id("one");
    let digest = "a".repeat(64);
    registry.archive_with_snapshot(&one, &digest, 25).unwrap();

    let refusal = format!("{:#}", registry.remove_snapshot_binding(&one).unwrap_err());
    assert!(
        refusal.contains("archived session keeps its snapshot binding"),
        "{refusal}"
    );
    assert_eq!(
        registry.snapshot_binding(&one).unwrap(),
        Some(SnapshotBinding {
            digest: digest.clone(),
            size_bytes: 25,
        }),
        "a refused removal leaves the binding exactly as it was"
    );
    assert_eq!(registry.list_archived().unwrap().len(), 1);
    assert_eq!(
        registry.list_archived().unwrap()[0].preservation,
        PreservationState::Snapshotted
    );

    for bad in [
        String::new(),
        "not-a-digest".into(),
        "../provider-session".into(),
        "a".repeat(63),
        "a".repeat(65),
        "g".repeat(64),
        format!("{}\n", "a".repeat(63)),
    ] {
        assert!(
            registry.archive_with_snapshot(&one, &bad, 25).is_err(),
            "digest {bad:?} is not a SHA-256 binding"
        );
    }
    assert!(
        registry
            .archive_with_snapshot(&one, &"b".repeat(64), u64::MAX)
            .is_err(),
        "a size SQLite cannot hold is refused instead of truncated"
    );
    assert_eq!(
        registry.snapshot_binding(&one).unwrap(),
        Some(SnapshotBinding {
            digest: digest.clone(),
            size_bytes: 25,
        }),
        "no refused archive left a half-written binding"
    );

    registry
        .archive_with_snapshot(&one, &"A".repeat(64), 7)
        .unwrap();
    assert_eq!(
        registry.snapshot_binding(&one).unwrap(),
        Some(SnapshotBinding {
            digest: "a".repeat(64),
            size_bytes: 7,
        }),
        "a valid SHA-256 is normalized to lowercase"
    );

    drop(registry);
    let mut registry = Registry::open(&path).unwrap();
    assert_eq!(registry.list_archived().unwrap().len(), 1);
    registry.unarchive(&one).unwrap();
    assert!(
        registry.snapshot_binding(&one).unwrap().is_some(),
        "unarchive keeps the binding"
    );
    registry.remove_snapshot_binding(&one).unwrap();
    assert_eq!(registry.snapshot_binding(&one).unwrap(), None);
    assert_eq!(
        registry.list().unwrap()[0].preservation,
        PreservationState::ProviderOnly
    );
}

#[test]
fn corrupt_persisted_binding_refuses_instead_of_reading_zero_bytes() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let source = source_file(directory.path(), "one");
    let store = SnapshotStore::new(directory.path().join("snapshots")).unwrap();
    let one = id("one");
    let digest = "c".repeat(64);
    {
        let mut registry = Registry::open(&path).unwrap();
        registry.import(&[record("one", &source)]).unwrap();
        registry.archive_with_snapshot(&one, &digest, 42).unwrap();
        registry.unarchive(&one).unwrap();
    }

    for (corruption, expected) in [
        ("UPDATE session_snapshots SET size_bytes=-5", "negative"),
        (
            "UPDATE session_snapshots SET size_bytes=42, digest='../escape'",
            "hexadecimal",
        ),
    ] {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.execute(corruption, []).unwrap();
        drop(connection);

        let mut registry = Registry::open(&path).unwrap();
        let error = format!("{:#}", registry.snapshot_binding(&one).unwrap_err());
        assert!(error.contains(expected), "{error}");
        assert!(error.contains(one.as_str()), "the error names the record");
        assert!(
            registry.cleanup_snapshot(&store, &one).is_err(),
            "an unreadable binding blocks the destructive transition"
        );
        assert!(registry.remove_snapshot_binding(&one).is_err());
        assert_eq!(
            registry.list().unwrap().len(),
            1,
            "one damaged binding does not hide the session list"
        );

        let connection = rusqlite::Connection::open(&path).unwrap();
        let stored: (String, i64) = connection
            .query_row(
                "SELECT digest,size_bytes FROM session_snapshots WHERE session_id=?1",
                [one.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            stored.1,
            if expected == "negative" { -5 } else { 42 },
            "the damaged row keeps its bytes as evidence"
        );
    }
}

#[test]
fn cleanup_keeps_bytes_a_shared_archived_binding_still_names() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let (mut registry, store) = shared_source_registry(directory.path());
    let (a, b) = (id("a"), id("b"));

    let binding_a = registry.archive_with_capture(&store, &a).unwrap();
    let binding_b = registry.archive_with_capture(&store, &b).unwrap();
    assert_eq!(
        binding_a, binding_b,
        "identical transcripts share one content-addressed snapshot"
    );
    assert_eq!(binding_b.size_bytes, TRANSCRIPT.len() as u64);

    registry.unarchive(&a).unwrap();
    let cleanup = registry.cleanup_snapshot(&store, &a).unwrap().unwrap();
    assert!(cleanup.retained, "another session still names these bytes");
    assert_eq!(cleanup.removed_bytes, 0);
    assert_eq!(registry.snapshot_binding(&a).unwrap(), None);
    assert_eq!(
        fs::read(directory.path().join("a.jsonl")).unwrap(),
        TRANSCRIPT,
        "cleanup never edits the provider source"
    );
    assert_eq!(
        fs::read(directory.path().join("b.jsonl")).unwrap(),
        TRANSCRIPT
    );

    drop(registry);
    let mut registry = Registry::open(&path).unwrap();
    let store = SnapshotStore::new(directory.path().join("snapshots")).unwrap();
    let archived = registry.list_archived().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].stable_id, b);
    assert_eq!(archived[0].preservation, PreservationState::Snapshotted);
    assert_eq!(
        registry.snapshot_binding(&b).unwrap(),
        Some(binding_b.clone())
    );
    let export = directory.path().join("export-b.jsonl");
    assert_eq!(
        store.export(&binding_b.digest, &export).unwrap(),
        TRANSCRIPT.len() as u64
    );
    assert_eq!(
        fs::read(&export).unwrap(),
        TRANSCRIPT,
        "the reopened registry exports the exact archived bytes"
    );

    assert!(
        registry.cleanup_snapshot(&store, &b).is_err(),
        "an archived session keeps its snapshot"
    );
    registry.unarchive(&b).unwrap();
    let cleanup = registry.cleanup_snapshot(&store, &b).unwrap().unwrap();
    assert!(!cleanup.retained, "the last reference releases the bytes");
    assert_eq!(cleanup.removed_bytes, TRANSCRIPT.len() as u64);
    assert_eq!(
        registry.cleanup_snapshot(&store, &b).unwrap(),
        None,
        "a repeated cleanup finds nothing left to release"
    );
    assert!(
        store
            .export(&binding_b.digest, &directory.path().join("export-gone"))
            .is_err()
    );
    assert_eq!(
        fs::read(directory.path().join("b.jsonl")).unwrap(),
        TRANSCRIPT
    );
}

#[test]
fn cleanup_keeps_bytes_a_raw_snapshot_handle_still_names() {
    let directory = tempdir().unwrap();
    let (mut registry, store) = shared_source_registry(directory.path());
    let a = id("a");
    let binding = registry.archive_with_capture(&store, &a).unwrap();

    let mut snapshot_only = record("c", &directory.path().join("a.jsonl"));
    snapshot_only.raw_history = RawHistoryHandle::Snapshot(binding.digest.clone());
    registry.import(&[snapshot_only]).unwrap();

    registry.unarchive(&a).unwrap();
    let cleanup = registry.cleanup_snapshot(&store, &a).unwrap().unwrap();
    assert!(
        cleanup.retained,
        "a session whose only history is this snapshot still names the bytes"
    );
    let export = directory.path().join("export-c.jsonl");
    assert_eq!(
        store.export(&binding.digest, &export).unwrap(),
        TRANSCRIPT.len() as u64
    );
    assert_eq!(fs::read(&export).unwrap(), TRANSCRIPT);

    let c = id("c");
    registry
        .archive_with_snapshot(&c, &binding.digest, binding.size_bytes)
        .unwrap();
    registry.unarchive(&c).unwrap();
    let refusal = format!("{:#}", registry.cleanup_snapshot(&store, &c).unwrap_err());
    assert!(
        refusal.contains("no provider transcript"),
        "cleanup never removes the only copy of a transcript: {refusal}"
    );
    assert_eq!(
        registry.snapshot_binding(&c).unwrap(),
        Some(binding.clone()),
        "the refusal left the binding in place"
    );
    assert!(
        registry
            .archive_with_capture(&store, &c)
            .unwrap_err()
            .to_string()
            .contains("no provider transcript")
    );
}

#[cfg(unix)]
#[test]
fn cleanup_failure_leaves_orphan_bytes_not_a_dangling_binding() {
    use std::os::unix::fs::PermissionsExt;

    // Root ignores the directory permission this case relies on.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let snapshots = directory.path().join("snapshots");
    let (mut registry, store) = shared_source_registry(directory.path());
    let a = id("a");
    let binding = registry.archive_with_capture(&store, &a).unwrap();
    registry.unarchive(&a).unwrap();

    fs::set_permissions(&snapshots, fs::Permissions::from_mode(0o555)).unwrap();
    let error = format!("{:#}", registry.cleanup_snapshot(&store, &a).unwrap_err());
    fs::set_permissions(&snapshots, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        error.contains("bytes could not be removed"),
        "the failure is reported, not swallowed: {error}"
    );

    let snapshot_path = snapshots.join(&binding.digest);
    assert_eq!(
        fs::read(&snapshot_path).unwrap(),
        TRANSCRIPT,
        "safe extra bytes may stay behind"
    );
    drop(registry);
    let mut registry = Registry::open(&path).unwrap();
    assert_eq!(
        registry.snapshot_binding(&a).unwrap(),
        None,
        "the unbinding committed before the bytes were touched"
    );
    assert_eq!(
        registry.list().unwrap().len(),
        2,
        "the next consumer still opens the registry"
    );
    assert_eq!(
        registry.cleanup_snapshot(&store, &a).unwrap(),
        None,
        "replaying cleanup after the failure is a no-op"
    );
    assert_eq!(fs::read(&snapshot_path).unwrap(), TRANSCRIPT);

    let rebound = registry.archive_with_capture(&store, &a).unwrap();
    assert_eq!(
        rebound, binding,
        "archiving again reuses the retained bytes"
    );
    let export = directory.path().join("export-a.jsonl");
    assert_eq!(
        store.export(&rebound.digest, &export).unwrap(),
        TRANSCRIPT.len() as u64
    );
    assert_eq!(fs::read(&export).unwrap(), TRANSCRIPT);
}

#[test]
fn cleanup_sees_a_binding_committed_by_another_connection() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let (mut first, store) = shared_source_registry(directory.path());
    let mut second = Registry::open(&path).unwrap();
    let (a, b) = (id("a"), id("b"));

    first.archive_with_capture(&store, &a).unwrap();
    first.unarchive(&a).unwrap();
    let binding_b = second.archive_with_capture(&store, &b).unwrap();

    let cleanup = first.cleanup_snapshot(&store, &a).unwrap().unwrap();
    assert!(
        cleanup.retained,
        "the reference check reads the SQLite owner, not one connection's own writes"
    );
    assert_eq!(
        second.snapshot_binding(&b).unwrap(),
        Some(binding_b.clone())
    );
    let export = directory.path().join("export-b.jsonl");
    assert_eq!(
        store.export(&binding_b.digest, &export).unwrap(),
        TRANSCRIPT.len() as u64
    );
    assert_eq!(fs::read(&export).unwrap(), TRANSCRIPT);
}

#[test]
fn concurrent_capture_and_cleanup_never_strand_a_binding_without_its_bytes() {
    for round in 0..8 {
        let directory = tempdir().unwrap();
        let path = directory.path().join("registry.sqlite");
        let snapshots = directory.path().join("snapshots");
        let (mut first, store) = shared_source_registry(directory.path());
        let mut second = Registry::open(&path).unwrap();
        let (a, b) = (id("a"), id("b"));
        first.archive_with_capture(&store, &a).unwrap();
        first.unarchive(&a).unwrap();

        let start = Arc::new(Barrier::new(2));
        let cleanup_start = Arc::clone(&start);
        let cleanup_store = SnapshotStore::new(&snapshots).unwrap();
        let cleanup_id = a.clone();
        let cleanup = thread::spawn(move || {
            cleanup_start.wait();
            first.cleanup_snapshot(&cleanup_store, &cleanup_id)
        });
        let archive_store = SnapshotStore::new(&snapshots).unwrap();
        let archive_id = b.clone();
        let archive = thread::spawn(move || {
            start.wait();
            second.archive_with_capture(&archive_store, &archive_id)
        });
        let cleanup = cleanup.join().unwrap();
        let archive = archive.join().unwrap();

        let registry = Registry::open(&path).unwrap();
        let sessions = registry
            .list()
            .unwrap()
            .into_iter()
            .chain(registry.list_archived().unwrap());
        for session in sessions {
            let Some(binding) = registry.snapshot_binding(&session.stable_id).unwrap() else {
                continue;
            };
            let export = directory.path().join(format!("export-{round}.jsonl"));
            store
                .export(&binding.digest, &export)
                .unwrap_or_else(|error| {
                    panic!(
                        "round {round}: {} still binds {} without its bytes: {error:#}",
                        session.locator.native_id(),
                        binding.digest
                    )
                });
            assert_eq!(fs::read(&export).unwrap(), TRANSCRIPT);
        }
        if archive.is_ok() {
            assert!(registry.snapshot_binding(&b).unwrap().is_some());
        }
        if matches!(cleanup, Ok(Some(_))) {
            assert_eq!(registry.snapshot_binding(&a).unwrap(), None);
        }
    }
}

#[test]
fn running_reimport_preserves_archive_binding_and_execution_observation() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("registry.sqlite");
    let (mut registry, store) = shared_source_registry(directory.path());
    let a = id("a");
    let binding = registry.archive_with_capture(&store, &a).unwrap();

    let mut running = record("a", &directory.path().join("a.jsonl"));
    running.execution = ExecutionState::Running;
    running.title = Some("Rediscovered".into());
    registry.import(&[running]).unwrap();

    drop(registry);
    let registry = Registry::open(&path).unwrap();
    let archived = registry.list_archived().unwrap();
    assert_eq!(
        archived.len(),
        1,
        "observing external execution never unarchives a session"
    );
    assert_eq!(archived[0].execution, ExecutionState::Running);
    assert_eq!(archived[0].title.as_deref(), Some("Rediscovered"));
    assert_eq!(archived[0].preservation, PreservationState::Snapshotted);
    assert_eq!(
        registry.snapshot_binding(&a).unwrap(),
        Some(binding.clone())
    );
    let export = directory.path().join("export-a.jsonl");
    assert_eq!(
        store.export(&binding.digest, &export).unwrap(),
        TRANSCRIPT.len() as u64
    );
    assert_eq!(fs::read(&export).unwrap(), TRANSCRIPT);
}

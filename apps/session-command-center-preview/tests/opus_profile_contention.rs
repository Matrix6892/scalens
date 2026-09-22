//! Transient contention on the profile journal lease must not discard a durable
//! attempt record.
//!
//! Real advisory locks on the lease the journal actually uses, driven through
//! the public provider-failure path. No provider is called. Before the bounded
//! wait, a held lease dropped the attempt at once: `attempt_cost_recorded` was
//! false and the journal stayed empty. The wait bound itself is a Root-chosen
//! experimental parameter; its expiry is covered by a short injected deadline
//! beside the private helper in `src/opus/profile.rs`.

use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use fs2::FileExt;
use serde_json::json;
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::mcp::record_provider_failure;
use session_command_center_preview::opus::profile::{
    DelegationInput, FailureCause, ProfileStore, StoredEvent, StoredPreparedBinding,
};

const REQUESTED_MODEL: &str = "claude-opus-5-5";
const STAGE: &str = "provider_call_after_initiation";
/// How long another holder keeps the lease while the append waits.
const HELD: Duration = Duration::from_millis(200);
/// Root's experimental journal wait. No append in this file may reach it.
const JOURNAL_WAIT: Duration = Duration::from_secs(5);

#[test]
fn a_lease_released_while_the_append_waits_records_the_attempt_exactly_once() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path());
    store.initialize().expect("state");
    let holder = open_lease(&store);
    FileExt::try_lock_exclusive(&holder).expect("held lease");
    assert!(
        !lease_is_free(&store),
        "the append starts under real contention"
    );

    let started = Instant::now();
    let releaser = thread::spawn(move || {
        thread::sleep(HELD);
        FileExt::unlock(&holder).expect("the holder releases");
    });
    let error = record(&store, "synthetic-contended-attempt");
    let waited = started.elapsed();
    releaser.join().expect("releaser");

    // The caller still sees the original failure, now with its attempt durable.
    assert_eq!(error.code, "claude_request_failed");
    let details = error.details.expect("decorated details");
    assert_eq!(details["attempt_cost_recorded"], json!(true));
    assert!(!details.contains_key("attempt_cost_record_error"));
    assert!(waited >= HELD, "the append waited: {waited:?}");
    assert!(
        waited < JOURNAL_WAIT,
        "the wait ended with the release: {waited:?}"
    );
    assert_recorded_once(&store, "synthetic-contended-attempt");
    assert!(
        lease_is_free(&store),
        "a completed append releases the lease"
    );
}

/// The valid control: the same consumer path without contention.
#[test]
fn an_uncontended_journal_records_the_attempt_exactly_once() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path());
    let error = record(&store, "synthetic-uncontended-attempt");

    assert_eq!(error.code, "claude_request_failed");
    assert_eq!(
        error.details.expect("details")["attempt_cost_recorded"],
        json!(true)
    );
    assert_recorded_once(&store, "synthetic-uncontended-attempt");
    assert!(lease_is_free(&store));
}

/// The lease is still opened without following a symlink, and that refusal is
/// not contention: it returns at once instead of waiting out the deadline.
#[test]
fn a_symlinked_lease_is_refused_at_once_and_its_target_stays_untouched() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path().join("state"));
    store.initialize().expect("state");
    let foreign = temporary.path().join("foreign-lease");
    fs::write(&foreign, b"foreign content").expect("foreign");
    let lease = store.state_dir.join("profile.lease");
    symlink(&foreign, &lease).expect("symlinked lease");

    let started = Instant::now();
    let error = record(&store, "synthetic-symlinked-lease");
    let elapsed = started.elapsed();

    assert_eq!(error.code, "claude_request_failed");
    assert_eq!(
        error.details.expect("details")["attempt_cost_recorded"],
        json!(false)
    );
    assert!(
        elapsed < JOURNAL_WAIT,
        "an open refusal is not retried: {elapsed:?}"
    );
    assert!(store.read_events().expect("events").is_empty());
    let entry = fs::symlink_metadata(&lease).expect("lease entry");
    assert!(entry.file_type().is_symlink());
    assert_eq!(fs::read(&foreign).expect("foreign"), b"foreign content");
}

/// A refusal after the lease was taken still releases it, and the preexisting
/// journal bytes stay exactly as found.
#[test]
fn a_refused_append_after_taking_the_lease_releases_it_and_keeps_the_journal() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path());
    store.initialize().expect("state");
    let torn = b"{\"event\":\"delegation\",\"delegationId\":\"torn";
    fs::write(&store.events_path, torn).expect("torn journal");

    let error = record(&store, "synthetic-after-torn-tail");

    assert_eq!(error.code, "claude_request_failed");
    assert_eq!(
        error.details.expect("details")["attempt_cost_recorded"],
        json!(false)
    );
    assert_eq!(fs::read(&store.events_path).expect("journal"), torn);
    assert!(lease_is_free(&store), "released on refusal");
}

fn temporary() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn open_lease(store: &ProfileStore) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(store.state_dir.join("profile.lease"))
        .expect("journal lease")
}

fn lease_is_free(store: &ProfileStore) -> bool {
    let probe = open_lease(store);
    let free = FileExt::try_lock_exclusive(&probe).is_ok();
    if free {
        FileExt::unlock(&probe).expect("probe release");
    }
    free
}

/// A provider failure after the call was initiated, recorded by the real path.
fn record(store: &ProfileStore, delegation_id: &str) -> BridgeError {
    record_provider_failure(
        store,
        initiated(delegation_id),
        BridgeError::with_detail_values(
            "claude_request_failed",
            "Claude Code exited before returning a result.",
            "Narrow the task or inspect Claude Code status. Never enable a fallback model.",
            [("exit_code", json!(1))],
        ),
        STAGE,
    )
}

fn assert_recorded_once(store: &ProfileStore, delegation_id: &str) {
    let events = store.read_events().expect("events");
    assert_eq!(events.len(), 1, "one durable record, no duplicate");
    let StoredEvent::Delegation(event) = &events[0] else {
        panic!("unexpected event {:?}", events[0]);
    };
    assert_eq!(event.delegation_id, delegation_id);
    assert_eq!(
        event.prepared.as_ref().expect("binding").model,
        REQUESTED_MODEL
    );
    let rejection = event.rejection.as_ref().expect("rejected attempt");
    assert_eq!(rejection.code, "claude_request_failed");
    assert_eq!(rejection.stage, STAGE);
    assert_eq!(rejection.cause, FailureCause::Unknown);
    // Nothing was observed, so nothing is invented: unknown is not zero.
    assert!(event.actual_models.is_empty());
    assert_eq!(event.token_usage, None);
    assert_eq!(event.list_price_estimate_usd, None);
    assert_eq!(event.duration_ms, None);
}

/// The synthetic identity of a call that was initiated but produced no output.
fn initiated(delegation_id: &str) -> DelegationInput {
    DelegationInput {
        delegation_id: Some(delegation_id.into()),
        session_id: format!("session-{delegation_id}"),
        cwd: "/retained-worktree/cell".into(),
        source_cwd: Some("/source".into()),
        filesystem_access: "isolated-worktree".into(),
        effort: Some("xhigh".into()),
        requested_effort: Some("xhigh".into()),
        effective_effort: Some("xhigh".into()),
        phase: Some("execution".into()),
        prepared: Some(StoredPreparedBinding {
            packet_id: "scale2-contention-fixture".into(),
            route_id: "claude-code-opus-5-xhigh".into(),
            provider: Some("anthropic".into()),
            harness: Some("claude-code".into()),
            envelope_digest: Some("a".repeat(64)),
            model: REQUESTED_MODEL.into(),
            reasoning: "xhigh".into(),
            harness_release: "2.1.220".into(),
            resolved_packet_digest: "b".repeat(64),
            compiled_brief_digest: "c".repeat(64),
            prepared_delegation_digest: "d".repeat(64),
            accepted_understanding_receipt_digest: Some("e".repeat(64)),
            source_epoch: "sha256:source".into(),
            skills: Vec::new(),
            snapshot_baseline_commit: Some("f".repeat(40)),
            snapshot_path: Some("/retained-worktree".into()),
        }),
        ..Default::default()
    }
}

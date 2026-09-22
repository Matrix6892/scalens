//! The durable job state machine as its real consumers see it.
//!
//! Every fixture is a durable record this test wrote itself into a temporary
//! state directory, and every assertion goes through the public durable job API
//! or through the read-only storage accounting that reads the same records. No
//! provider is reached: a job that is not queued is proven undispatched by the
//! record staying byte-for-byte identical, never by observing a worker.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use fs2::FileExt;
use serde_json::{Value, json};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::storage::{
    CacheBudget, DEFAULT_DISK_RESERVE_BYTES, DEFAULT_JOB_HEADROOM_BYTES, plan,
};
use tempfile::TempDir;

const JOB: &str = "11111111-1111-4111-8111-111111111111";
const OTHER_JOB: &str = "22222222-2222-4222-8222-222222222222";
/// Task text a retrieval must never republish.
const SECRET: &str = "private-delegation-context";

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

/// A checkout the storage accounting can resolve.
fn checkout(root: &Path) -> PathBuf {
    fs::create_dir_all(root.join(".git")).expect("git directory");
    fs::write(root.join(".git").join("HEAD"), b"ref: refs/heads/main\n").expect("git head");
    root.to_path_buf()
}

fn record_path(state: &Path, id: &str) -> PathBuf {
    state.join("jobs").join(format!("{id}.json"))
}

fn write_bytes(state: &Path, id: &str, bytes: &[u8]) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = record_path(state, id);
    fs::write(&path, bytes).expect("durable record");
    path
}

fn write_job(state: &Path, id: &str, job: &Value) -> PathBuf {
    write_bytes(state, id, &serde_json::to_vec(job).expect("job bytes"))
}

fn read_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("record bytes")
}

fn stored(path: &Path) -> Value {
    serde_json::from_slice(&read_bytes(path)).expect("stored record")
}

/// Every JSON file in the job directory, so an invented job record or key index
/// is visible to a test that expects none.
fn json_files(state: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(state.join("jobs"))
        .expect("job directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json") && !name.ends_with(".heartbeat.json"))
        .collect();
    names.sort();
    names
}

// ------------------------------------------------------- refused observations --

/// A record that exists but cannot be read as this contract is refused by name,
/// left exactly as it is and never turned into a state of its own.
///
/// A reader that takes the stored status at face value accepts every one of
/// these, and a reader that assumes an object panics on the array.
#[test]
fn an_unreadable_record_is_refused_by_name_and_keeps_its_bytes() {
    let cases: [(&str, Vec<u8>); 8] = [
        (
            "an unknown state",
            serde_json::to_vec(&json!({
                "schema": 1, "job_id": JOB, "status": "publishing_from_the_future",
                "created_at": "2026-09-09T10:00:00Z",
            }))
            .expect("bytes"),
        ),
        (
            "completed without a result",
            serde_json::to_vec(&json!({
                "schema": 1, "job_id": JOB, "status": "completed",
                "created_at": "2026-09-09T10:00:00Z", "finished_at": "2026-09-09T10:30:00Z",
            }))
            .expect("bytes"),
        ),
        (
            "completed with a null result",
            serde_json::to_vec(&json!({
                "schema": 1, "job_id": JOB, "status": "completed", "result": Value::Null,
            }))
            .expect("bytes"),
        ),
        (
            "completed with a result that is not an object",
            serde_json::to_vec(&json!({
                "schema": 1, "job_id": JOB, "status": "completed", "result": "delivered",
            }))
            .expect("bytes"),
        ),
        (
            "another job identity",
            serde_json::to_vec(&json!({
                "schema": 1, "job_id": OTHER_JOB, "status": "completed", "result": {"ok": true},
            }))
            .expect("bytes"),
        ),
        (
            "an unknown schema",
            serde_json::to_vec(&json!({
                "schema": 2, "job_id": JOB, "status": "queued", "created_at": "2026-09-09T10:00:00Z",
            }))
            .expect("bytes"),
        ),
        (
            "no schema at all",
            serde_json::to_vec(&json!({
                "job_id": JOB, "status": "queued", "created_at": "2026-09-09T10:00:00Z",
            }))
            .expect("bytes"),
        ),
        (
            "a JSON array instead of an object",
            serde_json::to_vec(&json!([{
                "schema": 1, "job_id": JOB, "status": "completed", "result": {"ok": true},
            }]))
            .expect("bytes"),
        ),
    ];

    for (label, bytes) in cases {
        let state = temporary();
        let path = write_bytes(state.path(), JOB, &bytes);
        let error = jobs::get(state.path(), JOB)
            .expect_err(&format!("{label} must be refused, not retrieved"));
        assert_eq!(error.code, "job_record_invalid", "{label}");
        assert!(
            error.message.contains(&path.display().to_string()),
            "{label}: the refusal does not name the record: {}",
            error.message
        );
        assert_eq!(
            error.details.expect("named record")["record"],
            json!(path.display().to_string()),
            "{label}"
        );
        assert_eq!(
            read_bytes(&path),
            bytes,
            "{label}: the record was rewritten"
        );
        assert_eq!(
            json_files(state.path()),
            vec![format!("{JOB}.json")],
            "{label}: a refused observation wrote another record"
        );
    }
}

/// The control: a valid schema-1 terminal record keeps its result and its
/// metadata across repeated retrieval, hides the submitted arguments and is
/// never rewritten.
#[test]
fn a_valid_completed_record_survives_repeated_retrieval() {
    let state = temporary();
    let job = json!({
        "schema": 1,
        "job_id": JOB,
        "request_digest": "request-digest",
        "status": "completed",
        "created_at": "2026-09-09T10:00:00Z",
        "finished_at": "2026-09-09T10:30:00Z",
        "started_at": "2026-09-09T10:01:00Z",
        "worker_pid": 4242,
        "cache_admission": {"decision": "admit"},
        "operator_note": "metadata a later reader does not know",
        "result": {
            "ok": true,
            "delegation_id": "delegation-1",
            "actual_models": ["claude-opus-5-5"],
            "observed_cost": {"list_price_estimate_usd": 0.42},
        },
        "arguments": {"task": "bounded work", "context": SECRET},
    });
    let path = write_job(state.path(), JOB, &job);
    let before = read_bytes(&path);

    let first = jobs::get(state.path(), JOB).expect("a valid completed record is retrieved");
    let second = jobs::get(state.path(), JOB).expect("the same record is retrieved again");

    assert_eq!(first, second, "repeated retrieval changed the result");
    assert_eq!(first["status"], json!("completed"));
    assert_eq!(
        first["result"], job["result"],
        "the delivered result changed"
    );
    assert_eq!(
        first["operator_note"],
        json!("metadata a later reader does not know"),
        "unknown metadata was dropped"
    );
    assert_eq!(first["cache_admission"], job["cache_admission"]);
    assert!(first.get("arguments").is_none());
    assert!(
        !serde_json::to_string(&first)
            .expect("json")
            .contains(SECRET)
    );
    assert_eq!(
        read_bytes(&path),
        before,
        "retrieving a terminal record rewrote it"
    );
}

// ------------------------------------------------------------ owner recovery --

/// Silence is not proof. While the worker lease is held the job stays running
/// however long its heartbeat has been quiet, and only capturing that lease
/// proves the owner is gone. The recovered job is not dispatched again.
#[test]
fn a_running_job_moves_only_when_the_worker_lease_proves_the_owner_is_lost() {
    let state = temporary();
    let job = json!({
        "schema": 1,
        "job_id": JOB,
        "request_digest": "request-digest",
        "status": "running",
        "created_at": "2026-09-09T10:00:00Z",
        "started_at": "2026-09-09T10:01:00Z",
        "worker_pid": 4242,
        "cache_admission": {"decision": "admit"},
        "operator_note": "metadata a later reader does not know",
        "arguments": {"task": "must not be repeated", "context": SECRET},
    });
    let path = write_job(state.path(), JOB, &job);
    let before = read_bytes(&path);

    // A heartbeat that stopped an hour ago is a diagnostic, not evidence.
    let heartbeat = path.with_extension("heartbeat.json");
    fs::write(&heartbeat, br#"{"worker_alive_at":"2026-09-09T10:02:00Z"}"#).expect("heartbeat");
    let stale = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    OpenOptions::new()
        .write(true)
        .open(&heartbeat)
        .expect("heartbeat file")
        .set_modified(stale)
        .expect("stale heartbeat");

    let lease = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("worker.lock"))
        .expect("worker lease file");
    lease
        .try_lock_exclusive()
        .expect("the fixture owns the worker lease");

    let owned = jobs::get(state.path(), JOB).expect("an owned job is retrieved");
    assert_eq!(
        owned["status"],
        json!("running"),
        "a silent heartbeat alone moved an owned job"
    );
    assert_eq!(owned["worker_pid"], json!(4242));
    assert!(owned.get("arguments").is_none());
    assert_eq!(read_bytes(&path), before, "an owned job was rewritten");

    drop(lease);

    let recovered = jobs::get(state.path(), JOB).expect("a lost worker is recovered");
    assert_eq!(recovered["status"], json!("interrupted"));
    assert!(
        recovered["error"]
            .as_str()
            .is_some_and(|note| note.contains("not automatically repeated")),
        "the interruption does not say the work is not repeated: {}",
        recovered["error"]
    );
    assert!(recovered.get("arguments").is_none());
    assert!(
        recovered.get("finished_at").is_none(),
        "a lost worker never reported a finish time"
    );

    let persisted = stored(&path);
    assert_eq!(persisted["status"], json!("interrupted"));
    assert_eq!(persisted["started_at"], job["started_at"]);
    assert_eq!(persisted["worker_pid"], json!(4242), "evidence was dropped");
    assert_eq!(persisted["cache_admission"], job["cache_admission"]);
    assert_eq!(persisted["operator_note"], job["operator_note"]);
    assert_eq!(
        persisted["arguments"], job["arguments"],
        "the submitted work was not preserved"
    );
    assert!(
        heartbeat.exists(),
        "recovery removed an observation it did not write"
    );
    assert_eq!(
        jobs::get(state.path(), JOB).expect("replay"),
        recovered,
        "retrieving a recovered job again changed it"
    );
    assert_eq!(json_files(state.path()), vec![format!("{JOB}.json")]);
}

// ---------------------------------------------------------------- dispatch --

/// The detached worker dispatches queued work only. Every other state returns
/// before the delegation seam is constructed, so replayed, already executed and
/// already recovered work never reaches a provider and never changes.
#[test]
fn only_queued_work_is_dispatched() {
    let cases = [
        (
            "a delivered job",
            "completed",
            json!({"result": {"ok": true}}),
        ),
        (
            "a failed job",
            "failed",
            json!({"error": {"code": "claude_request_failed", "message": "provider text"}}),
        ),
        (
            "an interrupted job",
            "interrupted",
            json!({"error": "Worker exited without a terminal receipt."}),
        ),
        (
            "a running job",
            "running",
            json!({"started_at": "2026-09-09T10:01:00Z", "worker_pid": 4242}),
        ),
    ];

    for (label, status, extra) in cases {
        let state = temporary();
        let mut job = json!({
            "schema": 1,
            "job_id": JOB,
            "status": status,
            "created_at": "2026-09-09T10:00:00Z",
            "arguments": {"task": "must not run again", "model": "claude-opus-5-5"},
        });
        let map = job.as_object_mut().expect("job object");
        for (key, value) in extra.as_object().expect("extra object") {
            map.insert(key.clone(), value.clone());
        }
        let path = write_job(state.path(), JOB, &job);
        let before = read_bytes(&path);

        jobs::run(state.path(), JOB).unwrap_or_else(|error| panic!("{label}: {error}"));

        assert_eq!(read_bytes(&path), before, "{label} was dispatched again");
        assert_eq!(
            json_files(state.path()),
            vec![format!("{JOB}.json")],
            "{label}: dispatch wrote another record"
        );
    }
}

/// A record the contract cannot read stops the worker before it claims the job,
/// and leaves the evidence exactly as it found it.
#[test]
fn an_unreadable_record_is_never_claimed_by_a_worker() {
    let state = temporary();
    let path = write_job(
        state.path(),
        JOB,
        &json!({
            "schema": 1, "job_id": JOB, "status": "publishing_from_the_future",
            "arguments": {"task": "must not run", "model": "claude-opus-5-5"},
        }),
    );
    let before = read_bytes(&path);

    let error = jobs::run(state.path(), JOB).expect_err("an unreadable record is not claimed");

    assert_eq!(error.code, "job_record_invalid");
    assert!(error.message.contains(&path.display().to_string()));
    assert_eq!(read_bytes(&path), before, "the record was rewritten");
}

/// A repeated request key is retrieved through the same validated read every
/// other consumer uses. A record that cannot be read refuses the replay by name
/// instead of dispatching the work a second time.
#[test]
fn a_replayed_request_key_reads_the_durable_job_and_never_dispatches_twice() {
    let state = temporary();
    let survey = plan(state.path(), None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "this regression needs the default reserve free on the test volume, observed {free} bytes"
    );
    let source = temporary();
    let root = checkout(source.path());
    let submission = json!({
        "task": "bounded work",
        "model": "claude-opus-5-5",
        "cwd": root.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    });

    let started =
        jobs::start(state.path(), "durable-fsm-key", submission.clone()).expect("admitted");
    let id = started["job_id"].as_str().expect("job id").to_owned();
    assert_eq!(started["status"], json!("queued"));
    assert!(started.get("arguments").is_none());

    let replayed =
        jobs::start(state.path(), "durable-fsm-key", submission.clone()).expect("replay");
    assert_eq!(replayed["job_id"], json!(id), "the same job is returned");
    assert_eq!(
        json_files(state.path()).len(),
        2,
        "a replay wrote a second job record or key index"
    );

    // The very same key, now naming a record this contract cannot read.
    let path = record_path(state.path(), &id);
    let mut broken = stored(&path);
    broken["status"] = json!("publishing_from_the_future");
    fs::write(&path, serde_json::to_vec(&broken).expect("bytes")).expect("broken record");
    let before = read_bytes(&path);

    let refused = jobs::start(state.path(), "durable-fsm-key", submission)
        .expect_err("an unreadable job refuses its own replay");

    assert_eq!(refused.code, "job_record_invalid");
    assert!(
        refused.message.contains(&path.display().to_string()),
        "the refusal does not name the record: {}",
        refused.message
    );
    assert_eq!(read_bytes(&path), before, "the record was rewritten");
    assert_eq!(
        json_files(state.path()).len(),
        2,
        "a refused replay wrote a second job record or key index"
    );
}

/// Admission needs the default reserve free on the state volume.
fn assert_default_reserve_free(state: &Path) {
    let survey = plan(state, None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "this regression needs the default reserve free on the test volume, observed {free} bytes"
    );
}

/// A replayed key never replaces or re-dispatches work whose external effect is
/// unknown or already failed. A worker that vanished mid-call is recovered once
/// as interrupted under the same job, a failure after the provider call keeps
/// the usage it observed, and a different request under the same key is refused
/// instead of becoming new work. A new key for the same request is new work.
///
/// A replay that re-queues the interrupted job changes its status here, and one
/// that answers a replay with a fresh job writes a third record.
#[test]
fn a_replayed_key_returns_unknown_effect_and_failed_work_without_dispatching_it_again() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let source = temporary();
    let root = checkout(source.path());
    let submission = json!({
        "task": "bounded work",
        "model": "claude-opus-5-5",
        "cwd": root.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    });

    // The worker claimed the job and vanished while the call was in flight.
    let lost = jobs::start(state.path(), "lost-worker-key", submission.clone()).expect("admitted");
    let lost_id = lost["job_id"].as_str().expect("job id").to_owned();
    let lost_path = record_path(state.path(), &lost_id);
    let mut claimed = stored(&lost_path);
    claimed["status"] = json!("running");
    claimed["started_at"] = json!("2026-09-21T01:00:00Z");
    claimed["worker_pid"] = json!(4242);
    fs::write(&lost_path, serde_json::to_vec(&claimed).expect("bytes")).expect("claimed record");

    let replayed =
        jobs::start(state.path(), "lost-worker-key", submission.clone()).expect("replay");
    assert_eq!(
        replayed["job_id"],
        json!(lost_id),
        "the replay replaced the job"
    );
    assert_eq!(replayed["status"], json!("interrupted"));
    assert!(
        replayed["error"]
            .as_str()
            .is_some_and(|note| note.contains("not automatically repeated")),
        "{}",
        replayed["error"]
    );
    assert!(replayed.get("finished_at").is_none());
    assert!(replayed.get("arguments").is_none());
    let persisted = stored(&lost_path);
    assert_eq!(persisted["status"], json!("interrupted"));
    assert_eq!(persisted["worker_pid"], json!(4242), "evidence was dropped");
    assert_eq!(
        persisted["arguments"], submission,
        "the submitted work was lost"
    );
    assert_eq!(json_files(state.path()).len(), 2);
    let settled = read_bytes(&lost_path);
    assert_eq!(
        jobs::start(state.path(), "lost-worker-key", submission.clone()).expect("second replay"),
        replayed
    );
    assert_eq!(
        read_bytes(&lost_path),
        settled,
        "a settled replay rewrote the job"
    );

    let mut changed = submission.clone();
    changed["task"] = json!("different work under the same key");
    let conflict = jobs::start(state.path(), "lost-worker-key", changed)
        .expect_err("a different request cannot reuse the key");
    assert_eq!(conflict.code, "request_key_conflict");
    assert_eq!(read_bytes(&lost_path), settled);
    assert_eq!(json_files(state.path()).len(), 2);

    // The provider was called and failed: its observed usage is the evidence.
    let failed =
        jobs::start(state.path(), "failed-call-key", submission.clone()).expect("admitted");
    let failed_id = failed["job_id"].as_str().expect("job id").to_owned();
    assert_ne!(
        failed_id, lost_id,
        "a new key for the same request is new work"
    );
    let failed_path = record_path(state.path(), &failed_id);
    let mut record = stored(&failed_path);
    record["status"] = json!("failed");
    record["started_at"] = json!("2026-09-21T01:00:00Z");
    record["finished_at"] = json!("2026-09-21T01:05:00Z");
    record["error"] = json!({
        "code": "claude_request_failed",
        "message": "provider text",
        "details": {
            "rejection_stage": "provider_call_after_initiation",
            "attempt_cost_recorded": true,
            "observed_cost": {"actual_models": ["claude-opus-5-5"], "list_price_estimate_usd": 0.42},
        },
    });
    fs::write(&failed_path, serde_json::to_vec(&record).expect("bytes")).expect("failed record");
    let before = read_bytes(&failed_path);

    let retrieved =
        jobs::start(state.path(), "failed-call-key", submission).expect("failed replay");
    assert_eq!(retrieved["job_id"], json!(failed_id));
    assert_eq!(retrieved["status"], json!("failed"));
    assert_eq!(
        retrieved["error"]["details"]["observed_cost"],
        record["error"]["details"]["observed_cost"]
    );
    assert_eq!(
        read_bytes(&failed_path),
        before,
        "a failed job was rewritten"
    );
    assert_eq!(json_files(state.path()).len(), 4);
}

/// A busy submission is refused before anything durable exists, so the caller
/// keeps its request key and retries it: no job record or key index is written
/// while another submission holds the lock, and the same key is admitted exactly
/// once afterwards. A submission that writes before it holds the lock, or
/// answers a busy lock with a fresh key, leaves a record here.
#[test]
fn a_busy_submission_writes_nothing_and_the_same_key_is_admitted_once_later() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let source = temporary();
    let root = checkout(source.path());
    let submission = json!({
        "task": "bounded work",
        "model": "claude-opus-5-5",
        "cwd": root.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    });

    let directory = state.path().join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let held = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("submit.lock"))
        .expect("submission lock file");
    held.try_lock_exclusive()
        .expect("the fixture holds the submission lock");

    let busy = jobs::start(state.path(), "busy-key", submission.clone())
        .expect_err("a held submission lock refuses admission");
    assert_eq!(busy.code, "job_busy");
    assert!(
        json_files(state.path()).is_empty(),
        "a busy submission wrote {:?}",
        json_files(state.path())
    );

    drop(held);
    let admitted = jobs::start(state.path(), "busy-key", submission.clone()).expect("admitted");
    assert_eq!(admitted["status"], json!("queued"));
    assert_eq!(json_files(state.path()).len(), 2);
    let replayed = jobs::start(state.path(), "busy-key", submission).expect("replay");
    assert_eq!(replayed["job_id"], admitted["job_id"]);
    assert_eq!(json_files(state.path()).len(), 2);
}

// ------------------------------------------------------------- other readers --

/// The read-only cache accounting observes the same validated states. A record
/// it cannot read stops the plan by name instead of being classified, so an
/// unknown state can never be read as an inactive job.
#[test]
fn cache_accounting_reads_the_same_durable_states() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());

    // A historic minimal terminal record: no created_at, no request digest and
    // no request identity, exactly as an older durable runner wrote it.
    write_job(
        state.path(),
        JOB,
        &json!({"schema": 1, "job_id": JOB, "status": "completed", "result": {"ok": true}}),
    );
    plan(state.path(), Some(&root), CacheBudget::default())
        .expect("a legacy schema-1 record still accounts");

    let path = write_job(
        state.path(),
        OTHER_JOB,
        &json!({"schema": 1, "job_id": OTHER_JOB, "status": "publishing_from_the_future"}),
    );
    let before = read_bytes(&path);

    let error = plan(state.path(), Some(&root), CacheBudget::default())
        .expect_err("an unreadable record cannot be accounted");

    assert_eq!(error.code, "job_record_invalid");
    assert!(
        error.message.contains(&path.display().to_string()),
        "the accounting failure does not name the record: {}",
        error.message
    );
    assert_eq!(read_bytes(&path), before, "the record was rewritten");
}

/// A legacy call is never asked for a field it never wrote: a record without the
/// later optional metadata stays valid, and reading it invents nothing.
#[test]
fn a_legacy_record_without_later_optional_fields_stays_readable() {
    let state = temporary();
    let path = write_job(
        state.path(),
        JOB,
        &json!({
            "schema": 1, "job_id": JOB, "status": "queued",
            "arguments": {"task": "legacy submission", "context": SECRET},
        }),
    );
    let before = read_bytes(&path);

    let observed = jobs::get(state.path(), JOB).expect("a legacy queued record is readable");

    assert_eq!(observed["status"], json!("queued"));
    assert!(observed.get("arguments").is_none());
    assert!(
        observed.get("created_at").is_none() && observed.get("request_identity").is_none(),
        "a missing optional field was invented: {observed}"
    );
    assert_eq!(
        read_bytes(&path),
        before,
        "retrieving a queued job rewrote it or recovered it on a timer"
    );
}

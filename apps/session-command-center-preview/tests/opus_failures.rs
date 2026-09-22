//! Durable failure evidence, and the review lifecycle that sits beside a job
//! without moving it.
//!
//! Every fixture is a durable record this test wrote itself, in the exact shape
//! the job runner persists. No provider is reached and no CLI is executed: the
//! evidence assertions read the stored record and the public backlog only.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use session_command_center_preview::opus::jobs::{failure_backlog, get, review_failure};
use tempfile::TempDir;

const FAILED_JOB: &str = "33333333-3333-4333-8333-333333333333";
const RUNNING_JOB: &str = "44444444-4444-4444-8444-444444444444";
const BROKEN_JOB: &str = "55555555-5555-4555-8555-555555555555";
const QUEUED_JOB: &str = "66666666-6666-4666-8666-666666666666";
const COMPLETED_JOB: &str = "77777777-7777-4777-8777-777777777777";
/// Task text the backlog must never republish.
const SECRET: &str = "private-delegation-context";

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn write_job(state: &Path, id: &str, job: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{id}.json"));
    fs::write(&path, serde_json::to_vec(job).expect("job bytes")).expect("durable record");
    path
}

fn stored(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("record bytes")).expect("stored record")
}

/// A failure recorded after the provider was already called: the attempt
/// observed usage, and that evidence belongs to the durable record.
fn failed_after_the_call(state: &Path) -> PathBuf {
    write_job(
        state,
        FAILED_JOB,
        &json!({
            "schema": 1,
            "job_id": FAILED_JOB,
            "request_digest": "request-digest",
            "request_identity": {"phase": "execution", "packet_id": "scalens-fsm-fixture"},
            "status": "failed",
            "created_at": "2026-09-09T10:00:00Z",
            "finished_at": "2026-09-09T10:30:00Z",
            "arguments": {"task": "bounded work", "context": SECRET},
            "error": {
                "code": "claude_request_failed",
                "message": "Provider text that may quote model output",
                "next_action": "Inspect Claude Code status.",
                "details": {
                    "rejection_stage": "provider_call_after_initiation",
                    "rejection_cause": "environment",
                    "attempt_cost_recorded": true,
                    "delegation_id": "initiated-call",
                    "retained_worktree": "/retained-worktree",
                    "observed_cost": {"actual_models": ["claude-opus-5-5"], "list_price_estimate_usd": 0.42},
                },
            },
        }),
    )
}

fn backlog_entry(state: &Path, job_id: &str) -> Value {
    failure_backlog(state).expect("backlog")["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .find(|failure| failure["job_id"] == json!(job_id))
        .unwrap_or_else(|| panic!("missing failure {job_id}"))
        .clone()
}

// ------------------------------------------------------------ the backlog --

/// A record the contract cannot read stops the backlog by name. Skipping it
/// would report a clean backlog over evidence nobody can read.
#[test]
fn the_backlog_refuses_an_unreadable_record_instead_of_hiding_it() {
    let state = temporary();
    let failed = failed_after_the_call(state.path());
    let broken = write_job(
        state.path(),
        BROKEN_JOB,
        &json!({"schema": 1, "job_id": BROKEN_JOB, "status": "publishing_from_the_future"}),
    );
    let before = fs::read(&broken).expect("bytes");
    let failed_before = fs::read(&failed).expect("bytes");

    let error = failure_backlog(state.path()).expect_err("an unreadable record is not skipped");

    assert_eq!(error.code, "job_record_invalid");
    assert!(
        error.message.contains(&broken.display().to_string()),
        "the backlog failure does not name the record: {}",
        error.message
    );
    assert_eq!(fs::read(&broken).expect("bytes"), before);
    assert_eq!(fs::read(&failed).expect("bytes"), failed_before);
}

/// A failure after the provider call keeps the usage that attempt observed, and
/// the backlog publishes that evidence without the submitted arguments.
#[test]
fn a_failure_after_the_provider_call_keeps_its_observed_usage() {
    let state = temporary();
    let path = failed_after_the_call(state.path());

    let entry = backlog_entry(state.path(), FAILED_JOB);

    assert_eq!(entry["status"], json!("failed"));
    assert_eq!(entry["error"]["kind"], json!("bridge_error"));
    assert_eq!(
        entry["error"]["stage"],
        json!("provider_call_after_initiation")
    );
    assert_eq!(entry["error"]["attempt_cost_recorded"], json!(true));
    assert_eq!(
        entry["error"]["observed_cost"]["list_price_estimate_usd"],
        json!(0.42)
    );
    assert_eq!(
        entry["error"]["retained_worktree"],
        json!("/retained-worktree")
    );
    assert_eq!(entry["review_status"], json!("pending"));
    let published = serde_json::to_string(&entry).expect("json");
    assert!(
        !published.contains(SECRET) && !published.contains("may quote model output"),
        "the backlog republished private content"
    );
    assert_eq!(
        stored(&path)["error"]["details"]["observed_cost"]["list_price_estimate_usd"],
        json!(0.42),
        "reading the backlog changed the recorded usage"
    );
}

/// Recovering a lost worker is a state change of the job, not a report about
/// its cost: no cost is invented for an attempt nobody observed.
#[test]
fn an_interrupted_job_reports_its_failure_without_inventing_a_cost() {
    let state = temporary();
    let path = write_job(
        state.path(),
        RUNNING_JOB,
        &json!({
            "schema": 1,
            "job_id": RUNNING_JOB,
            "status": "running",
            "created_at": "2026-09-09T10:00:00Z",
            "started_at": "2026-09-09T10:01:00Z",
            "worker_pid": 4242,
            "cache_admission": {"decision": "admit"},
            "arguments": {"task": "bounded work", "context": SECRET},
        }),
    );

    let entry = backlog_entry(state.path(), RUNNING_JOB);

    assert_eq!(
        entry["status"],
        json!("interrupted"),
        "a job whose worker is gone is missing from the backlog"
    );
    assert_eq!(entry["error"]["kind"], json!("worker_status"));
    assert_eq!(
        entry["error"]["observed_cost"],
        Value::Null,
        "an unobserved cost was reported as a value"
    );
    assert_eq!(entry["finished_at"], Value::Null);
    assert!(
        !serde_json::to_string(&entry)
            .expect("json")
            .contains(SECRET)
    );
    let persisted = stored(&path);
    assert_eq!(persisted["status"], json!("interrupted"));
    assert_eq!(persisted["cache_admission"], json!({"decision": "admit"}));
    assert_eq!(persisted["worker_pid"], json!(4242));
}

// ------------------------------------------------------- the review beside it --

/// A review records Root's attribution beside the job. It never moves the job's
/// own state and never touches the failure evidence it attributes.
#[test]
fn recording_a_review_never_moves_the_job_or_its_evidence() {
    let state = temporary();
    let path = failed_after_the_call(state.path());
    let before = stored(&path);
    let digest = backlog_entry(state.path(), FAILED_JOB)["failure_digest"]
        .as_str()
        .expect("digest")
        .to_owned();
    let review = json!({
        "failure_digest": digest,
        "cause": "environment",
        "state": "investigate",
        "correction": "Reproduce the provider failure with the retained worktree.",
        "evidence": ["the durable record keeps the observed usage"],
    });

    let receipt = review_failure(state.path(), FAILED_JOB, review.clone()).expect("review");
    assert_eq!(receipt["state"], json!("investigate"));
    assert_eq!(receipt["closes_failure"], json!(false));
    assert_eq!(receipt["idempotent"], json!(false));

    let after = stored(&path);
    assert_eq!(after["status"], json!("failed"), "a review moved the job");
    assert_eq!(
        after["error"], before["error"],
        "a review rewrote the failure it attributes"
    );
    assert_eq!(after["arguments"], before["arguments"]);
    assert_eq!(after["review"]["cause"], json!("environment"));

    // The same review again is idempotent, and an investigation stays open.
    let repeated = review_failure(state.path(), FAILED_JOB, review).expect("repeated review");
    assert_eq!(repeated["idempotent"], json!(true));
    assert_eq!(stored(&path), after, "an idempotent review rewrote the job");
    assert_eq!(
        backlog_entry(state.path(), FAILED_JOB)["review_status"],
        json!("investigate"),
        "an investigation closed the failure"
    );
}

/// Only a failure can be reviewed. A delivered result is not a failure, and a
/// queued job carries none yet: neither is rewritten to make one.
#[test]
fn a_job_without_a_failure_carries_nothing_to_review() {
    let state = temporary();
    let cases = [
        (
            COMPLETED_JOB,
            json!({
                "schema": 1, "job_id": COMPLETED_JOB, "status": "completed",
                "created_at": "2026-09-09T10:00:00Z",
                "result": {"ok": true, "delegation_id": "delegation-1"},
            }),
        ),
        (
            QUEUED_JOB,
            json!({
                "schema": 1, "job_id": QUEUED_JOB, "status": "queued",
                "created_at": "2026-09-09T10:00:00Z",
            }),
        ),
    ];

    for (id, job) in cases {
        let path = write_job(state.path(), id, &job);
        let before = fs::read(&path).expect("bytes");

        let error = review_failure(
            state.path(),
            id,
            json!({
                "failure_digest": "0".repeat(64),
                "cause": "worker",
                "state": "investigate",
                "correction": "none",
                "evidence": [],
            }),
        )
        .expect_err("a job without a failure is not reviewable");

        assert_eq!(error.code, "job_not_failed", "{id}");
        assert_eq!(
            fs::read(&path).expect("bytes"),
            before,
            "{id} was rewritten"
        );
        assert_eq!(
            get(state.path(), id).expect("retrieval")["status"],
            job["status"],
            "{id} changed state"
        );
    }
    // Neither job is a failure, so the backlog stays empty.
    assert_eq!(
        failure_backlog(state.path()).expect("backlog")["count"],
        json!(0)
    );
}

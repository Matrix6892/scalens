//! Provider failures that stay durable, and the Root-reviewed failure backlog.
//!
//! No provider is called here. The provider error path is exercised through the
//! seam that records an initiated call, and the backlog is exercised against
//! durable job files written the way the job runner writes them.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::jobs::{failure_backlog, review_failure};
use session_command_center_preview::opus::mcp::record_provider_failure;
use session_command_center_preview::opus::profile::{
    DelegationInput, FailureCause, FeedbackInput, Outcome, ProfileStore, StoredEvent,
    StoredPreparedBinding,
};

const REQUESTED_MODEL: &str = "claude-opus-5-5";
const FAILED_JOB: &str = "11111111-1111-4111-8111-111111111111";
const STALE_JOB: &str = "22222222-2222-4222-8222-222222222222";
const RUNNING_JOB: &str = "33333333-3333-4333-8333-333333333333";
const COMPLETED_JOB: &str = "44444444-4444-4444-8444-444444444444";
const SECRET_PROMPT: &str = "the raw prompt that must never leave the job file";

#[test]
fn a_provider_error_without_observed_cost_records_an_unknown_model_and_unknown_cost() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path());
    let error = record_provider_failure(
        &store,
        initiated_attempt(),
        BridgeError::with_detail_values(
            "claude_request_failed",
            "Claude Code exited before returning a result.",
            "Narrow the task or inspect Claude Code status. Never enable a fallback model.",
            [("exit_code", json!(1))],
        ),
        "provider_call_after_initiation",
    );

    // The caller still sees the original failure.
    assert_eq!(error.code, "claude_request_failed");
    let details = error.details.expect("decorated details");
    assert_eq!(details["exit_code"], json!(1));
    // A provider exception establishes no root cause on its own.
    assert_eq!(details["rejection_cause"], json!("unknown"));
    assert_eq!(
        details["rejection_stage"],
        json!("provider_call_after_initiation")
    );
    assert_eq!(details["attempt_cost_recorded"], json!(true));
    assert_eq!(details["observed_cost_reported"], json!(false));

    let event = single_delegation(&store);
    assert!(
        event.actual_models.is_empty(),
        "an unobserved model must stay unknown, never the requested one"
    );
    assert_eq!(
        event.prepared.as_ref().expect("binding").model,
        REQUESTED_MODEL
    );
    assert_eq!(
        event.token_usage, None,
        "an unknown cost is not a zero cost"
    );
    assert_eq!(event.list_price_estimate_usd, None);
    assert_eq!(event.duration_ms, None);
    assert!(event.subscription_usage.is_some(), "the quota was observed");
    assert_eq!(event.phase.as_deref(), Some("execution"));
    let rejection = event.rejection.as_ref().expect("rejected attempt");
    assert_eq!(rejection.code, "claude_request_failed");
    // The stage stays observable while the cause stays unattributed.
    assert_eq!(rejection.stage, "provider_call_after_initiation");
    assert_eq!(rejection.cause, FailureCause::Unknown);
    assert!(event.is_rejected());

    // A refused attempt is never scored as accepted work.
    assert!(
        store
            .append_feedback(FeedbackInput {
                delegation_id: event.delegation_id.clone(),
                outcome: Outcome::Accepted,
                score: 5.0,
                ..Default::default()
            })
            .is_err()
    );
}

#[test]
fn a_provider_error_with_observed_cost_keeps_exactly_what_was_observed() {
    let temporary = temporary();
    let store = ProfileStore::new(temporary.path());
    // The observed model deliberately differs from the requested one: only an
    // implementation that copies the observation can reproduce it.
    let observed_model = "claude-observed-only";
    let usage = json!({"input_tokens": 812, "output_tokens": 44, "cache_read_input_tokens": 3});
    let error = record_provider_failure(
        &store,
        initiated_attempt(),
        BridgeError::with_detail_values(
            "claude_permission_denied",
            "Claude attempted 2 operation(s) outside the bridge policy.",
            "Review the task boundary.",
            [(
                "observed_cost",
                json!({
                    "actual_models": [observed_model],
                    "duration_ms": 4200.0,
                    "list_price_estimate_usd": 0.42,
                    "token_usage": usage,
                    "observed_api_charge_usd": Value::Null,
                }),
            )],
        ),
        "provider_call_after_initiation",
    );
    assert_eq!(
        error.details.expect("details")["observed_cost_reported"],
        json!(true)
    );

    let event = single_delegation(&store);
    assert_eq!(event.actual_models, vec![observed_model.to_owned()]);
    assert_eq!(event.duration_ms, Some(4200.0));
    assert_eq!(event.list_price_estimate_usd, Some(0.42));
    assert_eq!(
        event.token_usage.as_ref().expect("observed usage"),
        usage.as_object().expect("usage object")
    );
    assert_eq!(
        event.rejection.expect("rejected").code,
        "claude_permission_denied"
    );
}

/// The two halves must actually meet: the error the provider path returns is
/// the error the job runner persists, and the backlog has to read that exact
/// shape rather than a hand-written one.
#[test]
fn the_backlog_reads_the_error_the_provider_path_really_produces() {
    let temporary = temporary();
    let state = temporary.path();
    let store = ProfileStore::new(state);
    let error = record_provider_failure(
        &store,
        initiated_attempt(),
        BridgeError::with_detail_values(
            "claude_permission_denied",
            "Claude attempted 1 operation(s) outside the bridge policy.",
            "Review the task boundary.",
            [(
                "observed_cost",
                json!({"actual_models": ["claude-opus-5-5"], "list_price_estimate_usd": 0.11}),
            )],
        ),
        "provider_call_after_initiation",
    );

    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    // Exactly what the durable job runner writes for a failed job.
    fs::write(
        directory.join(format!("{FAILED_JOB}.json")),
        serde_json::to_vec(&json!({
            "schema": 1,
            "job_id": FAILED_JOB,
            "request_digest": "digest",
            "status": "failed",
            "created_at": "2026-09-09T10:00:00Z",
            "finished_at": "2026-09-09T10:05:00Z",
            "arguments": {"context": SECRET_PROMPT},
            "error": error.as_json(),
        }))
        .expect("job bytes"),
    )
    .expect("write job");

    let failure = failure_backlog(state).expect("backlog")["failures"][0].clone();
    assert_eq!(
        failure["error"]["stage"],
        json!("provider_call_after_initiation")
    );
    assert_eq!(failure["error"]["cause"], json!("unknown"));
    assert_eq!(failure["error"]["attempt_cost_recorded"], json!(true));
    assert_eq!(
        failure["error"]["observed_cost"]["list_price_estimate_usd"],
        json!(0.11)
    );
    assert_eq!(failure["error"]["retained_worktree"], Value::Null);
    // The provider message may quote model output, so it stays in the job file.
    let serialized = serde_json::to_string(&failure).expect("serialized");
    assert!(!serialized.contains("outside the bridge policy"));
    assert!(!serialized.contains(SECRET_PROMPT));
}

#[test]
fn the_backlog_lists_failed_and_interrupted_jobs_without_their_arguments() {
    let temporary = temporary();
    let state = temporary.path();
    write_jobs(state);

    let backlog = failure_backlog(state).expect("backlog");
    let failures = backlog["failures"].as_array().expect("failures");
    assert_eq!(backlog["count"], json!(3));
    assert_eq!(
        failures
            .iter()
            .map(|failure| failure["job_id"].as_str().expect("job id"))
            .collect::<Vec<_>>(),
        vec![FAILED_JOB, STALE_JOB, RUNNING_JOB],
        "a queued or completed job is not a failure"
    );

    let serialized = serde_json::to_string(&backlog).expect("serialized backlog");
    assert!(
        !serialized.contains(SECRET_PROMPT) && !serialized.contains("arguments"),
        "the backlog must not republish the job arguments"
    );

    let failed = &failures[0];
    assert_eq!(failed["review_status"], json!("pending"));
    assert_eq!(failed["review"], Value::Null);
    assert_eq!(failed["error"]["code"], json!("claude_request_failed"));
    assert_eq!(
        failed["error"]["stage"],
        json!("provider_call_after_initiation")
    );
    assert_eq!(
        failed["error"]["observed_cost"]["list_price_estimate_usd"],
        json!(0.42)
    );
    assert_eq!(
        failed["request_identity"]["model"],
        json!(REQUESTED_MODEL),
        "the request identity stays visible for attribution"
    );
    assert_eq!(failed["failure_digest"].as_str().expect("digest").len(), 64);

    // The worker of the running job is gone, so durable recovery marks it
    // interrupted instead of hiding it.
    assert_eq!(failures[2]["job_id"], json!(RUNNING_JOB));
    assert_eq!(failures[2]["status"], json!("interrupted"));
    assert_eq!(failures[2]["error"]["kind"], json!("worker_status"));
}

#[test]
fn an_investigation_stays_visible_and_only_verified_prevention_closes_a_failure() {
    let temporary = temporary();
    let state = temporary.path();
    write_jobs(state);
    let digest = digest_of(state, FAILED_JOB);

    // An unattributed failure cannot be closed.
    let premature = review_failure(
        state,
        FAILED_JOB,
        json!({
            "failure_digest": digest,
            "cause": "unknown",
            "state": "verified_prevention",
            "correction": "None yet.",
            "evidence": ["one regression test"],
            "prevention_reference": "prep-controls-v1/failure-paths",
        }),
    )
    .expect_err("an unknown cause cannot close a failure");
    assert_eq!(premature.code, "review_invalid");

    let investigation = json!({
        "failure_digest": digest,
        "cause": "unknown",
        "state": "investigate",
        "correction": "Reproduce the exit locally before attributing it.",
        "evidence": [],
    });
    let receipt = review_failure(state, FAILED_JOB, investigation.clone()).expect("investigation");
    assert_eq!(receipt["state"], json!("investigate"));
    assert_eq!(receipt["closes_failure"], json!(false));
    assert_eq!(receipt["idempotent"], json!(false));
    assert_eq!(receipt["supersedes"], Value::Null);

    let repeated = review_failure(state, FAILED_JOB, investigation).expect("idempotent review");
    assert_eq!(repeated["idempotent"], json!(true));
    assert_eq!(repeated["review_digest"], receipt["review_digest"]);
    assert_eq!(repeated["reviewed_at"], receipt["reviewed_at"]);

    let backlog = failure_backlog(state).expect("backlog");
    let investigated = backlog["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .find(|failure| failure["job_id"] == json!(FAILED_JOB))
        .expect("an investigated failure stays visible");
    assert_eq!(investigated["review_status"], json!("investigate"));

    // Closure needs an attributed cause, regression evidence and a named
    // prevention reference.
    for incomplete in [
        json!({"failure_digest": digest, "cause": "environment", "state": "verified_prevention",
               "correction": "Record the initiated call.", "evidence": [],
               "prevention_reference": "prep-controls-v1/failure-paths"}),
        json!({"failure_digest": digest, "cause": "environment", "state": "verified_prevention",
               "correction": "Record the initiated call.",
               "evidence": ["tests/opus_failure_workflow.rs::provider error"]}),
    ] {
        assert_eq!(
            review_failure(state, FAILED_JOB, incomplete)
                .expect_err("incomplete closure")
                .code,
            "review_invalid"
        );
    }

    let closed = review_failure(
        state,
        FAILED_JOB,
        json!({
            "failure_digest": digest,
            "cause": "environment",
            "state": "verified_prevention",
            "correction": "Record the initiated call as a rejected attempt.",
            "evidence": ["tests/opus_failure_workflow.rs::a_provider_error_without_observed_cost_records_an_unknown_model_and_unknown_cost"],
            "prevention_reference": "prep-controls-v1/failure-paths",
        }),
    )
    .expect("verified prevention");
    assert_eq!(closed["closes_failure"], json!(true));
    assert_eq!(closed["supersedes"], receipt["review_digest"]);

    let backlog = failure_backlog(state).expect("backlog after closure");
    assert_eq!(backlog["count"], json!(2));
    assert!(
        backlog["failures"]
            .as_array()
            .expect("failures")
            .iter()
            .all(|failure| failure["job_id"] != json!(FAILED_JOB)),
        "a verified prevention closes the entry"
    );

    // A closed review is final.
    assert_eq!(
        review_failure(
            state,
            FAILED_JOB,
            json!({
                "failure_digest": digest,
                "cause": "worker",
                "state": "investigate",
                "correction": "Reopen the same failure.",
                "evidence": [],
            }),
        )
        .expect_err("closed reviews are immutable")
        .code,
        "review_conflict"
    );
}

/// Only the private error message changes. Everything the public projection
/// shows stays identical, so a digest taken from the projection would not move.
#[test]
fn a_changed_private_failure_message_changes_the_failure_identity() {
    let temporary = temporary();
    let state = temporary.path();
    write_private_failure(state, "PRIVATE-FAILURE-A");
    let before = digest_of(state, FAILED_JOB);

    let public = failure_backlog(state).expect("backlog");
    let serialized = serde_json::to_string(&public).expect("serialized");
    assert!(
        !serialized.contains("PRIVATE-FAILURE"),
        "the private failure message must not reach the public backlog"
    );
    assert_eq!(public["failures"][0]["error"]["stage"], json!("provider"));
    assert_eq!(
        public["failures"][0]["error"]["code"],
        json!("provider_failure")
    );

    write_private_failure(state, "PRIVATE-FAILURE-B");
    let after = digest_of(state, FAILED_JOB);
    assert_ne!(
        before, after,
        "a changed private failure must change the failure identity"
    );

    // The review written for the earlier failure no longer binds this one.
    assert_eq!(
        review_failure(
            state,
            FAILED_JOB,
            json!({"failure_digest": before, "cause": "brief", "state": "investigate",
                   "correction": "Review the earlier message.", "evidence": []}),
        )
        .expect_err("a review of the old failure is stale")
        .code,
        "failure_digest_stale"
    );
    let serialized =
        serde_json::to_string(&failure_backlog(state).expect("backlog")).expect("serialized");
    assert!(!serialized.contains("PRIVATE-FAILURE"));
}

/// A verified prevention covers the failure it closed and nothing else.
#[test]
fn a_closed_failure_reopens_when_its_content_changes_and_keeps_the_old_review() {
    let temporary = temporary();
    let state = temporary.path();
    write_private_failure(state, "PRIVATE-FAILURE-A");
    let closed_digest = digest_of(state, FAILED_JOB);
    let closure = review_failure(
        state,
        FAILED_JOB,
        json!({
            "failure_digest": closed_digest,
            "cause": "environment",
            "state": "verified_prevention",
            "correction": "Pin the provider timeout.",
            "evidence": ["tests/opus_failure_workflow.rs::closed failure"],
            "prevention_reference": "prep-controls-v1/failure-paths",
        }),
    )
    .expect("verified prevention");
    assert_eq!(closure["closes_failure"], json!(true));
    assert_eq!(failure_backlog(state).expect("backlog")["count"], json!(0));

    // Root changes only the private message of the same job.
    write_private_failure(state, "PRIVATE-FAILURE-B");
    let backlog = failure_backlog(state).expect("backlog");
    let failure = &backlog["failures"][0];
    assert_eq!(
        backlog["count"],
        json!(1),
        "a changed failure is not closed"
    );
    assert_eq!(failure["review_status"], json!("stale_review"));
    assert_eq!(failure["review_binds_current_failure"], json!(false));
    assert_eq!(
        failure["review"]["failure_digest"],
        json!(closed_digest),
        "the earlier verified review stays visible as history"
    );
    assert_eq!(failure["review"]["state"], json!("verified_prevention"));
    let current = failure["failure_digest"]
        .as_str()
        .expect("digest")
        .to_owned();
    assert_ne!(current, closed_digest);
    assert!(
        !serde_json::to_string(&backlog)
            .unwrap()
            .contains("PRIVATE-FAILURE")
    );

    // The changed failure can be reviewed without rewriting the closed one.
    let reopened = review_failure(
        state,
        FAILED_JOB,
        json!({
            "failure_digest": current,
            "cause": "unknown",
            "state": "investigate",
            "correction": "Attribute the new provider message.",
            "evidence": [],
        }),
    )
    .expect("the new failure is reviewable");
    assert_eq!(reopened["state"], json!("investigate"));
    assert_eq!(reopened["retained_reviews"], json!(1));
    assert_eq!(reopened["supersedes"], closure["review_digest"]);

    let backlog = failure_backlog(state).expect("backlog");
    let history = &backlog["failures"][0]["review"]["history"][0];
    assert_eq!(history["failure_digest"], json!(closed_digest));
    assert_eq!(history["state"], json!("verified_prevention"));
    assert_eq!(history["cause"], json!("environment"));
    assert_eq!(history["correction"], json!("Pin the provider timeout."));
    assert_eq!(
        history["prevention_reference"],
        json!("prep-controls-v1/failure-paths"),
        "superseded evidence is retained in full, not as a dangling digest"
    );
    assert_eq!(
        backlog["failures"][0]["review_status"],
        json!("investigate")
    );
}

#[test]
fn a_superseded_investigation_keeps_its_earlier_content() {
    let temporary = temporary();
    let state = temporary.path();
    write_private_failure(state, "PRIVATE-FAILURE-A");
    let digest = digest_of(state, FAILED_JOB);
    let first = review_failure(
        state,
        FAILED_JOB,
        json!({"failure_digest": digest, "cause": "unknown", "state": "investigate",
               "correction": "Reproduce the exit locally.", "evidence": ["first note"]}),
    )
    .expect("first investigation");
    let second = review_failure(
        state,
        FAILED_JOB,
        json!({"failure_digest": digest, "cause": "source", "state": "investigate",
               "correction": "The source contract was missing.", "evidence": ["second note"]}),
    )
    .expect("refined investigation");
    assert_eq!(second["retained_reviews"], json!(1));
    assert_eq!(second["supersedes"], first["review_digest"]);

    let review = failure_backlog(state).expect("backlog")["failures"][0]["review"].clone();
    assert_eq!(review["cause"], json!("source"));
    assert_eq!(review["history"][0]["cause"], json!("unknown"));
    assert_eq!(
        review["history"][0]["correction"],
        json!("Reproduce the exit locally.")
    );
    assert_eq!(review["history"][0]["evidence"], json!(["first note"]));
    assert!(
        review["history"][0].get("history").is_none(),
        "the retained chain stays flat"
    );
}

#[test]
fn a_review_must_bind_the_exact_failure_of_a_failed_job() {
    let temporary = temporary();
    let state = temporary.path();
    write_jobs(state);
    let digest = digest_of(state, FAILED_JOB);

    // The digest of another failure never reviews this one.
    let other = digest_of(state, STALE_JOB);
    assert_eq!(
        review_failure(
            state,
            FAILED_JOB,
            json!({"failure_digest": other, "cause": "brief", "state": "investigate",
                   "correction": "Attribute the right failure.", "evidence": []}),
        )
        .expect_err("stale digest")
        .code,
        "failure_digest_stale"
    );

    for invalid in [
        json!({"failure_digest": digest, "cause": "model", "state": "investigate",
               "correction": "Blame the model.", "evidence": []}),
        json!({"failure_digest": digest, "cause": "worker", "state": "closed",
               "correction": "Close it.", "evidence": []}),
        json!({"failure_digest": digest, "cause": "worker", "state": "investigate",
               "correction": "Score the worker.", "evidence": [], "score": 2}),
    ] {
        assert_eq!(
            review_failure(state, FAILED_JOB, invalid)
                .expect_err("invalid review")
                .code,
            "review_invalid"
        );
    }

    assert_eq!(
        review_failure(
            state,
            COMPLETED_JOB,
            json!({"failure_digest": digest, "cause": "worker", "state": "investigate",
                   "correction": "Review completed work.", "evidence": []}),
        )
        .expect_err("a completed job carries no failure")
        .code,
        "job_not_failed"
    );
}

fn temporary() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn single_delegation(
    store: &ProfileStore,
) -> session_command_center_preview::opus::profile::DelegationEvent {
    let events = store.read_events().expect("events");
    match events.first().expect("one recorded attempt") {
        StoredEvent::Delegation(event) => event.clone(),
        other => panic!("unexpected event {other:?}"),
    }
}

/// The identity of a call that was initiated but produced no usable output.
fn initiated_attempt() -> DelegationInput {
    DelegationInput {
        delegation_id: Some("initiated-call".into()),
        session_id: "assigned-session".into(),
        cwd: "/retained-worktree/cell".into(),
        source_cwd: Some("/source".into()),
        filesystem_access: "isolated-worktree".into(),
        effort: Some("xhigh".into()),
        requested_effort: Some("xhigh".into()),
        effective_effort: Some("xhigh".into()),
        phase: Some("execution".into()),
        subscription_usage: Some(
            session_command_center_preview::opus::profile::StoredUsageSnapshot {
                checked_at: "2026-09-09T10:00:00Z".into(),
                five_hour_percent: 11.0,
                seven_day_percent: 22.0,
                seven_day_opus_percent: Some(33.0),
                seven_day_models_percent: Default::default(),
                maximum_relevant_percent: 33.0,
                extra_usage_enabled: false,
            },
        ),
        prepared: Some(StoredPreparedBinding {
            packet_id: "scalens-f-fixture".into(),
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

fn digest_of(state: &Path, job_id: &str) -> String {
    failure_backlog(state).expect("backlog")["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .find(|failure| failure["job_id"] == json!(job_id))
        .unwrap_or_else(|| panic!("missing failure {job_id}"))["failure_digest"]
        .as_str()
        .expect("digest")
        .to_owned()
}

/// One failed durable job whose private error message is the only thing that
/// changes between calls.
///
/// The request digest, status and finish time stay fixed, and an already
/// recorded review is preserved, so the only moving part is the private failure
/// content itself.
fn write_private_failure(state: &Path, message: &str) {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{FAILED_JOB}.json"));
    let mut job = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or_else(|| {
            json!({
                "schema": 1,
                "job_id": FAILED_JOB,
                "request_digest": "fixed-request-digest",
                "request_identity": {
                    "phase": "execution",
                    "packet_id": "scalens-f-fixture",
                    "model": REQUESTED_MODEL,
                },
                "status": "failed",
                "created_at": "2026-09-09T10:00:00Z",
                "finished_at": "2026-09-09T10:30:00Z",
                "arguments": {"context": SECRET_PROMPT},
            })
        });
    job["error"] = json!({
        "code": "provider_failure",
        "message": message,
        "next_action": "Root inspects the retained cell.",
        "details": {"rejection_stage": "provider", "rejection_cause": "unknown"},
    });
    fs::write(&path, serde_json::to_vec(&job).expect("job bytes")).expect("write job");
}

/// Durable jobs in the shape the job runner persists.
fn write_jobs(state: &Path) {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let job = |id: &str, status: &str, extra: Value| {
        let mut value = json!({
            "schema": 1,
            "job_id": id,
            "request_digest": format!("digest-{id}"),
            "request_identity": {
                "phase": "execution",
                "packet_id": "scalens-f-fixture",
                "route_id": "claude-code-opus-5-xhigh",
                "model": REQUESTED_MODEL,
                "reasoning": "xhigh",
                "prepared_delegation_digest": "d".repeat(64),
            },
            "status": status,
            "created_at": format!("2026-09-09T10:0{}:00Z", &id[..1]),
            "arguments": {"task": "scalens-f-fixture", "context": SECRET_PROMPT},
        });
        let map = value.as_object_mut().expect("job object");
        for (key, entry) in extra.as_object().expect("extra object") {
            map.insert(key.clone(), entry.clone());
        }
        fs::write(
            directory.join(format!("{id}.json")),
            serde_json::to_vec(&value).expect("job bytes"),
        )
        .expect("write job");
    };

    job(
        FAILED_JOB,
        "failed",
        json!({
            "finished_at": "2026-09-09T10:30:00Z",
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
                    "observed_cost": {"list_price_estimate_usd": 0.42},
                },
            },
        }),
    );
    job(
        STALE_JOB,
        "failed",
        json!({
            "finished_at": "2026-09-09T10:31:00Z",
            "error": {"code": "worktree_inspection_failed", "message": "unreadable",
                      "next_action": "Inspect the retained cell."},
        }),
    );
    job(
        RUNNING_JOB,
        "running",
        json!({"started_at": "2026-09-09T10:20:00Z", "worker_pid": 4242}),
    );
    job(COMPLETED_JOB, "completed", json!({"result": {"ok": true}}));
    job("55555555-5555-4555-8555-555555555555", "queued", json!({}));
}

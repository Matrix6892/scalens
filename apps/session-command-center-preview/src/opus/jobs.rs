//! Durable local jobs. A detached Rust worker owns execution; MCP connections
//! only submit and retrieve. A repeated key never starts the provider twice.
//!
//! The durable states of a job and the events that move them are the frozen
//! `scalens.durable-job-state.v1` contract in [`state`]. Every writer here moves
//! a job with [`Record::apply`] and every reader observes one with
//! [`Record::read`], so a state this contract does not allow is never written
//! and a record it cannot read is never acted on.
mod state;

use super::{
    admission_refusal::{self, Stage},
    error::BridgeError,
    evidence,
    execution::ExecutionService,
    profile::{FailureCause, ProfileStore},
    redact,
};
use crate::held_lock::HeldLock;
use fs2::FileExt;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use state::{Event, Record, Status};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::{
        fs::{OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use uuid::Uuid;

type Result<T> = std::result::Result<T, BridgeError>;
fn io(e: impl std::fmt::Display) -> BridgeError {
    BridgeError::internal(e.to_string())
}
fn directory(state: &Path) -> Result<PathBuf> {
    let path = state.join("jobs");
    fs::create_dir_all(&path).map_err(io)?;
    if fs::symlink_metadata(&path)
        .map_err(io)?
        .file_type()
        .is_symlink()
    {
        return Err(io("Job directory cannot be a symlink"));
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).map_err(io)?;
    Ok(path)
}
fn atomic(path: &Path, value: &Value) -> Result<()> {
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(io)?;
    file.write_all(&serde_json::to_vec(value).map_err(io)?)
        .map_err(io)?;
    file.sync_all().map_err(io)?;
    fs::rename(temp, path).map_err(io)?;
    File::open(path.parent().ok_or_else(|| io("Missing job parent"))?)
        .map_err(io)?
        .sync_all()
        .map_err(io)
}
/// Read one local JSON file, naming the exact path when it cannot be read.
///
/// A corrupt file is reported with its path and left exactly as it is: it is
/// never deleted, repaired, adopted or retried here, and the caller that hit it
/// keeps refusing the work it was asked to admit. A durable job record is read
/// through [`Record::read`], which validates the contract on top of this; the
/// submission key index has its own schema and is read as plain JSON.
fn read(path: &Path) -> Result<Value> {
    let bytes =
        fs::read(path).map_err(|cause| io(format!("{} is unreadable: {cause}", path.display())))?;
    serde_json::from_slice(&bytes)
        .map_err(|cause| io(format!("{} is not readable JSON: {cause}", path.display())))
}
fn lock(path: &Path) -> Result<HeldLock> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
        .map_err(io)?;
    f.try_lock_exclusive().map_err(|_| {
        BridgeError::new(
            "job_busy",
            "Job state is being updated.",
            "Retry retrieval; do not resubmit under a new key.",
        )
    })?;
    Ok(HeldLock::new(f))
}
fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// The one lock that serializes durable submission, cache admission and Root's
/// applying cache cleanup.
///
/// `start` already holds it for the whole submission, so the admission seam it
/// calls must never take it again: a second advisory lock on the same file
/// would report the state as busy.
pub(crate) fn submit_lock(state: &Path) -> Result<HeldLock> {
    lock(&directory(state)?.join("submit.lock"))
}

/// A durable job as the cache budget reads it.
///
/// This is a plain read. Unlike [`get`] it never rewrites a status, so the
/// read-only cache plan cannot turn a running job into an interrupted one, and
/// an incomplete job is never silently classified as terminal. It observes the
/// same validated states every other consumer does, so a record this contract
/// cannot read stops the accounting instead of being classified at all.
pub(crate) struct JobRecord {
    pub terminal: bool,
    /// The worktree this record itself registered, if it reached a terminal
    /// state that names one.
    pub worktree: Option<String>,
    /// The delegation this record itself registered, which the profile journal
    /// resolves to a worktree path and its source root.
    pub delegation: Option<String>,
    /// A continuation can name its retained worktree by session before it has
    /// written a result or error receipt.
    pub session: Option<String>,
    /// Readable arguments without a session: the job creates a new worktree.
    pub fresh: bool,
    /// Every checkout this record itself names, from the worktree it reported
    /// and from the arguments it was submitted with.
    ///
    /// The worktree path and its source travel together on purpose. A reader
    /// that keeps the path and drops the source turns a subscription-wide state
    /// directory into deletion authority over an unrelated project's cache.
    pub sources: Vec<String>,
}

pub(crate) fn records(state: &Path) -> Result<Vec<JobRecord>> {
    let entries = match fs::read_dir(state.join("jobs")) {
        Ok(entries) => entries,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(cause) => return Err(io(cause)),
    };
    let mut jobs = Vec::new();
    for entry in entries {
        let path = entry.map_err(io)?.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|value| value.to_str())
            .filter(|stem| Uuid::parse_str(stem).is_ok())
        else {
            continue;
        };
        let record = Record::read(&path, id)?;
        let job = record.value();
        let string = |value: &Value| value.as_str().map(str::to_owned);
        let mut sources = Vec::new();
        for candidate in [
            &job["result"]["worktree"]["source_cwd"],
            &job["arguments"]["cwd"],
        ] {
            if let Some(source) = string(candidate)
                && !sources.contains(&source)
            {
                sources.push(source);
            }
        }
        jobs.push(JobRecord {
            terminal: record.status().terminal(),
            worktree: string(&job["result"]["worktree"]["path"])
                .or_else(|| string(&job["error"]["details"]["retained_worktree"])),
            delegation: string(&job["result"]["delegation_id"])
                .or_else(|| string(&job["error"]["details"]["delegation_id"])),
            session: string(&job["arguments"]["session_id"]),
            fresh: job["arguments"].is_object() && job["arguments"]["session_id"].is_null(),
            sources,
        });
    }
    Ok(jobs)
}

/// Read-only legacy admission: a task outcome cannot prove that a running or
/// owner-lost durable controller finished its later self-check and publication.
/// The current job owns the session guard itself and is excluded explicitly.
pub(crate) fn unfinished_session_job(
    state: &Path,
    session: Uuid,
    current_job: Option<Uuid>,
) -> Result<Option<String>> {
    let directory = state.join("jobs");
    match fs::symlink_metadata(&directory) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(metadata) if metadata.file_type().is_dir() => {}
        _ => return Err(io("Job ownership directory cannot be inspected safely")),
    }
    for entry in fs::read_dir(&directory).map_err(io)? {
        let entry = entry.map_err(io)?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|value| value.to_str())
            .and_then(|value| Uuid::parse_str(value).ok())
        else {
            continue;
        };
        if Some(id) == current_job {
            continue;
        }
        if !entry.file_type().map_err(io)?.is_file() {
            return Err(io("Job ownership record is not a regular file"));
        }
        let record = Record::read(&path, &id.to_string())?;
        if !matches!(record.status(), Status::Running | Status::Interrupted) {
            continue;
        }
        let args = record.value()["arguments"]
            .as_object()
            .ok_or_else(|| io("Unfinished job has unknown session ownership"))?;
        if let Some(value) = args.get("session_id").filter(|value| !value.is_null()) {
            let recorded = value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| io("Unfinished job has unreadable session ownership"))?;
            if recorded == session {
                return Ok(Some(id.to_string()));
            }
        }
    }
    Ok(None)
}

/// The matching invocation intent binds a fresh job to its assigned session.
/// Its validated durable state must be consulted even without a submitted
/// session_id or a self-check directory. Missing ownership stays unknown.
pub(crate) fn unfinished_bound_job(state: &Path, id: Uuid) -> Result<bool> {
    let path = state.join("jobs").join(format!("{id}.json"));
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        _ => return Err(io("Bound durable ownership cannot be inspected safely")),
    }
    let record = Record::read(&path, &id.to_string())?;
    Ok(matches!(
        record.status(),
        Status::Running | Status::Interrupted
    ))
}

/// A legacy task outcome predates its recipe. Only a validated completed job
/// receipt can additionally prove the recipe returned and cleanup succeeded.
pub(crate) fn completed_session_self_check(state: &Path, id: Uuid, session: Uuid) -> Result<bool> {
    let path = state.join("jobs").join(format!("{id}.json"));
    match fs::symlink_metadata(&path) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Ok(metadata) if metadata.file_type().is_file() => {}
        _ => return Err(io("Completed session receipt cannot be inspected safely")),
    }
    let record = Record::read(&path, &id.to_string())?;
    let result = &record.value()["result"];
    let report = &result["self_check"];
    Ok(record.status() == Status::Completed
        && result["session_id"]
            .as_str()
            .and_then(|value| Uuid::parse_str(value).ok())
            == Some(session)
        && result["session_execution_error"].is_null()
        && (report["status"] == "passed" || failed_self_check_cleanup_proven(report))
        && report.get("cleanup_error") == Some(&Value::Null))
}

/// An ordinary failed recipe is correctable: exit_status is recorded only
/// after the supervisor proved reap/drain. Every earlier step must have passed
/// and every later step must be unlaunched; uncertain runner failures refuse.
fn failed_self_check_cleanup_proven(report: &Value) -> bool {
    if report["schema_version"] != 1
        || report["contract"] != super::self_check::CONTRACT
        || report["status"] != "failed"
        || report["reason"] != "step_failed"
    {
        return false;
    }
    let Some(failed_step) = report["failed_step"].as_str().filter(|id| !id.is_empty()) else {
        return false;
    };
    let Some(steps) = report["steps"]
        .as_array()
        .filter(|steps| !steps.is_empty() && steps.len() <= super::self_check::MAX_STEPS)
    else {
        return false;
    };
    let Some(failed_index) = steps.iter().position(|step| step["id"] == failed_step) else {
        return false;
    };
    steps.iter().enumerate().all(|(index, step)| {
        step["id"].as_str().is_some_and(|id| !id.is_empty())
            && steps[..index].iter().all(|prior| prior["id"] != step["id"])
            && step.get("truncated") == Some(&Value::Bool(false))
            && if index < failed_index {
                step["status"] == "passed"
                    && step.get("failure") == Some(&Value::Null)
                    && step["exit_code"] == 0
            } else if index == failed_index {
                step["status"] == "failed"
                    && step["failure"] == "exit_status"
                    && step["exit_code"]
                        .as_i64()
                        .is_some_and(|code| code != 0 && i32::try_from(code).is_ok())
            } else {
                step["status"] == "not_run"
                    && step.get("failure") == Some(&Value::Null)
                    && step.get("exit_code") == Some(&Value::Null)
            }
    })
}

/// The exact models one durable job observed, with when it finished.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedModels {
    pub job_id: String,
    /// `finished_at`, or `created_at` for a record that never finished.
    pub at: String,
    pub models: Vec<String>,
    /// Whether Claude Code chose the model from a family alias: a fresh
    /// family request, not an exact, revision or prepared turn, which all
    /// run on an exact ID fixed beforehand.
    pub alias_resolved: bool,
}

/// Every job record's observed models, read without any side effect.
///
/// A delivered job reports `result.actual_models`; a refused one that still
/// observed a model reports `error.details.observed_cost.actual_models`.  A
/// missing job directory is no observation.  A record this contract cannot
/// read stops the report instead of being skipped.
pub fn observed_models(state: &Path) -> Result<Vec<ObservedModels>> {
    let entries = match fs::read_dir(state.join("jobs")) {
        Ok(entries) => entries,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(cause) => return Err(io(cause)),
    };
    let mut observed = Vec::new();
    for entry in entries {
        let path = entry.map_err(io)?.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|value| value.to_str())
            .filter(|stem| Uuid::parse_str(stem).is_ok())
        else {
            continue;
        };
        let record = Record::read(&path, id)?;
        let job = record.value();
        let models = [
            &job["result"]["actual_models"],
            &job["error"]["details"]["observed_cost"]["actual_models"],
        ]
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
        if models.is_empty() {
            continue;
        }
        let at = job["finished_at"]
            .as_str()
            .or_else(|| job["created_at"].as_str())
            .unwrap_or_default()
            .to_owned();
        let arguments = &job["arguments"];
        let alias_resolved = arguments["model"]
            .as_str()
            .is_none_or(|model| super::claude::requested_family(model).is_some())
            && arguments["session_id"].is_null()
            && arguments["prepared_delegation"].is_null();
        observed.push(ObservedModels {
            job_id: id.to_owned(),
            at,
            models,
            alias_resolved,
        });
    }
    observed.sort_by(|left, right| (&left.at, &left.job_id).cmp(&(&right.at, &right.job_id)));
    Ok(observed)
}

fn job_path(state: &Path, id: &str) -> Result<PathBuf> {
    Uuid::parse_str(id).map_err(io)?;
    Ok(directory(state)?.join(format!("{id}.json")))
}

const REVIEW_STATES: [&str; 2] = ["investigate", "verified_prevention"];
const REVIEW_FIELDS: [&str; 6] = [
    "failure_digest",
    "cause",
    "state",
    "correction",
    "evidence",
    "prevention_reference",
];
const MAX_REVIEW_EVIDENCE: usize = 12;

fn invalid_review(message: impl Into<String>) -> BridgeError {
    BridgeError::new(
        "review_invalid",
        message,
        "Send one cause, one state, a concrete correction and its evidence. The bridge never repairs a review.",
    )
}

fn bounded_text(value: Option<&Value>, field: &str, maximum: usize) -> Result<String> {
    let text = value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty() && text.chars().count() <= maximum)
        .ok_or_else(|| {
            invalid_review(format!(
                "review.{field} must be a non-empty string of at most {maximum} characters."
            ))
        })?;
    Ok(text.to_owned())
}

/// Job identifiers stored in this state directory.
///
/// Only `<uuid>.json` is a job. The submission index, heartbeat, lock and
/// temporary files never parse as a job identifier.
fn job_ids(state: &Path) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for entry in fs::read_dir(directory(state)?).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if Uuid::parse_str(stem).is_ok() {
            ids.push(stem.to_owned());
        }
    }
    ids.sort();
    Ok(ids)
}

/// The part of a failure that is safe to publish outside the job file.
///
/// A structured bridge error keeps its code, next action, attributed stage and
/// observed cost. Its message stays in the job file because a provider message
/// can quote model output. An unstructured status line is written by the bridge
/// itself and is shown as it stands.
fn safe_error(job: &Value) -> Value {
    match &job["error"] {
        Value::Object(error) => {
            let details = error.get("details").and_then(Value::as_object);
            let detail = |key: &str| {
                details
                    .and_then(|map| map.get(key))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            json!({
                "kind": "bridge_error",
                "code": error.get("code").cloned().unwrap_or(Value::Null),
                "next_action": error.get("next_action").cloned().unwrap_or(Value::Null),
                "stage": detail("rejection_stage"),
                "cause": detail("rejection_cause"),
                "phase": detail("phase"),
                "attempt_cost_recorded": detail("attempt_cost_recorded"),
                "observed_cost": detail("observed_cost"),
                "delegation_id": detail("delegation_id"),
                "retained_worktree": detail("retained_worktree"),
            })
        }
        Value::String(status) => json!({"kind": "worker_status", "note": status}),
        _ => json!({"kind": "unknown"}),
    }
}

/// The exact failure a review binds to.
///
/// The identity covers the complete durable failure as it is stored: the
/// request identity and the whole raw error, including the private message that
/// the public projection withholds. A digest exposes none of that content, so
/// hashing the private failure and publishing a safe projection are two
/// separate jobs. Any change to the recorded failure yields a new digest, which
/// makes an earlier review stale instead of silently covering new content.
fn failure_digest(job: &Value) -> Result<String> {
    let identity = json!({
        "job_id": job["job_id"],
        "request_digest": job["request_digest"],
        "request_identity": job.get("request_identity"),
        "status": job["status"],
        "finished_at": job.get("finished_at"),
        "error": job.get("error"),
    });
    Ok(hex::encode(Sha256::digest(
        serde_json::to_vec(&identity).map_err(io)?,
    )))
}

fn validate_review(review: &Value, digest: &str) -> Result<Value> {
    let map = review
        .as_object()
        .ok_or_else(|| invalid_review("The review must be an object."))?;
    if let Some(unknown) = map
        .keys()
        .find(|key| !REVIEW_FIELDS.contains(&key.as_str()))
    {
        return Err(invalid_review(format!(
            "Unsupported review field: {unknown}. A review records attribution, correction and evidence only."
        )));
    }
    let supplied = map
        .get("failure_digest")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if supplied != digest {
        return Err(BridgeError::with_detail_values(
            "failure_digest_stale",
            "The review does not bind the current failure of this job.",
            "Read the failure backlog again and review the exact failure it reports.",
            [("expected", json!(digest)), ("actual", json!(supplied))],
        ));
    }
    let cause = map
        .get("cause")
        .and_then(Value::as_str)
        .and_then(FailureCause::parse_any)
        .ok_or_else(|| {
            invalid_review(
                "review.cause must be worker, brief, source, validator, environment or unknown.",
            )
        })?;
    let state = map
        .get("state")
        .and_then(Value::as_str)
        .filter(|state| REVIEW_STATES.contains(state))
        .ok_or_else(|| {
            invalid_review("review.state must be investigate or verified_prevention.")
        })?;
    let correction = bounded_text(map.get("correction"), "correction", 2_000)?;
    let evidence = map
        .get("evidence")
        .and_then(Value::as_array)
        .filter(|items| items.len() <= MAX_REVIEW_EVIDENCE)
        .ok_or_else(|| {
            invalid_review(format!(
                "review.evidence must be a list of at most {MAX_REVIEW_EVIDENCE} findings."
            ))
        })?
        .iter()
        .map(|item| bounded_text(Some(item), "evidence", 500))
        .collect::<Result<Vec<_>>>()?;
    let prevention = map
        .get("prevention_reference")
        .filter(|value| !value.is_null())
        .map(|value| bounded_text(Some(value), "prevention_reference", 200))
        .transpose()?;
    if state == "verified_prevention" {
        // Closure is evidence, not confidence. An unattributed failure stays an
        // investigation, and a claim without a regression finding and a named
        // prevention reference closes nothing.
        if cause == FailureCause::Unknown {
            return Err(invalid_review(
                "An unknown cause stays an investigation. Attribute the cause before claiming verified prevention.",
            ));
        }
        if evidence.is_empty() {
            return Err(invalid_review(
                "verified_prevention requires nonempty regression evidence.",
            ));
        }
        if prevention.is_none() {
            return Err(invalid_review(
                "verified_prevention requires a prevention control or lesson reference.",
            ));
        }
    }
    Ok(json!({
        "schema": 1,
        "failure_digest": digest,
        "cause": cause.as_str(),
        "state": state,
        "correction": correction,
        "evidence": evidence,
        "prevention_reference": prevention,
    }))
}

/// Every earlier review of this job, oldest first.
///
/// The record that is being replaced is appended with its own nested history
/// removed, so the chain stays flat and each entry keeps its complete
/// attribution, correction, evidence and the failure digest it was written for.
fn review_history(existing: Option<Value>) -> Vec<Value> {
    let Some(mut previous) = existing else {
        return Vec::new();
    };
    let mut history = previous
        .get_mut("history")
        .and_then(|value| value.as_array_mut())
        .map(std::mem::take)
        .unwrap_or_default();
    if let Some(map) = previous.as_object_mut() {
        map.remove("history");
    }
    history.push(previous);
    history
}

/// Failures Root has not closed yet.
///
/// The backlog is a read of the durable jobs that already exist: there is no
/// second incident store. Arguments, prompts and model output never leave the
/// job file, so an entry carries the request identity, the safe error shape and
/// the review state. An investigation stays visible, and only a verified
/// prevention that binds the current failure digest closes an entry: a review
/// state alone never hides a job whose failure has since changed.
pub fn failure_backlog(state: &Path) -> Result<Value> {
    let mut failures = Vec::new();
    for id in job_ids(state)? {
        // The same recovery `get` performs: a running job whose worker is gone
        // becomes interrupted instead of being missing from the backlog.
        let job = get(state, &id)?;
        if !Status::parse(&job["status"]).is_some_and(Status::failure) {
            continue;
        }
        let digest = failure_digest(&job)?;
        let review = job.get("review").filter(|value| !value.is_null());
        let binds_current = review.is_some_and(|value| value["failure_digest"] == json!(digest));
        if binds_current && review.is_some_and(|value| value["state"] == "verified_prevention") {
            continue;
        }
        failures.push(json!({
            "job_id": job["job_id"],
            "status": job["status"],
            "created_at": job.get("created_at"),
            "started_at": job.get("started_at"),
            "finished_at": job.get("finished_at"),
            "request_identity": job.get("request_identity"),
            "failure_digest": digest,
            "review_status": match review {
                // A review of an earlier failure is evidence, not coverage.
                Some(_) if !binds_current => "stale_review",
                Some(value) => value["state"].as_str().unwrap_or("investigate"),
                None => "pending",
            },
            "review_binds_current_failure": binds_current,
            "review": review,
            "error": safe_error(&job),
        }));
    }
    failures.sort_by(|left, right| {
        (left["created_at"].as_str(), left["job_id"].as_str())
            .cmp(&(right["created_at"].as_str(), right["job_id"].as_str()))
    });
    Ok(json!({
        "schema": 1,
        "generated_at": now(),
        "count": failures.len(),
        "failures": failures,
        "note": "Root attributes each failure explicitly. A pending or investigated failure is never removed automatically and never becomes a trusted rule on its own.",
    }))
}

/// Unfinished durable jobs and records whose state cannot be read.
///
/// This only names uncertainty: it never probes a worker lease, reconciles a
/// running job, repeats execution or changes a record. Retrieve a running job
/// with [`get`] when Root needs to verify whether its owner is gone.
pub fn open_jobs(state: &Path) -> Result<Value> {
    let entries = match fs::read_dir(state.join("jobs")) {
        Ok(entries) => Some(entries),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => None,
        Err(cause) => return Err(io(cause)),
    };
    let mut jobs = Vec::new();
    if let Some(entries) = entries {
        for entry in entries {
            let path = entry.map_err(io)?.path();
            if path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path
                .file_stem()
                .and_then(|value| value.to_str())
                .filter(|stem| Uuid::parse_str(stem).is_ok())
            else {
                continue;
            };
            match Record::read(&path, id) {
                Ok(record) => {
                    let open_kind = match record.status() {
                        Status::Queued => "launch_unproven",
                        Status::Running => "owner_unverified",
                        _ => continue,
                    };
                    let job = record.value();
                    jobs.push(json!({
                        "job_id": job.get("job_id"),
                        "status": job.get("status"),
                        "open_kind": open_kind,
                        "created_at": job.get("created_at"),
                        "started_at": job.get("started_at"),
                        "request_identity": job.get("request_identity"),
                    }));
                }
                Err(cause) => jobs.push(json!({
                    "job_id": id,
                    "status": null,
                    "open_kind": "unreadable_record",
                    "created_at": null,
                    "started_at": null,
                    "request_identity": null,
                    "error_code": cause.code,
                    "record": path.display().to_string(),
                })),
            }
        }
    }
    jobs.sort_by(|left, right| {
        (left["created_at"].as_str(), left["job_id"].as_str())
            .cmp(&(right["created_at"].as_str(), right["job_id"].as_str()))
    });
    Ok(json!({
        "schema": 1,
        "generated_at": now(),
        "count": jobs.len(),
        "jobs": jobs,
        "note": "This list names uncertainty; it repeats nothing and cancels nothing. get_claude_job reconciles a running job.",
    }))
}

/// Record Root's review of one exact failure.
///
/// The review binds the job identity and the recomputed failure digest, carries
/// exactly one cause, and is idempotent: repeating the identical review returns
/// the stored receipt without writing. A review written against another failure
/// of the same job is refused as stale.
///
/// A verified prevention is final for the failure it closed, and only for that
/// failure: when the recorded failure changes, Root reviews the new one and the
/// earlier closed review is retained as history instead of being rewritten. A
/// superseded review is kept in full, not as a dangling digest.
pub fn review_failure(state: &Path, job_id: &str, review: Value) -> Result<Value> {
    let path = job_path(state, job_id)?;
    // Recovery first: this takes the worker lock, so it must not run while the
    // review holds it.
    let recovered = get(state, job_id)?;
    let status = recovered["status"].as_str().unwrap_or_default().to_owned();
    if !Status::parse(&recovered["status"]).is_some_and(Status::failure) {
        return Err(BridgeError::new(
            "job_not_failed",
            format!("Job {job_id} is {status}, so it carries no failure to review."),
            "Review a failed or interrupted job. Accepted work is judged with delegation feedback instead.",
        ));
    }
    let digest = failure_digest(&recovered)?;
    let normalized = validate_review(&review, &digest)?;
    let review_digest = hex::encode(Sha256::digest(serde_json::to_vec(&normalized).map_err(io)?));
    let _lock = lock(&path.with_extension("worker.lock"))?;
    let mut record = Record::read(&path, job_id)?;
    let job = record.value();
    if failure_digest(job)? != digest {
        return Err(BridgeError::new(
            "failure_digest_stale",
            "The failure changed while the review was being validated.",
            "Read the failure backlog again and review the exact failure it reports.",
        ));
    }
    let existing = job.get("review").filter(|value| !value.is_null()).cloned();
    let idempotent = existing
        .as_ref()
        .is_some_and(|value| value["review_digest"] == json!(review_digest));
    if !idempotent {
        // Closure is final for the failure it closed. A different failure of the
        // same job is new work, and its earlier closed review stays as evidence.
        if existing.as_ref().is_some_and(|value| {
            value["state"] == "verified_prevention" && value["failure_digest"] == json!(digest)
        }) {
            return Err(BridgeError::new(
                "review_conflict",
                "This exact failure is already closed by a verified prevention review.",
                "Reopen the work as a new job instead of rewriting a closed review.",
            ));
        }
        let mut entry = normalized;
        let entry_map = entry.as_object_mut().expect("normalized review");
        entry_map.insert("review_digest".into(), json!(review_digest));
        entry_map.insert("reviewed_at".into(), json!(now()));
        entry_map.insert(
            "supersedes".into(),
            existing
                .as_ref()
                .map(|value| value["review_digest"].clone())
                .unwrap_or(Value::Null),
        );
        // The superseded review is retained in full, so its attribution and
        // evidence survive both a refined investigation and a changed failure.
        entry_map.insert("history".into(), Value::Array(review_history(existing)));
        // The review lifecycle is separate from the job's own state: recording
        // one never moves the failure it attributes.
        record.set_review(entry);
        atomic(&path, record.value())?;
    }
    let stored = &record.value()["review"];
    Ok(json!({
        "schema": 1,
        "job_id": job_id,
        "failure_digest": digest,
        "review_digest": stored["review_digest"],
        "cause": stored["cause"],
        "state": stored["state"],
        "closes_failure": stored["state"] == "verified_prevention",
        "idempotent": idempotent,
        "reviewed_at": stored["reviewed_at"],
        "supersedes": stored["supersedes"],
        "retained_reviews": stored["history"].as_array().map_or(0, Vec::len),
        "note": "A review records Root's attribution and its prevention evidence. It never scores a model and never promotes a lesson.",
    }))
}

/// Submission key index schema 2.
const INDEX_SCHEMA: u64 = 2;

/// The exact fields of a schema 2 index. The admission time and the cache
/// admission proof travel with the reserved intent, so finishing a publication
/// never admits the request a second time.
const INDEX_FIELDS: [&str; 6] = [
    "schema",
    "submission_state",
    "job_id",
    "request_digest",
    "created_at",
    "cache_admission",
];

/// A submission whose publication may not have finished.
struct Reservation {
    job_id: String,
    request_digest: String,
    /// When the request was admitted, and the cache admission that admitted it.
    created_at: Value,
    cache_admission: Value,
}

impl Reservation {
    fn index(&self, submission_state: &str) -> Value {
        json!({
            "schema": INDEX_SCHEMA,
            "submission_state": submission_state,
            "job_id": self.job_id,
            "request_digest": self.request_digest,
            "created_at": self.created_at,
            "cache_admission": self.cache_admission,
        })
    }
}

/// What one submission key index establishes.
enum KeyIndex {
    Reserved(Reservation),
    /// A ready schema 2 index, or the historical two-field index, which was
    /// always written after its job record.
    Published {
        job_id: String,
        request_digest: String,
    },
}

/// A submission index that exists but cannot be read as either schema.
///
/// Like an unreadable job record, it is named and left exactly as it is.
fn index_invalid(path: &Path, problem: &str) -> BridgeError {
    BridgeError::with_detail_values(
        "job_index_invalid",
        format!("{} {problem}.", path.display()),
        "Inspect this exact submission index. The bridge never repairs, replaces or re-admits one.",
        [("index", json!(path.display().to_string()))],
    )
}

impl KeyIndex {
    /// Read one submission index, refusing anything it cannot establish.
    ///
    /// A reserved intent without its admission time or admitted cache plan is
    /// refused, not completed with a new one: the proof is historical evidence.
    fn read(path: &Path) -> Result<Self> {
        let value = read(path)?;
        let Some(map) = value.as_object() else {
            return Err(index_invalid(path, "is not a submission index object"));
        };
        let job_id = map.get("job_id").and_then(Value::as_str);
        let request_digest = map.get("request_digest").and_then(Value::as_str);
        let (Some(job_id), Some(request_digest)) = (job_id, request_digest) else {
            return Err(index_invalid(path, "names no job or request digest"));
        };
        if Uuid::parse_str(job_id).is_err() {
            return Err(index_invalid(path, "names no valid job identity"));
        }
        let published = || KeyIndex::Published {
            job_id: job_id.to_owned(),
            request_digest: request_digest.to_owned(),
        };
        if map.len() == 2 {
            return Ok(published());
        }
        if map.get("schema") != Some(&json!(INDEX_SCHEMA))
            || map.len() != INDEX_FIELDS.len()
            || INDEX_FIELDS.iter().any(|field| !map.contains_key(*field))
        {
            return Err(index_invalid(
                path,
                "is neither submission index schema 2 nor the historical two-field index",
            ));
        }
        let created_at = &map["created_at"];
        if !created_at
            .as_str()
            .is_some_and(|time| chrono::DateTime::parse_from_rfc3339(time).is_ok())
        {
            return Err(index_invalid(path, "does not record its admission time"));
        }
        let cache_admission = &map["cache_admission"];
        if cache_admission.get("decision") != Some(&json!("admit")) {
            return Err(index_invalid(path, "records no admitted cache plan"));
        }
        match map["submission_state"].as_str() {
            Some("ready") => Ok(published()),
            Some("reserved") => Ok(KeyIndex::Reserved(Reservation {
                job_id: job_id.to_owned(),
                request_digest: request_digest.to_owned(),
                created_at: created_at.clone(),
                cache_admission: cache_admission.clone(),
            })),
            _ => Err(index_invalid(path, "carries an unknown submission state")),
        }
    }
}

/// Whether a job record exists. Only a proven absence answers no: a record
/// that cannot be inspected is reported, never treated as missing.
fn record_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(cause) => Err(io(format!("{} is unreadable: {cause}", path.display()))),
    }
}

/// Whether a stored job records exactly this request.
fn same_request(job: &Value, digest: &str, arguments: &Value) -> bool {
    job.get("request_digest").and_then(Value::as_str) == Some(digest)
        && job.get("arguments") == Some(arguments)
}

fn record_mismatch(index: &Path, record: &Path) -> BridgeError {
    BridgeError::with_detail_values(
        "job_index_mismatch",
        format!(
            "{} does not record the request its submission index {} names.",
            record.display(),
            index.display()
        ),
        "Inspect both exact files. The bridge never repairs, replaces or dispatches either one.",
        [
            ("index", json!(index.display().to_string())),
            ("record", json!(record.display().to_string())),
        ],
    )
}

fn record_missing(index: &Path, record: &Path) -> BridgeError {
    BridgeError::with_detail_values(
        "job_record_missing",
        format!(
            "{} names a published job, but {} does not exist.",
            index.display(),
            record.display()
        ),
        "The outcome cannot be established: the job may have run and been deleted. Inspect the index. The bridge never recreates a published job.",
        [
            ("index", json!(index.display().to_string())),
            ("record", json!(record.display().to_string())),
        ],
    )
}

/// Answer a request key that already has an index, without admitting it again.
///
/// A reserved intent finishes its own publication. A published one returns
/// its job only while that job records this exact request. A published job
/// that is missing is refused: nothing distinguishes a deletion after execution
/// from incomplete storage, so no new job and no new effect is authorized.
fn replay(
    state: &Path,
    index: &Path,
    digest: &str,
    request_identity: Value,
    arguments: Value,
) -> Result<Value> {
    let recorded = KeyIndex::read(index)?;
    let recorded_digest = match &recorded {
        KeyIndex::Reserved(reservation) => &reservation.request_digest,
        KeyIndex::Published { request_digest, .. } => request_digest,
    };
    if recorded_digest != digest {
        return Err(BridgeError::new(
            "request_key_conflict",
            "This key belongs to a different request.",
            "Retrieve the existing job or choose a key for genuinely new work.",
        ));
    }
    match recorded {
        KeyIndex::Reserved(reservation) => {
            publish(state, index, &reservation, request_identity, arguments)
        }
        KeyIndex::Published { job_id, .. } => {
            let path = job_path(state, &job_id)?;
            if !record_exists(&path)? {
                return Err(record_missing(index, &path));
            }
            // The job keeps its own lifecycle and result, but a key never
            // returns a different request than the one it published.
            let record = Record::read(&path, &job_id)?;
            if !same_request(record.value(), digest, &arguments) {
                return Err(record_mismatch(index, &path));
            }
            get(state, &job_id)
        }
    }
}

/// Finish publishing a reserved submission under its exact recorded identity.
///
/// A missing job record is written from the reservation with its original
/// admission time and proof. An existing record is adopted unchanged only while
/// it is still queued and records the same request, identity, admission time
/// and proof. Only then is the index marked ready and the worker launched, so a
/// crash anywhere in between leaves an intent the same request finishes: never
/// a second job, a second admission or a launch of work that already ran.
fn publish(
    state: &Path,
    index: &Path,
    reservation: &Reservation,
    request_identity: Value,
    arguments: Value,
) -> Result<Value> {
    let Reservation {
        job_id,
        request_digest,
        created_at,
        cache_admission,
    } = reservation;
    let path = job_path(state, job_id)?;
    let record = if record_exists(&path)? {
        let record = Record::read(&path, job_id)?;
        let job = record.value();
        let adopted = record.status() == Status::Queued
            && same_request(job, request_digest, &arguments)
            && job.get("request_identity") == Some(&request_identity)
            && job.get("created_at") == Some(created_at)
            && job.get("cache_admission") == Some(cache_admission);
        if !adopted {
            return Err(record_mismatch(index, &path));
        }
        record
    } else {
        // `Record::queued` stamps the current time. This job was admitted at
        // the reserved time, so that exact value replaces it before anything is
        // written. Its state and identity still come from the contract.
        let queued = Record::queued(
            job_id,
            Map::from_iter([
                ("request_digest".into(), json!(request_digest)),
                ("request_identity".into(), request_identity),
                ("cache_admission".into(), cache_admission.clone()),
                ("arguments".into(), arguments),
            ]),
        );
        let mut job = queued.value().clone();
        job["created_at"] = created_at.clone();
        atomic(&path, &job)?;
        Record::read(&path, job_id)?
    };
    atomic(index, &reservation.index("ready"))?;
    launch(state, job_id, &path, record)
}

/// Launch the detached worker of a published job.
fn launch(state: &Path, id: &str, path: &Path, mut record: Record) -> Result<Value> {
    let launch = Command::new(std::env::current_exe().map_err(io)?)
        .args(["opus", "job-run", "--state-dir"])
        .arg(state)
        .args(["--job-id", id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    match launch {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        // The launch failed before any worker, credential preflight or provider
        // call existed, so the queued job fails durably with the exact reason.
        Err(error) => {
            record.apply(Event::LaunchFailed(json!(error.to_string())))?;
            atomic(path, record.value())?;
        }
    }
    public(state, id, record)
}

/// A job as a caller outside the bridge sees it: the record without its
/// arguments, plus the task evidence its identity locates.
///
/// The evidence is read, never written: retrieving a job neither changes its
/// evidence nor launches anything, and an intent without an outcome stays
/// `unknown`.
fn public(state: &Path, id: &str, record: Record) -> Result<Value> {
    let mut job = record.into_public();
    job["invocation_evidence"] = evidence::inspect(state, id)?;
    Ok(job)
}

pub fn start(state: &Path, key: &str, arguments: Value) -> Result<Value> {
    if key.is_empty() || key.len() > 200 || !arguments.is_object() {
        return Err(io("A request_key and delegation object are required"));
    }
    if serde_json::to_vec(&arguments).map_err(io)?.len() > 800_000 {
        return Err(io("Delegation exceeds byte budget"));
    }
    let selected_model =
        super::claude::selected_model(arguments.get("model").and_then(Value::as_str))?;
    // A malformed phase or prepared binding fails here, before a worker,
    // credential preflight or provider call exists.
    let request_identity = super::prepared::request_identity(&arguments)?;
    let dir = directory(state)?;
    let _lock = submit_lock(state)?;
    let index = dir.join(format!(
        "key-{}.json",
        hex::encode(Sha256::digest(key.as_bytes()))
    ));
    let digest = hex::encode(Sha256::digest(serde_json::to_vec(&arguments).map_err(io)?));
    if record_exists(&index)? {
        // The key index is not a job record: it has its own schema and is read
        // as plain JSON. The job it names is read as a job.
        return replay(state, &index, &digest, request_identity, arguments);
    }
    let attempt_id = Uuid::new_v4();
    let refuse = |stage, error| {
        admission_refusal::record(
            state,
            attempt_id,
            stage,
            arguments.as_object().expect("checked object"),
            Some(key),
            &selected_model,
            error,
        )
    };
    // Admission observes the prepared source before consuming a new request key.
    // Execution repeats this check when it creates the frozen snapshot. Replays
    // return above; resumed sessions keep their already pinned worktree.
    if let Some(args) = arguments.as_object()
        && args.get("session_id").is_none_or(Value::is_null)
        && let Some(cwd) = args.get("cwd").and_then(Value::as_str)
        && let Some(request) = super::prepared::parse(args)?
    {
        let source = super::claude::resolve_working_directory(Some(cwd))
            .map_err(|error| refuse(Stage::JobSourceAdmission, error))?;
        let observed = super::worktree::capture_git_source_epoch(Path::new(&source))
            .map_err(|error| refuse(Stage::JobSourceAdmission, error))?;
        request
            .assert_source_epoch(&observed)
            .map_err(|error| refuse(Stage::JobSourceAdmission, error))?;
    }
    // Only genuinely new work reaches admission: the idempotent branch above
    // returned the existing job without cleanup, billing or a second dispatch.
    // A refused admission is a structured refusal that happens before the job
    // file, the key index and the worker exist, so the provider is never
    // initiated and no pretend completed job is created. The submission lock is
    // already held here, which is why the seam must not take it again.
    let cache_admission = crate::storage::admit_new_job(state, &arguments)
        .map_err(|error| refuse(Stage::JobCacheAdmission, error))?
        .to_json();
    let reservation = Reservation {
        job_id: Uuid::new_v4().to_string(),
        request_digest: digest,
        created_at: json!(now()),
        cache_admission,
    };
    // The reserved intent is durable before the job record. A crash after this
    // write is finished by the same request under the same job, with this
    // admission time and proof, and is never admitted a second time.
    atomic(&index, &reservation.index("reserved"))?;
    publish(state, &index, &reservation, request_identity, arguments)
}

/// Retrieve one durable job, recovering a job whose worker is provably gone.
///
/// Capturing the worker lease is the proof: while the lease is held the job is
/// still owned and is returned exactly as it stands, however long its heartbeat
/// has been silent. A queued job is never recovered on a timer here, because
/// nothing in this read proves whether its worker was launched.
pub fn get(state: &Path, id: &str) -> Result<Value> {
    let path = job_path(state, id)?;
    let mut record = Record::read(&path, id)?;
    if record.status() == Status::Running {
        let lock_path = path.with_extension("worker.lock");
        if let Ok(_lock) = lock(&lock_path) {
            // The lease was free: re-read, because the owner may have written a
            // terminal receipt between the two observations.
            record = Record::read(&path, id)?;
            if record.status() == Status::Running {
                // Validate before recovery writes anything. Return this same
                // checked handle: a later second read must not turn a written
                // interruption into an evidence-validation refusal.
                let invocation_evidence = evidence::inspect(state, id)?;
                record.apply(Event::OwnerLost)?;
                atomic(&path, record.value())?;
                let mut job = record.into_public();
                job["invocation_evidence"] = invocation_evidence;
                return Ok(job);
            }
        }
    }
    public(state, id, record)
}

/// Repeat [`get`] until the job is completed, failed or interrupted, calling
/// `pause` between two reads, or until the pauses add up to `timeout`.
/// Returns the latest job, whether the timeout expired while it was still
/// queued or running, and the sum of the requested pauses.
///
/// The last step is clipped to the timeout, and a zero timeout reads once. A
/// timeout cancels nothing and changes no job; `get` keeps its own recovery of
/// a running job whose lease is free. A nonzero timeout requires an interval
/// of at least one second. An error from `get` returns at once.
pub fn wait(
    state: &Path,
    id: &str,
    timeout: Duration,
    interval: Duration,
    pause: &mut dyn FnMut(Duration),
) -> Result<(Value, bool, Duration)> {
    if !timeout.is_zero() && interval < Duration::from_secs(1) {
        return Err(BridgeError::new(
            "job_wait_interval_invalid",
            "Wait interval must be at least one second when timeout is nonzero.",
            "Pass an interval of at least one second, or use a zero timeout for one read.",
        ));
    }
    let mut waited = Duration::ZERO;
    loop {
        let job = get(state, id)?;
        if Status::parse(&job["status"]).is_some_and(Status::terminal) {
            return Ok((job, false, waited));
        }
        if waited >= timeout {
            return Ok((job, true, waited));
        }
        let step = interval.min(timeout - waited);
        pause(step);
        waited += step;
    }
}

/// Run one queued job with the production execution application.
///
/// The task invocation runs under the job's own UUID, so its evidence is
/// located from the job ID even when this worker dies before any receipt.
pub fn run(state: &Path, id: &str) -> Result<()> {
    run_with_executor(state, id, |arguments| {
        let profile_store = ProfileStore::new(state);
        profile_store.initialize()?;
        let invocation = Uuid::parse_str(id).map_err(io)?;
        ExecutionService::new(profile_store).execute_with_invocation(arguments, invocation)
    })
}

/// The one durable lifecycle of a job: claim it, invoke `executor` at most
/// once, and record its outcome.
///
/// The worker lease and the durable running record precede the invocation.
/// Queued work is the only work invoked: a replayed, executed, failed,
/// interrupted or still owned job returns before the executor is called. A
/// returned result or error, or a panic, becomes the terminal record, and an
/// owner lost mid-call is recovered by [`get`] as interrupted, never re-run.
pub fn run_with_executor<F>(state: &Path, id: &str, executor: F) -> Result<()>
where
    F: FnOnce(&Map<String, Value>) -> Result<Value>,
{
    let path = job_path(state, id)?;
    let _worker_lock = lock(&path.with_extension("worker.lock"))?;
    let mut record = Record::read(&path, id)?;
    // Only queued work is dispatched. A replayed, already executed or already
    // recovered job returns here, before the delegation seam exists.
    if record.status() != Status::Queued {
        return Ok(());
    }
    record.apply(Event::Claimed {
        worker_pid: std::process::id(),
    })?;
    atomic(&path, record.value())?;
    let heartbeat = path.with_extension("heartbeat.json");
    let (stop, stopped) = std::sync::mpsc::channel();
    let beat = std::thread::spawn(move || {
        loop {
            let _ = atomic(&heartbeat, &json!({"worker_alive_at":now()}));
            if stopped.recv_timeout(Duration::from_secs(15)).is_ok() {
                break;
            }
        }
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let arguments = record.value()["arguments"]
            .as_object()
            .ok_or_else(|| io("Invalid arguments"))?;
        executor(arguments)
    }))
    .unwrap_or_else(|_| Err(io("Worker panic; execution was not retried")));
    let _ = stop.send(());
    let _ = beat.join();
    // Either outcome is durable: a returned result is stored as delivered, and a
    // failure keeps its structured usage while redacting human-readable text.
    record.apply(match result {
        Ok(Value::Object(delivered)) => Event::Completed(delivered),
        // The delegation seam returns an object. Anything else could not be read
        // back as a completed record, so it is recorded as a failure that keeps
        // what was returned instead of being written into an unreadable receipt.
        Ok(other) => {
            let mut error = io(format!("Worker returned a non-object result: {other}")).as_json();
            redact::error_value(&mut error);
            Event::Failed(error)
        }
        Err(error) => {
            let mut error = error.as_json();
            redact::error_value(&mut error);
            Event::Failed(error)
        }
    })?;
    atomic(&path, record.value())
}

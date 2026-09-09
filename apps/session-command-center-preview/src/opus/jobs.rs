//! Durable local jobs. A detached Rust worker owns execution; MCP connections
//! only submit and retrieve. A repeated key never starts the provider twice.
use super::{error::BridgeError, mcp::McpServer, profile::FailureCause};
use fs2::FileExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
/// Read one durable record, naming the exact local file when it cannot be read.
///
/// A corrupt record is reported with its path and left exactly as it is: it is
/// never deleted, repaired, adopted or retried here, and the caller that hit it
/// keeps refusing the work it was asked to admit.
fn read(path: &Path) -> Result<Value> {
    let bytes =
        fs::read(path).map_err(|cause| io(format!("{} is unreadable: {cause}", path.display())))?;
    serde_json::from_slice(&bytes)
        .map_err(|cause| io(format!("{} is not readable JSON: {cause}", path.display())))
}
fn lock(path: &Path) -> Result<File> {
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
    Ok(f)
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
pub(crate) fn submit_lock(state: &Path) -> Result<File> {
    lock(&directory(state)?.join("submit.lock"))
}

/// A durable job as the cache budget reads it.
///
/// This is a plain read. Unlike [`get`] it never rewrites a status, so the
/// read-only cache plan cannot turn a running job into an interrupted one, and
/// an incomplete job is never silently classified as terminal.
pub(crate) struct JobRecord {
    pub terminal: bool,
    /// The worktree this record itself registered, if it reached a terminal
    /// state that names one.
    pub worktree: Option<String>,
    /// The delegation this record itself registered, which the profile journal
    /// resolves to a worktree path and its source root.
    pub delegation: Option<String>,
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
        let is_job = path
            .file_stem()
            .and_then(|value| value.to_str())
            .is_some_and(|stem| Uuid::parse_str(stem).is_ok());
        if !is_job {
            continue;
        }
        let job = read(&path)?;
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
            terminal: TERMINAL_STATES.contains(&job["status"].as_str().unwrap_or_default()),
            worktree: string(&job["result"]["worktree"]["path"])
                .or_else(|| string(&job["error"]["details"]["retained_worktree"])),
            delegation: string(&job["result"]["delegation_id"])
                .or_else(|| string(&job["error"]["details"]["delegation_id"])),
            sources,
        });
    }
    Ok(jobs)
}
fn job_path(state: &Path, id: &str) -> Result<PathBuf> {
    Uuid::parse_str(id).map_err(io)?;
    Ok(directory(state)?.join(format!("{id}.json")))
}
fn public(mut job: Value) -> Value {
    job.as_object_mut().unwrap().remove("arguments");
    job
}

const FAILURE_STATES: [&str; 2] = ["failed", "interrupted"];
/// A job that no longer owns a worker. Anything else, including an unknown
/// status, counts as active.
const TERMINAL_STATES: [&str; 3] = ["completed", "failed", "interrupted"];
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
        if !FAILURE_STATES.contains(&job["status"].as_str().unwrap_or_default()) {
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
    if !FAILURE_STATES.contains(&status.as_str()) {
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
    let mut job = read(&path)?;
    if failure_digest(&job)? != digest {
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
        let mut record = normalized;
        let record_map = record.as_object_mut().expect("normalized review");
        record_map.insert("review_digest".into(), json!(review_digest));
        record_map.insert("reviewed_at".into(), json!(now()));
        record_map.insert(
            "supersedes".into(),
            existing
                .as_ref()
                .map(|value| value["review_digest"].clone())
                .unwrap_or(Value::Null),
        );
        // The superseded review is retained in full, so its attribution and
        // evidence survive both a refined investigation and a changed failure.
        record_map.insert("history".into(), Value::Array(review_history(existing)));
        job["review"] = record;
        atomic(&path, &job)?;
    }
    let stored = &job["review"];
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

pub fn start(state: &Path, key: &str, arguments: Value) -> Result<Value> {
    if key.is_empty() || key.len() > 200 || !arguments.is_object() {
        return Err(io("A request_key and delegation object are required"));
    }
    if serde_json::to_vec(&arguments).map_err(io)?.len() > 800_000 {
        return Err(io("Delegation exceeds byte budget"));
    }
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
    if index.exists() {
        let prior = read(&index)?;
        if prior["request_digest"] != digest {
            return Err(BridgeError::new(
                "request_key_conflict",
                "This key belongs to a different request.",
                "Retrieve the existing job or choose a key for genuinely new work.",
            ));
        }
        return get(
            state,
            prior["job_id"]
                .as_str()
                .ok_or_else(|| io("Invalid job index"))?,
        );
    }
    // Only genuinely new work reaches admission: the idempotent branch above
    // returned the existing job without cleanup, billing or a second dispatch.
    // A refused admission is a structured refusal that happens before the job
    // file, the key index and the worker exist, so the provider is never
    // initiated and no pretend completed job is created. The submission lock is
    // already held here, which is why the seam must not take it again.
    let admission = crate::storage::admit_new_job(state, &arguments)?.to_json();
    let id = Uuid::new_v4().to_string();
    let path = job_path(state, &id)?;
    let mut job = json!({"schema":1,"job_id":id,"request_digest":digest,"request_identity":request_identity,"status":"queued","created_at":now(),"cache_admission":admission,"arguments":arguments});
    atomic(&path, &job)?;
    atomic(&index, &json!({"job_id":id,"request_digest":digest}))?;
    let launch = Command::new(std::env::current_exe().map_err(io)?)
        .args(["opus", "job-run", "--state-dir"])
        .arg(state)
        .args(["--job-id", &id])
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
        Err(error) => {
            job["status"] = json!("failed");
            job["error"] = json!(error.to_string());
            atomic(&path, &job)?;
        }
    }
    Ok(public(job))
}

pub fn get(state: &Path, id: &str) -> Result<Value> {
    let path = job_path(state, id)?;
    let mut job = read(&path)?;
    if job["status"] == "running" {
        let lock_path = path.with_extension("worker.lock");
        if let Ok(_lock) = lock(&lock_path) {
            job = read(&path)?;
            if job["status"] == "running" {
                job["status"] = json!("interrupted");
                job["error"] = json!(
                    "Worker exited without a terminal receipt. Execution is not automatically repeated."
                );
                atomic(&path, &job)?;
            }
        }
    }
    Ok(public(job))
}

pub fn run(state: &Path, id: &str) -> Result<()> {
    let path = job_path(state, id)?;
    let _worker_lock = lock(&path.with_extension("worker.lock"))?;
    let mut job = read(&path)?;
    if job["status"] != "queued" {
        return Ok(());
    }
    job["status"] = json!("running");
    job["started_at"] = json!(now());
    job["worker_pid"] = json!(std::process::id());
    atomic(&path, &job)?;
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
        let mut server = McpServer::with_options(state.to_path_buf(), false, false, id);
        server.initialize()?;
        server.call_tool(
            "delegate_to_opus",
            job["arguments"]
                .as_object()
                .ok_or_else(|| io("Invalid arguments"))?,
        )
    }))
    .unwrap_or_else(|_| Err(io("Worker panic; execution was not retried")));
    let _ = stop.send(());
    let _ = beat.join();
    job["finished_at"] = json!(now());
    match result {
        Ok(value) => {
            job["status"] = json!("completed");
            job["result"] = value;
        }
        Err(error) => {
            job["status"] = json!("failed");
            job["error"] = error.as_json();
        }
    }
    atomic(&path, &job)
}

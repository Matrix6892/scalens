//! Deterministic E3 disconnect/reconnect fixture.
//!
//! The fixture exercises durable job identity without contacting Claude,
//! reading credentials, using the network, or charging a provider.  It keeps
//! the legacy JSON files so a fresh process can recover a queued or running
//! job after the client connection disappears.

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::error::BridgeError;

pub const FIXED_RESULT: &str = r#"{"status":"completed","value":"e3-fixture"}"#;
const SCHEMA: &str = "delegate-opus.e3-fixture-job.v1";

/// One durable transition in the fixture state machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureEvent {
    pub sequence: usize,
    #[serde(rename = "type")]
    pub event_type: FixtureEventType,
    pub connection_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixtureEventType {
    Queued,
    FakeSpawn,
    ClientDisconnected,
    FakeComplete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixtureJobStatus {
    Queued,
    Running,
    Completed,
}

/// Durable fixture job format retained for compatibility with the TypeScript
/// bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureJob {
    pub schema: String,
    pub job_id: String,
    pub request_key_digest: String,
    pub request_digest: String,
    pub status: FixtureJobStatus,
    pub spawn_count: usize,
    pub result_bytes: Option<String>,
    pub result_digest: Option<String>,
    pub result_job_id: Option<String>,
    pub result_request_digest: Option<String>,
    pub start_connection_id: String,
    pub events: Vec<FixtureEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestIndex {
    pub request_digest: String,
    pub job_id: String,
}

/// A local E3 fixture state store.
#[derive(Clone, Debug)]
pub struct E3FixtureStore {
    pub directory: PathBuf,
    pub connection_id: String,
    pub stop_after_record: bool,
    started_job_ids: BTreeSet<String>,
}

impl E3FixtureStore {
    pub fn new(
        state_dir: impl AsRef<Path>,
        connection_id: impl Into<String>,
        stop_after_record: bool,
    ) -> Self {
        Self {
            directory: state_dir.as_ref().join("e3-fixture"),
            connection_id: connection_id.into(),
            stop_after_record,
            started_job_ids: BTreeSet::new(),
        }
    }

    /// Create and secure the fixture state directory.
    pub fn initialize(&self) -> Result<(), BridgeError> {
        fs::create_dir_all(&self.directory).map_err(|cause| {
            io_error(
                "fixture_state_unavailable",
                format!("Cannot create E3 fixture state directory: {cause}"),
                "Make the local state directory writable and retry the fixture.",
            )
        })?;
        let metadata = fs::symlink_metadata(&self.directory).map_err(|cause| {
            io_error(
                "fixture_state_unavailable",
                format!("Cannot inspect E3 fixture state directory: {cause}"),
                "Inspect the local state directory and retry the fixture.",
            )
        })?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(invalid_state(
                "The E3 fixture state directory is not a real directory.",
            ));
        }
        fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700)).map_err(|cause| {
            io_error(
                "fixture_state_unavailable",
                format!("Cannot secure E3 fixture state directory: {cause}"),
                "Make the local state directory writable and retry the fixture.",
            )
        })
    }

    /// Start or idempotently retrieve one fixture job.
    pub fn start(&mut self, request_key: &str, case_label: &str) -> Result<Value, BridgeError> {
        validate_bounded_text(request_key, 200, "request_key")?;
        validate_bounded_text(case_label, 80, "case_label")?;
        self.initialize()?;
        let request_key_digest = sha256(request_key.as_bytes());
        // This is the exact compact JSON emitted by JSON.stringify({
        // case_label: ... }) in the legacy bridge.
        let request_digest =
            sha256(format!("{{\"case_label\":{}}}", json_string(case_label)).as_bytes());
        let index_file = self
            .directory
            .join(format!("request-{request_key_digest}.json"));
        if let Some(existing) = read_json(&index_file)? {
            let index = validate_index(&existing)?;
            return self.reconcile(index, &request_digest, &request_key_digest);
        }

        let job = FixtureJob {
            schema: SCHEMA.to_owned(),
            job_id: Uuid::new_v4().to_string(),
            request_key_digest: request_key_digest.clone(),
            request_digest: request_digest.clone(),
            status: FixtureJobStatus::Queued,
            spawn_count: 0,
            result_bytes: None,
            result_digest: None,
            result_job_id: None,
            result_request_digest: None,
            start_connection_id: self.connection_id.clone(),
            events: vec![FixtureEvent {
                sequence: 0,
                event_type: FixtureEventType::Queued,
                connection_id: self.connection_id.clone(),
            }],
        };
        let job_file = self.job_file(&job.job_id)?;
        write_new_json(&job_file, &job)?;
        let index = RequestIndex {
            request_digest,
            job_id: job.job_id.clone(),
        };
        match write_new_json(&index_file, &index) {
            Ok(()) => {}
            Err(error) if is_already_exists(&error) => {
                let _ = fs::remove_file(&job_file);
                let winner = read_json(&index_file)?.ok_or_else(|| {
                    invalid_state(
                        "The fixture request index disappeared during a concurrent start.",
                    )
                })?;
                return self.reconcile(
                    validate_index(&winner)?,
                    &index.request_digest,
                    &request_key_digest,
                );
            }
            Err(error) => {
                let _ = fs::remove_file(&job_file);
                return Err(error);
            }
        }

        self.started_job_ids.insert(job.job_id.clone());
        if self.stop_after_record {
            return Err(BridgeError::with_detail_values(
                "fixture_stopped_after_record",
                "The E3 fixture stopped after its durable queued record and before fake spawn.",
                "Retrieve the supplied job_id from a fresh fixture-gated connection.",
                [("job_id", json!(job.job_id))],
            ));
        }

        let mut running = job;
        running.status = FixtureJobStatus::Running;
        running.spawn_count = 1;
        running.events.push(FixtureEvent {
            sequence: 1,
            event_type: FixtureEventType::FakeSpawn,
            connection_id: self.connection_id.clone(),
        });
        atomic_write_json(&job_file, &running)?;
        Ok(self.output(&running, &self.connection_id))
    }

    /// Record the client-A disconnect for jobs this connection started.
    pub fn record_connection_closed(&mut self) -> Result<(), BridgeError> {
        self.initialize()?;
        let ids = self.started_job_ids.iter().cloned().collect::<Vec<_>>();
        for job_id in ids {
            let file = self.job_file(&job_id)?;
            let stored = read_json(&file)?;
            let Some(stored) = stored else { continue };
            let mut job = validate_job(&stored, &job_id)?;
            if !matches!(job.status, FixtureJobStatus::Running)
                || job.start_connection_id != self.connection_id
                || job
                    .events
                    .iter()
                    .any(|event| matches!(event.event_type, FixtureEventType::ClientDisconnected))
            {
                continue;
            }
            job.events.push(FixtureEvent {
                sequence: job.events.len(),
                event_type: FixtureEventType::ClientDisconnected,
                connection_id: self.connection_id.clone(),
            });
            atomic_write_json(&file, &job)?;
        }
        Ok(())
    }

    /// Complete a running job from a distinct fixture worker.
    pub fn complete(&self, job_id: &str) -> Result<Value, BridgeError> {
        self.initialize()?;
        let file = self.job_file(job_id)?;
        let stored = read_json(&file)?.ok_or_else(|| {
            BridgeError::new(
                "job_not_found",
                format!("Fixture job {job_id} does not exist."),
                "Use a job_id returned by the fixture-gated start_opus_job tool.",
            )
        })?;
        let mut job = validate_job(&stored, job_id)?;
        validate_worker_identity(&self.connection_id, &job.start_connection_id)?;
        if !matches!(job.status, FixtureJobStatus::Running)
            || job.spawn_count != 1
            || !job
                .events
                .iter()
                .any(|event| matches!(event.event_type, FixtureEventType::ClientDisconnected))
        {
            return Err(BridgeError::new(
                "fixture_completion_not_ready",
                format!("Fixture job {job_id} has not observed its starting client disconnect."),
                "Close client A before invoking the separate credential-free fixture worker.",
            ));
        }

        let claim_file = self.directory.join(format!("complete-{job_id}.lock"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&claim_file)
        {
            Ok(claim) => {
                claim.sync_all().map_err(|cause| {
                    io_error(
                        "fixture_state_unavailable",
                        format!("Cannot sync fixture completion claim: {cause}"),
                        "Inspect the local fixture state and retry later.",
                    )
                })?;
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::AlreadyExists => {
                let current = read_json(&file)?;
                if let Some(current) = current {
                    let current = validate_job(&current, job_id)?;
                    if matches!(current.status, FixtureJobStatus::Completed) {
                        return Ok(self.output(&current, &self.connection_id));
                    }
                }
                return Err(BridgeError::new(
                    "fixture_completion_in_progress",
                    format!("Fixture job {job_id} already has a completion claimant."),
                    "Retrieve the job later; never launch a second completion worker.",
                ));
            }
            Err(cause) => {
                return Err(io_error(
                    "fixture_state_unavailable",
                    format!("Cannot claim fixture completion: {cause}"),
                    "Inspect the local fixture state and retry later.",
                ));
            }
        }

        let claimed = read_json(&file)?
            .ok_or_else(|| invalid_state(format!("Claimed fixture job {job_id} disappeared.")))?;
        job = validate_job(&claimed, job_id)?;
        job.status = FixtureJobStatus::Completed;
        job.result_bytes = Some(FIXED_RESULT.to_owned());
        job.result_digest = Some(sha256(FIXED_RESULT.as_bytes()));
        job.result_job_id = Some(job.job_id.clone());
        job.result_request_digest = Some(job.request_digest.clone());
        job.events.push(FixtureEvent {
            sequence: job.events.len(),
            event_type: FixtureEventType::FakeComplete,
            connection_id: self.connection_id.clone(),
        });
        atomic_write_json(&file, &job)?;
        Ok(self.output(&job, &self.connection_id))
    }

    /// Read a job without causing any transition.
    pub fn get(&self, job_id: &str) -> Result<Value, BridgeError> {
        self.initialize()?;
        let file = self.job_file(job_id)?;
        let stored = read_json(&file)?.ok_or_else(|| {
            BridgeError::new(
                "job_not_found",
                format!("Fixture job {job_id} does not exist."),
                "Use the job_id returned by the fixture-gated start_opus_job tool.",
            )
        })?;
        let job = validate_job(&stored, job_id)?;
        Ok(self.output(&job, &self.connection_id))
    }

    fn reconcile(
        &self,
        index: RequestIndex,
        request_digest: &str,
        request_key_digest: &str,
    ) -> Result<Value, BridgeError> {
        if index.request_digest != request_digest {
            return Err(BridgeError::new(
                "request_key_conflict",
                "This fixture request_key is already bound to different content.",
                "Reuse the original case_label or choose a fresh request_key.",
            ));
        }
        let file = self.job_file(&index.job_id)?;
        let stored = read_json(&file)?.ok_or_else(|| {
            BridgeError::new(
                "job_identity_mismatch",
                "The fixture request index points to a missing job.",
                "Discard this fixture evidence and inspect the local state directory.",
            )
        })?;
        let job = validate_job(&stored, &index.job_id)?;
        if job.request_digest != index.request_digest
            || job.request_key_digest != request_key_digest
        {
            return Err(BridgeError::new(
                "job_identity_mismatch",
                "The fixture request index points to a job with different request identity.",
                "Discard this fixture evidence and inspect the local state directory.",
            ));
        }
        Ok(self.output(&job, &self.connection_id))
    }

    fn job_file(&self, job_id: &str) -> Result<PathBuf, BridgeError> {
        if !is_uuid(job_id) {
            return Err(BridgeError::new(
                "job_id_invalid",
                "The E3 fixture job ID must be a UUID.",
                "Use the job_id returned by start_opus_job.",
            ));
        }
        Ok(self.directory.join(format!("job-{job_id}.json")))
    }

    fn output(&self, job: &FixtureJob, retrieval_connection_id: &str) -> Value {
        json!({
            "fixture_only": true,
            "job_id": job.job_id,
            "request_digest": job.request_digest,
            "status": job.status,
            "spawn_count": job.spawn_count,
            "result_bytes": job.result_bytes,
            "result_digest": job.result_digest,
            "result_job_id": job.result_job_id,
            "result_request_digest": job.result_request_digest,
            "start_connection_id": job.start_connection_id,
            "retrieval_connection_id": retrieval_connection_id,
            "events": job.events,
            "network_used": false,
            "credentials_used": false,
            "provider_cost_usd": 0,
        })
    }
}

/// Complete one job from a fresh credential-free fixture worker identity.
pub fn complete_e3_fixture_job(
    state_dir: impl AsRef<Path>,
    job_id: &str,
    worker_id: &str,
) -> Result<Value, BridgeError> {
    E3FixtureStore::new(state_dir, worker_id, false).complete(job_id)
}

fn validate_index(value: &Value) -> Result<RequestIndex, BridgeError> {
    let index: RequestIndex = serde_json::from_value(value.clone())
        .map_err(|_| invalid_state("The fixture request index is not a valid object."))?;
    if !is_sha256(&index.request_digest) || !is_uuid(&index.job_id) {
        return Err(invalid_state(
            "The fixture request index has invalid identity fields.",
        ));
    }
    Ok(index)
}

fn validate_job(value: &Value, expected_job_id: &str) -> Result<FixtureJob, BridgeError> {
    let job: FixtureJob = serde_json::from_value(value.clone()).map_err(|_| {
        invalid_state(format!(
            "Fixture job {expected_job_id} is not a valid object."
        ))
    })?;
    if job.schema != SCHEMA
        || !is_uuid(&job.job_id)
        || job.job_id != expected_job_id
        || !is_sha256(&job.request_key_digest)
        || !is_sha256(&job.request_digest)
        || job.spawn_count > 1
        || job.start_connection_id.is_empty()
    {
        return Err(invalid_state(format!(
            "Fixture job {expected_job_id} has invalid identity or state fields."
        )));
    }
    let event_types = job
        .events
        .iter()
        .enumerate()
        .map(|(sequence, event)| {
            if event.sequence != sequence || event.connection_id.is_empty() {
                return Err(invalid_state(format!(
                    "Fixture job {expected_job_id} has an invalid event."
                )));
            }
            Ok(event.event_type.clone())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected = match job.status {
        FixtureJobStatus::Queued => vec![FixtureEventType::Queued],
        FixtureJobStatus::Completed => vec![
            FixtureEventType::Queued,
            FixtureEventType::FakeSpawn,
            FixtureEventType::ClientDisconnected,
            FixtureEventType::FakeComplete,
        ],
        FixtureJobStatus::Running => {
            if event_types
                .iter()
                .any(|event| matches!(event, FixtureEventType::ClientDisconnected))
            {
                vec![
                    FixtureEventType::Queued,
                    FixtureEventType::FakeSpawn,
                    FixtureEventType::ClientDisconnected,
                ]
            } else {
                vec![FixtureEventType::Queued, FixtureEventType::FakeSpawn]
            }
        }
    };
    if event_types != expected
        || job
            .events
            .iter()
            .filter(|event| !matches!(event.event_type, FixtureEventType::FakeComplete))
            .any(|event| event.connection_id != job.start_connection_id)
        || (matches!(job.status, FixtureJobStatus::Queued) && job.spawn_count != 0)
        || (!matches!(job.status, FixtureJobStatus::Queued) && job.spawn_count != 1)
    {
        return Err(invalid_state(format!(
            "Fixture job {expected_job_id} has an impossible transition sequence."
        )));
    }
    if matches!(job.status, FixtureJobStatus::Completed) {
        if job.result_bytes.as_deref() != Some(FIXED_RESULT)
            || job.result_digest.as_deref() != Some(sha256(FIXED_RESULT.as_bytes()).as_str())
            || job.result_job_id.as_deref() != Some(job.job_id.as_str())
            || job.result_request_digest.as_deref() != Some(job.request_digest.as_str())
        {
            return Err(BridgeError::new(
                "job_identity_mismatch",
                format!("Fixture job {expected_job_id} has inconsistent result identity."),
                "Discard this fixture evidence and inspect the local state file.",
            ));
        }
    } else if job.result_bytes.is_some()
        || job.result_digest.is_some()
        || job.result_job_id.is_some()
        || job.result_request_digest.is_some()
    {
        return Err(invalid_state(format!(
            "Incomplete fixture job {expected_job_id} contains a result."
        )));
    }
    Ok(job)
}

fn read_json(path: &Path) -> Result<Option<Value>, BridgeError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(cause) => {
            return Err(io_error(
                "fixture_state_unavailable",
                format!(
                    "Cannot inspect fixture state file {}: {cause}",
                    path.display()
                ),
                "Inspect the local fixture state and retry.",
            ));
        }
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(invalid_state(format!(
            "Fixture state path {} is not a regular file.",
            path.display()
        )));
    }
    let bytes = fs::read(path).map_err(|cause| {
        io_error(
            "fixture_state_unavailable",
            format!("Cannot read fixture state file {}: {cause}", path.display()),
            "Inspect the local fixture state and retry.",
        )
    })?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|cause| invalid_state(format!("Fixture state JSON is invalid: {cause}")))
}

fn write_new_json<T: Serialize>(path: &Path, value: &T) -> Result<(), BridgeError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|cause| io_error_for_write(path, cause))?;
    serde_json::to_writer(&mut file, value).map_err(|cause| {
        io_error(
            "fixture_state_unavailable",
            format!(
                "Cannot write fixture state file {}: {cause}",
                path.display()
            ),
            "Inspect the local fixture state and retry.",
        )
    })?;
    file.write_all(b"\n")
        .map_err(|cause| io_error_for_write(path, cause))?;
    file.sync_all()
        .map_err(|cause| io_error_for_write(path, cause))
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), BridgeError> {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "fixture-state".to_owned());
    let tmp = path.with_file_name(format!("{name}.{}.tmp", Uuid::new_v4()));
    let result = write_new_json(&tmp, value).and_then(|()| {
        fs::rename(&tmp, path).map_err(|cause| io_error_for_write(path, cause))?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|cause| io_error_for_write(path, cause))
    });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn validate_worker_identity(worker_id: &str, start_connection_id: &str) -> Result<(), BridgeError> {
    if worker_id.trim().is_empty()
        || worker_id.len() > 200
        || worker_id.chars().any(|character| character.is_control())
        || worker_id == start_connection_id
    {
        return Err(BridgeError::new(
            "fixture_worker_identity_invalid",
            "Fixture completion requires a distinct non-empty worker identity.",
            "Use a bounded fixture-worker identity different from client A's connection ID.",
        ));
    }
    Ok(())
}

fn validate_bounded_text(value: &str, max: usize, field: &str) -> Result<(), BridgeError> {
    if value.is_empty()
        || value.len() > max
        || value.chars().any(|character| character.is_control())
    {
        return Err(BridgeError::new(
            "fixture_request_invalid",
            format!("Fixture {field} must be non-empty, bounded, and free of control characters."),
            format!("Provide a valid {field} and retry the fixture."),
        ));
    }
    Ok(())
}

fn invalid_state(message: impl Into<String>) -> BridgeError {
    BridgeError::new(
        "fixture_state_invalid",
        message,
        "Discard this fixture evidence and inspect the local state directory.",
    )
}

fn io_error(
    code: impl Into<String>,
    message: impl Into<String>,
    next: impl Into<String>,
) -> BridgeError {
    BridgeError::new(code, message, next)
}

fn io_error_for_write(path: &Path, cause: std::io::Error) -> BridgeError {
    if cause.kind() == std::io::ErrorKind::AlreadyExists {
        BridgeError::new(
            "fixture_state_exists",
            format!("Fixture state path already exists: {}", path.display()),
            "Retry the idempotent operation or inspect the existing fixture state.",
        )
    } else {
        io_error(
            "fixture_state_unavailable",
            format!(
                "Cannot write fixture state file {}: {cause}",
                path.display()
            ),
            "Inspect the local fixture state and retry.",
        )
    }
}

fn is_already_exists(error: &BridgeError) -> bool {
    error.code == "fixture_state_exists"
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if value.len() != 36
        || ![8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        || !matches!(bytes[14], b'1'..=b'8')
        || !matches!(bytes[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
    {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| {
        [8, 13, 18, 23].contains(&index)
            || byte.is_ascii_digit()
            || matches!(byte, b'a'..=b'f' | b'A'..=b'F')
    })
}

fn sha256(value: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(value);
    hex::encode(hash.finalize())
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).expect("JSON string serialization cannot fail")
}

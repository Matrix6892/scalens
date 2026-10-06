//! Task invocation evidence: `scalens.invocation-evidence.v1`.
//!
//! Every task invocation of the application owns one private directory,
//! `<state>/invocations/<uuid>/`. A durable job invokes under its own job UUID,
//! so its evidence is located from the job ID after any controller loss, and a
//! synchronous call gets a fresh UUID. No delegation argument chooses either.
//!
//! Before anything is launched the directory holds the two empty raw output
//! files and the invocation intent, all synced. The native task runner appends
//! each retained stdout/stderr chunk and syncs it before the stream parser can
//! read or reject it. The observed outcome is published once, after the call
//! returned. An intent without an outcome is `unknown`: it never proves that no
//! process ran, and reading evidence never launches or repeats anything.
//!
//! Existing content is never replaced. An occupied identity, a symlink or a
//! special file is refused exactly as it stands.

use std::ffi::CString;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::error::BridgeError;

pub const CONTRACT: &str = "scalens.invocation-evidence.v1";
const SCHEMA_VERSION: u64 = 1;
const ROOT: &str = "invocations";
const INTENT: &str = "intent.json";
const STDOUT: &str = "stdout.raw";
const STDERR: &str = "stderr.raw";
const OUTCOME: &str = "outcome.json";

/// A process launch observation, never proof of model delivery or permission
/// to retry. Missing historical outcome fields remain unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchObservation {
    Launched,
    LaunchFailed,
    NotLaunched,
    NotObserved,
    #[default]
    Unknown,
}

impl LaunchObservation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Launched => "launched",
            Self::LaunchFailed => "launch_failed",
            Self::NotLaunched => "not_launched",
            Self::NotObserved => "not_observed",
            Self::Unknown => "unknown",
        }
    }
}

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the native runner observed about its task process.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProcessObservation {
    /// `launched` or `launch_failed`.
    pub(crate) launch: &'static str,
    pub(crate) exit_code: Option<i32>,
    pub(crate) signal: Option<i32>,
    pub(crate) killed_by_controller: bool,
    /// The aggregate output bound cut a chunk; its prefix was retained.
    pub(crate) truncated: bool,
    /// Failures observed after the first one, which the caller receives.
    pub(crate) secondary_failures: Vec<String>,
}

/// The raw output files of one invocation, shared with its runner's readers.
pub(crate) struct Capture {
    stdout: Mutex<File>,
    stderr: Mutex<File>,
    closed: AtomicBool,
    native: AtomicBool,
    observation: Mutex<Option<ProcessObservation>>,
}

impl Capture {
    /// Append one retained chunk and sync it, before its lines reach the
    /// stream parser.
    pub(crate) fn persist(&self, stdout: bool, bytes: &[u8]) -> Result<(), BridgeError> {
        let mut file = locked(if stdout { &self.stdout } else { &self.stderr });
        if self.closed.load(Ordering::SeqCst) {
            return Err(write_failed(
                "task output arrived after its capture was closed",
            ));
        }
        file.write_all(bytes)
            .and_then(|()| file.sync_data())
            .map_err(|cause| write_failed(format!("cannot persist task output: {cause}")))
    }

    /// Stop accepting output. The runner closes its capture once the readers
    /// finished or their bounded drain expired, so a reader left behind by an
    /// escaped descendant can never append after the outcome.
    pub(crate) fn close(&self) {
        let _stdout = locked(&self.stdout);
        let _stderr = locked(&self.stderr);
        self.closed.store(true, Ordering::SeqCst);
    }

    /// The native route owns this capture: a call that returns without a
    /// launch observation launched nothing.
    pub(crate) fn mark_native(&self) {
        self.native.store(true, Ordering::SeqCst);
    }

    pub(crate) fn observe(&self, observation: ProcessObservation) {
        *locked(&self.observation) = Some(observation);
    }

    fn retained(&self) -> std::io::Result<(u64, u64)> {
        Ok((
            locked(&self.stdout).metadata()?.len(),
            locked(&self.stderr).metadata()?.len(),
        ))
    }
}

/// The private evidence of one task invocation.
pub struct TaskEvidence {
    invocation_id: String,
    directory: PathBuf,
    capture: Arc<Capture>,
    recorded: AtomicBool,
    launch_observation: Mutex<LaunchObservation>,
}

impl std::fmt::Debug for TaskEvidence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TaskEvidence")
            .field("invocation_id", &self.invocation_id)
            .field("directory", &self.directory)
            .finish_non_exhaustive()
    }
}

impl TaskEvidence {
    /// Create the evidence of one invocation before anything is launched.
    ///
    /// The raw output files, the intent and both directory entries are synced
    /// before this returns. `intent` carries the invocation's binding; its
    /// contract, identity and creation time are set here. Any existing entry at
    /// this identity is refused unchanged, and a refusal launches nothing.
    pub fn create(
        state_dir: &Path,
        invocation_id: Uuid,
        intent: Map<String, Value>,
    ) -> Result<Self, BridgeError> {
        let id = invocation_id.to_string();
        let root = state_dir.join(ROOT);
        fs::create_dir_all(&root).map_err(|cause| unavailable(&root, cause))?;
        let kind = fs::symlink_metadata(&root).map_err(|cause| unavailable(&root, cause))?;
        if !kind.file_type().is_dir() {
            return Err(unavailable(&root, "not a plain directory"));
        }
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700))
            .map_err(|cause| unavailable(&root, cause))?;
        let directory = root.join(&id);
        // mkdir never follows, reuses or replaces an existing entry.
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .map_err(|cause| unavailable(&directory, cause))?;
        let raw = |name: &str| {
            let path = directory.join(name);
            OpenOptions::new()
                .append(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&path)
                .and_then(|file| file.sync_all().map(|()| file))
                .map_err(|cause| unavailable(&path, cause))
        };
        let stdout = raw(STDOUT)?;
        let stderr = raw(STDERR)?;
        let mut intent = intent;
        intent.insert("schema_version".into(), json!(SCHEMA_VERSION));
        intent.insert("contract".into(), json!(CONTRACT));
        intent.insert("invocation_id".into(), json!(id));
        intent.insert("created_at".into(), json!(chrono::Utc::now().to_rfc3339()));
        write_new(&directory, INTENT, &Value::Object(intent))
            .and_then(|()| sync_directory(&root))
            .map_err(|cause| unavailable(&directory, cause))?;
        Ok(Self {
            invocation_id: id,
            directory,
            capture: Arc::new(Capture {
                stdout: Mutex::new(stdout),
                stderr: Mutex::new(stderr),
                closed: AtomicBool::new(false),
                native: AtomicBool::new(false),
                observation: Mutex::new(None),
            }),
            recorded: AtomicBool::new(false),
            launch_observation: Mutex::new(LaunchObservation::Unknown),
        })
    }

    pub fn invocation_id(&self) -> &str {
        &self.invocation_id
    }

    pub(crate) fn capture(&self) -> Arc<Capture> {
        Arc::clone(&self.capture)
    }

    /// Publish the observed outcome once, after the call returned.
    ///
    /// `failure` is the call's own first failure, or none for a parsed
    /// delivery. The outcome and its directory entry are synced. A failed
    /// publication leaves the invocation `unknown` and is reported as
    /// `invocation_evidence_write_failed`; it never replaces `failure`.
    pub fn publish_outcome(&self, failure: Option<&BridgeError>) -> Result<(), BridgeError> {
        if self.recorded.load(Ordering::SeqCst) {
            return Err(write_failed(
                "the outcome of this invocation is already published",
            ));
        }
        let observation = locked(&self.capture.observation).clone();
        let (stdout, stderr) = self
            .capture
            .retained()
            .map_err(|cause| write_failed(format!("cannot measure retained output: {cause}")))?;
        let process = match &observation {
            Some(observed) => json!({
                "launch": observed.launch,
                "exit_code": observed.exit_code,
                "signal": observed.signal,
                "killed_by_controller": observed.killed_by_controller,
            }),
            // Only the native route launches a task process. When it returns
            // without a launch observation, nothing was launched; another
            // adapter's process, if any, was never observed here.
            None => json!({
                "launch": if self.capture.native.load(Ordering::SeqCst) {
                    "not_launched"
                } else {
                    "not_observed"
                },
                "exit_code": null,
                "signal": null,
                "killed_by_controller": null,
            }),
        };
        let outcome = json!({
            "schema_version": SCHEMA_VERSION,
            "contract": CONTRACT,
            "invocation_id": self.invocation_id,
            "recorded_at": chrono::Utc::now().to_rfc3339(),
            "process": process,
            "parsed_delivery": failure.is_none(),
            "first_failure": failure.map(|error| json!({
                "code": error.code,
                "message": error.message,
                "next_action": error.next_action,
            })),
            "secondary_failures": observation
                .as_ref()
                .map(|observed| observed.secondary_failures.clone())
                .unwrap_or_default(),
            "retained_bytes": {"stdout": stdout, "stderr": stderr},
            "truncated": observation.as_ref().map(|observed| observed.truncated),
        });
        let launch =
            validated_launch(&self.directory.join(OUTCOME), &outcome, &self.invocation_id)?;
        write_new(&self.directory, OUTCOME, &outcome)
            .map_err(|cause| write_failed(format!("cannot publish the outcome: {cause}")))?;
        *locked(&self.launch_observation) = launch;
        self.recorded.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// The handle a result, a structured failure and a job retrieval carry.
    ///
    /// It has the same shape [`inspect`] reads back from disk.
    pub fn handle(&self) -> Value {
        let recorded = self.recorded.load(Ordering::SeqCst);
        let truncated = recorded
            .then(|| {
                locked(&self.capture.observation)
                    .as_ref()
                    .map(|observed| observed.truncated)
            })
            .flatten();
        view(
            &self.directory,
            &self.invocation_id,
            if recorded { "recorded" } else { "unknown" },
            self.capture.retained().ok(),
            truncated,
            if recorded {
                *locked(&self.launch_observation)
            } else {
                LaunchObservation::Unknown
            },
        )
    }
}

/// Read the evidence an invocation or job identity locates, changing nothing.
///
/// `absent_intent`: no intent was recorded, so nothing was launched under it.
/// `unknown`: the intent exists and no outcome was published, which never
/// proves that no process ran. `recorded`: the outcome was published. Anything
/// else at this identity is refused as it stands.
pub fn inspect(state_dir: &Path, invocation_id: &str) -> Result<Value, BridgeError> {
    let root = state_dir.join(ROOT);
    if Uuid::parse_str(invocation_id).is_err() {
        return Err(invalid(&root, "cannot hold a non-UUID invocation identity"));
    }
    let directory = root.join(invocation_id);
    let absent = || {
        view(
            &directory,
            invocation_id,
            "absent_intent",
            None,
            None,
            LaunchObservation::Unknown,
        )
    };
    for path in [&root, &directory] {
        match entry(path)? {
            None => return Ok(absent()),
            Some(kind) if !kind.is_dir() => {
                return Err(invalid(path, "is not a plain directory"));
            }
            Some(_) => {}
        }
    }
    let Some(intent) = read_json(&directory.join(INTENT))? else {
        return Ok(absent());
    };
    check_identity(&directory.join(INTENT), &intent, invocation_id)?;
    let retained = |name: &str| -> Result<u64, BridgeError> {
        let path = directory.join(name);
        regular_length(&path)?.ok_or_else(|| invalid(&path, "is missing beside its intent"))
    };
    let retained = Some((retained(STDOUT)?, retained(STDERR)?));
    match read_json(&directory.join(OUTCOME))? {
        None => Ok(view(
            &directory,
            invocation_id,
            "unknown",
            retained,
            None,
            LaunchObservation::Unknown,
        )),
        Some(outcome) => {
            let launch = validated_launch(&directory.join(OUTCOME), &outcome, invocation_id)?;
            Ok(view(
                &directory,
                invocation_id,
                "recorded",
                retained,
                outcome["truncated"].as_bool(),
                launch,
            ))
        }
    }
}

fn view(
    directory: &Path,
    invocation_id: &str,
    capture_state: &str,
    retained: Option<(u64, u64)>,
    truncated: Option<bool>,
    launch_observation: LaunchObservation,
) -> Value {
    let path = |name: &str| directory.join(name).to_string_lossy().into_owned();
    json!({
        "schema_version": SCHEMA_VERSION,
        "contract": CONTRACT,
        "invocation_id": invocation_id,
        "directory": directory.to_string_lossy(),
        "intent": path(INTENT),
        "stdout": path(STDOUT),
        "stderr": path(STDERR),
        "outcome": path(OUTCOME),
        "capture_state": capture_state,
        "launch_observation": launch_observation,
        "retained_bytes": retained.map(|(stdout, stderr)| json!({"stdout": stdout, "stderr": stderr})),
        "truncated": truncated,
    })
}

/// Both freshly generated and reopened outcomes have the same identity and
/// closed launch contract. Absent old fields are unknown; malformed fields
/// refuse rather than becoming an admission fact.
fn validated_launch(
    path: &Path,
    outcome: &Value,
    invocation_id: &str,
) -> Result<LaunchObservation, BridgeError> {
    check_identity(path, outcome, invocation_id)?;
    let Some(process) = outcome.get("process") else {
        return Ok(LaunchObservation::Unknown);
    };
    let process = process
        .as_object()
        .ok_or_else(|| invalid(path, "has a malformed process observation"))?;
    match process.get("launch") {
        None => Ok(LaunchObservation::Unknown),
        Some(Value::String(value)) => match value.as_str() {
            "launched" => Ok(LaunchObservation::Launched),
            "launch_failed" => Ok(LaunchObservation::LaunchFailed),
            "not_launched" => Ok(LaunchObservation::NotLaunched),
            "not_observed" => Ok(LaunchObservation::NotObserved),
            _ => Err(invalid(path, "has an unknown process launch observation")),
        },
        Some(_) => Err(invalid(path, "has a malformed process launch observation")),
    }
}

/// Write a new file under `directory` without ever replacing one: a synced
/// temporary is linked to `name`, which fails if `name` exists, and the
/// directory entry is synced. A crash leaves the file absent, never partial.
pub(crate) fn write_new(directory: &Path, name: &str, value: &Value) -> std::io::Result<()> {
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(directory)?;
    write_new_at(&directory, name, value)
}

/// Same publisher pinned to an open directory. macOS /dev/fd directory
/// handles do not support descendant paths; native *at calls do.
pub(crate) fn write_new_at(directory: &File, name: &str, value: &Value) -> std::io::Result<()> {
    let temporary =
        CString::new(format!(".{name}.{}.tmp", Uuid::new_v4())).map_err(std::io::Error::other)?;
    let destination = CString::new(name).map_err(std::io::Error::other)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    let descriptor = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            temporary.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    };
    let written = if descriptor < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        let mut file = unsafe { File::from_raw_fd(descriptor) };
        (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            if unsafe {
                libc::linkat(
                    directory.as_raw_fd(),
                    temporary.as_ptr(),
                    directory.as_raw_fd(),
                    destination.as_ptr(),
                    0,
                )
            } < 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })()
    };
    if descriptor >= 0 {
        unsafe {
            libc::unlinkat(directory.as_raw_fd(), temporary.as_ptr(), 0);
        }
    }
    written?;
    directory.sync_all()
}

fn sync_directory(directory: &Path) -> std::io::Result<()> {
    File::open(directory)?.sync_all()
}

fn entry(path: &Path) -> Result<Option<fs::FileType>, BridgeError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata.file_type())),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(cause) => Err(invalid(path, &format!("is unreadable: {cause}"))),
    }
}

fn regular_length(path: &Path) -> Result<Option<u64>, BridgeError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(Some(metadata.len())),
        Ok(_) => Err(invalid(path, "is not a regular file")),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(cause) => Err(invalid(path, &format!("is unreadable: {cause}"))),
    }
}

fn read_json(path: &Path) -> Result<Option<Value>, BridgeError> {
    if regular_length(path)?.is_none() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .and_then(|mut file| file.read_to_end(&mut bytes))
        .map_err(|cause| invalid(path, &format!("is unreadable: {cause}")))?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| invalid(path, "is not readable JSON"))
}

fn check_identity(path: &Path, value: &Value, invocation_id: &str) -> Result<(), BridgeError> {
    if value.get("schema_version") == Some(&json!(SCHEMA_VERSION))
        && value.get("contract") == Some(&json!(CONTRACT))
        && value.get("invocation_id") == Some(&json!(invocation_id))
    {
        return Ok(());
    }
    Err(invalid(
        path,
        &format!("does not record {CONTRACT} evidence of invocation {invocation_id}"),
    ))
}

pub(crate) fn unavailable(path: &Path, cause: impl Display) -> BridgeError {
    BridgeError::with_detail_values(
        "invocation_evidence_unavailable",
        format!(
            "Task invocation evidence cannot be created at {}: {cause}",
            path.display()
        ),
        "Nothing was launched. Inspect this exact path: the bridge never replaces existing evidence. Make the bridge state directory writable before a new delegation.",
        [("evidence", json!(path.to_string_lossy()))],
    )
}

fn invalid(path: &Path, problem: &str) -> BridgeError {
    BridgeError::with_detail_values(
        "invocation_evidence_invalid",
        format!("{} {problem}.", path.display()),
        "Inspect this exact evidence. The bridge never repairs, replaces or retries it, and reading it never launches work.",
        [("evidence", json!(path.to_string_lossy()))],
    )
}

pub(crate) fn write_failed(message: impl Into<String>) -> BridgeError {
    BridgeError::new(
        "invocation_evidence_write_failed",
        message,
        "The task evidence is incomplete. Its earlier output and first failure are kept; never repeat the task automatically.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_launch_is_validated_and_frozen_for_both_handles() {
        for (native, launch, expected) in [
            (false, None, "not_observed"),
            (true, None, "not_launched"),
            (true, Some("launch_failed"), "launch_failed"),
            (true, Some("launched"), "launched"),
        ] {
            let state = tempfile::tempdir().unwrap();
            let id = Uuid::new_v4();
            let invocation = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
            if native {
                invocation.capture.mark_native();
            }
            if let Some(launch) = launch {
                invocation.capture.observe(ProcessObservation {
                    launch,
                    ..ProcessObservation::default()
                });
            }
            let failure = BridgeError::new(
                "claude_result_unreadable",
                "Parser failed",
                "Inspect evidence",
            );
            invocation.publish_outcome(Some(&failure)).unwrap();
            let handle = invocation.handle();
            assert_eq!(handle["launch_observation"], expected);
            assert_eq!(inspect(state.path(), &id.to_string()).unwrap(), handle);
            // An observer left behind cannot rewrite the immutable diagnosis.
            invocation.capture.observe(ProcessObservation {
                launch: "launch_failed",
                ..ProcessObservation::default()
            });
            assert_eq!(
                invocation.handle()["launch_observation"],
                handle["launch_observation"]
            );
        }
    }

    #[test]
    fn malformed_generated_launch_refuses_before_publication() {
        let state = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4();
        let invocation = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
        invocation.capture.observe(ProcessObservation {
            launch: "unknown",
            ..ProcessObservation::default()
        });
        let error = invocation.publish_outcome(None).unwrap_err();
        assert_eq!(error.code, "invocation_evidence_invalid");
        assert!(!invocation.directory.join(OUTCOME).exists());
        assert_eq!(invocation.handle()["launch_observation"], "unknown");
        assert_eq!(invocation.handle()["capture_state"], "unknown");
    }
}

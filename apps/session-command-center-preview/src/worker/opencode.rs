//! Launch OpenCode once, then recover the already-durable assistant result.
//!
//! A route pins either one exact `model` (`provider/model`) or a registry
//! `family`.  A family is resolved before the launch from `opencode models`:
//! the registry latest is used only while that catalog lists it, and anything
//! else refuses with the listed candidates, so nothing runs on a guess.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value, json};
use thiserror::Error;

use super::process;
use super::{sha256, sha256_file, write_json_new};
use crate::models;

pub const RUNNER_VERSION: &str = "orch-opencode-durable-rust-v1";
const MAX_DB_BYTES: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum OpenCodeError {
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Failed(String),
    /// A family route whose latest the OpenCode catalog does not offer.
    /// Nothing was launched.
    #[error("{0}")]
    ModelUnresolved(models::ModelError),
}

impl OpenCodeError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Busy(_) => 2,
            Self::Failed(_) | Self::ModelUnresolved(_) => 1,
        }
    }
}

fn error(message: impl Into<String>) -> OpenCodeError {
    OpenCodeError::Failed(message.into())
}

#[derive(Clone, Debug)]
pub struct RecoveryRequest {
    pub opencode_binary: PathBuf,
    pub database: PathBuf,
    pub session_id: String,
    pub prompt: String,
    pub receipt: PathBuf,
    pub failure_receipt: Option<PathBuf>,
    pub timeout: Duration,
    pub route: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DatabaseEvidence {
    device: u64,
    inode: u64,
    sha256: String,
    sha256_wal: Option<String>,
    sha256_journal: Option<String>,
    shm_exists: bool,
}

pub fn recover(request: &RecoveryRequest) -> Result<Value, OpenCodeError> {
    require_executable(&request.opencode_binary)?;
    let database = regular_file(&request.database, "database")?;
    if request.timeout.is_zero() {
        return Err(error("timeout must be positive"));
    }
    ensure_fresh_receipt(&request.receipt)?;
    if let Some(failure) = &request.failure_receipt {
        if absolute_candidate(failure)? == absolute_candidate(&request.receipt)? {
            return Err(error("success and failure receipt paths must differ"));
        }
        ensure_fresh_receipt(failure)?;
    }
    let (route, model_resolution) = resolve_route(request)?;
    let command = build_command(
        &request.opencode_binary,
        &request.session_id,
        &request.prompt,
        &route,
    )?;
    let baseline_connection = read_only_connection(&database).map_err(map_baseline_error)?;
    let baseline = assistant_messages(&baseline_connection, &request.session_id)
        .map_err(map_baseline_error)?;
    drop(baseline_connection);
    let known_ids = baseline
        .iter()
        .map(|(id, _)| id.clone())
        .collect::<BTreeSet<_>>();
    let identity_before = file_identity(&database)?;

    let launched = process::run(
        &request.opencode_binary,
        &command[1..],
        &[],
        request.timeout,
        &[],
    )
    .map_err(|cause| error(cause.to_string()))?;
    let launch = json!({
        "count": 1,
        "argv_sha256": sha256(&serde_json::to_vec(&command).map_err(|cause| error(cause.to_string()))?),
        "timeout_s": request.timeout.as_secs(),
        "outcome": if launched.timed_out { "timeout_terminated" } else { "exited" },
        "return_code": launched.return_code,
        "stdout_sha256": sha256(&launched.stdout),
        "stderr_sha256": sha256(&launched.stderr),
    });
    if file_identity(&database)? != identity_before {
        return Err(error("database file was replaced during the client run"));
    }

    let connection = read_only_connection(&database).map_err(|cause| error(cause.to_string()))?;
    let before = database_evidence(&database)?;
    let candidates = assistant_messages(&connection, &request.session_id)
        .map_err(|cause| error(cause.to_string()))?;
    let new = candidates
        .into_iter()
        .filter(|(id, _)| !known_ids.contains(id))
        .collect::<Vec<_>>();
    if new.is_empty() {
        return Err(error("expected at least one new assistant message"));
    }
    for (message_id, step) in new.iter().take(new.len() - 1) {
        if step["finish"] != "tool-calls" {
            return Err(error(format!(
                "new message {message_id} has non-tool terminal state"
            )));
        }
        require_completed_at(step, message_id)?;
    }
    let (message_id, payload) = new.last().expect("nonempty");
    let completed_at = require_completed_at(payload, message_id)?;
    let provider_id = nonblank_string(payload, "providerID", message_id)?;
    let model_id = nonblank_string(payload, "modelID", message_id)?;
    let variant = match payload.get("variant") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => {
            return Err(error(format!(
                "new message {message_id} has non-string variant"
            )));
        }
    };
    let pinned = route.iter().cloned().collect::<BTreeMap<_, _>>();
    if let Some(model) = pinned.get("model")
        && model != &format!("{provider_id}/{model_id}")
    {
        return Err(error(format!(
            "new message {message_id} identity does not match pinned model"
        )));
    }
    if let Some(expected) = pinned.get("variant")
        && variant.as_deref() != Some(expected)
    {
        return Err(error(format!(
            "new message {message_id} variant does not match pinned variant"
        )));
    }
    let tokens = normalized_tokens(payload.get("tokens"));
    let finish = payload.get("finish").and_then(Value::as_str);
    if finish == Some("length") {
        let partial = part_text(&connection, &request.session_id, message_id)
            .map_err(|cause| error(cause.to_string()))?;
        let after = database_evidence(&database)?;
        if after != before {
            return Err(error("database changed during the recovery window"));
        }
        let rejection = rejection_receipt(
            "incomplete_output",
            request,
            &launch,
            &before,
            json!({
                "message_id": message_id,
                "finish": "length",
                "completed_at": completed_at,
                "provider_id": provider_id,
                "model_id": model_id,
                "variant": variant,
                "tokens": tokens,
                "partial_text_bytes": partial.len(),
                "partial_text_sha256": sha256(partial.as_bytes()),
                "database_evidence_before": before,
                "database_evidence_after": after,
            }),
        );
        write_failure(request, &rejection)?;
        return Err(error(format!(
            "new message {message_id} has finish 'length', rejected as incomplete_output"
        )));
    }
    if finish != Some("stop") {
        return Err(error(format!(
            "new message {message_id} has unexpected finish state"
        )));
    }
    let result_text = part_text(&connection, &request.session_id, message_id)
        .map_err(|cause| error(cause.to_string()))?;
    if result_text.trim().is_empty() {
        let after = database_evidence(&database)?;
        if after != before {
            return Err(error("database changed during the recovery window"));
        }
        let rejection = rejection_receipt(
            "zero_delivery",
            request,
            &launch,
            &before,
            json!({
                "message_id": message_id,
                "finish": "stop",
                "completed_at": completed_at,
                "provider_id": provider_id,
                "model_id": model_id,
                "variant": variant,
                "tokens": tokens,
                "text_bytes": result_text.len(),
                "text_sha256": sha256(result_text.as_bytes()),
                "database_evidence_before": before,
                "database_evidence_after": after,
            }),
        );
        write_failure(request, &rejection)?;
        return Err(error(format!(
            "new message {message_id} has empty text, rejected as zero_delivery"
        )));
    }
    let cost = payload
        .get("cost")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .and_then(Number::from_f64)
        .map(Value::Number)
        .unwrap_or(Value::Null);
    let after = database_evidence(&database)?;
    if after != before {
        return Err(error("database changed during the recovery window"));
    }
    drop(connection);

    let receipt = json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "recovered",
        "session_id": request.session_id,
        "model_resolution": model_resolution,
        "launch": launch,
        "database": {"device": before.device, "inode": before.inode},
        "recovery": {
            "outcome": "recovered",
            "message_id": message_id,
            "finish": "stop",
            "completed_at": completed_at,
            "provider_id": provider_id,
            "model_id": model_id,
            "variant": variant,
            "tokens": tokens,
            "cost": cost,
            "pre_existing_assistant_messages": baseline.len(),
            "database_evidence_before": before,
            "database_evidence_after": after,
        },
        "text": result_text,
    });
    write_json_new(&request.receipt, &receipt).map_err(error)?;
    Ok(receipt)
}

/// The `opencode models` listing of a pinned OpenCode CLI, for a read-only
/// status report.  The executable must hash to the commit of an
/// `opencode-cli` Harness in `manifest` before it is run, so unqualified bytes
/// are never executed; `Err` names why no listing was read.
pub fn pinned_catalog(manifest: &Value, binary: &Path) -> Result<String, String> {
    let executable = binary
        .canonicalize()
        .map_err(|cause| format!("{} does not resolve: {cause}", binary.display()))?;
    let digest = sha256_file(&executable)?;
    let commit = format!("sha256:{digest}");
    let pinned = manifest["harnesses"]
        .as_object()
        .into_iter()
        .flatten()
        .any(|(_, harness)| {
            harness["harness"] == "opencode-cli" && harness["commit"].as_str() == Some(&commit)
        });
    if !pinned {
        return Err(format!(
            "{} is {commit}, which no opencode-cli Harness pins",
            executable.display()
        ));
    }
    let listed = process::run(
        &executable,
        &["models".into()],
        &[],
        Duration::from_secs(60),
        &[],
    )
    .map_err(|cause| cause.to_string())?;
    if listed.timed_out || listed.return_code != 0 {
        return Err(format!("opencode models exited {}", listed.return_code));
    }
    String::from_utf8(listed.stdout)
        .map_err(|cause| format!("opencode models is not UTF-8: {cause}"))
}

/// The route to launch, with a `family` pair replaced by the exact
/// `provider/model` the OpenCode catalog offers, and the resolution evidence.
///
/// An exact `model` pair is launched as given, unless the registry retired it.
/// Error modes: both `family` and `model`, an unknown or non-OpenCode family,
/// an unreadable catalog, or a registry latest the catalog does not list.
fn resolve_route(
    request: &RecoveryRequest,
) -> Result<(Vec<(String, String)>, Value), OpenCodeError> {
    let registry = models::registry();
    let family = request.route.iter().find(|(name, _)| name == "family");
    if let Some((_, model)) = request.route.iter().find(|(name, _)| name == "model") {
        if family.is_some() {
            return Err(error(
                "pin either a model family or an exact model, not both",
            ));
        }
        // The registry may retire the whole `provider/model` pair or the ID.
        let exact = model.split_once('/').map_or(model.as_str(), |(_, id)| id);
        if let Some(reason) = crate::routing::retired_model_identity(model)
            .or_else(|| crate::routing::retired_model_identity(exact))
        {
            return Err(error(format!("pinned model {model} is retired: {reason}")));
        }
        return Ok((request.route.clone(), Value::Null));
    }
    let Some((_, name)) = family else {
        return Ok((request.route.clone(), Value::Null));
    };
    let spec = registry
        .family(name)
        .filter(|spec| *spec.resolver() == models::Resolver::OpencodeCatalog)
        .ok_or_else(|| error(format!("{name} is not an OpenCode catalog model family")))?;
    let listed = process::run(
        &request.opencode_binary,
        &["models".into()],
        &[],
        request.timeout.min(Duration::from_secs(120)),
        &[],
    )
    .map_err(|cause| error(format!("model_unresolved: opencode models: {cause}")))?;
    if listed.timed_out || listed.return_code != 0 {
        return Err(error(format!(
            "model_unresolved: opencode models exited {}; stderr_sha256={}",
            listed.return_code,
            sha256(&listed.stderr)
        )));
    }
    let listing = std::str::from_utf8(&listed.stdout).map_err(|cause| {
        error(format!(
            "model_unresolved: opencode models is not UTF-8: {cause}"
        ))
    })?;
    let exact = spec
        .resolve_opencode_catalog(listing)
        .map_err(OpenCodeError::ModelUnresolved)?;
    let pinned = format!("{}/{exact}", spec.provider());
    let route = request
        .route
        .iter()
        .map(|(key, value)| {
            if key == "family" {
                ("model".to_owned(), pinned.clone())
            } else {
                (key.clone(), value.clone())
            }
        })
        .collect();
    Ok((
        route,
        json!({
            "family": name,
            "registry_latest": spec.latest(),
            "resolved_model": pinned,
            "catalog_sha256": sha256(&listed.stdout),
        }),
    ))
}

pub fn build_command(
    binary: &Path,
    session_id: &str,
    prompt: &str,
    route: &[(String, String)],
) -> Result<Vec<OsString>, OpenCodeError> {
    if session_id.trim().is_empty() || session_id.starts_with('-') {
        return Err(error(
            "session id must be non-empty and may not start with a dash",
        ));
    }
    if prompt.trim().is_empty() || prompt.starts_with('-') {
        return Err(error(
            "prompt must be non-empty and may not start with a dash",
        ));
    }
    let mut names = BTreeSet::new();
    let mut command = vec![
        binary.as_os_str().to_owned(),
        "run".into(),
        "--session".into(),
        session_id.into(),
        "--format".into(),
        "json".into(),
    ];
    for (name, value) in route {
        if !names.insert(name.as_str()) {
            return Err(error("duplicate pinned route argument"));
        }
        let flag = match name.as_str() {
            "model" => "--model",
            "variant" => "--variant",
            "agent" => "--agent",
            _ => return Err(error(format!("unsupported pinned route argument: {name}"))),
        };
        if value.trim().is_empty() || value.starts_with('-') {
            return Err(error(format!("pinned route argument {name} is invalid")));
        }
        command.push(flag.into());
        command.push(value.into());
    }
    command.push(prompt.into());
    Ok(command)
}

fn rejection_receipt(
    classification: &str,
    request: &RecoveryRequest,
    launch: &Value,
    database: &DatabaseEvidence,
    terminal: Value,
) -> Value {
    json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "rejected",
        "classification": classification,
        "retry_allowed": false,
        "session_id": request.session_id,
        "launch": launch,
        "database": {"device": database.device, "inode": database.inode},
        "terminal": terminal,
    })
}

fn write_failure(request: &RecoveryRequest, receipt: &Value) -> Result<(), OpenCodeError> {
    if let Some(path) = &request.failure_receipt {
        write_json_new(path, receipt).map_err(error)?;
    }
    Ok(())
}

fn read_only_connection(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(Duration::ZERO)?;
    Ok(connection)
}

fn map_baseline_error(cause: rusqlite::Error) -> OpenCodeError {
    match &cause {
        rusqlite::Error::SqliteFailure(inner, _)
            if matches!(
                inner.code,
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked
            ) =>
        {
            OpenCodeError::Busy(format!("baseline database is busy or locked: {cause}"))
        }
        _ => error(cause.to_string()),
    }
}

fn assistant_messages(
    connection: &Connection,
    session_id: &str,
) -> rusqlite::Result<Vec<(String, Value)>> {
    let mut statement = connection
        .prepare("SELECT id, data FROM message WHERE session_id = ?1 ORDER BY time_created, id")?;
    let rows = statement.query_map(params![session_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut messages = Vec::new();
    for row in rows {
        let (id, raw) = row?;
        let payload: Value = serde_json::from_str(&raw).map_err(|cause| {
            rusqlite::Error::FromSqlConversionFailure(
                raw.len(),
                rusqlite::types::Type::Text,
                Box::new(cause),
            )
        })?;
        if payload["role"] == "assistant" {
            messages.push((id, payload));
        }
    }
    Ok(messages)
}

fn part_text(
    connection: &Connection,
    session_id: &str,
    message_id: &str,
) -> rusqlite::Result<String> {
    let mut statement = connection.prepare(
        "SELECT data FROM part WHERE session_id = ?1 AND message_id = ?2 ORDER BY time_created, rowid",
    )?;
    let rows = statement.query_map(params![session_id, message_id], |row| {
        row.get::<_, String>(0)
    })?;
    let mut result = String::new();
    for row in rows {
        let raw = row?;
        let part: Value = serde_json::from_str(&raw).map_err(|cause| {
            rusqlite::Error::FromSqlConversionFailure(
                raw.len(),
                rusqlite::types::Type::Text,
                Box::new(cause),
            )
        })?;
        if part["type"] == "text" {
            let text = part["text"].as_str().ok_or_else(|| {
                rusqlite::Error::InvalidColumnType(0, "text".into(), rusqlite::types::Type::Null)
            })?;
            result.push_str(text);
        }
    }
    Ok(result)
}

fn normalized_tokens(value: Option<&Value>) -> Value {
    let mut result = Map::new();
    if let Some(object) = value.and_then(Value::as_object) {
        for name in ["input", "output"] {
            if let Some(value) = object.get(name).and_then(Value::as_u64) {
                result.insert(name.into(), Value::from(value));
            }
        }
    }
    if result.is_empty() {
        Value::Null
    } else {
        Value::Object(result)
    }
}

fn require_completed_at<'a>(
    payload: &'a Value,
    message_id: &str,
) -> Result<&'a Value, OpenCodeError> {
    let completed = payload
        .get("time")
        .and_then(Value::as_object)
        .and_then(|time| time.get("completed"))
        .filter(|value| !value.is_null() && value.as_str() != Some(""))
        .ok_or_else(|| error(format!("new message {message_id} lacks completion time")))?;
    Ok(completed)
}

fn nonblank_string(
    payload: &Value,
    field: &str,
    message_id: &str,
) -> Result<String, OpenCodeError> {
    payload
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(format!("new message {message_id} lacks {field}")))
}

fn database_evidence(path: &Path) -> Result<DatabaseEvidence, OpenCodeError> {
    let metadata =
        fs::metadata(path).map_err(|cause| error(format!("cannot inspect database: {cause}")))?;
    let sidecar = |suffix: &str| -> Result<Option<String>, OpenCodeError> {
        let path = PathBuf::from(format!("{}{suffix}", path.display()));
        path.is_file()
            .then(|| sha256_file(&path).map_err(error))
            .transpose()
    };
    Ok(DatabaseEvidence {
        device: metadata.dev(),
        inode: metadata.ino(),
        sha256: sha256_file(path).map_err(error)?,
        sha256_wal: sidecar("-wal")?,
        sha256_journal: sidecar("-journal")?,
        shm_exists: PathBuf::from(format!("{}-shm", path.display())).exists(),
    })
}

fn file_identity(path: &Path) -> Result<(u64, u64), OpenCodeError> {
    let metadata =
        fs::metadata(path).map_err(|cause| error(format!("cannot inspect database: {cause}")))?;
    Ok((metadata.dev(), metadata.ino()))
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, OpenCodeError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!("{label} must not be a symlink")));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} does not exist: {cause}")))?;
    let metadata = fs::metadata(&path).map_err(|cause| error(cause.to_string()))?;
    if !metadata.is_file() || metadata.len() > MAX_DB_BYTES {
        return Err(error(format!("{label} must be a bounded regular file")));
    }
    Ok(path)
}

fn require_executable(path: &Path) -> Result<(), OpenCodeError> {
    let metadata = fs::metadata(path)
        .map_err(|cause| error(format!("OpenCode binary is unavailable: {cause}")))?;
    if !metadata.is_file() || metadata.mode() & 0o111 == 0 {
        return Err(error("OpenCode binary is not executable"));
    }
    Ok(())
}

fn ensure_fresh_receipt(path: &Path) -> Result<(), OpenCodeError> {
    if fs::symlink_metadata(path).is_ok() {
        Err(error(
            "receipt path already exists; use a fresh receipt path",
        ))
    } else {
        Ok(())
    }
}

fn absolute_candidate(path: &Path) -> Result<PathBuf, OpenCodeError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|cause| error(cause.to_string()))?
            .join(path)
    };
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_requires_unique_allowlisted_route_axes() {
        let binary = Path::new("/bin/opencode");
        let command = build_command(
            binary,
            "session-1",
            "do the work",
            &[
                ("model".into(), "provider/model".into()),
                ("variant".into(), "max".into()),
            ],
        )
        .unwrap();
        assert_eq!(command.last().unwrap(), "do the work");
        assert!(build_command(binary, "-bad", "prompt", &[]).is_err());
        assert!(
            build_command(
                binary,
                "s",
                "prompt",
                &[("model".into(), "a".into()), ("model".into(), "b".into())]
            )
            .is_err()
        );
        assert!(
            build_command(binary, "s", "prompt", &[("temperature".into(), "1".into())]).is_err()
        );
    }

    /// A request whose `opencode models` prints `listing`.
    fn resolving(root: &Path, listing: &str, route: &[(&str, &str)]) -> RecoveryRequest {
        use std::os::unix::fs::PermissionsExt;
        let binary = root.join("opencode");
        let listing_path = root.join("listing.txt");
        std::fs::write(&listing_path, listing).unwrap();
        std::fs::write(
            &binary,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\n[ \"$1\" = models ] && cat '{}'\n",
                root.join("calls.log").display(),
                listing_path.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        RecoveryRequest {
            opencode_binary: binary,
            database: root.join("unused.db"),
            session_id: "session".into(),
            prompt: "prompt".into(),
            receipt: root.join("receipt.json"),
            failure_receipt: None,
            timeout: Duration::from_secs(30),
            route: route
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn a_family_resolves_to_the_listed_registry_latest() {
        let root = tempfile::tempdir().unwrap();
        let family = models::registry().family(models::GLM_FLASH).unwrap();
        let pinned = format!("{}/{}", family.provider(), family.latest());
        let listing = format!("opencode/other\n{pinned}\n");
        let request = resolving(
            root.path(),
            &listing,
            &[("family", models::GLM_FLASH), ("variant", "max")],
        );
        let (route, evidence) = resolve_route(&request).unwrap();
        assert_eq!(
            route,
            vec![
                ("model".to_owned(), pinned.clone()),
                ("variant".to_owned(), "max".to_owned())
            ]
        );
        assert_eq!(evidence["family"], models::GLM_FLASH);
        assert_eq!(evidence["registry_latest"], family.latest());
        assert_eq!(evidence["resolved_model"], pinned);
        assert_eq!(evidence["catalog_sha256"], sha256(listing.as_bytes()));
    }

    #[test]
    fn an_unlisted_latest_is_refused_naming_the_listed_candidates() {
        let root = tempfile::tempdir().unwrap();
        let family = models::registry().family(models::DEEPSEEK_FLASH).unwrap();
        let newer = format!("{}/deepseek-v99-flash", family.provider());
        let request = resolving(
            root.path(),
            &format!("{newer}\nopencode/other\n"),
            &[("family", models::DEEPSEEK_FLASH)],
        );
        match resolve_route(&request) {
            Err(OpenCodeError::ModelUnresolved(models::ModelError::Unresolved {
                family: name,
                candidates,
                ..
            })) => {
                assert_eq!(name, models::DEEPSEEK_FLASH);
                assert_eq!(candidates, vec![newer]);
            }
            other => panic!("an unlisted latest was not refused: {other:?}"),
        }
        let refusal = resolve_route(&request).unwrap_err();
        assert_eq!(refusal.exit_code(), 1);
        assert!(
            refusal.to_string().contains("model_unresolved"),
            "{refusal}"
        );
    }

    #[test]
    fn an_exact_pin_stays_exact_unless_retired_and_never_combines_with_a_family() {
        let root = tempfile::tempdir().unwrap();
        let exact = resolving(root.path(), "", &[("model", "opencode-go/glm-9.9-flash")]);
        let (route, evidence) = resolve_route(&exact).unwrap();
        assert_eq!(route, exact.route);
        assert_eq!(evidence, Value::Null);
        // No catalog is read for an exact pin.
        assert!(!root.path().join("calls.log").exists());
        for refused in [
            vec![("model", "opencode-go/deepseek-v4-flash")],
            vec![("model", "stealth/ox-alpha")],
            vec![("model", "openrouter/ox-alpha-2")],
            vec![("model", "x/y"), ("family", models::GLM_FLASH)],
            vec![("family", models::LUNA)],
            vec![("family", "sonnet")],
        ] {
            let request = resolving(root.path(), "", &refused);
            assert!(resolve_route(&request).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn token_normalization_discards_unknown_and_negative_values() {
        assert_eq!(
            normalized_tokens(Some(&json!({"input": 3, "output": -1, "cache": 9}))),
            json!({"input": 3})
        );
        assert_eq!(
            normalized_tokens(Some(&json!({"input": true}))),
            Value::Null
        );
    }
}

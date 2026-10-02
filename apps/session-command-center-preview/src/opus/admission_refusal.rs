//! Private, source-bound refusals from proven sites before a task provider call.
//! These receipts never create invocation intent, jobs, billing or acceptance.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::{error::BridgeError, redact};
use crate::brief;

pub const CONTRACT: &str = "scalens.bridge-admission-refusal.v1";
pub const DIRECTORY: &str = "admission-refusals";
const MAX_BYTES: u64 = 16 * 1024;
const MAX_MESSAGE: usize = 2_000;

/// These sites, rather than a global error-code list, prove the task call was
/// not attempted. Subscription preflight may perform local/account probes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    JobSourceAdmission,
    JobCacheAdmission,
    ExecutionSourceEpoch,
    ProviderCooldown,
    HarnessPin,
    SubscriptionPreflight,
    QuotaPreflight,
    HarnessBinding,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requested {
    pub model_requested: Option<String>,
    pub model_selected: String,
    pub effort_requested: Option<String>,
    pub harness_requested: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    pub code: String,
    pub message: String,
    pub retry_after: Option<String>,
}

/// Observed model, billing and costs are deliberately absent. A consumer must
/// leave them unknown; selected/requested axes are only dispatch intent.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub schema_version: u8,
    pub contract: String,
    pub attempt_id: String,
    pub recorded_at: String,
    pub stage: Stage,
    pub request_sha256: String,
    pub request_key_sha256: Option<String>,
    pub requested: Requested,
    pub refusal: Refusal,
    pub task_provider_call_attempted: bool,
}

/// Read one bounded regular private receipt. Reading never creates state,
/// repeats probes, recovers a job, or launches a task.
pub fn read(path: &Path) -> Result<Receipt, BridgeError> {
    plain_parents(
        path.parent()
            .ok_or_else(|| invalid("receipt has no parent"))?,
    )?;
    let metadata = fs::symlink_metadata(path).map_err(invalid)?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o777 != 0o600 {
        return Err(invalid("receipt must be a regular 0600 file"));
    }
    if metadata.len() > MAX_BYTES {
        return Err(invalid("receipt exceeds its byte limit"));
    }
    let mut bytes = Vec::new();
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(invalid)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(invalid)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("receipt grew beyond its byte limit"));
    }
    let receipt: Receipt = serde_json::from_slice(&bytes).map_err(invalid)?;
    validate(&receipt)?;
    if path.file_name().and_then(|name| name.to_str())
        != Some(format!("{}.json", receipt.attempt_id).as_str())
    {
        return Err(invalid("receipt filename does not match its attempt UUID"));
    }
    Ok(receipt)
}

/// Publish a refusal from an explicitly annotated pre-call site. Failure to
/// retain the receipt preserves the original bridge error and adds only a
/// persistence diagnostic, never an invented durable handle.
pub(crate) fn record(
    state: &Path,
    attempt_id: Uuid,
    stage: Stage,
    arguments: &Map<String, Value>,
    key: Option<&str>,
    selected_model: &str,
    mut error: BridgeError,
) -> BridgeError {
    let publication = (|| {
        let receipt = Receipt {
            schema_version: 1,
            contract: CONTRACT.to_owned(),
            attempt_id: attempt_id.to_string(),
            recorded_at: Utc::now().to_rfc3339(),
            stage,
            request_sha256: brief::digest(&Value::Object(arguments.clone())).map_err(invalid)?,
            request_key_sha256: key.map(|value| brief::sha256_bytes(value.as_bytes())),
            requested: Requested {
                model_requested: arguments
                    .get("model")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                model_selected: selected_model.to_owned(),
                effort_requested: match arguments.get("effort") {
                    None => Some("auto".to_owned()),
                    Some(value) => value
                        .as_str()
                        .filter(|value| effort(value))
                        .map(str::to_owned),
                },
                harness_requested: "claude-code".to_owned(),
            },
            refusal: Refusal {
                code: error.code.clone(),
                message: bounded(&redact::provider_text(&error.message), MAX_MESSAGE),
                retry_after: error
                    .details
                    .as_ref()
                    .and_then(|details| details.get("retry_after"))
                    .and_then(Value::as_str)
                    .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
                    .map(|time| time.to_rfc3339()),
            },
            task_provider_call_attempted: false,
        };
        validate(&receipt)?;
        persist(state, &receipt)
    })();
    let details = error.details.get_or_insert_with(Map::new);
    match publication {
        Ok(path) => {
            details.insert(
                "admission_refusal".into(),
                json!({
                    "contract": CONTRACT, "attempt_id": attempt_id.to_string(),
                    "path": path, "task_provider_call_attempted": false,
                }),
            );
        }
        Err(cause) => {
            details.insert(
                "admission_refusal_persistence_error".into(),
                json!(bounded(
                    &redact::provider_text(&cause.to_string()),
                    MAX_MESSAGE
                )),
            );
        }
    }
    error
}

fn persist(state: &Path, receipt: &Receipt) -> Result<PathBuf, BridgeError> {
    plain_parents(state)?;
    let root = state.join(DIRECTORY);
    match fs::DirBuilder::new().mode(0o700).create(&root) {
        Ok(()) => {}
        Err(cause) if cause.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(cause) => return Err(invalid(cause)),
    }
    let metadata = fs::symlink_metadata(&root).map_err(invalid)?;
    if !metadata.is_dir() || metadata.permissions().mode() & 0o777 != 0o700 {
        return Err(invalid("refusal root must be a plain 0700 directory"));
    }
    let destination = root.join(format!("{}.json", receipt.attempt_id));
    let temporary = root.join(format!(".{}.tmp", Uuid::new_v4()));
    let bytes = serde_json::to_vec(receipt).map_err(invalid)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("receipt exceeds its byte limit"));
    }
    let result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::hard_link(&temporary, &destination)?;
        File::open(&root)?.sync_all()?;
        File::open(state)?.sync_all()
    })();
    let _ = fs::remove_file(&temporary);
    result.map_err(invalid)?;
    Ok(destination)
}

fn plain_parents(path: &Path) -> Result<(), BridgeError> {
    if !path.is_absolute() {
        return Err(invalid("receipt state/path must be absolute"));
    }
    for ancestor in path.ancestors() {
        if !fs::symlink_metadata(ancestor).map_err(invalid)?.is_dir() {
            return Err(invalid(
                "receipt ancestry must contain only plain directories",
            ));
        }
    }
    Ok(())
}

fn effort(value: &str) -> bool {
    matches!(value, "auto" | "low" | "medium" | "high" | "xhigh" | "max")
}

fn text(value: &str, maximum: usize) -> bool {
    !value.is_empty() && value.len() <= maximum && !value.chars().any(char::is_control)
}

fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn validate(receipt: &Receipt) -> Result<(), BridgeError> {
    let id = Uuid::parse_str(&receipt.attempt_id).map_err(invalid)?;
    if receipt.schema_version != 1
        || receipt.contract != CONTRACT
        || id.to_string() != receipt.attempt_id
        || receipt.task_provider_call_attempted
        || DateTime::parse_from_rfc3339(&receipt.recorded_at).is_err()
        || !hash(&receipt.request_sha256)
        || receipt
            .request_key_sha256
            .as_deref()
            .is_some_and(|value| !hash(value))
        || !text(&receipt.requested.model_selected, 80)
        || receipt
            .requested
            .model_requested
            .as_deref()
            .is_some_and(|value| !text(value, 80))
        || receipt
            .requested
            .effort_requested
            .as_deref()
            .is_some_and(|value| !effort(value))
        || receipt.requested.harness_requested != "claude-code"
        || !text(&receipt.refusal.code, 100)
        || !receipt
            .refusal
            .code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        || receipt.refusal.message.len() > MAX_MESSAGE
        || redact::provider_text(&receipt.refusal.message) != receipt.refusal.message
        || receipt
            .refusal
            .retry_after
            .as_deref()
            .is_some_and(|value| DateTime::parse_from_rfc3339(value).is_err())
    {
        return Err(invalid("invalid bridge admission refusal receipt"));
    }
    Ok(())
}

fn bounded(value: &str, maximum: usize) -> String {
    let mut end = value.len().min(maximum);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}

fn invalid(cause: impl std::fmt::Display) -> BridgeError {
    BridgeError::new(
        "admission_refusal_invalid",
        format!("{cause}"),
        "Inspect the private refusal receipt; reading never repairs, dispatches or establishes acceptance.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temporary() -> tempfile::TempDir {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&root).unwrap();
        tempfile::tempdir_in(root).unwrap()
    }

    fn error() -> BridgeError {
        BridgeError::with_detail_values(
            "internal_error",
            "original cause",
            "original next action",
            [("original", json!(true))],
        )
    }

    fn record_at(state: &Path, id: Uuid) -> BridgeError {
        record(
            state,
            id,
            Stage::SubscriptionPreflight,
            json!({"task":"private task", "model":"opus"})
                .as_object()
                .unwrap(),
            None,
            crate::models::latest(crate::models::OPUS),
            error(),
        )
    }

    fn assert_persistence_loss(actual: BridgeError) {
        let expected = error();
        assert_eq!(
            (&actual.code, &actual.message, &actual.next_action),
            (&expected.code, &expected.message, &expected.next_action)
        );
        let details = actual.details.unwrap();
        assert_eq!(details["original"], true);
        assert!(details.contains_key("admission_refusal_persistence_error"));
        assert!(!details.contains_key("admission_refusal"));
    }

    #[test]
    fn occupied_destination_is_preserved_and_never_claimed_as_a_receipt() {
        for link in [false, true] {
            let state = temporary();
            let id = Uuid::new_v4();
            let root = state.path().join(DIRECTORY);
            fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
            let destination = root.join(format!("{id}.json"));
            let occupant = state.path().join("occupant");
            fs::write(&occupant, b"preserve me").unwrap();
            if link {
                symlink(&occupant, &destination).unwrap();
            } else {
                fs::write(&destination, b"preserve me").unwrap();
            }
            assert_persistence_loss(record_at(state.path(), id));
            assert_eq!(fs::read(&destination).unwrap(), b"preserve me");
            assert_eq!(fs::read(&occupant).unwrap(), b"preserve me");
            assert_eq!(
                fs::symlink_metadata(&destination)
                    .unwrap()
                    .file_type()
                    .is_symlink(),
                link
            );
            assert_eq!(
                fs::read_dir(root).unwrap().count(),
                1,
                "temporary publication leaked"
            );
        }
    }

    #[test]
    fn unavailable_or_symlinked_ancestry_retains_the_original_cause() {
        let state = temporary();
        assert_persistence_loss(record_at(&state.path().join("missing"), Uuid::new_v4()));
        let alias = state.path().join("alias");
        symlink(state.path(), &alias).unwrap();
        assert_persistence_loss(record_at(&alias, Uuid::new_v4()));
        assert!(!state.path().join(DIRECTORY).exists());
    }
}

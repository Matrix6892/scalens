//! Mechanical workplace readiness (`scalens.workplace.v1`).
//!
//! The pure specification is parsed in `policy`; this adapter owns every
//! filesystem and process probe. It runs against the actual isolated snapshot
//! before each model call: the bound working directory, declared regular
//! readable files, required tools against the prospective execution tool set
//! and an offline, locked `cargo metadata` resolution per declared manifest.
//! A failed prerequisite is `workplace_not_ready` with a concrete reason and
//! next action, and nothing reaches the model. Readiness is mechanical; it
//! never asserts that a worker understood anything, and Root still owns every
//! check and test.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::claude;
use super::error::BridgeError;
use super::policy::WorkplaceSpec;
use super::process;
use super::redact;

/// Chosen, revisable operation bounds for each declared manifest probe
/// (contract C). They bound one controller command; they are not a product
/// guarantee.
pub const CARGO_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
pub const CARGO_PROBE_OUTPUT_LIMIT_BYTES: usize = 1024 * 1024;

/// Non-secret toolchain locations the probe needs in addition to the
/// sanitized child environment.
const CARGO_PROBE_ENV_KEYS: &[&str] = &["CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN"];

fn not_ready(
    reason: &str,
    message: impl Into<String>,
    next_action: impl Into<String>,
    details: impl IntoIterator<Item = (&'static str, Value)>,
) -> BridgeError {
    let mut values = vec![("reason", json!(reason))];
    values.extend(details);
    BridgeError::with_detail_values(
        "workplace_not_ready",
        message,
        format!("{} Nothing was sent to the model.", next_action.into()),
        values,
    )
}

fn canonical_root(snapshot_root: &Path) -> Result<PathBuf, BridgeError> {
    snapshot_root.canonicalize().map_err(|cause| {
        not_ready(
            "snapshot_unreadable",
            format!(
                "The isolated snapshot {} cannot be resolved: {cause}",
                snapshot_root.display()
            ),
            "Inspect the retained worktree, then prepare a new delegation.",
            [],
        )
    })
}

/// Resolve Root-only read denials to absolute paths inside the snapshot.
///
/// A path may be absent, but none of its existing components may be a
/// symlink: a denial on a link would leave its target readable.
pub fn resolve_protected_paths(
    snapshot_root: &Path,
    workplace: &WorkplaceSpec,
) -> Result<Vec<String>, BridgeError> {
    let root = canonical_root(snapshot_root)?;
    let mut resolved = Vec::with_capacity(workplace.protected_read_paths.len());
    for relative in &workplace.protected_read_paths {
        let mut candidate = root.clone();
        for component in Path::new(relative).components() {
            candidate.push(component);
            match fs::symlink_metadata(&candidate) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(not_ready(
                        "symlink_path",
                        format!("Protected read path {relative} goes through a symlink."),
                        "Protect the real path, or replace the symlink in the prepared source.",
                        [("path", json!(relative))],
                    ));
                }
                Ok(_) => {}
                Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => break,
                Err(cause) => {
                    return Err(not_ready(
                        "unreadable_path",
                        format!("Protected read path {relative} cannot be inspected: {cause}"),
                        "Inspect the retained worktree, then prepare a new delegation.",
                        [("path", json!(relative))],
                    ));
                }
            }
        }
        resolved.push(root.join(relative).to_string_lossy().into_owned());
    }
    Ok(resolved)
}

/// Check every declared prerequisite on the actual snapshot, in a fixed
/// order: working directory, files, tools, then Cargo manifests.
///
/// `prospective_tools` is the tool set the bound execution phase offers, so an
/// understanding turn checks Edit without being granted it. Returns the
/// observed outcomes for the readiness receipt.
pub fn check(
    snapshot_root: &Path,
    snapshot_cwd: &Path,
    workplace: &WorkplaceSpec,
    prospective_tools: &[String],
    environment: &BTreeMap<String, String>,
) -> Result<Value, BridgeError> {
    let root = canonical_root(snapshot_root)?;
    let cwd = check_working_directory(&root, snapshot_cwd, &workplace.working_directory)?;

    for relative in &workplace.required_files {
        check_regular_file(&root, relative, "required file")?;
    }

    for tool in &workplace.required_tools {
        if !prospective_tools.contains(tool) {
            return Err(not_ready(
                "tool_unavailable",
                format!("Required tool {tool} is not in the execution tool set."),
                if tool == "Edit" || tool == "Write" {
                    "Prepare the packet with nonempty writable_paths, or remove the tool from required_tools."
                } else {
                    "Remove the tool from required_tools or prepare a policy that offers it."
                },
                [
                    ("tool", json!(tool)),
                    ("prospective_tools", json!(prospective_tools)),
                ],
            ));
        }
    }

    let mut manifests = Vec::with_capacity(workplace.cargo_manifests.len());
    if !workplace.cargo_manifests.is_empty() {
        let cargo = find_executable("cargo", environment).ok_or_else(|| {
            not_ready(
                "cargo_unavailable",
                "cargo is not on the bridge PATH, so declared Cargo dependencies cannot be resolved.",
                "Install the Rust toolchain for the bridge process or remove cargo_manifests from the workplace.",
                [],
            )
        })?;
        for relative in &workplace.cargo_manifests {
            check_regular_file(&root, relative, "Cargo manifest")?;
            manifests.push(probe_manifest(&cargo, &root, &cwd, relative, environment)?);
        }
    }

    Ok(json!({
        "working_directory": {
            "bound": workplace.working_directory,
            "actual": cwd.to_string_lossy(),
            "matches": true,
        },
        "required_files": workplace.required_files.iter().map(|path| json!({
            "path": path,
            "regular_file": true,
            "opened_for_reading": true,
        })).collect::<Vec<_>>(),
        "required_tools": {
            "required": workplace.required_tools,
            "prospective_tools": prospective_tools,
            "available": true,
        },
        "cargo_manifests": manifests,
    }))
}

fn check_working_directory(
    root: &Path,
    snapshot_cwd: &Path,
    bound: &str,
) -> Result<PathBuf, BridgeError> {
    let wrong = |actual: String| {
        not_ready(
            "wrong_working_directory",
            format!(
                "The snapshot working directory {actual} is not the bound working directory {bound}."
            ),
            "Dispatch with the cwd that corresponds to working_directory, or prepare the packet with the actual working directory.",
            [("bound", json!(bound)), ("actual", json!(actual))],
        )
    };
    let cwd = snapshot_cwd
        .canonicalize()
        .map_err(|_| wrong(snapshot_cwd.to_string_lossy().into_owned()))?;
    let relative = cwd
        .strip_prefix(root)
        .map_err(|_| wrong(cwd.to_string_lossy().into_owned()))?;
    let expected = if bound == "." {
        Path::new("")
    } else {
        Path::new(bound)
    };
    if relative != expected || !cwd.is_dir() {
        let actual = if relative.as_os_str().is_empty() {
            ".".to_owned()
        } else {
            relative.to_string_lossy().into_owned()
        };
        return Err(wrong(actual));
    }
    Ok(cwd)
}

/// A declared file must be a plain regular file inside the snapshot that
/// opens for reading. The type is checked before opening, and the open never
/// follows a final symlink or blocks on a FIFO.
fn check_regular_file(root: &Path, relative: &str, label: &str) -> Result<(), BridgeError> {
    let candidate = root.join(relative);
    let details = [("path", json!(relative))];
    let metadata = match fs::symlink_metadata(&candidate) {
        Ok(metadata) => metadata,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
            return Err(not_ready(
                "missing_file",
                format!("The {label} {relative} does not exist in the snapshot."),
                format!(
                    "Add {relative} to the prepared source, or prepare a workplace that does not require it."
                ),
                details,
            ));
        }
        Err(cause) => {
            return Err(not_ready(
                "unreadable_file",
                format!("The {label} {relative} cannot be inspected: {cause}"),
                format!(
                    "Make {relative} readable in the prepared source, then prepare a new delegation."
                ),
                details,
            ));
        }
    };
    let symlink = || {
        not_ready(
            "symlink_path",
            format!("The {label} {relative} is or goes through a symlink."),
            format!(
                "Declare the real path instead of {relative}, or replace the symlink in the prepared source."
            ),
            details.clone(),
        )
    };
    if metadata.file_type().is_symlink() {
        return Err(symlink());
    }
    // An intermediate symlink component resolves elsewhere, inside or outside
    // the snapshot. Either way the declared literal path is not the file.
    match candidate.canonicalize() {
        Ok(resolved) if resolved == candidate => {}
        _ => return Err(symlink()),
    }
    let not_regular = || {
        not_ready(
            "not_regular_file",
            format!("The {label} {relative} is not a regular file."),
            format!(
                "Declare a regular file instead of {relative}; directories, FIFOs, sockets and devices are refused."
            ),
            details.clone(),
        )
    };
    if !metadata.is_file() {
        return Err(not_regular());
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&candidate)
        .map_err(|cause| {
            not_ready(
                "unreadable_file",
                format!("The {label} {relative} cannot be opened for reading: {cause}"),
                format!("Make {relative} readable in the prepared source, then prepare a new delegation."),
                details.clone(),
            )
        })?;
    match file.metadata() {
        Ok(opened) if opened.is_file() => Ok(()),
        _ => Err(not_regular()),
    }
}

/// `cargo metadata --locked --offline` resolves the locked dependency graph
/// from the local cache only. It downloads, builds and tests nothing.
fn probe_manifest(
    cargo: &Path,
    root: &Path,
    cwd: &Path,
    relative: &str,
    environment: &BTreeMap<String, String>,
) -> Result<Value, BridgeError> {
    let manifest = root.join(relative);
    let args = [
        "metadata",
        "--locked",
        "--offline",
        "--format-version",
        "1",
        "--manifest-path",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([manifest.to_string_lossy().into_owned()])
    .collect::<Vec<_>>();
    let details = || {
        vec![
            ("manifest", json!(relative)),
            ("timeout_seconds", json!(CARGO_PROBE_TIMEOUT.as_secs())),
            ("output_limit_bytes", json!(CARGO_PROBE_OUTPUT_LIMIT_BYTES)),
        ]
    };
    let started = Instant::now();
    let result = process::run_bounded_process(
        cargo,
        &args,
        cwd,
        CARGO_PROBE_TIMEOUT,
        environment,
        CARGO_PROBE_OUTPUT_LIMIT_BYTES,
    )
    .map_err(|error| match error.code.as_str() {
        "claude_timeout" => not_ready(
            "cargo_timeout",
            format!(
                "cargo metadata for {relative} did not finish within {} seconds.",
                CARGO_PROBE_TIMEOUT.as_secs()
            ),
            "Warm the local Cargo cache outside the worker, then prepare a new delegation.",
            details(),
        ),
        "claude_output_too_large" => not_ready(
            "cargo_output_too_large",
            format!(
                "cargo metadata for {relative} exceeded the {CARGO_PROBE_OUTPUT_LIMIT_BYTES} byte output limit."
            ),
            "Declare a narrower manifest, or have Root revise the probe bound deliberately.",
            details(),
        ),
        _ => {
            let mut values = details();
            values.push(("cause", json!(error.message.clone())));
            not_ready(
                "cargo_probe_failed",
                format!("cargo metadata for {relative} could not run."),
                "Repair the bridge Rust toolchain, then prepare a new delegation.",
                values,
            )
        }
    })?;
    let duration_ms = started.elapsed().as_millis() as u64;
    if result.exit_code != Some(0) {
        let mut values = details();
        values.push(("exit_code", json!(result.exit_code)));
        values.push((
            "stderr",
            json!(
                redact::provider_text(result.stderr.trim())
                    .chars()
                    .take(2_000)
                    .collect::<String>()
            ),
        ));
        return Err(not_ready(
            "cargo_probe_failed",
            format!("Locked offline dependency resolution failed for {relative}."),
            "Commit an up-to-date Cargo.lock and make its dependencies available in the local Cargo cache outside the worker, then prepare a new delegation.",
            values,
        ));
    }
    let command = std::iter::once("cargo")
        .chain(args.iter().map(String::as_str))
        .collect::<Vec<_>>();
    Ok(json!({
        "manifest": relative,
        "command": command,
        "exit_code": 0,
        "duration_ms": duration_ms,
        "output_bytes": result.stdout.len() + result.stderr.len(),
        "timeout_seconds": CARGO_PROBE_TIMEOUT.as_secs(),
        "output_limit_bytes": CARGO_PROBE_OUTPUT_LIMIT_BYTES,
    }))
}

/// The environment of a readiness probe: the sanitized child environment of
/// the bridge plus non-secret toolchain locations. The rustc info cache is
/// off, so the probe never writes `target/.rustc_info.json` into a snapshot.
pub fn probe_environment() -> BTreeMap<String, String> {
    let mut environment = claude::sanitized_environment(std::env::vars());
    for key in CARGO_PROBE_ENV_KEYS {
        if let Ok(value) = std::env::var(key) {
            environment.insert((*key).to_owned(), value);
        }
    }
    environment.insert("CARGO_CACHE_RUSTC_INFO".to_owned(), "0".to_owned());
    environment
}

pub(crate) fn find_executable(
    name: &str,
    environment: &BTreeMap<String, String>,
) -> Option<PathBuf> {
    environment
        .get("PATH")?
        .split(':')
        .map(Path::new)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(name))
        .find(|candidate| {
            fs::metadata(candidate).is_ok_and(|metadata| {
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            })
        })
}

/// Persist one private readiness receipt outside the worktree before the
/// model call: `STATE/readiness/<delegation_id>.json`, directory 0700 and
/// file 0600, written to a temporary file and renamed into place.
pub fn persist_receipt(
    state_dir: &Path,
    delegation_id: &str,
    receipt: &Value,
) -> Result<PathBuf, BridgeError> {
    let unrecorded = |cause: String| {
        BridgeError::new(
            "workplace_readiness_unrecorded",
            format!("The readiness receipt could not be persisted: {cause}"),
            "Make the bridge state directory writable, then retry. Nothing was sent to the model.",
        )
    };
    if delegation_id.is_empty()
        || !delegation_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(unrecorded(format!("unsafe receipt name {delegation_id}")));
    }
    let directory = state_dir.join("readiness");
    fs::create_dir_all(&directory).map_err(|cause| unrecorded(cause.to_string()))?;
    let metadata =
        fs::symlink_metadata(&directory).map_err(|cause| unrecorded(cause.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(unrecorded(format!(
            "{} is not a plain directory",
            directory.display()
        )));
    }
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .map_err(|cause| unrecorded(cause.to_string()))?;
    let path = directory.join(format!("{delegation_id}.json"));
    let temporary = directory.join(format!(".{delegation_id}.json.tmp"));
    let bytes =
        serde_json::to_vec_pretty(receipt).map_err(|cause| unrecorded(cause.to_string()))?;
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, &path));
    if let Err(cause) = written {
        let _ = fs::remove_file(&temporary);
        return Err(unrecorded(cause.to_string()));
    }
    Ok(path)
}

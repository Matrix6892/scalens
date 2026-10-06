//! Safe, dirty-worktree snapshots for the legacy subscription bridge.
//!
//! This is the Rust counterpart of the old `worktree.ts` adapter.  The
//! source checkout is never changed: staged and unstaged changes are copied
//! into a detached Git worktree, and the worktree is removed only after the
//! caller presents the SHA-256 fingerprint that it reviewed.

use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::error::BridgeError;

const MAX_GIT_OUTPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_UNTRACKED_FILES: usize = 10_000;
const MAX_UNTRACKED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TRACKED_FILES: usize = 100_000;

/// A detached worktree containing the source checkout's complete dirty state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolatedWorktree {
    pub workspace_id: String,
    pub source_root: String,
    pub source_cwd: String,
    pub path: String,
    pub cwd: String,
    pub baseline_commit: String,
    pub git_common_dir: String,
}

/// A reviewed view of changes made in an isolated worktree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeSnapshot {
    pub path: String,
    pub cwd: String,
    pub baseline_commit: String,
    pub changed_files: Vec<String>,
    pub diff_stat: String,
    pub diff_sha256: String,
}

#[derive(Debug)]
struct GitResult {
    stdout: Vec<u8>,
    exit_code: i32,
}

/// Capture the source epoch used by snapshot consistency checks.
///
/// The epoch includes `HEAD`, the complete dirty tracked diff, and the
/// content/mode/target of ignored-excluded untracked files.  It is therefore
/// different even when a mutation leaves the same porcelain status.
pub fn capture_git_source_epoch(source_root: &Path) -> Result<String, BridgeError> {
    let source = canonicalize_path(source_root, "source root")?;
    let head = git_text(&source, &["rev-parse", "HEAD"], None)?;
    let tracked_delta = git_bytes(
        &source,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--binary",
            "HEAD",
            "--",
        ],
        None,
        None,
    )?;
    let mut untracked = git_path_list(
        &source,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        Some(16 * 1024 * 1024),
    )?;
    untracked.sort();
    if untracked.len() > MAX_UNTRACKED_FILES {
        return Err(worktree_error(
            "too_many_untracked_files",
            format!(
                "The source tree has {} untracked files; the limit is {MAX_UNTRACKED_FILES}.",
                untracked.len()
            ),
            "Ignore generated files or commit the relevant source files before delegating.",
        ));
    }

    let mut hash = Sha256::new();
    hash.update(b"delegate-to-opus-source-epoch-v1\0");
    hash.update(head.trim().as_bytes());
    hash.update(b"\0tracked\0");
    hash.update(tracked_delta);
    update_hash_for_untracked(&mut hash, &source, &untracked, "source")?;
    Ok(hex::encode(hash.finalize()))
}

/// Create an isolated worktree from a dirty source checkout.
pub fn create_isolated_worktree(
    source_candidate: &Path,
    state_dir: &Path,
    workspace_id: &str,
) -> Result<IsolatedWorktree, BridgeError> {
    create_worktree(source_candidate, state_dir, workspace_id, None)
}

/// Create an isolated worktree whose copied source must be the prepared epoch.
///
/// A source that is stable during copying can still be the wrong epoch, for
/// example when the primary checkout changed after the prepared epoch was
/// admitted. The epoch observed before copying and the epoch of the actual
/// copy must both equal `source_epoch`; otherwise nothing is retained and the
/// typed stale-source refusal names both epochs.
pub fn create_pinned_isolated_worktree(
    source_candidate: &Path,
    state_dir: &Path,
    workspace_id: &str,
    source_epoch: &str,
) -> Result<IsolatedWorktree, BridgeError> {
    create_worktree(
        source_candidate,
        state_dir,
        workspace_id,
        Some(source_epoch),
    )
}

fn stale_source_epoch(expected: &str, actual: &str) -> BridgeError {
    BridgeError::with_detail_values(
        "phase_source_epoch_mismatch",
        "The source checkout is not the source epoch this delegation was prepared for.",
        "Prepare the delegation against the current source epoch, or restore the prepared epoch before the first snapshot. Nothing was sent to the model.",
        [
            ("field", json!("source_epoch")),
            ("expected", json!(expected)),
            ("actual", json!(actual)),
        ],
    )
}

/// Resolve the exact worktree path before any operation inside that worktree,
/// so the execution can lock its stable cache lease first.
pub(crate) fn planned_worktree_path(
    state_dir: &Path,
    workspace_id: &str,
) -> Result<PathBuf, BridgeError> {
    assert_safe_workspace_id(workspace_id)?;
    let worktrees_root = state_dir.join("worktrees");
    fs::create_dir_all(&worktrees_root).map_err(|cause| {
        io_error(
            "worktree_state_unavailable",
            format!("Cannot create isolated worktree state directory: {cause}"),
            "Make the local state directory writable and retry.",
        )
    })?;
    secure_directory(&worktrees_root)?;
    // Keep the same canonical path used by worktree creation and tool grants.
    Ok(canonicalize_path(&worktrees_root, "worktree state directory")?.join(workspace_id))
}

fn create_worktree(
    source_candidate: &Path,
    state_dir: &Path,
    workspace_id: &str,
    pinned_epoch: Option<&str>,
) -> Result<IsolatedWorktree, BridgeError> {
    assert_safe_workspace_id(workspace_id)?;
    let source_cwd = canonicalize_path(source_candidate, "source working directory")?;
    let root_result = git_run(
        &[
            "-C",
            source_cwd.to_string_lossy().as_ref(),
            "rev-parse",
            "--show-toplevel",
        ],
        None,
        None,
        &[0, 128],
    )?;
    let source_root_text = String::from_utf8_lossy(&root_result.stdout)
        .trim()
        .to_owned();
    if root_result.exit_code != 0 || source_root_text.is_empty() {
        return Err(worktree_error(
            "git_repository_required",
            "isolated-worktree access requires a Git repository.",
            "Use read-only or no-filesystem delegation for non-Git work.",
        ));
    }
    let source_root = canonicalize_path(Path::new(&source_root_text), "Git root")?;
    let relative_cwd = source_cwd
        .strip_prefix(&source_root)
        .map_err(|_| {
            worktree_error(
                "cwd_outside_repository",
                "The requested working directory is outside the resolved Git repository.",
                "Pass a directory inside the repository.",
            )
        })?
        .to_path_buf();

    let worktree_path = planned_worktree_path(state_dir, workspace_id)?;
    let _worktree_lease = crate::storage::worktree_execution_lease(state_dir, &worktree_path)?;
    if fs::symlink_metadata(&worktree_path).is_ok() {
        return Err(worktree_error(
            "worktree_already_exists",
            format!(
                "The isolated worktree already exists: {}",
                worktree_path.display()
            ),
            "Use a fresh workspace ID or finalize the existing worktree.",
        ));
    }

    let source_epoch_before = capture_git_source_epoch(&source_root)?;
    if let Some(expected) = pinned_epoch
        && expected != source_epoch_before
    {
        return Err(stale_source_epoch(expected, &source_epoch_before));
    }
    let worktree_arg = worktree_path.to_string_lossy().into_owned();
    let mut created = false;
    let result = (|| {
        git_run(
            &[
                "-C",
                source_root.to_string_lossy().as_ref(),
                "worktree",
                "add",
                "--detach",
                "--no-checkout",
                &worktree_arg,
                "HEAD",
            ],
            None,
            None,
            &[0],
        )?;
        created = true;
        git_bytes(&worktree_path, &["reset", "--hard", "HEAD"], None, None)?;

        let staged_patch = git_bytes(
            &source_root,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--binary",
                "--cached",
                "HEAD",
                "--",
            ],
            None,
            None,
        )?;
        if !staged_patch.is_empty() {
            git_bytes(
                &worktree_path,
                &["apply", "--index", "--whitespace=nowarn", "--binary", "-"],
                Some(&staged_patch),
                None,
            )?;
        }
        let unstaged_patch = git_bytes(
            &source_root,
            &["diff", "--no-ext-diff", "--no-textconv", "--binary", "--"],
            None,
            None,
        )?;
        if !unstaged_patch.is_empty() {
            git_bytes(
                &worktree_path,
                &["apply", "--whitespace=nowarn", "--binary", "-"],
                Some(&unstaged_patch),
                None,
            )?;
        }
        copy_untracked_files(&source_root, &worktree_path)?;
        assert_no_external_symlinks(&worktree_path)?;

        // Bind the copied snapshot to the final source epoch.  This catches
        // an A→B→A edit during copying, not merely a changed status shape.
        let snapshot_epoch = capture_git_source_epoch(&worktree_path)?;
        let source_epoch_after = capture_git_source_epoch(&source_root)?;
        if source_epoch_before != source_epoch_after || snapshot_epoch != source_epoch_after {
            return Err(worktree_error(
                "source_changed_during_snapshot",
                "The source working tree changed while the isolated snapshot was being created.",
                "Wait for concurrent edits to stop, then retry the delegation.",
            ));
        }
        // The epoch the snapshot actually copied is the prepared one, not
        // merely a stable one.
        if let Some(expected) = pinned_epoch
            && snapshot_epoch != expected
        {
            return Err(stale_source_epoch(expected, &snapshot_epoch));
        }

        git_run(
            &["-C", worktree_path.to_string_lossy().as_ref(), "add", "-A"],
            None,
            None,
            &[0],
        )?;
        git_run_with_configs(
            &worktree_path,
            &[
                "commit",
                "--allow-empty",
                "--no-verify",
                "--no-gpg-sign",
                "-m",
                "Temporary baseline for Scalens delegation",
            ],
            None,
            &[0],
            &["user.name=Scalens Bridge", "user.email=local@invalid"],
        )?;
        let baseline_commit = git_text(&worktree_path, &["rev-parse", "HEAD"], None)?;
        let git_common_dir = git_text(
            &worktree_path,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            None,
        )?;
        let target_cwd = if relative_cwd.as_os_str().is_empty() {
            worktree_path.clone()
        } else {
            worktree_path.join(&relative_cwd)
        };
        let _ = canonicalize_path(&target_cwd, "isolated working directory")?;

        Ok(IsolatedWorktree {
            workspace_id: workspace_id.to_owned(),
            source_root: source_root.to_string_lossy().into_owned(),
            source_cwd: source_cwd.to_string_lossy().into_owned(),
            path: worktree_path.to_string_lossy().into_owned(),
            cwd: target_cwd.to_string_lossy().into_owned(),
            baseline_commit,
            git_common_dir,
        })
    })();

    if result.is_err() && created {
        let _ = remove_incomplete_worktree(&source_root, &worktree_path);
    }
    result
}

/// Compute the reviewed fingerprint and changed-file list of a worktree.
pub fn inspect_isolated_worktree(
    worktree_candidate: &Path,
    cwd_candidate: &Path,
    state_dir: &Path,
    baseline_commit: &str,
) -> Result<WorktreeSnapshot, BridgeError> {
    assert_managed_worktree_path(worktree_candidate, state_dir)?;
    let worktree_path = canonicalize_path(worktree_candidate, "managed worktree")?;
    let cwd = canonicalize_path(cwd_candidate, "managed worktree cwd")?;
    if !cwd.starts_with(&worktree_path) {
        return Err(worktree_error(
            "worktree_cwd_mismatch",
            "The recorded working directory is outside the managed worktree.",
            "Do not reuse a session with a different working directory.",
        ));
    }

    git_bytes(
        &worktree_path,
        &["cat-file", "-e", &format!("{baseline_commit}^{{commit}}")],
        None,
        None,
    )?;
    assert_no_external_symlinks(&worktree_path)?;
    let tracked_files = git_path_list(
        &worktree_path,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "-z",
            baseline_commit,
            "--",
        ],
        None,
    )?;
    let untracked_files = git_path_list(
        &worktree_path,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        None,
    )?;
    let tracked_diff = git_bytes(
        &worktree_path,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--binary",
            baseline_commit,
            "--",
        ],
        None,
        None,
    )?;
    let mut hash = Sha256::new();
    hash.update(b"delegate-to-opus-worktree-v1\0");
    hash.update(baseline_commit.as_bytes());
    hash.update(b"\0");
    hash.update(tracked_diff);
    update_hash_for_untracked(&mut hash, &worktree_path, &untracked_files, "worktree")?;

    let stat = String::from_utf8_lossy(&git_bytes(
        &worktree_path,
        &[
            "diff",
            "--stat",
            "--no-textconv",
            "--no-ext-diff",
            baseline_commit,
            "--",
        ],
        None,
        None,
    )?)
    .trim()
    .to_owned();
    let untracked_summary = if untracked_files.is_empty() {
        String::new()
    } else {
        format!("{} untracked file(s)", untracked_files.len())
    };
    let mut changed = BTreeSet::new();
    changed.extend(tracked_files);
    changed.extend(untracked_files);

    Ok(WorktreeSnapshot {
        path: worktree_path.to_string_lossy().into_owned(),
        cwd: cwd.to_string_lossy().into_owned(),
        baseline_commit: baseline_commit.to_owned(),
        changed_files: changed.into_iter().collect(),
        diff_stat: [stat, untracked_summary]
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        diff_sha256: hex::encode(hash.finalize()),
    })
}

/// Prove the exact intended removal on explicit reconciliation. Absence of a
/// directory alone is insufficient: the original Git owner must still attest
/// its common directory and the worktree registration must also be absent.
pub fn assert_finalization_removed(
    owner: &super::profile::WorktreeCreatedEvent,
    state_dir: &Path,
) -> Result<(), BridgeError> {
    let refused = || {
        worktree_error(
            "worktree_removal_unproven",
            "The recorded worktree removal is not proven.",
            "Preserve the finalization intent and inspect its exact filesystem and Git identity; never infer completion from a missing directory alone.",
        )
    };
    let state = canonicalize_path(state_dir, "state directory")?;
    let path = Path::new(&owner.path);
    let parent = state.join("worktrees");
    // A worktree recorded through a symlinked state directory names the same
    // parent by its alias.
    let recorded_parent = path
        .parent()
        .map(|recorded| canonicalize_path(recorded, "recorded worktree parent"))
        .transpose()?;
    if recorded_parent.as_deref() != Some(parent.as_path())
        || canonicalize_path(&parent, "worktree parent")? != parent
        || path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| uuid::Uuid::parse_str(name).ok())
            .is_none()
    {
        return Err(refused());
    }
    match fs::symlink_metadata(path) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(refused()),
    }
    let common = canonicalize_path(
        Path::new(&owner.git_common_dir),
        "recorded Git common directory",
    )?;
    if common != Path::new(&owner.git_common_dir) {
        return Err(refused());
    }
    let actual = git_text(
        Path::new(&owner.source_root),
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        None,
    )?;
    if Path::new(actual.trim()) != common {
        return Err(refused());
    }
    git_raw(
        &[
            "--git-dir",
            &owner.git_common_dir,
            "cat-file",
            "-e",
            &format!("{}^{{commit}}", owner.baseline_commit),
        ],
        None,
        None,
        &[0],
    )?;
    let listed = git_raw(
        &[
            "--git-dir",
            &owner.git_common_dir,
            "worktree",
            "list",
            "--porcelain",
            "-z",
        ],
        None,
        None,
        &[0],
    )?;
    let paths = listed
        .stdout
        .split(|byte| *byte == 0)
        .filter_map(|field| field.strip_prefix(b"worktree "))
        .collect::<Vec<_>>();
    if paths.is_empty() || paths.contains(&path.as_os_str().as_encoded_bytes()) {
        return Err(refused());
    }
    Ok(())
}

/// Verify the reviewed fingerprint and remove an isolated worktree.
pub fn remove_isolated_worktree(
    worktree_path: &Path,
    cwd: &Path,
    state_dir: &Path,
    baseline_commit: &str,
    expected_diff_sha256: &str,
) -> Result<WorktreeSnapshot, BridgeError> {
    let _worktree_lease = crate::storage::worktree_execution_lease(state_dir, worktree_path)?;
    let snapshot = inspect_isolated_worktree(worktree_path, cwd, state_dir, baseline_commit)?;
    if snapshot.diff_sha256 != expected_diff_sha256 {
        return Err(BridgeError::with_detail_values(
            "worktree_diff_changed",
            "The worktree changed after Root reviewed it; the supplied diff fingerprint no longer matches.",
            "Review the current diff and call finalize_opus_worktree with the new SHA-256.",
            [
                ("expected_diff_sha256", json!(expected_diff_sha256)),
                ("actual_diff_sha256", json!(snapshot.diff_sha256.clone())),
            ],
        ));
    }

    let common_dir = git_text(
        Path::new(&snapshot.path),
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        None,
    )?;
    git_raw(
        &[
            "--git-dir",
            common_dir.trim(),
            "worktree",
            "remove",
            "--force",
            &snapshot.path,
        ],
        None,
        None,
        &[0],
    )?;
    // `worktree remove` removes this registration itself. A global prune here
    // would also discard unrelated missing worktrees without their review.
    Ok(snapshot)
}

fn copy_untracked_files(source_root: &Path, target_root: &Path) -> Result<(), BridgeError> {
    let relative_paths = git_path_list(
        source_root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        Some(16 * 1024 * 1024),
    )?;
    if relative_paths.len() > MAX_UNTRACKED_FILES {
        return Err(worktree_error(
            "too_many_untracked_files",
            format!(
                "The source tree has {} untracked files; the limit is {MAX_UNTRACKED_FILES}.",
                relative_paths.len()
            ),
            "Ignore generated files or commit the relevant source files before delegating.",
        ));
    }
    let mut copied_bytes = 0_u64;
    for relative in relative_paths {
        let relative_path = safe_relative(&relative)?;
        let source_path = source_root.join(&relative_path);
        let target_path = target_root.join(&relative_path);
        let metadata = fs::symlink_metadata(&source_path).map_err(|cause| {
            io_error(
                "worktree_snapshot_failed",
                format!(
                    "Cannot inspect untracked {}: {cause}",
                    source_path.display()
                ),
                "Inspect the source tree and retry the delegation.",
            )
        })?;
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!("Cannot create {}: {cause}", parent.display()),
                    "Inspect the source tree and retry the delegation.",
                )
            })?;
        }
        if metadata.file_type().is_symlink() {
            let link = fs::read_link(&source_path).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!(
                        "Cannot read untracked symlink {}: {cause}",
                        source_path.display()
                    ),
                    "Remove the symlink or retry after inspecting the source tree.",
                )
            })?;
            let resolved = resolve_link(&source_path, &link)?;
            if !resolved.starts_with(source_root) {
                return Err(worktree_error(
                    "external_untracked_symlink",
                    format!("Untracked symlink points outside the repository: {relative}"),
                    "Remove the symlink or commit a safe project-local representation before delegating.",
                ));
            }
            std::os::unix::fs::symlink(&link, &target_path).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!("Cannot copy untracked symlink {relative}: {cause}"),
                    "Inspect the source tree and retry the delegation.",
                )
            })?;
        } else if metadata.is_file() {
            copied_bytes = copied_bytes.saturating_add(metadata.len());
            if copied_bytes > MAX_UNTRACKED_BYTES {
                return Err(worktree_error(
                    "untracked_files_too_large",
                    "Untracked files exceed the 256 MB snapshot limit.",
                    "Ignore generated assets or commit only the files Opus needs before delegating.",
                ));
            }
            fs::copy(&source_path, &target_path).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!("Cannot copy untracked file {relative}: {cause}"),
                    "Inspect the source tree and retry the delegation.",
                )
            })?;
            fs::set_permissions(
                &target_path,
                fs::Permissions::from_mode(metadata.mode() & 0o777),
            )
            .map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!("Cannot preserve mode for {relative}: {cause}"),
                    "Inspect the source tree and retry the delegation.",
                )
            })?;
        }
    }
    Ok(())
}

fn assert_no_external_symlinks(worktree_path: &Path) -> Result<(), BridgeError> {
    let relative_paths = git_path_list(
        worktree_path,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
        Some(32 * 1024 * 1024),
    )?;
    if relative_paths.len() > MAX_TRACKED_FILES {
        return Err(worktree_error(
            "too_many_snapshot_files",
            format!(
                "The isolated snapshot has {} files; the limit is {MAX_TRACKED_FILES}.",
                relative_paths.len()
            ),
            "Delegate against a narrower repository or remove generated files.",
        ));
    }
    for relative in relative_paths {
        let relative_path = safe_relative(&relative)?;
        let candidate = worktree_path.join(&relative_path);
        let metadata = match fs::symlink_metadata(&candidate) {
            Ok(metadata) => metadata,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => continue,
            Err(cause) => {
                return Err(io_error(
                    "worktree_snapshot_failed",
                    format!(
                        "Cannot inspect snapshot path {}: {cause}",
                        candidate.display()
                    ),
                    "Inspect the isolated worktree and retry the delegation.",
                ));
            }
        };
        if !metadata.file_type().is_symlink() {
            continue;
        }
        let link = fs::read_link(&candidate).map_err(|cause| {
            io_error(
                "worktree_snapshot_failed",
                format!(
                    "Cannot read snapshot symlink {}: {cause}",
                    candidate.display()
                ),
                "Inspect the isolated worktree and retry the delegation.",
            )
        })?;
        let resolved = resolve_link(&candidate, &link)?;
        if !resolved.starts_with(worktree_path) {
            return Err(worktree_error(
                "external_worktree_symlink",
                format!("Snapshot symlink points outside the isolated worktree: {relative}"),
                "Remove or replace the external symlink before delegating.",
            ));
        }
    }
    Ok(())
}

fn update_hash_for_untracked(
    hash: &mut Sha256,
    root: &Path,
    files: &[String],
    label: &str,
) -> Result<(), BridgeError> {
    let mut total_bytes = 0_u64;
    for relative in files {
        let relative_path = safe_relative(relative)?;
        let file_path = root.join(&relative_path);
        let metadata = fs::symlink_metadata(&file_path).map_err(|cause| {
            io_error(
                "worktree_snapshot_failed",
                format!(
                    "Cannot inspect {label} path {}: {cause}",
                    file_path.display()
                ),
                "Inspect the local worktree and retry the delegation.",
            )
        })?;
        hash.update(format!("\0untracked:{relative}:{}\0", metadata.mode()).as_bytes());
        if metadata.file_type().is_symlink() {
            let target = fs::read_link(&file_path).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!(
                        "Cannot read {label} symlink {}: {cause}",
                        file_path.display()
                    ),
                    "Inspect the local worktree and retry the delegation.",
                )
            })?;
            hash.update(target.as_os_str().as_encoded_bytes());
        } else if metadata.is_file() {
            total_bytes = total_bytes.saturating_add(metadata.len());
            if total_bytes > MAX_UNTRACKED_BYTES {
                let (code, message, next) = if label == "source" {
                    (
                        "untracked_files_too_large",
                        "Untracked files exceed the 256 MB snapshot limit.",
                        "Ignore generated assets or commit only the files Opus needs before delegating.",
                    )
                } else {
                    (
                        "worktree_diff_too_large",
                        "Untracked worktree output exceeds the fingerprint limit.",
                        "Ask Opus to produce a smaller change and retry.",
                    )
                };
                return Err(worktree_error(code, message, next));
            }
            let mut file = File::open(&file_path).map_err(|cause| {
                io_error(
                    "worktree_snapshot_failed",
                    format!("Cannot read {label} file {}: {cause}", file_path.display()),
                    "Inspect the local worktree and retry the delegation.",
                )
            })?;
            let mut buffer = [0_u8; 1024 * 1024];
            loop {
                let count = file.read(&mut buffer).map_err(|cause| {
                    io_error(
                        "worktree_snapshot_failed",
                        format!("Cannot read {label} file {}: {cause}", file_path.display()),
                        "Inspect the local worktree and retry the delegation.",
                    )
                })?;
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
        }
    }
    Ok(())
}

fn remove_incomplete_worktree(source_root: &Path, worktree_path: &Path) -> Result<(), BridgeError> {
    let source = source_root.to_string_lossy().into_owned();
    let worktree = worktree_path.to_string_lossy().into_owned();
    git_run(
        &["-C", &source, "worktree", "remove", "--force", &worktree],
        None,
        None,
        &[0],
    )?;
    Ok(())
}

pub(crate) fn assert_managed_worktree_path(
    worktree_path: &Path,
    state_dir: &Path,
) -> Result<(), BridgeError> {
    let expected_root = absolute_lexical(&state_dir.join("worktrees"))?;
    let candidate = absolute_lexical(worktree_path)?;
    let inside = |path: &Path, root: &Path| path != root && path.starts_with(root);
    // The physical location decides when both paths exist: a record written
    // before the state directory moved names the former location, now a
    // symlink to the current one, and a symlink out of the root refuses.
    let managed = match (expected_root.canonicalize(), candidate.canonicalize()) {
        (Ok(root), Ok(real)) => inside(&real, &root),
        _ => inside(&candidate, &expected_root),
    };
    if !managed {
        return Err(worktree_error(
            "unmanaged_worktree",
            format!(
                "Refusing to manage a worktree outside {}.",
                expected_root.display()
            ),
            "Use the exact worktree returned by run_claude_task.",
        ));
    }
    Ok(())
}

fn assert_safe_workspace_id(workspace_id: &str) -> Result<(), BridgeError> {
    let path = Path::new(workspace_id);
    if workspace_id.is_empty()
        || path.is_absolute()
        || path.components().count() != 1
        || path
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(worktree_error(
            "unsafe_worktree_path",
            format!("Refusing unsafe workspace ID: {workspace_id}"),
            "Use the exact workspace ID returned by run_claude_task.",
        ));
    }
    Ok(())
}

pub(crate) fn safe_relative(value: &str) -> Result<PathBuf, BridgeError> {
    let path = Path::new(value);
    if value.is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(worktree_error(
            "unsafe_worktree_path",
            format!("Refusing unsafe repository-relative path: {value}"),
            "Remove malformed paths or symlinks from the working tree before delegating.",
        ));
    }
    Ok(path.to_path_buf())
}

fn resolve_link(path: &Path, link: &Path) -> Result<PathBuf, BridgeError> {
    let parent = path.parent().ok_or_else(|| {
        worktree_error(
            "unsafe_worktree_path",
            "Symlink has no parent directory.",
            "Remove malformed paths or symlinks from the working tree before delegating.",
        )
    })?;
    let joined = if link.is_absolute() {
        link.to_path_buf()
    } else {
        parent.join(link)
    };
    normalize_path(&joined)
}

fn normalize_path(path: &Path) -> Result<PathBuf, BridgeError> {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                result.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    return Err(worktree_error(
                        "unsafe_worktree_path",
                        "Symlink target escapes its root.",
                        "Remove malformed paths or symlinks from the working tree before delegating.",
                    ));
                }
            }
        }
    }
    Ok(result)
}

fn absolute_lexical(path: &Path) -> Result<PathBuf, BridgeError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|cause| {
                io_error(
                    "worktree_state_unavailable",
                    format!("Cannot resolve current directory: {cause}"),
                    "Inspect the local state directory and retry.",
                )
            })?
            .join(path)
    };
    normalize_path(&path)
}

fn canonicalize_path(path: &Path, label: &str) -> Result<PathBuf, BridgeError> {
    path.canonicalize().map_err(|cause| {
        io_error(
            "worktree_path_unavailable",
            format!("Cannot resolve {label} {}: {cause}", path.display()),
            "Inspect the local path and retry the delegation.",
        )
    })
}

fn secure_directory(path: &Path) -> Result<(), BridgeError> {
    let metadata = fs::symlink_metadata(path).map_err(|cause| {
        io_error(
            "worktree_state_unavailable",
            format!("Cannot inspect state directory {}: {cause}", path.display()),
            "Make the local state directory available and retry.",
        )
    })?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(worktree_error(
            "worktree_state_invalid",
            format!("State path {} is not a real directory.", path.display()),
            "Repair the local state directory before delegating.",
        ));
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|cause| {
        io_error(
            "worktree_state_unavailable",
            format!("Cannot secure state directory {}: {cause}", path.display()),
            "Make the local state directory writable and retry.",
        )
    })
}

pub(crate) fn git_path_list(
    cwd: &Path,
    args: &[&str],
    max_bytes: Option<usize>,
) -> Result<Vec<String>, BridgeError> {
    let output = git_bytes(cwd, args, None, max_bytes)?;
    output
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| {
            String::from_utf8(part.to_vec()).map_err(|cause| {
                worktree_error(
                    "git_worktree_command_failed",
                    format!("Git returned a non-UTF-8 path: {cause}"),
                    "Inspect the repository state and retry the delegation.",
                )
            })
        })
        .collect()
}

fn git_text(cwd: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, BridgeError> {
    let output = git_bytes(cwd, args, input, None)?;
    Ok(String::from_utf8_lossy(&output).trim().to_owned())
}

fn git_bytes(
    cwd: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    max_bytes: Option<usize>,
) -> Result<Vec<u8>, BridgeError> {
    let cwd_text = cwd.to_string_lossy().into_owned();
    let mut full = vec!["-C".to_owned(), cwd_text];
    full.extend(args.iter().map(|arg| (*arg).to_owned()));
    git_run(
        &full.iter().map(String::as_str).collect::<Vec<_>>(),
        input,
        max_bytes,
        &[0],
    )
    .map(|result| result.stdout)
}

fn git_raw(
    args: &[&str],
    input: Option<&[u8]>,
    max_bytes: Option<usize>,
    allowed: &[i32],
) -> Result<GitResult, BridgeError> {
    git_run(args, input, max_bytes, allowed)
}

fn git_run(
    args: &[&str],
    input: Option<&[u8]>,
    max_bytes: Option<usize>,
    allowed: &[i32],
) -> Result<GitResult, BridgeError> {
    git_run_with_configs_and_env(args, input, max_bytes, allowed, &[])
}

fn git_run_with_configs(
    cwd: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    allowed: &[i32],
    configs: &[&str],
) -> Result<GitResult, BridgeError> {
    let cwd_text = cwd.to_string_lossy().into_owned();
    let mut full = Vec::with_capacity(2 + configs.len() * 2 + args.len());
    full.push("-C".to_owned());
    full.push(cwd_text);
    for config in configs {
        full.push("-c".to_owned());
        full.push((*config).to_owned());
    }
    full.extend(args.iter().map(|arg| (*arg).to_owned()));
    git_run(
        &full.iter().map(String::as_str).collect::<Vec<_>>(),
        input,
        None,
        allowed,
    )
}

fn git_run_with_configs_and_env(
    args: &[&str],
    input: Option<&[u8]>,
    max_bytes: Option<usize>,
    allowed: &[i32],
    _configs: &[&str],
) -> Result<GitResult, BridgeError> {
    let mut prefix_length = 0;
    while matches!(args.get(prefix_length), Some(&"-C" | &"-c" | &"--git-dir")) {
        prefix_length += 2;
    }
    let mut command =
        crate::trusted_git::command_with_prefix(&args[..prefix_length]).map_err(|cause| {
            worktree_error(
                "unsafe_git_configuration",
                cause,
                "Use a source repository without configured content filters.",
            )
        })?;
    command.args(&args[prefix_length..]);
    if input.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|cause| {
        io_error(
            "git_worktree_command_failed",
            format!("Cannot start Git: {cause}"),
            "Inspect the local Git installation and retry the delegation.",
        )
    })?;
    if let Some(input) = input {
        child
            .stdin
            .take()
            .ok_or_else(|| {
                worktree_error(
                    "git_worktree_command_failed",
                    "Git stdin was not available.",
                    "Inspect the local Git installation and retry the delegation.",
                )
            })?
            .write_all(input)
            .map_err(|cause| {
                io_error(
                    "git_worktree_command_failed",
                    format!("Cannot write Git input: {cause}"),
                    "Inspect the repository state and retry the delegation.",
                )
            })?;
    }
    let output = child.wait_with_output().map_err(|cause| {
        io_error(
            "git_worktree_command_failed",
            format!("Cannot wait for Git: {cause}"),
            "Inspect the repository state and retry the delegation.",
        )
    })?;
    let output_bytes = output.stdout.len().saturating_add(output.stderr.len());
    let limit = max_bytes.unwrap_or(MAX_GIT_OUTPUT_BYTES);
    if output_bytes > limit {
        return Err(worktree_error(
            "worktree_snapshot_too_large",
            format!(
                "Git output exceeded the {} MB bridge limit.",
                limit / (1024 * 1024)
            ),
            "Narrow the working tree or commit large generated changes before delegating.",
        ));
    }
    let exit_code = output.status.code().unwrap_or(-1);
    if !allowed.contains(&exit_code) {
        return Err(BridgeError::with_detail_values(
            "git_worktree_command_failed",
            format!("Git command failed: git {}", args.join(" ")),
            "Inspect the repository state, resolve worktree or index errors, and retry.",
            [
                ("exit_code", json!(exit_code)),
                (
                    "stderr",
                    json!(
                        String::from_utf8_lossy(&output.stderr)
                            .trim()
                            .chars()
                            .take(2_000)
                            .collect::<String>()
                    ),
                ),
            ],
        ));
    }
    Ok(GitResult {
        stdout: output.stdout,
        exit_code,
    })
}

fn worktree_error(
    code: impl Into<String>,
    message: impl Into<String>,
    next_action: impl Into<String>,
) -> BridgeError {
    BridgeError::new(code, message, next_action)
}

fn io_error(
    code: impl Into<String>,
    message: impl Into<String>,
    next_action: impl Into<String>,
) -> BridgeError {
    BridgeError::new(code, message, next_action)
}

#[cfg(test)]
mod managed_path_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_moved_state_directory_keeps_its_records_managed_but_not_an_escape() {
        let base = tempfile::tempdir().expect("tempdir");
        let current = base.path().join("scalens-bridge");
        let worktree = current.join("worktrees").join("job");
        fs::create_dir_all(&worktree).expect("worktree");
        let legacy = base.path().join("delegate-to-opus");
        std::os::unix::fs::symlink(&current, &legacy).expect("legacy link");

        assert!(assert_managed_worktree_path(&worktree, &current).is_ok());
        let recorded = legacy.join("worktrees").join("job");
        assert!(
            assert_managed_worktree_path(&recorded, &current).is_ok(),
            "a record naming the former location is the same worktree"
        );

        let outside = base.path().join("elsewhere");
        fs::create_dir_all(&outside).expect("outside");
        let escape = current.join("worktrees").join("escape");
        std::os::unix::fs::symlink(&outside, &escape).expect("escape link");
        let refused = assert_managed_worktree_path(&escape, &current).expect_err("escape");
        assert_eq!(refused.code, "unmanaged_worktree");
        let root = assert_managed_worktree_path(&current.join("worktrees"), &current)
            .expect_err("the root itself");
        assert_eq!(root.code, "unmanaged_worktree");
    }
}

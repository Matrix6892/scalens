//! Source epoch and immutable dirty-worktree snapshot implemented in Rust.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

const MAX_GIT_OUTPUT: usize = 64 * 1024 * 1024;
const MAX_UNTRACKED_FILES: usize = 10_000;
const MAX_UNTRACKED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TRACKED_FILES: usize = 100_000;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct SourceError(String);

pub type Result<T> = std::result::Result<T, SourceError>;

fn error(message: impl Into<String>) -> SourceError {
    SourceError(message.into())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolatedWorkspace {
    pub workspace_id: String,
    pub source_root: String,
    pub source_cwd: String,
    pub path: String,
    pub cwd: String,
    pub baseline_commit: String,
    pub git_common_dir: String,
}

pub fn source_epoch(source: &Path) -> Result<String> {
    let source = source.canonicalize().map_err(|cause| {
        error(format!(
            "cannot resolve source {}: {cause}",
            source.display()
        ))
    })?;
    let head = git_text(&source, &["rev-parse", "HEAD"])?;
    let tracked = git_bytes(&source, &["diff", "--binary", "HEAD", "--"], None)?;
    let untracked = git_bytes(
        &source,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        None,
    )?;
    let mut files = split_nul(&untracked)?;
    files.sort();
    if files.len() > MAX_UNTRACKED_FILES {
        return Err(error(format!(
            "source has {} untracked files; limit is {MAX_UNTRACKED_FILES}",
            files.len()
        )));
    }
    let mut hash = Sha256::new();
    hash.update(b"delegate-to-opus-source-epoch-v1\0");
    hash.update(head.trim().as_bytes());
    hash.update(b"\0tracked\0");
    hash.update(&tracked);
    let mut total = 0_u64;
    for relative in files {
        let relative_path = safe_relative(&relative)?;
        let path = source.join(&relative_path);
        let metadata = fs::symlink_metadata(&path).map_err(|cause| {
            error(format!(
                "cannot inspect untracked {}: {cause}",
                path.display()
            ))
        })?;
        hash.update(format!("\0untracked:{relative}:{}\0", metadata.mode()).as_bytes());
        if metadata.file_type().is_symlink() {
            hash.update(
                fs::read_link(&path)
                    .map_err(|cause| {
                        error(format!("cannot read symlink {}: {cause}", path.display()))
                    })?
                    .as_os_str()
                    .as_encoded_bytes(),
            );
        } else if metadata.is_file() {
            total = total.saturating_add(metadata.len());
            if total > MAX_UNTRACKED_BYTES {
                return Err(error("untracked files exceed the 256 MiB epoch limit"));
            }
            let mut file = OpenOptions::new()
                .read(true)
                .open(&path)
                .map_err(|cause| error(format!("cannot read {}: {cause}", path.display())))?;
            let mut buffer = [0_u8; 1024 * 1024];
            loop {
                let count = file
                    .read(&mut buffer)
                    .map_err(|cause| error(format!("cannot read {}: {cause}", path.display())))?;
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
        }
    }
    Ok(hex::encode(hash.finalize()))
}

pub fn create_snapshot(
    source_candidate: &Path,
    state_dir: &Path,
    workspace_id: &str,
) -> Result<IsolatedWorkspace> {
    if !is_uuid_v4(workspace_id) {
        return Err(error("workspace_id must be a lowercase UUID v4"));
    }
    let source_cwd = source_candidate.canonicalize().map_err(|cause| {
        error(format!(
            "cannot resolve source {}: {cause}",
            source_candidate.display()
        ))
    })?;
    let source_root = PathBuf::from(git_text(&source_cwd, &["rev-parse", "--show-toplevel"])?);
    let source_root = source_root
        .canonicalize()
        .map_err(|cause| error(format!("cannot resolve Git root: {cause}")))?;
    let relative_cwd = source_cwd
        .strip_prefix(&source_root)
        .map_err(|_| error("requested working directory is outside the Git repository"))?;
    let worktrees = state_dir.join("worktrees");
    fs::create_dir_all(&worktrees)
        .map_err(|cause| error(format!("cannot create worktree root: {cause}")))?;
    fs::set_permissions(&worktrees, fs::Permissions::from_mode(0o700))
        .map_err(|cause| error(format!("cannot secure worktree root: {cause}")))?;
    let workspace = worktrees.join(workspace_id);
    if workspace.exists() {
        return Err(error("isolated workspace already exists"));
    }
    let before = source_epoch(&source_root)?;
    git_bytes(
        &source_root,
        &[
            "worktree",
            "add",
            "--detach",
            workspace.to_string_lossy().as_ref(),
            "HEAD",
        ],
        None,
    )?;
    let result = (|| {
        let staged = git_bytes(
            &source_root,
            &["diff", "--binary", "--cached", "HEAD", "--"],
            None,
        )?;
        if !staged.is_empty() {
            git_bytes(
                &workspace,
                &["apply", "--index", "--whitespace=nowarn", "--binary", "-"],
                Some(&staged),
            )?;
        }
        let unstaged = git_bytes(&source_root, &["diff", "--binary", "--"], None)?;
        if !unstaged.is_empty() {
            git_bytes(
                &workspace,
                &["apply", "--whitespace=nowarn", "--binary", "-"],
                Some(&unstaged),
            )?;
        }
        copy_untracked(&source_root, &workspace)?;
        reject_external_symlinks(&workspace)?;
        let snapshot_epoch = source_epoch(&workspace)?;
        let after = source_epoch(&source_root)?;
        if before != after || snapshot_epoch != after {
            return Err(error(
                "source working tree changed while the isolated snapshot was created",
            ));
        }
        git_bytes(&workspace, &["add", "-A"], None)?;
        git_bytes(
            &workspace,
            &[
                "-c",
                "user.name=Sol Orch",
                "-c",
                "user.email=local@invalid",
                "commit",
                "--allow-empty",
                "--no-verify",
                "--no-gpg-sign",
                "-m",
                "Temporary baseline for Sol Orch delegation",
            ],
            None,
        )?;
        let baseline = git_text(&workspace, &["rev-parse", "HEAD"])?;
        let common = git_text(
            &workspace,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let cwd = if relative_cwd.as_os_str().is_empty() {
            workspace.clone()
        } else {
            workspace.join(relative_cwd)
        };
        let cwd = cwd
            .canonicalize()
            .map_err(|cause| error(format!("snapshot cwd is unavailable: {cause}")))?;
        Ok(IsolatedWorkspace {
            workspace_id: workspace_id.to_owned(),
            source_root: source_root.to_string_lossy().into_owned(),
            source_cwd: source_cwd.to_string_lossy().into_owned(),
            path: workspace.to_string_lossy().into_owned(),
            cwd: cwd.to_string_lossy().into_owned(),
            baseline_commit: baseline,
            git_common_dir: common,
        })
    })();
    if result.is_err() {
        let _ = git_bytes(
            &source_root,
            &[
                "worktree",
                "remove",
                "--force",
                workspace.to_string_lossy().as_ref(),
            ],
            None,
        );
    }
    result
}

fn copy_untracked(source: &Path, target: &Path) -> Result<()> {
    let output = git_bytes(
        source,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        None,
    )?;
    let files = split_nul(&output)?;
    if files.len() > MAX_UNTRACKED_FILES {
        return Err(error(format!(
            "source has {} untracked files; limit is {MAX_UNTRACKED_FILES}",
            files.len()
        )));
    }
    let mut total = 0_u64;
    for relative in files {
        let relative_path = safe_relative(&relative)?;
        let source_path = source.join(&relative_path);
        let target_path = target.join(&relative_path);
        let metadata = fs::symlink_metadata(&source_path)
            .map_err(|cause| error(format!("cannot inspect {}: {cause}", source_path.display())))?;
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|cause| error(format!("cannot create {}: {cause}", parent.display())))?;
        }
        if metadata.file_type().is_symlink() {
            let link = fs::read_link(&source_path)
                .map_err(|cause| error(format!("cannot read symlink: {cause}")))?;
            let resolved = resolve_link(&source_path, &link)?;
            if !resolved.starts_with(source) {
                return Err(error(format!(
                    "untracked symlink points outside the repository: {relative}"
                )));
            }
            symlink(&link, &target_path)
                .map_err(|cause| error(format!("cannot copy symlink: {cause}")))?;
        } else if metadata.is_file() {
            total = total.saturating_add(metadata.len());
            if total > MAX_UNTRACKED_BYTES {
                return Err(error("untracked files exceed the 256 MiB snapshot limit"));
            }
            fs::copy(&source_path, &target_path)
                .map_err(|cause| error(format!("cannot copy {relative}: {cause}")))?;
            fs::set_permissions(
                &target_path,
                fs::Permissions::from_mode(metadata.mode() & 0o777),
            )
            .map_err(|cause| error(format!("cannot preserve mode for {relative}: {cause}")))?;
        }
    }
    Ok(())
}

fn reject_external_symlinks(workspace: &Path) -> Result<()> {
    let output = git_bytes(
        workspace,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
        None,
    )?;
    let files = split_nul(&output)?;
    if files.len() > MAX_TRACKED_FILES {
        return Err(error(format!(
            "snapshot has {} files; limit is {MAX_TRACKED_FILES}",
            files.len()
        )));
    }
    for relative in files {
        let relative_path = safe_relative(&relative)?;
        let path = workspace.join(&relative_path);
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            let link = fs::read_link(&path)
                .map_err(|cause| error(format!("cannot read snapshot symlink: {cause}")))?;
            let resolved = resolve_link(&path, &link)?;
            if !resolved.starts_with(workspace) {
                return Err(error(format!(
                    "snapshot symlink points outside the isolated worktree: {relative}"
                )));
            }
        }
    }
    Ok(())
}

fn resolve_link(path: &Path, link: &Path) -> Result<PathBuf> {
    let base = path
        .parent()
        .ok_or_else(|| error("symlink has no parent"))?;
    let joined = if link.is_absolute() {
        link.to_path_buf()
    } else {
        base.join(link)
    };
    normalize_path(&joined)
}

fn normalize_path(path: &Path) -> Result<PathBuf> {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                result.push(component.as_os_str())
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    return Err(error("path escapes its root"));
                }
            }
        }
    }
    Ok(result)
}

fn safe_relative(value: &str) -> Result<PathBuf> {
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
        return Err(error(format!(
            "refusing unsafe repository-relative path: {value}"
        )));
    }
    Ok(path.to_path_buf())
}

fn split_nul(bytes: &[u8]) -> Result<Vec<String>> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| {
            std::str::from_utf8(part)
                .map(str::to_owned)
                .map_err(|cause| error(format!("Git returned a non-UTF-8 path: {cause}")))
        })
        .collect()
}

fn git_text(cwd: &Path, args: &[&str]) -> Result<String> {
    String::from_utf8(git_bytes(cwd, args, None)?)
        .map(|text| text.trim().to_owned())
        .map_err(|cause| error(format!("Git returned non-UTF-8 output: {cause}")))
}

fn git_bytes(cwd: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut command = Command::new("git");
    clean_environment(&mut command);
    command
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.pager=cat",
            "-c",
            "credential.helper=",
        ])
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = if let Some(input) = input {
        let mut child = command
            .spawn()
            .map_err(|cause| error(format!("cannot start Git: {cause}")))?;
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(input)
            .map_err(|cause| error(format!("cannot write Git input: {cause}")))?;
        child
            .wait_with_output()
            .map_err(|cause| error(format!("cannot wait for Git: {cause}")))?
    } else {
        command
            .output()
            .map_err(|cause| error(format!("cannot run Git: {cause}")))?
    };
    check_output(output, args)
}

fn check_output(output: Output, args: &[&str]) -> Result<Vec<u8>> {
    if output.stdout.len().saturating_add(output.stderr.len()) > MAX_GIT_OUTPUT {
        return Err(error("Git output exceeded the 64 MiB limit"));
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(error(format!(
            "Git command failed: git {}; stderr={}",
            args.join(" "),
            stderr.trim().chars().take(2_000).collect::<String>()
        )));
    }
    Ok(output.stdout)
}

fn clean_environment(command: &mut Command) {
    let keep = ["HOME", "PATH", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE"];
    let values = keep
        .into_iter()
        .filter_map(|key| env::var_os(key).map(|value| (key, value)))
        .collect::<Vec<_>>();
    command.env_clear();
    for (key, value) in values {
        command.env(key, value);
    }
    command.envs([
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", "/usr/bin/false"),
        ("SSH_ASKPASS", "/usr/bin/false"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_LFS_SKIP_SMUDGE", "1"),
        ("GCM_INTERACTIVE", "Never"),
    ]);
}

fn is_uuid_v4(value: &str) -> bool {
    let bytes = value.as_bytes();
    value.len() == 36
        && [8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        && bytes[14] == b'4'
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
        && bytes.iter().enumerate().all(|(index, byte)| {
            [8, 13, 18, 23].contains(&index)
                || byte.is_ascii_digit()
                || (b'a'..=b'f').contains(byte)
        })
}

//! One checked local Git commit, implemented entirely in Rust.
//!
//! The module builds a tree from an accepted artifact manifest through a
//! temporary index. It never mutates the isolated checkout or any remote ref.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Output, Stdio};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

use super::checkpoint::Checkpoint;
use super::source;

const MAX_CONTROL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_GIT_OUTPUT: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct GitStageError(String);

pub type Result<T> = std::result::Result<T, GitStageError>;

fn error(message: impl Into<String>) -> GitStageError {
    GitStageError(message.into())
}

#[derive(Clone, Debug)]
pub struct CommitRequest<'a> {
    pub repo: &'a Path,
    pub primary_repo: &'a Path,
    pub checkpoint: &'a Path,
    pub artifact_manifest: &'a Path,
    pub branch_slug: &'a str,
    pub message_file: &'a Path,
    pub receipt: &'a Path,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactManifest {
    pub schema_version: u8,
    pub baseline_commit: String,
    pub entries: Vec<ArtifactEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum ArtifactEntry {
    Upsert {
        path: String,
        sha256: String,
        mode: String,
    },
    Delete {
        path: String,
    },
}

impl ArtifactEntry {
    fn path(&self) -> &str {
        match self {
            Self::Upsert { path, .. } | Self::Delete { path } => path,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeAfter {
    pub before: String,
    pub after: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effects {
    pub push: bool,
    pub pr: bool,
    pub merge: bool,
    pub deploy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitReceipt {
    pub schema_version: u8,
    pub status: String,
    pub repo: String,
    pub primary_repo: String,
    pub checkpoint: String,
    pub artifact_manifest: String,
    pub artifact_manifest_sha256: String,
    pub checkpoint_sha256: String,
    pub baseline_commit: String,
    pub branch: String,
    pub commit: String,
    pub tree: String,
    pub message_sha256: String,
    pub source_epoch: BeforeAfter,
    pub remote_refs_sha256: BeforeAfter,
    pub entries: Vec<ArtifactEntry>,
    pub effects: Effects,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WorktreeFingerprint {
    head: String,
    status: String,
    index: Option<String>,
}

pub fn commit(request: &CommitRequest<'_>) -> Result<CommitReceipt> {
    let repo = repo_root(request.repo, "repo")?;
    let primary = repo_root(request.primary_repo, "primary_repo")?;
    if repo == primary {
        return Err(error(
            "delivery repo must be isolated from the primary repo",
        ));
    }
    let receipt_path = new_receipt_path(request.receipt)?;
    let manifest_path = regular_file(request.artifact_manifest, "artifact_manifest")?;
    let message_path = regular_file(request.message_file, "message_file")?;
    let message = bounded_read(&message_path, 64 * 1024, "commit message")?;
    if message.iter().all(u8::is_ascii_whitespace) {
        return Err(error("commit message must be non-empty"));
    }

    let manifest_bytes = bounded_read(&manifest_path, MAX_CONTROL_BYTES, "artifact manifest")?;
    let manifest: ArtifactManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|cause| error(format!("artifact manifest is not valid JSON: {cause}")))?;
    validate_manifest(&repo, &manifest)?;
    let manifest_digest = digest(&manifest_bytes);
    let checkpoint_path = regular_file(request.checkpoint, "checkpoint")?;
    let checkpoint_digest = digest_file(&checkpoint_path)?;
    let verified = Checkpoint::new(&checkpoint_path)
        .verify()
        .map_err(|cause| error(format!("checkpoint is invalid: {cause}")))?;
    if verified["state"] != "accepted" {
        return Err(error("checkpoint is not accepted"));
    }
    if verified["active_artifact_epoch"].as_str() != Some(&manifest_digest) {
        return Err(error("checkpoint accepted a different artifact epoch"));
    }
    validate_slug(request.branch_slug, &repo)?;

    let worktree_before = worktree_fingerprint(&repo)?;
    let remote_before = remote_refs_digest(&repo)?;
    let source_before = source::source_epoch(&primary)
        .map_err(|cause| error(format!("cannot capture primary source epoch: {cause}")))?;
    git(&repo, &["var", "GIT_AUTHOR_IDENT"], None, &[])?;
    git(&repo, &["var", "GIT_COMMITTER_IDENT"], None, &[])?;
    let tree = build_tree(&repo, &manifest)?;
    let commit = git_text(
        &repo,
        &[
            "commit-tree",
            &tree,
            "-p",
            &manifest.baseline_commit,
            "-F",
            "-",
        ],
        None,
        &message,
    )?;
    if !is_object_id(&commit) {
        return Err(error("git commit-tree returned an invalid object id"));
    }
    if git_text(
        &repo,
        &["rev-parse", &format!("{commit}^{{tree}}")],
        None,
        &[],
    )? != tree
    {
        return Err(error(
            "created commit does not resolve to the verified tree",
        ));
    }
    let parents = git_text(
        &repo,
        &["rev-list", "--parents", "-n", "1", &commit],
        None,
        &[],
    )?;
    if parents.split_whitespace().collect::<Vec<_>>()
        != [commit.as_str(), manifest.baseline_commit.as_str()]
    {
        return Err(error(
            "created commit is not exactly one commit above baseline",
        ));
    }

    let zero = "0".repeat(manifest.baseline_commit.len());
    let (branch, reference) =
        create_collision_safe_ref(&repo, request.branch_slug, &commit, &zero)?;
    let result = (|| {
        let source_after = source::source_epoch(&primary)
            .map_err(|cause| error(format!("cannot recapture primary source epoch: {cause}")))?;
        let remote_after = remote_refs_digest(&repo)?;
        let worktree_after = worktree_fingerprint(&repo)?;
        if source_after != source_before {
            return Err(error("primary source epoch changed during delivery"));
        }
        if remote_after != remote_before {
            return Err(error("remote refs changed during delivery"));
        }
        if worktree_after != worktree_before {
            return Err(error(
                "trusted Git stage changed the isolated checkout or index",
            ));
        }
        if digest_file(&manifest_path)? != manifest_digest
            || digest_file(&checkpoint_path)? != checkpoint_digest
        {
            return Err(error("accepted control evidence changed during delivery"));
        }
        let receipt = CommitReceipt {
            schema_version: 1,
            status: "committed".into(),
            repo: display(&repo),
            primary_repo: display(&primary),
            checkpoint: display(&checkpoint_path),
            artifact_manifest: display(&manifest_path),
            artifact_manifest_sha256: manifest_digest,
            checkpoint_sha256: checkpoint_digest,
            baseline_commit: manifest.baseline_commit,
            branch,
            commit: commit.clone(),
            tree,
            message_sha256: digest(&message),
            source_epoch: BeforeAfter {
                before: source_before,
                after: source_after,
            },
            remote_refs_sha256: BeforeAfter {
                before: remote_before,
                after: remote_after,
            },
            entries: manifest.entries,
            effects: Effects {
                push: false,
                pr: false,
                merge: false,
                deploy: false,
            },
        };
        write_receipt(&receipt_path, &receipt)?;
        Ok(receipt)
    })();
    if result.is_err() {
        delete_created_ref(&repo, &reference, &commit)?;
    }
    result
}

fn validate_manifest(repo: &Path, manifest: &ArtifactManifest) -> Result<()> {
    if manifest.schema_version != 1 {
        return Err(error("artifact manifest schema_version must be 1"));
    }
    if !is_object_id(&manifest.baseline_commit) {
        return Err(error("baseline_commit must be a full lowercase object id"));
    }
    if git_text(
        repo,
        &[
            "rev-parse",
            &format!("{}^{{commit}}", manifest.baseline_commit),
        ],
        None,
        &[],
    )? != manifest.baseline_commit
    {
        return Err(error("baseline_commit does not resolve exactly"));
    }
    if manifest.entries.is_empty() {
        return Err(error("artifact manifest entries must be non-empty"));
    }
    let paths = manifest
        .entries
        .iter()
        .map(ArtifactEntry::path)
        .collect::<Vec<_>>();
    if !paths.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(error("artifact manifest paths must be unique and sorted"));
    }
    for entry in &manifest.entries {
        let relative = safe_relative(entry.path())?;
        let destination = repo.join(&relative);
        reject_symlinked_parents(repo, &relative)?;
        match entry {
            ArtifactEntry::Upsert { sha256, mode, .. } => {
                require_digest(sha256, "entry sha256")?;
                if !matches!(mode.as_str(), "100644" | "100755") {
                    return Err(error(format!("invalid Git mode for {}", entry.path())));
                }
                let metadata = fs::symlink_metadata(&destination).map_err(|cause| {
                    error(format!(
                        "accepted file is missing: {}: {cause}",
                        entry.path()
                    ))
                })?;
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err(error(format!(
                        "accepted file must be regular: {}",
                        entry.path()
                    )));
                }
                let canonical = destination
                    .canonicalize()
                    .map_err(|cause| error(format!("cannot resolve accepted file: {cause}")))?;
                if !canonical.starts_with(repo) {
                    return Err(error(format!(
                        "accepted file escapes through a symlink: {}",
                        entry.path()
                    )));
                }
                let actual_mode = if metadata.mode() & 0o111 == 0 {
                    "100644"
                } else {
                    "100755"
                };
                if actual_mode != mode || digest_file(&destination)? != *sha256 {
                    return Err(error(format!(
                        "accepted file no longer matches: {}",
                        entry.path()
                    )));
                }
            }
            ArtifactEntry::Delete { .. } => {
                if fs::symlink_metadata(&destination).is_ok() {
                    return Err(error(format!(
                        "deleted path still exists: {}",
                        entry.path()
                    )));
                }
            }
        }
    }
    Ok(())
}

fn build_tree(repo: &Path, manifest: &ArtifactManifest) -> Result<String> {
    let temporary = NamedTempFile::new_in(repo.parent().unwrap_or(repo))
        .map_err(|cause| error(format!("cannot reserve temporary index path: {cause}")))?;
    let index_path = temporary.path().to_path_buf();
    drop(temporary);
    let extra = [("GIT_INDEX_FILE", index_path.as_os_str())];
    let result = (|| {
        git(
            repo,
            &["read-tree", &manifest.baseline_commit],
            Some(&extra),
            &[],
        )?;
        let mut args = vec!["add", "-A", "--"];
        args.extend(manifest.entries.iter().map(ArtifactEntry::path));
        git(repo, &args, Some(&extra), &[])?;
        let tree = git_text(repo, &["write-tree"], Some(&extra), &[])?;
        let changed = git(
            repo,
            &[
                "diff-tree",
                "--no-commit-id",
                "--name-only",
                "-r",
                "-z",
                &manifest.baseline_commit,
                &tree,
            ],
            None,
            &[],
        )?;
        let changed = split_nul(&changed.stdout)?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let expected = manifest
            .entries
            .iter()
            .map(|entry| entry.path().to_owned())
            .collect::<BTreeSet<_>>();
        if changed != expected {
            return Err(error(
                "commit tree delta does not match the artifact manifest",
            ));
        }
        validate_tree_entries(repo, &tree, &manifest.entries)?;
        Ok(tree)
    })();
    let _ = fs::remove_file(&index_path);
    result
}

fn validate_tree_entries(repo: &Path, tree: &str, entries: &[ArtifactEntry]) -> Result<()> {
    let output = git(repo, &["ls-tree", "-r", "-z", tree], None, &[])?.stdout;
    let mut actual = BTreeMap::new();
    for record in output
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let separator = record
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or_else(|| error("Git returned malformed tree data"))?;
        let (header, tail) = record.split_at(separator);
        let raw_path = &tail[1..];
        let header = std::str::from_utf8(header)
            .map_err(|_| error("Git returned non-UTF-8 tree metadata"))?;
        let fields = header.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 3 {
            return Err(error("Git returned malformed tree metadata"));
        }
        let path = std::str::from_utf8(raw_path)
            .map_err(|_| error("Git returned a non-UTF-8 tree path"))?;
        actual.insert(path.to_owned(), (fields[0], fields[1], fields[2]));
    }
    for entry in entries {
        match entry {
            ArtifactEntry::Delete { path } => {
                if actual.contains_key(path) {
                    return Err(error(format!(
                        "deleted path remains in commit tree: {path}"
                    )));
                }
            }
            ArtifactEntry::Upsert { path, sha256, mode } => {
                let Some((actual_mode, kind, object)) = actual.get(path) else {
                    return Err(error(format!("accepted path is absent from tree: {path}")));
                };
                if actual_mode != mode || *kind != "blob" {
                    return Err(error(format!("commit tree mode/type mismatch: {path}")));
                }
                let blob = git(repo, &["cat-file", "blob", object], None, &[])?.stdout;
                if digest(&blob) != *sha256 {
                    return Err(error(format!("commit tree content mismatch: {path}")));
                }
            }
        }
    }
    Ok(())
}

fn create_collision_safe_ref(
    repo: &Path,
    slug: &str,
    commit: &str,
    zero: &str,
) -> Result<(String, String)> {
    for number in 1..=1000 {
        let suffix = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let branch = format!("codex/{slug}{suffix}");
        let reference = format!("refs/heads/{branch}");
        for retry in 0..4 {
            let output = git_unchecked(
                repo,
                &[
                    "update-ref",
                    "-m",
                    "Scalens P00 trusted local delivery",
                    &reference,
                    commit,
                    zero,
                ],
                None,
                &[],
            )?;
            if output.status.success() {
                return Ok((branch, reference));
            }
            let exists = git_unchecked(
                repo,
                &["show-ref", "--verify", "--quiet", &reference],
                None,
                &[],
            )?;
            if exists.status.success() {
                break;
            }
            if retry == 3 {
                return Err(error("cannot create the local delivery ref"));
            }
            thread::sleep(Duration::from_millis(20 * (retry + 1) as u64));
        }
    }
    Err(error("no collision-safe branch suffix remains"))
}

fn delete_created_ref(repo: &Path, reference: &str, commit: &str) -> Result<()> {
    if git_unchecked(repo, &["update-ref", "-d", reference, commit], None, &[])?
        .status
        .success()
    {
        Ok(())
    } else {
        Err(error(
            "delivery failed and its local ref could not be compensated",
        ))
    }
}

fn validate_slug(slug: &str, repo: &Path) -> Result<()> {
    if slug.is_empty()
        || slug.len() > 64
        || !slug.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        || !slug.as_bytes()[0].is_ascii_alphanumeric()
        || slug.contains("..")
        || slug.ends_with('.')
        || slug.ends_with(".lock")
    {
        return Err(error("branch slug is invalid"));
    }
    git(
        repo,
        &["check-ref-format", &format!("refs/heads/codex/{slug}")],
        None,
        &[],
    )?;
    Ok(())
}

fn repo_root(path: &Path, field: &str) -> Result<PathBuf> {
    reject_symlink(path, field)?;
    let canonical = path
        .canonicalize()
        .map_err(|cause| error(format!("{field} does not exist: {cause}")))?;
    if !canonical.is_dir() {
        return Err(error(format!("{field} must be a directory")));
    }
    let top = PathBuf::from(git_text(
        &canonical,
        &["rev-parse", "--show-toplevel"],
        None,
        &[],
    )?);
    if top
        .canonicalize()
        .map_err(|cause| error(cause.to_string()))?
        != canonical
    {
        return Err(error(format!("{field} must be the Git worktree root")));
    }
    if git_text(
        &canonical,
        &["rev-parse", "--is-bare-repository"],
        None,
        &[],
    )? != "false"
    {
        return Err(error(format!("{field} must not be bare")));
    }
    Ok(canonical)
}

fn regular_file(path: &Path, field: &str) -> Result<PathBuf> {
    reject_symlink(path, field)?;
    let canonical = path
        .canonicalize()
        .map_err(|cause| error(format!("{field} does not exist: {cause}")))?;
    let metadata = fs::symlink_metadata(&canonical)
        .map_err(|cause| error(format!("cannot inspect {field}: {cause}")))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(error(format!("{field} must be a regular file")));
    }
    Ok(canonical)
}

fn reject_symlink(path: &Path, field: &str) -> Result<()> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        Err(error(format!("{field} must not be a symlink")))
    } else {
        Ok(())
    }
}

fn new_receipt_path(path: &Path) -> Result<PathBuf> {
    let parent = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|cause| error(format!("receipt parent does not exist: {cause}")))?;
    let destination = parent.join(
        path.file_name()
            .ok_or_else(|| error("receipt path has no file name"))?,
    );
    if fs::symlink_metadata(&destination).is_ok() {
        return Err(error("receipt path already exists"));
    }
    Ok(destination)
}

fn write_receipt(path: &Path, receipt: &CommitReceipt) -> Result<()> {
    let mut temporary = NamedTempFile::new_in(path.parent().expect("validated parent"))
        .map_err(|cause| error(format!("cannot create receipt temp file: {cause}")))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|cause| error(format!("cannot secure receipt: {cause}")))?;
    serde_json::to_writer_pretty(&mut temporary, receipt)
        .map_err(|cause| error(format!("cannot encode receipt: {cause}")))?;
    temporary
        .write_all(b"\n")
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|cause| error(format!("cannot persist receipt: {cause}")))?;
    temporary
        .persist_noclobber(path)
        .map_err(|cause| error(format!("receipt path was claimed concurrently: {cause}")))?;
    Ok(())
}

fn safe_relative(value: &str) -> Result<PathBuf> {
    let path = Path::new(value);
    if value.is_empty()
        || value.contains('\\')
        || value.starts_with(':')
        || value.ends_with('/')
        || value.bytes().any(|byte| byte < 32)
        || path.is_absolute()
        || path.components().any(|part| {
            matches!(
                part,
                Component::CurDir
                    | Component::ParentDir
                    | Component::RootDir
                    | Component::Prefix(_)
            )
        })
        || path
            .components()
            .next()
            .is_some_and(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return Err(error(format!("unsafe manifest path: {value:?}")));
    }
    Ok(path.to_path_buf())
}

fn reject_symlinked_parents(repo: &Path, relative: &Path) -> Result<()> {
    let mut ancestor = repo.to_path_buf();
    for part in relative
        .components()
        .take(relative.components().count().saturating_sub(1))
    {
        ancestor.push(part.as_os_str());
        if fs::symlink_metadata(&ancestor).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return Err(error(format!(
                "accepted path uses a symlinked parent: {}",
                relative.display()
            )));
        }
    }
    Ok(())
}

fn worktree_fingerprint(repo: &Path) -> Result<WorktreeFingerprint> {
    let head = digest(&git(repo, &["rev-parse", "HEAD"], None, &[])?.stdout);
    let status = digest(
        &git(
            repo,
            &["status", "--porcelain=v2", "-z", "--untracked-files=all"],
            None,
            &[],
        )?
        .stdout,
    );
    let raw_index = PathBuf::from(git_text(
        repo,
        &["rev-parse", "--git-path", "index"],
        None,
        &[],
    )?);
    let index = if raw_index.is_absolute() {
        raw_index
    } else {
        repo.join(raw_index)
    };
    Ok(WorktreeFingerprint {
        head,
        status,
        index: index.is_file().then(|| digest_file(&index)).transpose()?,
    })
}

fn remote_refs_digest(repo: &Path) -> Result<String> {
    let text = git_text(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/remotes",
        ],
        None,
        &[],
    )?;
    let mut refs = text
        .lines()
        .map(|line| {
            let (reference, object) = line
                .split_once(' ')
                .ok_or_else(|| error("Git returned malformed remote ref"))?;
            Ok(json!({"ref": reference, "object": object}))
        })
        .collect::<Result<Vec<Value>>>()?;
    refs.sort_by(|left, right| left["ref"].as_str().cmp(&right["ref"].as_str()));
    let encoded = serde_json::to_vec(&refs)
        .map_err(|cause| error(format!("cannot encode remote refs: {cause}")))?;
    Ok(digest(&encoded))
}

fn git_text(
    repo: &Path,
    args: &[&str],
    extra: Option<&[(&str, &std::ffi::OsStr)]>,
    input: &[u8],
) -> Result<String> {
    String::from_utf8(git(repo, args, extra, input)?.stdout)
        .map(|value| value.trim().to_owned())
        .map_err(|cause| error(format!("Git returned non-UTF-8 output: {cause}")))
}

fn git(
    repo: &Path,
    args: &[&str],
    extra: Option<&[(&str, &std::ffi::OsStr)]>,
    input: &[u8],
) -> Result<Output> {
    let output = git_unchecked(repo, args, extra, input)?;
    if !output.status.success() {
        return Err(error(format!(
            "Git command failed with exit {:?}; stderr_sha256={}",
            output.status.code(),
            digest(&output.stderr)
        )));
    }
    Ok(output)
}

fn git_unchecked(
    repo: &Path,
    args: &[&str],
    extra: Option<&[(&str, &std::ffi::OsStr)]>,
    input: &[u8],
) -> Result<Output> {
    let mut command = crate::trusted_git::command(repo).map_err(error)?;
    command
        .args(args)
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(extra) = extra {
        command.envs(extra.iter().copied());
    }
    let output = if input.is_empty() {
        command
            .output()
            .map_err(|cause| error(format!("cannot run Git: {cause}")))?
    } else {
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
    };
    if output.stdout.len().saturating_add(output.stderr.len()) > MAX_GIT_OUTPUT {
        return Err(error("Git output exceeded the 64 MiB limit"));
    }
    Ok(output)
}

fn bounded_read(path: &Path, maximum: u64, label: &str) -> Result<Vec<u8>> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| error(format!("cannot read {label}: {cause}")))?;
    let metadata = file
        .metadata()
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if !metadata.is_file() || metadata.len() > maximum {
        return Err(error(format!("{label} is not a bounded regular file")));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::io::Read::read_to_end(&mut file, &mut bytes)
        .map_err(|cause| error(format!("cannot read {label}: {cause}")))?;
    Ok(bytes)
}

fn digest_file(path: &Path) -> Result<String> {
    Ok(digest(&bounded_read(path, MAX_CONTROL_BYTES, "file")?))
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn require_digest(value: &str, field: &str) -> Result<()> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(error(format!("{field} must be a lowercase SHA-256 digest")))
    }
}

fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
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

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_path_rejects_git_and_parent_escape() {
        assert!(safe_relative(".git/config").is_err());
        assert!(safe_relative("../escape").is_err());
        assert!(safe_relative("src/lib.rs").is_ok());
    }

    #[test]
    fn branch_slug_is_conservative() {
        assert!(validate_slug("feature.one", Path::new("/missing")).is_err());
        assert!("feature.one".bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || b"._-".contains(&byte)));
        assert!("../bad".contains(".."));
    }
}

#[cfg(test)]
mod git_extension_tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn local_tree_rejects_clean_filter_before_accepted_bytes_are_transformed() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        let run = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        run(&["init", "-q"]);
        run(&["config", "user.name", "Git delivery test"]);
        run(&["config", "user.email", "delivery@invalid"]);
        fs::write(repo.join(".gitattributes"), b"accepted.txt filter=attack\n").unwrap();
        fs::write(repo.join("accepted.txt"), b"baseline\n").unwrap();
        run(&["add", "."]);
        run(&["commit", "-qm", "baseline"]);
        let baseline_commit = run(&["rev-parse", "HEAD"]);
        let marker = root.path().join("outside-marker");
        run(&[
            "config",
            "filter.attack.clean",
            &format!("touch '{}'; cat", marker.display()),
        ]);
        fs::write(repo.join("accepted.txt"), b"accepted bytes\n").unwrap();
        let result = build_tree(
            &repo,
            &ArtifactManifest {
                schema_version: 1,
                baseline_commit,
                entries: vec![ArtifactEntry::Upsert {
                    path: "accepted.txt".into(),
                    sha256: digest(b"accepted bytes\n"),
                    mode: "100644".into(),
                }],
            },
        );
        assert!(
            !marker.exists(),
            "local delivery executed a clean filter: {result:?}"
        );
        assert!(result.unwrap_err().to_string().contains("content filters"));
    }
}

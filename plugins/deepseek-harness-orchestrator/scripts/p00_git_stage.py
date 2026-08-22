#!/usr/bin/env python3
"""Create one checked local P00 commit without touching a checkout or remote."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path, PurePosixPath

import p00_checkpoint as checkpoints


MANIFEST_FIELDS = {"schema_version", "baseline_commit", "entries"}
UPSERT_FIELDS = {"operation", "path", "sha256", "mode"}
DELETE_FIELDS = {"operation", "path"}
RECEIPT_FIELDS = {
    "schema_version", "status", "repo", "primary_repo", "checkpoint",
    "artifact_manifest", "artifact_manifest_sha256", "checkpoint_sha256",
    "baseline_commit", "branch", "commit", "tree",
    "message_sha256", "source_epoch", "remote_refs_sha256", "entries",
    "effects",
}
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
OBJECT_RE = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")
SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
MODES = {"100644", "100755"}
GIT_ENV_KEYS = {
    "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR",
}


class GitStageError(ValueError):
    """A typed trusted-stage failure."""


def _clean_env(extra=None):
    environment = {
        key: value for key, value in os.environ.items() if key not in GIT_ENV_KEYS
    }
    environment["GIT_LITERAL_PATHSPECS"] = "1"
    if extra:
        environment.update(extra)
    return environment


def _run(command, *, env=None, check=True, text=False, input_bytes=None):
    try:
        result = subprocess.run(
            [str(item) for item in command], capture_output=True,
            env=env or _clean_env(), check=False, input=input_bytes,
        )
    except OSError as exc:
        raise GitStageError(f"cannot execute {command[0]}: {exc}") from exc
    if check and result.returncode != 0:
        stderr_digest = hashlib.sha256(result.stderr).hexdigest()
        raise GitStageError(
            f"command failed with exit {result.returncode}; "
            f"stderr_sha256={stderr_digest}"
        )
    if text:
        try:
            return result.stdout.decode("utf-8").strip()
        except UnicodeDecodeError as exc:
            raise GitStageError("command output is not UTF-8") from exc
    return result


def _git(repo, args, *, env=None, check=True, text=False, input_bytes=None):
    return _run(
        ["git", "-C", repo, *args], env=env, check=check, text=text,
        input_bytes=input_bytes,
    )


def _sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def _repo_root(raw_path, field):
    try:
        supplied = Path(raw_path).expanduser()
        if supplied.is_symlink():
            raise GitStageError(f"{field} must not be a symlink")
        canonical = supplied.resolve(strict=True)
    except FileNotFoundError as exc:
        raise GitStageError(f"{field} does not exist") from exc
    if not canonical.is_dir():
        raise GitStageError(f"{field} must be a directory")
    top = _git(canonical, ["rev-parse", "--show-toplevel"], text=True)
    if Path(top).resolve(strict=True) != canonical:
        raise GitStageError(f"{field} must be the Git worktree root")
    if _git(canonical, ["rev-parse", "--is-bare-repository"], text=True) != "false":
        raise GitStageError(f"{field} must not be bare")
    return canonical


def _regular_file(raw_path, field):
    supplied = Path(raw_path).expanduser()
    if not supplied.is_absolute():
        supplied = Path.cwd() / supplied
    try:
        if supplied.is_symlink():
            raise GitStageError(f"{field} must not be a symlink")
        canonical = supplied.resolve(strict=True)
        metadata = os.stat(canonical, follow_symlinks=False)
    except FileNotFoundError as exc:
        raise GitStageError(f"{field} does not exist") from exc
    if not stat.S_ISREG(metadata.st_mode):
        raise GitStageError(f"{field} must be a regular file")
    return canonical


def _safe_relative_path(value):
    if not isinstance(value, str) or not value:
        raise GitStageError("manifest path must be a non-empty string")
    if ("\\" in value or "\x00" in value or any(ord(char) < 32 for char in value)
            or value.startswith(":") or value.endswith("/")):
        raise GitStageError(f"unsafe manifest path: {value!r}")
    path = PurePosixPath(value)
    if path.is_absolute() or any(part in ("", ".", "..") for part in path.parts):
        raise GitStageError(f"unsafe manifest path: {value!r}")
    if path.parts[0].lower() == ".git":
        raise GitStageError("manifest cannot address Git metadata")
    return value


def _load_manifest(path, repo):
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise GitStageError(f"artifact manifest is not valid JSON: {exc}") from exc
    if not isinstance(manifest, dict) or set(manifest) != MANIFEST_FIELDS:
        raise GitStageError("artifact manifest has unknown or missing fields")
    if manifest.get("schema_version") != 1 or isinstance(
            manifest.get("schema_version"), bool):
        raise GitStageError("artifact manifest schema_version must be 1")
    baseline = manifest.get("baseline_commit")
    if not isinstance(baseline, str) or not OBJECT_RE.fullmatch(baseline):
        raise GitStageError("baseline_commit must be a full lowercase object id")
    resolved = _git(repo, ["rev-parse", f"{baseline}^{{commit}}"], text=True)
    if resolved != baseline:
        raise GitStageError("baseline_commit does not resolve exactly")

    raw_entries = manifest.get("entries")
    if not isinstance(raw_entries, list) or not raw_entries:
        raise GitStageError("artifact manifest entries must be non-empty")
    entries = []
    for raw in raw_entries:
        if not isinstance(raw, dict):
            raise GitStageError("artifact manifest entry must be an object")
        operation = raw.get("operation")
        expected_fields = UPSERT_FIELDS if operation == "upsert" else DELETE_FIELDS
        if operation not in ("upsert", "delete") or set(raw) != expected_fields:
            raise GitStageError("artifact manifest entry has unknown or missing fields")
        relative = _safe_relative_path(raw.get("path"))
        destination = repo / relative
        ancestor = repo
        for part in PurePosixPath(relative).parts[:-1]:
            ancestor /= part
            if ancestor.is_symlink():
                raise GitStageError(
                    f"accepted path uses a symlinked parent: {relative}"
                )
        if operation == "upsert":
            digest = raw.get("sha256")
            mode = raw.get("mode")
            if not isinstance(digest, str) or not SHA256_RE.fullmatch(digest):
                raise GitStageError(f"invalid sha256 for {relative}")
            if mode not in MODES:
                raise GitStageError(f"invalid Git mode for {relative}")
            try:
                metadata = os.lstat(destination)
            except FileNotFoundError as exc:
                raise GitStageError(f"accepted file is missing: {relative}") from exc
            if not stat.S_ISREG(metadata.st_mode):
                raise GitStageError(f"accepted file must be regular: {relative}")
            try:
                destination.resolve(strict=True).relative_to(repo)
            except ValueError:
                raise GitStageError(f"accepted file escapes through a symlink: {relative}")
            actual_mode = "100755" if metadata.st_mode & 0o111 else "100644"
            if actual_mode != mode or _sha256_file(destination) != digest:
                raise GitStageError(f"accepted file no longer matches: {relative}")
        elif destination.exists() or destination.is_symlink():
            raise GitStageError(f"deleted path still exists: {relative}")
        entries.append(dict(raw))
    paths = [entry["path"] for entry in entries]
    if paths != sorted(paths) or len(paths) != len(set(paths)):
        raise GitStageError("artifact manifest paths must be unique and sorted")
    return manifest, baseline, entries


def _load_accepted_checkpoint(path, manifest_digest):
    checkpoint_path = checkpoints._checkpoint_path(path, must_exist=True)
    document = checkpoints._validate_document(
        checkpoints._load(checkpoint_path), rehash=True,
    )
    if document["state"] != "accepted":
        raise GitStageError("checkpoint is not accepted")
    if document["active_artifact_epoch"] != manifest_digest:
        raise GitStageError("checkpoint accepted a different artifact epoch")
    return checkpoint_path, document


def _source_epoch(executable, primary_repo):
    result = _run([executable, primary_repo], env=_clean_env(), text=True)
    if not SHA256_RE.fullmatch(result):
        raise GitStageError("source epoch CLI did not return one SHA-256 digest")
    return result


def _remote_refs_digest(repo):
    output = _git(
        repo,
        ["for-each-ref", "--format=%(refname) %(objectname)", "refs/remotes"],
        text=True,
    )
    refs = []
    for line in output.splitlines():
        reference, object_id = line.split(" ", 1)
        refs.append({"ref": reference, "object": object_id})
    encoded = json.dumps(
        sorted(refs, key=lambda item: item["ref"]),
        ensure_ascii=False, sort_keys=True, separators=(",", ":"),
    ).encode("utf-8")
    return hashlib.sha256(encoded).hexdigest()


def _worktree_fingerprint(repo):
    head = _git(repo, ["rev-parse", "HEAD"]).stdout
    status_bytes = _git(
        repo, ["status", "--porcelain=v2", "-z", "--untracked-files=all"],
    ).stdout
    index_path = Path(_git(repo, ["rev-parse", "--git-path", "index"], text=True))
    if not index_path.is_absolute():
        index_path = repo / index_path
    index_digest = _sha256_file(index_path) if index_path.is_file() else None
    return {
        "head": hashlib.sha256(head).hexdigest(),
        "status": hashlib.sha256(status_bytes).hexdigest(),
        "index": index_digest,
    }


def _tree_entries(repo, tree):
    records = {}
    output = _git(repo, ["ls-tree", "-r", "-z", tree]).stdout
    for record in output.split(b"\0"):
        if not record:
            continue
        header, raw_path = record.split(b"\t", 1)
        mode, kind, object_id = header.decode("ascii").split(" ")
        path = raw_path.decode("utf-8", "surrogateescape")
        records[path] = (mode, kind, object_id)
    return records


def _build_tree(repo, baseline, entries):
    descriptor, raw_index = tempfile.mkstemp(prefix="orch-p00-index-")
    os.close(descriptor)
    index_path = Path(raw_index)
    index_path.unlink()
    environment = _clean_env({"GIT_INDEX_FILE": str(index_path)})
    try:
        _git(repo, ["read-tree", baseline], env=environment)
        _git(
            repo, ["add", "-A", "--", *[entry["path"] for entry in entries]],
            env=environment,
        )
        tree = _git(repo, ["write-tree"], env=environment, text=True)
    finally:
        if index_path.exists():
            index_path.unlink()

    changed = _git(
        repo,
        ["diff-tree", "--no-commit-id", "--name-only", "-r", "-z", baseline, tree],
    ).stdout
    changed_paths = {
        value.decode("utf-8", "surrogateescape")
        for value in changed.split(b"\0") if value
    }
    expected_paths = {entry["path"] for entry in entries}
    if changed_paths != expected_paths:
        raise GitStageError("commit tree delta does not match the artifact manifest")

    tree_entries = _tree_entries(repo, tree)
    for entry in entries:
        path = entry["path"]
        if entry["operation"] == "delete":
            if path in tree_entries:
                raise GitStageError(f"deleted path remains in commit tree: {path}")
            continue
        tree_entry = tree_entries.get(path)
        if tree_entry is None or tree_entry[0] != entry["mode"] or tree_entry[1] != "blob":
            raise GitStageError(f"commit tree mode/type mismatch: {path}")
        blob = _git(repo, ["cat-file", "blob", tree_entry[2]]).stdout
        if hashlib.sha256(blob).hexdigest() != entry["sha256"]:
            raise GitStageError(f"commit tree content mismatch: {path}")
    return tree


def _validate_slug(slug, repo):
    if (not isinstance(slug, str) or not SLUG_RE.fullmatch(slug)
            or ".." in slug or slug.endswith(".") or slug.endswith(".lock")):
        raise GitStageError("branch slug is invalid")
    reference = f"refs/heads/codex/{slug}"
    _git(repo, ["check-ref-format", reference])
    return slug


def _create_collision_safe_ref(repo, slug, commit, zero):
    for number in range(1, 1001):
        suffix = "" if number == 1 else f"-{number}"
        branch = f"codex/{slug}{suffix}"
        reference = f"refs/heads/{branch}"
        for retry in range(4):
            result = _git(
                repo,
                ["update-ref", "-m", "Orch P00 trusted local delivery",
                 reference, commit, zero],
                check=False,
            )
            if result.returncode == 0:
                return branch, reference
            exists = _git(
                repo, ["show-ref", "--verify", "--quiet", reference],
                check=False,
            )
            if exists.returncode == 0:
                break
            if retry == 3:
                raise GitStageError("cannot create the local delivery ref")
            time.sleep(0.02 * (retry + 1))
    raise GitStageError("no collision-safe branch suffix remains")


def _delete_created_ref(repo, reference, commit):
    result = _git(repo, ["update-ref", "-d", reference, commit], check=False)
    if result.returncode != 0:
        raise GitStageError("delivery failed and its local ref could not be compensated")


def _receipt_path(raw_path):
    path = Path(raw_path).expanduser()
    if not path.is_absolute():
        path = Path.cwd() / path
    parent = path.parent.resolve(strict=True)
    destination = parent / path.name
    if destination.exists() or destination.is_symlink():
        raise GitStageError("receipt path already exists")
    return destination


def _write_receipt(path, receipt):
    if set(receipt) != RECEIPT_FIELDS:
        raise GitStageError("internal receipt shape mismatch")
    descriptor, raw_temp = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    temp = Path(raw_temp)
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8") as handle:
            json.dump(receipt, handle, ensure_ascii=False, indent=2, sort_keys=True)
            handle.write("\n")
            handle.flush()
            os.fsync(handle.fileno())
        temp.chmod(0o600)
        try:
            os.link(temp, path)
        except FileExistsError as exc:
            raise GitStageError("receipt path was claimed concurrently") from exc
    finally:
        if temp.exists():
            temp.unlink()


def command_commit(args):
    repo = _repo_root(args.repo, "repo")
    primary_repo = _repo_root(args.primary_repo, "primary_repo")
    if repo == primary_repo:
        raise GitStageError("delivery repo must be isolated from the primary repo")
    receipt_path = _receipt_path(args.receipt)
    manifest_path = _regular_file(args.artifact_manifest, "artifact_manifest")
    message_path = _regular_file(args.message_file, "message_file")
    epoch_cli = _regular_file(args.source_epoch_cli, "source_epoch_cli")
    if not os.access(epoch_cli, os.X_OK):
        raise GitStageError("source_epoch_cli must be executable")
    message = message_path.read_bytes()
    if not message.strip() or len(message) > 64 * 1024:
        raise GitStageError("commit message must be non-empty and at most 64 KiB")
    manifest_digest = _sha256_file(manifest_path)
    manifest, baseline, entries = _load_manifest(manifest_path, repo)
    checkpoint_path, checkpoint = _load_accepted_checkpoint(
        args.checkpoint, manifest_digest,
    )
    checkpoint_digest = _sha256_file(checkpoint_path)
    slug = _validate_slug(args.branch_slug, repo)

    worktree_before = _worktree_fingerprint(repo)
    remote_before = _remote_refs_digest(repo)
    source_before = _source_epoch(epoch_cli, primary_repo)
    _git(repo, ["var", "GIT_AUTHOR_IDENT"])
    _git(repo, ["var", "GIT_COMMITTER_IDENT"])
    tree = _build_tree(repo, baseline, entries)
    commit = _git(
        repo, ["commit-tree", tree, "-p", baseline, "-F", "-"], text=True,
        input_bytes=message,
    )
    if not OBJECT_RE.fullmatch(commit):
        raise GitStageError("git commit-tree returned an invalid object id")
    if _git(repo, ["rev-parse", f"{commit}^{{tree}}"], text=True) != tree:
        raise GitStageError("created commit does not resolve to the verified tree")
    parents = _git(repo, ["rev-list", "--parents", "-n", "1", commit], text=True).split()
    if parents != [commit, baseline]:
        raise GitStageError("created commit is not exactly one commit above baseline")

    zero = "0" * len(baseline)
    branch = reference = None
    try:
        branch, reference = _create_collision_safe_ref(repo, slug, commit, zero)
        source_after = _source_epoch(epoch_cli, primary_repo)
        remote_after = _remote_refs_digest(repo)
        worktree_after = _worktree_fingerprint(repo)
        if source_after != source_before:
            raise GitStageError("primary source epoch changed during delivery")
        if remote_after != remote_before:
            raise GitStageError("remote refs changed during delivery")
        if worktree_after != worktree_before:
            raise GitStageError("trusted Git stage changed the isolated checkout or index")
        if (_sha256_file(manifest_path) != manifest_digest
                or _sha256_file(checkpoint_path) != checkpoint_digest):
            raise GitStageError("accepted control evidence changed during delivery")

        receipt = {
            "schema_version": 1,
            "status": "committed",
            "repo": str(repo),
            "primary_repo": str(primary_repo),
            "checkpoint": str(checkpoint_path),
            "artifact_manifest": str(manifest_path),
            "artifact_manifest_sha256": manifest_digest,
            "checkpoint_sha256": checkpoint_digest,
            "baseline_commit": baseline,
            "branch": branch,
            "commit": commit,
            "tree": tree,
            "message_sha256": hashlib.sha256(message).hexdigest(),
            "source_epoch": {"before": source_before, "after": source_after},
            "remote_refs_sha256": {"before": remote_before, "after": remote_after},
            "entries": manifest["entries"],
            "effects": {
                "push": False, "pr": False, "merge": False, "deploy": False,
            },
        }
        _write_receipt(receipt_path, receipt)
    except Exception:
        if reference is not None:
            _delete_created_ref(repo, reference, commit)
        raise

    print(json.dumps(receipt, ensure_ascii=False, sort_keys=True))


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    commit = subparsers.add_parser("commit", help="create one checked local commit")
    commit.add_argument("--repo", required=True)
    commit.add_argument("--primary-repo", required=True)
    commit.add_argument("--checkpoint", required=True)
    commit.add_argument("--artifact-manifest", required=True)
    commit.add_argument("--branch-slug", required=True)
    commit.add_argument("--message-file", required=True)
    commit.add_argument("--source-epoch-cli", required=True)
    commit.add_argument("--receipt", required=True)
    commit.set_defaults(handler=command_commit)
    return parser


def main(argv=None):
    args = build_parser().parse_args(argv)
    try:
        args.handler(args)
    except (GitStageError, checkpoints.CheckpointError, OSError) as exc:
        print(f"p00-git-stage: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())

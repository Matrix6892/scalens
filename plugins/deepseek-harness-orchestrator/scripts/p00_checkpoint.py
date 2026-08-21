#!/usr/bin/env python3
"""Trusted host checkpoint for the Orch P00 proof slice.

The checkpoint is intentionally small: one atomic JSON document with a
hash-chained history.  It binds Sol-owned evidence and enforces the only legal
P00 pre-commit transitions, including the single-repair ceiling.  It does not
run models, Git, gates, or remote effects.
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
from pathlib import Path


TOP_LEVEL_FIELDS = {
    "schema_version", "run_id", "state", "repair_count",
    "active_artifact_epoch", "route_manifest", "epoch_receipt", "history",
}
HISTORY_FIELDS = {
    "sequence", "previous_entry_digest", "from_state", "to_state", "state",
    "run_id", "evidence", "artifact_epoch", "repair_count", "entry_digest",
}
EVIDENCE_FIELDS = {"path", "sha256", "byte_count"}
INITIAL_STATE = "snapshot_bound"
EDGES = {
    "snapshot_bound": {"understanding_bound"},
    "understanding_bound": {"attempt_1_bound"},
    "attempt_1_bound": {"gates_1_passed"},
    "gates_1_passed": {"critic_1_bound"},
    "critic_1_bound": {"accepted", "repair_planned"},
    "repair_planned": {"attempt_2_bound"},
    "attempt_2_bound": {"gates_2_passed"},
    "gates_2_passed": {"accepted"},
    "accepted": set(),
}
ARTIFACT_REQUIRED = {
    "attempt_1_bound", "gates_1_passed", "critic_1_bound", "accepted",
    "attempt_2_bound", "gates_2_passed",
}
EVIDENCE_BY_STATE = {
    "snapshot_bound": {"route_manifest", "epoch_receipt"},
    "understanding_bound": {"understanding_receipt", "identity_receipt"},
    "attempt_1_bound": {"attempt_receipt", "artifact_receipt"},
    "gates_1_passed": {"gate_bundle"},
    "critic_1_bound": {"critic_receipt"},
    "accepted": {"sol_acceptance"},
    "repair_planned": {"sol_repair_authorization"},
    "attempt_2_bound": {"attempt_receipt", "artifact_receipt"},
    "gates_2_passed": {"gate_bundle"},
}
LABEL_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_.-]*$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")


class CheckpointError(ValueError):
    """A caller-visible contract violation."""


def _canonical_json(value):
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
    ).encode("utf-8")


def _entry_digest(entry):
    unsigned = {key: value for key, value in entry.items()
                if key != "entry_digest"}
    return hashlib.sha256(_canonical_json(unsigned)).hexdigest()


def _document_bytes(document):
    return (json.dumps(document, ensure_ascii=False, sort_keys=True, indent=2)
            + "\n").encode("utf-8")


def _require_sha256(value, field):
    if not isinstance(value, str) or not SHA256_RE.fullmatch(value):
        raise CheckpointError(f"{field} must be a lowercase SHA-256 digest")
    return value


def _checkpoint_path(raw_path, *, must_exist):
    path = Path(raw_path).expanduser()
    if not path.is_absolute():
        path = Path.cwd() / path
    parent = path.parent.resolve(strict=True)
    if not parent.is_dir():
        raise CheckpointError("checkpoint parent must be a directory")
    resolved = parent / path.name
    try:
        metadata = os.lstat(resolved)
    except FileNotFoundError:
        if must_exist:
            raise CheckpointError("checkpoint does not exist")
    else:
        if not stat.S_ISREG(metadata.st_mode):
            raise CheckpointError("checkpoint must be a regular non-symlink file")
        if metadata.st_nlink != 1:
            raise CheckpointError("checkpoint must not have hardlink aliases")
    return resolved


def _evidence_record(raw_path):
    supplied = Path(raw_path).expanduser()
    if not supplied.is_absolute():
        supplied = Path.cwd() / supplied
    try:
        if supplied.is_symlink():
            raise CheckpointError(f"evidence must not be a symlink: {supplied}")
        canonical = supplied.resolve(strict=True)
    except FileNotFoundError as exc:
        raise CheckpointError(f"evidence does not exist: {supplied}") from exc

    flags = os.O_RDONLY
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(canonical, flags)
    except OSError as exc:
        raise CheckpointError(f"cannot open evidence: {canonical}: {exc}") from exc
    try:
        before = os.fstat(fd)
        if not stat.S_ISREG(before.st_mode):
            raise CheckpointError(f"evidence must be a regular file: {canonical}")
        digest = hashlib.sha256()
        byte_count = 0
        while True:
            chunk = os.read(fd, 1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
            byte_count += len(chunk)
        after = os.fstat(fd)
        identity_before = (
            before.st_dev, before.st_ino, before.st_size, before.st_mtime_ns,
        )
        identity_after = (
            after.st_dev, after.st_ino, after.st_size, after.st_mtime_ns,
        )
        if identity_before != identity_after or byte_count != after.st_size:
            raise CheckpointError(f"evidence changed while hashing: {canonical}")
    finally:
        os.close(fd)
    return {
        "path": str(canonical),
        "sha256": digest.hexdigest(),
        "byte_count": byte_count,
    }


def _parse_evidence(values):
    evidence = {}
    for value in values:
        if "=" not in value:
            raise CheckpointError("evidence must use NAME=FILE")
        name, raw_path = value.split("=", 1)
        if not LABEL_RE.fullmatch(name):
            raise CheckpointError(f"invalid evidence name: {name!r}")
        if name in evidence:
            raise CheckpointError(f"duplicate evidence name: {name}")
        if not raw_path:
            raise CheckpointError(f"evidence path is empty: {name}")
        evidence[name] = _evidence_record(raw_path)
    if not evidence:
        raise CheckpointError("at least one evidence file is required")
    return evidence


def _read_bytes(path):
    flags = os.O_RDONLY
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(path, flags)
    except OSError as exc:
        raise CheckpointError(f"cannot read checkpoint: {exc}") from exc
    try:
        metadata = os.fstat(fd)
        if not stat.S_ISREG(metadata.st_mode) or metadata.st_nlink != 1:
            raise CheckpointError(
                "checkpoint must be a regular file without aliases"
            )
        chunks = []
        while True:
            chunk = os.read(fd, 1024 * 1024)
            if not chunk:
                break
            chunks.append(chunk)
        return b"".join(chunks)
    finally:
        os.close(fd)


def _load(path):
    data = _read_bytes(path)

    def reject_duplicate_keys(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise CheckpointError(f"duplicate JSON key: {key!r}")
            result[key] = value
        return result

    try:
        document = json.loads(data, object_pairs_hook=reject_duplicate_keys)
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise CheckpointError(f"checkpoint is not valid JSON: {exc}") from exc
    return document


def _validate_evidence_record(name, record, *, rehash):
    if not isinstance(record, dict) or set(record) != EVIDENCE_FIELDS:
        raise CheckpointError(f"evidence {name!r} has unknown or missing fields")
    if not isinstance(record.get("path"), str) or not record["path"]:
        raise CheckpointError(f"evidence {name!r} path must be non-empty")
    _require_sha256(record.get("sha256"), f"evidence {name!r} sha256")
    byte_count = record.get("byte_count")
    if isinstance(byte_count, bool) or not isinstance(byte_count, int) or byte_count < 0:
        raise CheckpointError(f"evidence {name!r} byte_count is invalid")
    path = Path(record["path"])
    if not path.is_absolute() or str(path.resolve(strict=False)) != str(path):
        raise CheckpointError(f"evidence {name!r} path is not canonical")
    if rehash:
        current = _evidence_record(record["path"])
        if current != record:
            raise CheckpointError(f"evidence {name!r} no longer matches")


def _validate_document(document, *, rehash):
    if not isinstance(document, dict) or set(document) != TOP_LEVEL_FIELDS:
        raise CheckpointError("checkpoint has unknown or missing top-level fields")
    run_id = document.get("run_id")
    if not isinstance(run_id, str) or not run_id.strip():
        raise CheckpointError("run_id must be a non-empty string")
    if (isinstance(document.get("schema_version"), bool)
            or document.get("schema_version") != 1):
        raise CheckpointError("schema_version must be 1")
    for name in ("route_manifest", "epoch_receipt"):
        _validate_evidence_record(name, document.get(name), rehash=rehash)
    history = document.get("history")
    if not isinstance(history, list) or not history:
        raise CheckpointError("history must be a non-empty list")

    current_state = None
    active_epoch = None
    repair_count = 0
    previous_digest = None
    used_evidence_paths = set()
    for sequence, entry in enumerate(history):
        if not isinstance(entry, dict) or set(entry) != HISTORY_FIELDS:
            raise CheckpointError(f"history entry {sequence} has unknown or missing fields")
        if isinstance(entry["sequence"], bool) or entry["sequence"] != sequence:
            raise CheckpointError(f"history entry {sequence} has invalid sequence")
        if entry["run_id"] != run_id:
            raise CheckpointError(f"history entry {sequence} has invalid run_id")
        if entry["previous_entry_digest"] != previous_digest:
            raise CheckpointError(f"history entry {sequence} breaks the hash chain")
        if entry["from_state"] != current_state:
            raise CheckpointError(f"history entry {sequence} has invalid from_state")
        target = entry["to_state"]
        if entry["state"] != target:
            raise CheckpointError(f"history entry {sequence} state does not match to_state")
        if sequence == 0:
            if target != INITIAL_STATE:
                raise CheckpointError("first history entry must bind the snapshot")
        elif target not in EDGES.get(current_state, set()):
            raise CheckpointError(f"illegal transition: {current_state} -> {target}")

        evidence = entry["evidence"]
        if not isinstance(evidence, dict) or not evidence:
            raise CheckpointError(f"history entry {sequence} requires evidence")
        if any(not isinstance(name, str) or not LABEL_RE.fullmatch(name)
               for name in evidence):
            raise CheckpointError(f"history entry {sequence} has invalid evidence names")
        if set(evidence) != EVIDENCE_BY_STATE[target]:
            raise CheckpointError(
                f"{target} evidence must be exactly "
                f"{sorted(EVIDENCE_BY_STATE[target])}"
            )
        if sequence == 0 and (
                evidence["route_manifest"] != document["route_manifest"]
                or evidence["epoch_receipt"] != document["epoch_receipt"]):
            raise CheckpointError("initial history does not match bound source evidence")
        for name, record in evidence.items():
            _validate_evidence_record(name, record, rehash=rehash)
            if record["path"] in used_evidence_paths:
                raise CheckpointError(
                    f"evidence path is reused by another role: {record['path']}"
                )
            used_evidence_paths.add(record["path"])

        entry_epoch = entry["artifact_epoch"]
        if target in ARTIFACT_REQUIRED or target == "repair_planned":
            _require_sha256(entry_epoch, f"history entry {sequence} artifact_epoch")
        elif entry_epoch is not None:
            raise CheckpointError(f"history entry {sequence} must not bind an artifact epoch")

        if target == "attempt_1_bound":
            if active_epoch is not None:
                raise CheckpointError("first attempt cannot replace an active artifact")
            active_epoch = entry_epoch
        elif target == "attempt_2_bound":
            if repair_count != 1 or entry_epoch == active_epoch:
                raise CheckpointError("repair attempt must bind one new artifact epoch")
            active_epoch = entry_epoch
        elif (target in ARTIFACT_REQUIRED or target == "repair_planned") \
                and entry_epoch != active_epoch:
            raise CheckpointError(f"history entry {sequence} binds a stale artifact epoch")

        if target == "repair_planned":
            if repair_count != 0:
                raise CheckpointError("only one repair may be planned")
            repair_count = 1
        entry_repair_count = entry["repair_count"]
        if (isinstance(entry_repair_count, bool)
                or entry_repair_count != repair_count):
            raise CheckpointError(f"history entry {sequence} has invalid repair_count")

        actual_digest = entry.get("entry_digest")
        _require_sha256(actual_digest, f"history entry {sequence} entry_digest")
        if actual_digest != _entry_digest(entry):
            raise CheckpointError(f"history entry {sequence} digest mismatch")
        previous_digest = actual_digest
        current_state = target

    if document["state"] != current_state:
        raise CheckpointError("top-level state does not match history")
    if (isinstance(document["repair_count"], bool)
            or document["repair_count"] != repair_count):
        raise CheckpointError("top-level repair_count does not match history")
    if document["active_artifact_epoch"] != active_epoch:
        raise CheckpointError("top-level active_artifact_epoch does not match history")
    return document


def _atomic_write(path, document, *, replace_existing):
    parent = path.parent
    directory_fd = os.open(parent, os.O_RDONLY)
    temp_path = None
    try:
        fd, raw_temp = tempfile.mkstemp(prefix=f".{path.name}.", dir=parent)
        temp_path = Path(raw_temp)
        with os.fdopen(fd, "wb") as handle:
            handle.write(_document_bytes(document))
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(temp_path, 0o600)
        try:
            target = os.lstat(path)
        except FileNotFoundError:
            if replace_existing:
                raise CheckpointError("checkpoint disappeared before replacement")
        else:
            if not replace_existing:
                raise CheckpointError("checkpoint appeared before initialization")
            if not stat.S_ISREG(target.st_mode) or target.st_nlink != 1:
                raise CheckpointError(
                    "checkpoint became an alias before replacement"
                )
        os.replace(temp_path, path)
        try:
            os.fsync(directory_fd)
        except OSError as exc:
            # The rename has already committed. Reporting rejection now would
            # lie to the caller and invite a duplicate transition. Verification
            # remains available; directory fsync only affects crash durability.
            print(
                "p00-checkpoint: committed; directory fsync failed; "
                f"run verify: {exc}",
                file=sys.stderr,
            )
            return False
        return True
    finally:
        os.close(directory_fd)
        if temp_path is not None and temp_path.exists():
            temp_path.unlink()


@contextlib.contextmanager
def _exclusive_lock(checkpoint):
    lock_path = checkpoint.parent / f".{checkpoint.name}.lock"
    flags = os.O_RDWR | os.O_CREAT
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(lock_path, flags, 0o600)
    except OSError as exc:
        raise CheckpointError(f"cannot open checkpoint lock: {exc}") from exc
    try:
        if not stat.S_ISREG(os.fstat(fd).st_mode):
            raise CheckpointError("checkpoint lock must be a regular file")
        if os.fstat(fd).st_nlink != 1:
            raise CheckpointError("checkpoint lock must not have hardlink aliases")
        fcntl.flock(fd, fcntl.LOCK_EX)
        yield
    finally:
        os.close(fd)


def _new_entry(sequence, previous_digest, from_state, to_state, run_id, evidence,
               artifact_epoch, repair_count):
    entry = {
        "sequence": sequence,
        "previous_entry_digest": previous_digest,
        "from_state": from_state,
        "to_state": to_state,
        "state": to_state,
        "run_id": run_id,
        "evidence": evidence,
        "artifact_epoch": artifact_epoch,
        "repair_count": repair_count,
    }
    entry["entry_digest"] = _entry_digest(entry)
    return entry


def command_init(args):
    checkpoint = _checkpoint_path(args.checkpoint, must_exist=False)
    if checkpoint.exists():
        raise CheckpointError("checkpoint already exists")
    if not isinstance(args.run_id, str) or not args.run_id.strip():
        raise CheckpointError("run_id must be a non-empty string")
    with _exclusive_lock(checkpoint):
        if checkpoint.exists():
            raise CheckpointError("checkpoint already exists")
        evidence = {
            "route_manifest": _evidence_record(args.route_manifest),
            "epoch_receipt": _evidence_record(args.epoch_receipt),
        }
        entry = _new_entry(
            0, None, None, INITIAL_STATE, args.run_id, evidence, None, 0,
        )
        document = {
            "schema_version": 1,
            "run_id": args.run_id,
            "state": INITIAL_STATE,
            "repair_count": 0,
            "active_artifact_epoch": None,
            "route_manifest": evidence["route_manifest"],
            "epoch_receipt": evidence["epoch_receipt"],
            "history": [entry],
        }
        _validate_document(document, rehash=True)
        _atomic_write(checkpoint, document, replace_existing=False)


def command_advance(args):
    checkpoint = _checkpoint_path(args.checkpoint, must_exist=True)
    target = args.to
    if target not in EDGES:
        raise CheckpointError(f"unknown target state: {target}")
    with _exclusive_lock(checkpoint):
        document = _validate_document(_load(checkpoint), rehash=True)
        current = document["state"]
        if target not in EDGES[current]:
            raise CheckpointError(f"illegal transition: {current} -> {target}")

        artifact_epoch = args.artifact_epoch
        if target in ARTIFACT_REQUIRED:
            _require_sha256(artifact_epoch, "artifact_epoch")
        elif target == "repair_planned":
            if artifact_epoch is not None:
                raise CheckpointError("repair_planned takes the active artifact epoch implicitly")
            artifact_epoch = document["active_artifact_epoch"]
        elif artifact_epoch is not None:
            raise CheckpointError(f"{target} must not bind an artifact epoch")
        active_epoch = document["active_artifact_epoch"]
        if target == "attempt_1_bound":
            if active_epoch is not None:
                raise CheckpointError("first attempt cannot replace an active artifact")
            next_active_epoch = artifact_epoch
        elif target == "attempt_2_bound":
            if document["repair_count"] != 1 or artifact_epoch == active_epoch:
                raise CheckpointError("repair attempt must bind one new artifact epoch")
            next_active_epoch = artifact_epoch
        elif target in ARTIFACT_REQUIRED or target == "repair_planned":
            if artifact_epoch != active_epoch:
                raise CheckpointError("transition binds a stale artifact epoch")
            next_active_epoch = active_epoch
        else:
            next_active_epoch = active_epoch

        repair_count = document["repair_count"]
        if target == "repair_planned":
            if repair_count != 0:
                raise CheckpointError("only one repair may be planned")
            repair_count = 1
        evidence = _parse_evidence(args.evidence)
        expected_evidence = EVIDENCE_BY_STATE[target]
        if set(evidence) != expected_evidence:
            raise CheckpointError(
                f"{target} evidence must be exactly {sorted(expected_evidence)}"
            )
        history = list(document["history"])
        history.append(_new_entry(
            len(history), history[-1]["entry_digest"], current, target,
            document["run_id"], evidence, artifact_epoch, repair_count,
        ))
        updated = {
            "schema_version": document["schema_version"],
            "run_id": document["run_id"],
            "state": target,
            "repair_count": repair_count,
            "active_artifact_epoch": next_active_epoch,
            "route_manifest": document["route_manifest"],
            "epoch_receipt": document["epoch_receipt"],
            "history": history,
        }
        _validate_document(updated, rehash=True)
        _atomic_write(checkpoint, updated, replace_existing=True)


def command_verify(args):
    checkpoint = _checkpoint_path(args.checkpoint, must_exist=True)
    document = _validate_document(_load(checkpoint), rehash=True)
    print(json.dumps({
        "valid": True,
        "state": document["state"],
        "repair_count": document["repair_count"],
        "active_artifact_epoch": document["active_artifact_epoch"],
        "sequence": len(document["history"]) - 1,
        "last_entry_digest": document["history"][-1]["entry_digest"],
    }, ensure_ascii=False, sort_keys=True))


def command_status(args):
    checkpoint = _checkpoint_path(args.checkpoint, must_exist=True)
    sys.stdout.buffer.write(_read_bytes(checkpoint))


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)

    init = subparsers.add_parser("init", help="bind route and source epoch")
    init.add_argument("--checkpoint", required=True)
    init.add_argument("--run-id", required=True)
    init.add_argument("--route-manifest", required=True)
    init.add_argument("--epoch-receipt", required=True)
    init.set_defaults(handler=command_init)

    advance = subparsers.add_parser("advance", help="record one legal transition")
    advance.add_argument("--checkpoint", required=True)
    advance.add_argument("--to", required=True)
    advance.add_argument("--evidence", action="append", default=[])
    advance.add_argument("--artifact-epoch")
    advance.set_defaults(handler=command_advance)

    verify = subparsers.add_parser("verify", help="rehash history and evidence")
    verify.add_argument("--checkpoint", required=True)
    verify.set_defaults(handler=command_verify)

    status = subparsers.add_parser("status", help="print the complete checkpoint")
    status.add_argument("--checkpoint", required=True)
    status.set_defaults(handler=command_status)
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        args.handler(args)
    except (CheckpointError, OSError) as exc:
        print(f"p00-checkpoint: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())

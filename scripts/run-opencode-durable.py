#!/usr/bin/env python3
"""Launch OpenCode once and recover its already-durable assistant result."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path


RUNNER_VERSION = "orch-opencode-durable-v3"
ROUTE_FLAGS = {
    "model": "--model",
    "variant": "--variant",
    "agent": "--agent",
}


class RunnerError(ValueError):
    pass


class BaselineBusy(RunnerError):
    pass


def _sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def build_command(opencode_bin, session_id, prompt, route):
    if not isinstance(session_id, str) or not session_id.strip():
        raise RunnerError("session id must be non-empty")
    if session_id.startswith("-"):
        raise RunnerError("session id may not start with a dash")
    if not isinstance(prompt, str) or not prompt.strip():
        raise RunnerError("prompt must be non-empty")
    if prompt.startswith("-"):
        raise RunnerError("prompt may not start with a dash")
    names = [name for name, _ in route]
    if len(names) != len(set(names)):
        raise RunnerError("duplicate pinned route argument")
    command = [
        str(opencode_bin), "run",
        "--session", session_id,
        "--format", "json",
    ]
    for name, value in route:
        flag = ROUTE_FLAGS.get(name)
        if flag is None:
            raise RunnerError(f"unsupported pinned route argument: {name}")
        if not isinstance(value, str) or not value.strip():
            raise RunnerError(f"pinned route argument {name} must be non-empty")
        if value.startswith("-"):
            raise RunnerError(
                f"pinned route argument {name} may not start with a dash")
        command += [flag, value]
    command.append(prompt)
    return command


def _db_evidence(db_path):
    stat = os.stat(db_path)
    evidence = {"device": stat.st_dev, "inode": stat.st_ino}
    evidence["sha256"] = _sha256_file(db_path)
    for suffix, key in (("-wal", "sha256_wal"), ("-journal", "sha256_journal")):
        sidecar = Path(str(db_path) + suffix)
        evidence[key] = _sha256_file(sidecar) if sidecar.exists() else None
    evidence["shm_exists"] = Path(str(db_path) + "-shm").exists()
    return evidence


def _baseline_busy(exc):
    code = getattr(exc, "sqlite_errorcode", None)
    return isinstance(code, int) and code & 0xFF in (
        sqlite3.SQLITE_BUSY, sqlite3.SQLITE_LOCKED)


def _read_only_connect(db_path):
    uri = Path(db_path).resolve().as_uri() + "?mode=ro"
    return sqlite3.connect(uri, uri=True, timeout=0)


def _assistant_messages(conn, session_id):
    rows = conn.execute(
        "SELECT id, data FROM message WHERE session_id = ?"
        " ORDER BY time_created, id",
        (session_id,),
    ).fetchall()
    assistants = []
    for message_id, data in rows:
        try:
            payload = json.loads(data)
        except (TypeError, ValueError) as exc:
            raise RunnerError(
                f"message {message_id} payload is not valid JSON") from exc
        if isinstance(payload, dict) and payload.get("role") == "assistant":
            assistants.append((message_id, payload))
    return assistants


def _part_text(conn, session_id, message_id):
    rows = conn.execute(
        "SELECT data FROM part WHERE session_id = ? AND message_id = ?"
        " ORDER BY time_created, rowid",
        (session_id, message_id),
    ).fetchall()
    chunks = []
    for data, in rows:
        try:
            part = json.loads(data)
        except (TypeError, ValueError) as exc:
            raise RunnerError(
                f"part of message {message_id} is not valid JSON") from exc
        if not isinstance(part, dict) or part.get("type") != "text":
            continue
        text = part.get("text")
        if not isinstance(text, str):
            raise RunnerError(f"text part of {message_id} lacks string text")
        chunks.append(text)
    return "".join(chunks)


def _launch_once(command, timeout_s):
    process = subprocess.Popen(
        command, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        start_new_session=True)
    try:
        stdout, stderr = process.communicate(timeout=timeout_s)
        outcome, return_code = "exited", process.returncode
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            process.kill()
        stdout, stderr = process.communicate()
        outcome, return_code = "timeout_terminated", process.returncode
    launch = {
        "count": 1,
        "argv_sha256": hashlib.sha256(
            json.dumps(command, ensure_ascii=False).encode()).hexdigest(),
        "timeout_s": timeout_s,
        "outcome": outcome,
        "return_code": return_code,
        "stdout_sha256": hashlib.sha256(stdout).hexdigest(),
        "stderr_sha256": hashlib.sha256(stderr).hexdigest(),
    }
    return launch


def run_recovery(args):
    binary = Path(args.opencode_bin)
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise RunnerError(f"opencode binary is not executable: {binary}")
    db_path = Path(args.db)
    if not db_path.is_file():
        raise RunnerError(f"database does not exist: {db_path}")
    if args.timeout_s <= 0:
        raise RunnerError("timeout must be positive")
    if Path(args.receipt).exists():
        raise RunnerError("receipt path already exists; use a fresh receipt path")
    if args.failure_receipt is not None:
        if Path(args.failure_receipt).resolve() == Path(args.receipt).resolve():
            raise RunnerError("success and failure receipt paths must differ")
        if Path(args.failure_receipt).exists():
            raise RunnerError(
                "failure receipt path already exists;"
                " use a fresh failure receipt path")
    command = build_command(
        binary, args.session_id, args.prompt,
        [tuple(pair) for pair in args.arg])

    try:
        baseline_conn = _read_only_connect(db_path)
        try:
            baseline = _assistant_messages(baseline_conn, args.session_id)
        finally:
            baseline_conn.close()
    except sqlite3.Error as exc:
        if not _baseline_busy(exc):
            raise
        raise BaselineBusy(
            f"baseline database is busy or locked: {db_path}") from exc
    known_ids = {message_id for message_id, _ in baseline}
    identity_before_launch = os.stat(db_path)

    launch = _launch_once(command, args.timeout_s)

    identity_after_run = os.stat(db_path)
    if ((identity_after_run.st_dev, identity_after_run.st_ino)
            != (identity_before_launch.st_dev, identity_before_launch.st_ino)):
        raise RunnerError("database file was replaced during the client run")

    conn = _read_only_connect(db_path)
    try:
        before = _db_evidence(db_path)
        candidates = _assistant_messages(conn, args.session_id)
        new = [
            (message_id, payload)
            for message_id, payload in candidates
            if message_id not in known_ids
        ]
        if not new:
            raise RunnerError("expected at least one new assistant message")
        for step_id, step in new[:-1]:
            if step.get("finish") != "tool-calls":
                raise RunnerError(
                    f"new message {step_id} has finish "
                    f"{step.get('finish')!r}, expected 'tool-calls'")
            step_times = step.get("time")
            step_completed = (
                step_times.get("completed")
                if isinstance(step_times, dict) else None)
            if step_completed is None or step_completed == "":
                raise RunnerError(
                    f"new message {step_id} lacks completion time")
        message_id, payload = new[-1]
        times = payload.get("time")
        completed = times.get("completed") if isinstance(times, dict) else None
        if completed is None or completed == "":
            raise RunnerError(f"new message {message_id} lacks completion time")
        provider_id = payload.get("providerID")
        model_id = payload.get("modelID")
        if not isinstance(provider_id, str) or not provider_id.strip():
            raise RunnerError(
                f"new message {message_id} lacks provider identity")
        if not isinstance(model_id, str) or not model_id.strip():
            raise RunnerError(f"new message {message_id} lacks model identity")
        variant = payload.get("variant")
        if variant is not None and not isinstance(variant, str):
            raise RunnerError(
                f"new message {message_id} has non-string variant")
        pinned = dict(args.arg)
        pinned_model = pinned.get("model")
        if pinned_model is not None and pinned_model != (
                f"{provider_id}/{model_id}"):
            raise RunnerError(
                f"new message {message_id} identity"
                f" {provider_id}/{model_id} does not match pinned model"
                f" {pinned_model!r}")
        pinned_variant = pinned.get("variant")
        if pinned_variant is not None and variant != pinned_variant:
            raise RunnerError(
                f"new message {message_id} variant {variant!r} does not match"
                f" pinned variant {pinned_variant!r}")
        tokens = payload.get("tokens")
        if isinstance(tokens, dict):
            normalized = {}
            for key in ("input", "output"):
                value = tokens.get(key)
                if (isinstance(value, int) and not isinstance(value, bool)
                        and value >= 0):
                    normalized[key] = value
            tokens = normalized or None
        else:
            tokens = None
        finish = payload.get("finish")
        if finish == "length":
            partial_bytes = _part_text(
                conn, args.session_id, message_id).encode("utf-8")
            after = _db_evidence(db_path)
            if after != before:
                raise RunnerError("database changed during the recovery window")
            rejection = {
                "schema_version": 1,
                "runner_version": RUNNER_VERSION,
                "status": "rejected",
                "classification": "incomplete_output",
                "retry_allowed": False,
                "session_id": args.session_id,
                "launch": launch,
                "database": {
                    "device": before["device"], "inode": before["inode"]},
                "terminal": {
                    "message_id": message_id,
                    "finish": "length",
                    "completed_at": completed,
                    "provider_id": provider_id,
                    "model_id": model_id,
                    "variant": variant,
                    "tokens": tokens,
                    "partial_text_bytes": len(partial_bytes),
                    "partial_text_sha256": hashlib.sha256(
                        partial_bytes).hexdigest(),
                    "database_evidence_before": before,
                    "database_evidence_after": after,
                },
            }
            if args.failure_receipt is not None:
                _write_receipt(args.failure_receipt, rejection)
            raise RunnerError(
                f"new message {message_id} has finish 'length',"
                " rejected as incomplete_output")
        if finish != "stop":
            raise RunnerError(
                f"new message {message_id} has finish "
                f"{finish!r}, expected 'stop'")
        text = _part_text(conn, args.session_id, message_id)
        if not text.strip():
            text_bytes = text.encode("utf-8")
            after = _db_evidence(db_path)
            if after != before:
                raise RunnerError("database changed during the recovery window")
            rejection = {
                "schema_version": 1,
                "runner_version": RUNNER_VERSION,
                "status": "rejected",
                "classification": "zero_delivery",
                "retry_allowed": False,
                "session_id": args.session_id,
                "launch": launch,
                "database": {
                    "device": before["device"], "inode": before["inode"]},
                "terminal": {
                    "message_id": message_id,
                    "finish": "stop",
                    "completed_at": completed,
                    "provider_id": provider_id,
                    "model_id": model_id,
                    "variant": variant,
                    "tokens": tokens,
                    "text_bytes": len(text_bytes),
                    "text_sha256": hashlib.sha256(text_bytes).hexdigest(),
                    "database_evidence_before": before,
                    "database_evidence_after": after,
                },
            }
            if args.failure_receipt is not None:
                _write_receipt(args.failure_receipt, rejection)
            raise RunnerError(
                f"new message {message_id} has empty text,"
                " rejected as zero_delivery")
        cost = payload.get("cost")
        if (isinstance(cost, bool) or not isinstance(cost, (int, float))
                or not math.isfinite(cost)):
            cost = None
        after = _db_evidence(db_path)
    finally:
        conn.close()
    if before != after:
        raise RunnerError("database changed during the recovery window")

    return {
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "recovered",
        "session_id": args.session_id,
        "launch": launch,
        "database": {"device": before["device"], "inode": before["inode"]},
        "recovery": {
            "outcome": "recovered",
            "message_id": message_id,
            "finish": "stop",
            "completed_at": completed,
            "provider_id": provider_id,
            "model_id": model_id,
            "variant": variant,
            "tokens": tokens,
            "cost": cost,
            "pre_existing_assistant_messages": len(baseline),
            "database_evidence_before": before,
            "database_evidence_after": after,
        },
        "text": text,
    }


def _write_receipt(path, receipt):
    destination = Path(path)
    if destination.exists():
        raise RunnerError("receipt path already exists; use a fresh receipt path")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(
            "w", encoding="utf-8", dir=destination.parent, delete=False) as handle:
        json.dump(receipt, handle, ensure_ascii=False, indent=2, sort_keys=True)
        handle.write("\n")
        temporary = Path(handle.name)
    os.replace(temporary, destination)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--opencode-bin", required=True)
    parser.add_argument("--db", required=True)
    parser.add_argument("--session-id", required=True)
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--receipt", required=True)
    parser.add_argument("--failure-receipt")
    parser.add_argument("--timeout-s", type=int, default=900)
    parser.add_argument("--arg", action="append", nargs=2, default=[],
                        metavar=("NAME", "VALUE"))
    args = parser.parse_args(argv)
    try:
        receipt = run_recovery(args)
    except BaselineBusy as exc:
        print(f"opencode-durable: {exc}", file=sys.stderr)
        return 2
    except (OSError, RunnerError, sqlite3.Error, json.JSONDecodeError) as exc:
        print(f"opencode-durable: {exc}", file=sys.stderr)
        return 1
    _write_receipt(args.receipt, receipt)
    print(json.dumps(receipt, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

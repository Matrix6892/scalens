#!/usr/bin/env python3
"""Atomic runtime ledger and Sol-owned Candidate Lesson selection for Orch.

This module is deliberately provider-neutral. Provider, model, Harness and task
identity are exact data in activation scopes; no provider-specific behavior
lives in source. It never activates a lesson from an event, mutates routing, or
rewrites a prompt. Sol must activate a versioned lesson explicitly, and only
the deterministic ``select`` result may be copied into a future Work Packet's
``candidate_lessons`` field.

Runtime files live under ``~/.codex/state/orch`` by default and must never be
committed:

* ``delegation-events.jsonl`` — validated adjudicated attempt observations;
* ``delegation-lessons.json`` — Sol-owned active/inactive lesson registry.

New observations bind provider and deployment/owner/project/policy namespaces.
An old unnamespaced observation can be enriched only by a digest-addressed
migration record whose remaining normalized content is unchanged; the
confidence scorer keeps it in a separate namespaced family that cannot merge
with the unnamespaced source cohort.
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
import unicodedata
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path

import delegation_confidence as confidence


REGISTRY_SCHEMA_VERSION = 1
REQUEST_SCHEMA_VERSION = 1
ACTIVATION_SCHEMA_VERSION = 1
SELECTION_RECEIPT_SCHEMA_VERSION = 2
LESSON_EVALUATION_SCHEMA_VERSION = 1
LEDGER_NAME = "delegation-events.jsonl"
REGISTRY_NAME = "delegation-lessons.json"
LOCK_NAME = ".delegation-learning.lock"
MAX_INPUT_BYTES = 256 * 1024
MAX_TEXT_CHARS = 2000
MAX_SELECTED_LESSONS = 3
LESSON_FIELDS = ("version", "cause", "falsifier", "holdout", "expiry", "rollback")
SCOPE_FIELDS = (
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
    "task_family",
    "provider",
    "model",
    "harness",
    "profile",
    "reasoning",
    "harness_release",
    "agent_mode",
    "brief_version",
    "understanding_policy",
    "toolchain_epoch",
    "task_role",
    "runtime_host_route_id",
)
EVIDENCE_NAMESPACE_FIELDS = {
    "deployment_namespace", "owner_namespace", "project_namespace",
    "policy_namespace",
}
ROUTE_COMPARABILITY_FIELDS = {
    "provider", "model", "harness", "reasoning", "agent_mode",
    "brief_version", "understanding_policy",
}
ACTIVATION_SCOPE_REQUIRED_FIELDS = (
    EVIDENCE_NAMESPACE_FIELDS | ROUTE_COMPARABILITY_FIELDS | {"harness_release"})
REQUEST_REQUIRED_FIELDS = ACTIVATION_SCOPE_REQUIRED_FIELDS | {
    "task_family", "profile", "toolchain_epoch",
}
REQUEST_OPTIONAL_FIELDS = set(SCOPE_FIELDS) - REQUEST_REQUIRED_FIELDS
EVENT_BASE_FIELDS = {
    "schema_version", "ts", "task_family", "provider", "model", "harness", "profile",
    "toolchain_epoch", "outcome", "gate_covered", "gate_name",
    "critic_covered", "critic_name", "critic_findings_accepted",
    "critic_findings_rejected", "escaped_defects", "clean_observation",
    "cost", "lesson", "security_lesson", "migrated_from_record_digest",
    "attempt_receipt_digest", "prepared_delegation_digest",
    "lesson_selection_digest",
    "lesson_application",
} | EVIDENCE_NAMESPACE_FIELDS
EVENT_V2_FIELDS = set(confidence.V2_STR_FIELDS) | {"understanding"}
REGISTRY_FIELDS = {"schema_version", "updated_at", "lessons"}
REGISTRY_LESSON_FIELDS = {
    "lesson_id", "status", "lesson", "scope", "evidence_handles",
    "activated_at", "activated_by", "expires_at", "decision_reason",
    "deactivated_at", "deactivate_reason",
}
ACTIVATION_FIELDS = {
    "schema_version", "lesson_id", "lesson", "scope",
    "evidence_record_digests", "expires_at", "decision_reason",
    "activated_by",
}
LESSON_ID = re.compile(r"[a-z0-9][a-z0-9._-]{2,79}", re.ASCII)
SHA256 = re.compile(r"[a-f0-9]{64}", re.ASCII)
LESSON_APPLICATION_FIELDS = {"selection_digest", "selected"}
LESSON_APPLICATION_ITEM_FIELDS = {"lesson_id", "version"}
DEPENDENCY_SCOPE_FIELDS = {
    "provider", "model", "harness", "harness_release", "reasoning",
    "agent_mode", "brief_version", "toolchain_epoch",
}
EVALUATION_BOUNDARY_FIELDS = EVIDENCE_NAMESPACE_FIELDS | {"provider"}


class LedgerError(ValueError):
    """A fail-closed runtime ledger or registry contract violation."""


def canonical_json(value):
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
        allow_nan=False,
    )


def digest_json(value):
    return hashlib.sha256(canonical_json(value).encode("utf-8")).hexdigest()


def _text(value, name, *, maximum=MAX_TEXT_CHARS):
    if not isinstance(value, str) or not value.strip():
        raise LedgerError(f"{name} must be a non-empty string")
    value = value.strip()
    if len(value) > maximum:
        raise LedgerError(f"{name} exceeds {maximum} characters")
    if ("\n" in value or "\r" in value or "```" in value
            or any(unicodedata.category(char) in {"Cc", "Zl", "Zp"}
                   for char in value)):
        raise LedgerError(f"{name} must not inject multiline prompt structure")
    return value


def _digest(value, name):
    value = _text(value, name, maximum=64)
    if not SHA256.fullmatch(value):
        raise LedgerError(f"{name} must be a lowercase SHA-256 digest")
    return value


def _timestamp(value, name):
    try:
        parsed = confidence.parse_ts(_text(value, name, maximum=64))
    except ValueError as exc:
        raise LedgerError(str(exc)) from exc
    return parsed


def _timestamp_text(value, name):
    parsed = _timestamp(value, name)
    return parsed.isoformat().replace("+00:00", "Z")


def _now_text(value=None):
    if value is None:
        return datetime.now(timezone.utc).isoformat().replace("+00:00", "Z")
    return _timestamp_text(value, "now")


def _read_json_file(path, label):
    try:
        raw = Path(path).read_bytes()
    except OSError as exc:
        raise LedgerError(f"cannot read {label}: {exc}") from exc
    if len(raw) > MAX_INPUT_BYTES:
        raise LedgerError(f"{label} exceeds {MAX_INPUT_BYTES} bytes")
    try:
        return json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise LedgerError(f"{label} is not valid UTF-8 JSON: {exc}") from exc


def _reject_symlink_components(path):
    path = Path(path).expanduser()
    if not path.is_absolute():
        raise LedgerError("state root must be an absolute path")
    normalized = Path(os.path.normpath(str(path)))
    current = Path(normalized.anchor)
    for part in normalized.parts[1:]:
        current /= part
        try:
            mode = current.lstat().st_mode
        except FileNotFoundError:
            continue
        except OSError as exc:
            raise LedgerError(f"cannot inspect state path {current}: {exc}") from exc
        if stat.S_ISLNK(mode):
            raise LedgerError(f"state path must not contain a symlink: {current}")
    return normalized


def state_root(path=None, *, create=False):
    root = _reject_symlink_components(
        path or os.path.expanduser("~/.codex/state/orch"))
    if create:
        try:
            root.mkdir(mode=0o700, parents=True, exist_ok=True)
            os.chmod(root, 0o700)
        except OSError as exc:
            raise LedgerError(f"cannot create state root {root}: {exc}") from exc
    try:
        mode = root.lstat().st_mode
    except FileNotFoundError:
        raise LedgerError(f"state root does not exist: {root}")
    except OSError as exc:
        raise LedgerError(f"cannot inspect state root {root}: {exc}") from exc
    if not stat.S_ISDIR(mode):
        raise LedgerError(f"state root is not a directory: {root}")
    return root


def _open_nofollow(path, flags, mode=0o600):
    nofollow = getattr(os, "O_NOFOLLOW", 0)
    try:
        return os.open(path, flags | nofollow, mode)
    except OSError as exc:
        raise LedgerError(f"cannot open runtime state {path}: {exc}") from exc


@contextmanager
def locked_state(root):
    root = state_root(root, create=True)
    lock_path = root / LOCK_NAME
    fd = _open_nofollow(lock_path, os.O_RDWR | os.O_CREAT)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        yield root
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)


def _read_runtime_bytes(path, *, missing_ok=False):
    try:
        fd = _open_nofollow(path, os.O_RDONLY)
    except LedgerError:
        if missing_ok:
            try:
                Path(path).lstat()
            except FileNotFoundError:
                return None
            except OSError:
                pass
        raise
    try:
        chunks = []
        total = 0
        while True:
            chunk = os.read(fd, 65536)
            if not chunk:
                break
            total += len(chunk)
            if total > 16 * 1024 * 1024:
                raise LedgerError(f"runtime state exceeds 16 MiB: {path}")
            chunks.append(chunk)
        return b"".join(chunks)
    finally:
        os.close(fd)


def _write_all(fd, payload):
    view = memoryview(payload)
    while view:
        written = os.write(fd, view)
        if written <= 0:
            raise LedgerError("runtime state write made no progress")
        view = view[written:]


def _atomic_bytes(path, payload):
    if Path(path).is_symlink():
        raise LedgerError(f"runtime state target must not be a symlink: {path}")
    fd, temporary = tempfile.mkstemp(prefix=f".{Path(path).name}.", dir=Path(path).parent)
    try:
        os.fchmod(fd, 0o600)
        _write_all(fd, payload)
        os.fsync(fd)
        os.close(fd)
        fd = -1
        os.replace(temporary, path)
        directory = os.open(Path(path).parent, os.O_RDONLY)
        try:
            os.fsync(directory)
        finally:
            os.close(directory)
    except Exception:
        if fd >= 0:
            os.close(fd)
        try:
            os.unlink(temporary)
        except FileNotFoundError:
            pass
        raise


def _atomic_json(path, value):
    _atomic_bytes(path, (canonical_json(value) + "\n").encode("utf-8"))


def _lesson_application(value, name="lesson_application"):
    if not isinstance(value, dict) or set(value) != LESSON_APPLICATION_FIELDS:
        raise LedgerError(f"{name} has unknown or missing fields")
    selection_digest = _digest(value["selection_digest"], f"{name}.selection_digest")
    selected = value["selected"]
    if not isinstance(selected, list) or len(selected) > MAX_SELECTED_LESSONS:
        raise LedgerError(
            f"{name}.selected must contain at most {MAX_SELECTED_LESSONS} lessons")
    normalized = []
    seen = set()
    for index, item in enumerate(selected):
        prefix = f"{name}.selected[{index}]"
        if not isinstance(item, dict) or set(item) != LESSON_APPLICATION_ITEM_FIELDS:
            raise LedgerError(f"{prefix} has unknown or missing fields")
        lesson_id = _text(item["lesson_id"], f"{prefix}.lesson_id", maximum=80)
        if not LESSON_ID.fullmatch(lesson_id):
            raise LedgerError(f"{prefix}.lesson_id is invalid")
        version = _text(item["version"], f"{prefix}.version")
        identity = (lesson_id, version)
        if identity in seen:
            raise LedgerError(f"{name}.selected contains a duplicate lesson")
        seen.add(identity)
        normalized.append({"lesson_id": lesson_id, "version": version})
    return {"selection_digest": selection_digest, "selected": normalized}


def _strict_nested_fields(event):
    nested_contracts = (
        ("cost", set(confidence.COST_INT_FIELDS) | set(confidence.COST_NUM_FIELDS)),
        ("lesson", set(confidence.LESSON_FIELDS)),
        ("security_lesson", {"invariant", "counter_probe"}),
    )
    for field, allowed in nested_contracts:
        value = event.get(field)
        if value is not None and (not isinstance(value, dict) or set(value) - allowed):
            raise LedgerError(f"event.{field} contains unknown fields or is not an object")
    if "lesson_application" in event:
        _lesson_application(event["lesson_application"], "event.lesson_application")


def _normalize_event(event):
    def normalize(value, name):
        if isinstance(value, dict):
            return {key: normalize(item, f"{name}.{key}") for key, item in value.items()}
        if isinstance(value, list):
            return [normalize(item, f"{name}[]") for item in value]
        if isinstance(value, str):
            return _text(value, name)
        return value

    normalized = normalize(event, "event")
    normalized["ts"] = _timestamp_text(normalized["ts"], "event.ts")
    if not normalized["gate_covered"]:
        normalized.pop("gate_name", None)
    if not normalized["critic_covered"]:
        normalized.pop("critic_name", None)
    cost = normalized.get("cost")
    if isinstance(cost, dict):
        for field in confidence.COST_NUM_FIELDS:
            if field in cost:
                cost[field] = float(cost[field]) or 0.0
        if not cost:
            normalized.pop("cost")
    understanding = normalized.get("understanding")
    if isinstance(understanding, dict):
        understanding["mismatch_categories"] = sorted(
            understanding["mismatch_categories"])
    return normalized


def _strict_event(event, *, require_namespace=True, allow_lesson_application=False):
    if not isinstance(event, dict):
        raise LedgerError("event must be a JSON object")
    schema_version = event.get("schema_version")
    allowed = EVENT_BASE_FIELDS | (EVENT_V2_FIELDS if schema_version == 2 else set())
    unknown = sorted(set(event) - allowed)
    if unknown:
        raise LedgerError("event contains unknown fields: " + ", ".join(unknown))
    if "lesson_application" in event and not allow_lesson_application:
        raise LedgerError(
            "event.lesson_application may only be derived by delegation settle")
    if require_namespace and not (EVIDENCE_NAMESPACE_FIELDS | {"provider"}).issubset(event):
        raise LedgerError("event is missing its explicit evidence namespace or provider")
    if "migrated_from_record_digest" in event:
        _digest(event["migrated_from_record_digest"], "event.migrated_from_record_digest")
    for field in (
            "attempt_receipt_digest", "prepared_delegation_digest",
            "lesson_selection_digest"):
        if field in event:
            _digest(event[field], f"event.{field}")
    _strict_nested_fields(event)
    try:
        confidence.validate_record(event)
    except ValueError as exc:
        raise LedgerError(str(exc)) from exc
    normalized = _normalize_event(event)
    try:
        confidence.validate_record(normalized)
    except ValueError as exc:
        raise LedgerError(str(exc)) from exc
    return normalized


def _verify_migration(event, records):
    migrated_from = event.get("migrated_from_record_digest")
    if migrated_from is None:
        return
    source = records.get(migrated_from)
    if source is None:
        raise LedgerError("migrated event source digest is absent from the ledger")
    enriched_fields = EVIDENCE_NAMESPACE_FIELDS | {
        "provider", "migrated_from_record_digest",
    }
    original_payload = {
        key: value for key, value in event.items() if key not in enriched_fields}
    if original_payload != source:
        raise LedgerError("migrated event changes its source observation")


def _ledger_records(raw):
    records = {}
    if raw is None:
        return records
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise LedgerError(f"delegation ledger is not UTF-8: {exc}") from exc
    for lineno, line in enumerate(text.splitlines(), 1):
        if not line.strip():
            continue
        try:
            event = json.loads(line)
            event = _strict_event(
                event, require_namespace=False, allow_lesson_application=True)
        except (json.JSONDecodeError, ValueError) as exc:
            raise LedgerError(f"delegation ledger line {lineno} is invalid: {exc}") from exc
        record_digest = digest_json(event)
        if record_digest in records:
            raise LedgerError(f"delegation ledger has duplicate record digest: {record_digest}")
        records[record_digest] = event
    for event in records.values():
        _verify_migration(event, records)
    return records


def _record_event(root, event, *, derived_lesson_application=None):
    event = _strict_event(event)
    if derived_lesson_application is not None:
        event = dict(event)
        event["lesson_application"] = _lesson_application(
            derived_lesson_application, "derived_lesson_application")
        event = _strict_event(event, allow_lesson_application=True)
    record_digest = digest_json(event)
    payload = (canonical_json(event) + "\n").encode("utf-8")
    with locked_state(root) as locked:
        ledger_path = locked / LEDGER_NAME
        records = _ledger_records(_read_runtime_bytes(ledger_path, missing_ok=True))
        if record_digest in records:
            return {
                "schema_version": 1,
                "appended": False,
                "record_digest": record_digest,
                "evidence_handle": f"{LEDGER_NAME}#sha256={record_digest}",
            }
        for field in ("attempt_receipt_digest", "prepared_delegation_digest"):
            provenance_digest = event.get(field)
            if provenance_digest is not None and any(
                    item.get(field) == provenance_digest
                    for item in records.values()):
                raise LedgerError(f"{field} is already settled by a different event")
        _verify_migration(event, records)
        existing = _read_runtime_bytes(ledger_path, missing_ok=True) or b""
        if len(existing) + len(payload) > 16 * 1024 * 1024:
            raise LedgerError("delegation ledger would exceed 16 MiB")
        # ponytail: whole-file atomic replacement is intentionally O(n); the
        # bounded 16 MiB local ledger prefers crash safety over an append WAL.
        _atomic_bytes(ledger_path, existing + payload)
    return {
        "schema_version": 1,
        "appended": True,
        "record_digest": record_digest,
        "evidence_handle": f"{LEDGER_NAME}#sha256={record_digest}",
    }


def record_event(root, event):
    """Record a direct Sol event; lesson attribution is never caller supplied."""
    return _record_event(root, event)


def _record_settled_event(root, event, lesson_application):
    """Internal settlement seam that adds verified PreparedDelegation lessons."""
    return _record_event(
        root, event, derived_lesson_application=lesson_application)


def _lesson(value, name="lesson"):
    if not isinstance(value, dict) or set(value) != set(LESSON_FIELDS):
        raise LedgerError(f"{name} must contain exactly {', '.join(LESSON_FIELDS)}")
    return {field: _text(value[field], f"{name}.{field}") for field in LESSON_FIELDS}


def _scope(value, name="scope"):
    if not isinstance(value, dict) or not value:
        raise LedgerError(f"{name} must be a non-empty object")
    unknown = sorted(set(value) - set(SCOPE_FIELDS))
    if unknown:
        raise LedgerError(f"{name} contains unknown fields: " + ", ".join(unknown))
    missing = sorted(ACTIVATION_SCOPE_REQUIRED_FIELDS - set(value))
    if missing:
        raise LedgerError(
            f"{name} is missing required namespace/route fields: " + ", ".join(missing))
    return {field: _text(value[field], f"{name}.{field}") for field in sorted(value)}


def _record_dimension(event, field):
    if field in event:
        return event[field]
    understanding = event.get("understanding")
    if isinstance(understanding, dict) and field in understanding:
        return understanding[field]
    return None


def _event_matches_scope(event, scope):
    return all(_record_dimension(event, field) == expected for field, expected in scope.items())


def _empty_registry(now):
    return {"schema_version": REGISTRY_SCHEMA_VERSION, "updated_at": now, "lessons": []}


def _registry(raw, now):
    if raw is None:
        return _empty_registry(now)
    try:
        value = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise LedgerError(f"lesson registry is not valid UTF-8 JSON: {exc}") from exc
    if not isinstance(value, dict) or set(value) != REGISTRY_FIELDS:
        raise LedgerError("lesson registry has unknown or missing fields")
    if value.get("schema_version") != REGISTRY_SCHEMA_VERSION:
        raise LedgerError("lesson registry schema_version is unsupported")
    updated_at = _timestamp_text(value.get("updated_at"), "registry.updated_at")
    lessons = value.get("lessons")
    if not isinstance(lessons, list):
        raise LedgerError("lesson registry lessons must be a list")
    seen = set()
    normalized = []
    for index, entry in enumerate(lessons):
        prefix = f"registry.lessons[{index}]"
        if not isinstance(entry, dict) or set(entry) != REGISTRY_LESSON_FIELDS:
            raise LedgerError(f"{prefix} has unknown or missing fields")
        lesson_id = _text(entry["lesson_id"], f"{prefix}.lesson_id", maximum=80)
        if not LESSON_ID.fullmatch(lesson_id):
            raise LedgerError(f"{prefix}.lesson_id is invalid")
        if lesson_id in seen:
            raise LedgerError(f"duplicate lesson_id: {lesson_id}")
        seen.add(lesson_id)
        status_value = entry.get("status")
        if status_value not in ("active", "inactive"):
            raise LedgerError(f"{prefix}.status must be active or inactive")
        handles = entry.get("evidence_handles")
        if not isinstance(handles, list) or len(handles) < 2:
            raise LedgerError(f"{prefix}.evidence_handles needs at least 2 unique digests")
        handles = [_digest(item, f"{prefix}.evidence_handles") for item in handles]
        if len(handles) != len(set(handles)):
            raise LedgerError(f"{prefix}.evidence_handles needs at least 2 unique digests")
        activated_by = _text(entry.get("activated_by"), f"{prefix}.activated_by")
        if activated_by != "sol":
            raise LedgerError(f"{prefix}.activated_by must be sol")
        activated_at = _timestamp_text(entry.get("activated_at"), f"{prefix}.activated_at")
        expires_at = _timestamp_text(entry.get("expires_at"), f"{prefix}.expires_at")
        if _timestamp(expires_at, f"{prefix}.expires_at") <= _timestamp(
                activated_at, f"{prefix}.activated_at"):
            raise LedgerError(f"{prefix}.expires_at must follow activated_at")
        deactivated_at = entry.get("deactivated_at")
        deactivate_reason = entry.get("deactivate_reason")
        if status_value == "active":
            if deactivated_at is not None or deactivate_reason is not None:
                raise LedgerError(f"{prefix} active lesson has deactivation fields")
        else:
            deactivated_at = _timestamp_text(deactivated_at, f"{prefix}.deactivated_at")
            if _timestamp(deactivated_at, f"{prefix}.deactivated_at") < _timestamp(
                    activated_at, f"{prefix}.activated_at"):
                raise LedgerError(f"{prefix}.deactivated_at predates activated_at")
            deactivate_reason = _text(deactivate_reason, f"{prefix}.deactivate_reason")
        normalized.append({
            "lesson_id": lesson_id,
            "status": status_value,
            "lesson": _lesson(entry.get("lesson"), f"{prefix}.lesson"),
            "scope": _scope(entry.get("scope"), f"{prefix}.scope"),
            "evidence_handles": handles,
            "activated_at": activated_at,
            "activated_by": "sol",
            "expires_at": expires_at,
            "decision_reason": _text(entry.get("decision_reason"), f"{prefix}.decision_reason"),
            "deactivated_at": deactivated_at,
            "deactivate_reason": deactivate_reason,
        })
    latest_change = max(
        (_timestamp(item["deactivated_at"] or item["activated_at"], "registry change")
         for item in normalized),
        default=_timestamp(updated_at, "registry.updated_at"),
    )
    if _timestamp(updated_at, "registry.updated_at") < latest_change:
        raise LedgerError("registry.updated_at predates a lesson state change")
    return {"schema_version": 1, "updated_at": updated_at, "lessons": normalized}


def _verify_handles(entry, records, *, activated_at=None):
    logical_parents = []
    final_receipts = []
    for record_digest in entry["evidence_handles"]:
        event = records.get(record_digest)
        if event is None:
            raise LedgerError(
                f"lesson {entry['lesson_id']} evidence is absent from the ledger: {record_digest}")
        if not _event_matches_scope(event, entry["scope"]):
            raise LedgerError(
                f"lesson {entry['lesson_id']} evidence does not match its activation scope")
        understanding = event.get("understanding")
        if not isinstance(understanding, dict):
            raise LedgerError(
                f"lesson {entry['lesson_id']} evidence lacks a distinct attempt receipt")
        if activated_at is not None and _timestamp(event["ts"], "evidence.ts") > _timestamp(
                activated_at, "activated_at"):
            raise LedgerError(
                f"lesson {entry['lesson_id']} evidence postdates activation")
        logical_parents.append(understanding["logical_parent_packet_id"])
        final_receipts.append(understanding["final_receipt_digest"])
    if (len(logical_parents) != len(set(logical_parents))
            or len(final_receipts) != len(set(final_receipts))):
        raise LedgerError(
            f"lesson {entry['lesson_id']} needs distinct adjudicated attempts")


def activate_lesson(root, activation, now=None):
    now = _now_text(now)
    if not isinstance(activation, dict) or set(activation) != ACTIVATION_FIELDS:
        raise LedgerError("activation has unknown or missing fields")
    if activation.get("schema_version") != ACTIVATION_SCHEMA_VERSION:
        raise LedgerError("activation schema_version is unsupported")
    lesson_id = _text(activation.get("lesson_id"), "activation.lesson_id", maximum=80)
    if not LESSON_ID.fullmatch(lesson_id):
        raise LedgerError("activation.lesson_id is invalid")
    if activation.get("activated_by") != "sol":
        raise LedgerError("activation.activated_by must be sol")
    handles = activation.get("evidence_record_digests")
    if not isinstance(handles, list) or len(handles) < 2:
        raise LedgerError("activation requires at least 2 unique evidence record digests")
    handles = [_digest(item, "activation.evidence_record_digests") for item in handles]
    if len(handles) != len(set(handles)):
        raise LedgerError("activation requires at least 2 unique evidence record digests")
    expires_at = _timestamp_text(activation.get("expires_at"), "activation.expires_at")
    if _timestamp(expires_at, "activation.expires_at") <= _timestamp(now, "now"):
        raise LedgerError("activation.expires_at must be later than activation time")
    entry = {
        "lesson_id": lesson_id,
        "status": "active",
        "lesson": _lesson(activation.get("lesson"), "activation.lesson"),
        "scope": _scope(activation.get("scope"), "activation.scope"),
        "evidence_handles": handles,
        "activated_at": now,
        "activated_by": "sol",
        "expires_at": expires_at,
        "decision_reason": _text(activation.get("decision_reason"), "activation.decision_reason"),
        "deactivated_at": None,
        "deactivate_reason": None,
    }
    with locked_state(root) as locked:
        records = _ledger_records(_read_runtime_bytes(locked / LEDGER_NAME, missing_ok=True))
        _verify_handles(entry, records, activated_at=now)
        registry = _registry(_read_runtime_bytes(locked / REGISTRY_NAME, missing_ok=True), now)
        if _timestamp(now, "now") < _timestamp(registry["updated_at"], "registry.updated_at"):
            raise LedgerError("activation time predates registry.updated_at")
        if any(item["lesson_id"] == lesson_id for item in registry["lessons"]):
            raise LedgerError(f"lesson_id already exists: {lesson_id}")
        registry["lessons"].append(entry)
        registry["lessons"].sort(key=lambda item: item["lesson_id"])
        registry["updated_at"] = now
        _atomic_json(locked / REGISTRY_NAME, registry)
    return entry


def deactivate_lesson(root, lesson_id, reason, now=None):
    now = _now_text(now)
    lesson_id = _text(lesson_id, "lesson_id", maximum=80)
    reason = _text(reason, "deactivate_reason")
    with locked_state(root) as locked:
        registry_path = locked / REGISTRY_NAME
        registry = _registry(_read_runtime_bytes(registry_path, missing_ok=False), now)
        if _timestamp(now, "now") < _timestamp(registry["updated_at"], "registry.updated_at"):
            raise LedgerError("deactivation time predates registry.updated_at")
        matches = [item for item in registry["lessons"] if item["lesson_id"] == lesson_id]
        if not matches:
            raise LedgerError(f"unknown lesson_id: {lesson_id}")
        entry = matches[0]
        if entry["status"] != "active":
            raise LedgerError(f"lesson is already inactive: {lesson_id}")
        entry["status"] = "inactive"
        entry["deactivated_at"] = now
        entry["deactivate_reason"] = reason
        registry["updated_at"] = now
        _atomic_json(registry_path, registry)
    return entry


def validate_request(request):
    if not isinstance(request, dict):
        raise LedgerError("selection request must be an object")
    allowed = {"schema_version"} | REQUEST_REQUIRED_FIELDS | REQUEST_OPTIONAL_FIELDS
    if set(request) - allowed or not REQUEST_REQUIRED_FIELDS.issubset(request):
        raise LedgerError("selection request has unknown or missing fields")
    if request.get("schema_version") != REQUEST_SCHEMA_VERSION:
        raise LedgerError("selection request schema_version is unsupported")
    normalized = {"schema_version": 1}
    for field in SCOPE_FIELDS:
        if field in request:
            normalized[field] = _text(request[field], f"request.{field}")
    return normalized


def _selection_entry(entry):
    return {
        "lesson_id": entry["lesson_id"],
        "version": entry["lesson"]["version"],
        "evidence_handles": [
            f"{LEDGER_NAME}#sha256={item}" for item in entry["evidence_handles"]],
    }


def select_lessons(root, request, now=None):
    request = validate_request(request)
    now = _now_text(now)
    with locked_state(root) as locked:
        registry = _registry(_read_runtime_bytes(locked / REGISTRY_NAME, missing_ok=True), now)
        if _timestamp(now, "now") < _timestamp(registry["updated_at"], "registry.updated_at"):
            raise LedgerError("selection time predates registry.updated_at")
        records = _ledger_records(_read_runtime_bytes(locked / LEDGER_NAME, missing_ok=True))
        now_dt = _timestamp(now, "now")
        for entry in registry["lessons"]:
            if (entry["status"] == "active"
                    and _timestamp(entry["expires_at"], "expires_at") > now_dt):
                _verify_handles(entry, records, activated_at=entry["activated_at"])
    selected = []
    excluded = []
    now_dt = _timestamp(now, "now")
    for entry in registry["lessons"]:
        reason = None
        if entry["status"] != "active":
            reason = "inactive"
        elif _timestamp(entry["expires_at"], "expires_at") <= now_dt:
            reason = "expired"
        elif not all(request.get(field) == value for field, value in entry["scope"].items()):
            reason = "scope_mismatch"
        if reason is None:
            selected.append(entry)
        else:
            excluded.append({"lesson_id": entry["lesson_id"], "reason": reason})
    selected.sort(
        key=lambda item: (_timestamp(item["activated_at"], "activated_at"), item["lesson_id"]),
        reverse=True,
    )
    applicable = [_selection_entry(entry) for entry in selected]
    blocked = len(selected) > MAX_SELECTED_LESSONS
    included = [] if blocked else selected
    excluded.sort(key=lambda item: (item["lesson_id"], item["reason"]))
    result = {
        "schema_version": SELECTION_RECEIPT_SCHEMA_VERSION,
        "status": "blocked" if blocked else "ready",
        "now": now,
        "request": request,
        "request_digest": digest_json(request),
        "candidate_lessons": [entry["lesson"] for entry in included],
        "applicable": applicable,
        "selected": [_selection_entry(entry) for entry in included],
        "excluded": excluded,
        "blocking": ({
            "reason": "lesson_capacity_conflict",
            "applicable_count": len(selected),
            "limit": MAX_SELECTED_LESSONS,
        } if blocked else None),
        "mechanism": {
            "mutates_policy": False,
            "mutates_routes": False,
            "mutates_prompts": False,
            "activation_owner": "sol",
        },
    }
    result["selection_digest"] = digest_json(result)
    return result


def _application_contains(event, lesson_id, version):
    application = event.get("lesson_application")
    return isinstance(application, dict) and {
        "lesson_id": lesson_id, "version": version,
    } in application["selected"]


def _outcome_counts(events):
    return {
        outcome: sum(item["outcome"] == outcome for item in events)
        for outcome in confidence.OUTCOMES
    }


def evaluate_lessons(root, request, now=None):
    """Return a read-only, non-promoting report for the exact request scope."""
    request = validate_request(request)
    now = _now_text(now)
    with locked_state(root) as locked:
        registry = _registry(
            _read_runtime_bytes(locked / REGISTRY_NAME, missing_ok=True), now)
        records = _ledger_records(
            _read_runtime_bytes(locked / LEDGER_NAME, missing_ok=True))
        for entry in registry["lessons"]:
            _verify_handles(entry, records, activated_at=entry["activated_at"])

    now_dt = _timestamp(now, "now")
    reports = []
    for entry in registry["lessons"]:
        if any(request[field] != entry["scope"][field]
               for field in EVALUATION_BOUNDARY_FIELDS):
            continue
        lesson_id = entry["lesson_id"]
        version = entry["lesson"]["version"]
        evidence = [records[digest] for digest in entry["evidence_handles"]]
        comparable = [
            event for event in records.values()
            if _event_matches_scope(event, entry["scope"])
        ]
        applied = [
            event for event in comparable
            if _application_contains(event, lesson_id, version)
        ]
        without = [
            event for event in comparable
            if "lesson_application" in event
            and not _application_contains(event, lesson_id, version)
        ]
        applied_identities = {
            (
                event["understanding"]["logical_parent_packet_id"],
                event["understanding"]["final_receipt_digest"],
            )
            for event in applied if isinstance(event.get("understanding"), dict)
        }
        outcomes = _outcome_counts(applied)
        without_outcomes = _outcome_counts(without)
        accepted = outcomes["accepted_first_pass"] + outcomes["accepted_after_rework"]
        if not applied:
            improvement = "unobserved"
        elif outcomes["rejected"]:
            improvement = "counterevidence_observed"
        elif accepted >= 2 and without_outcomes["rejected"]:
            improvement = "positive_observation_needs_holdout"
        else:
            improvement = "insufficient_comparable_evidence"

        security_values = [event.get("security_lesson") for event in evidence]
        guard_candidate = (
            all(isinstance(value, dict) for value in security_values)
            and len({canonical_json(value) for value in security_values}) == 1
        )
        mismatched = sorted(
            field for field, expected in entry["scope"].items()
            if request.get(field) != expected
        )
        namespaces_match = all(
            request.get(field) == entry["scope"].get(field)
            for field in EVIDENCE_NAMESPACE_FIELDS
        )
        dependency_mismatches = sorted(
            set(mismatched) & DEPENDENCY_SCOPE_FIELDS)
        expired = _timestamp(entry["expires_at"], "expires_at") <= now_dt
        stale_reasons = (["expired"] if expired else [])
        if namespaces_match:
            stale_reasons.extend(
                f"dependency_mismatch:{field}" for field in dependency_mismatches)
        stale = bool(stale_reasons)
        if entry["status"] != "active" or stale:
            recommendation = "retire"
        elif outcomes["rejected"]:
            recommendation = "narrow"
        elif guard_candidate:
            recommendation = "guard_candidate"
        else:
            recommendation = "keep"
        reports.append({
            "lesson_id": lesson_id,
            "version": version,
            "registry_status": entry["status"],
            "source_error_proven_by_sol": True,
            "source_evidence_count": len(entry["evidence_handles"]),
            "source_evidence_handles": [
                f"{LEDGER_NAME}#sha256={digest}"
                for digest in entry["evidence_handles"]
            ],
            "source_evidence_outcomes": _outcome_counts(evidence),
            "applicable_to_request": not mismatched and not expired
            and entry["status"] == "active",
            "scope_mismatches": mismatched,
            "stale": stale,
            "stale_reasons": stale_reasons,
            "applied_distinct_attempts": len(applied_identities),
            "outcomes_with_lesson": outcomes,
            "outcomes_without_lesson": without_outcomes,
            "improvement_evidence": improvement,
            "counterevidence_observed": outcomes["rejected"] > 0,
            "machine_guard_candidate": guard_candidate,
            "recommendation": recommendation,
        })
    reports.sort(key=lambda item: (item["lesson_id"], item["version"]))
    result = {
        "schema_version": LESSON_EVALUATION_SCHEMA_VERSION,
        "now": now,
        "request": request,
        "request_digest": digest_json(request),
        "lessons": reports,
        "mechanism": {
            "mutates_registry": False,
            "mutates_policy": False,
            "mutates_routes": False,
            "promotion_owner": "sol",
        },
    }
    result["report_digest"] = digest_json(result)
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    record_cmd = sub.add_parser("record")
    record_cmd.add_argument("--event", required=True)
    record_cmd.add_argument("--state-root")
    activate_cmd = sub.add_parser("activate")
    activate_cmd.add_argument("--activation", required=True)
    activate_cmd.add_argument("--state-root")
    activate_cmd.add_argument("--now")
    deactivate_cmd = sub.add_parser("deactivate")
    deactivate_cmd.add_argument("--lesson-id", required=True)
    deactivate_cmd.add_argument("--reason", required=True)
    deactivate_cmd.add_argument("--state-root")
    deactivate_cmd.add_argument("--now")
    select_cmd = sub.add_parser("select")
    select_cmd.add_argument("--request", required=True)
    select_cmd.add_argument("--state-root")
    select_cmd.add_argument("--now")
    evaluate_cmd = sub.add_parser("evaluate-lessons")
    evaluate_cmd.add_argument("--request", required=True)
    evaluate_cmd.add_argument("--state-root")
    evaluate_cmd.add_argument("--now")
    args = parser.parse_args(argv)
    try:
        if args.command == "record":
            result = record_event(args.state_root, _read_json_file(args.event, "event"))
        elif args.command == "activate":
            result = activate_lesson(
                args.state_root, _read_json_file(args.activation, "activation"), args.now)
        elif args.command == "deactivate":
            result = deactivate_lesson(
                args.state_root, args.lesson_id, args.reason, args.now)
        elif args.command == "select":
            result = select_lessons(
                args.state_root, _read_json_file(args.request, "selection request"), args.now)
        else:
            result = evaluate_lessons(
                args.state_root, _read_json_file(args.request, "selection request"), args.now)
    except (LedgerError, OSError, ValueError) as exc:
        print(f"delegation-ledger: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True, allow_nan=False))
    if args.command == "select" and result.get("status") == "blocked":
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())

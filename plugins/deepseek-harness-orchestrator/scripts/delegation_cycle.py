#!/usr/bin/env python3
"""Provider-neutral prepare/settle enforcement for current Orch delegation.

This thin wrapper composes the existing selector, Brief compiler, AttemptReceipt
validator and event ledger.  It owns no activation, routing or acceptance
authority and persists no second state store.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import sys
from pathlib import Path

import brief_compiler as brief
import delegation_ledger as ledger


PREPARED_FIELDS = {
    "schema_version", "prepared_at", "resolved_packet",
    "resolved_packet_digest", "lesson_selection_receipt", "compiled_brief",
    "compiled_brief_digest", "route_identity", "route_manifest_digest",
    "accepted_understanding_receipt_digest", "prepared_delegation_digest",
}
SELECTION_V1_FIELDS = {
    "schema_version", "now", "request", "request_digest",
    "candidate_lessons", "selected", "excluded", "mechanism",
    "selection_digest",
}
SELECTION_V2_FIELDS = SELECTION_V1_FIELDS | {
    "status", "applicable", "blocking",
}
PREPARATION_BLOCKED_FIELDS = {
    "schema_version", "status", "blocked_at", "reason", "source_packet_id",
    "source_packet_digest", "lesson_selection_receipt", "route_identity",
    "route_manifest_digest", "preparation_blocked_digest",
}
ROUTE_IDENTITY_FIELDS = {
    "route_id", "provider", "model", "harness", "harness_release",
    "reasoning", "agent_mode",
}
COMPILED_FIELDS = {
    "schema_version", "brief_version", "packet_id", "route_id",
    "stable_prefix", "stable_prefix_digest", "context_digest", "skill_digest",
    "understanding_policy", "invocation_plan", "markdown",
}
COMPILED_INVOCATION_FIELDS = {
    "harness", "harness_release", "harness_commit", "agent_mode",
    "native_preset", "model_provider", "model", "reasoning",
    "capability_profile",
}


class CycleError(ValueError):
    """A fail-closed prepare/settle contract violation."""


def _read_json(path, label):
    try:
        raw = Path(path).read_bytes()
    except OSError as exc:
        raise CycleError(f"cannot read {label}: {exc}") from exc
    if len(raw) > ledger.MAX_INPUT_BYTES:
        raise CycleError(f"{label} exceeds {ledger.MAX_INPUT_BYTES} bytes")
    try:
        return json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise CycleError(f"{label} is not valid UTF-8 JSON: {exc}") from exc


def _sha(value, label):
    try:
        return ledger._digest(value, label)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc


def _selection_item(value, label):
    try:
        if not isinstance(value, dict) or set(value) != {
                "lesson_id", "version", "evidence_handles"}:
            raise CycleError(f"{label} entry is invalid")
        lesson_id = ledger._text(
            value["lesson_id"], f"{label}.lesson_id", maximum=80)
        if not ledger.LESSON_ID.fullmatch(lesson_id):
            raise CycleError(f"{label}.lesson_id is invalid")
        version = ledger._text(value["version"], f"{label}.version")
        handles = value["evidence_handles"]
        if not isinstance(handles, list) or len(handles) < 2:
            raise CycleError(f"{label} needs two evidence handles")
        for handle in handles:
            prefix = f"{ledger.LEDGER_NAME}#sha256="
            if not isinstance(handle, str) or not handle.startswith(prefix):
                raise CycleError(f"{label} evidence handle is invalid")
            _sha(handle[len(prefix):], f"{label} evidence digest")
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    normalized = {
        "lesson_id": lesson_id,
        "version": version,
        "evidence_handles": handles,
    }
    if normalized != value:
        raise CycleError(f"{label} entry is not normalized")
    return normalized


def _selection_receipt(value):
    if not isinstance(value, dict):
        raise CycleError("LessonSelectionReceipt must be an object")
    version = value.get("schema_version")
    expected_fields = SELECTION_V1_FIELDS if version == 1 else SELECTION_V2_FIELDS
    if set(value) != expected_fields:
        raise CycleError("LessonSelectionReceipt has unknown or missing fields")
    if version not in {1, 2}:
        raise CycleError("LessonSelectionReceipt schema_version is unsupported")
    try:
        request = ledger.validate_request(value["request"])
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    if request != value["request"]:
        raise CycleError("LessonSelectionReceipt request is not normalized")
    if value["request_digest"] != ledger.digest_json(request):
        raise CycleError("LessonSelectionReceipt request_digest mismatch")
    _sha(value["request_digest"], "LessonSelectionReceipt.request_digest")
    candidate_lessons = value["candidate_lessons"]
    selected = value["selected"]
    if (not isinstance(candidate_lessons, list) or not isinstance(selected, list)
            or len(candidate_lessons) != len(selected)
            or len(selected) > ledger.MAX_SELECTED_LESSONS):
        raise CycleError("LessonSelectionReceipt selected lessons are inconsistent")
    for index, (lesson_value, selection) in enumerate(zip(candidate_lessons, selected)):
        try:
            normalized_lesson = ledger._lesson(
                lesson_value, f"LessonSelectionReceipt.candidate_lessons[{index}]")
        except ledger.LedgerError as exc:
            raise CycleError(str(exc)) from exc
        if normalized_lesson != lesson_value:
            raise CycleError("LessonSelectionReceipt lesson text is not normalized")
        normalized_selection = _selection_item(selection, f"selected[{index}]")
        if normalized_selection["version"] != lesson_value["version"]:
            raise CycleError("LessonSelectionReceipt lesson version mismatch")
    exclusions = value["excluded"]
    if not isinstance(exclusions, list):
        raise CycleError("LessonSelectionReceipt exclusions must be a list")
    normalized_exclusions = []
    for exclusion in exclusions:
        if (not isinstance(exclusion, dict)
                or set(exclusion) != {"lesson_id", "reason"}):
            raise CycleError("LessonSelectionReceipt exclusion is invalid")
        try:
            normalized_exclusion = {
                "lesson_id": ledger._text(
                    exclusion["lesson_id"], "excluded.lesson_id", maximum=80),
                "reason": ledger._text(exclusion["reason"], "excluded.reason"),
            }
        except ledger.LedgerError as exc:
            raise CycleError(str(exc)) from exc
        if normalized_exclusion != exclusion:
            raise CycleError("LessonSelectionReceipt exclusion is not normalized")
        normalized_exclusions.append(normalized_exclusion)
    if value["mechanism"] != {
        "mutates_policy": False,
        "mutates_routes": False,
        "mutates_prompts": False,
        "activation_owner": "sol",
    }:
        raise CycleError("LessonSelectionReceipt mechanism is not bounded")
    if version == 2:
        applicable = value["applicable"]
        if not isinstance(applicable, list):
            raise CycleError("LessonSelectionReceipt applicable must be a list")
        normalized_applicable = [
            _selection_item(item, f"applicable[{index}]")
            for index, item in enumerate(applicable)
        ]
        if len({(item["lesson_id"], item["version"])
                for item in normalized_applicable}) != len(normalized_applicable):
            raise CycleError("LessonSelectionReceipt applicable contains duplicates")
        if any(item["reason"] not in {"inactive", "expired", "scope_mismatch"}
               for item in normalized_exclusions):
            raise CycleError("LessonSelectionReceipt v2 exclusion reason is invalid")
        applicable_ids = {item["lesson_id"] for item in normalized_applicable}
        excluded_ids = [item["lesson_id"] for item in normalized_exclusions]
        if (len(excluded_ids) != len(set(excluded_ids))
                or applicable_ids.intersection(excluded_ids)):
            raise CycleError("LessonSelectionReceipt lesson lists overlap or duplicate")
        if value["status"] == "ready":
            if value["blocking"] is not None or selected != applicable:
                raise CycleError("ready LessonSelectionReceipt must select every applicable lesson")
        elif value["status"] == "blocked":
            blocking = value["blocking"]
            if (candidate_lessons or selected
                    or not isinstance(blocking, dict)
                    or set(blocking) != {"reason", "applicable_count", "limit"}
                    or blocking["reason"] != "lesson_capacity_conflict"
                    or blocking["applicable_count"] != len(applicable)
                    or blocking["limit"] != ledger.MAX_SELECTED_LESSONS
                    or len(applicable) <= ledger.MAX_SELECTED_LESSONS):
                raise CycleError("blocked LessonSelectionReceipt is inconsistent")
        else:
            raise CycleError("LessonSelectionReceipt status must be ready or blocked")
    ledger._timestamp_text(value["now"], "LessonSelectionReceipt.now")
    unsigned = {key: item for key, item in value.items() if key != "selection_digest"}
    if value["selection_digest"] != ledger.digest_json(unsigned):
        raise CycleError("LessonSelectionReceipt selection_digest mismatch")
    _sha(value["selection_digest"], "LessonSelectionReceipt.selection_digest")
    return value


def _route_identity(compiled):
    if not isinstance(compiled, dict):
        raise CycleError("compiled Brief must be an object")
    route = compiled.get("invocation_plan")
    if not isinstance(route, dict) or set(route) != COMPILED_INVOCATION_FIELDS:
        raise CycleError("compiled Brief invocation_plan has unknown or missing fields")
    for field, item in route.items():
        try:
            ledger._text(item, f"compiled_brief.invocation_plan.{field}")
        except ledger.LedgerError as exc:
            raise CycleError(str(exc)) from exc
    route_id = compiled.get("route_id")
    try:
        ledger._text(route_id, "compiled_brief.route_id")
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    return {
        "route_id": route_id,
        "provider": route["model_provider"],
        "model": route["model"],
        "harness": route["harness"],
        "harness_release": route["harness_release"],
        "reasoning": route["reasoning"],
        "agent_mode": route["agent_mode"],
    }


def _route_identity_from_manifest(manifest, route_id):
    try:
        route = brief.load_route(manifest, route_id)
    except ValueError as exc:
        raise CycleError(str(exc)) from exc
    return {
        "route_id": route_id,
        "provider": route["model_target"]["provider"],
        "model": route["model_target"]["model"],
        "harness": route["harness"]["harness"],
        "harness_release": route["harness"]["release"],
        "reasoning": route["model_target"]["reasoning"],
        "agent_mode": route["agent_mode_id"],
    }, route["capability_profile_id"]


def _validate_request_route_identity(request, route_identity):
    request_identity = {
        "provider": request["provider"],
        "model": request["model"],
        "harness": request["harness"],
        "harness_release": request["harness_release"],
        "reasoning": request["reasoning"],
        "agent_mode": request["agent_mode"],
    }
    if request_identity != {
            key: route_identity[key] for key in request_identity}:
        raise CycleError("selection request does not match the frozen route identity")
    if request.get("runtime_host_route_id") != route_identity["route_id"]:
        raise CycleError(
            "selection request must bind the exact runtime_host_route_id")


def _effective_understanding_policy(packet, signals):
    try:
        policy = brief.understanding_policy(signals)
    except ValueError as exc:
        raise CycleError(str(exc)) from exc
    if packet.get("boundary_contracts"):
        policy = {
            "policy": "required",
            "reasons": sorted(
                {"boundary_contract"}
                | {reason for reason in policy["reasons"]
                   if reason in brief.REQUIRED_GATE_SIGNALS}),
        }
    return policy


def validate_preparation_blocked(value):
    if not isinstance(value, dict) or set(value) != PREPARATION_BLOCKED_FIELDS:
        raise CycleError("PreparationBlocked has unknown or missing fields")
    if value.get("schema_version") != 1 or value.get("status") != "blocked":
        raise CycleError("PreparationBlocked version or status is unsupported")
    if value.get("reason") != "lesson_capacity_conflict":
        raise CycleError("PreparationBlocked reason is unsupported")
    ledger._timestamp_text(value["blocked_at"], "PreparationBlocked.blocked_at")
    ledger._text(value["source_packet_id"], "PreparationBlocked.source_packet_id")
    _sha(value["source_packet_digest"], "PreparationBlocked.source_packet_digest")
    route_identity = value["route_identity"]
    if not isinstance(route_identity, dict) or set(route_identity) != ROUTE_IDENTITY_FIELDS:
        raise CycleError("PreparationBlocked route identity is invalid")
    for field, item in route_identity.items():
        ledger._text(item, f"PreparationBlocked.route_identity.{field}")
    selection = _selection_receipt(value["lesson_selection_receipt"])
    if selection.get("status") != "blocked":
        raise CycleError("PreparationBlocked needs a blocked LessonSelectionReceipt")
    _validate_request_route_identity(selection["request"], route_identity)
    _sha(value["route_manifest_digest"], "PreparationBlocked.route_manifest_digest")
    unsigned = {
        key: item for key, item in value.items()
        if key != "preparation_blocked_digest"
    }
    if value["preparation_blocked_digest"] != brief.digest(unsigned):
        raise CycleError("PreparationBlocked digest mismatch")
    _sha(
        value["preparation_blocked_digest"],
        "PreparationBlocked.preparation_blocked_digest",
    )
    return value


def _validate_compiled(compiled, packet, route_identity):
    if not isinstance(compiled, dict) or set(compiled) != COMPILED_FIELDS:
        raise CycleError("compiled Brief has unknown or missing fields")
    if compiled["schema_version"] != 1 or compiled["brief_version"] != brief.BRIEF_VERSION:
        raise CycleError("compiled Brief version is unsupported")
    if compiled["packet_id"] != packet["packet_id"]:
        raise CycleError("compiled Brief packet_id mismatch")
    if _route_identity(compiled) != route_identity:
        raise CycleError("compiled Brief route identity mismatch")
    if compiled["context_digest"] != brief.packet_context_digest(packet):
        raise CycleError("compiled Brief context digest mismatch")
    if compiled["stable_prefix_digest"] != hashlib.sha256(
            compiled["stable_prefix"].encode("utf-8")).hexdigest():
        raise CycleError("compiled Brief stable prefix digest mismatch")
    _sha(compiled["skill_digest"], "compiled_brief.skill_digest")
    if not isinstance(compiled["markdown"], str) or not compiled["markdown"]:
        raise CycleError("compiled Brief markdown is empty")
    policy = compiled["understanding_policy"]
    if (not isinstance(policy, dict) or set(policy) != {"policy", "reasons"}
            or policy["policy"] not in {"required", "skip"}):
        raise CycleError("compiled Brief understanding policy is invalid")


def validate_prepared(value):
    if not isinstance(value, dict) or set(value) != PREPARED_FIELDS:
        raise CycleError("PreparedDelegation has unknown or missing fields")
    if value.get("schema_version") != 1:
        raise CycleError("PreparedDelegation schema_version is unsupported")
    ledger._timestamp_text(value["prepared_at"], "PreparedDelegation.prepared_at")
    route_identity = value["route_identity"]
    if not isinstance(route_identity, dict) or set(route_identity) != ROUTE_IDENTITY_FIELDS:
        raise CycleError("PreparedDelegation route identity is invalid")
    for field, item in route_identity.items():
        ledger._text(item, f"PreparedDelegation.route_identity.{field}")
    packet = value["resolved_packet"]
    try:
        brief.validate_packet(packet)
    except ValueError as exc:
        raise CycleError(str(exc)) from exc
    if value["resolved_packet_digest"] != brief.digest(packet):
        raise CycleError("PreparedDelegation resolved packet digest mismatch")
    selection = _selection_receipt(value["lesson_selection_receipt"])
    if selection.get("status", "ready") != "ready":
        raise CycleError("PreparedDelegation cannot contain a blocked selection")
    _validate_request_route_identity(selection["request"], route_identity)
    if packet.get("candidate_lessons", []) != selection["candidate_lessons"]:
        raise CycleError(
            "resolved packet lesson text does not byte-match LessonSelectionReceipt")
    compiled = value["compiled_brief"]
    if value["compiled_brief_digest"] != brief.digest(compiled):
        raise CycleError("PreparedDelegation compiled Brief digest mismatch")
    _validate_compiled(compiled, packet, route_identity)
    request = selection["request"]
    if request["task_family"] != packet["task_family"]:
        raise CycleError("LessonSelectionReceipt task_family does not match the packet")
    if request["brief_version"] != compiled["brief_version"]:
        raise CycleError("LessonSelectionReceipt brief_version does not match the Brief")
    if request["profile"] != compiled["invocation_plan"]["capability_profile"]:
        raise CycleError("LessonSelectionReceipt profile does not match the Brief")
    if request["understanding_policy"] != compiled["understanding_policy"]["policy"]:
        raise CycleError(
            "LessonSelectionReceipt understanding_policy does not match the Brief")
    _sha(value["route_manifest_digest"], "PreparedDelegation.route_manifest_digest")
    accepted_understanding = value["accepted_understanding_receipt_digest"]
    if accepted_understanding is not None:
        _sha(
            accepted_understanding,
            "PreparedDelegation.accepted_understanding_receipt_digest",
        )
    unsigned = {
        key: item for key, item in value.items()
        if key != "prepared_delegation_digest"
    }
    if value["prepared_delegation_digest"] != brief.digest(unsigned):
        raise CycleError("PreparedDelegation digest mismatch")
    _sha(
        value["prepared_delegation_digest"],
        "PreparedDelegation.prepared_delegation_digest",
    )
    return value


def _require_existing_ledger(state_root):
    try:
        root = ledger.state_root(state_root, create=False)
        ledger._read_runtime_bytes(root / ledger.LEDGER_NAME, missing_ok=False)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    return root


def prepare(packet, selection_request, manifest, route_id, skills, signals,
            *, skills_root=None, accepted_understanding_receipt_digest=None,
            state_root=None, now=None):
    try:
        brief.validate_packet(packet)
    except ValueError as exc:
        raise CycleError(str(exc)) from exc
    if packet.get("candidate_lessons"):
        raise CycleError("source packet candidate_lessons must be absent or empty")
    root = _require_existing_ledger(state_root)
    try:
        selection_request = ledger.validate_request(selection_request)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    if selection_request.get("runtime_host_route_id") != route_id:
        raise CycleError(
            "selection request must bind the exact runtime_host_route_id")
    route_identity, capability_profile = _route_identity_from_manifest(
        manifest, route_id)
    _validate_request_route_identity(selection_request, route_identity)
    if selection_request["profile"] != capability_profile:
        raise CycleError("selection request profile does not match the frozen route manifest")
    if selection_request["task_family"] != packet["task_family"]:
        raise CycleError("selection request task_family does not match the packet")
    if selection_request["brief_version"] != brief.BRIEF_VERSION:
        raise CycleError("selection request brief_version does not match the compiler")
    policy = _effective_understanding_policy(packet, signals)
    if selection_request["understanding_policy"] != policy["policy"]:
        raise CycleError("selection request understanding_policy does not match the Brief")
    if accepted_understanding_receipt_digest is not None:
        _sha(
            accepted_understanding_receipt_digest,
            "accepted_understanding_receipt_digest",
        )
    try:
        selection = ledger.select_lessons(root, selection_request, now)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    selection = _selection_receipt(selection)
    if selection.get("status") == "blocked":
        blocked = {
            "schema_version": 1,
            "status": "blocked",
            "blocked_at": selection["now"],
            "reason": selection["blocking"]["reason"],
            "source_packet_id": packet["packet_id"],
            "source_packet_digest": brief.digest(packet),
            "lesson_selection_receipt": selection,
            "route_identity": route_identity,
            "route_manifest_digest": brief.digest(manifest),
        }
        blocked["preparation_blocked_digest"] = brief.digest(blocked)
        return validate_preparation_blocked(blocked)
    resolved = copy.deepcopy(packet)
    resolved["candidate_lessons"] = copy.deepcopy(selection["candidate_lessons"])
    try:
        compiled = brief.compile_brief(
            resolved, manifest, route_id, skills, signals,
            skills_root=skills_root,
        )
    except (OSError, ValueError) as exc:
        raise CycleError(str(exc)) from exc
    if _route_identity(compiled) != route_identity:
        raise CycleError("compiled Brief route identity does not match the manifest preflight")
    if compiled["understanding_policy"] != policy:
        raise CycleError("compiled Brief understanding policy changed after selection")
    _validate_compiled(compiled, resolved, route_identity)
    prepared = {
        "schema_version": 1,
        "prepared_at": selection["now"],
        "resolved_packet": resolved,
        "resolved_packet_digest": brief.digest(resolved),
        "lesson_selection_receipt": selection,
        "compiled_brief": compiled,
        "compiled_brief_digest": brief.digest(compiled),
        "route_identity": route_identity,
        "route_manifest_digest": brief.digest(manifest),
        "accepted_understanding_receipt_digest": (
            accepted_understanding_receipt_digest
        ),
    }
    prepared["prepared_delegation_digest"] = brief.digest(prepared)
    return validate_prepared(prepared)


def settle(prepared, attempt, event, *, state_root=None):
    prepared = validate_prepared(prepared)
    root = _require_existing_ledger(state_root)
    packet = prepared["resolved_packet"]
    compiled = prepared["compiled_brief"]
    selection_digest = prepared["lesson_selection_receipt"]["selection_digest"]
    selected_lessons = [
        {"lesson_id": item["lesson_id"], "version": item["version"]}
        for item in prepared["lesson_selection_receipt"]["selected"]
    ]
    lesson_application = {
        "selection_digest": selection_digest,
        "selected": selected_lessons,
    }
    try:
        attempt_result = brief.validate_attempt(
            attempt, packet, lesson_selection_digest=selection_digest)
    except ValueError as exc:
        raise CycleError(str(exc)) from exc
    invocation = attempt["invocation_plan"]
    route_identity = prepared["route_identity"]
    bound_understanding_digest = prepared[
        "accepted_understanding_receipt_digest"]
    expected_invocation = {
        "route_id": route_identity["route_id"],
        "harness": route_identity["harness"],
        "harness_release": route_identity["harness_release"],
        "model": route_identity["model"],
        "reasoning": route_identity["reasoning"],
        "agent_mode": route_identity["agent_mode"],
        "brief_version": compiled["brief_version"],
        "context_digest": compiled["context_digest"],
        "skill_digest": compiled["skill_digest"],
        "understanding_policy": compiled["understanding_policy"]["policy"],
        "understanding_receipt_digest": (
            bound_understanding_digest
            if bound_understanding_digest is not None
            else invocation["understanding_receipt_digest"]
        ),
        "lesson_selection_digest": selection_digest,
    }
    if invocation != expected_invocation:
        raise CycleError("AttemptReceipt invocation_plan does not match PreparedDelegation")
    try:
        event = ledger._strict_event(event)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    required_provenance = {
        "attempt_receipt_digest": attempt_result["receipt_digest"],
        "prepared_delegation_digest": prepared["prepared_delegation_digest"],
        "lesson_selection_digest": selection_digest,
    }
    if any(event.get(field) != value for field, value in required_provenance.items()):
        raise CycleError("Sol event does not bind prepared and attempt provenance")
    request = prepared["lesson_selection_receipt"]["request"]
    event_identity = {
        "deployment_namespace": event["deployment_namespace"],
        "owner_namespace": event["owner_namespace"],
        "project_namespace": event["project_namespace"],
        "policy_namespace": event["policy_namespace"],
        "task_family": event["task_family"],
        "provider": event["provider"],
        "model": event["model"],
        "harness": event["harness"],
        "profile": event["profile"],
        "reasoning": event["reasoning"],
        "harness_release": event["harness_release"],
        "agent_mode": event["agent_mode"],
        "brief_version": event["brief_version"],
        "understanding_policy": event["understanding_policy"],
        "toolchain_epoch": event["toolchain_epoch"],
    }
    if event_identity != {key: request[key] for key in event_identity}:
        raise CycleError("Sol event identity does not match LessonSelectionReceipt")
    if event["context_digest"] != compiled["context_digest"]:
        raise CycleError("Sol event context_digest mismatch")
    if event["skill_digest"] != compiled["skill_digest"]:
        raise CycleError("Sol event skill_digest mismatch")
    if event["outcome"] != attempt["status"]:
        raise CycleError("Sol event outcome does not match AttemptReceipt status")
    understanding = event.get("understanding")
    if not isinstance(understanding, dict):
        raise CycleError("Sol event lacks understanding evidence")
    if understanding["packet_digest"] != prepared["resolved_packet_digest"]:
        raise CycleError("Sol event packet_digest mismatch")
    if (bound_understanding_digest is not None
            and understanding["final_receipt_digest"]
            != bound_understanding_digest):
        raise CycleError("Sol event final UnderstandingReceipt digest mismatch")
    if (request.get("runtime_host_route_id") is not None
            and understanding["runtime_host_route_id"]
            != request["runtime_host_route_id"]):
        raise CycleError("Sol event runtime_host_route_id mismatch")
    try:
        recorded = ledger._record_settled_event(root, event, lesson_application)
    except ledger.LedgerError as exc:
        raise CycleError(str(exc)) from exc
    return {
        "schema_version": 1,
        "settled": True,
        "idempotent": not recorded["appended"],
        "record_digest": recorded["record_digest"],
        "evidence_handle": recorded["evidence_handle"],
        "lesson_application": lesson_application,
        **required_provenance,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    prepare_cmd = sub.add_parser("prepare")
    prepare_cmd.add_argument("--packet", required=True)
    prepare_cmd.add_argument("--selection-request", required=True)
    prepare_cmd.add_argument("--manifest", required=True)
    prepare_cmd.add_argument("--route", required=True)
    prepare_cmd.add_argument("--skill", action="append", default=[])
    prepare_cmd.add_argument("--signals")
    prepare_cmd.add_argument("--skills-root")
    prepare_cmd.add_argument("--accepted-understanding-receipt-digest")
    prepare_cmd.add_argument("--state-root")
    prepare_cmd.add_argument("--now")
    settle_cmd = sub.add_parser("settle")
    settle_cmd.add_argument("--prepared", required=True)
    settle_cmd.add_argument("--attempt", required=True)
    settle_cmd.add_argument("--event", required=True)
    settle_cmd.add_argument("--state-root")
    args = parser.parse_args(argv)
    try:
        if args.command == "prepare":
            result = prepare(
                _read_json(args.packet, "packet"),
                _read_json(args.selection_request, "selection request"),
                _read_json(args.manifest, "route manifest"),
                args.route,
                args.skill,
                _read_json(args.signals, "understanding signals") if args.signals else {},
                skills_root=args.skills_root,
                accepted_understanding_receipt_digest=(
                    args.accepted_understanding_receipt_digest
                ),
                state_root=args.state_root,
                now=args.now,
            )
        else:
            result = settle(
                _read_json(args.prepared, "PreparedDelegation"),
                _read_json(args.attempt, "AttemptReceipt"),
                _read_json(args.event, "Sol event"),
                state_root=args.state_root,
            )
    except (CycleError, ledger.LedgerError, OSError, ValueError) as exc:
        print(f"delegation-cycle: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
    if args.command == "prepare" and result.get("status") == "blocked":
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())

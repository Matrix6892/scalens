#!/usr/bin/env python3
"""Deterministic Orch Work Packet -> recipient-specific Brief compiler.

Pure Python standard library. Provider/model/mode facts live in the route
manifest; the common Work Packet is deliberately host-neutral.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MANIFEST = ROOT / "assets" / "capability-profiles.json"
BRIEF_VERSION = "orch-brief-v2"
PACKET_VERSION = 1
MAX_SKILL_BYTES = 256 * 1024
DATA_CLASSIFICATIONS = {"public", "private", "confidential"}
UNDERSTANDING_STATUSES = {"aligned", "needs_context", "conflict"}
ATTEMPT_STATUSES = {"accepted_first_pass", "accepted_after_rework", "rejected"}
BOUNDARY_RELATIONS = {"consumes", "provides", "changes"}
BOUNDARY_FIELDS = {"contract_id", "relation", "evidence", "oracle_index"}
FORBIDDEN_PACKET_KEYS = {
    "provider", "model", "harness", "reasoning", "agent_mode", "tools_mode"
}
REQUIRED_PACKET_FIELDS = (
    "packet_id", "task_family", "outcome", "deliverables", "non_goals",
    "constraints", "acceptance_oracles", "context_plan", "authority",
    "stop_conditions",
)
UNDERSTANDING_FIELDS = (
    "status", "restated_outcome", "deliverables", "non_goals", "constraints",
    "assumptions", "conflicts", "verification_plan", "first_action",
)
ATTEMPT_FIELDS = (
    "schema_version", "packet_id", "status", "invocation_plan", "actors",
    "checks", "usage", "result",
)
INVOCATION_FIELDS = (
    "route_id", "harness", "harness_release", "model", "reasoning",
    "agent_mode", "brief_version", "context_digest", "skill_digest",
    "understanding_policy", "understanding_receipt_digest",
)
LESSON_SELECTION_FIELD = "lesson_selection_digest"
ACTOR_FIELDS = (
    "actor_id", "session_id", "role", "model", "agent_mode",
    "required_skills", "skills_invoked", "skill_evidence",
)
REQUIRED_GATE_SIGNALS = {
    "new_task_family", "past_understanding_error", "cross_disciplinary",
    "medical_or_business", "external_effect",
}
SKIP_GATE_SIGNALS = {"exact_verification", "mechanical_change", "proven_repeat"}
DELIVERABLE_ORACLE = re.compile(
    r"^deliverables\[(\d+)\]\s*->\s*acceptance_oracles\[(\d+)\]\s*:\s*(.+)$"
)
IRRELEVANT_ORACLE = re.compile(
    r"^acceptance_oracles\[(\d+)\]\s*->\s*irrelevant\s*:\s*(.+)$"
)
BOUNDARY_ORACLE = re.compile(
    r"^boundary_contracts\[(\d+)\]\s*->\s*acceptance_oracles\[(\d+)\]\s*:\s*(.+)$"
)


def canonical_json(value) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def digest(value) -> str:
    return hashlib.sha256(canonical_json(value).encode()).hexdigest()


def packet_context_digest(packet) -> str:
    context = packet["context_plan"]
    boundaries = packet.get("boundary_contracts", [])
    return digest(
        {"context_plan": context, "boundary_contracts": boundaries}
        if boundaries else context
    )


def _nonempty(value, name):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{name} must be a non-empty string")
    return value.strip()


def _string_list(value, name):
    if not isinstance(value, list) or any(not isinstance(v, str) or not v.strip() for v in value):
        raise ValueError(f"{name} must be a list of non-empty strings")
    return [v.strip() for v in value]


def _packet_text(value, name):
    value = _nonempty(value, name)
    if "\n" in value or "\r" in value or "```" in value:
        raise ValueError(f"{name} must not inject Markdown structure")
    return value


def _packet_string_list(value, name):
    values = _string_list(value, name)
    return [_packet_text(item, f"{name}[{index}]") for index, item in enumerate(values)]


def validate_packet(packet):
    if not isinstance(packet, dict):
        raise ValueError("Work Packet must be an object")
    if packet.get("schema_version") != PACKET_VERSION:
        raise ValueError(f"Work Packet schema_version must be {PACKET_VERSION}")
    forbidden = sorted(FORBIDDEN_PACKET_KEYS.intersection(packet))
    if forbidden:
        raise ValueError("provider-specific fields belong in route facts: " + ", ".join(forbidden))
    for field in REQUIRED_PACKET_FIELDS:
        if field not in packet:
            raise ValueError(f"Work Packet missing {field}")
    for field in ("packet_id", "task_family", "outcome"):
        _packet_text(packet[field], field)
    data_classification = packet.get("data_classification", "private")
    if data_classification not in DATA_CLASSIFICATIONS:
        raise ValueError(
            "data_classification must be public, private, or confidential")
    for field in ("deliverables", "non_goals", "constraints", "acceptance_oracles", "stop_conditions"):
        _packet_string_list(packet[field], field)
    context = packet["context_plan"]
    if not isinstance(context, dict):
        raise ValueError("context_plan must be an object")
    if set(context) != {"must_know", "may_discover", "excluded", "relevant_failures"}:
        raise ValueError("context_plan must contain must_know, may_discover, excluded, relevant_failures")
    for field, value in context.items():
        _packet_string_list(value, f"context_plan.{field}")
    boundaries = packet.get("boundary_contracts", [])
    if not isinstance(boundaries, list):
        raise ValueError("boundary_contracts must be a list")
    contract_ids = set()
    for index, boundary in enumerate(boundaries):
        prefix = f"boundary_contracts[{index}]"
        if not isinstance(boundary, dict) or set(boundary) != BOUNDARY_FIELDS:
            raise ValueError(f"{prefix} must contain contract_id, relation, evidence, oracle_index")
        contract_id = _packet_text(boundary["contract_id"], f"{prefix}.contract_id")
        if contract_id in contract_ids:
            raise ValueError(f"duplicate boundary contract_id: {contract_id}")
        contract_ids.add(contract_id)
        relation = _packet_text(boundary["relation"], f"{prefix}.relation")
        if relation not in BOUNDARY_RELATIONS:
            raise ValueError(f"{prefix}.relation must be consumes, provides, or changes")
        _packet_text(boundary["evidence"], f"{prefix}.evidence")
        oracle_index = boundary["oracle_index"]
        if (isinstance(oracle_index, bool) or not isinstance(oracle_index, int)
                or oracle_index < 0 or oracle_index >= len(packet["acceptance_oracles"])):
            raise ValueError(f"{prefix}.oracle_index must reference an acceptance oracle")
    authority = packet["authority"]
    if not isinstance(authority, dict) or set(authority) != {"acceptance_owner", "worker_may_decide"}:
        raise ValueError("authority must contain acceptance_owner and worker_may_decide")
    _packet_text(authority["acceptance_owner"], "authority.acceptance_owner")
    _packet_string_list(authority["worker_may_decide"], "authority.worker_may_decide")
    lessons = packet.get("candidate_lessons", [])
    if not isinstance(lessons, list) or len(lessons) > 3:
        raise ValueError("candidate_lessons must contain at most 3 entries")
    for index, lesson in enumerate(lessons):
        if not isinstance(lesson, dict):
            raise ValueError(f"candidate_lessons[{index}] must be an object")
        for field in ("version", "cause", "falsifier", "holdout", "expiry", "rollback"):
            _packet_text(lesson.get(field), f"candidate_lessons[{index}].{field}")
    return packet


def load_route(manifest, route_id):
    if manifest.get("schemaVersion") != 2:
        raise ValueError("manifest schemaVersion must be 2")
    try:
        route = manifest["routes"][route_id]
        harness = manifest["harnesses"][route["harnessId"]]
        mode = manifest["agentModes"][route["agentModeId"]]
        model = manifest["modelTargets"][route["modelTargetId"]]
        capability = manifest["capabilityProfiles"][route["capabilityProfileId"]]
    except KeyError as exc:
        raise ValueError(f"unknown or incomplete route: {exc.args[0]}") from exc
    if route.get("status") != "proven":
        raise ValueError(f"route {route_id} is not proven")
    if route.get("selectionEnabled", True) is not True:
        raise ValueError(f"route {route_id} is disabled for new selection")
    if mode.get("status") != "proven":
        raise ValueError(f"agent mode {route['agentModeId']} is not proven")
    if mode.get("harnessId") != route["harnessId"]:
        raise ValueError("route agent mode belongs to another Harness")
    return {
        "route_id": route_id,
        "harness_id": route["harnessId"],
        "harness": harness,
        "agent_mode_id": route["agentModeId"],
        "agent_mode": mode,
        "model_target_id": route["modelTargetId"],
        "model_target": model,
        "capability_profile_id": route["capabilityProfileId"],
        "capability_profile": capability,
    }


def understanding_policy(signals):
    if not isinstance(signals, dict) or any(not isinstance(value, bool) for value in signals.values()):
        raise ValueError("understanding signals must be a boolean object")
    unknown = set(signals) - REQUIRED_GATE_SIGNALS - SKIP_GATE_SIGNALS
    if unknown:
        raise ValueError("unknown understanding signals: " + ", ".join(sorted(unknown)))
    reasons = sorted(name for name in REQUIRED_GATE_SIGNALS if signals.get(name))
    if reasons:
        return {"policy": "required", "reasons": reasons}
    skips = sorted(name for name in SKIP_GATE_SIGNALS if signals.get(name))
    return {
        "policy": "skip" if skips else "required",
        "reasons": skips or ["unproven_task_class"],
    }


def validate_understanding(receipt, packet, conflict_count=0):
    validate_packet(packet)
    if isinstance(conflict_count, bool) or not isinstance(conflict_count, int) or conflict_count < 0:
        raise ValueError("prior conflict count must be a non-negative integer")
    if not isinstance(receipt, dict) or set(receipt) != set(UNDERSTANDING_FIELDS):
        raise ValueError("UnderstandingReceipt has unknown or missing fields")
    if "score" in receipt:
        raise ValueError("UnderstandingReceipt must not contain a numeric score")
    status = receipt["status"]
    if status not in UNDERSTANDING_STATUSES:
        raise ValueError("UnderstandingReceipt status must be aligned, needs_context, or conflict")
    for field in ("restated_outcome", "first_action"):
        _nonempty(receipt[field], field)
    for field in ("deliverables", "non_goals", "constraints", "assumptions", "conflicts", "verification_plan"):
        _string_list(receipt[field], field)
    if status == "aligned" and receipt["conflicts"]:
        raise ValueError("aligned receipt cannot contain conflicts")
    if status != "aligned" and not receipt["conflicts"]:
        raise ValueError(f"{status} receipt must explain the mismatch")

    covered_deliverables = set()
    covered_oracles = set()
    covered_boundaries = set()
    for index, item in enumerate(receipt["verification_plan"]):
        mapping = DELIVERABLE_ORACLE.fullmatch(item)
        irrelevant = IRRELEVANT_ORACLE.fullmatch(item)
        boundary = BOUNDARY_ORACLE.fullmatch(item)
        if mapping:
            deliverable_index, oracle_index = map(int, mapping.group(1, 2))
            observation = mapping.group(3).strip()
            if deliverable_index >= len(packet["deliverables"]):
                raise ValueError(f"verification_plan[{index}] references an unknown deliverable")
            if oracle_index >= len(packet["acceptance_oracles"]):
                raise ValueError(f"verification_plan[{index}] references an unknown acceptance oracle")
            if (observation == packet["acceptance_oracles"][oracle_index]
                    or any(token in observation for token in ("&&", "||", ";", "`", "$("))):
                raise ValueError(f"verification_plan[{index}] must state an observation, not a shell command")
            covered_deliverables.add(deliverable_index)
            covered_oracles.add(oracle_index)
        elif boundary:
            boundary_index, oracle_index = map(int, boundary.group(1, 2))
            observation = boundary.group(3).strip()
            boundaries = packet.get("boundary_contracts", [])
            if boundary_index >= len(boundaries):
                raise ValueError(f"verification_plan[{index}] references an unknown boundary contract")
            if oracle_index >= len(packet["acceptance_oracles"]):
                raise ValueError(f"verification_plan[{index}] references an unknown acceptance oracle")
            if oracle_index != boundaries[boundary_index]["oracle_index"]:
                raise ValueError(
                    f"verification_plan[{index}] must use the boundary contract's frozen acceptance oracle")
            if boundary_index in covered_boundaries:
                raise ValueError(f"verification_plan[{index}] maps a boundary contract more than once")
            if (observation == packet["acceptance_oracles"][oracle_index]
                    or any(token in observation for token in ("&&", "||", ";", "`", "$("))):
                raise ValueError(f"verification_plan[{index}] must state an observation, not a shell command")
            covered_boundaries.add(boundary_index)
            covered_oracles.add(oracle_index)
        elif irrelevant:
            oracle_index = int(irrelevant.group(1))
            if oracle_index >= len(packet["acceptance_oracles"]):
                raise ValueError(f"verification_plan[{index}] references an unknown acceptance oracle")
            covered_oracles.add(oracle_index)
        else:
            raise ValueError(
                f"verification_plan[{index}] must map a deliverable to an acceptance oracle "
                "or boundary contract, or mark an oracle irrelevant"
            )
    if status == "aligned":
        missing_deliverables = set(range(len(packet["deliverables"]))) - covered_deliverables
        missing_oracles = set(range(len(packet["acceptance_oracles"]))) - covered_oracles
        missing_boundaries = set(range(len(packet.get("boundary_contracts", [])))) - covered_boundaries
        if missing_deliverables or missing_oracles or missing_boundaries:
            raise ValueError(
                "aligned receipt must cover every deliverable, boundary contract and acceptance oracle")
    return {
        "valid": True,
        "execute": status == "aligned",
        "stop_branch": status != "aligned" and conflict_count >= 1,
        "status": status,
        "receipt_digest": digest({"packet_id": packet["packet_id"], "receipt": receipt}),
    }


def understanding_skeleton(packet):
    """Emit the exact empty UnderstandingReceipt skeleton for a frozen packet."""
    validate_packet(packet)
    return {
        field: ([] if field in {
            "deliverables", "non_goals", "constraints", "assumptions",
            "conflicts", "verification_plan"
        } else "")
        for field in UNDERSTANDING_FIELDS
    }


class SkillPreflightError(ValueError):
    """A required skill cannot be resolved safely under the declared skills root."""


def _within(path, root):
    try:
        path.relative_to(root)
    except ValueError:
        return False
    return True


def preflight_skills(required, skills_root):
    """Resolve and digest every staged SKILL.md below one explicit root."""
    names = _string_list(required, "required skills")
    root = Path(skills_root).resolve()
    documents = []
    for name in names:
        handle = root / name
        if not handle.exists():
            raise SkillPreflightError(
                f"skill preflight: required skill '{name}' is missing under {root}")
        skill_dir = handle.resolve()
        if not _within(skill_dir, root):
            raise SkillPreflightError(
                f"skill preflight: required skill '{name}' escapes the skills root via symlink")
        if not (skill_dir / "SKILL.md").is_file():
            raise SkillPreflightError(
                f"skill preflight: required skill '{name}' is not a resolvable "
                "skill directory with a SKILL.md file")
        if not _within((handle / "SKILL.md").resolve(), root):
            raise SkillPreflightError(
                f"skill preflight: '{name}/SKILL.md' escapes the skills root via symlink")
        skill_path = (handle / "SKILL.md").resolve()
        try:
            content = skill_path.read_bytes()
        except OSError as exc:
            raise SkillPreflightError(
                f"skill preflight: cannot read '{name}/SKILL.md': {exc}") from exc
        if len(content) > MAX_SKILL_BYTES:
            raise SkillPreflightError(
                f"skill preflight: '{name}/SKILL.md' exceeds {MAX_SKILL_BYTES} bytes")
        documents.append({
            "name": name,
            "skill_md_sha256": hashlib.sha256(content).hexdigest(),
        })
    return {
        "schema_version": 1,
        "skills_root": str(root),
        "skills": names,
        "skill_documents": documents,
    }


def _sha256(value, name):
    value = _nonempty(value, name)
    if len(value) != 64 or any(char not in "0123456789abcdef" for char in value):
        raise ValueError(f"{name} must be a lowercase SHA-256 digest")
    return value


def validate_attempt(receipt, packet=None, lesson_selection_digest=None):
    """Validate a Sol-built receipt against durable per-actor evidence."""
    if not isinstance(receipt, dict) or set(receipt) != set(ATTEMPT_FIELDS):
        raise ValueError("AttemptReceipt has unknown or missing fields")
    if receipt["schema_version"] != 1:
        raise ValueError("AttemptReceipt schema_version must be 1")
    _nonempty(receipt["packet_id"], "packet_id")
    if receipt["status"] not in ATTEMPT_STATUSES:
        raise ValueError("AttemptReceipt status is invalid")

    invocation = receipt["invocation_plan"]
    invocation_fields = set(invocation) if isinstance(invocation, dict) else set()
    allowed_invocation_fields = {
        frozenset(INVOCATION_FIELDS),
        frozenset((*INVOCATION_FIELDS, LESSON_SELECTION_FIELD)),
    }
    if not isinstance(invocation, dict) or frozenset(invocation_fields) not in allowed_invocation_fields:
        raise ValueError("AttemptReceipt invocation_plan has unknown or missing fields")
    for field in INVOCATION_FIELDS[:7]:
        _nonempty(invocation[field], f"invocation_plan.{field}")
    if invocation["brief_version"] != BRIEF_VERSION:
        raise ValueError(f"invocation_plan.brief_version must be {BRIEF_VERSION}")
    for field in ("context_digest", "skill_digest"):
        _sha256(invocation[field], f"invocation_plan.{field}")
    policy = invocation["understanding_policy"]
    understanding_digest = invocation["understanding_receipt_digest"]
    if policy not in {"required", "skip"}:
        raise ValueError("invocation_plan.understanding_policy must be required or skip")
    if policy == "required":
        _sha256(understanding_digest, "invocation_plan.understanding_receipt_digest")
    elif understanding_digest is not None:
        raise ValueError("skipped understanding must not invent a receipt digest")
    supplied_selection_digest = invocation.get(LESSON_SELECTION_FIELD)
    if supplied_selection_digest is not None:
        _sha256(
            supplied_selection_digest,
            f"invocation_plan.{LESSON_SELECTION_FIELD}",
        )
    if lesson_selection_digest is not None:
        _sha256(lesson_selection_digest, "lesson_selection_digest")
        if supplied_selection_digest != lesson_selection_digest:
            raise ValueError(
                "AttemptReceipt does not bind the prepared lesson selection")

    actors = receipt["actors"]
    if not isinstance(actors, list) or not actors:
        raise ValueError("AttemptReceipt actors must be a non-empty list")
    actor_ids = set()
    sessions = set()
    missing_skill_actors = []
    for index, actor in enumerate(actors):
        prefix = f"actors[{index}]"
        if not isinstance(actor, dict) or set(actor) != set(ACTOR_FIELDS):
            raise ValueError(f"{prefix} has unknown or missing fields")
        for field in ("actor_id", "session_id", "role", "model", "agent_mode"):
            _nonempty(actor[field], f"{prefix}.{field}")
        if actor["actor_id"] in actor_ids or actor["session_id"] in sessions:
            raise ValueError("AttemptReceipt actor and session identities must be unique")
        actor_ids.add(actor["actor_id"])
        sessions.add(actor["session_id"])
        required = set(_string_list(actor["required_skills"], f"{prefix}.required_skills"))
        invoked = set(_string_list(actor["skills_invoked"], f"{prefix}.skills_invoked"))
        if not {"ponytail", "orch-worker"}.issubset(required):
            raise ValueError(f"{prefix} must require ponytail and orch-worker")
        if not required.issubset(invoked):
            missing_skill_actors.append(
                (prefix, sorted(required - invoked)))
        if actor["skill_evidence"] != "durable_session_log":
            raise ValueError(f"{prefix}.skill_evidence must be durable_session_log")

    checks = receipt["checks"]
    if not isinstance(checks, list) or not checks:
        raise ValueError("AttemptReceipt checks must be a non-empty list")
    for index, check in enumerate(checks):
        if not isinstance(check, dict) or set(check) != {"name", "status", "evidence"}:
            raise ValueError(f"checks[{index}] has unknown or missing fields")
        _nonempty(check["name"], f"checks[{index}].name")
        _nonempty(check["evidence"], f"checks[{index}].evidence")
        if check["status"] not in {"pass", "fail", "blocked"}:
            raise ValueError(f"checks[{index}].status is invalid")
    failed_required_skills = any(
        check["name"] == "required_skills" and check["status"] == "fail"
        for check in checks)
    if missing_skill_actors and (
            receipt["status"] != "rejected" or not failed_required_skills):
        prefix, missing = missing_skill_actors[0]
        raise ValueError(
            f"{prefix} is missing invoked skills without a rejected required_skills check: "
            + ", ".join(missing))
    if receipt["status"] != "rejected" and any(check["status"] != "pass" for check in checks):
        raise ValueError("an accepted attempt cannot contain a failed or blocked check")

    usage = receipt["usage"]
    if not isinstance(usage, dict) or set(usage) != {
        "input_tokens", "output_tokens", "cache_read_tokens", "wall_s"
    }:
        raise ValueError("AttemptReceipt usage has unknown or missing fields")
    for field in ("input_tokens", "output_tokens", "cache_read_tokens"):
        value = usage[field]
        if isinstance(value, bool) or not isinstance(value, int) or value < 0:
            raise ValueError(f"usage.{field} must be a non-negative integer")
    wall_s = usage["wall_s"]
    if isinstance(wall_s, bool) or not isinstance(wall_s, (int, float)) or wall_s < 0:
        raise ValueError("usage.wall_s must be a non-negative number")
    _nonempty(receipt["result"], "result")
    if packet is not None:
        validate_packet(packet)
        if receipt["packet_id"] != packet["packet_id"]:
            raise ValueError(
                f"AttemptReceipt packet_id {receipt['packet_id']!r} does not match "
                f"Work Packet packet_id {packet['packet_id']!r}")
        if (packet.get("boundary_contracts")
                and invocation["understanding_policy"] != "required"):
            raise ValueError("a Work Packet with boundary_contracts requires understanding")
        if invocation["context_digest"] != packet_context_digest(packet):
            raise ValueError("AttemptReceipt context_digest does not bind the Work Packet context")
    return {"valid": True, "receipt_digest": digest(receipt)}


def _bullets(values):
    return "\n".join(f"- {value}" for value in values) or "- none"


def compile_brief(packet, manifest, route_id, skills, understanding_signals,
                  skills_root=None):
    validate_packet(packet)
    route = load_route(manifest, route_id)
    data_classification = packet.get("data_classification", "private")
    input_policy = route["capability_profile"].get("inputPolicy", "standard")
    if input_policy == "public_only" and data_classification != "public":
        raise ValueError(
            f"route {route_id} accepts only explicitly public input")
    policy = understanding_policy(understanding_signals)
    boundaries = packet.get("boundary_contracts", [])
    if boundaries:
        policy = {
            "policy": "required",
            "reasons": sorted(
                {"boundary_contract"}
                | {reason for reason in policy["reasons"] if reason in REQUIRED_GATE_SIGNALS}),
        }
    skills = _string_list(skills, "skills")
    required = set(route["capability_profile"]["requiredSkills"])
    if not required.issubset(skills):
        raise ValueError("route is missing required skills: " + ", ".join(sorted(required - set(skills))))
    if skills_root is None:
        raise SkillPreflightError(
            "skill preflight: skills_root is required to bind staged SKILL.md content")
    skill_preflight = preflight_skills(skills, skills_root)

    route_facts = {
        "harness": route["harness"]["harness"],
        "harness_release": route["harness"]["release"],
        "harness_commit": route["harness"]["commit"],
        "agent_mode": route["agent_mode_id"],
        "native_preset": route["agent_mode"]["nativePreset"],
        "model_provider": route["model_target"]["provider"],
        "model": route["model_target"]["model"],
        "reasoning": route["model_target"]["reasoning"],
        "capability_profile": route["capability_profile_id"],
    }
    if input_policy != "standard":
        route_facts["input_policy"] = input_policy
    training_policy = route["model_target"].get("trainingPolicy")
    if training_policy is not None:
        route_facts["training_policy"] = training_policy
    stable = {
        "brief_version": BRIEF_VERSION,
        "protocol": "orch-adaptive-briefing",
        "quality_contract": {
            "deterministic_gate": True,
            "independent_critic": True,
            "sol_acceptance": True,
            "primary_checkout_write": False,
            "real_credentials": False,
        },
        "route": route_facts,
        "skills": skills,
        "understanding_policy": policy,
    }
    context = packet["context_plan"]
    stable_text = canonical_json(stable)
    context_digest = packet_context_digest(packet)
    skill_digest = digest({
        "schema_version": skill_preflight["schema_version"],
        "skill_documents": skill_preflight["skill_documents"],
    })
    task_identity = [
        f"Packet: {packet['packet_id']}",
        f"Task family: {packet['task_family']}",
    ]
    if "data_classification" in packet:
        task_identity.append(f"Data classification: {data_classification}")
    task_identity.append(f"Outcome: {packet['outcome']}")
    lines = [
        "# Orch Adaptive Brief",
        "",
        "## Stable cache prefix",
        "",
        "```json",
        stable_text,
        "```",
        "",
        "## Context Capsule",
        "",
        "### Must know",
        _bullets(context["must_know"]),
        "",
        "### May discover",
        _bullets(context["may_discover"]),
        "",
        "### Excluded",
        _bullets(context["excluded"]),
        "",
        "### Relevant prior failures",
        _bullets(context["relevant_failures"]),
        "",
        "## Understanding gate",
        "",
        ("Before execution, return only an orch-brief-v2 UnderstandingReceipt."
         if policy["policy"] == "required"
         else "UnderstandingReceipt is skipped for this proven mechanical task."),
        ("Restate the observable effect and intended use. Map every deliverables[i] "
         "to acceptance_oracles[n] with the expected observation; cover every oracle "
         "or mark it irrelevant with a Brief-backed reason."
         + (" Map every boundary_contracts[i] to its frozen acceptance_oracles[n]; "
            "a missing, contradictory or newly discovered boundary requires context or stop, not a guess."
            if boundaries else "")
         if policy["policy"] == "required" else "Proceed under the frozen oracles."),
        "",
        "## Candidate Lessons",
        "",
        _bullets([canonical_json(lesson) for lesson in packet.get("candidate_lessons", [])]),
        "",
        "## Task-specific tail",
        "",
        *task_identity,
        "",
        "### Deliverables",
        _bullets(packet["deliverables"]),
        "",
        "### Non-goals",
        _bullets(packet["non_goals"]),
        "",
        "### Constraints",
        _bullets(packet["constraints"]),
    ]
    if boundaries:
        lines.extend([
            "",
            "### Boundary contracts",
            _bullets([canonical_json(boundary) for boundary in boundaries]),
        ])
    lines.extend([
        "",
        "### Acceptance oracles",
        _bullets(packet["acceptance_oracles"]),
        "",
        "### Authority (immutable)",
        f"Acceptance owner: {packet['authority']['acceptance_owner']}",
        "Worker may decide:",
        _bullets(packet["authority"]["worker_may_decide"]),
        "",
        "### Stop conditions (immutable)",
        _bullets(packet["stop_conditions"]),
    ])
    markdown = "\n".join(lines) + "\n"
    return {
        "schema_version": 1,
        "brief_version": BRIEF_VERSION,
        "packet_id": packet["packet_id"],
        "route_id": route_id,
        "stable_prefix": stable_text,
        "stable_prefix_digest": hashlib.sha256(stable_text.encode()).hexdigest(),
        "context_digest": context_digest,
        "skill_digest": skill_digest,
        "understanding_policy": policy,
        "invocation_plan": stable["route"],
        "markdown": markdown,
    }


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    compile_cmd = sub.add_parser("compile")
    compile_cmd.add_argument("packet")
    compile_cmd.add_argument("--manifest", default=str(DEFAULT_MANIFEST))
    compile_cmd.add_argument("--route", required=True)
    compile_cmd.add_argument("--skill", action="append", default=[])
    compile_cmd.add_argument("--skills-root", default=None,
                             help="explicit root under which route-required skills must resolve")
    compile_cmd.add_argument("--signals", help="JSON file of understanding signals")
    skeleton_cmd = sub.add_parser("skeleton")
    skeleton_cmd.add_argument("packet")
    receipt_cmd = sub.add_parser("validate-understanding")
    receipt_cmd.add_argument("receipt")
    receipt_cmd.add_argument("--packet", required=True)
    receipt_cmd.add_argument("--prior-conflicts", type=int, default=0)
    attempt_cmd = sub.add_parser("validate-attempt")
    attempt_cmd.add_argument("receipt")
    attempt_cmd.add_argument("--packet")
    attempt_cmd.add_argument("--lesson-selection-digest")
    policy_cmd = sub.add_parser("policy")
    policy_cmd.add_argument("signals")
    args = parser.parse_args(argv)
    try:
        if args.command == "compile":
            signals = read_json(args.signals) if args.signals else {}
            result = compile_brief(
                read_json(args.packet), read_json(args.manifest), args.route,
                args.skill, signals, skills_root=args.skills_root,
            )
        elif args.command == "skeleton":
            result = understanding_skeleton(read_json(args.packet))
        elif args.command == "validate-understanding":
            result = validate_understanding(
                read_json(args.receipt), read_json(args.packet), args.prior_conflicts)
        elif args.command == "validate-attempt":
            packet = read_json(args.packet) if args.packet else None
            result = validate_attempt(
                read_json(args.receipt), packet, args.lesson_selection_digest)
        else:
            result = understanding_policy(read_json(args.signals))
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"brief-compiler: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

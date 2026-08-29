#!/usr/bin/env python3
"""Orch delegation-learning mechanism: JSONL event-log validator + scorer.

Pure python3 standard library. No third-party dependencies, no network.

The event log is JSONL runtime state (default:
``~/.codex/state/orch/delegation-events.jsonl``), never repository content.
Schema versions 1 and 2, one JSON object per line. Version 1 remains a
read-only legacy cohort. Version 2 adds exact route/Brief evidence:

{
  "schema_version": 2,                    # required, 1 or 2
  "ts": "2026-08-16T10:00:00Z",           # required, RFC3339 with Z/offset
  "task_family": "rust-preview-packet",   # required, non-empty string
  "model": "deepseek-v4-pro",             # required, non-empty string
  "harness": "deepseek-harness",          # required, non-empty string
  "profile": "orchestration-full",        # required, non-empty string
  "reasoning": "max",                    # v2 required
  "harness_release": "dsh-v0.1.0-rc.7", # v2 required
  "agent_mode": "dsh-headless-native",   # v2 required
  "brief_version": "orch-brief-v1",      # v2 required
  "context_digest": "...sha256...",      # v2 required
  "skill_digest": "...sha256...",        # v2 required
  "understanding_policy": "required",    # v2: required | skip
  "understanding": {                     # required for orch-brief-v2
    "initial_status": "aligned",         # aligned | needs_context | conflict
    "sol_verdict": "accept",             # accept | rebrief | stop
    "rebrief_count": 0,                  # 0 or 1
    "mismatch_categories": [],           # fixed decision-bearing vocabulary
    "repair_kind": "none",
    "initial_receipt_digest": "...sha256...",
    "final_receipt_digest": "...sha256...",
    "packet_digest": "...sha256...",
    "task_role": "critic",
    "logical_parent_packet_id": "holdout-2",
    "runtime_host_route_id": "native-codex-luna"
  },
  "toolchain_epoch": "2026-08-16",        # required, non-empty string
  "outcome": "accepted_first_pass",       # accepted_first_pass |
                                          # accepted_after_rework | rejected
  "gate_covered": true,                   # deterministic gate ran (bool)
  "gate_name": "cargo test",              # required when gate_covered
  "critic_covered": true,                 # independent Critic ran (bool)
  "critic_name": "fresh critic",          # required when critic_covered
  "critic_findings_accepted": 2,          # required int >= 0
  "critic_findings_rejected": 1,          # required int >= 0
  "escaped_defects": 0,                   # required int >= 0
  "clean_observation": "no observed defect under these gates/critic",
                                          # optional; if present it MUST be
                                          # exactly this phrase. The mechanism
                                          # never says "model makes no errors".
    "cost": {                               # optional; recorded when present
    "wall_s": 1620.0, "input_tokens": 100, "output_tokens": 50,
    "cache_read_tokens": 9500000, "sol_review_s": 300.0,
    "critic_s": 120.0, "waiting_s": 20.0, "integration_s": 60.0,
    "rework_s": 0.0, "provider_cost_usd": 0.0,
    "understanding_s": 5.0, "understanding_input_tokens": 20,
    "understanding_output_tokens": 10
  },
  "lesson": {                             # optional Candidate Lesson
    "version": "v1", "cause": "...", "falsifier": "...", "holdout": "...",
    "expiry": "...", "rollback": "..."
  },
  "security_lesson": {                    # optional; may be applied immediately
    "invariant": "...",                   # but must NOT by itself change
    "counter_probe": "..."                # routing state
  }
}

Bucketing: v1 stays in a separate ``legacy-v1`` cohort. Version 2 uses exact
task/model/Harness/profile/reasoning/release/mode/Brief/context/skills/
understanding-policy/toolchain identity. Versions never mix and there is never
one global score. New ledger records may additionally bind provider plus
deployment/owner/project/policy namespaces; those fields split confidence
families so evidence never aggregates across projects. Provenance-only
namespace migration records stay visible in their new namespaced family and
never merge with the unnamespaced source cohort.

Confidence states per family: ``unproven | emerging | reliable | stale``.

- unproven: default; also while a family has fewer than 3 full-coverage
  (gate_covered AND critic_covered) attempts, while it lacks an accepted
  majority, or while the most recent evidence is a rejection or shows an
  escaped defect.
- emerging: at least 3 full-coverage attempts, a majority of those accepted,
  and the most recent record is accepted with no escaped defect.
- reliable: every attempt in the family has full coverage, at least 5
  comparable attempts, >= 80% accepted (first pass or after rework), no
  escaped defect anywhere in the family, and the most recent evidence is an
  accepted record with no escaped defect.
- stale: the most recent evidence is older than STALE_DAYS days against
  ``--now``, or the family toolchain epoch no longer matches the current
  epoch. (Interpretation: the "drops to at most emerging" rule caps the
  recomputed ladder after an escaped defect; a changed epoch makes the family
  stale per the explicit stale rule, which the self-check asserts.)

An escaped defect anywhere in a family removes ``reliable`` eligibility (the
ladder is recomputed, never remembered). One anecdote can never change
routing: with fewer than 2 comparable records the routing recommendation is
always ``no_change``. Every recommendation is ``prospective``, ``sol_owned``
and ``versioned``; this mechanism never mutates policy, routes or prompts
itself.

Per-family diagnostics include ``cost_totals``: the deterministic sum of
every cost field actually present across the family's records. Absent fields
stay absent (unknown evidence is never treated as zero), event records
without any cost object remain fully valid, and no scalar score is derived.
Totals are order-independent: integer fields sum exactly and float fields use
``math.fsum``, so input permutation (including tied timestamps) cannot change
a total.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys
from datetime import datetime, timedelta, timezone

STALE_DAYS = 21
REPORT_SCHEMA_VERSION = 2
SCHEMA_VERSIONS = (1, 2)
CLEAN_WORDING = "no observed defect under these gates/critic"
OUTCOMES = ("accepted_first_pass", "accepted_after_rework", "rejected")
STR_FIELDS = ("task_family", "model", "harness", "profile", "toolchain_epoch")
INT_FIELDS = ("critic_findings_accepted", "critic_findings_rejected", "escaped_defects")
COST_INT_FIELDS = (
    "input_tokens", "output_tokens", "cache_read_tokens",
    "understanding_input_tokens", "understanding_output_tokens",
)
COST_NUM_FIELDS = (
    "wall_s",
    "sol_review_s",
    "critic_s",
    "waiting_s",
    "integration_s",
    "rework_s",
    "provider_cost_usd",
    "understanding_s",
)
LESSON_FIELDS = ("version", "cause", "falsifier", "holdout", "expiry", "rollback")
V2_STR_FIELDS = (
    "reasoning", "harness_release", "agent_mode", "brief_version",
    "context_digest", "skill_digest", "understanding_policy",
)
EVIDENCE_NAMESPACE_FIELDS = (
    "deployment_namespace", "owner_namespace", "project_namespace",
    "policy_namespace",
)
UNDERSTANDING_FIELDS = {
    "initial_status", "sol_verdict", "rebrief_count", "mismatch_categories",
    "repair_kind", "initial_receipt_digest", "final_receipt_digest",
    "packet_digest", "task_role", "logical_parent_packet_id",
    "runtime_host_route_id",
}
LESSON_APPLICATION_FIELDS = {"selection_digest", "selected"}
LESSON_APPLICATION_ITEM_FIELDS = {"lesson_id", "version"}
UNDERSTANDING_STATUSES = {"aligned", "needs_context", "conflict"}
SOL_VERDICTS = {"accept", "rebrief", "stop"}
MISMATCH_CATEGORIES = {
    "goal", "outcome_vs_artifact", "intended_use", "scope", "context",
    "constraints", "acceptance", "evidence", "authority",
}
REPAIR_KINDS = {
    "none", "context_added", "brief_clarified", "scope_narrowed",
    "oracle_fixed", "authority_escalated", "stopped",
}


RFC3339_TS = re.compile(
    r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})",
    re.ASCII)


def parse_ts(value):
    """Parse a narrow RFC3339 timestamp into aware UTC.

    Accepted form: ``YYYY-MM-DDTHH:MM:SS[.frac]`` plus exactly ``Z`` or an
    explicit ``±HH:MM`` offset. Spaces, other separators, missing offsets and
    non-ASCII digits are rejected. Anything unrepresentable in UTC (including
    extreme offsets overflowing year 1 or 9999) fails closed as ValueError.
    """
    if not isinstance(value, str) or not value or not RFC3339_TS.fullmatch(value):
        raise ValueError(
            "ts must be RFC3339 like 2026-08-21T09:00:00Z or +05:30: %r" % (value,))
    text = value[:-1] + "+00:00" if value.endswith("Z") else value
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        raise ValueError("ts is not parseable RFC3339: %r" % (value,))
    try:
        return dt.astimezone(timezone.utc)
    except OverflowError:
        raise ValueError("ts is outside the representable UTC range: %r" % (value,))


def _nonempty_str(obj, field):
    value = obj.get(field)
    if not isinstance(value, str) or not value.strip():
        raise ValueError("%s must be a non-empty string" % field)
    return value


def _nonneg_int(obj, field):
    value = obj.get(field)
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError("%s must be a non-negative integer" % field)
    return value


def _nonneg_num(obj, field):
    value = obj.get(field)
    try:
        finite = math.isfinite(value) if isinstance(value, (int, float)) else False
    except OverflowError:
        finite = False
    if (isinstance(value, bool) or not isinstance(value, (int, float))
            or not finite or value < 0):
        raise ValueError("%s must be a finite non-negative number" % field)
    return value


def _sha256(obj, field):
    value = _nonempty_str(obj, field)
    if len(value) != 64 or any(char not in "0123456789abcdef" for char in value):
        raise ValueError("%s must be a lowercase SHA-256 digest" % field)
    return value


def validate_understanding(obj):
    if not isinstance(obj, dict) or set(obj) != UNDERSTANDING_FIELDS:
        raise ValueError("understanding has unknown or missing fields")
    initial_status = _nonempty_str(obj, "initial_status")
    if initial_status not in UNDERSTANDING_STATUSES:
        raise ValueError("understanding.initial_status is invalid")
    sol_verdict = _nonempty_str(obj, "sol_verdict")
    if sol_verdict not in SOL_VERDICTS:
        raise ValueError("understanding.sol_verdict is invalid")
    rebrief_count = obj.get("rebrief_count")
    if isinstance(rebrief_count, bool) or rebrief_count not in (0, 1):
        raise ValueError("understanding.rebrief_count must be 0 or 1")
    categories = obj.get("mismatch_categories")
    if (not isinstance(categories, list)
            or any(not isinstance(item, str) or item not in MISMATCH_CATEGORIES
                   for item in categories)
            or len(categories) != len(set(categories))):
        raise ValueError("understanding.mismatch_categories is invalid")
    repair_kind = _nonempty_str(obj, "repair_kind")
    if repair_kind not in REPAIR_KINDS:
        raise ValueError("understanding.repair_kind is invalid")
    normalized = {
        "initial_status": initial_status,
        "sol_verdict": sol_verdict,
        "rebrief_count": rebrief_count,
        "mismatch_categories": list(categories),
        "repair_kind": repair_kind,
    }
    for field in ("initial_receipt_digest", "final_receipt_digest", "packet_digest"):
        normalized[field] = _sha256(obj, field)
    for field in ("task_role", "logical_parent_packet_id", "runtime_host_route_id"):
        normalized[field] = _nonempty_str(obj, field)
    return normalized


def validate_lesson_application(obj):
    if not isinstance(obj, dict) or set(obj) != LESSON_APPLICATION_FIELDS:
        raise ValueError("lesson_application has unknown or missing fields")
    selection_digest = _sha256(obj, "selection_digest")
    selected = obj.get("selected")
    if not isinstance(selected, list) or len(selected) > 3:
        raise ValueError("lesson_application.selected must contain at most 3 lessons")
    normalized = []
    seen = set()
    for index, item in enumerate(selected):
        if not isinstance(item, dict) or set(item) != LESSON_APPLICATION_ITEM_FIELDS:
            raise ValueError(
                "lesson_application.selected[%d] has unknown or missing fields" % index)
        identity = (
            _nonempty_str(item, "lesson_id"),
            _nonempty_str(item, "version"),
        )
        if identity in seen:
            raise ValueError("lesson_application.selected contains a duplicate lesson")
        seen.add(identity)
        normalized.append({"lesson_id": identity[0], "version": identity[1]})
    return {"selection_digest": selection_digest, "selected": normalized}


def validate_record(obj):
    """Validate one event record; return a normalized dict or raise ValueError."""
    if not isinstance(obj, dict):
        raise ValueError("record must be a JSON object")
    schema_version = obj.get("schema_version")
    if schema_version not in SCHEMA_VERSIONS:
        raise ValueError("schema_version must be 1 or 2")
    rec = {
        "schema_version": schema_version,
        "cohort": "legacy-v1" if schema_version == 1 else "v2",
        "ts": parse_ts(_nonempty_str(obj, "ts")),
    }
    for field in STR_FIELDS:
        rec[field] = _nonempty_str(obj, field)
    scoped_fields = ("provider",) + EVIDENCE_NAMESPACE_FIELDS
    if any(field in obj for field in scoped_fields + ("migrated_from_record_digest",)):
        if not all(field in obj for field in scoped_fields):
            raise ValueError("namespaced evidence requires provider and all namespace fields")
        for field in scoped_fields:
            rec[field] = _nonempty_str(obj, field)
        if "migrated_from_record_digest" in obj:
            rec["migrated_from_record_digest"] = _sha256(
                obj, "migrated_from_record_digest")
    if schema_version == 2:
        for field in V2_STR_FIELDS:
            rec[field] = _nonempty_str(obj, field)
        if rec["understanding_policy"] not in ("required", "skip"):
            raise ValueError("understanding_policy must be required or skip")
        if rec["brief_version"] == "orch-brief-v2" and "understanding" not in obj:
            raise ValueError("orch-brief-v2 requires understanding evidence")
        if "understanding" in obj:
            rec["understanding"] = validate_understanding(obj["understanding"])
        if "lesson_application" in obj:
            application = validate_lesson_application(obj["lesson_application"])
            for field in (
                    "attempt_receipt_digest", "prepared_delegation_digest",
                    "lesson_selection_digest"):
                _sha256(obj, field)
            if application["selection_digest"] != obj["lesson_selection_digest"]:
                raise ValueError(
                    "lesson_application.selection_digest must match "
                    "lesson_selection_digest")
            rec["lesson_application"] = application
    outcome = _nonempty_str(obj, "outcome")
    if outcome not in OUTCOMES:
        raise ValueError("outcome must be one of %s" % (OUTCOMES,))
    rec["outcome"] = outcome
    for field in ("gate_covered", "critic_covered"):
        value = obj.get(field)
        if not isinstance(value, bool):
            raise ValueError("%s must be a boolean" % field)
        rec[field] = value
    for field in INT_FIELDS:
        rec[field] = _nonneg_int(obj, field)
    if rec["gate_covered"]:
        rec["gate_name"] = _nonempty_str(obj, "gate_name")
    if rec["critic_covered"]:
        rec["critic_name"] = _nonempty_str(obj, "critic_name")
    if "clean_observation" in obj:
        if obj["clean_observation"] != CLEAN_WORDING:
            raise ValueError(
                "clean_observation must be exactly %r; the mechanism never "
                "claims a model makes no errors" % CLEAN_WORDING)
        rec["clean_observation"] = CLEAN_WORDING
    cost = obj.get("cost")
    if cost is not None:
        if not isinstance(cost, dict):
            raise ValueError("cost must be an object")
        rec["cost"] = {}
        for field in COST_INT_FIELDS:
            if field in cost:
                rec["cost"][field] = _nonneg_int(cost, field)
        for field in COST_NUM_FIELDS:
            if field in cost:
                rec["cost"][field] = _nonneg_num(cost, field)
    lesson = obj.get("lesson")
    if lesson is not None:
        if not isinstance(lesson, dict):
            raise ValueError("lesson must be an object")
        rec["lesson"] = {field: _nonempty_str(lesson, field) for field in LESSON_FIELDS}
    security = obj.get("security_lesson")
    if security is not None:
        if not isinstance(security, dict):
            raise ValueError("security_lesson must be an object")
        rec["security_lesson"] = {
            field: _nonempty_str(security, field)
            for field in ("invariant", "counter_probe")
        }
    return rec


def family_key(rec):
    """Comparable bucket key; legacy v1 can never mix with exact-route v2."""
    namespace = tuple(
        rec.get(field, "legacy-unnamespaced") for field in EVIDENCE_NAMESPACE_FIELDS)
    base = (
        rec["cohort"], *namespace, rec.get("provider", "legacy-unspecified"),
        rec["task_family"], rec["model"], rec["harness"], rec["profile"],
        rec["toolchain_epoch"],
    )
    if rec["schema_version"] == 1:
        return base
    return base + tuple(rec[field] for field in V2_STR_FIELDS)


def family_state(records, now, current_epoch, stale_days):
    """Derive (state, basis) for one comparable family (records share a key)."""
    records = sorted(records, key=lambda r: r["ts"])
    newest = records[-1]
    if newest["toolchain_epoch"] != current_epoch:
        return "stale", "toolchain epoch no longer matches the current epoch"
    if (now - newest["ts"]) > timedelta(days=stale_days):
        return "stale", "most recent evidence is older than %d days" % stale_days
    full = [r for r in records if r["gate_covered"] and r["critic_covered"]]
    n_full = len(full)
    accepted_all = sum(1 for r in records if r["outcome"] != "rejected")
    ratio = accepted_all / len(records)
    accepted_full = sum(1 for r in full if r["outcome"] != "rejected")
    any_escaped = any(r["escaped_defects"] > 0 for r in records)
    newest_clean = (newest["escaped_defects"] == 0
                    and newest["outcome"] != "rejected")
    if (not any_escaped and n_full >= 5 and n_full == len(records)
            and ratio >= 0.8 and newest_clean):
        return (
            "reliable",
            ">=5 comparable attempts with full gate+critic coverage, "
            ">=80%% accepted, no escaped defect, most recent evidence: %s"
            % CLEAN_WORDING,
        )
    if newest_clean and n_full >= 3 and accepted_full * 2 > n_full:
        return (
            "emerging",
            "%d full-coverage attempts, majority accepted, most recent evidence: %s"
            % (n_full, CLEAN_WORDING),
        )
    return (
        "unproven",
        "fewer than 3 full-coverage attempts, no majority, or a recent escaped defect",
    )


def routing_recommendation(state, attempts):
    """Return a prospective, Sol-owned, versioned recommendation. Never mutates."""
    if attempts < 2:
        action, reason = "no_change", (
            "fewer than 2 comparable records: one anecdote never changes routing")
    elif state == "reliable":
        action, reason = "consider_reuse", (
            "comparable full-coverage evidence is reliable; Sol decides whether to reuse")
    elif state == "emerging":
        action, reason = "consider_promotion", (
            "comparable evidence is emerging; Sol decides whether a bounded promotion earns value")
    else:
        action, reason = "no_change", "family is %s; no routing change is suggested" % state
    return {
        "action": action,
        "prospective": True,
        "sol_owned": True,
        "versioned": True,
        "reason": reason,
    }


def understanding_evidence(records):
    matrix = {
        status: {verdict: 0 for verdict in sorted(SOL_VERDICTS)}
        for status in sorted(UNDERSTANDING_STATUSES)
    }
    route_mismatches = {}
    cross_route = {}
    evidence_records = []
    for rec in records:
        understanding = rec.get("understanding")
        if not understanding:
            continue
        evidence_records.append(rec)
        status = understanding["initial_status"]
        verdict = understanding["sol_verdict"]
        matrix[status][verdict] += 1
        for category in understanding["mismatch_categories"]:
            route_key = (
                rec["model"], rec["harness"], rec["profile"],
                understanding["runtime_host_route_id"],
                understanding["task_role"], category,
            )
            route_mismatches[route_key] = route_mismatches.get(route_key, 0) + 1
            pattern_key = (
                understanding["task_role"], understanding["packet_digest"], category)
            cross_route.setdefault(pattern_key, set()).add(
                understanding["runtime_host_route_id"])
    intent_records = [
        rec for rec in evidence_records
        if set(rec["understanding"]["mismatch_categories"])
        & {"goal", "outcome_vs_artifact", "intended_use"}
    ]
    return {
        "records": len(evidence_records),
        "initial_status_by_sol_verdict": matrix,
        "false_alignment": sum(
            1 for rec in evidence_records
            if rec["understanding"]["initial_status"] == "aligned"
            and rec["understanding"]["sol_verdict"] in {"rebrief", "stop"}
        ),
        "pre_execution_oracle_mismatches": sum(
            1 for rec in evidence_records
            if set(rec["understanding"]["mismatch_categories"])
            & {"acceptance", "evidence"}
            and rec["understanding"]["sol_verdict"] in {"rebrief", "stop"}
        ),
        "intent_mismatch_downstream": {
            "records": len(intent_records),
            "accepted_after_rework": sum(
                1 for rec in intent_records
                if rec["outcome"] == "accepted_after_rework"),
            "escaped_defects": sum(rec["escaped_defects"] for rec in intent_records),
        },
        "per_route_model_mismatches": [
            {
                "model": key[0], "harness": key[1], "profile": key[2],
                "runtime_host_route_id": key[3], "task_role": key[4],
                "mismatch_category": key[5], "count": count,
            }
            for key, count in sorted(route_mismatches.items())
        ],
        "cross_route_candidate_patterns": [
            {
                "task_role": key[0], "packet_digest": key[1],
                "mismatch_category": key[2], "runtime_host_route_ids": sorted(routes),
            }
            for key, routes in sorted(cross_route.items()) if len(routes) > 1
        ],
        "cost": {
            "records_with_cost": sum(1 for rec in evidence_records if "cost" in rec),
            "understanding_s": sum(
                rec.get("cost", {}).get("understanding_s", 0)
                for rec in evidence_records),
            "input_tokens": sum(
                rec.get("cost", {}).get("understanding_input_tokens", 0)
                for rec in evidence_records),
            "output_tokens": sum(
                rec.get("cost", {}).get("understanding_output_tokens", 0)
                for rec in evidence_records),
        },
        "mutates_policy": False,
        "promotion_owner": "sol",
    }


def family_cost(records):
    """Order-independent totals of every cost field present in a family.

    All-int fields (token counts) sum exactly as ints; any field touching a
    float uses ``math.fsum``, which is correctly rounded and therefore
    invariant under input permutation, including records tied on ``ts``.
    No scalar score is derived from the totals.
    """
    fields = sorted({field for rec in records for field in rec.get("cost", {})})
    totals = {}
    for field in fields:
        values = [rec["cost"][field] for rec in records if field in rec["cost"]]
        if all(isinstance(value, int) for value in values):
            totals[field] = sum(values)
        else:
            totals[field] = math.fsum(values)
    return totals


def score_records(records, now, current_epoch, stale_days):
    """Bucket validated records and derive per-family confidence + routing."""
    migration_records = sum(
        1 for record in records if "migrated_from_record_digest" in record)
    buckets = {}
    for rec in records:
        buckets.setdefault(family_key(rec), []).append(rec)
    families = []
    for key in sorted(buckets):
        family = buckets[key]
        state, basis = family_state(family, now, current_epoch, stale_days)
        accepted = sum(1 for r in family if r["outcome"] != "rejected")
        families.append({
            "cohort": key[0],
            "evidence_namespace": {
                field: key[1 + index]
                for index, field in enumerate(EVIDENCE_NAMESPACE_FIELDS)
            },
            "provider": key[5],
            "task_family": key[6],
            "model": key[7],
            "harness": key[8],
            "profile": key[9],
            "toolchain_epoch": key[10],
            **({field: key[11 + index] for index, field in enumerate(V2_STR_FIELDS)}
               if key[0] == "v2" else {}),
            "attempts": len(family),
            "full_coverage_attempts": sum(
                1 for r in family if r["gate_covered"] and r["critic_covered"]),
            "accepted": accepted,
            "accepted_first_pass": sum(
                1 for r in family if r["outcome"] == "accepted_first_pass"),
            "accepted_after_rework": sum(
                1 for r in family if r["outcome"] == "accepted_after_rework"),
            "rejected": len(family) - accepted,
            "accepted_ratio": accepted / len(family),
            "escaped_defects": sum(r["escaped_defects"] for r in family),
            "cost_totals": family_cost(family),
            "most_recent_ts": max(r["ts"] for r in family).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "state": state,
            "basis": basis,
            "routing_recommendation": routing_recommendation(state, len(family)),
        })
    return {
        "schema_version": REPORT_SCHEMA_VERSION,
        "generated_at": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "now": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "current_toolchain_epoch": current_epoch,
        "stale_days": stale_days,
        "mechanism": {
            "mutates_policy": False,
            "mutates_routes": False,
            "mutates_prompts": False,
            "routing_owner": "sol",
            "security_lessons_do_not_change_routing": True,
        },
        "understanding_evidence": understanding_evidence(records),
        "families": families,
        "records": len(records),
        "migration_records": migration_records,
    }


def main(argv):
    parser = argparse.ArgumentParser(
        prog="delegation_confidence.py",
        description="Validate and score the Orch delegation-learning event log.")
    parser.add_argument("--now", help="scoring instant, ISO-8601 (default: real now)")
    parser.add_argument("--epoch", help="current toolchain epoch (default: newest epoch in the log)")
    parser.add_argument("--stale-days", type=int, default=STALE_DAYS,
                        help="staleness window in days (default: %d)" % STALE_DAYS)
    parser.add_argument(
        "path",
        nargs="?",
        help="JSONL event log path (default: ~/.codex/state/orch/delegation-events.jsonl)",
    )
    args = parser.parse_args(argv)

    if args.stale_days < 1:
        parser.error("--stale-days must be positive")
    if args.now is not None:
        now = parse_ts(args.now)
    else:
        now = datetime.now(timezone.utc)
    log_path = args.path or os.path.expanduser(
        "~/.codex/state/orch/delegation-events.jsonl"
    )

    records = []
    errors = []
    try:
        with open(log_path, encoding="utf-8") as handle:
            for lineno, line in enumerate(handle, 1):
                if not line.strip():
                    continue
                try:
                    obj = json.loads(line)
                except json.JSONDecodeError as exc:
                    errors.append("%s:%d: invalid JSON: %s" % (log_path, lineno, exc))
                    continue
                try:
                    records.append(validate_record(obj))
                except ValueError as exc:
                    errors.append("%s:%d: %s" % (log_path, lineno, exc))
    except OSError as exc:
        print("delegation-confidence: cannot read event log: %s" % exc, file=sys.stderr)
        return 1

    if errors:
        for error in errors:
            print("delegation-confidence: %s" % error, file=sys.stderr)
        print(
            "delegation-confidence: %d invalid record(s); nothing scored" % len(errors),
            file=sys.stderr,
        )
        return 1

    epochs = [rec["toolchain_epoch"] for rec in records]
    current_epoch = args.epoch or (max(epochs) if epochs else None)
    report = score_records(records, now, current_epoch, args.stale_days)
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

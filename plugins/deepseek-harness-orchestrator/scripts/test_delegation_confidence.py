#!/usr/bin/env python3
"""Deterministic self-check for the Orch delegation-learning scorer.

Covers exactly:
1. advancement: >=3 comparable accepted_first_pass records WITH gate+critic
   coverage -> emerging; >=5 with >=80% accepted -> reliable
2. non-advancement: many accepted_first_pass records WITHOUT critic or gate
   coverage -> unproven
3. downgrade/staleness: a reliable family gets an escaped defect -> at most
   emerging; a toolchain-epoch change -> stale
4. one anecdote: a single accepted record -> unproven AND routing no_change

Plus regression locks from the 2026-08-16 critic findings: mixed coverage
never reaches reliable, a rejected newest record never reaches reliable, the
staleness boundary fires exactly past STALE_DAYS, and the family report
distinguishes accepted-first-pass from accepted-after-rework. Version 1 and 2
records dual-read but remain separate comparable cohorts.

Deterministic: every record carries an explicit timestamp and every score is
computed against the fixed --now below. Exit 0 green, nonzero otherwise.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import delegation_confidence as score

NOW = "2026-08-16T12:00:00Z"
EPOCH = "2026-08-16"
NEWER_EPOCH = "2026-08-17"


def rec(day, hour, outcome="accepted_first_pass", gate=True, critic=True, escaped=0):
    """One comparable accepted record with fixed timestamps."""
    return {
        "schema_version": 1,
        "ts": "2026-08-%02dT%02d:00:00Z" % (day, hour),
        "task_family": "rust-preview-packet",
        "model": "deepseek-v4-pro",
        "harness": "deepseek-harness",
        "profile": "orchestration-full",
        "toolchain_epoch": EPOCH,
        "outcome": outcome,
        "gate_covered": gate,
        "gate_name": "cargo test" if gate else None,
        "critic_covered": critic,
        "critic_name": "fresh critic" if critic else None,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": escaped,
    }


def state_of(recs, epoch=EPOCH, now=NOW, stale_days=score.STALE_DAYS):
    validated = [score.validate_record(r) for r in recs]
    return score.family_state(validated, score.parse_ts(now), epoch, stale_days)


def v2(record):
    upgraded = dict(record)
    upgraded.update({
        "schema_version": 2,
        "reasoning": "max",
        "harness_release": "dsh-v0.1.0-rc.7",
        "agent_mode": "dsh-headless-native",
        "brief_version": "orch-brief-v1",
        "context_digest": "a" * 64,
        "skill_digest": "b" * 64,
        "understanding_policy": "required",
    })
    return upgraded


def understood(record, status="aligned", verdict="accept", categories=None,
               route="dsh-pro-native"):
    upgraded = v2(record)
    upgraded["brief_version"] = "orch-brief-v2"
    upgraded["understanding"] = {
        "initial_status": status,
        "sol_verdict": verdict,
        "rebrief_count": 1 if verdict == "rebrief" else 0,
        "mismatch_categories": categories or [],
        "repair_kind": "brief_clarified" if verdict == "rebrief" else "none",
        "initial_receipt_digest": "c" * 64,
        "final_receipt_digest": "d" * 64,
        "packet_digest": "e" * 64,
        "task_role": "critic",
        "logical_parent_packet_id": "holdout-2",
        "runtime_host_route_id": route,
    }
    return upgraded


def namespaced(record, project="local-project-a"):
    scoped = dict(record)
    scoped.update({
        "provider": "fixture-provider",
        "deployment_namespace": "local-deployment",
        "owner_namespace": "local-owner",
        "project_namespace": project,
        "policy_namespace": "orch-policy-v1",
    })
    return scoped


checks = []


def check(name, condition):
    checks.append((name, bool(condition)))


# 1. advancement
check("3 full-coverage accepted_first_pass -> emerging",
      state_of([rec(13, 10 + i) for i in range(3)])[0] == "emerging")
check("5 full-coverage 100% accepted -> reliable",
      state_of([rec(13, 10 + i) for i in range(5)])[0] == "reliable")

# 2. non-advancement without critic or gate coverage
check("no gate and no critic -> unproven",
      state_of([rec(13, 10 + i, gate=False, critic=False) for i in range(5)])[0] == "unproven")
check("gate without critic -> unproven",
      state_of([rec(13, 10 + i, critic=False) for i in range(5)])[0] == "unproven")
check("critic without gate -> unproven",
      state_of([rec(13, 10 + i, gate=False) for i in range(5)])[0] == "unproven")

# 3. downgrade / staleness
reliable = [rec(13, 10 + i) for i in range(5)]
with_defect = reliable + [rec(16, 9, outcome="accepted_after_rework", escaped=1)]
check("escaped defect drops reliable to <= emerging",
      state_of(with_defect)[0] in ("unproven", "emerging"))
old_defect = [rec(12, 10, escaped=1)] + [rec(13, 10 + i) for i in range(4)]
check("old escaped defect caps the ladder at emerging",
      state_of(old_defect)[0] == "emerging")
check("toolchain-epoch change -> stale",
      state_of(reliable, epoch=NEWER_EPOCH)[0] == "stale")

# 3a. regression locks from the 2026-08-16 critic findings
mixed = [rec(13, 10 + i) for i in range(5)] + [rec(16, 9, critic=False)]
check("mixed coverage (5 full + 1 uncovered) is not reliable",
      state_of(mixed)[0] != "reliable")
rej_newest = [rec(13, 10 + i) for i in range(4)] + [rec(16, 9, outcome="rejected")]
check("rejected newest record is not reliable",
      state_of(rej_newest)[0] == "unproven")


def rec_ts(ts, **kwargs):
    r = rec(13, 10, **kwargs)
    r["ts"] = ts
    return r


check("stale boundary: 21d+1s old evidence is stale",
      state_of([rec_ts("2026-07-26T11:59:59Z")])[0] == "stale")
check("stale boundary: 21d-1s old evidence is not age-stale",
      state_of([rec_ts("2026-07-26T12:00:01Z")])[0] == "unproven")

# 4. one anecdote
single = [rec(16, 8)]
single_state = state_of(single)[0]
check("single record -> unproven", single_state == "unproven")
single_routing = score.routing_recommendation(single_state, 1)
check("single record -> routing no_change", single_routing["action"] == "no_change")
check("recommendation is prospective/sol-owned/versioned",
      single_routing["prospective"] and single_routing["sol_owned"]
      and single_routing["versioned"])

# Whole-pipeline mechanism invariants through the real scoring seam.
report = score.score_records(
    [score.validate_record(single[0])], score.parse_ts(NOW), EPOCH, score.STALE_DAYS)
mechanism = report["mechanism"]
check("mechanism never mutates policy/routes/prompts",
      not mechanism["mutates_policy"] and not mechanism["mutates_routes"]
      and not mechanism["mutates_prompts"])
check("mechanism routing is Sol-owned", mechanism["routing_owner"] == "sol")
check("report families are bucketed, not global",
      report["families"][0]["task_family"] == "rust-preview-packet")

# Outcome distinction is visible in the derived family report.
dist = score.score_records(
    [score.validate_record(rec(13, 10)),
     score.validate_record(rec(13, 11, outcome="accepted_after_rework"))],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)
fam = dist["families"][0]
check("family report distinguishes first-pass from after-rework",
      fam["accepted_first_pass"] == 1 and fam["accepted_after_rework"] == 1
      and fam["rejected"] == 0)

# v1 remains readable but cannot contaminate a comparable v2 route cohort.
legacy = score.validate_record(rec(13, 10))
current = score.validate_record(v2(rec(13, 11)))
dual = score.score_records(
    [legacy, current], score.parse_ts(NOW), EPOCH, score.STALE_DAYS)
check("v1 and v2 dual-read", dual["records"] == 2)
check("v1 and v2 remain separate cohorts",
      {family["cohort"] for family in dual["families"]} == {"legacy-v1", "v2"})
check("legacy record is normalized without invented v2 identity",
      legacy["cohort"] == "legacy-v1" and "reasoning" not in legacy)
check("v2 record retains exact invocation identity",
      current["reasoning"] == "max"
      and current["harness_release"] == "dsh-v0.1.0-rc.7"
      and current["agent_mode"] == "dsh-headless-native")

project_a = score.validate_record(namespaced(v2(rec(13, 10)), "project-a"))
project_b = score.validate_record(namespaced(v2(rec(13, 11)), "project-b"))
namespace_report = score.score_records(
    [project_a, project_b], score.parse_ts(NOW), EPOCH, score.STALE_DAYS)
check("project namespaces remain separate confidence families",
      len(namespace_report["families"]) == 2
      and {family["evidence_namespace"]["project_namespace"]
           for family in namespace_report["families"]} == {"project-a", "project-b"})

migrated = namespaced(v2(rec(13, 12)))
migrated["migrated_from_record_digest"] = "f" * 64
migration_report = score.score_records(
    [score.validate_record(rec(13, 12)), score.validate_record(migrated)],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)
check("namespace migration stays separate from its legacy source cohort",
      migration_report["records"] == 2
      and migration_report["migration_records"] == 1
      and len(migration_report["families"]) == 2)
bad_v2 = v2(rec(13, 12))
bad_v2.pop("skill_digest")
try:
    score.validate_record(bad_v2)
except ValueError:
    bad_v2_rejected = True
else:
    bad_v2_rejected = False
check("v2 missing route evidence is rejected", bad_v2_rejected)

missing_understanding = v2(rec(13, 13))
missing_understanding["brief_version"] = "orch-brief-v2"
try:
    score.validate_record(missing_understanding)
except ValueError:
    missing_understanding_rejected = True
else:
    missing_understanding_rejected = False
check("brief v2 without understanding evidence is rejected",
      missing_understanding_rejected)

false_alignment = score.score_records(
    [score.validate_record(understood(
        rec(13, 14), verdict="rebrief", categories=["acceptance"]))],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS).get("understanding_evidence", {})
check("report crosses Worker status with Sol verdict and exposes false alignment",
      false_alignment.get("initial_status_by_sol_verdict", {})
      .get("aligned", {}).get("rebrief") == 1
      and false_alignment.get("false_alignment") == 1)

intent_rework = understood(
    rec(13, 15, outcome="accepted_after_rework", escaped=1),
    verdict="rebrief", categories=["intended_use"])
intent_report = score.score_records(
    [score.validate_record(intent_rework)], score.parse_ts(NOW), EPOCH,
    score.STALE_DAYS)["understanding_evidence"].get("intent_mismatch_downstream", {})
check("report links intent mismatch to rework and escaped defects",
      intent_report.get("records") == 1
      and intent_report.get("accepted_after_rework") == 1
      and intent_report.get("escaped_defects") == 1)

# Candidate Lessons are versioned and full-cost evidence can retain review,
# waiting and provider cost without making any field mandatory when unknown.
lesson_record = rec(16, 10)
lesson_record["lesson"] = {
    "version": "v1",
    "cause": "broad packet mixed identity and learning surfaces",
    "falsifier": "a comparable broad packet needs no more review than a narrow one",
    "holdout": "next identity-only packet",
    "expiry": "after two comparable holdouts",
    "rollback": "remove the routing note",
}
lesson_record["cost"] = {
    "wall_s": 60.0,
    "critic_s": 10.0,
    "waiting_s": 5.0,
    "provider_cost_usd": 0.0,
}
normalized = score.validate_record(lesson_record)
check("Candidate Lesson requires and retains a version",
      normalized["lesson"]["version"] == "v1")
check("full-cost evidence retains critic/wait/provider cost",
      normalized["cost"]["critic_s"] == 10.0
      and normalized["cost"]["waiting_s"] == 5.0
      and normalized["cost"]["provider_cost_usd"] == 0.0)

understanding_cost = understood(rec(16, 11))
understanding_cost["cost"] = {
    "understanding_s": 2.5,
    "understanding_input_tokens": 20,
    "understanding_output_tokens": 10,
}
normalized_understanding_cost = score.validate_record(understanding_cost)["cost"]
check("understanding latency and token cost remain observable",
      normalized_understanding_cost.get("understanding_s") == 2.5
      and normalized_understanding_cost.get("understanding_input_tokens") == 20
      and normalized_understanding_cost.get("understanding_output_tokens") == 10)
understanding_cost_report = score.score_records(
    [score.validate_record(understanding_cost)], score.parse_ts(NOW), EPOCH,
    score.STALE_DAYS)["understanding_evidence"].get("cost", {})
check("understanding report aggregates latency and token cost",
      understanding_cost_report.get("understanding_s") == 2.5
      and understanding_cost_report.get("input_tokens") == 20
      and understanding_cost_report.get("output_tokens") == 10)
missing_version = rec(16, 11)
missing_version["lesson"] = {
    "cause": "x", "falsifier": "x", "holdout": "x",
    "expiry": "x", "rollback": "x",
}
try:
    score.validate_record(missing_version)
except ValueError:
    missing_version_rejected = True
else:
    missing_version_rejected = False
check("unversioned Candidate Lesson is rejected", missing_version_rejected)

# Per-family diagnostics: deterministic totals over every available cost field,
# no scalar score, backward compatibility for records without cost.
cost_a = rec(13, 10)
cost_a["cost"] = {
    "wall_s": 1620.0, "input_tokens": 100, "output_tokens": 50,
    "cache_read_tokens": 9000000, "sol_review_s": 300.0, "critic_s": 120.0,
    "waiting_s": 20.0, "integration_s": 60.0, "rework_s": 0.0,
    "provider_cost_usd": 0.25,
}
cost_b = rec(13, 11, outcome="accepted_after_rework")
cost_b["cost"] = {"wall_s": 380.0, "rework_s": 45.0, "provider_cost_usd": 0.5}
cost_family = score.score_records(
    [score.validate_record(r) for r in (cost_a, cost_b)],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)["families"][0]
totals = cost_family["cost_totals"]
check("family cost totals sum every available field deterministically",
      totals == {
          "cache_read_tokens": 9000000, "critic_s": 120.0, "input_tokens": 100,
          "integration_s": 60.0, "output_tokens": 50, "provider_cost_usd": 0.75,
          "rework_s": 45.0, "sol_review_s": 300.0, "waiting_s": 20.0,
          "wall_s": 2000.0,
      })
rerun = score.score_records(
    [score.validate_record(r) for r in (cost_b, cost_a)],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)["families"][0]["cost_totals"]
check("family cost totals are stable under row reordering",
      json.dumps(totals, sort_keys=True) == json.dumps(rerun, sort_keys=True))
check("family cost totals derive no scalar score",
      not ({"score", "confidence_score"} & set(cost_family))
      and not ({"score", "confidence_score"} & set(totals)))
uncosted = score.score_records(
    [score.validate_record(rec(13, 12))],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)["families"][0]
check("records without cost stay valid with empty family totals",
      uncosted["cost_totals"] == {})
partial = rec(13, 13)
partial["cost"] = {"wall_s": 90}
check("partially recorded cost sums only the fields actually present",
      score.score_records([score.validate_record(partial)],
                          score.parse_ts(NOW), EPOCH,
                          score.STALE_DAYS)["families"][0]["cost_totals"]
      == {"wall_s": 90})

# B8 repair regressions: finite costs only, order-independent totals under
# tied timestamps, narrow RFC3339 ts contract failing closed.
nan_record = rec(13, 14)
nan_record["cost"] = {"provider_cost_usd": float("nan")}
try:
    score.validate_record(nan_record)
except ValueError:
    nan_rejected = True
else:
    nan_rejected = False
check("NaN provider cost is rejected", nan_rejected)

inf_record = rec(13, 15)
inf_record["cost"] = {"wall_s": float("inf")}
try:
    score.validate_record(inf_record)
except ValueError:
    inf_rejected = True
else:
    inf_rejected = False
check("infinite wall cost is rejected", inf_rejected)

huge_integer_record = rec(13, 15)
huge_integer_record["cost"] = {"wall_s": 10 ** 400}
try:
    score.validate_record(huge_integer_record)
except ValueError:
    huge_integer_rejected = True
else:
    huge_integer_rejected = False
check("huge integer cost uses the normal ValueError contract",
      huge_integer_rejected)

space_ts = rec(13, 16)
space_ts["ts"] = "2026-08-13 10:00:00Z"
try:
    score.validate_record(space_ts)
except ValueError:
    space_rejected = True
else:
    space_rejected = False
check("space-separated ts is rejected", space_rejected)

no_offset_ts = rec(13, 16)
no_offset_ts["ts"] = "2026-08-13T10:00:00"
try:
    score.validate_record(no_offset_ts)
except ValueError:
    no_offset_rejected = True
else:
    no_offset_rejected = False
check("ts without offset is rejected", no_offset_rejected)

overflow_ts = rec(13, 17)
overflow_ts["ts"] = "0001-01-01T00:00:00+23:59"
try:
    score.validate_record(overflow_ts)
except ValueError:
    overflow_rejected = True
except OverflowError:
    overflow_rejected = False
else:
    overflow_rejected = False
check("extreme offset overflow fails closed as ValueError, not OverflowError",
      overflow_rejected)

check("valid offset form still normalizes to UTC",
      score.parse_ts("2026-08-13T14:29:00+05:30").strftime("%Y-%m-%dT%H:%M:%SZ")
      == "2026-08-13T08:59:00Z")

BIG = float(2 ** 53)


def tied_cost(wall_s):
    tied_record = rec(13, 10)
    tied_record["cost"] = {"wall_s": wall_s}
    return tied_record


tied_totals_a = score.score_records(
    [score.validate_record(r) for r in
     (tied_cost(1.0), tied_cost(BIG), tied_cost(1.0))],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)["families"][0]["cost_totals"]
tied_totals_b = score.score_records(
    [score.validate_record(r) for r in
     (tied_cost(1.0), tied_cost(1.0), tied_cost(BIG))],
    score.parse_ts(NOW), EPOCH, score.STALE_DAYS)["families"][0]["cost_totals"]
check("tied-timestamp reorder cannot change family totals",
      tied_totals_a == tied_totals_b
      and tied_totals_a["wall_s"] == BIG + 2.0)

for name, ok in checks:
    print(("PASS: " if ok else "FAIL: ") + name)
if any(not ok for _, ok in checks):
    print("ORCH-LEARNING SELFCHECK: FAILED", file=sys.stderr)
    sys.exit(1)
print("ORCH-LEARNING SELFCHECK: OK (%d checks)" % len(checks))

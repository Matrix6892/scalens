#!/usr/bin/env python3
"""Orch Critic boundary-corpus: frozen defect IDs, strict result rows, guarded
read-only reporting.

Pure python3 standard library. No third-party dependencies, no network.

The corpus JSON freezes recurring Ox/agent boundary defects with expected
signals and falsifiers. Result rows are strict: every row carries exact
model/provider/harness/reasoning identity, the complete required cost vector
(input/output/cache tokens; wall/critic/rework/waiting seconds; provider USD),
the accepted outcome and an evidence handle. Reports never mutate the corpus
or rows, always force ``routing_action=no_change`` and ``gepa=shadow_only``,
derive no scalar score, and refuse any cohort claim when there are zero rows.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys
from datetime import datetime, timezone

CORPUS_SCHEMA_VERSION = 1
ROW_SCHEMA_VERSION = 1
REPORT_SCHEMA_VERSION = 1
KIND = "critic_boundary_corpus"
ROUTING_ACTION = "no_change"
GEPA_MODE = "shadow_only"

FROZEN_IDS = (
    "helper_not_production",
    "stale_check_after_spend",
    "identity_replaced_by_db_lookup",
    "descendant_holds_pipe",
    "cli_serialization_boundary",
    "claimed_write_without_effect",
    "context_not_physically_delivered",
    "empty_delegation_handoff",
)

COST_INT_FIELDS = ("input_tokens", "output_tokens", "cache_read_tokens")
COST_NUM_FIELDS = ("wall_s", "critic_s", "rework_s", "waiting_s", "provider_cost_usd")
REQUIRED_COST_FIELDS = COST_INT_FIELDS + COST_NUM_FIELDS
OUTCOMES = ("accepted", "rejected")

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
    if (isinstance(value, bool) or not isinstance(value, (int, float))
            or not math.isfinite(value) or value < 0):
        raise ValueError("%s must be a finite non-negative number" % field)
    return value


def validate_corpus(obj):
    """Validate the frozen corpus; return a normalized copy or raise."""
    if not isinstance(obj, dict):
        raise ValueError("corpus must be a JSON object")
    if set(obj) != {"schema_version", "kind", "defects"}:
        raise ValueError("corpus has unknown or missing fields")
    corpus_version = obj["schema_version"]
    if (isinstance(corpus_version, bool)
            or corpus_version != CORPUS_SCHEMA_VERSION or obj["kind"] != KIND):
        raise ValueError(
            "corpus must be kind %r at schema_version %d" % (KIND, CORPUS_SCHEMA_VERSION))
    defects = obj["defects"]
    if not isinstance(defects, list) or not defects:
        raise ValueError("corpus.defects must be a non-empty list")
    seen = set()
    normalized = []
    for entry in defects:
        if (not isinstance(entry, dict)
                or set(entry) != {"id", "expected_signal", "falsifier"}):
            raise ValueError(
                "defect entries need exactly id, expected_signal, falsifier")
        defect_id = _nonempty_str(entry, "id")
        if defect_id not in FROZEN_IDS:
            raise ValueError("unknown defect id: %r" % defect_id)
        if defect_id in seen:
            raise ValueError("duplicate defect id: %r" % defect_id)
        seen.add(defect_id)
        normalized.append({
            "id": defect_id,
            "expected_signal": _nonempty_str(entry, "expected_signal"),
            "falsifier": _nonempty_str(entry, "falsifier"),
        })
    missing = [defect_id for defect_id in FROZEN_IDS if defect_id not in seen]
    if missing:
        raise ValueError(
            "frozen defect ids missing from corpus: %s" % ", ".join(missing))
    return {
        "schema_version": CORPUS_SCHEMA_VERSION,
        "kind": KIND,
        "defects": normalized,
    }


def validate_row(obj):
    """Validate one result row; return a normalized copy or raise.

    Every row carries the complete required cost vector: absent cost fields
    are unknown evidence, not zero, so they fail validation instead of
    silently aggregating as 0.
    """
    if not isinstance(obj, dict):
        raise ValueError("row must be a JSON object")
    required = {
        "schema_version", "defect_id", "ts", "model", "provider", "harness",
        "reasoning", "outcome", "evidence_handle", "cost",
    }
    if set(obj) != required:
        raise ValueError("row has unknown or missing fields")
    row_version = obj["schema_version"]
    if isinstance(row_version, bool) or row_version != ROW_SCHEMA_VERSION:
        raise ValueError("row schema_version must be %d" % ROW_SCHEMA_VERSION)
    rec = {"schema_version": ROW_SCHEMA_VERSION}
    rec["defect_id"] = _nonempty_str(obj, "defect_id")
    if rec["defect_id"] not in FROZEN_IDS:
        raise ValueError("unknown defect_id: %r" % rec["defect_id"])
    rec["ts"] = parse_ts(_nonempty_str(obj, "ts"))
    for field in ("model", "provider", "harness", "reasoning"):
        rec[field] = _nonempty_str(obj, field)
    outcome = _nonempty_str(obj, "outcome")
    if outcome not in OUTCOMES:
        raise ValueError("outcome must be one of %s" % (OUTCOMES,))
    rec["outcome"] = outcome
    rec["evidence_handle"] = _nonempty_str(obj, "evidence_handle")
    cost = obj["cost"]
    if not isinstance(cost, dict):
        raise ValueError("cost must be an object")
    if set(cost) != set(REQUIRED_COST_FIELDS):
        raise ValueError(
            "every row carries the complete required cost vector: %s"
            % ", ".join(REQUIRED_COST_FIELDS))
    normalized_cost = {}
    for field in COST_INT_FIELDS:
        normalized_cost[field] = _nonneg_int(cost, field)
    for field in COST_NUM_FIELDS:
        normalized_cost[field] = _nonneg_num(cost, field)
    rec["cost"] = normalized_cost
    return rec


def family_cost(rows):
    """Order-independent totals of the complete required cost vector.

    Integer fields sum exactly; numeric fields use ``math.fsum``, which is
    correctly rounded and therefore invariant under any input permutation,
    including rows tied on every sort key.
    """
    totals = {}
    for field in COST_INT_FIELDS:
        totals[field] = sum(rec["cost"][field] for rec in rows)
    for field in COST_NUM_FIELDS:
        totals[field] = math.fsum(rec["cost"][field] for rec in rows)
    return totals


def build_report(corpus, rows, now=None, **guard_overrides_forbidden):
    """Read-only guarded report over validated rows; mutates nothing.

    Guards have no keyword surface: ``routing_action`` is always
    ``no_change`` and ``gepa`` is always ``shadow_only``, whatever the data
    looks like. Zero rows produce an honest empty report with no cohort claim.
    """
    if guard_overrides_forbidden:
        raise TypeError(
            "guards are forced: no overrides accepted (%s)"
            % ", ".join(sorted(guard_overrides_forbidden)))
    corpus_obj = validate_corpus(corpus)
    validated = [validate_row(row) for row in rows]
    now = now or datetime.now(timezone.utc)
    families = []
    for defect in sorted(corpus_obj["defects"], key=lambda d: d["id"]):
        family_rows = [r for r in validated if r["defect_id"] == defect["id"]]
        families.append({
            "defect_id": defect["id"],
            "expected_signal": defect["expected_signal"],
            "falsifier": defect["falsifier"],
            "rows": len(family_rows),
            "accepted": sum(1 for r in family_rows if r["outcome"] == "accepted"),
            "rejected": sum(1 for r in family_rows if r["outcome"] == "rejected"),
            "cost_totals": family_cost(family_rows),
        })
    return {
        "schema_version": REPORT_SCHEMA_VERSION,
        "generated_at": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "rows": len(validated),
        "cohort_claimed": bool(validated),
        "empty_state": None if validated else (
            "no result rows: no cohort result may be claimed"),
        "families": families,
        "guards": {"routing_action": ROUTING_ACTION, "gepa": GEPA_MODE},
        "mutates_corpus": False,
        "scalar_score": None,
        "promotion_owner": "sol",
    }


def main(argv):
    parser = argparse.ArgumentParser(
        prog="critic_boundary_corpus.py",
        description="Validate the frozen Critic boundary corpus and score "
                    "strict result rows under forced no-change guards.")
    parser.add_argument(
        "--corpus",
        default=os.path.join(
            os.path.dirname(os.path.abspath(__file__)),
            "critic_boundary_corpus.json"),
        help="corpus JSON path (default: sibling critic_boundary_corpus.json)")
    parser.add_argument("--now", help="scoring instant, ISO-8601 (default: real now)")
    parser.add_argument(
        "rows_path", nargs="?",
        help="JSONL result-row log (default: none -> honest empty report)")
    args = parser.parse_args(argv)

    now = parse_ts(args.now) if args.now else datetime.now(timezone.utc)
    try:
        with open(args.corpus, encoding="utf-8") as handle:
            corpus = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        print("critic-boundary-corpus: cannot read corpus: %s" % exc, file=sys.stderr)
        return 1

    rows = []
    errors = []
    if args.rows_path:
        try:
            with open(args.rows_path, encoding="utf-8") as handle:
                for lineno, line in enumerate(handle, 1):
                    if not line.strip():
                        continue
                    try:
                        candidate = json.loads(line)
                        validate_row(candidate)
                    except (json.JSONDecodeError, ValueError) as exc:
                        errors.append("%s:%d: %s" % (args.rows_path, lineno, exc))
                        continue
                    rows.append(candidate)
        except OSError as exc:
            print("critic-boundary-corpus: cannot read rows: %s" % exc, file=sys.stderr)
            return 1

    if errors:
        for error in errors:
            print("critic-boundary-corpus: %s" % error, file=sys.stderr)
        print(
            "critic-boundary-corpus: %d invalid row(s); nothing scored" % len(errors),
            file=sys.stderr,
        )
        return 1

    try:
        report = build_report(corpus, rows, now)
    except ValueError as exc:
        print("critic-boundary-corpus: %s" % exc, file=sys.stderr)
        return 1
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

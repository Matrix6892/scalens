#!/usr/bin/env python3
"""Deterministic self-check for the Critic boundary-corpus mechanism.

Covers exactly the frozen B8 oracle:
1. corpus: on-disk JSON validates with exactly the 8 frozen defect IDs;
   unknown, mutated, duplicated or incomplete entries are rejected
2. rows: strict validation rejects missing cost fields (every field of the
   complete required vector), missing identity, unknown/mutated defect IDs,
   bad outcomes and empty evidence handles
3. totals: family cost totals are deterministic across runs and exact
4. guards: reports force routing_action=no_change and gepa=shadow_only,
   accept no guard overrides, derive no scalar score, never promote, and
   never mutate the corpus or rows during scoring
5. honesty: zero-row input yields a valid empty report with an explicit
   empty-state marker and no cohort claim; the CLI end-to-end matches

Deterministic: every row carries an explicit timestamp and every report is
computed against the fixed --now below. Exit 0 green, nonzero otherwise.
"""

import copy
import io
import contextlib
import json
import math
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import critic_boundary_corpus as cb

HERE = os.path.dirname(os.path.abspath(__file__))
NOW = "2026-08-22T12:00:00Z"

with open(os.path.join(HERE, "critic_boundary_corpus.json"), encoding="utf-8") as fh:
    RAW_CORPUS = json.load(fh)

checks = []


def check(name, condition):
    checks.append((name, bool(condition)))


def raises(exc_type, fn, *args, **kwargs):
    try:
        fn(*args, **kwargs)
    except exc_type:
        return True
    except Exception:
        return False
    return False


def row(defect_id="helper_not_production", day=21, hour=9, outcome="accepted",
        model="deepseek-v4-pro", provider="deepseek", harness="deepseek-harness",
        reasoning="max"):
    return {
        "schema_version": 1,
        "defect_id": defect_id,
        "ts": "2026-08-%02dT%02d:00:00Z" % (day, hour),
        "model": model,
        "provider": provider,
        "harness": harness,
        "reasoning": reasoning,
        "outcome": outcome,
        "evidence_handle": "orch/waves/eight-bundle-20260822/attempt-%02d%02d" % (day, hour),
        "cost": {
            "input_tokens": 100,
            "output_tokens": 50,
            "cache_read_tokens": 9000000,
            "wall_s": 60.0,
            "critic_s": 10.0,
            "rework_s": 0.0,
            "waiting_s": 5.0,
            "provider_cost_usd": 0.01,
        },
    }


# 1. frozen corpus
parsed = cb.validate_corpus(RAW_CORPUS)
check("on-disk corpus validates with exactly the frozen ids in order",
      [d["id"] for d in parsed["defects"]] == list(cb.FROZEN_IDS))
check("frozen corpus carries expected_signal and falsifier per defect",
      all(d["expected_signal"] and d["falsifier"] for d in parsed["defects"]))

mutated = copy.deepcopy(RAW_CORPUS)
mutated["defects"][0]["id"] = "made_up_boundary_defect"
check("unknown defect id is rejected",
      raises(ValueError, cb.validate_corpus, mutated))

renamed = copy.deepcopy(RAW_CORPUS)
renamed["defects"][0] = {
    "id": "helper_not_produktion",
    "expected_signal": renamed["defects"][0]["expected_signal"],
    "falsifier": renamed["defects"][0]["falsifier"],
}
check("mutated (near-miss) defect id is rejected",
      raises(ValueError, cb.validate_corpus, renamed))

duplicated = copy.deepcopy(RAW_CORPUS)
duplicated["defects"].append(copy.deepcopy(duplicated["defects"][0]))
check("duplicate defect id is rejected",
      raises(ValueError, cb.validate_corpus, duplicated))

incomplete = copy.deepcopy(RAW_CORPUS)
incomplete["defects"][1].pop("falsifier")
check("defect entry without falsifier is rejected",
      raises(ValueError, cb.validate_corpus, incomplete))

missing_one = copy.deepcopy(RAW_CORPUS)
missing_one["defects"].pop()
check("corpus missing any frozen id is rejected",
      raises(ValueError, cb.validate_corpus, missing_one))


# 2. strict result rows
check("valid row normalizes with complete cost vector",
      cb.validate_row(row())["cost"]["provider_cost_usd"] == 0.01)

for field in cb.REQUIRED_COST_FIELDS:
    broken = row()
    del broken["cost"][field]
    check("row missing required cost field %r is rejected" % field,
          raises(ValueError, cb.validate_row, broken))

zeroed = row()
zeroed["cost"]["rework_s"] = -1.0
check("negative rework cost is rejected", raises(ValueError, cb.validate_row, zeroed))

no_reasoning = row()
del no_reasoning["reasoning"]
check("row without reasoning identity is rejected",
      raises(ValueError, cb.validate_row, no_reasoning))

no_provider = row()
del no_provider["provider"]
check("row without provider identity is rejected",
      raises(ValueError, cb.validate_row, no_provider))

unknown_defect = row()
unknown_defect["defect_id"] = "not_frozen"
check("row with unknown defect_id is rejected",
      raises(ValueError, cb.validate_row, unknown_defect))

promoted_outcome = row()
promoted_outcome["outcome"] = "promoted"
check("non-vocabulary outcome is rejected",
      raises(ValueError, cb.validate_row, promoted_outcome))

empty_handle = row()
empty_handle["evidence_handle"] = ""
check("row with empty evidence_handle is rejected",
      raises(ValueError, cb.validate_row, empty_handle))

extra_field = row()
extra_field["confidence"] = 0.9
check("row with extra field is rejected",
      raises(ValueError, cb.validate_row, extra_field))

bad_ts = row()
bad_ts["ts"] = "2026-08-21T09:00:00"
check("timestamp without UTC offset is rejected",
      raises(ValueError, cb.validate_row, bad_ts))


# B8 repair regressions: schema_version is enforced, costs are finite,
# totals are order-independent under tied keys, ts form is narrow RFC3339.
version_two = row()
version_two["schema_version"] = 2
check("row schema_version other than 1 is rejected",
      raises(ValueError, cb.validate_row, version_two))

boolean_version = row()
boolean_version["schema_version"] = True
check("row boolean schema_version is rejected",
      raises(ValueError, cb.validate_row, boolean_version))

corpus_bool_version = copy.deepcopy(RAW_CORPUS)
corpus_bool_version["schema_version"] = True
check("corpus boolean schema_version is rejected",
      raises(ValueError, cb.validate_corpus, corpus_bool_version))

nan_cost = row()
nan_cost["cost"]["provider_cost_usd"] = float("nan")
check("NaN cost is rejected", raises(ValueError, cb.validate_row, nan_cost))

inf_cost = row()
inf_cost["cost"]["wall_s"] = float("inf")
check("infinite wall cost is rejected", raises(ValueError, cb.validate_row, inf_cost))

neg_inf_cost = row()
neg_inf_cost["cost"]["critic_s"] = float("-inf")
check("negative-infinite critic cost is rejected",
      raises(ValueError, cb.validate_row, neg_inf_cost))

BIG = float(2 ** 53)


def tied(wall_s):
    tied_row = row(day=21, hour=9)
    tied_row["cost"]["wall_s"] = wall_s
    return tied_row


tied_a = [tied(1.0), tied(BIG), tied(1.0)]
tied_b = [tied(1.0), tied(1.0), tied(BIG)]
rep_tied_a = cb.build_report(RAW_CORPUS, tied_a, cb.parse_ts(NOW))
rep_tied_b = cb.build_report(RAW_CORPUS, tied_b, cb.parse_ts(NOW))
fam_tied_a = next(
    f for f in rep_tied_a["families"] if f["defect_id"] == "helper_not_production")
fam_tied_b = next(
    f for f in rep_tied_b["families"] if f["defect_id"] == "helper_not_production")
check("tied-key reorder cannot change family totals",
      fam_tied_a["cost_totals"] == fam_tied_b["cost_totals"])
check("tied-key totals are exactly rounded (2**53 + 2), not sequential drift",
      fam_tied_a["cost_totals"]["wall_s"] == BIG + 2.0)

for bad_form in (
        "2026-08-21 09:00:00Z",       # space separator instead of T
        "2026-08-21T09:00:00",        # missing offset
        "2026-08-21T09:00:00+0517",   # offset without colon
        "2026-08-21T09:00:00Z ",      # trailing space
        "2026-08-21t09:00:00Z",       # lowercase t separator
        "\u0662\u06600\u0662\u0666-\u0660\u0668-\u0662\u0661T09:00:00Z"):
    check("ts form %r is rejected" % bad_form[:14],
          raises(ValueError, cb.parse_ts, bad_form))

check("extreme positive offset overflowing year 1 fails closed as ValueError",
      raises(ValueError, cb.parse_ts, "0001-01-01T00:00:00+23:59"))
check("extreme negative offset overflowing year 9999 fails closed as ValueError",
      raises(ValueError, cb.parse_ts, "9999-12-31T23:00:00-23:59"))
check("valid RFC3339 forms still parse and normalize to UTC",
      [ts.strftime("%Y-%m-%dT%H:%M:%SZ") for ts in (
          cb.parse_ts("2026-08-21T09:00:00Z"),
          cb.parse_ts("2026-08-21T14:29:00+05:30"),
          cb.parse_ts("2026-08-21T09:00:00.250-07:15"),
      )] == ["2026-08-21T09:00:00Z", "2026-08-21T08:59:00Z", "2026-08-21T16:15:00Z"])


# 3+4. deterministic totals, forced guards, immutability
fixture = [
    row(day=21, hour=9),
    row(day=21, hour=10, outcome="rejected"),
    row(defect_id="stale_check_after_spend", day=21, hour=11),
]
report_a = cb.build_report(RAW_CORPUS, fixture, cb.parse_ts(NOW))
report_b = cb.build_report(RAW_CORPUS, fixture, cb.parse_ts(NOW))
check("fixture report is byte-deterministic across runs",
      json.dumps(report_a, sort_keys=True) == json.dumps(report_b, sort_keys=True))

helper_family = next(
    f for f in report_a["families"] if f["defect_id"] == "helper_not_production")
check("family cost totals are exact over the fixture",
      helper_family["cost_totals"] == {
          "input_tokens": 200,
          "output_tokens": 100,
          "cache_read_tokens": 18000000,
          "wall_s": 120.0,
          "critic_s": 20.0,
          "rework_s": 0.0,
          "waiting_s": 10.0,
          "provider_cost_usd": 0.02,
      })
check("family counts accepted vs rejected honestly",
      helper_family["rows"] == 2 and helper_family["accepted"] == 1
      and helper_family["rejected"] == 1)
check("cohort claimed only with actual rows",
      report_a["cohort_claimed"] is True and report_a["rows"] == 3)

check("guards force routing_action=no_change and gepa=shadow_only",
      report_a["guards"] == {"routing_action": "no_change", "gepa": "shadow_only"})
check("guard overrides raise instead of applying",
      raises(TypeError, cb.build_report, RAW_CORPUS, fixture,
             cb.parse_ts(NOW), routing_action="consider_reuse"))
check("no scalar score and no promotion vocabulary anywhere",
      report_a["scalar_score"] is None
      and "consider_promotion" not in json.dumps(report_a)
      and report_a["promotion_owner"] == "sol")

snapshot_corpus = copy.deepcopy(RAW_CORPUS)
snapshot_fixture = copy.deepcopy(fixture)
cb.build_report(RAW_CORPUS, fixture, cb.parse_ts(NOW))
check("scoring never mutates the corpus or the rows",
      RAW_CORPUS == snapshot_corpus and fixture == snapshot_fixture)


# 5. honest empty reporting + CLI end-to-end
empty_report = cb.build_report(RAW_CORPUS, [], cb.parse_ts(NOW))
check("empty report stays valid and explicit",
      empty_report["rows"] == 0 and empty_report["cohort_claimed"] is False
      and empty_report["empty_state"]
      and all(f["rows"] == 0 for f in empty_report["families"])
      and sum(f["accepted"] + f["rejected"] for f in empty_report["families"]) == 0)

corpus_path = os.path.join(HERE, "critic_boundary_corpus.json")
with tempfile.TemporaryDirectory() as tmp:
    rows_path = os.path.join(tmp, "rows.jsonl")
    with open(rows_path, "w", encoding="utf-8") as fh:
        fh.write(json.dumps(row()) + "\n\n")
        fh.write(json.dumps(row(day=21, hour=10, outcome="rejected")) + "\n")
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = cb.main(["--corpus", corpus_path, "--now", NOW, rows_path])
    cli_rows = len(json.loads(out.getvalue())["families"]) if code == 0 else -1
    check("CLI scores fixture rows green", code == 0 and cli_rows == len(cb.FROZEN_IDS))

    empty_out = io.StringIO()
    with contextlib.redirect_stdout(empty_out):
        empty_code = cb.main(["--corpus", corpus_path, "--now", NOW])
    empty_cli = json.loads(empty_out.getvalue())
    check("CLI without rows produces an honest empty report",
          empty_code == 0 and empty_cli["rows"] == 0
          and empty_cli["cohort_claimed"] is False and bool(empty_cli["empty_state"]))

    bad_path = os.path.join(tmp, "bad.jsonl")
    with open(bad_path, "w", encoding="utf-8") as fh:
        fh.write(json.dumps({"garbage": True}) + "\n")
    err = io.StringIO()
    with contextlib.redirect_stderr(err):
        bad_code = cb.main(["--corpus", corpus_path, "--now", NOW, bad_path])
    check("CLI rejects invalid rows fail-closed", bad_code != 0 and "invalid row" in err.getvalue())

    err_missing = io.StringIO()
    with contextlib.redirect_stderr(err_missing):
        missing_code = cb.main(["--corpus", os.path.join(tmp, "absent.json"), "--now", NOW])
    check("CLI fails closed on unreadable corpus",
          missing_code != 0 and "cannot read corpus" in err_missing.getvalue())

for name, ok in checks:
    print(("PASS: " if ok else "FAIL: ") + name)
if any(not ok for _, ok in checks):
    print("CRITIC-BOUNDARY-CORPUS SELFCHECK: FAILED", file=sys.stderr)
    sys.exit(1)
print("CRITIC-BOUNDARY-CORPUS SELFCHECK: OK (%d checks)" % len(checks))

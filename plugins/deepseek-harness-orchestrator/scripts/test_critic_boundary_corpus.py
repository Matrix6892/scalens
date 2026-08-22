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

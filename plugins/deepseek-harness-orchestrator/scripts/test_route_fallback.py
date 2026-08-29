#!/usr/bin/env python3
"""Deterministic tests for the provider-neutral route fallback policy."""

from __future__ import annotations

import copy
import importlib.util
import json
import unittest
from pathlib import Path


SCRIPT_DIR = Path(__file__).parent
MODULE_PATH = SCRIPT_DIR / "route_fallback.py"
MANIFEST_PATH = SCRIPT_DIR.parent / "assets" / "capability-profiles.json"
spec = importlib.util.spec_from_file_location("route_fallback", MODULE_PATH)
fallback = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fallback)

GROUP = "ox-alpha-max"
OC_OR = "opencode-cli-openrouter-ox-alpha-max"
OC_GO = "opencode-cli-opencode-go-ox-alpha-free-max"
DSH_OR = "dsh-openrouter-ox-alpha-max"
DSH_GO = "dsh-opencode-go-ox-alpha-free-max"
DIGEST_A = "a" * 64
DIGEST_B = "b" * 64
NOW = "2026-08-23T18:00:00+00:00"


class RouteFallbackTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.production_manifest = json.loads(MANIFEST_PATH.read_text())
        cls.manifest = copy.deepcopy(cls.production_manifest)
        for route_id in cls.manifest["fallbackGroups"][GROUP]["routeIds"]:
            cls.manifest["routes"][route_id]["selectionEnabled"] = True

    def test_retired_ox_family_is_disabled_for_new_attempts(self):
        with self.assertRaisesRegex(
                fallback.FallbackError, "proven before dispatch"):
            fallback.decide(self.production_manifest, self.request())

    def request(self, attempted=None, remaining=3, classification="zero_delivery"):
        attempted = attempted or [OC_OR]
        health = {
            route_id: {
                "circuit": "closed",
                "consecutive_zero_delivery": 0,
                "canaries": {"text": None, "tool_call": None},
            }
            for route_id in self.manifest["fallbackGroups"][GROUP]["routeIds"]
        }
        return {
            "schema_version": 1,
            "group_id": GROUP,
            "primary_route_id": attempted[0],
            "current_route_id": attempted[-1],
            "attempted_route_ids": attempted,
            "remaining_attempts": remaining,
            "failure": {
                "classification": classification,
                "phase": "post_launch",
                "durable_output_bytes": 0,
                "effect_state": "none_proven",
                "attempt_receipt_digest": DIGEST_A,
                "ledger_record_digest": DIGEST_B,
            },
            "route_health": health,
            "now": NOW,
        }

    def test_walks_matrix_by_one_axis_provider_first(self):
        manifest = copy.deepcopy(self.manifest)
        for route_id in (DSH_OR, DSH_GO):
            manifest["routes"][route_id]["status"] = "proven"
        first = fallback.decide(manifest, self.request())
        self.assertEqual(first["decision"], "fallback")
        self.assertEqual(first["next_route_id"], OC_GO)
        self.assertEqual(first["changed_axis"], "provider")
        second = fallback.decide(manifest, self.request([OC_OR, OC_GO]))
        self.assertEqual(second["next_route_id"], DSH_GO)
        self.assertEqual(second["changed_axis"], "harness")
        third = fallback.decide(manifest, self.request([OC_OR, OC_GO, DSH_GO]))
        self.assertEqual(third["next_route_id"], DSH_OR)
        self.assertEqual(third["changed_axis"], "provider")

    def test_declared_unproven_route_is_not_used(self):
        manifest = copy.deepcopy(self.manifest)
        manifest["routes"][DSH_GO]["status"] = "declared_unproven"
        result = fallback.decide(manifest, self.request([OC_OR, OC_GO]))
        self.assertEqual(result["decision"], "stop")
        self.assertEqual(result["reason"], "no_proven_single_axis_fallback")

        attempted = self.request([OC_OR, OC_GO])
        manifest["routes"][OC_GO]["status"] = "declared_unproven"
        with self.assertRaisesRegex(
                fallback.FallbackError, "proven before dispatch"):
            fallback.decide(manifest, attempted)

    def test_validator_and_skill_failures_rebrief_same_route(self):
        for classification in (
                "validator_rejection", "missing_required_skill",
                "invalid_machine_output"):
            result = fallback.decide(
                self.manifest, self.request(classification=classification))
            self.assertEqual(result["decision"], "rebrief")
            self.assertEqual(result["next_route_id"], OC_OR)
            self.assertTrue(result["selector_required"])

        unsafe = self.request(classification="validator_rejection")
        unsafe["failure"]["effect_state"] = "unknown"
        result = fallback.decide(self.manifest, unsafe)
        self.assertEqual(result["decision"], "stop")
        self.assertEqual(
            result["reason"], "unknown_or_present_effect_blocks_route_replay")

    def test_incomplete_output_never_switches_route(self):
        result = fallback.decide(
            self.manifest, self.request(classification="incomplete_output"))
        self.assertEqual(result["decision"], "reslice_or_stop")
        self.assertIsNone(result["next_route_id"])

    def test_nonempty_output_or_unknown_effect_blocks_replay(self):
        nonempty = self.request()
        nonempty["failure"]["durable_output_bytes"] = 1
        self.assertEqual(fallback.decide(self.manifest, nonempty)["decision"], "stop")
        unknown = self.request()
        unknown["failure"]["effect_state"] = "unknown"
        self.assertEqual(fallback.decide(self.manifest, unknown)["decision"], "stop")

    def test_budget_blocks_fallback_and_rebrief(self):
        result = fallback.decide(self.manifest, self.request(remaining=0))
        self.assertEqual(result["reason"], "fallback_attempt_budget_exhausted")
        rebrief = fallback.decide(
            self.manifest,
            self.request(remaining=0, classification="validator_rejection"),
        )
        self.assertEqual(rebrief["reason"], "rebrief_budget_exhausted")

    def test_open_circuit_requires_fresh_text_and_tool_canaries(self):
        request = self.request()
        request["route_health"][OC_GO]["circuit"] = "open"
        request["route_health"][DSH_OR]["circuit"] = "open"
        stopped = fallback.decide(self.manifest, request)
        self.assertEqual(stopped["decision"], "stop")
        request["route_health"][OC_GO]["canaries"] = {
            "text": "2026-08-23T17:30:00+00:00",
            "tool_call": "2026-08-23T17:45:00+00:00",
        }
        resumed = fallback.decide(self.manifest, request)
        self.assertEqual(resumed["decision"], "fallback")
        evaluation = next(
            item for item in resumed["candidate_evaluations"]
            if item["route_id"] == OC_GO
        )
        self.assertEqual(evaluation["reason"], "requalified_by_fresh_canaries")

    def test_repeated_zero_delivery_opens_circuit_even_if_state_is_stale(self):
        request = self.request()
        request["route_health"][OC_GO]["consecutive_zero_delivery"] = 2
        request["route_health"][DSH_OR]["circuit"] = "open"
        result = fallback.decide(self.manifest, request)
        self.assertEqual(result["decision"], "stop")

    def test_diagonal_or_unrecorded_path_is_rejected(self):
        with self.assertRaisesRegex(fallback.FallbackError, "exactly one axis"):
            fallback.decide(self.manifest, self.request([OC_OR, DSH_GO]))
        missing_digest = self.request()
        missing_digest["failure"]["ledger_record_digest"] = ""
        with self.assertRaisesRegex(fallback.FallbackError, "ledger_record_digest"):
            fallback.decide(self.manifest, missing_digest)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Deterministic pure-stdlib self-check for the Orch delegation ledger.

The checks exercise the durable runtime seam, not a mock: records are appended
through the public API or CLI, activations are persisted in the real registry
shape, and selections re-verify evidence digests before returning lessons.
All timestamps and identities are fixtures; no network or provider SDK is used.
"""

from __future__ import annotations

import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock


SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

import delegation_ledger as ledger


ACTIVATED_AT = "2026-08-20T13:00:00Z"
SELECTED_AT = "2026-08-20T14:00:00Z"
EXPIRES_AT = "2026-09-20T12:00:00Z"


def candidate_lesson(version="v1"):
    return {
        "version": version,
        "cause": "The delegated actor skipped a machine-checkable preflight.",
        "falsifier": "Two holdouts pass without the preflight and without rework.",
        "holdout": "Reserve the next comparable packet as a holdout.",
        "expiry": "Review after two comparable holdouts or 2026-09-20.",
        "rollback": "Remove the candidate lesson from future Briefs.",
    }


def event(
    index,
    *,
    provider="provider.example",
    model="provider.example/model-free",
    harness="provider-neutral-harness",
    task_role="implementation",
    runtime_route="local-route-a",
    deployment_namespace="fixture-deployment",
    owner_namespace="fixture-owner",
    project_namespace="fixture-project",
    policy_namespace="fixture-policy-v1",
):
    """Return one strict, unique v2 event with exact route evidence."""
    return {
        "schema_version": 2,
        "ts": f"2026-08-20T12:{index:02d}:00Z",
        "deployment_namespace": deployment_namespace,
        "owner_namespace": owner_namespace,
        "project_namespace": project_namespace,
        "policy_namespace": policy_namespace,
        "task_family": "delegation-ledger-self-check",
        "provider": provider,
        "model": model,
        "harness": harness,
        "profile": "bounded-worker",
        "reasoning": "high",
        "harness_release": "fixture-release-1",
        "agent_mode": "read-only-understanding",
        "brief_version": "orch-brief-v2",
        "context_digest": "a" * 64,
        "skill_digest": "b" * 64,
        "understanding_policy": "required",
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": "c" * 64,
            "final_receipt_digest": f"{index + 1:064x}",
            "packet_digest": "e" * 64,
            "task_role": task_role,
            "logical_parent_packet_id": f"fixture-parent-{index}",
            "runtime_host_route_id": runtime_route,
        },
        "toolchain_epoch": "fixture-epoch-1",
        "outcome": "accepted_first_pass",
        "gate_covered": True,
        "gate_name": "fixture deterministic gate",
        "critic_covered": True,
        "critic_name": "fixture independent critic",
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    }


def request_for(record, *, include_optional=True, **overrides):
    request = {
        "schema_version": 1,
        "deployment_namespace": record["deployment_namespace"],
        "owner_namespace": record["owner_namespace"],
        "project_namespace": record["project_namespace"],
        "policy_namespace": record["policy_namespace"],
        "task_family": record["task_family"],
        "provider": record["provider"],
        "model": record["model"],
        "harness": record["harness"],
        "profile": record["profile"],
        "reasoning": record["reasoning"],
        "harness_release": record["harness_release"],
        "agent_mode": record["agent_mode"],
        "brief_version": record["brief_version"],
        "understanding_policy": record["understanding_policy"],
        "toolchain_epoch": record["toolchain_epoch"],
    }
    if include_optional:
        request.update({
            "task_role": record["understanding"]["task_role"],
            "runtime_host_route_id": record["understanding"]["runtime_host_route_id"],
        })
    request.update(overrides)
    return request


def required_scope(record, **extra):
    """Return the minimum namespace + exact route activation scope."""
    scope = {
        "deployment_namespace": record["deployment_namespace"],
        "owner_namespace": record["owner_namespace"],
        "project_namespace": record["project_namespace"],
        "policy_namespace": record["policy_namespace"],
        "provider": record["provider"],
        "model": record["model"],
        "harness": record["harness"],
        "reasoning": record["reasoning"],
        "harness_release": record["harness_release"],
        "agent_mode": record["agent_mode"],
        "brief_version": record["brief_version"],
        "understanding_policy": record["understanding_policy"],
    }
    scope.update(extra)
    return scope


def activation(
    lesson_id,
    evidence_digests,
    scope,
    *,
    expires_at=EXPIRES_AT,
):
    return {
        "schema_version": 1,
        "lesson_id": lesson_id,
        "lesson": candidate_lesson(f"v1-{lesson_id}"),
        "scope": scope,
        "evidence_record_digests": list(evidence_digests),
        "expires_at": expires_at,
        "decision_reason": "Sol accepted two comparable adjudicated records.",
        "activated_by": "sol",
    }


class DelegationLedgerSelfCheck(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(
            prefix="orch-delegation-ledger-test-", dir=SCRIPT_DIR)
        self.base = Path(self.temporary.name)

    def tearDown(self):
        self.temporary.cleanup()

    def root(self, name):
        return self.base / name

    def record_pair(self, root, **identity):
        first = event(1, **identity)
        second = event(2, **identity)
        first_result = ledger.record_event(root, first)
        second_result = ledger.record_event(root, second)
        return first, second, [
            first_result["record_digest"], second_result["record_digest"]]

    def seed_legacy_record(self, root, index=1):
        """Seed one pre-namespace record as migration input, never new evidence."""
        source = event(index)
        for field in (
            "provider",
            "deployment_namespace",
            "owner_namespace",
            "project_namespace",
            "policy_namespace",
        ):
            source.pop(field)
        source = ledger._strict_event(source, require_namespace=False)
        source_digest = ledger.digest_json(source)
        root.mkdir()
        (root / ledger.LEDGER_NAME).write_text(
            ledger.canonical_json(source) + "\n", encoding="utf-8")
        return source, source_digest

    def activate_pair(
        self,
        root,
        lesson_id="lesson-one",
        *,
        scope=None,
        now=ACTIVATED_AT,
        expires_at=EXPIRES_AT,
        **identity,
    ):
        first, second, digests = self.record_pair(root, **identity)
        if scope is None:
            scope = required_scope(first)
        entry = ledger.activate_lesson(
            root,
            activation(lesson_id, digests, scope, expires_at=expires_at),
            now=now,
        )
        return first, second, digests, entry

    def test_cold_start_is_empty_and_returns_non_mutating_mechanism(self):
        root = self.root("cold-start")
        fixture = event(0)

        result = ledger.select_lessons(
            root, request_for(fixture), now=SELECTED_AT)

        self.assertTrue(root.is_dir())
        self.assertFalse((root / ledger.LEDGER_NAME).exists())
        self.assertFalse((root / ledger.REGISTRY_NAME).exists())
        self.assertEqual(result["candidate_lessons"], [])
        self.assertEqual(result["schema_version"], 2)
        self.assertEqual(result["status"], "ready")
        self.assertEqual(result["applicable"], [])
        self.assertIsNone(result["blocking"])
        self.assertEqual(result["selected"], [])
        self.assertEqual(result["excluded"], [])
        self.assertEqual(result["mechanism"], {
            "mutates_policy": False,
            "mutates_routes": False,
            "mutates_prompts": False,
            "activation_owner": "sol",
        })

    def test_concurrent_cli_append_preserves_every_unique_record(self):
        root = self.root("concurrent")
        root.mkdir()
        processes = []
        expected_digests = set()
        for index in range(8):
            fixture = event(index)
            expected_digests.add(ledger.digest_json(fixture))
            event_path = self.base / f"event-{index}.json"
            event_path.write_text(
                json.dumps(fixture, ensure_ascii=False), encoding="utf-8")
            processes.append(subprocess.Popen(
                [
                    sys.executable,
                    str(SCRIPT_DIR / "delegation_ledger.py"),
                    "record",
                    "--event",
                    str(event_path),
                    "--state-root",
                    str(root),
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            ))

        failures = []
        for process in processes:
            stdout, stderr = process.communicate(timeout=20)
            if process.returncode != 0:
                failures.append((process.returncode, stdout, stderr))
        self.assertEqual(failures, [])

        raw = (root / ledger.LEDGER_NAME).read_bytes()
        records = ledger._ledger_records(raw)
        self.assertEqual(set(records), expected_digests)
        self.assertEqual(len(raw.splitlines()), len(expected_digests))

    def test_invalid_event_writes_nothing(self):
        root = self.root("invalid")
        fixture = event(0)
        fixture["untrusted_unknown_field"] = "must fail closed"

        with self.assertRaisesRegex(ledger.LedgerError, "unknown fields"):
            ledger.record_event(root, fixture)

        self.assertFalse(root.exists())

    def test_huge_numeric_cost_uses_the_ledger_error_contract(self):
        root = self.root("huge-numeric-cost")
        fixture = event(0)
        fixture["cost"] = {"wall_s": 10 ** 400}

        with self.assertRaisesRegex(ledger.LedgerError, "finite non-negative"):
            ledger.record_event(root, fixture)

        self.assertFalse(root.exists())

    def test_nested_unknown_field_is_rejected_on_record_and_existing_read(self):
        record_root = self.root("nested-unknown-record")
        fixture = event(0)
        fixture["cost"] = {"wall_s": 1.0, "untrusted_extension": 7}

        with self.assertRaisesRegex(ledger.LedgerError, "event.cost contains unknown"):
            ledger.record_event(record_root, fixture)

        self.assertFalse(record_root.exists())

        read_root = self.root("nested-unknown-read")
        read_root.mkdir()
        (read_root / ledger.LEDGER_NAME).write_text(
            ledger.canonical_json(fixture) + "\n", encoding="utf-8")

        with self.assertRaisesRegex(
                ledger.LedgerError, "ledger line 1 is invalid: event.cost"):
            ledger.select_lessons(
                read_root, request_for(event(0)), now=SELECTED_AT)

    def test_control_and_unicode_line_separator_characters_are_rejected(self):
        for name, forbidden in (("nul", "\x00"), ("line-separator", "\u2028")):
            with self.subTest(name=name):
                root = self.root(f"forbidden-{name}")
                fixture = event(0, model=f"safe{forbidden}unsafe")
                with self.assertRaisesRegex(
                        ledger.LedgerError, "must not inject multiline"):
                    ledger.record_event(root, fixture)
                self.assertFalse(root.exists())

    def test_duplicate_record_is_idempotent(self):
        root = self.root("duplicate")
        fixture = event(0)

        first = ledger.record_event(root, fixture)
        second = ledger.record_event(root, fixture)

        self.assertTrue(first["appended"])
        self.assertFalse(second["appended"])
        self.assertEqual(first["record_digest"], second["record_digest"])
        self.assertEqual(first["evidence_handle"], second["evidence_handle"])
        self.assertEqual(
            len((root / ledger.LEDGER_NAME).read_text(encoding="utf-8").splitlines()),
            1,
        )

    def test_equivalent_timestamp_and_cost_encodings_are_idempotent(self):
        root = self.root("equivalent-encodings")
        first_encoding = event(1)
        first_encoding["cost"] = {"wall_s": 1}
        equivalent_encoding = copy.deepcopy(first_encoding)
        equivalent_encoding["ts"] = "2026-08-20T14:01:00+02:00"
        equivalent_encoding["cost"]["wall_s"] = 1.0

        first = ledger.record_event(root, first_encoding)
        second = ledger.record_event(root, equivalent_encoding)

        self.assertTrue(first["appended"])
        self.assertFalse(second["appended"])
        self.assertEqual(first["record_digest"], second["record_digest"])
        self.assertEqual(
            len((root / ledger.LEDGER_NAME).read_text(encoding="utf-8").splitlines()),
            1,
        )

    def test_legacy_record_migration_preserves_observation_and_provenance(self):
        root = self.root("legacy-migration")
        source, source_digest = self.seed_legacy_record(root)
        enriched = copy.deepcopy(source)
        enriched.update({
            "provider": "generic-provider",
            "deployment_namespace": "fixture-deployment",
            "owner_namespace": "fixture-owner",
            "project_namespace": "fixture-project",
            "policy_namespace": "fixture-policy-v1",
            "migrated_from_record_digest": source_digest,
        })

        recorded = ledger.record_event(root, enriched)
        records = ledger._ledger_records(
            (root / ledger.LEDGER_NAME).read_bytes())

        self.assertTrue(recorded["appended"])
        self.assertEqual(len(records), 2)
        self.assertEqual(
            records[recorded["record_digest"]]["migrated_from_record_digest"],
            source_digest,
        )
        self.assertEqual(records[source_digest], source)
        selected = ledger.select_lessons(
            root, request_for(enriched), now=SELECTED_AT)
        self.assertEqual(selected["candidate_lessons"], [])

    def test_tampered_legacy_migration_is_rejected_without_append(self):
        root = self.root("tampered-migration")
        source, source_digest = self.seed_legacy_record(root)
        original = (root / ledger.LEDGER_NAME).read_bytes()
        tampered = copy.deepcopy(source)
        tampered.update({
            "provider": "generic-provider",
            "deployment_namespace": "fixture-deployment",
            "owner_namespace": "fixture-owner",
            "project_namespace": "fixture-project",
            "policy_namespace": "fixture-policy-v1",
            "migrated_from_record_digest": source_digest,
            "outcome": "accepted_after_rework",
        })

        with self.assertRaisesRegex(
                ledger.LedgerError, "migrated event changes its source observation"):
            ledger.record_event(root, tampered)

        self.assertEqual((root / ledger.LEDGER_NAME).read_bytes(), original)

    def test_preexisting_invalid_migration_fails_closed_on_read(self):
        root = self.root("preexisting-invalid-migration")
        source, source_digest = self.seed_legacy_record(root)
        tampered = copy.deepcopy(source)
        tampered.update({
            "provider": "generic-provider",
            "deployment_namespace": "fixture-deployment",
            "owner_namespace": "fixture-owner",
            "project_namespace": "fixture-project",
            "policy_namespace": "fixture-policy-v1",
            "migrated_from_record_digest": source_digest,
            "outcome": "accepted_after_rework",
        })
        ledger_path = root / ledger.LEDGER_NAME
        ledger_path.write_text(
            ledger.canonical_json(source) + "\n" + ledger.canonical_json(tampered) + "\n",
            encoding="utf-8",
        )

        with self.assertRaisesRegex(
                ledger.LedgerError, "migrated event changes its source observation"):
            ledger.select_lessons(root, request_for(event(1)), now=SELECTED_AT)

    def test_whitespace_normalized_duplicate_ledger_digest_is_rejected(self):
        root = self.root("normalized-duplicate")
        root.mkdir()
        fixture = event(1)
        spaced = copy.deepcopy(fixture)
        spaced["model"] = f"  {fixture['model']}  "
        ledger_path = root / ledger.LEDGER_NAME
        ledger_path.write_text(
            ledger.canonical_json(fixture) + "\n" + ledger.canonical_json(spaced) + "\n",
            encoding="utf-8",
        )

        with self.assertRaisesRegex(ledger.LedgerError, "duplicate record digest"):
            ledger.select_lessons(root, request_for(fixture), now=SELECTED_AT)

        self.assertEqual(len(ledger_path.read_text(encoding="utf-8").splitlines()), 2)

    @unittest.skipUnless(hasattr(os, "symlink"), "symlinks unavailable")
    def test_symlink_in_state_root_is_rejected(self):
        real_root = self.root("real-root")
        real_root.mkdir()
        linked_root = self.root("linked-root")
        os.symlink(real_root, linked_root)

        with self.assertRaisesRegex(ledger.LedgerError, "must not contain a symlink"):
            ledger.record_event(linked_root, event(0))

        self.assertFalse((real_root / ledger.LEDGER_NAME).exists())

    @unittest.skipUnless(hasattr(os, "symlink"), "symlinks unavailable")
    def test_dangling_runtime_file_symlinks_fail_closed(self):
        ledger_root = self.root("dangling-ledger")
        ledger_root.mkdir()
        ledger_path = ledger_root / ledger.LEDGER_NAME
        ledger_target = ledger_root / "missing-ledger-target"
        os.symlink(ledger_target, ledger_path)

        with self.assertRaisesRegex(ledger.LedgerError, "cannot open runtime state"):
            ledger.record_event(ledger_root, event(0))

        self.assertTrue(ledger_path.is_symlink())
        self.assertFalse(ledger_target.exists())

        registry_root = self.root("dangling-registry")
        registry_root.mkdir()
        registry_path = registry_root / ledger.REGISTRY_NAME
        registry_target = registry_root / "missing-registry-target"
        os.symlink(registry_target, registry_path)

        with self.assertRaisesRegex(ledger.LedgerError, "cannot open runtime state"):
            ledger.select_lessons(
                registry_root, request_for(event(0)), now=SELECTED_AT)

        self.assertTrue(registry_path.is_symlink())
        self.assertFalse(registry_target.exists())

    def test_corrupt_ledger_fails_closed_without_append(self):
        root = self.root("corrupt-ledger")
        root.mkdir()
        ledger_path = root / ledger.LEDGER_NAME
        corrupt = b'{"schema_version":2,"truncated":'
        ledger_path.write_bytes(corrupt)

        with self.assertRaisesRegex(ledger.LedgerError, "ledger line 1 is invalid"):
            ledger.record_event(root, event(0))

        self.assertEqual(ledger_path.read_bytes(), corrupt)

    def test_corrupt_ledger_fails_selection_without_active_lessons(self):
        root = self.root("corrupt-ledger-empty-registry")
        root.mkdir()
        ledger_path = root / ledger.LEDGER_NAME
        corrupt = b'{"schema_version":2,"truncated":'
        ledger_path.write_bytes(corrupt)

        with self.assertRaisesRegex(ledger.LedgerError, "ledger line 1 is invalid"):
            ledger.select_lessons(root, request_for(event(0)), now=SELECTED_AT)

        self.assertFalse((root / ledger.REGISTRY_NAME).exists())
        self.assertEqual(ledger_path.read_bytes(), corrupt)

    def test_atomic_replacement_preserves_target_after_partial_write_failure(self):
        root = self.root("atomic-preservation")
        ledger.record_event(root, event(1))
        ledger_path = root / ledger.LEDGER_NAME
        original = ledger_path.read_bytes()

        def partial_then_fail(fd, payload):
            os.write(fd, bytes(payload[:17]))
            raise ledger.LedgerError("injected partial write failure")

        with mock.patch.object(ledger, "_write_all", side_effect=partial_then_fail):
            with self.assertRaisesRegex(ledger.LedgerError, "partial write failure"):
                ledger.record_event(root, event(2))

        self.assertEqual(ledger_path.read_bytes(), original)
        self.assertEqual(list(root.glob(f".{ledger.LEDGER_NAME}.*")), [])

    def test_corrupt_registry_fails_closed_without_replacement(self):
        root = self.root("corrupt-registry")
        root.mkdir()
        registry_path = root / ledger.REGISTRY_NAME
        corrupt = b'{"schema_version":1,"lessons":['
        registry_path.write_bytes(corrupt)

        with self.assertRaisesRegex(ledger.LedgerError, "registry is not valid"):
            ledger.select_lessons(root, request_for(event(0)), now=SELECTED_AT)

        self.assertEqual(registry_path.read_bytes(), corrupt)

    def test_recording_candidate_lesson_never_activates_it(self):
        root = self.root("record-only")
        fixture = event(0)
        fixture["lesson"] = candidate_lesson()

        recorded = ledger.record_event(root, fixture)
        result = ledger.select_lessons(
            root, request_for(fixture), now=SELECTED_AT)

        self.assertTrue(recorded["appended"])
        self.assertFalse((root / ledger.REGISTRY_NAME).exists())
        self.assertEqual(result["candidate_lessons"], [])
        self.assertEqual(result["selected"], [])

    def test_two_distinct_rejected_zero_delivery_attempts_support_sol_activation(self):
        root = self.root("zero-delivery-evidence")
        attempts = []
        digests = []
        for index in (1, 2):
            attempt = event(index)
            attempt.update({
                "outcome": "rejected",
                "gate_covered": False,
                "critic_covered": False,
                "lesson": {
                    **candidate_lesson("v1-zero-delivery-observation"),
                    "cause": (
                        "The actor stopped without a nonempty delivery after "
                        "a required delegated attempt."
                    ),
                },
            })
            attempt.pop("gate_name")
            attempt.pop("critic_name")
            attempt["understanding"].update({
                "initial_status": "needs_context",
                "sol_verdict": "stop",
                "mismatch_categories": ["evidence"],
                "repair_kind": "stopped",
            })
            recorded = ledger.record_event(root, attempt)
            attempts.append(attempt)
            digests.append(recorded["record_digest"])

        before_activation = ledger.select_lessons(
            root, request_for(attempts[0]), now=SELECTED_AT)
        self.assertEqual(before_activation["candidate_lessons"], [])
        self.assertEqual(before_activation["selected"], [])

        activated = ledger.activate_lesson(
            root,
            activation(
                "zero-delivery-recovery",
                digests,
                required_scope(attempts[0]),
            ),
            now=ACTIVATED_AT,
        )
        selected = ledger.select_lessons(
            root, request_for(attempts[0]), now=SELECTED_AT)

        self.assertEqual(activated["evidence_handles"], digests)
        self.assertEqual(
            [item["lesson_id"] for item in selected["selected"]],
            ["zero-delivery-recovery"],
        )
        self.assertEqual(
            selected["candidate_lessons"], [activated["lesson"]])

    def test_one_evidence_record_cannot_activate_lesson(self):
        root = self.root("one-evidence")
        fixture = event(0)
        recorded = ledger.record_event(root, fixture)
        proposed = activation(
            "one-evidence",
            [recorded["record_digest"]],
            required_scope(fixture),
        )

        with self.assertRaisesRegex(ledger.LedgerError, "at least 2 unique"):
            ledger.activate_lesson(root, proposed, now=ACTIVATED_AT)

        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

    def test_activation_requires_minimum_namespace_and_route_scope(self):
        root = self.root("minimum-scope")
        first, _, digests = self.record_pair(root)
        incomplete_scope = required_scope(first)
        incomplete_scope.pop("reasoning")

        with self.assertRaisesRegex(
                ledger.LedgerError, "missing required namespace/route fields: reasoning"):
            ledger.activate_lesson(
                root,
                activation("incomplete-scope", digests, incomplete_scope),
                now=ACTIVATED_AT,
            )

        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

    def test_scope_is_exact_and_request_may_only_be_wider(self):
        root = self.root("scope")
        first, _, digests = self.record_pair(root)
        scoped = required_scope(
            first, task_role=first["understanding"]["task_role"])
        ledger.activate_lesson(
            root, activation("exact-scope", digests, scoped), now=ACTIVATED_AT)

        wider_request = request_for(first, include_optional=True)
        wider_result = ledger.select_lessons(
            root, wider_request, now=SELECTED_AT)
        self.assertEqual(
            [item["lesson_id"] for item in wider_result["selected"]],
            ["exact-scope"],
        )

        narrower_request = request_for(first, include_optional=False)
        narrower_result = ledger.select_lessons(
            root, narrower_request, now=SELECTED_AT)
        self.assertEqual(narrower_result["selected"], [])
        self.assertIn(
            {"lesson_id": "exact-scope", "reason": "scope_mismatch"},
            narrower_result["excluded"],
        )

        mismatch_request = request_for(first, model="another/model")
        mismatch_result = ledger.select_lessons(
            root, mismatch_request, now=SELECTED_AT)
        self.assertEqual(mismatch_result["selected"], [])
        self.assertIn(
            {"lesson_id": "exact-scope", "reason": "scope_mismatch"},
            mismatch_result["excluded"],
        )

    def test_project_policy_and_harness_release_cannot_cross_select(self):
        root = self.root("namespace-isolation")
        first, _, digests = self.record_pair(root)
        ledger.activate_lesson(
            root,
            activation("namespace-bound", digests, required_scope(first)),
            now=ACTIVATED_AT,
        )

        matching = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)
        self.assertEqual(
            [item["lesson_id"] for item in matching["selected"]],
            ["namespace-bound"],
        )

        for field, wrong_value in (
            ("project_namespace", "another-project"),
            ("policy_namespace", "another-policy-version"),
            ("harness_release", "fixture-release-2"),
        ):
            with self.subTest(field=field):
                isolated = ledger.select_lessons(
                    root,
                    request_for(first, **{field: wrong_value}),
                    now=SELECTED_AT,
                )
                self.assertEqual(isolated["selected"], [])
                self.assertIn(
                    {"lesson_id": "namespace-bound", "reason": "scope_mismatch"},
                    isolated["excluded"],
                )

    def test_inactive_and_expired_lessons_are_excluded(self):
        root = self.root("lifecycle")
        first, _, digests = self.record_pair(root)
        scope = required_scope(first)
        ledger.activate_lesson(
            root,
            activation("inactive-lesson", digests, scope),
            now=ACTIVATED_AT,
        )
        ledger.activate_lesson(
            root,
            activation(
                "expired-lesson",
                digests,
                scope,
                expires_at="2026-08-21T12:00:00Z",
            ),
            now=ACTIVATED_AT,
        )
        ledger.deactivate_lesson(
            root,
            "inactive-lesson",
            "Holdout falsified the candidate lesson.",
            now="2026-08-20T14:00:00Z",
        )

        result = ledger.select_lessons(
            root, request_for(first), now="2026-08-22T12:00:00Z")

        self.assertEqual(result["selected"], [])
        self.assertEqual(result["candidate_lessons"], [])
        self.assertIn(
            {"lesson_id": "inactive-lesson", "reason": "inactive"},
            result["excluded"],
        )
        self.assertIn(
            {"lesson_id": "expired-lesson", "reason": "expired"},
            result["excluded"],
        )

    def test_four_applicable_lessons_block_instead_of_silent_cap(self):
        root = self.root("cap")
        first, _, digests = self.record_pair(root)
        scope = required_scope(first)
        for lesson_id in ("cap-01", "cap-02", "cap-03", "cap-04"):
            ledger.activate_lesson(
                root,
                activation(lesson_id, digests, scope),
                now=ACTIVATED_AT,
            )

        selected_once = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)
        selected_twice = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)

        self.assertEqual(selected_once, selected_twice)
        self.assertEqual(selected_once["schema_version"], 2)
        self.assertEqual(selected_once["status"], "blocked")
        self.assertEqual(selected_once["selected"], [])
        self.assertEqual(selected_once["candidate_lessons"], [])
        self.assertEqual(
            [item["lesson_id"] for item in selected_once["applicable"]],
            ["cap-04", "cap-03", "cap-02", "cap-01"],
        )
        self.assertEqual(selected_once["blocking"], {
            "reason": "lesson_capacity_conflict",
            "applicable_count": 4,
            "limit": 3,
        })
        self.assertNotIn("cap", {item["reason"] for item in selected_once["excluded"]})
        digestless = dict(selected_once)
        selection_digest = digestless.pop("selection_digest")
        self.assertEqual(selection_digest, ledger.digest_json(digestless))

        request_path = self.base / "blocked-selection-request.json"
        request_path.write_text(
            json.dumps(request_for(first), ensure_ascii=False), encoding="utf-8")
        cli = subprocess.run(
            [
                sys.executable, str(SCRIPT_DIR / "delegation_ledger.py"),
                "select", "--request", str(request_path),
                "--state-root", str(root), "--now", SELECTED_AT,
            ],
            text=True, capture_output=True, check=False,
        )
        self.assertEqual(cli.returncode, 3)
        self.assertEqual(json.loads(cli.stdout)["status"], "blocked")

    def test_direct_event_cannot_claim_lesson_application(self):
        root = self.root("direct-lesson-application")
        fixture = event(1)
        fixture.update({
            "attempt_receipt_digest": "1" * 64,
            "prepared_delegation_digest": "2" * 64,
            "lesson_selection_digest": "3" * 64,
            "lesson_application": {
                "selection_digest": "3" * 64,
                "selected": [{"lesson_id": "claimed-lesson", "version": "v1"}],
            },
        })

        with self.assertRaisesRegex(
                ledger.LedgerError, "may only be derived by delegation settle"):
            ledger.record_event(root, fixture)

        self.assertFalse(root.exists())

        mismatched_root = self.root("mismatched-lesson-application")
        event_without_claim = dict(fixture)
        event_without_claim.pop("lesson_application")
        with self.assertRaisesRegex(
                ledger.LedgerError, "must match lesson_selection_digest"):
            ledger._record_settled_event(mismatched_root, event_without_claim, {
                "selection_digest": "4" * 64,
                "selected": [{"lesson_id": "claimed-lesson", "version": "v1"}],
            })
        self.assertFalse(mismatched_root.exists())

    def test_evaluate_lessons_is_read_only_and_scope_isolated(self):
        root = self.root("evaluate-lessons")
        first = event(1)
        second = event(2)
        digests = [
            ledger.record_event(root, item)["record_digest"]
            for item in (first, second)
        ]
        ledger.activate_lesson(
            root,
            activation("evaluated-lesson", digests, required_scope(first)),
            now=ACTIVATED_AT,
        )

        def record_attributed(index, outcome, selected, **identity):
            attributed = event(index, **identity)
            attributed["outcome"] = outcome
            selection_digest = f"{index + 20:064x}"
            attributed.update({
                "attempt_receipt_digest": f"{index + 30:064x}",
                "prepared_delegation_digest": f"{index + 40:064x}",
                "lesson_selection_digest": selection_digest,
            })
            return ledger._record_settled_event(root, attributed, {
                "selection_digest": selection_digest,
                "selected": selected,
            })

        applied_identity = [{
            "lesson_id": "evaluated-lesson",
            "version": "v1-evaluated-lesson",
        }]
        record_attributed(3, "accepted_first_pass", applied_identity)
        record_attributed(4, "accepted_after_rework", applied_identity)
        record_attributed(5, "rejected", [])
        record_attributed(
            6, "rejected", applied_identity, project_namespace="foreign-project")
        record_attributed(
            7, "rejected", applied_identity, harness="other-harness")

        registry_before = (root / ledger.REGISTRY_NAME).read_bytes()
        events_before = (root / ledger.LEDGER_NAME).read_bytes()
        result = ledger.evaluate_lessons(
            root, request_for(first), now=SELECTED_AT)
        report = result["lessons"][0]

        self.assertTrue(report["source_error_proven_by_sol"])
        self.assertEqual(len(report["source_evidence_handles"]), 2)
        self.assertEqual(report["source_evidence_outcomes"], {
            "accepted_first_pass": 2,
            "accepted_after_rework": 0,
            "rejected": 0,
        })
        self.assertEqual(report["applied_distinct_attempts"], 2)
        self.assertEqual(report["outcomes_with_lesson"], {
            "accepted_first_pass": 1,
            "accepted_after_rework": 1,
            "rejected": 0,
        })
        self.assertEqual(report["outcomes_without_lesson"]["rejected"], 1)
        self.assertEqual(
            report["improvement_evidence"],
            "positive_observation_needs_holdout",
        )
        self.assertFalse(report["counterevidence_observed"])
        self.assertEqual(report["recommendation"], "keep")
        self.assertEqual(result["mechanism"], {
            "mutates_registry": False,
            "mutates_policy": False,
            "mutates_routes": False,
            "promotion_owner": "sol",
        })
        self.assertEqual((root / ledger.REGISTRY_NAME).read_bytes(), registry_before)
        self.assertEqual((root / ledger.LEDGER_NAME).read_bytes(), events_before)
        foreign = ledger.evaluate_lessons(
            root,
            request_for(first, project_namespace="foreign-project"),
            now=SELECTED_AT,
        )
        self.assertEqual(foreign["lessons"], [])

        request_path = self.base / "lesson-evaluation-request.json"
        request_path.write_text(
            json.dumps(request_for(first), ensure_ascii=False), encoding="utf-8")
        cli = subprocess.run(
            [
                sys.executable, str(SCRIPT_DIR / "delegation_ledger.py"),
                "evaluate-lessons", "--request", str(request_path),
                "--state-root", str(root), "--now", SELECTED_AT,
            ],
            text=True, capture_output=True, check=False,
        )
        self.assertEqual(cli.returncode, 0)
        self.assertEqual(
            json.loads(cli.stdout)["report_digest"], result["report_digest"])

    def test_stale_guard_candidate_is_retired_not_promoted(self):
        root = self.root("stale-guard-candidate")
        source = [event(1), event(2)]
        for item in source:
            item["security_lesson"] = {
                "invariant": "Every applicable lesson is covered before dispatch.",
                "counter_probe": "Try to dispatch with four applicable lessons.",
            }
        digests = [
            ledger.record_event(root, item)["record_digest"] for item in source]
        ledger.activate_lesson(
            root,
            activation("guard-candidate", digests, required_scope(source[0])),
            now=ACTIVATED_AT,
        )

        changed_release = request_for(source[0], harness_release="fixture-release-2")
        report = ledger.evaluate_lessons(
            root, changed_release, now=SELECTED_AT)["lessons"][0]

        self.assertTrue(report["machine_guard_candidate"])
        self.assertTrue(report["stale"])
        self.assertIn(
            "dependency_mismatch:harness_release", report["stale_reasons"])
        self.assertEqual(report["recommendation"], "retire")

    def test_mixed_precision_activation_times_sort_chronologically(self):
        root = self.root("mixed-precision-order")
        first, _, digests = self.record_pair(root)
        scope = required_scope(first)
        ledger.activate_lesson(
            root,
            activation("whole-second", digests, scope),
            now="2026-08-20T13:00:00Z",
        )
        ledger.activate_lesson(
            root,
            activation("fraction-later", digests, scope),
            now="2026-08-20T13:00:00.900Z",
        )

        result = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)

        self.assertEqual(
            [item["lesson_id"] for item in result["selected"]],
            ["fraction-later", "whole-second"],
        )

    def test_evidence_mismatch_and_digest_drift_fail_closed(self):
        root = self.root("evidence")
        first, second, digests = self.record_pair(root)
        scope = required_scope(first)

        missing_digest = "f" * 64
        with self.assertRaisesRegex(ledger.LedgerError, "evidence is absent"):
            ledger.activate_lesson(
                root,
                activation("missing-evidence", [digests[0], missing_digest], scope),
                now=ACTIVATED_AT,
            )
        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

        mismatch_scope = dict(scope, model="different/model")
        with self.assertRaisesRegex(ledger.LedgerError, "does not match"):
            ledger.activate_lesson(
                root,
                activation("mismatched-evidence", digests, mismatch_scope),
                now=ACTIVATED_AT,
            )
        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

        ledger.activate_lesson(
            root,
            activation("digest-drift", digests, scope),
            now=ACTIVATED_AT,
        )
        drifted = dict(first)
        drifted["ts"] = "2026-08-20T12:59:00Z"
        (root / ledger.LEDGER_NAME).write_text(
            ledger.canonical_json(drifted) + "\n" + ledger.canonical_json(second) + "\n",
            encoding="utf-8",
        )

        with self.assertRaisesRegex(ledger.LedgerError, "evidence is absent"):
            ledger.select_lessons(root, request_for(first), now=SELECTED_AT)

    def test_duplicate_attempt_receipt_cannot_supply_two_evidence_records(self):
        root = self.root("duplicate-attempt")
        first = event(1)
        second = event(2)
        second["understanding"]["logical_parent_packet_id"] = (
            first["understanding"]["logical_parent_packet_id"])
        second["understanding"]["final_receipt_digest"] = (
            first["understanding"]["final_receipt_digest"])
        first_result = ledger.record_event(root, first)
        second_result = ledger.record_event(root, second)
        self.assertNotEqual(
            first_result["record_digest"], second_result["record_digest"])

        with self.assertRaisesRegex(
                ledger.LedgerError, "needs distinct adjudicated attempts"):
            ledger.activate_lesson(
                root,
                activation(
                    "duplicate-attempt",
                    [first_result["record_digest"], second_result["record_digest"]],
                    required_scope(first),
                ),
                now=ACTIVATED_AT,
            )

        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

    def test_activation_evidence_cannot_postdate_activation(self):
        root = self.root("future-evidence")
        first, _, digests = self.record_pair(root)

        with self.assertRaisesRegex(ledger.LedgerError, "evidence postdates activation"):
            ledger.activate_lesson(
                root,
                activation("future-evidence", digests, required_scope(first)),
                now="2026-08-20T12:01:30Z",
            )

        self.assertFalse((root / ledger.REGISTRY_NAME).exists())

    def test_deactivate_round_trip_removes_lesson_from_selection(self):
        root = self.root("deactivate")
        first, _, _, _ = self.activate_pair(root, lesson_id="round-trip")
        before = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)
        self.assertEqual(
            [item["lesson_id"] for item in before["selected"]], ["round-trip"])

        deactivated = ledger.deactivate_lesson(
            root,
            "round-trip",
            "Holdout falsified the candidate lesson.",
            now="2026-08-20T14:00:00Z",
        )
        self.assertEqual(deactivated["status"], "inactive")
        self.assertEqual(deactivated["deactivated_at"], "2026-08-20T14:00:00Z")

        after = ledger.select_lessons(
            root, request_for(first), now="2026-08-20T15:00:00Z")
        self.assertEqual(after["selected"], [])
        self.assertIn(
            {"lesson_id": "round-trip", "reason": "inactive"},
            after["excluded"],
        )
        with self.assertRaisesRegex(ledger.LedgerError, "already inactive"):
            ledger.deactivate_lesson(
                root,
                "round-trip",
                "A second deactivation must fail closed.",
                now="2026-08-20T16:00:00Z",
            )

    def test_deactivation_and_selection_cannot_predate_registry(self):
        root = self.root("registry-time-monotonic")
        first, _, _, _ = self.activate_pair(root, lesson_id="time-bound")
        registry_path = root / ledger.REGISTRY_NAME
        before = registry_path.read_bytes()

        with self.assertRaisesRegex(
                ledger.LedgerError, "deactivation time predates registry.updated_at"):
            ledger.deactivate_lesson(
                root,
                "time-bound",
                "A stale caller must not rewrite newer state.",
                now="2026-08-20T12:59:59Z",
            )
        self.assertEqual(registry_path.read_bytes(), before)

        with self.assertRaisesRegex(
                ledger.LedgerError, "selection time predates registry.updated_at"):
            ledger.select_lessons(
                root,
                request_for(first),
                now="2026-08-20T12:59:59Z",
            )
        self.assertEqual(registry_path.read_bytes(), before)

    def test_arbitrary_provider_model_and_harness_identities_are_data(self):
        root = self.root("provider-neutral")
        arbitrary_identity = {
            "provider": "provider.invalid/Ω",
            "model": "provider.invalid/free-model-∞",
            "harness": "bespoke-harness/α-17",
            "runtime_route": "host-route/β",
        }
        arbitrary_fixture = event(1, **arbitrary_identity)
        first, _, _, _ = self.activate_pair(
            root,
            lesson_id="arbitrary-identity",
            scope=required_scope(
                arbitrary_fixture,
                runtime_host_route_id=arbitrary_identity["runtime_route"],
            ),
            **arbitrary_identity,
        )

        result = ledger.select_lessons(
            root, request_for(first), now=SELECTED_AT)

        self.assertEqual(
            [item["lesson_id"] for item in result["selected"]],
            ["arbitrary-identity"],
        )
        self.assertFalse(result["mechanism"]["mutates_policy"])
        self.assertFalse(result["mechanism"]["mutates_routes"])
        self.assertFalse(result["mechanism"]["mutates_prompts"])
        self.assertEqual(result["mechanism"]["activation_owner"], "sol")


if __name__ == "__main__":
    unittest.main(verbosity=2)

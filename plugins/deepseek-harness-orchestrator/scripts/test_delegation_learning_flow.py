#!/usr/bin/env python3
"""Deterministic end-to-end checks for the current Orch learning cycle."""

import copy
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

import brief_compiler as brief
import delegation_cycle as cycle
import delegation_ledger as ledger


MANIFEST = json.loads(
    (SCRIPT_DIR.parent / "assets" / "capability-profiles.json").read_text(
        encoding="utf-8"))
ROUTE = "dsh-pro-native"
NOW = "2026-08-23T12:00:00Z"
ACTIVATED_AT = "2026-08-23T11:00:00Z"
EXPIRES_AT = "2026-09-23T00:00:00Z"


def packet(packet_id="flow-packet-1", task_family="flow-family"):
    return {
        "schema_version": 1,
        "packet_id": packet_id,
        "task_family": task_family,
        "outcome": "Return one bounded tested artifact.",
        "deliverables": ["One artifact"],
        "non_goals": ["No remote effects"],
        "constraints": ["Use the frozen route"],
        "acceptance_oracles": ["The fixture check passes"],
        "context_plan": {
            "must_know": ["fixture contract"],
            "may_discover": ["fixture source"],
            "excluded": ["credentials"],
            "relevant_failures": ["unbound lesson prose"],
        },
        "authority": {
            "acceptance_owner": "GPT-5.6 Sol",
            "worker_may_decide": ["fixture implementation details"],
        },
        "stop_conditions": ["Route identity becomes unknown"],
    }


def request(project="project-a", task_family="flow-family"):
    return {
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": project,
        "policy_namespace": "fixture-policy-v1",
        "task_family": task_family,
        "provider": "deepseek-official",
        "model": "deepseek-v4-pro",
        "harness": "deepseek-harness",
        "profile": "orchestration-full",
        "reasoning": "max",
        "harness_release": "dsh-v0.1.0-rc.7",
        "agent_mode": "dsh-headless-native",
        "brief_version": "orch-brief-v2",
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": "implementation",
        "runtime_host_route_id": ROUTE,
    }


def observation(index, project="project-a"):
    req = request(project)
    return {
        "schema_version": 2,
        "ts": f"2026-08-23T10:0{index}:00Z",
        **{field: req[field] for field in (
            "deployment_namespace", "owner_namespace", "project_namespace",
            "policy_namespace", "task_family", "provider", "model", "harness",
            "profile", "reasoning", "harness_release", "agent_mode",
            "brief_version", "understanding_policy", "toolchain_epoch",
        )},
        "context_digest": "a" * 64,
        "skill_digest": "b" * 64,
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": f"{index + 1:064x}",
            "final_receipt_digest": f"{index + 11:064x}",
            "packet_digest": f"{index + 21:064x}",
            "task_role": req["task_role"],
            "logical_parent_packet_id": f"evidence-packet-{index}",
            "runtime_host_route_id": req["runtime_host_route_id"],
        },
        "outcome": "rejected",
        "gate_covered": False,
        "critic_covered": False,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    }


def lesson():
    return {
        "version": "v1",
        "cause": "Selected lesson prose was not bound to its attempt.",
        "falsifier": "Two comparable attempts preserve the selection digest.",
        "holdout": "Bind the selected lesson receipt into the attempt.",
        "expiry": "Review after two comparable attempts.",
        "rollback": "Remove the lesson if binding adds more cost than value.",
    }


def activation_scope(event):
    return {field: event[field] for field in (
        "deployment_namespace", "owner_namespace", "project_namespace",
        "policy_namespace", "provider", "model", "harness", "reasoning",
        "harness_release", "agent_mode", "brief_version", "understanding_policy",
    )}


def seed(root, *, activate=True, project="project-a"):
    events = [observation(1, project), observation(2, project)]
    digests = [ledger.record_event(root, item)["record_digest"] for item in events]
    if activate:
        ledger.activate_lesson(root, {
            "schema_version": 1,
            "lesson_id": "selection-binding-v1",
            "lesson": lesson(),
            "scope": activation_scope(events[0]),
            "evidence_record_digests": digests,
            "expires_at": EXPIRES_AT,
            "decision_reason": "Sol accepted two comparable fixture observations.",
            "activated_by": "sol",
        }, now=ACTIVATED_AT)


def seed_applicable_lessons(root, count):
    events = [observation(1), observation(2)]
    digests = [ledger.record_event(root, item)["record_digest"] for item in events]
    for index in range(count):
        ledger.activate_lesson(root, {
            "schema_version": 1,
            "lesson_id": f"capacity-lesson-{index + 1}",
            "lesson": {**lesson(), "version": f"v{index + 1}"},
            "scope": activation_scope(events[0]),
            "evidence_record_digests": digests,
            "expires_at": EXPIRES_AT,
            "decision_reason": "Sol accepted two comparable fixture observations.",
            "activated_by": "sol",
        }, now=ACTIVATED_AT)


def staged_skills(root):
    skills_root = Path(root) / "staged-skills"
    for name in ("ponytail", "orch-worker"):
        skill_dir = skills_root / name
        skill_dir.mkdir(parents=True, exist_ok=True)
        skill_file = skill_dir / "SKILL.md"
        if not skill_file.exists():
            skill_file.write_text(f"# {name}\n\nfixture contract\n", encoding="utf-8")
    return skills_root


def prepared(root, *, project="project-a", packet_id="flow-packet-1", now=NOW,
             accepted_understanding_receipt_digest="c" * 64):
    return cycle.prepare(
        packet(packet_id), request(project), MANIFEST, ROUTE,
        ["ponytail", "orch-worker"], {},
        skills_root=staged_skills(root),
        accepted_understanding_receipt_digest=(
            accepted_understanding_receipt_digest
        ),
        state_root=root, now=now)


def attempt_for(prepared_value, *, status="accepted_first_pass", missing_skills=False):
    compiled = prepared_value["compiled_brief"]
    route = prepared_value["route_identity"]
    return {
        "schema_version": 1,
        "packet_id": prepared_value["resolved_packet"]["packet_id"],
        "status": status,
        "invocation_plan": {
            "route_id": route["route_id"],
            "harness": route["harness"],
            "harness_release": route["harness_release"],
            "model": route["model"],
            "reasoning": route["reasoning"],
            "agent_mode": route["agent_mode"],
            "brief_version": compiled["brief_version"],
            "context_digest": compiled["context_digest"],
            "skill_digest": compiled["skill_digest"],
            "understanding_policy": compiled["understanding_policy"]["policy"],
            "understanding_receipt_digest": "c" * 64,
            "lesson_selection_digest": prepared_value[
                "lesson_selection_receipt"]["selection_digest"],
        },
        "actors": [{
            "actor_id": "fixture-worker",
            "session_id": "fixture-session",
            "role": "implementation",
            "model": route["model"],
            "agent_mode": route["agent_mode"],
            "required_skills": ["ponytail", "orch-worker"],
            "skills_invoked": ["ponytail"] if missing_skills else [
                "ponytail", "orch-worker"],
            "skill_evidence": "durable_session_log",
        }],
        "checks": ([{
            "name": "required_skills", "status": "fail",
            "evidence": "orch-worker was absent from the durable log",
        }, {
            "name": "nonempty_delivery", "status": "fail",
            "evidence": "the actor returned zero text parts",
        }] if missing_skills else [{
            "name": "fixture_gate", "status": "pass",
            "evidence": "fixture gate passed",
        }]),
        "usage": {
            "input_tokens": 1, "output_tokens": 0 if missing_skills else 1,
            "cache_read_tokens": 0, "wall_s": 1,
        },
        "result": "zero delivery" if missing_skills else "fixture accepted",
    }


def settlement_event(prepared_value, attempt, ts="2026-08-23T13:00:00Z"):
    req = prepared_value["lesson_selection_receipt"]["request"]
    return {
        "schema_version": 2,
        "ts": ts,
        **{field: req[field] for field in (
            "deployment_namespace", "owner_namespace", "project_namespace",
            "policy_namespace", "task_family", "provider", "model", "harness",
            "profile", "reasoning", "harness_release", "agent_mode",
            "brief_version", "understanding_policy", "toolchain_epoch",
        )},
        "context_digest": attempt["invocation_plan"]["context_digest"],
        "skill_digest": attempt["invocation_plan"]["skill_digest"],
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept" if attempt["status"] != "rejected" else "stop",
            "rebrief_count": 0,
            "mismatch_categories": [] if attempt["status"] != "rejected" else ["evidence"],
            "repair_kind": "none" if attempt["status"] != "rejected" else "stopped",
            "initial_receipt_digest": "c" * 64,
            "final_receipt_digest": "c" * 64,
            "packet_digest": prepared_value["resolved_packet_digest"],
            "task_role": req["task_role"],
            "logical_parent_packet_id": prepared_value["resolved_packet"]["packet_id"],
            "runtime_host_route_id": req["runtime_host_route_id"],
        },
        "outcome": attempt["status"],
        "gate_covered": attempt["status"] != "rejected",
        **({"gate_name": "fixture gate"} if attempt["status"] != "rejected" else {}),
        "critic_covered": False,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
        "attempt_receipt_digest": brief.digest(attempt),
        "prepared_delegation_digest": prepared_value["prepared_delegation_digest"],
        "lesson_selection_digest": prepared_value[
            "lesson_selection_receipt"]["selection_digest"],
    }


class DelegationLearningFlow(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(
            prefix="orch-learning-flow-", dir=SCRIPT_DIR)
        self.base = Path(self.temporary.name)

    def tearDown(self):
        self.temporary.cleanup()

    def test_prepare_empty_and_nonempty_selection(self):
        empty_root = self.base / "empty"
        seed(empty_root, activate=False)
        empty = prepared(empty_root)
        self.assertEqual(empty["lesson_selection_receipt"]["candidate_lessons"], [])
        self.assertEqual(empty["resolved_packet"]["candidate_lessons"], [])

        selected_root = self.base / "selected"
        seed(selected_root)
        selected = prepared(selected_root)
        receipt = selected["lesson_selection_receipt"]
        self.assertEqual(receipt["candidate_lessons"], [lesson()])
        self.assertEqual(selected["resolved_packet"]["candidate_lessons"], [lesson()])
        self.assertEqual(receipt["request_digest"], ledger.digest_json(receipt["request"]))

    def test_four_lessons_return_preparation_blocked_without_brief_or_attempt(self):
        root = self.base / "blocked-prepare"
        seed_applicable_lessons(root, 4)

        result = prepared(root)

        self.assertEqual(result["status"], "blocked")
        self.assertEqual(result["reason"], "lesson_capacity_conflict")
        self.assertEqual(
            result["lesson_selection_receipt"]["blocking"]["applicable_count"],
            4,
        )
        self.assertNotIn("compiled_brief", result)
        self.assertNotIn("attempt_receipt", result)
        self.assertEqual(cycle.validate_preparation_blocked(result), result)
        with self.assertRaises(cycle.CycleError):
            cycle.validate_prepared(result)

    def test_blocked_prepare_cli_prints_receipt_and_returns_three(self):
        root = self.base / "blocked-prepare-cli"
        seed_applicable_lessons(root, 4)
        inputs = {
            "packet": packet(),
            "selection-request": request(),
            "manifest": MANIFEST,
            "signals": {},
        }
        paths = {}
        for name, value in inputs.items():
            path = self.base / f"{name}.json"
            path.write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
            paths[name] = path

        cli = subprocess.run(
            [
                sys.executable, str(SCRIPT_DIR / "delegation_cycle.py"),
                "prepare", "--packet", str(paths["packet"]),
                "--selection-request", str(paths["selection-request"]),
                "--manifest", str(paths["manifest"]), "--route", ROUTE,
                "--skill", "ponytail", "--skill", "orch-worker",
                "--signals", str(paths["signals"]),
                "--skills-root", str(staged_skills(root)),
                "--accepted-understanding-receipt-digest", "c" * 64,
                "--state-root", str(root), "--now", NOW,
            ],
            text=True, capture_output=True, check=False,
        )

        self.assertEqual(cli.returncode, 3)
        self.assertEqual(cli.stderr, "")
        result = json.loads(cli.stdout)
        self.assertEqual(result["status"], "blocked")
        self.assertNotIn("compiled_brief", result)

    def test_prepare_binds_staged_skill_content_not_only_names(self):
        root = self.base / "skill-content"
        seed(root, activate=False)
        first = prepared(root, packet_id="skill-packet-1")
        skill_file = staged_skills(root) / "orch-worker" / "SKILL.md"
        skill_file.write_text(
            "# orch-worker\n\nchanged fixture contract\n", encoding="utf-8")
        second = prepared(
            root, packet_id="skill-packet-2", now="2026-08-23T12:01:00Z")
        self.assertNotEqual(
            first["compiled_brief"]["skill_digest"],
            second["compiled_brief"]["skill_digest"],
        )

    def test_prepare_requires_exact_runtime_host_route_id(self):
        root = self.base / "route-binding"
        seed(root, activate=False)
        unbound = request()
        unbound.pop("runtime_host_route_id")
        with self.assertRaisesRegex(cycle.CycleError, "runtime_host_route_id"):
            cycle.prepare(
                packet(), unbound, MANIFEST, ROUTE,
                ["ponytail", "orch-worker"], {},
                skills_root=staged_skills(root), state_root=root, now=NOW)

    def test_cross_project_prepare_never_copies_foreign_lesson(self):
        root = self.base / "cross-project"
        seed(root, project="project-a")
        result = prepared(root, project="project-b")
        self.assertEqual(result["resolved_packet"]["candidate_lessons"], [])
        self.assertIn(
            {"lesson_id": "selection-binding-v1", "reason": "scope_mismatch"},
            result["lesson_selection_receipt"]["excluded"],
        )

    def test_prepared_mutations_fail_closed(self):
        root = self.base / "mutations"
        seed(root)
        original = prepared(root)
        mutations = []
        changed_packet = copy.deepcopy(original)
        changed_packet["resolved_packet"]["outcome"] = "tampered"
        mutations.append(changed_packet)
        changed_lesson = copy.deepcopy(original)
        changed_lesson["resolved_packet"]["candidate_lessons"][0]["cause"] += " changed"
        mutations.append(changed_lesson)
        changed_selection = copy.deepcopy(original)
        changed_selection["lesson_selection_receipt"]["excluded"].append({
            "lesson_id": "other", "reason": "cap"})
        mutations.append(changed_selection)
        changed_applied_list = copy.deepcopy(original)
        changed_applied_list["lesson_selection_receipt"]["selected"][0][
            "lesson_id"] = "substituted-lesson"
        mutations.append(changed_applied_list)
        changed_request_route = copy.deepcopy(original)
        changed_receipt = changed_request_route["lesson_selection_receipt"]
        changed_receipt["request"]["model"] = "foreign-model"
        changed_receipt["request_digest"] = ledger.digest_json(
            changed_receipt["request"])
        changed_receipt["selection_digest"] = ledger.digest_json({
            key: value for key, value in changed_receipt.items()
            if key != "selection_digest"
        })
        changed_request_route["prepared_delegation_digest"] = brief.digest({
            key: value for key, value in changed_request_route.items()
            if key != "prepared_delegation_digest"
        })
        mutations.append(changed_request_route)
        changed_route = copy.deepcopy(original)
        changed_route["route_identity"]["model"] = "foreign-model"
        mutations.append(changed_route)
        changed_brief = copy.deepcopy(original)
        changed_brief["compiled_brief"]["markdown"] += "tampered"
        mutations.append(changed_brief)
        for changed in mutations:
            with self.subTest(changed=mutations.index(changed)):
                with self.assertRaises(cycle.CycleError):
                    cycle.validate_prepared(changed)

    def test_malformed_compiled_invocation_plan_is_typed_cycle_error(self):
        root = self.base / "compiled-plan-shape"
        seed(root, activate=False)
        original = prepared(root)
        for hostile_plan in (None, {}, {"model": "deepseek-v4-pro"}):
            changed = copy.deepcopy(original)
            changed["compiled_brief"]["invocation_plan"] = hostile_plan
            changed["compiled_brief_digest"] = brief.digest(
                changed["compiled_brief"])
            changed["prepared_delegation_digest"] = brief.digest({
                key: value for key, value in changed.items()
                if key != "prepared_delegation_digest"
            })
            with self.subTest(hostile_plan=hostile_plan):
                with self.assertRaises(cycle.CycleError):
                    cycle.validate_prepared(changed)

    def test_settle_accepted_and_zero_delivery_are_idempotent(self):
        root = self.base / "settle"
        seed(root)
        accepted_prepared = prepared(root)
        accepted_attempt = attempt_for(accepted_prepared)
        accepted_event = settlement_event(accepted_prepared, accepted_attempt)
        first = cycle.settle(
            accepted_prepared, accepted_attempt, accepted_event, state_root=root)
        second = cycle.settle(
            accepted_prepared, accepted_attempt, accepted_event, state_root=root)
        self.assertFalse(first["idempotent"])
        self.assertTrue(second["idempotent"])
        self.assertEqual(first["record_digest"], second["record_digest"])
        self.assertEqual(first["lesson_application"], {
            "selection_digest": accepted_prepared[
                "lesson_selection_receipt"]["selection_digest"],
            "selected": [{
                "lesson_id": "selection-binding-v1",
                "version": "v1",
            }],
        })
        recorded = ledger._ledger_records(
            (root / ledger.LEDGER_NAME).read_bytes())[first["record_digest"]]
        self.assertEqual(recorded["lesson_application"], first["lesson_application"])

        rejected_prepared = prepared(
            root, packet_id="flow-packet-2", now="2026-08-23T12:01:00Z")
        rejected_attempt = attempt_for(
            rejected_prepared, status="rejected", missing_skills=True)
        rejected_event = settlement_event(
            rejected_prepared, rejected_attempt, ts="2026-08-23T13:01:00Z")
        rejected = cycle.settle(
            rejected_prepared, rejected_attempt, rejected_event, state_root=root)
        replay = cycle.settle(
            rejected_prepared, rejected_attempt, rejected_event, state_root=root)
        self.assertFalse(rejected["idempotent"])
        self.assertTrue(replay["idempotent"])

    def test_attempt_and_event_mutations_fail_without_append(self):
        root = self.base / "settle-mutations"
        seed(root)
        prepared_value = prepared(root)
        attempt = attempt_for(prepared_value)
        event = settlement_event(prepared_value, attempt)
        before = len((root / ledger.LEDGER_NAME).read_text(encoding="utf-8").splitlines())

        changed_attempt = copy.deepcopy(attempt)
        changed_attempt["invocation_plan"]["lesson_selection_digest"] = "d" * 64
        with self.assertRaises(cycle.CycleError):
            cycle.settle(prepared_value, changed_attempt, event, state_root=root)
        changed_event = copy.deepcopy(event)
        changed_event["prepared_delegation_digest"] = "e" * 64
        with self.assertRaises(cycle.CycleError):
            cycle.settle(prepared_value, attempt, changed_event, state_root=root)
        claimed_application = copy.deepcopy(event)
        claimed_application["lesson_application"] = {
            "selection_digest": prepared_value[
                "lesson_selection_receipt"]["selection_digest"],
            "selected": [{"lesson_id": "foreign-lesson", "version": "v1"}],
        }
        with self.assertRaisesRegex(cycle.CycleError, "derived by delegation settle"):
            cycle.settle(
                prepared_value, attempt, claimed_application, state_root=root)
        changed_understanding = copy.deepcopy(attempt)
        changed_understanding["invocation_plan"][
            "understanding_receipt_digest"] = "d" * 64
        with self.assertRaisesRegex(cycle.CycleError, "PreparedDelegation"):
            cycle.settle(
                prepared_value, changed_understanding, event, state_root=root)
        changed_event_understanding = copy.deepcopy(event)
        changed_event_understanding["understanding"][
            "final_receipt_digest"] = "d" * 64
        with self.assertRaisesRegex(cycle.CycleError, "UnderstandingReceipt"):
            cycle.settle(
                prepared_value, attempt, changed_event_understanding,
                state_root=root)
        after = len((root / ledger.LEDGER_NAME).read_text(encoding="utf-8").splitlines())
        self.assertEqual(before, after)

    def test_missing_or_corrupt_ledger_blocks_prepare(self):
        with self.assertRaises(cycle.CycleError):
            prepared(self.base / "missing")
        corrupt = self.base / "corrupt"
        corrupt.mkdir()
        (corrupt / ledger.LEDGER_NAME).write_text("{broken\n", encoding="utf-8")
        with self.assertRaises(cycle.CycleError):
            prepared(corrupt)

    def test_wrapper_has_no_activation_surface(self):
        result = subprocess.run(
            [sys.executable, str(SCRIPT_DIR / "delegation_cycle.py"), "activate"],
            text=True, capture_output=True, check=False)
        self.assertEqual(result.returncode, 2)
        self.assertIn("invalid choice", result.stderr)

    def test_direct_legacy_attempt_receipt_stays_compatible(self):
        root = self.base / "legacy-attempt"
        seed(root)
        prepared_value = prepared(root)
        attempt = attempt_for(prepared_value)
        attempt["invocation_plan"].pop("lesson_selection_digest")
        self.assertTrue(brief.validate_attempt(
            attempt, prepared_value["resolved_packet"])["valid"])
        with self.assertRaisesRegex(ValueError, "does not bind"):
            brief.validate_attempt(
                attempt,
                prepared_value["resolved_packet"],
                prepared_value["lesson_selection_receipt"]["selection_digest"],
            )

    def test_v1_selection_receipt_and_prepared_delegation_still_settle(self):
        root = self.base / "legacy-prepared"
        seed(root)
        legacy = copy.deepcopy(prepared(root))
        receipt = legacy["lesson_selection_receipt"]
        receipt["schema_version"] = 1
        for field in ("status", "applicable", "blocking"):
            receipt.pop(field)
        receipt["selection_digest"] = ledger.digest_json({
            key: value for key, value in receipt.items()
            if key != "selection_digest"
        })
        legacy["prepared_delegation_digest"] = brief.digest({
            key: value for key, value in legacy.items()
            if key != "prepared_delegation_digest"
        })
        cycle.validate_prepared(legacy)
        attempt = attempt_for(legacy)
        event = settlement_event(legacy, attempt)

        result = cycle.settle(legacy, attempt, event, state_root=root)

        self.assertTrue(result["settled"])
        self.assertEqual(result["lesson_application"]["selected"], [{
            "lesson_id": "selection-binding-v1",
            "version": "v1",
        }])


if __name__ == "__main__":
    unittest.main(verbosity=2)

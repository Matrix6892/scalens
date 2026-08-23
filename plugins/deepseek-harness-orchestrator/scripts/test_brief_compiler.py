#!/usr/bin/env python3
"""Deterministic self-check for adaptive briefing contracts."""

import contextlib
import copy
import io
import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brief_compiler as brief


MANIFEST = json.loads(brief.DEFAULT_MANIFEST.read_text())
PACKET = {
    "schema_version": 1,
    "packet_id": "pilot-1",
    "task_family": "website-reversible-ui",
    "outcome": "Improve one observable visitor interaction",
    "deliverables": ["one reversible patch", "verification evidence"],
    "non_goals": ["medical claims", "form data behavior", "deploy"],
    "constraints": ["disposable worktree only"],
    "acceptance_oracles": ["node check.mjs", "responsive screenshots"],
    "context_plan": {
        "must_know": ["design contract"],
        "may_discover": ["current HTML/CSS"],
        "excluded": ["credentials"],
        "relevant_failures": ["do not infer publishable approval"],
    },
    "authority": {
        "acceptance_owner": "GPT-5.6 Sol",
        "worker_may_decide": ["implementation details inside the accepted patch"],
    },
    "stop_conditions": ["new product decision", "medical meaning changes"],
    "candidate_lessons": [],
}
SKILLS = ["ponytail", "orch-worker"]
SIGNALS = {"medical_or_business": True}
checks = []


def check(name, condition):
    checks.append((name, bool(condition)))


def rejects(action):
    try:
        action()
    except ValueError:
        return True
    return False


def error_of(action):
    try:
        action()
    except ValueError as exc:
        return exc
    return None


first = brief.compile_brief(PACKET, MANIFEST, "dsh-pro-native", SKILLS, SIGNALS)
second = brief.compile_brief(copy.deepcopy(PACKET), MANIFEST, "dsh-pro-native", SKILLS, SIGNALS)
check("compile is deterministic", first == second)
check("stable cache prefix has a digest", len(first["stable_prefix_digest"]) == 64)
check("task data follows stable cache prefix", first["markdown"].index("Stable cache prefix") < first["markdown"].index("Task-specific tail"))
check("dynamic packet id is absent from stable prefix", PACKET["packet_id"] not in first["stable_prefix"])
check("mode/model live in invocation plan", first["invocation_plan"]["model"] == "deepseek-v4-pro" and first["invocation_plan"]["agent_mode"] == "dsh-headless-native")
check("medical/business signal requires understanding", first["understanding_policy"]["policy"] == "required")

changed = copy.deepcopy(PACKET)
changed["packet_id"] = "pilot-2"
changed["outcome"] = "Another task"
changed_brief = brief.compile_brief(changed, MANIFEST, "dsh-pro-native", SKILLS, SIGNALS)
check("task change preserves cache prefix", changed_brief["stable_prefix_digest"] == first["stable_prefix_digest"])

code_brief = brief.compile_brief(PACKET, MANIFEST, "dsh-pro-code", SKILLS, {})
check("mode change changes cache prefix", code_brief["stable_prefix_digest"] != first["stable_prefix_digest"])

provider_packet = copy.deepcopy(PACKET)
provider_packet["provider"] = "deepseek-official"
check("common packet rejects provider fields", rejects(lambda: brief.validate_packet(provider_packet)))

four_lessons = copy.deepcopy(PACKET)
four_lessons["candidate_lessons"] = [{
    "version": "v1", "cause": "c", "falsifier": "f", "holdout": "h",
    "expiry": "e", "rollback": "r",
}] * 4
check("more than three lessons rejected", rejects(lambda: brief.validate_packet(four_lessons)))
check("missing required skill rejected", rejects(lambda: brief.compile_brief(PACKET, MANIFEST, "dsh-pro-native", ["ponytail"], SIGNALS)))
check("unknown route rejected", rejects(lambda: brief.load_route(MANIFEST, "unknown")))
check("unproven minimal mode is not selectable", rejects(lambda: brief.load_route({**MANIFEST, "routes": {"x": {"harnessId": "dsh-rc7-headless", "agentModeId": "dsh-web-minimal", "modelTargetId": "deepseek-pro-max", "capabilityProfileId": "cell-worker"}}}, "x")))

check("mechanical task skips gate", brief.understanding_policy({"mechanical_change": True})["policy"] == "skip")
check("material trigger overrides skip", brief.understanding_policy({"mechanical_change": True, "external_effect": True})["policy"] == "required")
check("unknown signal rejected", rejects(lambda: brief.understanding_policy({"magic": True})))

aligned = {
    "status": "aligned",
    "restated_outcome": "Visitors get one improved interaction; Sol will use the patch and evidence for acceptance",
    "deliverables": ["one reversible patch", "verification evidence"],
    "non_goals": ["medical claims", "form data behavior", "deploy"],
    "constraints": ["disposable worktree only"],
    "assumptions": [],
    "conflicts": [],
    "verification_plan": [
        "deliverables[0] -> acceptance_oracles[0]: exit status is 0 and the patch remains reversible",
        "deliverables[0] -> acceptance_oracles[1]: screenshots show the interaction at frozen viewports",
        "deliverables[1] -> acceptance_oracles[0]: output records a successful exit status",
    ],
    "first_action": "inspect the design contract",
}
missing_mapping = copy.deepcopy(aligned)
missing_mapping["verification_plan"] = ["run check"]
check("aligned receipt without deliverable-to-oracle mapping is rejected",
      rejects(lambda: brief.validate_understanding(missing_mapping, PACKET)))
aligned_result = brief.validate_understanding(aligned, PACKET)
check("aligned receipt permits execution", aligned_result["execute"] and not aligned_result["stop_branch"])
check("receipt has deterministic digest", aligned_result["receipt_digest"] == brief.validate_understanding(copy.deepcopy(aligned), PACKET)["receipt_digest"])

conflict = copy.deepcopy(aligned)
conflict["status"] = "conflict"
conflict["conflicts"] = ["medical meaning is ambiguous"]
check("first conflict blocks execution but allows rebrief", not brief.validate_understanding(conflict, PACKET, 0)["execute"] and not brief.validate_understanding(conflict, PACKET, 0)["stop_branch"])
check("second conflict stops branch", brief.validate_understanding(conflict, PACKET, 1)["stop_branch"])

bad_aligned = copy.deepcopy(aligned)
bad_aligned["conflicts"] = ["hidden mismatch"]
check("aligned receipt cannot hide conflict", rejects(lambda: brief.validate_understanding(bad_aligned, PACKET)))

scored = copy.deepcopy(aligned)
scored["score"] = 0.99
check("numeric understanding score rejected", rejects(lambda: brief.validate_understanding(scored, PACKET)))

attempt = {
    "schema_version": 1,
    "packet_id": "pilot-1",
    "status": "accepted_after_rework",
    "invocation_plan": {
        "route_id": "dsh-pro-native",
        "harness": "deepseek-harness",
        "harness_release": "dsh-v0.1.0-rc.7",
        "model": "deepseek-v4-pro",
        "reasoning": "max",
        "agent_mode": "dsh-headless-native",
        "brief_version": brief.BRIEF_VERSION,
        "context_digest": "a" * 64,
        "skill_digest": "b" * 64,
        "understanding_policy": "required",
        "understanding_receipt_digest": "c" * 64,
    },
    "actors": [{
        "actor_id": "coordinator",
        "session_id": "session-1",
        "role": "coordinator",
        "model": "deepseek-v4-pro",
        "agent_mode": "dsh-headless-native",
        "required_skills": ["ponytail", "orch-worker"],
        "skills_invoked": ["ponytail", "orch-worker"],
        "skill_evidence": "durable_session_log",
    }, {
        "actor_id": "critic",
        "session_id": "session-2",
        "role": "independent-critic",
        "model": "deepseek-v4-flash",
        "agent_mode": "dsh-headless-native",
        "required_skills": ["ponytail", "orch-worker", "code-review"],
        "skills_invoked": ["ponytail", "orch-worker", "code-review"],
        "skill_evidence": "durable_session_log",
    }],
    "checks": [{"name": "node check.mjs", "status": "pass", "evidence": "exit 0"}],
    "usage": {"input_tokens": 10, "output_tokens": 5, "cache_read_tokens": 100, "wall_s": 2.5},
    "result": "one reversible CSS line accepted by Sol",
}
check("attempt receipt binds durable per-actor skill evidence", brief.validate_attempt(attempt)["valid"])

missing_child_skill = copy.deepcopy(attempt)
missing_child_skill["actors"][1]["skills_invoked"] = ["ponytail", "orch-worker"]
check("attempt rejects a dropped child skill", rejects(lambda: brief.validate_attempt(missing_child_skill)))

self_reported_skill = copy.deepcopy(attempt)
self_reported_skill["actors"][1]["skill_evidence"] = "worker_claim"
check("attempt rejects self-reported skill evidence", rejects(lambda: brief.validate_attempt(self_reported_skill)))

failed_check = copy.deepcopy(attempt)
failed_check["checks"][0]["status"] = "fail"
check("accepted attempt rejects a failed gate", rejects(lambda: brief.validate_attempt(failed_check)))

invented_understanding = copy.deepcopy(attempt)
invented_understanding["invocation_plan"]["understanding_policy"] = "skip"
check("skipped understanding rejects an invented digest", rejects(lambda: brief.validate_attempt(invented_understanding)))


def run_cli(argv):
    stdout = io.StringIO()
    stderr = io.StringIO()
    try:
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            code = brief.main(argv)
    except SystemExit as exc:
        return exc.code, stdout.getvalue(), stderr.getvalue()
    return code, stdout.getvalue(), stderr.getvalue()


legacy_result = {"valid": True, "receipt_digest": brief.digest(attempt)}
check("attempt validates against its own matching packet",
      brief.validate_attempt(attempt, PACKET) == legacy_result)

foreign_attempt = copy.deepcopy(attempt)
foreign_attempt["packet_id"] = "pilot-2"
check("attempt rejects a foreign packet_id",
      rejects(lambda: brief.validate_attempt(foreign_attempt, PACKET)))

mismatched_id_packet = {"schema_version": 99, "packet_id": PACKET["packet_id"]}
check("attempt rejects a structurally invalid packet even with matching id",
      rejects(lambda: brief.validate_attempt(attempt, mismatched_id_packet)))

with tempfile.TemporaryDirectory() as cli_tmp:
    cli_dir = Path(cli_tmp)
    receipt_path = cli_dir / "receipt.json"
    foreign_receipt_path = cli_dir / "foreign-receipt.json"
    packet_path = cli_dir / "packet.json"
    receipt_path.write_text(json.dumps(attempt), encoding="utf-8")
    foreign_receipt_path.write_text(json.dumps(foreign_attempt), encoding="utf-8")
    packet_path.write_text(json.dumps(PACKET), encoding="utf-8")

    cli_code, cli_out, cli_err = run_cli([
        "validate-attempt", str(receipt_path), "--packet", str(packet_path)])
    check("--packet CLI routes a matching packet to acceptance",
          cli_code == 0 and json.loads(cli_out) == legacy_result and cli_err == "")

    cli_code, cli_out, cli_err = run_cli([
        "validate-attempt", str(foreign_receipt_path), "--packet", str(packet_path)])
    check("--packet CLI fails a mismatched packet_id without stdout payload",
          cli_code == 1 and cli_out == "" and "does not match" in cli_err)

    bare_code, bare_out, bare_err = run_cli(["validate-attempt", str(receipt_path)])
    check("bare validate-attempt keeps the legacy result and digest",
          bare_code == 0 and json.loads(bare_out) == legacy_result and bare_err == "")

skeleton = brief.understanding_skeleton(PACKET)
check("skeleton has the exact UNDERSTANDING_FIELDS shape",
      skeleton == {
          "status": "", "restated_outcome": "",
          "deliverables": [], "non_goals": [], "constraints": [],
          "assumptions": [], "conflicts": [],
          "verification_plan": [], "first_action": "",
      } and list(skeleton) == list(brief.UNDERSTANDING_FIELDS))
check("skeleton is deterministic",
      skeleton == brief.understanding_skeleton(copy.deepcopy(PACKET)))

filled = copy.deepcopy(skeleton)
filled.update({
    "status": "aligned",
    "restated_outcome": "Visitors get one improved interaction; Sol will use the patch and evidence for acceptance",
    "assumptions": [],
    "conflicts": [],
    "verification_plan": [
        "deliverables[0] -> acceptance_oracles[0]: exit status is 0 and the patch remains reversible",
        "deliverables[0] -> acceptance_oracles[1]: screenshots show the interaction at frozen viewports",
        "deliverables[1] -> acceptance_oracles[0]: output records a successful exit status",
    ],
    "first_action": "inspect the design contract",
})
check("a filled skeleton validates without shape changes",
      brief.validate_understanding(filled, PACKET)["execute"])

with tempfile.TemporaryDirectory() as tmp_name:
    base = Path(tmp_name)
    root = base / "skills-root"
    root.mkdir()
    for skill in SKILLS:
        (root / skill).mkdir()
        (root / skill / "SKILL.md").write_text("skill", encoding="utf-8")

    check("valid skills root passes preflight",
          brief.preflight_skills(SKILLS, root)["skills"] == SKILLS)

    rooted = brief.compile_brief(
        PACKET, MANIFEST, "dsh-pro-native", SKILLS, SIGNALS, skills_root=root)
    check("explicit skills root leaves compiled brief unchanged", rooted == first)

    hollow = root / "hollow"
    hollow.mkdir()
    err = error_of(lambda: brief.preflight_skills(["hollow"], root))
    check("skill without a SKILL.md file is rejected as non-file",
          isinstance(err, brief.SkillPreflightError))

    err = error_of(lambda: brief.preflight_skills(["ghost"], root))
    check("missing required skill is rejected before invocation",
          isinstance(err, brief.SkillPreflightError) and "ghost" in str(err))

    outside = base / "outside-target"
    outside.mkdir()
    (outside / "SKILL.md").write_text("skill", encoding="utf-8")
    os.symlink(outside.resolve(), root / "linked")
    err = error_of(lambda: brief.preflight_skills(["linked"], root))
    check("symlink escape is rejected", isinstance(err, brief.SkillPreflightError))
    err = error_of(lambda: brief.preflight_skills(SKILLS + ["linked"], root))
    check("compile rejects a symlink-escaped route skill",
          isinstance(err, brief.SkillPreflightError))

    err = error_of(lambda: brief.compile_brief(
        PACKET, MANIFEST, "dsh-pro-native", SKILLS, SIGNALS,
        skills_root=str(root / "nowhere")))
    check("unresolvable required skills block compilation before invocation output",
          isinstance(err, brief.SkillPreflightError))

    err = error_of(lambda: brief.compile_brief(
        PACKET, MANIFEST, "dsh-pro-code", SKILLS, {},
        skills_root=str(root / "nowhere")))
    check("preflight precedes model spend even when the gate skips",
          isinstance(err, brief.SkillPreflightError))

for name, ok in checks:
    print(("PASS: " if ok else "FAIL: ") + name)
if any(not ok for _, ok in checks):
    print("ORCH-BRIEF SELFCHECK: FAILED", file=sys.stderr)
    sys.exit(1)
print("ORCH-BRIEF SELFCHECK: OK (%d checks)" % len(checks))

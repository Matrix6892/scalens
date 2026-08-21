#!/usr/bin/env python3
"""Host contract tests for the P00 checkpoint CLI."""

import hashlib
import importlib.util
import io
import json
import os
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path
from unittest import mock


SCRIPT = Path(__file__).with_name("p00_checkpoint.py")
SPEC = importlib.util.spec_from_file_location("p00_checkpoint", SCRIPT)
CHECKPOINT_MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKPOINT_MODULE)
EPOCH_1 = "1" * 64
EPOCH_2 = "2" * 64
CHECKPOINT_KEYS = {
    "schema_version",
    "run_id",
    "state",
    "repair_count",
    "active_artifact_epoch",
    "route_manifest",
    "epoch_receipt",
    "history",
}


def canonical_json(value):
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")


class P00CheckpointTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not SCRIPT.is_file():
            raise FileNotFoundError("missing implementation: %s" % SCRIPT)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.checkpoint = self.root / "checkpoint.json"
        self.route_manifest = self.root / "route-manifest.bin"
        self.epoch_receipt = self.root / "epoch-receipt.bin"
        self.route_manifest.write_bytes(b'{"route":"dsh-pro-native"}\n')
        self.epoch_receipt.write_bytes(b"source epoch receipt\x00v1\n")

    def cli(self, *args, ok=True):
        result = subprocess.run(
            ["python3", str(SCRIPT), *map(str, args)],
            cwd=SCRIPT.parent,
            capture_output=True,
            text=True,
            timeout=10,
        )
        if ok:
            self.assertEqual(
                result.returncode,
                0,
                "command failed:\n%s\nstdout:\n%s\nstderr:\n%s"
                % (" ".join(map(str, args)), result.stdout, result.stderr),
            )
        else:
            self.assertNotEqual(
                result.returncode,
                0,
                "command unexpectedly succeeded: %s" % " ".join(map(str, args)),
            )
        return result

    def init(self, ok=True, checkpoint=None):
        return self.cli(
            "init",
            "--checkpoint",
            checkpoint or self.checkpoint,
            "--run-id",
            "p00-run-1",
            "--route-manifest",
            self.route_manifest,
            "--epoch-receipt",
            self.epoch_receipt,
            ok=ok,
        )

    def evidence(self, name, label="", content=None):
        path = self.root / ("%s%s.evidence" % ((label + "-") if label else "", name))
        path.write_bytes(
            content if content is not None else ("%s:%s\n" % (label, name)).encode()
        )
        return path

    def advance(self, state, evidence=(), epoch=None, ok=True, checkpoint=None):
        args = ["advance", "--checkpoint", checkpoint or self.checkpoint, "--to", state]
        for name, path in evidence:
            args.extend(["--evidence", "%s=%s" % (name, path)])
        if epoch is not None:
            args.extend(["--artifact-epoch", epoch])
        return self.cli(*args, ok=ok)

    def assert_rejected_preserves(self, *args):
        before = self.checkpoint.read_bytes()
        result = self.cli(*args, ok=False)
        self.assertEqual(self.checkpoint.read_bytes(), before)
        return result

    def reject_advance(self, state, evidence=(), epoch=None):
        args = ["advance", "--checkpoint", self.checkpoint, "--to", state]
        for name, path in evidence:
            args.extend(["--evidence", "%s=%s" % (name, path)])
        if epoch is not None:
            args.extend(["--artifact-epoch", epoch])
        return self.assert_rejected_preserves(*args)

    def status(self):
        result = self.cli("status", "--checkpoint", self.checkpoint)
        return json.loads(result.stdout)

    def verify(self, ok=True):
        return self.cli("verify", "--checkpoint", self.checkpoint, ok=ok)

    def assert_history_chain(self, checkpoint):
        previous = None
        for sequence, entry in enumerate(checkpoint["history"]):
            self.assertEqual(entry["sequence"], sequence)
            self.assertEqual(entry["previous_entry_digest"], previous)
            unsigned = {key: value for key, value in entry.items() if key != "entry_digest"}
            expected = hashlib.sha256(canonical_json(unsigned)).hexdigest()
            self.assertEqual(entry["entry_digest"], expected)
            previous = expected

    def bind_understanding(self):
        receipt = self.evidence("understanding_receipt", "understanding")
        # Evidence is host-bound opaque bytes; a model-authored identity claim is
        # deliberately not parsed or trusted by this checkpoint layer.
        identity = self.evidence(
            "identity_receipt", "understanding", b"not-json; model=forged\n"
        )
        self.advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", identity)],
        )
        return receipt, identity

    def bind_attempt(self, number, epoch):
        label = "attempt-%d" % number
        attempt = self.evidence("attempt_receipt", label)
        artifact = self.evidence("artifact_receipt", label)
        self.advance(
            "attempt_%d_bound" % number,
            [("attempt_receipt", attempt), ("artifact_receipt", artifact)],
            epoch,
        )
        return attempt, artifact

    def bind_gate(self, number, epoch):
        gate = self.evidence("gate_bundle", "gates-%d" % number)
        self.advance(
            "gates_%d_passed" % number, [("gate_bundle", gate)], epoch
        )
        return gate

    def reach_critic(self):
        self.init()
        self.bind_understanding()
        self.bind_attempt(1, EPOCH_1)
        self.bind_gate(1, EPOCH_1)
        critic = self.evidence("critic_receipt", "critic-1")
        self.advance(
            "critic_1_bound", [("critic_receipt", critic)], EPOCH_1
        )
        return critic

    def test_happy_path_without_repair_is_read_only_after_acceptance(self):
        self.init()
        initial = self.checkpoint.read_bytes()
        snapshot = self.status()
        self.assertEqual(self.checkpoint.read_bytes(), initial)
        self.assertEqual(set(snapshot), CHECKPOINT_KEYS)
        self.assertEqual(snapshot["schema_version"], 1)
        self.assertEqual(snapshot["run_id"], "p00-run-1")
        self.assertEqual(snapshot["state"], "snapshot_bound")
        self.assertEqual(snapshot["repair_count"], 0)
        self.assertIsNone(snapshot["active_artifact_epoch"])
        self.assertEqual(snapshot, json.loads(self.checkpoint.read_text()))
        self.assert_history_chain(snapshot)

        self.init(ok=False)
        self.assertEqual(self.checkpoint.read_bytes(), initial)
        verified = json.loads(self.verify().stdout)
        self.assertEqual(self.checkpoint.read_bytes(), initial)
        self.assertEqual(
            set(verified),
            {
                "valid",
                "state",
                "repair_count",
                "active_artifact_epoch",
                "sequence",
                "last_entry_digest",
            },
        )
        self.assertTrue(verified["valid"])

        self.bind_understanding()
        self.bind_attempt(1, EPOCH_1)
        self.bind_gate(1, EPOCH_1)
        critic = self.evidence("critic_receipt", "critic-1")
        self.advance("critic_1_bound", [("critic_receipt", critic)], EPOCH_1)
        acceptance = self.evidence("sol_acceptance", "accept-1")
        self.advance("accepted", [("sol_acceptance", acceptance)], EPOCH_1)

        accepted_bytes = self.checkpoint.read_bytes()
        accepted = self.status()
        self.assertEqual(self.checkpoint.read_bytes(), accepted_bytes)
        self.assertEqual(accepted["state"], "accepted")
        self.assertEqual(accepted["repair_count"], 0)
        self.assertEqual(accepted["active_artifact_epoch"], EPOCH_1)
        self.assertEqual(len(accepted["history"]), 6)
        self.assert_history_chain(accepted)
        self.verify()
        self.assertEqual(self.checkpoint.read_bytes(), accepted_bytes)

        later = self.evidence("sol_repair_authorization", "too-late")
        self.reject_advance(
            "repair_planned", [("sol_repair_authorization", later)]
        )

    def test_happy_path_allows_exactly_one_repair_with_a_new_epoch(self):
        self.reach_critic()
        authorization = self.evidence("sol_repair_authorization", "repair-1")
        self.advance(
            "repair_planned", [("sol_repair_authorization", authorization)]
        )
        repair_state = self.status()
        self.assertEqual(repair_state["repair_count"], 1)
        self.assertEqual(repair_state["active_artifact_epoch"], EPOCH_1)

        second = self.evidence("sol_repair_authorization", "repair-2")
        self.reject_advance(
            "repair_planned", [("sol_repair_authorization", second)]
        )

        attempt = self.evidence("attempt_receipt", "attempt-2")
        artifact = self.evidence("artifact_receipt", "attempt-2")
        attempt_evidence = [
            ("attempt_receipt", attempt),
            ("artifact_receipt", artifact),
        ]
        self.reject_advance("attempt_2_bound", attempt_evidence, EPOCH_1)
        self.advance("attempt_2_bound", attempt_evidence, EPOCH_2)

        gate = self.evidence("gate_bundle", "gates-2")
        self.reject_advance("gates_2_passed", [("gate_bundle", gate)], EPOCH_1)
        self.advance("gates_2_passed", [("gate_bundle", gate)], EPOCH_2)
        self.reject_advance(
            "repair_planned", [("sol_repair_authorization", second)]
        )

        acceptance = self.evidence("sol_acceptance", "accept-2")
        self.reject_advance("accepted", [("sol_acceptance", acceptance)], EPOCH_1)
        self.advance("accepted", [("sol_acceptance", acceptance)], EPOCH_2)
        snapshot = self.status()
        self.assertEqual(snapshot["state"], "accepted")
        self.assertEqual(snapshot["repair_count"], 1)
        self.assertEqual(snapshot["active_artifact_epoch"], EPOCH_2)
        self.assertEqual(len(snapshot["history"]), 9)
        self.assert_history_chain(snapshot)
        self.verify()

    def test_unknown_out_of_order_and_extra_evidence_fail_closed(self):
        self.init()
        receipt = self.evidence("understanding_receipt", "understanding")
        identity = self.evidence("identity_receipt", "understanding")
        extra = self.evidence("critic_receipt", "unexpected")

        self.reject_advance("unknown_state")
        self.reject_advance("snapshot_bound")
        self.reject_advance("attempt_1_bound")
        self.reject_advance("accepted")
        self.reject_advance(
            "understanding_bound",
            [
                ("understanding_receipt", receipt),
                ("identity_receipt", identity),
                ("critic_receipt", extra),
            ],
        )
        self.advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", identity)],
        )
        self.reject_advance("critic_1_bound", [("critic_receipt", extra)], EPOCH_1)

    def test_missing_duplicate_symlinked_evidence_and_bad_epoch_fail_closed(self):
        self.init()
        receipt = self.evidence("understanding_receipt", "understanding")
        identity = self.evidence("identity_receipt", "understanding")
        missing = self.root / "missing-identity.evidence"

        self.reject_advance(
            "understanding_bound", [("understanding_receipt", receipt)]
        )
        self.reject_advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", missing)],
        )
        self.reject_advance(
            "understanding_bound",
            [
                ("understanding_receipt", receipt),
                ("identity_receipt", identity),
                ("identity_receipt", identity),
            ],
        )
        identity_link = self.root / "identity-link"
        identity_link.symlink_to(identity)
        self.reject_advance(
            "understanding_bound",
            [
                ("understanding_receipt", receipt),
                ("identity_receipt", identity_link),
            ],
        )
        self.advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", identity)],
        )

        attempt = self.evidence("attempt_receipt", "attempt-1")
        artifact = self.evidence("artifact_receipt", "attempt-1")
        attempt_evidence = [
            ("attempt_receipt", attempt),
            ("artifact_receipt", artifact),
        ]
        self.reject_advance("attempt_1_bound", attempt_evidence)
        self.reject_advance("attempt_1_bound", attempt_evidence, "a" * 63)
        self.reject_advance(
            "attempt_1_bound", [("attempt_receipt", attempt)], EPOCH_1
        )
        self.advance("attempt_1_bound", attempt_evidence, EPOCH_1)

        gate = self.evidence("gate_bundle", "gates-1")
        self.reject_advance("gates_1_passed", [("gate_bundle", gate)], EPOCH_2)
        self.advance("gates_1_passed", [("gate_bundle", gate)], EPOCH_1)
        critic = self.evidence("critic_receipt", "critic-1")
        self.reject_advance("critic_1_bound", [("critic_receipt", critic)], EPOCH_2)
        self.advance("critic_1_bound", [("critic_receipt", critic)], EPOCH_1)
        acceptance = self.evidence("sol_acceptance", "accept-1")
        self.reject_advance("accepted", [("sol_acceptance", acceptance)], EPOCH_2)

    def test_changed_or_deleted_bound_inputs_fail_verification_without_rewrite(self):
        self.init()
        understanding, identity = self.bind_understanding()

        for path, replacement in (
            (understanding, b"tampered understanding\n"),
            (self.route_manifest, b"changed route\n"),
            (self.epoch_receipt, b"changed epoch receipt\n"),
        ):
            with self.subTest(path=path.name, change="tamper"):
                original = path.read_bytes()
                path.write_bytes(replacement)
                checkpoint_before = self.checkpoint.read_bytes()
                self.verify(ok=False)
                self.assertEqual(self.checkpoint.read_bytes(), checkpoint_before)
                path.write_bytes(original)
                self.verify()

        original_identity = identity.read_bytes()
        identity.unlink()
        checkpoint_before = self.checkpoint.read_bytes()
        self.verify(ok=False)
        self.assertEqual(self.checkpoint.read_bytes(), checkpoint_before)
        identity.write_bytes(original_identity)
        self.verify()

    def test_tampered_or_reordered_history_fails_without_rewrite(self):
        self.init()
        self.bind_understanding()
        pristine = json.loads(self.checkpoint.read_text())

        tampered = json.loads(json.dumps(pristine))
        tampered["history"][-1]["state"] = "accepted"
        self.checkpoint.write_bytes(canonical_json(tampered) + b"\n")
        tampered_bytes = self.checkpoint.read_bytes()
        self.verify(ok=False)
        self.assertEqual(self.checkpoint.read_bytes(), tampered_bytes)

        reordered = json.loads(json.dumps(pristine))
        reordered["history"][0], reordered["history"][1] = (
            reordered["history"][1],
            reordered["history"][0],
        )
        self.checkpoint.write_bytes(canonical_json(reordered) + b"\n")
        reordered_bytes = self.checkpoint.read_bytes()
        self.verify(ok=False)
        self.assertEqual(self.checkpoint.read_bytes(), reordered_bytes)

    def test_checkpoint_symlinks_are_rejected_by_every_command(self):
        self.init()
        real_checkpoint = self.root / "real-checkpoint.json"
        self.checkpoint.replace(real_checkpoint)
        self.checkpoint.symlink_to(real_checkpoint)
        expected = real_checkpoint.read_bytes()
        receipt = self.evidence("understanding_receipt", "understanding")
        identity = self.evidence("identity_receipt", "understanding")

        commands = [
            ("status", "--checkpoint", self.checkpoint),
            ("verify", "--checkpoint", self.checkpoint),
            (
                "advance",
                "--checkpoint",
                self.checkpoint,
                "--to",
                "understanding_bound",
                "--evidence",
                "understanding_receipt=%s" % receipt,
                "--evidence",
                "identity_receipt=%s" % identity,
            ),
            (
                "init",
                "--checkpoint",
                self.checkpoint,
                "--run-id",
                "p00-run-1",
                "--route-manifest",
                self.route_manifest,
                "--epoch-receipt",
                self.epoch_receipt,
            ),
        ]
        for command in commands:
            with self.subTest(command=command[0]):
                self.cli(*command, ok=False)
                self.assertEqual(real_checkpoint.read_bytes(), expected)

    def test_duplicate_or_reused_evidence_paths_fail_closed(self):
        duplicate_checkpoint = self.root / "duplicate-init.json"
        self.cli(
            "init",
            "--checkpoint",
            duplicate_checkpoint,
            "--run-id",
            "p00-run-duplicate",
            "--route-manifest",
            self.route_manifest,
            "--epoch-receipt",
            self.route_manifest,
            ok=False,
        )
        self.assertFalse(duplicate_checkpoint.exists())

        self.init()
        receipt = self.evidence("understanding_receipt", "understanding")
        self.reject_advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", receipt)],
        )
        self.bind_understanding()
        attempt, artifact = self.bind_attempt(1, EPOCH_1)
        self.bind_gate(1, EPOCH_1)
        critic = self.evidence("critic_receipt", "critic-1")
        self.advance("critic_1_bound", [("critic_receipt", critic)], EPOCH_1)
        authorization = self.evidence("sol_repair_authorization", "repair-1")
        self.advance(
            "repair_planned", [("sol_repair_authorization", authorization)]
        )
        self.reject_advance(
            "attempt_2_bound",
            [("attempt_receipt", attempt), ("artifact_receipt", artifact)],
            EPOCH_2,
        )

    def test_checkpoint_hardlink_aliases_are_rejected(self):
        self.init()
        expected = self.checkpoint.read_bytes()
        alias = self.root / "checkpoint-alias.json"
        os.link(self.checkpoint, alias)
        receipt = self.evidence("understanding_receipt", "understanding")
        identity = self.evidence("identity_receipt", "understanding")

        self.cli("status", "--checkpoint", self.checkpoint, ok=False)
        self.cli("verify", "--checkpoint", alias, ok=False)
        self.advance(
            "understanding_bound",
            [("understanding_receipt", receipt), ("identity_receipt", identity)],
            ok=False,
        )
        self.assertEqual(self.checkpoint.read_bytes(), expected)
        self.assertEqual(alias.read_bytes(), expected)
        alias.unlink()
        self.verify()

    def test_post_rename_directory_fsync_failure_is_committed_not_rejected(self):
        target = self.root / "atomic-target.json"
        target.write_bytes(b"old bytes\n")
        document = {"committed": True}
        real_fsync = CHECKPOINT_MODULE.os.fsync
        calls = []

        def fail_second_fsync(descriptor):
            calls.append(descriptor)
            if len(calls) == 2:
                raise OSError("injected directory fsync failure")
            return real_fsync(descriptor)

        stderr = io.StringIO()
        with mock.patch.object(
                CHECKPOINT_MODULE.os, "fsync", side_effect=fail_second_fsync):
            with redirect_stderr(stderr):
                durable = CHECKPOINT_MODULE._atomic_write(
                    target, document, replace_existing=True
                )

        self.assertFalse(durable)
        self.assertEqual(json.loads(target.read_text()), document)
        self.assertIn("committed; directory fsync failed", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()

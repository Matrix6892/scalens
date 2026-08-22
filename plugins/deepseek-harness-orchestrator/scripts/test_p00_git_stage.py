#!/usr/bin/env python3
"""Host contract tests for the P00 manifest-to-local-commit stage."""

import hashlib
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import p00_git_stage as git_stage


SCRIPT = Path(__file__).with_name("p00_git_stage.py")
CHECKPOINT_SCRIPT = Path(__file__).with_name("p00_checkpoint.py")
REAL_SOURCE_EPOCH = SCRIPT.parents[3] / "scripts" / "p00-source-epoch.mjs"
RECEIPT_KEYS = {
    "schema_version",
    "status",
    "repo",
    "primary_repo",
    "checkpoint",
    "artifact_manifest",
    "artifact_manifest_sha256",
    "checkpoint_sha256",
    "baseline_commit",
    "branch",
    "commit",
    "tree",
    "message_sha256",
    "source_epoch",
    "remote_refs_sha256",
    "entries",
    "effects",
}


def canonical_json(value):
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


class P00GitStageTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not SCRIPT.is_file():
            raise FileNotFoundError("missing implementation: %s" % SCRIPT)
        if not CHECKPOINT_SCRIPT.is_file():
            raise FileNotFoundError("missing checkpoint dependency: %s" % CHECKPOINT_SCRIPT)
        if not REAL_SOURCE_EPOCH.is_file():
            raise FileNotFoundError("missing source epoch adapter: %s" % REAL_SOURCE_EPOCH)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.repo = self.root / "isolated"
        self.primary = self.root / "primary"
        self._init_repo(self.repo, {
            "delete.txt": b"delete me\n",
            "modified.txt": b"old value\n",
            "stable.txt": b"stable\n",
            "staged.txt": b"baseline staged\n",
            "unrelated.txt": b"baseline unrelated\n",
        })
        self._init_repo(self.primary, {"primary.txt": b"primary\n"})
        self.baseline = self.git(self.repo, "rev-parse", "HEAD").strip()
        self.git(
            self.repo,
            "update-ref",
            "refs/remotes/origin/main",
            self.baseline,
        )

        (self.repo / "modified.txt").write_bytes(b"new value\n")
        (self.repo / "new-tool.sh").write_bytes(b"#!/bin/sh\necho proof\n")
        (self.repo / "new-tool.sh").chmod(0o755)
        (self.repo / "delete.txt").unlink()
        (self.repo / "unrelated.txt").write_bytes(b"dirty but unrelated\n")
        (self.repo / "staged.txt").write_bytes(b"staged but unrelated\n")
        self.git(self.repo, "add", "staged.txt")
        (self.repo / "scratch.tmp").write_bytes(b"untracked and unrelated\n")

        self.entries = [
            {"operation": "delete", "path": "delete.txt"},
            {
                "operation": "upsert",
                "path": "modified.txt",
                "sha256": sha256_bytes((self.repo / "modified.txt").read_bytes()),
                "mode": "100644",
            },
            {
                "operation": "upsert",
                "path": "new-tool.sh",
                "sha256": sha256_bytes((self.repo / "new-tool.sh").read_bytes()),
                "mode": "100755",
            },
        ]
        self.message = self.root / "message.txt"
        self.message.write_bytes(b"P00 checked local commit\n\nBound by host evidence.\n")
        self.source_epoch_cli = self.root / "source_epoch_fixture.py"
        self.source_epoch_cli.write_text(
            """#!/usr/bin/env python3
import subprocess
import sys
from pathlib import Path

repo = Path(sys.argv[1]).resolve(strict=True)
source_cli = Path(%r)
digest = subprocess.run(
    [str(source_cli), str(repo)], check=True, capture_output=True, text=True,
).stdout.strip()
marker = Path(__file__).with_suffix(".mutate-once")
if marker.exists():
    marker.unlink()
    (repo / "epoch-race.txt").write_bytes(b"changed during stage\\n")
print(digest)
""" % str(REAL_SOURCE_EPOCH)
        )
        self.source_epoch_cli.chmod(0o755)

    def _init_repo(self, path, files):
        path.mkdir()
        self.run_cmd(["git", "init", "-q", str(path)])
        self.git(path, "config", "user.name", "P00 Test")
        self.git(path, "config", "user.email", "p00@example.invalid")
        for name, data in files.items():
            (path / name).write_bytes(data)
        self.git(path, "add", ".")
        self.git(path, "commit", "-q", "-m", "baseline")

    def run_cmd(self, args, ok=True, cwd=None):
        result = subprocess.run(
            list(map(str, args)),
            cwd=cwd,
            capture_output=True,
            text=False,
            timeout=10,
        )
        if ok:
            self.assertEqual(
                result.returncode,
                0,
                "command failed:\n%s\nstdout:\n%s\nstderr:\n%s"
                % (
                    " ".join(map(str, args)),
                    result.stdout.decode(errors="replace"),
                    result.stderr.decode(errors="replace"),
                ),
            )
        else:
            self.assertNotEqual(
                result.returncode,
                0,
                "command unexpectedly succeeded: %s" % " ".join(map(str, args)),
            )
        return result

    def git(self, repo, *args):
        return self.run_cmd(["git", "-C", repo, *args]).stdout.decode()

    def git_fails(self, repo, *args):
        return self.run_cmd(["git", "-C", repo, *args], ok=False)

    def write_manifest(self, label, entries=None, extra=None):
        document = {
            "schema_version": 1,
            "baseline_commit": self.baseline,
            "entries": self.entries if entries is None else entries,
        }
        if extra:
            document.update(extra)
        path = self.root / ("manifest-%s.json" % label)
        path.write_bytes(canonical_json(document) + b"\n")
        return path

    def checkpoint_cli(self, *args):
        self.run_cmd(["python3", CHECKPOINT_SCRIPT, *args])

    def make_checkpoint(self, manifest, label, accepted=True, epoch=None):
        checkpoint_root = self.root / ("checkpoint-%s" % label)
        checkpoint_root.mkdir()
        checkpoint = checkpoint_root / "checkpoint.json"
        route = checkpoint_root / "route-manifest"
        source = checkpoint_root / "source-epoch-receipt"
        route.write_bytes(b"dsh-pro-native\n")
        source.write_bytes(b"source snapshot\n")
        artifact_epoch = epoch or sha256_bytes(manifest.read_bytes())

        self.checkpoint_cli(
            "init", "--checkpoint", checkpoint, "--run-id", "run-" + label,
            "--route-manifest", route, "--epoch-receipt", source,
        )

        def advance(state, names, with_epoch=False):
            args = ["advance", "--checkpoint", checkpoint, "--to", state]
            for name in names:
                evidence = checkpoint_root / ("%s-%s" % (state, name))
                evidence.write_bytes((state + ":" + name + "\n").encode())
                args.extend(["--evidence", "%s=%s" % (name, evidence)])
            if with_epoch:
                args.extend(["--artifact-epoch", artifact_epoch])
            self.checkpoint_cli(*args)
            return evidence if len(names) == 1 else None

        advance(
            "understanding_bound",
            ["understanding_receipt", "identity_receipt"],
        )
        advance("attempt_1_bound", ["attempt_receipt", "artifact_receipt"], True)
        advance("gates_1_passed", ["gate_bundle"], True)
        advance("critic_1_bound", ["critic_receipt"], True)
        acceptance = None
        if accepted:
            acceptance = advance("accepted", ["sol_acceptance"], True)
        return checkpoint, acceptance

    def stage_args(
        self,
        manifest,
        checkpoint,
        receipt,
        slug="proof",
        primary=None,
        epoch_cli=None,
    ):
        return [
            "python3",
            SCRIPT,
            "commit",
            "--repo",
            self.repo,
            "--primary-repo",
            primary or self.primary,
            "--checkpoint",
            checkpoint,
            "--artifact-manifest",
            manifest,
            "--branch-slug",
            slug,
            "--message-file",
            self.message,
            "--source-epoch-cli",
            epoch_cli or self.source_epoch_cli,
            "--receipt",
            receipt,
        ]

    def repo_snapshot(self):
        return {
            "head": self.git(self.repo, "rev-parse", "HEAD"),
            "symbolic_head": self.git(self.repo, "symbolic-ref", "HEAD"),
            "index": (self.repo / ".git" / "index").read_bytes(),
            "status": self.run_cmd([
                "git", "-C", self.repo, "status", "--porcelain=v1", "-z",
                "--untracked-files=all",
            ]).stdout,
            "refs": self.refs(),
        }

    def refs(self):
        output = self.git(
            self.repo,
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname) %(objectname)",
            "refs",
        )
        return dict(line.split(" ", 1) for line in output.splitlines())

    def remote_refs_digest(self):
        records = [
            {"ref": ref, "object": object_id}
            for ref, object_id in self.refs().items()
            if ref.startswith("refs/remotes/")
        ]
        return sha256_bytes(canonical_json(records))

    def source_epoch(self):
        return self.run_cmd([self.source_epoch_cli, self.primary]).stdout.decode().strip()

    def assert_repo_unchanged(self, before, expected_refs=None):
        after = self.repo_snapshot()
        self.assertEqual(after["head"], before["head"])
        self.assertEqual(after["symbolic_head"], before["symbolic_head"])
        self.assertEqual(after["index"], before["index"])
        self.assertEqual(after["status"], before["status"])
        self.assertEqual(after["refs"], expected_refs or before["refs"])

    def assert_stage_rejected(
        self,
        manifest,
        checkpoint,
        receipt,
        slug="proof",
        primary=None,
    ):
        before = self.repo_snapshot()
        receipt_before = receipt.read_bytes() if receipt.exists() else None
        self.run_cmd(
            self.stage_args(manifest, checkpoint, receipt, slug, primary),
            ok=False,
        )
        self.assert_repo_unchanged(before)
        if receipt_before is None:
            self.assertFalse(receipt.exists())
        else:
            self.assertEqual(receipt.read_bytes(), receipt_before)

    def test_commits_only_manifest_entries_and_preserves_worktree_index_and_remotes(self):
        manifest = self.write_manifest("happy")
        checkpoint, _ = self.make_checkpoint(manifest, "happy")
        receipt_path = self.root / "receipt-happy.json"
        before = self.repo_snapshot()
        source_epoch = self.source_epoch()
        remote_digest = self.remote_refs_digest()

        self.run_cmd(self.stage_args(manifest, checkpoint, receipt_path))
        receipt = json.loads(receipt_path.read_text())
        self.assertEqual(set(receipt), RECEIPT_KEYS)
        self.assertEqual(receipt["schema_version"], 1)
        self.assertEqual(receipt["status"], "committed")
        self.assertEqual(receipt["repo"], str(self.repo.resolve()))
        self.assertEqual(receipt["primary_repo"], str(self.primary.resolve()))
        self.assertEqual(receipt["checkpoint"], str(checkpoint.resolve()))
        self.assertEqual(receipt["artifact_manifest"], str(manifest.resolve()))
        self.assertEqual(
            receipt["artifact_manifest_sha256"],
            sha256_bytes(manifest.read_bytes()),
        )
        self.assertEqual(
            receipt["checkpoint_sha256"],
            sha256_bytes(checkpoint.read_bytes()),
        )
        self.assertEqual(receipt["baseline_commit"], self.baseline)
        self.assertEqual(receipt["branch"], "codex/proof")
        self.assertEqual(receipt["entries"], self.entries)
        self.assertEqual(
            receipt["message_sha256"], sha256_bytes(self.message.read_bytes())
        )
        self.assertEqual(
            receipt["source_epoch"],
            {"before": source_epoch, "after": source_epoch},
        )
        self.assertEqual(
            receipt["remote_refs_sha256"],
            {"before": remote_digest, "after": remote_digest},
        )
        self.assertEqual(
            receipt["effects"],
            {"push": False, "pr": False, "merge": False, "deploy": False},
        )

        commit = receipt["commit"]
        tree = self.git(self.repo, "rev-parse", commit + "^{tree}").strip()
        self.assertEqual(receipt["tree"], tree)
        self.assertEqual(
            self.git(self.repo, "rev-list", "--parents", "-n", "1", commit).split(),
            [commit, self.baseline],
        )
        self.assertEqual(
            self.git(self.repo, "rev-parse", "refs/heads/codex/proof").strip(),
            commit,
        )
        self.assertEqual(
            self.run_cmd(["git", "-C", self.repo, "show", commit + ":modified.txt"]).stdout,
            b"new value\n",
        )
        self.assertEqual(
            self.run_cmd(["git", "-C", self.repo, "show", commit + ":new-tool.sh"]).stdout,
            b"#!/bin/sh\necho proof\n",
        )
        self.git_fails(self.repo, "cat-file", "-e", commit + ":delete.txt")
        self.git_fails(self.repo, "cat-file", "-e", commit + ":scratch.tmp")
        self.assertEqual(
            self.run_cmd(["git", "-C", self.repo, "show", commit + ":unrelated.txt"]).stdout,
            b"baseline unrelated\n",
        )
        self.assertEqual(
            self.run_cmd(["git", "-C", self.repo, "show", commit + ":staged.txt"]).stdout,
            b"baseline staged\n",
        )
        self.assertTrue(
            self.git(self.repo, "ls-tree", commit, "new-tool.sh").startswith("100755 ")
        )
        expected_refs = dict(before["refs"])
        expected_refs["refs/heads/codex/proof"] = commit
        self.assert_repo_unchanged(before, expected_refs)

    def test_branch_collision_uses_first_numeric_suffix(self):
        manifest = self.write_manifest("collision")
        checkpoint, _ = self.make_checkpoint(manifest, "collision")
        self.git(
            self.repo, "update-ref", "refs/heads/codex/proof", self.baseline
        )
        before = self.repo_snapshot()
        receipt_path = self.root / "receipt-collision.json"
        self.run_cmd(self.stage_args(manifest, checkpoint, receipt_path))
        receipt = json.loads(receipt_path.read_text())
        self.assertEqual(receipt["branch"], "codex/proof-2")
        self.assertEqual(
            self.git(self.repo, "rev-parse", "refs/heads/codex/proof").strip(),
            self.baseline,
        )
        expected_refs = dict(before["refs"])
        expected_refs["refs/heads/codex/proof-2"] = receipt["commit"]
        self.assert_repo_unchanged(before, expected_refs)

    def test_rejects_nonaccepted_stale_or_wrong_epoch_checkpoint(self):
        manifest = self.write_manifest("checkpoint")
        cases = []
        nonaccepted, _ = self.make_checkpoint(manifest, "nonaccepted", False)
        cases.append(("nonaccepted", nonaccepted))
        stale, stale_evidence = self.make_checkpoint(manifest, "stale")
        stale_evidence.write_bytes(b"tampered after acceptance\n")
        cases.append(("stale", stale))
        wrong_epoch, _ = self.make_checkpoint(
            manifest, "wrong-epoch", epoch="f" * 64
        )
        cases.append(("wrong-epoch", wrong_epoch))

        for label, checkpoint in cases:
            with self.subTest(label=label):
                self.assert_stage_rejected(
                    manifest,
                    checkpoint,
                    self.root / ("receipt-%s.json" % label),
                )

    def test_rejects_unclosed_unsorted_or_unsafe_manifest_entries(self):
        symlink = self.repo / "linked.txt"
        symlink.symlink_to(self.repo / "modified.txt")
        outside = self.root / "outside"
        outside.mkdir()
        (outside / "payload.txt").write_bytes(b"outside\n")
        (self.repo / "linked-dir").symlink_to(outside, target_is_directory=True)
        cases = {
            "bad-digest": ([{
                "operation": "upsert", "path": "modified.txt",
                "sha256": "0" * 64, "mode": "100644",
            }], None),
            "bad-mode": ([{
                "operation": "upsert", "path": "modified.txt",
                "sha256": sha256_bytes((self.repo / "modified.txt").read_bytes()),
                "mode": "100600",
            }], None),
            "traversal": ([{"operation": "delete", "path": "../escape"}], None),
            "symlink": ([{
                "operation": "upsert", "path": "linked.txt",
                "sha256": sha256_bytes(symlink.read_bytes()), "mode": "100644",
            }], None),
            "symlink-parent": ([{
                "operation": "upsert", "path": "linked-dir/payload.txt",
                "sha256": sha256_bytes((outside / "payload.txt").read_bytes()),
                "mode": "100644",
            }], None),
            "unsorted": ([
                {"operation": "delete", "path": "modified.txt"},
                {"operation": "delete", "path": "delete.txt"},
            ], None),
            "unknown-field": (self.entries, {"model_claim": "trusted"}),
        }
        for label, (entries, extra) in cases.items():
            with self.subTest(label=label):
                manifest = self.write_manifest(label, entries, extra)
                checkpoint, _ = self.make_checkpoint(manifest, label)
                self.assert_stage_rejected(
                    manifest,
                    checkpoint,
                    self.root / ("receipt-%s.json" % label),
                )

    def test_rejects_same_primary_and_detects_primary_epoch_change(self):
        manifest = self.write_manifest("primary")
        checkpoint, _ = self.make_checkpoint(manifest, "primary")
        self.assert_stage_rejected(
            manifest,
            checkpoint,
            self.root / "receipt-same-repo.json",
            primary=self.repo,
        )

        marker = self.source_epoch_cli.with_suffix(".mutate-once")
        marker.write_bytes(b"mutate on first epoch call\n")
        self.assert_stage_rejected(
            manifest,
            checkpoint,
            self.root / "receipt-primary-race.json",
        )
        self.assertTrue((self.primary / "epoch-race.txt").is_file())

    def test_existing_receipt_and_ref_lock_failure_have_no_effect(self):
        manifest = self.write_manifest("failures")
        checkpoint, _ = self.make_checkpoint(manifest, "failures")
        receipt = self.root / "receipt-exists.json"
        receipt.write_bytes(b"do not overwrite\n")
        self.assert_stage_rejected(manifest, checkpoint, receipt)

        lock = self.repo / ".git" / "refs" / "heads" / "codex" / "proof.lock"
        lock.parent.mkdir(parents=True, exist_ok=True)
        lock.write_bytes(b"simulated competing ref transaction\n")
        self.assert_stage_rejected(
            manifest,
            checkpoint,
            self.root / "receipt-ref-race.json",
        )

    def test_mid_delivery_provenance_tamper_rejects_and_compensates(self):
        for label in ("manifest-tamper", "checkpoint-tamper"):
            with self.subTest(label=label):
                manifest = self.write_manifest(label)
                checkpoint, _ = self.make_checkpoint(manifest, label)
                target = manifest if label == "manifest-tamper" else checkpoint
                tamper_cli = self.root / ("tamper_epoch_%s.py" % label)
                tamper_cli.write_text(
                    """#!/usr/bin/env python3
import subprocess
import sys
from pathlib import Path

repo = Path(sys.argv[1]).resolve(strict=True)
source_cli = Path(%r)
target = Path(%r)
digest = subprocess.run(
    [str(source_cli), str(repo)], check=True, capture_output=True, text=True,
).stdout.strip()
marker = Path(__file__).with_suffix(".mutate-once")
if marker.exists():
    marker.unlink()
    target.write_bytes(b"tampered during delivery\\n")
else:
    marker.write_bytes(b"armed\\n")
print(digest)
""" % (str(REAL_SOURCE_EPOCH), str(target.resolve()))
                )
                tamper_cli.chmod(0o755)
                receipt_path = self.root / ("receipt-%s.json" % label)
                before = self.repo_snapshot()
                result = self.run_cmd(
                    self.stage_args(
                        manifest, checkpoint, receipt_path, epoch_cli=tamper_cli
                    ),
                    ok=False,
                )
                self.assertIn(b"control evidence changed", result.stderr)
                self.assert_repo_unchanged(before)
                self.assertFalse(receipt_path.exists())

    def test_transient_ref_lock_retries_same_branch_before_suffixing(self):
        update_attempts = []

        def fake_git(_repo, args, **_kwargs):
            if args[0] == "update-ref":
                update_attempts.append(args[4])
                return subprocess.CompletedProcess(
                    args, 0 if len(update_attempts) == 3 else 1, b"", b""
                )
            if args[0] == "show-ref":
                return subprocess.CompletedProcess(args, 1, b"", b"")
            raise AssertionError("unexpected Git command: %r" % args)

        with mock.patch.object(git_stage, "_git", side_effect=fake_git):
            with mock.patch.object(git_stage.time, "sleep") as sleep:
                branch, reference = git_stage._create_collision_safe_ref(
                    self.repo, "proof", "a" * 40, "0" * 40
                )

        self.assertEqual(branch, "codex/proof")
        self.assertEqual(reference, "refs/heads/codex/proof")
        self.assertEqual(update_attempts, ["a" * 40] * 3)
        self.assertEqual(sleep.call_count, 2)


if __name__ == "__main__":
    unittest.main()

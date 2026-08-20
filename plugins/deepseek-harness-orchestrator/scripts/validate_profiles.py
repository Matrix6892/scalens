#!/usr/bin/env python3
"""Small, dependency-free validation for versioned Harness route manifests."""

from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
REPO_ROOT = ROOT.parents[1]
REGISTRY = ROOT / "assets" / "capability-profiles.json"
CONNECTOR = REPO_ROOT / "scripts" / "run-deepseek-harness-worker.sh"
NONO_PROFILE = REPO_ROOT / "config" / "nono" / "deepseek-harness-worker.json"
REQUIRED_PROFILES = {"orchestration-full", "tool-batched", "cell-worker", "runtime-authoring"}
PROVEN_MODES = {"dsh-headless-native", "dsh-headless-code"}
UNPROVEN_MODES = {"dsh-web-minimal", "dsh-web-cordis"}


def pinned_hex(source: str, name: str, length: int) -> str:
    match = re.search(rf"^{re.escape(name)}=([0-9a-f]{{{length}}})$", source, re.MULTILINE)
    assert match is not None, f"missing {name} in connector"
    return match.group(1)


def main() -> None:
    data = json.loads(REGISTRY.read_text())
    connector = CONNECTOR.read_text()
    assert data["schemaVersion"] == 2
    assert data["defaultRoute"] in data["routes"]
    assert set(data["capabilityProfiles"]) == REQUIRED_PROFILES
    assert len(data["harnesses"]["dsh-rc7-headless"]["commit"]) == 40
    assert data["harnesses"]["dsh-rc7-headless"]["release"] == "dsh-v0.1.0-rc.7"
    assert {name for name, mode in data["agentModes"].items() if mode["status"] == "proven"} == PROVEN_MODES
    assert {name for name, mode in data["agentModes"].items() if mode["status"] == "declared_unproven"} == UNPROVEN_MODES
    for name, route in data["routes"].items():
        assert route["harnessId"] in data["harnesses"], name
        assert route["agentModeId"] in PROVEN_MODES, name
        assert route["modelTargetId"] in data["modelTargets"], name
        assert route["capabilityProfileId"] in data["capabilityProfiles"], name
    common_profile = data["capabilityProfiles"]["cell-worker"]
    assert not ({"provider", "model", "harness", "reasoning"} & set(common_profile))
    assert data["capabilityProfiles"]["runtime-authoring"]["primaryCheckoutWrites"] is False
    assert pinned_hex(connector, "expected_commit", 40) == data["harnesses"]["dsh-rc7-headless"]["commit"]
    assert pinned_hex(connector, "nono_profile_sha256", 64) == hashlib.sha256(
        NONO_PROFILE.read_bytes()
    ).hexdigest()
    print("deepseek-harness-orchestrator: profiles valid")


if __name__ == "__main__":
    main()

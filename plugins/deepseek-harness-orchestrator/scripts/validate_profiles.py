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
NONO_OPENROUTER_PROFILE = REPO_ROOT / "config" / "nono" / "dsh-openrouter-ox-worker.json"
NONO_OPENCODE_GO_PROFILE = REPO_ROOT / "config" / "nono" / "dsh-opencode-go-ox-worker.json"
BASE_PATCH = REPO_ROOT / "scripts" / "deepseek-harness-pro.patch.yml"
FLASH_PATCH = REPO_ROOT / "scripts" / "deepseek-harness-flash-flat.patch.yml"
FLAT_OX_PATCH = REPO_ROOT / "scripts" / "deepseek-harness-ox-flat.patch.yml"
OPENROUTER_PATCH = REPO_ROOT / "scripts" / "deepseek-harness-ox-openrouter.patch.yml"
OPENCODE_GO_PATCH = REPO_ROOT / "scripts" / "deepseek-harness-ox-opencode-go.patch.yml"
AUTH_HELPER = REPO_ROOT / "scripts" / "read-opencode-provider-key.mjs"
CODEX_BIN = Path("/Users/mshkurat/.hermes/node/bin/codex")
OPENCODE_BIN = Path("/opt/homebrew/bin/opencode")
LUNA_RUNNER = REPO_ROOT / "scripts" / "run-codex-luna-worker.py"
REQUIRED_PROFILES = {
    "orchestration-full", "tool-batched", "cell-worker", "runtime-authoring",
    "read-only-worker", "public-read-only-worker",
}
PROVEN_MODES = {
    "dsh-headless-native", "dsh-headless-code", "opencode-cli-durable",
    "codex-cli-readonly", "opencode-cli-public-readonly",
}
UNPROVEN_MODES = {"dsh-web-minimal", "dsh-web-cordis"}


def pinned_hex(source: str, name: str, length: int) -> str:
    match = re.search(rf"^{re.escape(name)}=([0-9a-f]{{{length}}})$", source, re.MULTILINE)
    assert match is not None, f"missing {name} in connector"
    return match.group(1)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate_proxy_profile(path: Path, *, service: str, provider: str,
                           env_var: str, upstream: str, endpoint: str) -> None:
    profile = json.loads(path.read_text())
    assert profile["network"]["credentials"] == [service]
    definition = profile["network"]["custom_credentials"][service]
    assert definition["upstream"] == upstream
    assert definition["credential_key"] == f"cmd://{service}"
    assert definition["env_var"] == env_var
    assert definition["inject_header"] == "Authorization"
    assert definition["credential_format"] == "Bearer {}"
    assert definition["endpoint_rules"] == [{"method": "POST", "path": endpoint}]
    assert "/Users/mshkurat/.local/share/opencode/auth.json" in profile["filesystem"]["deny"]
    capture = profile["credential_capture"][service]
    assert capture["command"] == [
        "/Users/mshkurat/.hermes/node/bin/node",
        "/Users/mshkurat/repos/delegate-to-opus/scripts/read-opencode-provider-key.mjs",
        "--provider",
        provider,
    ]
    assert capture["output"] == "text"


def main() -> None:
    data = json.loads(REGISTRY.read_text())
    connector = CONNECTOR.read_text()
    assert data["schemaVersion"] == 2
    assert data["defaultRoute"] in data["routes"]
    policy = data["workerRoutePolicy"]
    assert policy == {
        "primaryRoute": "codex-luna-max",
        "secondaryRoute": "dsh-flash-native",
        "tertiaryRoute": "opencode-zen-muse-spark-free-xhigh",
        "tertiaryInputPolicy": "public_only",
        "retiredRouteFamily": "ox-alpha-max",
    }
    assert data["defaultRoute"] == policy["primaryRoute"]
    assert set(data["capabilityProfiles"]) == REQUIRED_PROFILES
    assert len(data["harnesses"]["dsh-rc7-headless"]["commit"]) == 40
    assert data["harnesses"]["dsh-rc7-headless"]["release"] == "dsh-v0.1.0-rc.7"
    opencode = data["harnesses"]["opencode-cli-1.18.21"]
    assert opencode["release"] == "1.18.21"
    assert re.fullmatch(r"sha256:[0-9a-f]{64}", opencode["commit"])
    assert opencode["capabilities"]["credentialProxyIsolation"] == "unsupported"
    assert opencode["capabilities"]["isolatedWorkspaceRequired"] == "proven"
    current_opencode = data["harnesses"]["opencode-cli-1.18.23"]
    assert current_opencode["release"] == "1.18.23"
    assert current_opencode["commit"] == f"sha256:{sha256(OPENCODE_BIN)}"
    codex = data["harnesses"]["codex-cli-0.148.0"]
    assert codex["release"] == "0.148.0"
    assert codex["commit"] == f"sha256:{sha256(CODEX_BIN)}"
    assert codex["capabilities"]["workspaceWrite"] == "unsupported"
    luna_source = LUNA_RUNNER.read_text()
    assert 'MODEL = "gpt-5.6-luna"' in luna_source
    assert 'CODEX_VERSION = "0.148.0"' in luna_source
    assert {name for name, mode in data["agentModes"].items() if mode["status"] == "proven"} == PROVEN_MODES
    assert {name for name, mode in data["agentModes"].items() if mode["status"] == "declared_unproven"} == UNPROVEN_MODES
    for name, route in data["routes"].items():
        assert route["harnessId"] in data["harnesses"], name
        assert route["agentModeId"] in PROVEN_MODES, name
        assert route["modelTargetId"] in data["modelTargets"], name
        assert route["capabilityProfileId"] in data["capabilityProfiles"], name
        assert route["status"] in {"proven", "declared_unproven"}, name
    common_profile = data["capabilityProfiles"]["cell-worker"]
    assert not ({"provider", "model", "harness", "reasoning"} & set(common_profile))
    assert data["capabilityProfiles"]["runtime-authoring"]["primaryCheckoutWrites"] is False
    assert data["capabilityProfiles"]["read-only-worker"]["primaryCheckoutWrites"] is False
    public_profile = data["capabilityProfiles"]["public-read-only-worker"]
    assert public_profile["inputPolicy"] == "public_only"
    assert data["routes"][policy["primaryRoute"]]["modelTargetId"] == "openai-luna-max"
    assert data["modelTargets"]["openai-luna-max"]["reasoning"] == "max"
    assert data["routes"][policy["secondaryRoute"]]["modelTargetId"] == "deepseek-flash-max"
    flash_evidence = data["routes"][policy["secondaryRoute"]]["qualificationEvidence"]
    assert flash_evidence["result"] == "direct-max-sequential-skills-pass-after-one-rework"
    assert re.fullmatch(r"[0-9a-f]{64}", flash_evidence["rejectedLedgerRecord"])
    assert re.fullmatch(r"[0-9a-f]{64}", flash_evidence["reworkLedgerRecord"])
    muse_route = data["routes"][policy["tertiaryRoute"]]
    assert muse_route["status"] == "proven"
    muse = data["modelTargets"][muse_route["modelTargetId"]]
    assert muse["model"] == "muse-spark-1.2-contributor-free"
    assert muse["reasoning"] == "xhigh"
    assert muse["inputPolicy"] == "public_only"
    assert muse["trainingPolicy"] == (
        "provider_may_use_prompts_and_completions_to_train_future_meta_models")
    muse_evidence = muse_route["qualificationEvidence"]
    assert muse_evidence["providerId"] == muse["provider"]
    assert muse_evidence["modelId"] == muse["model"]
    assert muse_evidence["variant"] == muse["reasoning"]
    assert muse_evidence["harnessRelease"] == current_opencode["release"]
    assert muse_evidence["catalogMaximumVariant"] == "xhigh"
    assert muse_evidence["catalogInputOutputCacheReadCost"] == 0
    assert re.fullmatch(r"[0-9a-f]{64}", muse_evidence["sessionEvidenceSha256"])
    assert pinned_hex(connector, "expected_commit", 40) == data["harnesses"]["dsh-rc7-headless"]["commit"]
    pinned_files = {
        "nono_deepseek_profile_sha256": NONO_PROFILE,
        "nono_openrouter_profile_sha256": NONO_OPENROUTER_PROFILE,
        "nono_opencode_go_profile_sha256": NONO_OPENCODE_GO_PROFILE,
        "base_patch_sha256": BASE_PATCH,
        "flash_patch_sha256": FLASH_PATCH,
        "flat_ox_patch_sha256": FLAT_OX_PATCH,
        "openrouter_patch_sha256": OPENROUTER_PATCH,
        "opencode_go_patch_sha256": OPENCODE_GO_PATCH,
        "auth_helper_sha256": AUTH_HELPER,
    }
    for variable, path in pinned_files.items():
        assert pinned_hex(connector, variable, 64) == sha256(path), variable

    validate_proxy_profile(
        NONO_OPENROUTER_PROFILE,
        service="dsh_openrouter_ox",
        provider="openrouter",
        env_var="OPENROUTER_API_KEY",
        upstream="https://openrouter.ai/api/v1",
        endpoint="/api/v1/chat/completions",
    )
    validate_proxy_profile(
        NONO_OPENCODE_GO_PROFILE,
        service="dsh_opencode_go_ox",
        provider="opencode-go",
        env_var="OPENCODE_API_KEY",
        upstream="https://opencode.ai/zen/go/v1",
        endpoint="/zen/go/v1/chat/completions",
    )

    group = data["fallbackGroups"]["ox-alpha-max"]
    assert group["axes"] == ["provider", "harness"]
    assert set(group["axisPreference"]) == set(group["axes"])
    assert group["zeroDeliveryCircuitThreshold"] >= 2
    assert set(group["requiredCanaries"]) == {"text", "tool_call"}
    coordinates = set()
    for route_id in group["routeIds"]:
        route = data["routes"][route_id]
        assert route["selectionEnabled"] is False
        fallback = route["fallback"]
        assert fallback["groupId"] == "ox-alpha-max"
        assert set(fallback["axes"]) == set(group["axes"])
        coordinate = tuple(fallback["axes"][axis] for axis in group["axes"])
        assert coordinate not in coordinates
        coordinates.add(coordinate)
        target = data["modelTargets"][route["modelTargetId"]]
        assert target["reasoning"] == "max"
        if route["harnessId"] == "dsh-rc7-headless" and route["status"] == "proven":
            evidence = route["qualificationEvidence"]
            assert set(evidence) == {"observedAt", "sessionId", "containmentAuditId"}
            assert all(isinstance(value, str) and value for value in evidence.values())
        if route["harnessId"] == "opencode-cli-1.18.21" and route["status"] == "proven":
            evidence = route["qualificationEvidence"]
            assert set(evidence) == {"observedAt", "textSessionId", "toolSessionId"}
            assert all(isinstance(value, str) and value for value in evidence.values())
    assert len(coordinates) == len(group["routeIds"]) == 4
    print("deepseek-harness-orchestrator: profiles valid")


if __name__ == "__main__":
    main()

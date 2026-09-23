//! Exact selection, billing admission and active-catalog contracts.
//!
//! The catalog fixture below is the manifest Root promotes.  Validating the
//! fixture here keeps the contract testable before promotion, while the
//! repository gate keeps validating the file Root actually ships.

use std::fs;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use session_command_center_preview::harness::Seal;
use session_command_center_preview::models::latest;
use session_command_center_preview::worker::deepseek::{
    AdmissionRequest, DIRECT_ENDPOINT, DispatchRequest, GATEWAY_ENDPOINT, GATEWAY_EVIDENCE_SHA256,
    HARNESS_COMMIT, HARNESS_RELEASE, HarnessRecord, PriceProvenance, PriceWindow, Route,
    SelectedCheapRoute, TariffEvidence, UserAttestation, admit_exact_beta, cheap_route_offer,
    current_beta_harness, dispatch_admission, dispatch_admission_at, gateway_beta_evidence,
    harness_admission, price_window,
};
use session_command_center_preview::{brief, profiles, routing};

/// The proposed active catalog, which Root promotes into
/// `plugins/scalens/assets/capability-profiles.json`, without its
/// `modelFamilies` and `harnessFamilies`: [`manifest`] takes the shipped
/// registries, so neither a model release nor a CLI update edits a fixture.
/// Routes bind a harness family; the release entries are evidence only.  It contains no Ox Alpha,
/// V4 or expired exact beta route target, keeps every retired receipt in a
/// separate archive and
/// gives the Opus bridge a dedicated profile that requires only its applicable
/// skill.
const PROPOSED_MANIFEST: &str = r##"{
  "schemaVersion": 2,
  "manifestRelease": "2026-09-09",
  "defaultRoute": "claude-code-opus-high",
  "skillCatalog": ["ponytail", "rtk-evidence", "orch-worker"],
  "workerRoutePolicy": {
    "rootModel": "astra",
    "primaryRoute": "claude-code-opus-high",
    "opusSubstantiveRoute": "claude-code-opus-high",
    "opusConsequentialRoute": "claude-code-opus-xhigh",
    "cheapPrimaryRoute": "codex-luna-max",
    "tertiaryRoute": "opencode-zen-muse-spark-free-xhigh",
    "tertiaryInputPolicy": "public_only"
  },
  "harnesses": {
    "codex-cli-0.148.0": {
      "harness": "codex-cli",
      "release": "0.148.0",
      "commit": "sha256:134063e133f0b4244fa3b251acf973d4fe4b4aeeacbdc135211bf480f59f1477",
      "connector": "scalens worker luna",
      "capabilities": {
        "freshPersistedSession": "proven",
        "durableRolloutAttestation": "proven",
        "chatgptAuth": "proven",
        "readOnlySandbox": "proven",
        "workspaceWrite": "unsupported",
        "primaryCheckoutWrites": "unsupported"
      }
    },
    "codex-cli-0.153.4": {
      "harness": "codex-cli",
      "release": "0.153.4",
      "commit": "sha256:61b0194f3bb6534439c8d26a3ed57d0805f84b884588b761795323eeb92fcf70",
      "connector": "scalens worker luna",
      "capabilities": {
        "namedPermissionProfileSandbox": "proven",
        "isolatedCellRustBuild": "proven",
        "externalSentinelWriteRefused": "proven",
        "legacyWorkspaceWriteComposition": "unsupported",
        "durableRolloutAttestation": "declared_unproven",
        "primaryCheckoutWrites": "unsupported"
      },
      "environmentEvidence": {
        "observedAt": "2026-09-09",
        "probe": "codex sandbox with a named permission profile",
        "rustToolchain": "1.98.0-aarch64-apple-darwin",
        "result": "local-write-rustc-rustdoc-pass-external-sentinel-refused",
        "note": "deterministic environment probe, not a live Worker qualification"
      }
    },
    "opencode-cli-1.18.23": {
      "harness": "opencode-cli",
      "release": "1.18.23",
      "commit": "sha256:f7c45939a895e5a9febf141ab16307418bc41da31879aa0b2e65223190ca1c1a",
      "connector": "scalens worker opencode",
      "capabilities": {
        "freshPersistedSession": "proven",
        "continuableHeadlessSession": "proven",
        "durableTerminalRecovery": "proven",
        "typedZeroDeliveryReceipt": "proven",
        "credentialProxyIsolation": "unsupported",
        "isolatedWorkspaceRequired": "proven"
      }
    },
    "opencode-cli-2.0.14": {
      "harness": "opencode-cli",
      "release": "2.0.14",
      "commit": "sha256:f6cd2df4e09c05f4c6c9d4033f3ab2cbdd0069b11d036ebcfea5c96d0094a099",
      "connector": "scalens worker opencode",
      "capabilities": {
        "planAgentReadOnly": "proven",
        "primaryCheckoutWrites": "unsupported"
      }
    },
    "claude-code-2.1.266": {
      "harness": "claude-code",
      "release": "2.1.266",
      "commit": "sha256:553d1b9e9e7068b275c0a783c7e139ff6503096f286e674c8c919379fb0eca62",
      "connector": "scalens opus",
      "capabilities": {
        "isolatedWorktreeBridge": "proven",
        "preparedDelegationBinding": "proven",
        "firstPartyAuth": "proven",
        "primaryCheckoutWrites": "unsupported"
      }
    }
  },
  "agentModes": {
    "codex-cli-readonly": {
      "harnessFamily": "codex-cli",
      "nativePreset": "exec-json-readonly",
      "toolsMode": "native",
      "status": "proven",
      "trust": "read-only-disposable-cell",
      "compaction": "available",
      "cacheFootprint": "codex-session-dependent"
    },
    "codex-cli-permission-profile-write": {
      "harnessFamily": "codex-cli",
      "nativePreset": "exec-json-permission-profile",
      "toolsMode": "native",
      "status": "declared_unproven",
      "trust": "isolated-write-cell",
      "compaction": "available",
      "cacheFootprint": "codex-session-dependent"
    },
    "opencode-cli-public-readonly": {
      "harnessFamily": "opencode-cli",
      "nativePreset": "run-json-durable",
      "toolsMode": "native",
      "status": "proven",
      "trust": "public-input-isolated-cell",
      "compaction": "available",
      "cacheFootprint": "provider-and-session-dependent"
    },
    "opencode-cli-plan-readonly": {
      "harnessFamily": "opencode-cli",
      "nativePreset": "run-agent-plan",
      "toolsMode": "native",
      "status": "declared_unproven",
      "trust": "read-only-review-cell",
      "compaction": "available",
      "cacheFootprint": "provider-and-session-dependent"
    },
    "claude-subscription-isolated": {
      "harnessFamily": "claude-code",
      "nativePreset": "bridge-isolated-worktree",
      "toolsMode": "native",
      "status": "proven",
      "trust": "isolated-worktree-worker",
      "compaction": "available",
      "cacheFootprint": "stable-brief-prefix"
    }
  },
  "modelTargets": {
    "openai-luna-max": {
      "family": "luna",
      "provider": "openai",
      "model": "gpt-5.6-luna",
      "reasoning": "max",
      "contextCapacity": 272000,
      "usageEvidence": "durable-rollout",
      "cacheEvidence": "cachedInputTokens",
      "billingClass": "chatgpt-auth-no-usage-credits"
    },
    "openai-luna-6-high": {
      "family": "luna",
      "provider": "openai",
      "model": "gpt-6-luna",
      "reasoning": "high",
      "usageEvidence": "durable-rollout",
      "cacheEvidence": "cachedInputTokens",
      "billingClass": "chatgpt-auth-no-usage-credits"
    },
    "opencode-go-deepseek-flash-max": {
      "family": "deepseek-flash",
      "provider": "opencode-go",
      "model": "deepseek-v4.1-flash",
      "reasoning": "max",
      "usageEvidence": "durable-session",
      "cacheEvidence": "provider-dependent",
      "billingClass": "opencode-go-subscription"
    },
    "opencode-go-glm-flash-max": {
      "family": "glm-flash",
      "provider": "opencode-go",
      "model": "glm-5.3-flash",
      "reasoning": "max",
      "usageEvidence": "durable-session",
      "cacheEvidence": "provider-dependent",
      "billingClass": "opencode-go-subscription"
    },
    "opencode-zen-muse-spark-contributor-free-xhigh": {
      "family": "muse",
      "provider": "opencode",
      "model": "muse-spark-1.2-contributor-free",
      "reasoning": "xhigh",
      "contextCapacity": 1048576,
      "usageEvidence": "durable-session",
      "cacheEvidence": "provider-dependent",
      "billingClass": "temporary-free-as-of-2026-08-29",
      "inputPolicy": "public_only",
      "trainingPolicy": "provider_may_use_prompts_and_completions_to_train_future_meta_models"
    },
    "anthropic-opus-5-high": {
      "family": "opus",
      "provider": "anthropic",
      "model": "claude-opus-5-5",
      "reasoning": "high",
      "contextCapacity": 1000000,
      "usageEvidence": "bridge-job-usage",
      "cacheEvidence": "cacheReadInputTokens",
      "billingClass": "claude-max-subscription-extra-usage-disabled"
    },
    "anthropic-opus-5-xhigh": {
      "family": "opus",
      "provider": "anthropic",
      "model": "claude-opus-5-5",
      "reasoning": "xhigh",
      "contextCapacity": 1000000,
      "usageEvidence": "bridge-job-usage",
      "cacheEvidence": "cacheReadInputTokens",
      "billingClass": "claude-max-subscription-extra-usage-disabled"
    }
  },
  "capabilityProfiles": {
    "read-only-worker": {
      "purpose": "Produce bounded analysis, review or a change artifact without editing a checkout.",
      "requiredTools": ["native"],
      "requiredSkills": ["ponytail", "orch-worker"],
      "permissions": "read-only",
      "maximumParallelism": 1,
      "maximumDepth": 0,
      "primaryCheckoutWrites": false
    },
    "isolated-write-worker": {
      "purpose": "Build and document Rust inside one isolated cell with four declared writable surfaces.",
      "requiredTools": ["native"],
      "requiredSkills": ["ponytail", "orch-worker"],
      "permissions": "isolated-cell-write",
      "writableSurfaces": ["src", "target", "scratch", "tmp"],
      "maximumParallelism": 1,
      "maximumDepth": 0,
      "primaryCheckoutWrites": false
    },
    "cell-worker": {
      "purpose": "Execute one bounded packet in a disposable secret-free cell.",
      "requiredTools": ["native-or-code"],
      "requiredSkills": ["ponytail", "rtk-evidence", "orch-worker"],
      "permissions": "packet-bounded",
      "maximumParallelism": 1,
      "maximumDepth": 0,
      "primaryCheckoutWrites": false
    },
    "public-read-only-worker": {
      "purpose": "Handle only explicitly public, non-sensitive bounded work in an isolated cell.",
      "requiredTools": ["native"],
      "requiredSkills": ["ponytail", "orch-worker"],
      "permissions": "public-read-only",
      "inputPolicy": "public_only",
      "maximumParallelism": 1,
      "maximumDepth": 0,
      "primaryCheckoutWrites": false
    },
    "scalens-worker": {
      "purpose": "Execute one Scalens Work Packet in a bridge-owned isolated worktree.",
      "requiredTools": ["native"],
      "requiredSkills": ["orch-worker"],
      "applicableSkills": ["orch-worker"],
      "permissions": "packet-bounded",
      "maximumParallelism": 1,
      "maximumDepth": 0,
      "primaryCheckoutWrites": false
    }
  },
  "routes": {
    "codex-luna-max": {
      "harnessFamily": "codex-cli",
      "agentModeId": "codex-cli-readonly",
      "modelTargetId": "openai-luna-max",
      "capabilityProfileId": "read-only-worker",
      "status": "proven",
      "selectionEnabled": true,
      "qualificationEvidence": {
        "observedAt": "2026-08-29T19:12:22Z",
        "threadId": "01a04eef-8f0c-7f73-aa24-a1e62af2788a",
        "rolloutSha256": "96c4fffa4cda68f19ff36aae87475d61e721b00254eb6e2ebb579e4efeb9fe43",
        "runnerVersion": "orch-native-luna-v2",
        "result": "max-reasoning-json-readonly-pass"
      }
    },
    "codex-luna-isolated-write": {
      "harnessFamily": "codex-cli",
      "agentModeId": "codex-cli-permission-profile-write",
      "modelTargetId": "openai-luna-max",
      "capabilityProfileId": "isolated-write-worker",
      "status": "declared_unproven",
      "selectionEnabled": false,
      "pendingQualification": {
        "requires": "live Worker delivery on 0.153.4 with a named permission profile",
        "environmentProbe": "passed on 2026-09-09",
        "note": "writing stays disabled until a real write qualification receipt exists"
      }
    },
    "opencode-zen-muse-spark-free-xhigh": {
      "harnessFamily": "opencode-cli",
      "agentModeId": "opencode-cli-public-readonly",
      "modelTargetId": "opencode-zen-muse-spark-contributor-free-xhigh",
      "capabilityProfileId": "public-read-only-worker",
      "status": "proven",
      "selectionEnabled": true,
      "qualificationEvidence": {
        "observedAt": "2026-08-29T19:17:03Z",
        "sessionId": "ses_fb10be54affesJirRT4wA5kZAa",
        "sessionEvidenceSha256": "10c3c4b8b73d65253dc40d1c8dd5e1442f7f2005518a6f6bfc4662d74b5118a5",
        "providerId": "opencode",
        "modelId": "muse-spark-1.2-contributor-free",
        "variant": "xhigh",
        "harnessRelease": "1.18.23",
        "catalogApi": "https://opencode.ai/zen/v1",
        "catalogMaximumVariant": "xhigh",
        "catalogInputOutputCacheReadCost": 0,
        "result": "public-readonly-sequential-skills-pass"
      }
    },
    "codex-luna-6-review-high": {
      "harnessFamily": "codex-cli",
      "agentModeId": "codex-cli-readonly",
      "modelTargetId": "openai-luna-6-high",
      "capabilityProfileId": "read-only-worker",
      "status": "declared_unproven",
      "selectionEnabled": true,
      "observationEvidence": {
        "ledger": "docs/worker-trust-ledger.md",
        "ledgerIdentity": "gpt-6-luna / high / codex exec",
        "scope": "observation, not a qualification"
      }
    },
    "opencode-go-deepseek-flash-review-max": {
      "harnessFamily": "opencode-cli",
      "agentModeId": "opencode-cli-plan-readonly",
      "modelTargetId": "opencode-go-deepseek-flash-max",
      "capabilityProfileId": "read-only-worker",
      "status": "declared_unproven",
      "selectionEnabled": true,
      "observationEvidence": {
        "ledger": "docs/worker-trust-ledger.md",
        "ledgerIdentity": "deepseek-v4.1-flash / high / opencode-go",
        "scope": "observation, not a qualification"
      }
    },
    "opencode-go-glm-flash-review-max": {
      "harnessFamily": "opencode-cli",
      "agentModeId": "opencode-cli-plan-readonly",
      "modelTargetId": "opencode-go-glm-flash-max",
      "capabilityProfileId": "read-only-worker",
      "status": "declared_unproven",
      "selectionEnabled": true,
      "observationEvidence": {
        "ledger": "docs/worker-trust-ledger.md",
        "ledgerIdentity": "glm-5.3-flash / high / opencode-go",
        "scope": "observation, not a qualification"
      }
    },
    "claude-code-opus-high": {
      "harnessFamily": "claude-code",
      "agentModeId": "claude-subscription-isolated",
      "modelTargetId": "anthropic-opus-5-high",
      "capabilityProfileId": "scalens-worker",
      "status": "proven",
      "selectionEnabled": true,
      "qualificationEvidence": {
        "observedAt": "2026-09-09",
        "packet": "scalens-a",
        "result": "accepted-isolated-implementation-at-exact-high",
        "scope": "bounded bridge capability only"
      }
    },
    "claude-code-opus-xhigh": {
      "harnessFamily": "claude-code",
      "agentModeId": "claude-subscription-isolated",
      "modelTargetId": "anthropic-opus-5-xhigh",
      "capabilityProfileId": "scalens-worker",
      "status": "proven",
      "selectionEnabled": true,
      "qualificationEvidence": {
        "observedAt": "2026-09-09",
        "packet": "scalens-b",
        "result": "understanding-and-rebrief-preserved-exact-xhigh",
        "scope": "bounded bridge capability only"
      }
    }
  },
  "retiredRouteEvidence": {
    "dsh-flash-beta-native": {
      "model": "deepseek-v4.1-flash-expires-on-0910",
      "retiredOn": "2026-09-23",
      "retiredReason": "exact_beta_flash_expired_2026_09_10",
      "qualificationEvidence": {
        "harnessRelease": "dsh-working-tree",
        "harnessCommit": "1331fa87a1fefd273f5c0390961d13e0e49538d7",
        "readOnlyObservation": "exact beta at max returned research in a read-only nono cell on 2026-09-09",
        "result": "read-only-observation-only-never-qualified-for-production"
      }
    },
    "dsh-pro-native": {
      "model": "deepseek-v4-pro",
      "retiredOn": "2026-09-09",
      "retiredReason": "v4_generation_is_not_a_successor_of_the_exact_beta",
      "qualificationEvidence": {
        "harnessRelease": "dsh-v0.1.0-rc.7",
        "harnessCommit": "99f6f02fecdb7dff40c3fbc9470f5907c29f74ca",
        "result": "historical-native-route"
      }
    },
    "dsh-pro-code": {
      "model": "deepseek-v4-pro",
      "retiredOn": "2026-09-09",
      "retiredReason": "v4_generation_is_not_a_successor_of_the_exact_beta",
      "qualificationEvidence": {
        "harnessRelease": "dsh-v0.1.0-rc.7",
        "harnessCommit": "99f6f02fecdb7dff40c3fbc9470f5907c29f74ca",
        "result": "historical-code-route"
      }
    },
    "dsh-flash-native": {
      "model": "deepseek-v4-flash",
      "retiredOn": "2026-09-09",
      "retiredReason": "v4_generation_is_not_a_successor_of_the_exact_beta",
      "qualificationEvidence": {
        "observedAt": "2026-08-29T19:15:00Z",
        "acceptedSessionId": "d1af3a8d-97e5-4828-81cc-bc21b9580e10",
        "acceptedSessionSha256": "85fa7e94efc684ce24ca328bd3a75f3235429621239ce4e4f80c901b0dfc584b",
        "rejectedSessionId": "eff5ad59-8957-4048-bcd3-9f51bf721248",
        "rejectedSessionSha256": "f9004c07b8de1f00fdd3ab481734381f96315196d9d700ccc4e21d5edae699fa",
        "rejectedLedgerRecord": "411d40f66da9c95fbb623eb5e3aff5422e56624c63ad1ad7c2269bd765701c7b",
        "reworkLedgerRecord": "fdc68a8d0a1cca1ff2d515524f50453c9ca0879c2e37b9c97c92a7a58a06e823",
        "result": "direct-max-sequential-skills-pass-after-one-rework"
      }
    },
    "opencode-cli-openrouter-ox-alpha-max": {
      "model": "stealth/ox-alpha",
      "retiredOn": "2026-08-29",
      "retiredReason": "ox_alpha_family_is_retired",
      "qualificationEvidence": {
        "observedAt": "2026-08-23T20:22:53Z",
        "textSessionId": "ses_fcfb61251ffeZaYNH90MfmAjHf",
        "toolSessionId": "ses_fcfb5d5d0ffeWYbx1GSGONKeKS",
        "fallbackAxes": "provider=openrouter,harness=opencode-cli"
      }
    },
    "opencode-cli-opencode-go-ox-alpha-free-max": {
      "model": "ox-alpha-free",
      "retiredOn": "2026-08-29",
      "retiredReason": "ox_alpha_family_is_retired",
      "qualificationEvidence": {
        "observedAt": "2026-08-23T20:26:13Z",
        "textSessionId": "ses_fcfb31a2dffehvFmAJU0AuL9m2",
        "toolSessionId": "ses_fcfb2db5bffeHVGJSMWj9ryN7Q",
        "fallbackAxes": "provider=opencode-go,harness=opencode-cli"
      }
    },
    "dsh-openrouter-ox-alpha-max": {
      "model": "stealth/ox-alpha",
      "retiredOn": "2026-08-29",
      "retiredReason": "ox_alpha_family_is_retired",
      "qualificationEvidence": {
        "observedAt": "2026-08-23T20:12:54Z",
        "sessionId": "d46a0b32-d27b-488d-beec-adb0a1007b98",
        "containmentAuditId": "38999aea635a5c8e",
        "fallbackAxes": "provider=openrouter,harness=deepseek-harness"
      }
    },
    "dsh-opencode-go-ox-alpha-free-max": {
      "model": "ox-alpha-free",
      "retiredOn": "2026-08-29",
      "retiredReason": "ox_alpha_family_is_retired",
      "qualificationEvidence": {
        "observedAt": "2026-08-23T20:14:41Z",
        "sessionId": "955948ec-e7bd-4350-bbb0-9d0f5cbbc15b",
        "containmentAuditId": "361530c909bdd0a0",
        "fallbackAxes": "provider=opencode-go,harness=deepseek-harness"
      }
    }
  },
  "curatedMattSkills": {
    "codebase-design": "benchmark",
    "code-review": "adapt",
    "diagnosing-bugs": "benchmark",
    "wayfinder": "no_change"
  }
}
"##;

/// The manifest Root actually ships, read from the repository rather than from
/// the fixture above.
fn shipped_manifest() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/scalens/assets/capability-profiles.json");
    serde_json::from_slice(&fs::read(path).expect("shipped manifest"))
        .expect("shipped manifest is JSON")
}

fn manifest() -> Value {
    let mut manifest: Value =
        serde_json::from_str(PROPOSED_MANIFEST).expect("proposed manifest fixture is JSON");
    manifest["modelFamilies"] = shipped_manifest()["modelFamilies"].clone();
    manifest["harnessFamilies"] = shipped_manifest()["harnessFamilies"].clone();
    manifest
}

fn time(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("fixture timestamp")
        .with_timezone(&Utc)
}

#[test]
fn authorized_price_assumption_is_labelled_and_keeps_identity_expiry_and_quality() {
    use session_command_center_preview::worker::deepseek::{
        DIRECT_ENDPOINT, user_authorized_v4_parity,
    };
    let mut request = gateway_request("2026-09-09T14:00:00Z");
    request.requested_endpoint = DIRECT_ENDPOINT.into();
    request.evidence = Some(user_authorized_v4_parity());
    request.user_attestation = None;
    // The exact beta is retired: even the authorized basis inside its former
    // window selects Luna, while the record keeps its provenance label.
    let decision = admit_exact_beta(&request);
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    let recorded = decision.to_json().to_string();
    assert!(recorded.contains("user_authorized_assumption"));
    assert!(recorded.contains("provisional_not_vendor_proof_or_observed_charge"));
    let mut expired = request.clone();
    expired.now = time("2026-09-09T21:00:00Z");
    assert_eq!(
        admit_exact_beta(&expired).selected,
        SelectedCheapRoute::Luna
    );
    let mut retired = request.clone();
    retired.requested_model = "deepseek-v4-flash".into();
    assert_eq!(
        admit_exact_beta(&retired).selected,
        SelectedCheapRoute::Luna
    );
    request.evidence = None;
    assert_eq!(
        admit_exact_beta(&request).reason,
        "exact_beta_flash_is_retired"
    );
}

fn attestation() -> UserAttestation {
    UserAttestation {
        attested_at: time("2026-09-09T18:00:00Z"),
        input_equals_v4_flash: true,
        output_equals_v4_flash: true,
        cache_read_cheaper_than_v4_flash: true,
    }
}

/// A fully evidenced request against the endpoint the evidence describes.
fn gateway_request(now: &str) -> AdmissionRequest {
    AdmissionRequest {
        requested_route_id: routing::EXACT_BETA_ROUTE_ID.to_owned(),
        requested_model: routing::EXACT_BETA_MODEL.to_owned(),
        requested_endpoint: GATEWAY_ENDPOINT.to_owned(),
        requested_reasoning: routing::CHEAP_REASONING.to_owned(),
        now: time(now),
        endpoint_available: true,
        evidence: Some(gateway_beta_evidence()),
        user_attestation: Some(attestation()),
    }
}

fn rc7_harness() -> HarnessRecord {
    HarnessRecord {
        release: HARNESS_RELEASE.to_owned(),
        commit: HARNESS_COMMIT.to_owned(),
        dirty: false,
        qualified_routes: vec![
            "dsh-flash-native".to_owned(),
            routing::EXACT_BETA_ROUTE_ID.to_owned(),
        ],
    }
}

fn qualified_harness() -> HarnessRecord {
    HarnessRecord {
        release: "dsh-v0.1.0-rc.8".to_owned(),
        commit: "0f6ac3c1d4f8e2a7b6c5d4e3f2a1b0c9d8e7f6a5".to_owned(),
        dirty: false,
        qualified_routes: vec![routing::EXACT_BETA_ROUTE_ID.to_owned()],
    }
}

// ---------------------------------------------------------------------------
// D1: active catalog
// ---------------------------------------------------------------------------

#[test]
fn proposed_catalog_is_valid_and_free_of_retired_route_targets() {
    let manifest = manifest();
    profiles::validate_document(&manifest).expect("proposed catalog is structurally valid");

    let targets = manifest["modelTargets"].as_object().expect("targets");
    for (route_id, route) in manifest["routes"].as_object().expect("routes") {
        let target = &targets[route["modelTargetId"].as_str().expect("target id")];
        let model = target["model"].as_str().expect("model");
        assert!(
            routing::retired_model_identity(model).is_none(),
            "active route {route_id} still targets {model}"
        );
    }
    assert!(manifest.get("fallbackGroups").is_none());
}

#[test]
fn the_approved_substantive_primary_is_opus_high_and_the_cheap_branch_is_named() {
    let manifest = manifest();
    let policy = &manifest["workerRoutePolicy"];
    let targets = &manifest["modelTargets"];
    let identity = |route_id: &Value| {
        let route = &manifest["routes"][route_id.as_str().expect("route id")];
        let target = &targets[route["modelTargetId"].as_str().expect("target id")];
        (
            target["family"].as_str().expect("family").to_owned(),
            target["reasoning"].as_str().expect("reasoning").to_owned(),
        )
    };

    assert_eq!(manifest["defaultRoute"], policy["primaryRoute"]);
    assert_eq!(policy["primaryRoute"], policy["opusSubstantiveRoute"]);
    assert_eq!(policy["rootModel"], routing::ROOT_FAMILY);
    assert_eq!(
        identity(&policy["primaryRoute"]),
        (
            routing::OPUS_FAMILY.to_owned(),
            routing::OPUS_SUBSTANTIVE_REASONING.to_owned()
        )
    );
    assert_eq!(
        identity(&policy["opusConsequentialRoute"]),
        (
            routing::OPUS_FAMILY.to_owned(),
            routing::OPUS_CONSEQUENTIAL_REASONING.to_owned()
        )
    );
    assert_eq!(
        identity(&policy["cheapPrimaryRoute"]),
        (
            routing::LUNA_FAMILY.to_owned(),
            routing::CHEAP_REASONING.to_owned()
        )
    );
    // The retired exact beta no longer holds the secondary cheap slot.
    assert!(policy.get("cheapSecondaryRoute").is_none());

    // A cheap primary is a real product decision, not a free-form label.
    let mut cheap_luna_primary = manifest.clone();
    cheap_luna_primary["workerRoutePolicy"]["primaryRoute"] =
        Value::String(routing::LUNA_ROUTE_ID.to_owned());
    cheap_luna_primary["defaultRoute"] = Value::String(routing::LUNA_ROUTE_ID.to_owned());
    assert!(profiles::validate_document(&cheap_luna_primary).is_err());

    // The cheap branch may be raised to the approved primary but never
    // pointed at some third identity.
    let mut raised = manifest.clone();
    raised["workerRoutePolicy"]["cheapPrimaryRoute"] =
        Value::String("claude-code-opus-high".to_owned());
    profiles::validate_document(&raised).expect("a cheap slot may be raised to the primary");

    let mut diverted = manifest.clone();
    diverted["workerRoutePolicy"]["cheapPrimaryRoute"] =
        Value::String("opencode-zen-muse-spark-free-xhigh".to_owned());
    let error = profiles::validate_document(&diverted).expect_err("third cheap identity");
    assert!(error.to_string().contains("cheapPrimaryRoute"));

    let mut unnamed = manifest.clone();
    let policy = unnamed["workerRoutePolicy"]
        .as_object_mut()
        .expect("policy");
    policy.remove("cheapPrimaryRoute");
    policy.remove("cheapSecondaryRoute");
    let error = profiles::validate_document(&unnamed).expect_err("unnamed cheap branch");
    assert!(error.to_string().contains("name the cheap branch"));

    // The Opus routes bind the Opus family; an Opus route still bound to the
    // retired Opus 5 is refused.
    assert_eq!(routing::OPUS_FAMILY, "opus");
    let mut opus_5_primary = manifest.clone();
    opus_5_primary["modelTargets"]["anthropic-opus-5-high"]["model"] =
        Value::String("claude-opus-5".to_owned());
    let error = profiles::validate_document(&opus_5_primary).expect_err("Opus 5 primary");
    assert!(error.to_string().contains("opus_5_is_replaced_by_opus_5_5"));
}

/// The secondary cheap slot belonged to the retired exact beta.  It is dead
/// surface: any value, including `null`, is refused by name.
#[test]
fn the_retired_cheap_secondary_slot_is_refused() {
    let mut manifest = shipped_manifest();
    manifest["workerRoutePolicy"]["cheapSecondaryRoute"] = Value::Null;
    let error = profiles::validate_document(&manifest).expect_err("retired cheap secondary slot");
    assert!(
        error.to_string().contains("cheapSecondaryRoute is retired"),
        "{error}"
    );
}

/// The same promotion an external reviewer applies to a legacy Luna-primary
/// catalog: move the cheap slot aside, install Opus/high as the primary and
/// default route and name the Root model.  The one validator accepts it, and
/// it is a no-op on the already-corrected catalog.
#[test]
fn promoting_a_legacy_luna_primary_to_opus_high_validates() {
    for mut manifest in [manifest(), legacy_luna_primary_manifest()] {
        let opus = manifest["workerRoutePolicy"]["opusSubstantiveRoute"].clone();
        assert!(opus.is_string());
        manifest["workerRoutePolicy"]["cheapPrimaryRoute"] =
            manifest["workerRoutePolicy"]["primaryRoute"].clone();
        manifest["workerRoutePolicy"]["primaryRoute"] = opus.clone();
        manifest["defaultRoute"] = opus;
        manifest["workerRoutePolicy"]["rootModel"] = json!(routing::ROOT_FAMILY);
        profiles::validate_document(&manifest).expect("Opus/high is an admissible primary");
    }
}

/// The shape the catalog had before this correction: Luna primary and no named
/// cheap branch.  Its former `secondaryRoute`, the exact beta, is retired and
/// no longer an active route, so the legacy shape carries none.
fn legacy_luna_primary_manifest() -> Value {
    let mut manifest = manifest();
    manifest["defaultRoute"] = json!(routing::LUNA_ROUTE_ID);
    let policy = manifest["workerRoutePolicy"]
        .as_object_mut()
        .expect("policy");
    policy.remove("rootModel");
    policy.remove("cheapPrimaryRoute");
    policy.remove("cheapSecondaryRoute");
    policy.insert("primaryRoute".to_owned(), json!(routing::LUNA_ROUTE_ID));
    manifest
}

#[test]
fn the_dedicated_opus_profile_requires_only_its_applicable_skill() {
    let manifest = manifest();
    let profile = &manifest["capabilityProfiles"]["scalens-worker"];
    assert_eq!(profile["requiredSkills"], json!(["orch-worker"]));
    assert_eq!(profile["applicableSkills"], json!(["orch-worker"]));
    assert_eq!(profile["primaryCheckoutWrites"], json!(false));

    // Both Opus routes share it and no other model may borrow it.
    let mut borrowed = manifest.clone();
    borrowed["routes"]["codex-luna-max"]["capabilityProfileId"] =
        Value::String("scalens-worker".to_owned());
    let error = profiles::validate_document(&borrowed).expect_err("borrowed profile");
    assert!(error.to_string().contains("borrows the dedicated Opus"));
}

#[test]
fn a_reinserted_retired_target_is_refused_by_the_one_validator() {
    for model in ["deepseek-v4-flash", "stealth/ox-alpha", "ox-alpha-free"] {
        let mut manifest = manifest();
        manifest["modelTargets"]["openai-luna-max"]["model"] = Value::String(model.to_owned());
        let error = profiles::validate_document(&manifest).expect_err("retired target");
        assert!(
            error.to_string().contains("retired model identity"),
            "{model}: {error}"
        );
    }
}

#[test]
fn an_unqualified_route_may_never_be_selectable() {
    let mut selectable = manifest();
    selectable["routes"]["codex-luna-isolated-write"]["selectionEnabled"] = Value::Bool(true);
    let error = profiles::validate_document(&selectable).expect_err("unproven selection");
    assert!(
        error
            .to_string()
            .contains("selectable without qualification")
    );

    let mut missing = manifest();
    missing["routes"]["codex-luna-max"]
        .as_object_mut()
        .expect("route")
        .remove("selectionEnabled");
    let error = profiles::validate_document(&missing).expect_err("implicit selection");
    assert!(error.to_string().contains("boolean selectionEnabled"));
}

#[test]
fn retired_evidence_is_preserved_but_never_dispatchable() {
    let manifest = manifest();
    let retired = manifest["retiredRouteEvidence"]
        .as_object()
        .expect("retired archive");
    for route_id in [
        "dsh-pro-native",
        "dsh-pro-code",
        "dsh-flash-native",
        "dsh-flash-beta-native",
        "opencode-cli-openrouter-ox-alpha-max",
        "dsh-openrouter-ox-alpha-max",
    ] {
        assert!(
            retired.contains_key(route_id),
            "{route_id} evidence is lost"
        );
        assert!(manifest["routes"].get(route_id).is_none());
    }
    // Hash-domain identifiers keep their exact shape.
    assert_eq!(
        retired["dsh-flash-native"]["qualificationEvidence"]["acceptedSessionSha256"],
        "85fa7e94efc684ce24ca328bd3a75f3235429621239ce4e4f80c901b0dfc584b"
    );

    let mut revived = manifest.clone();
    let record = retired["dsh-flash-native"].clone();
    revived["routes"]["dsh-flash-native"] = record;
    assert!(profiles::validate_document(&revived).is_err());

    let mut truncated = manifest;
    truncated["retiredRouteEvidence"]["dsh-flash-native"]["qualificationEvidence"]["acceptedSessionSha256"] =
        Value::String("85fa7e94".to_owned());
    let error = profiles::validate_document(&truncated).expect_err("digest must stay whole");
    assert!(error.to_string().contains("SHA-256 digest"));
}

/// What a dispatch observed for `family`.  The release is deliberately one no
/// manifest names: the identity takes whatever the installed CLI reports.
fn observed(family: &str) -> Seal {
    Seal {
        family: family.to_owned(),
        release: "7.7.7".to_owned(),
        sha256: "f".repeat(64),
    }
}

#[test]
fn the_catalog_and_the_brief_agree_on_every_route_identity() {
    let manifest = manifest();
    let claude = observed("claude-code");
    let opus =
        brief::route_identity(&manifest, "claude-code-opus-xhigh", &claude).expect("opus identity");
    assert_eq!(opus.model, latest(routing::OPUS_FAMILY));
    assert_eq!(opus.reasoning, routing::OPUS_CONSEQUENTIAL_REASONING);
    assert_eq!(opus.provider, "anthropic");
    assert_eq!(opus.harness, "claude-code");
    assert_eq!(opus.harness_release, claude.release);

    let substantive =
        brief::route_identity(&manifest, "claude-code-opus-high", &claude).expect("opus identity");
    assert_eq!(substantive.reasoning, routing::OPUS_SUBSTANTIVE_REASONING);

    let luna = brief::route_identity(&manifest, routing::LUNA_ROUTE_ID, &observed("codex-cli"))
        .expect("luna identity");
    assert_eq!(luna.model, latest(routing::LUNA_FAMILY));
    assert_eq!(luna.reasoning, routing::CHEAP_REASONING);
    assert_eq!(luna.harness, "codex-cli");

    // An observation of another family never becomes this route's identity.
    let error = brief::route_identity(&manifest, "claude-code-opus-xhigh", &observed("codex-cli"))
        .expect_err("another family's observation");
    assert!(error.to_string().contains("not the observed codex-cli"));

    // The retired beta and the unqualified write route stay unusable for a
    // new dispatch.
    assert!(brief::route_identity(&manifest, "dsh-flash-beta-native", &claude).is_err());
    assert!(
        brief::route_identity(
            &manifest,
            "codex-luna-isolated-write",
            &observed("codex-cli")
        )
        .is_err()
    );
}

#[test]
fn a_new_selection_still_requires_an_explicit_true_flag() {
    let production = manifest();
    let claude = observed("claude-code");
    assert!(brief::route_identity(&production, "claude-code-opus-xhigh", &claude).is_ok());

    let mut missing = production.clone();
    missing["routes"]["claude-code-opus-xhigh"]
        .as_object_mut()
        .expect("route")
        .remove("selectionEnabled");
    assert!(brief::route_identity(&missing, "claude-code-opus-xhigh", &claude).is_err());

    let mut malformed = production;
    malformed["routes"]["claude-code-opus-xhigh"]["selectionEnabled"] =
        Value::String("yes".to_owned());
    assert!(brief::route_identity(&malformed, "claude-code-opus-xhigh", &claude).is_err());
}

// ---------------------------------------------------------------------------
// D2: selection policy
// ---------------------------------------------------------------------------

fn selection(
    work_class: routing::WorkClass,
    offer: Option<routing::CheapRouteOffer>,
) -> routing::Selection {
    routing::select(&routing::SelectionRequest {
        work_class,
        cheap_route: offer,
        stated_untested_threat: false,
    })
}

#[test]
fn every_work_class_binds_one_exact_identity_and_effort() {
    let expected = [
        (
            routing::WorkClass::Orchestration,
            routing::Executor::Root,
            Some(latest(routing::ROOT_FAMILY)),
            Some("high"),
        ),
        (
            routing::WorkClass::Substantive,
            routing::Executor::Opus,
            Some(latest(routing::OPUS_FAMILY)),
            Some("high"),
        ),
        (
            routing::WorkClass::Financial,
            routing::Executor::Opus,
            Some(latest(routing::OPUS_FAMILY)),
            Some("xhigh"),
        ),
        (
            routing::WorkClass::Recovery,
            routing::Executor::Opus,
            Some(latest(routing::OPUS_FAMILY)),
            Some("xhigh"),
        ),
        (
            routing::WorkClass::ComplexCode,
            routing::Executor::Opus,
            Some(latest(routing::OPUS_FAMILY)),
            Some("xhigh"),
        ),
        (
            routing::WorkClass::Mechanical,
            routing::Executor::RootRust,
            None,
            None,
        ),
        (
            routing::WorkClass::SimpleChecked,
            routing::Executor::Luna,
            Some(latest(routing::LUNA_FAMILY)),
            Some("max"),
        ),
    ];
    for (work_class, executor, model, reasoning) in expected {
        let selection = selection(work_class, None);
        assert_eq!(selection.executor, executor, "{work_class:?}");
        assert_eq!(selection.model.as_deref(), model, "{work_class:?}");
        assert_eq!(selection.reasoning.as_deref(), reasoning, "{work_class:?}");
        assert!(!selection.peer_review_required);
    }
}

#[test]
fn max_effort_is_reserved_for_the_cheap_identity() {
    for work_class in [
        routing::WorkClass::Orchestration,
        routing::WorkClass::Substantive,
        routing::WorkClass::Financial,
        routing::WorkClass::Recovery,
        routing::WorkClass::ComplexCode,
    ] {
        assert_ne!(
            selection(work_class, None).reasoning.as_deref(),
            Some(routing::CHEAP_REASONING),
            "{work_class:?} must not request max"
        );
    }
}

#[test]
fn a_cheap_offer_never_lowers_consequential_quality() {
    let offer = routing::CheapRouteOffer {
        route_id: routing::EXACT_BETA_ROUTE_ID.to_owned(),
        model: routing::EXACT_BETA_MODEL.to_owned(),
        reasoning: routing::CHEAP_REASONING.to_owned(),
        preferred: true,
        reason: "exact_endpoint_and_model_evidence_in_a_confirmed_cheaper_window".to_owned(),
    };
    for work_class in [
        routing::WorkClass::Financial,
        routing::WorkClass::Recovery,
        routing::WorkClass::ComplexCode,
    ] {
        let selection = selection(work_class, Some(offer.clone()));
        assert_eq!(selection.executor, routing::Executor::Opus);
        assert_eq!(
            selection.reasoning.as_deref(),
            Some(routing::OPUS_CONSEQUENTIAL_REASONING)
        );
        assert_eq!(
            selection.quality_floor,
            routing::QualityFloor::Consequential
        );
        assert_eq!(
            selection.rejected[0].reason,
            "financial_quality_is_never_lowered_for_price"
        );
    }
}

#[test]
fn a_cheap_offer_that_is_not_the_exact_identity_falls_back_to_luna() {
    // Anything naming the retired exact beta, by route or by model, is
    // rejected as retired; any other inexact identity as not exact.
    let cases = [
        (
            "dsh-flash-native",
            "deepseek-v4-flash",
            "max",
            "cheap_route_identity_is_not_exact",
        ),
        (
            "dsh-flash-beta-native",
            "deepseek-v4-flash",
            "max",
            "exact_beta_flash_is_retired",
        ),
        (
            "dsh-flash-beta-native",
            routing::EXACT_BETA_MODEL,
            "high",
            "exact_beta_flash_is_retired",
        ),
        (
            "some-other-route",
            routing::EXACT_BETA_MODEL,
            "max",
            "exact_beta_flash_is_retired",
        ),
        (
            routing::LUNA_ROUTE_ID,
            latest(routing::LUNA_FAMILY),
            "high",
            "cheap_route_identity_is_not_exact",
        ),
        (
            "codex-luna-isolated-write",
            latest(routing::LUNA_FAMILY),
            "max",
            "cheap_route_identity_is_not_exact",
        ),
    ];
    for (route_id, model, reasoning, reason) in cases {
        let selection = selection(
            routing::WorkClass::SimpleChecked,
            Some(routing::CheapRouteOffer {
                route_id: route_id.to_owned(),
                model: model.to_owned(),
                reasoning: reasoning.to_owned(),
                preferred: true,
                reason: "claimed_preferred".to_owned(),
            }),
        );
        assert_eq!(selection.executor, routing::Executor::Luna, "{route_id}");
        assert_eq!(selection.rejected[0].reason, reason, "{route_id} {model}");
    }
}

#[test]
fn peer_review_is_added_only_for_a_stated_untested_threat() {
    let quiet = routing::select(&routing::SelectionRequest {
        work_class: routing::WorkClass::ComplexCode,
        cheap_route: None,
        stated_untested_threat: false,
    });
    let threatened = routing::select(&routing::SelectionRequest {
        work_class: routing::WorkClass::ComplexCode,
        cheap_route: None,
        stated_untested_threat: true,
    });
    assert!(!quiet.peer_review_required);
    assert!(threatened.peer_review_required);
}

#[test]
fn unknown_work_classes_and_retired_models_fail_closed() {
    assert!(routing::WorkClass::parse("cheap").is_err());
    assert!(routing::WorkClass::parse("simple_checked").is_ok());
    assert!(routing::assert_dispatchable_model("deepseek-v4-pro").is_err());
    assert!(routing::assert_dispatchable_model("stealth/ox-alpha").is_err());
    // The whole Ox Alpha family stays retired, whatever the provider prefix.
    for ox in [
        "openrouter/ox-alpha-2",
        "opencode-go/ox-alpha-free",
        "ox-alpha",
    ] {
        assert_eq!(
            routing::retired_model_identity(ox),
            Some("ox_alpha_family_is_retired"),
            "{ox}"
        );
    }
    // The exact beta expired on 2026-09-10; the reviewer Flash identity is a
    // different, current model.
    assert!(routing::assert_dispatchable_model(routing::EXACT_BETA_MODEL).is_err());
    assert!(routing::assert_dispatchable_model(latest(routing::REVIEW_DEEPSEEK_FAMILY)).is_ok());
    assert!(routing::assert_dispatchable_model(latest(routing::OPUS_FAMILY)).is_ok());
    // Opus 5 is fully replaced by Opus 5.5: any new dispatch naming it is
    // refused, and the exact match never catches its successor.
    assert_eq!(
        routing::retired_model_identity("claude-opus-5"),
        Some("opus_5_is_replaced_by_opus_5_5")
    );
    assert!(routing::assert_dispatchable_model("claude-opus-5").is_err());
    assert!(routing::retired_model_identity("claude-opus-5-5").is_none());
}

// ---------------------------------------------------------------------------
// D2: billing evidence, time boundaries and admission expiry
//
// The exact beta expired on 2026-09-10 and is retired.  Every scenario below
// used to exercise one admission rule; each now selects Luna as
// `exact_beta_flash_is_retired`, while the recorded price basis, window and
// expiries stay labelled exactly as before.
// ---------------------------------------------------------------------------

#[test]
fn a_confirmed_cheap_window_with_exact_evidence_no_longer_admits_the_retired_beta() {
    // 2026-09-09 is a Wednesday, so 12:00 UTC is outside both peak intervals.
    let decision = admit_exact_beta(&gateway_request("2026-09-09T12:00:00Z"));
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(decision.window, PriceWindow::OffPeak);
    assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    assert_eq!(
        decision.price_basis.provenance,
        PriceProvenance::VendorGatewayEvidence
    );
    assert_eq!(
        decision.price_basis.input_micro_usd_per_million,
        Some(220_000)
    );
    assert_eq!(
        decision.price_basis.output_micro_usd_per_million,
        Some(660_000)
    );
    assert_eq!(
        decision.price_basis.cache_read_micro_usd_per_million,
        Some(7_000)
    );
    assert_eq!(decision.price_basis.observed_charge_micro_usd, None);
    assert_eq!(
        decision.price_basis.document_sha256.as_deref(),
        Some(GATEWAY_EVIDENCE_SHA256)
    );
    assert!(
        decision
            .notes
            .contains(&"user_attestation_is_recorded_separately_from_vendor_evidence")
    );
}

#[test]
fn an_expensive_hour_and_the_transition_guard_band_choose_luna() {
    let cases = [
        ("2026-09-09T01:00:00Z", PriceWindow::Peak),
        ("2026-09-09T03:59:59Z", PriceWindow::Peak),
        ("2026-09-09T06:30:00Z", PriceWindow::Peak),
        ("2026-09-09T00:59:00Z", PriceWindow::TransitionGuardBand),
        ("2026-09-09T05:58:00Z", PriceWindow::TransitionGuardBand),
        // The interval is half-open: the instant a peak ends is off-peak, and
        // it still does not admit the retired beta.
        ("2026-09-09T04:00:00Z", PriceWindow::OffPeak),
    ];
    for (now, window) in cases {
        let decision = admit_exact_beta(&gateway_request(now));
        assert_eq!(decision.selected, SelectedCheapRoute::Luna, "{now}");
        assert_eq!(decision.window, window, "{now}");
        assert_eq!(decision.reason, "exact_beta_flash_is_retired", "{now}");
    }
}

#[test]
fn the_published_schedule_is_weekday_only_and_never_extrapolated() {
    let windows = gateway_beta_evidence().peak_windows;
    // Saturday 02:00 UTC is off-peak for a weekday-only schedule.
    assert_eq!(
        price_window(time("2026-09-12T02:00:00Z"), &windows, 300),
        PriceWindow::OffPeak
    );
    assert_eq!(
        price_window(time("2026-09-11T02:00:00Z"), &windows, 300),
        PriceWindow::Peak
    );
    // An endpoint with no published schedule stays unknown.
    assert_eq!(
        price_window(time("2026-09-09T12:00:00Z"), &[], 300),
        PriceWindow::Unknown
    );
}

#[test]
fn the_admission_deadline_stays_recorded_and_no_instant_admits_the_retired_beta() {
    let before = admit_exact_beta(&gateway_request("2026-09-09T20:59:59Z"));
    let at = admit_exact_beta(&gateway_request("2026-09-09T21:00:00Z"));
    let after = admit_exact_beta(&gateway_request("2026-09-09T21:00:01Z"));
    for decision in [&before, &at, &after] {
        assert_eq!(decision.selected, SelectedCheapRoute::Luna);
        assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    }
    // The administrative cutoff governs because it precedes the Gateway
    // deprecation instant, and both stay visible.
    assert_eq!(at.governing_expiry, at.administrative_expiry);
    assert_eq!(
        at.evidence_expiry.expect("gateway deprecation"),
        time("2026-09-10T00:00:00Z")
    );
}

#[test]
fn gateway_evidence_never_prices_the_direct_deepseek_endpoint() {
    let mut request = gateway_request("2026-09-09T12:00:00Z");
    request.requested_endpoint = DIRECT_ENDPOINT.to_owned();
    let decision = admit_exact_beta(&request);
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    // The recorded basis stays the Gateway document; it is never relabelled
    // as a direct endpoint tariff.
    assert_eq!(
        decision.price_basis.provenance,
        PriceProvenance::VendorGatewayEvidence
    );
    assert_eq!(
        decision.price_basis.endpoint.as_deref(),
        Some(GATEWAY_ENDPOINT)
    );
}

#[test]
fn unknown_price_stale_evidence_and_a_dead_endpoint_choose_luna() {
    let mut unknown = gateway_request("2026-09-09T12:00:00Z");
    unknown.evidence = None;

    let mut priceless = gateway_request("2026-09-09T12:00:00Z");
    priceless
        .evidence
        .as_mut()
        .expect("evidence")
        .input_micro_usd_per_million = None;

    let mut stale = gateway_request("2026-09-09T12:00:00Z");
    stale.evidence.as_mut().expect("evidence").observed_at = time("2026-09-01T00:00:00Z");

    let mut unavailable = gateway_request("2026-09-09T12:00:00Z");
    unavailable.endpoint_available = false;

    for request in [unknown, priceless, stale, unavailable] {
        let decision = admit_exact_beta(&request);
        assert_eq!(decision.selected, SelectedCheapRoute::Luna);
        assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    }

    let mut scheduleless = gateway_request("2026-09-09T12:00:00Z");
    scheduleless
        .evidence
        .as_mut()
        .expect("evidence")
        .peak_windows = Vec::new();
    let decision = admit_exact_beta(&scheduleless);
    assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    assert_eq!(decision.window, PriceWindow::Unknown);
}

#[test]
fn a_v4_identity_is_never_a_successor_of_the_beta() {
    let mut request = gateway_request("2026-09-09T12:00:00Z");
    request.requested_model = "deepseek-v4-flash".to_owned();
    let decision = admit_exact_beta(&request);
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(
        decision.reason,
        "retired_model_identity_is_never_a_successor"
    );

    let mut wrong_model_evidence = gateway_request("2026-09-09T12:00:00Z");
    wrong_model_evidence
        .evidence
        .as_mut()
        .expect("evidence")
        .model = "deepseek-v4-flash".to_owned();
    assert_eq!(
        admit_exact_beta(&wrong_model_evidence).reason,
        "exact_beta_flash_is_retired"
    );
}

#[test]
fn user_attestation_alone_is_labelled_and_never_authorizes_the_paid_route() {
    let mut request = gateway_request("2026-09-09T12:00:00Z");
    request.evidence = None;
    let decision = admit_exact_beta(&request);
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(decision.reason, "exact_beta_flash_is_retired");
    assert_eq!(
        decision.price_basis.provenance,
        PriceProvenance::UserAttestation
    );
    assert!(decision.price_basis.cache_read_is_upper_estimate);
    assert_eq!(
        decision.price_basis.cache_read_micro_usd_per_million,
        Some(7_000)
    );
    assert_eq!(decision.price_basis.observed_charge_micro_usd, None);
    assert!(
        decision
            .notes
            .contains(&"cache_read_price_is_a_conservative_upper_estimate_not_a_charge")
    );

    // A conservative upper estimate presented as evidence is still refused.
    let mut estimated = gateway_request("2026-09-09T12:00:00Z");
    estimated.evidence = Some(TariffEvidence {
        provenance: PriceProvenance::ConservativeUpperEstimate,
        ..gateway_beta_evidence()
    });
    assert_eq!(
        admit_exact_beta(&estimated).reason,
        "exact_beta_flash_is_retired"
    );
}

// ---------------------------------------------------------------------------
// D2 and D4: harness qualification and the end-to-end cheap branch
// ---------------------------------------------------------------------------

#[test]
fn the_current_dirty_harness_and_the_rc7_proof_cannot_qualify_the_beta() {
    assert_eq!(
        harness_admission(&current_beta_harness(), routing::EXACT_BETA_ROUTE_ID),
        Err("harness_source_is_dirty")
    );
    assert_eq!(
        harness_admission(&rc7_harness(), routing::EXACT_BETA_ROUTE_ID),
        Err("rc7_qualification_does_not_cover_the_exact_beta")
    );
    // This predicate judges the artifact only.  The retired identity is
    // refused before it is ever consulted, as the dispatch test below shows.
    assert_eq!(
        harness_admission(&qualified_harness(), routing::EXACT_BETA_ROUTE_ID),
        Ok(())
    );
    // A Harness that has never qualified this route is refused as well.
    let mut other = qualified_harness();
    other.qualified_routes = vec!["dsh-flash-native".to_owned()];
    assert_eq!(
        harness_admission(&other, routing::EXACT_BETA_ROUTE_ID),
        Err("route_is_not_qualified_on_this_harness")
    );
}

#[test]
fn simple_work_stays_on_luna_with_the_current_harness() {
    let decision = admit_exact_beta(&gateway_request("2026-09-09T12:00:00Z"));
    let offer = cheap_route_offer(&decision, &current_beta_harness());
    assert!(!offer.preferred);
    assert_eq!(offer.reason, "exact_beta_flash_is_retired");

    let selection = selection(routing::WorkClass::SimpleChecked, Some(offer));
    assert_eq!(selection.executor, routing::Executor::Luna);
    assert_eq!(selection.route_id.as_deref(), Some(routing::LUNA_ROUTE_ID));
    assert_eq!(selection.rejected[0].reason, "exact_beta_flash_is_retired");
}

#[test]
fn simple_work_never_uses_the_retired_beta_even_with_price_and_harness() {
    let decision = admit_exact_beta(&gateway_request("2026-09-09T12:00:00Z"));
    let offer = cheap_route_offer(&decision, &qualified_harness());
    assert!(!offer.preferred);

    // Neither the recorded offer nor a forged preferred one is ever used.
    let mut forged = offer.clone();
    forged.preferred = true;
    for offer in [offer, forged] {
        let selection = selection(routing::WorkClass::SimpleChecked, Some(offer));
        assert_eq!(selection.executor, routing::Executor::Luna);
        assert_eq!(selection.route_id.as_deref(), Some(routing::LUNA_ROUTE_ID));
        assert_eq!(
            selection.model.as_deref(),
            Some(latest(routing::LUNA_FAMILY))
        );
        assert_eq!(
            selection.reasoning.as_deref(),
            Some(routing::CHEAP_REASONING)
        );
        assert_eq!(selection.rejected.len(), 1);
        assert_eq!(selection.rejected[0].route_id, routing::EXACT_BETA_ROUTE_ID);
        assert_eq!(selection.rejected[0].reason, "exact_beta_flash_is_retired");
    }
}

#[test]
fn no_admission_however_current_reaches_the_provider_for_the_retired_beta() {
    let pinned = || {
        let mut request = DispatchRequest::with_defaults(
            "/Users/mshkurat/.dsh/worker-cells/test/workspace",
            "/Users/mshkurat/repos/scalens",
        );
        request.route = Route::FlashBeta;
        request.task = Some("bounded beta probe".to_owned());
        request.harness_qualification = Some(qualified_harness());
        request.expected_harness_commit = qualified_harness().commit;
        request.beta_patch = Some(std::path::PathBuf::from(
            "/Users/mshkurat/repos/scalens/scripts/deepseek-harness-beta-flat.patch.yml",
        ));
        request.beta_patch_sha256 = Some("c".repeat(64));
        request
    };
    let cheap_hour = time("2026-09-09T12:00:00Z");
    let retired = |label: &str, request: &DispatchRequest, now| {
        let error = dispatch_admission_at(request, now).expect_err(label);
        assert!(
            error
                .message()
                .contains("exact_beta_flash_expired_2026_09_10"),
            "{label}: {error}"
        );
    };

    // The artifact proves what would run, never what it costs, and the
    // retired identity is refused before either is consulted.
    retired("no billing evidence", &pinned(), cheap_hour);

    // Fresh, matching direct evidence in a formerly cheap window no longer
    // admits the route.
    let mut admitted = pinned();
    let mut direct_fixture = gateway_request("2026-09-09T12:00:00Z");
    direct_fixture.requested_endpoint = DIRECT_ENDPOINT.into();
    let evidence = direct_fixture.evidence.as_mut().unwrap();
    evidence.endpoint = DIRECT_ENDPOINT.into();
    evidence.provenance = PriceProvenance::VendorDirectEvidence;
    evidence.source = "https://fixture.invalid/direct-pricing".into();
    admitted.beta_admission = Some(direct_fixture);
    retired("current direct admission", &admitted, cheap_hour);

    // The same admission replayed later is refused the same way.
    retired(
        "replayed admission",
        &admitted,
        time("2026-09-09T14:00:00Z"),
    );

    // A peak hour, an expired window and a mismatched endpoint each refuse.
    for (label, now, admission) in [
        (
            "peak hour",
            time("2026-09-09T02:00:00Z"),
            gateway_request("2026-09-09T02:00:00Z"),
        ),
        (
            "after the deadline",
            time("2026-09-09T21:00:00Z"),
            gateway_request("2026-09-09T21:00:00Z"),
        ),
        ("wrong endpoint", cheap_hour, {
            let mut request = gateway_request("2026-09-09T12:00:00Z");
            request.requested_endpoint = DIRECT_ENDPOINT.to_owned();
            request
        }),
        ("dead endpoint", cheap_hour, {
            let mut request = gateway_request("2026-09-09T12:00:00Z");
            request.endpoint_available = false;
            request
        }),
        ("unknown price", cheap_hour, {
            let mut request = gateway_request("2026-09-09T12:00:00Z");
            request.evidence = None;
            request
        }),
    ] {
        let mut refused = pinned();
        refused.beta_admission = Some(admission);
        retired(label, &refused, now);
    }

    // An admission for another identity never authorizes this dispatch.
    let mut foreign = pinned();
    let mut other = gateway_request("2026-09-09T12:00:00Z");
    other.requested_model = latest(routing::LUNA_FAMILY).to_owned();
    foreign.beta_admission = Some(other);
    retired("foreign admission", &foreign, cheap_hour);

    // The wall-clock entry point refuses the same request at any hour.
    let error = dispatch_admission(&pinned()).expect_err("wall clock");
    assert!(
        error
            .message()
            .contains("exact_beta_flash_expired_2026_09_10")
    );
}

#[test]
fn the_decision_record_is_explainable_json() {
    let record = admit_exact_beta(&gateway_request("2026-09-09T02:00:00Z")).to_json();
    assert_eq!(record["selected_route_id"], routing::LUNA_ROUTE_ID);
    assert_eq!(record["reason"], "exact_beta_flash_is_retired");
    assert_eq!(record["price_window"], "peak");
    assert_eq!(
        record["price_basis"]["provenance"],
        "vendor_gateway_evidence"
    );
    assert_eq!(
        record["price_basis"]["observed_charge_micro_usd"],
        Value::Null
    );
    assert_eq!(record["administrative_expiry"], "2026-09-09T21:00:00+00:00");
    assert_eq!(record["governing_expiry"], "2026-09-09T21:00:00+00:00");
}

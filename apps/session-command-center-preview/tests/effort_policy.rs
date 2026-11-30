use std::fs;

use serde_json::{Value, json};
use session_command_center_preview::learning::{CardRequest, LearningCycle};
use session_command_center_preview::models::{self, Registry};
use session_command_center_preview::opus::claude::{
    ClaudePreflight, ClaudeRequest, ClaudeResponse,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::policy::{self, EffortContext, EffortInput, EffortLevel};
use session_command_center_preview::opus::profile::ProfileStore;
use session_command_center_preview::profiles;
use session_command_center_preview::routing::{self, CheapRouteOffer, SelectionRequest, WorkClass};

fn shipped_manifest() -> Value {
    serde_json::from_str(models::SHIPPED_MANIFEST).expect("shipped manifest JSON")
}

fn scratch() -> tempfile::TempDir {
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&target).expect("target directory");
    tempfile::tempdir_in(target).expect("temporary store")
}

#[test]
fn shipped_manifest_has_a_valid_tier_for_every_family() {
    let manifest = shipped_manifest();
    profiles::validate_document(&manifest).expect("shipped manifest");
    assert_eq!(
        manifest["routes"][routing::REVIEW_LUNA_MAX_ROUTE_ID]["modelTargetId"],
        "openai-luna-max"
    );
    let registry = Registry::from_manifest(&manifest).expect("model registry");
    for family in registry.families() {
        let tier = registry.effort_tier(family.name()).expect("family tier");
        assert!(tier.allowed().contains(&tier.default().to_owned()));
        assert_eq!(
            family.effort_tier_name(),
            if [models::OPUS, models::FABLE, models::ASTRA, "neon"].contains(&family.name()) {
                "strong"
            } else if family.name() == models::SOL {
                "adaptive"
            } else {
                "cheap"
            }
        );
    }
    assert!(registry.effort_tier("absent").is_none());
    assert!(
        registry
            .effort_tier(models::OPUS)
            .unwrap()
            .max_requires_explicit_user_request()
    );
}

#[test]
fn tier_validation_names_the_family_or_route() {
    let refused = |edit: fn(&mut Value), expected: &str| {
        let mut manifest = shipped_manifest();
        edit(&mut manifest);
        let error = profiles::validate_document(&manifest).expect_err("invalid effort policy");
        assert!(error.to_string().contains(expected), "{error}");
    };
    refused(
        |manifest| manifest["modelFamilies"]["opus"]["effortTier"] = json!("unknown"),
        "modelFamilies.opus.effortTier unknown",
    );
    refused(
        |manifest| manifest["effortTiers"]["strong"]["default"] = json!("low"),
        "effortTiers.strong.default low",
    );
    refused(
        |manifest| manifest["modelTargets"]["openai-luna-6-high"]["reasoning"] = json!("medium"),
        "route codex-luna-6-review-high reasoning medium",
    );
    refused(
        |manifest| manifest["modelTargets"]["anthropic-opus-5-xhigh"]["reasoning"] = json!("max"),
        "route claude-code-opus-xhigh cannot use max",
    );
}

#[test]
fn independent_review_defaults_to_max_and_accepts_exact_high_offer() {
    let select = |cheap_route| {
        routing::select(&SelectionRequest {
            work_class: WorkClass::IndependentReview,
            cheap_route,
            stated_untested_threat: false,
        })
    };
    let default = select(None);
    assert_eq!(
        default.route_id.as_deref(),
        Some(routing::REVIEW_LUNA_MAX_ROUTE_ID)
    );
    assert_eq!(default.reasoning.as_deref(), Some("max"));
    let high = select(Some(CheapRouteOffer {
        route_id: routing::REVIEW_LUNA_ROUTE_ID.to_owned(),
        model: models::latest(models::LUNA).to_owned(),
        reasoning: "high".to_owned(),
        preferred: true,
        reason: "explicit_review_request".to_owned(),
    }));
    assert_eq!(
        high.route_id.as_deref(),
        Some(routing::REVIEW_LUNA_ROUTE_ID)
    );
    assert_eq!(high.reasoning.as_deref(), Some("high"));
    assert!(high.rejected.is_empty());
}

#[test]
fn explicit_efforts_are_exact_for_complex_and_mechanical_tasks() {
    let contexts = [
        EffortContext {
            task: "Redesign the complex recovery architecture".repeat(400),
            acceptance_criteria: vec!["criterion".to_owned(); 11],
            profile_sample_size: 12,
            profile_recommendation: Some("prefer_sol_unless_independent_view_is_valuable".into()),
            ..EffortContext::default()
        },
        EffortContext {
            task: "Исправь одну опечатку.".into(),
            profile_sample_size: 12,
            profile_recommendation: Some("prefer_sol_unless_independent_view_is_valuable".into()),
            ..EffortContext::default()
        },
    ];
    for context in contexts {
        for (requested, expected) in [
            (EffortInput::Medium, EffortLevel::Medium),
            (EffortInput::High, EffortLevel::High),
            (EffortInput::Xhigh, EffortLevel::Xhigh),
            (EffortInput::Max, EffortLevel::Max),
        ] {
            assert_eq!(
                policy::resolve_effort(requested, &context).unwrap(),
                expected
            );
        }
    }
}

#[test]
fn auto_ignores_plain_task_length_and_uses_medium_for_a_typo() {
    let long = EffortContext {
        task: "a".repeat(7_000),
        ..EffortContext::default()
    };
    assert_eq!(
        policy::resolve_effort(EffortInput::Auto, &long).unwrap(),
        EffortLevel::High
    );
    let typo = EffortContext {
        task: "Исправь одну опечатку.".into(),
        ..EffortContext::default()
    };
    assert_eq!(
        policy::resolve_effort(EffortInput::Auto, &typo).unwrap(),
        EffortLevel::Medium
    );
}

struct NoProvider;

impl ExecutionProvider for NoProvider {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        panic!("low reached provider preflight")
    }

    fn call(
        &mut self,
        _request: &ClaudeRequest,
        _preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        panic!("low reached provider call")
    }
}

#[test]
fn explicit_low_is_refused_before_preflight_or_snapshot() {
    let error = policy::resolve_effort(EffortInput::Low, &EffortContext::default()).unwrap_err();
    assert_eq!(error.code, "effort_not_allowed");
    assert!(error.next_action.contains("medium"));

    let temp = scratch();
    let mut service = ExecutionService::with_provider(ProfileStore::new(temp.path()), NoProvider);
    let args =
        json!({"task": "Fix a typo", "effort": "low", "filesystem_access": "isolated-worktree"});
    let error = service.execute(args.as_object().unwrap()).unwrap_err();
    assert_eq!(error.code, "effort_not_allowed");
    assert!(!temp.path().join("worktrees").exists());
}

fn experience(
    id: &str,
    observed: &str,
    requested: &str,
    status: &str,
    wall_ms: Option<u64>,
) -> Value {
    let actor = json!({"role":"implement","manufacturer":"test","provider":"test",
        "model_requested":models::latest(models::LUNA),"model_observed":models::latest(models::LUNA),
        "effort_requested":requested,"effort_observed":observed,
        "harness":"test","harness_version":"1"});
    json!({"schema_version":1,"experience_id":id,"recorded_at":"2026-09-24T10:00:00Z",
        "project":"scalens","task_family":"effort-policy","task_contract_digest":"a".repeat(64),
        "brief_digest":"b".repeat(64),"direction":{"setters":[actor.clone()],"executor":actor,"reviewers":[]},
        "prior_experience_id":null,"intervention":"Test effort","prediction":null,
        "outcome":{"status":status,"cause":"worker","summary":"Fixture"},
        "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":wall_ms,"root_review_ms":null},
        "evidence_refs":["test:effort"],"tags":[]})
}

#[test]
fn card_groups_observed_and_uncertain_requested_effort_in_level_order() {
    let temp = scratch();
    let cycle = LearningCycle::new(temp.path());
    for event in [
        experience("high-accepted", "high", "medium", "accepted", Some(30_000)),
        experience("high-failed", "high", "high", "failed", Some(50_000)),
        experience("max-unobserved", "unknown", "max", "accepted", None),
        experience("all-unknown", "unknown", "unknown", "failed", None),
    ] {
        cycle.record_experience(&event).unwrap();
    }
    let card = cycle
        .routing_card(&CardRequest {
            project: None,
            task_family: None,
            work_class: None,
            max_bytes: 1500,
        })
        .unwrap();
    assert!(
        card.contains("  effort: high 1/2 40s, max? 1/1 n/a\n"),
        "{card}"
    );
    assert!(card.len() <= 1500);
}

#[test]
fn sol_low_is_an_explicit_checked_candidate_and_never_lowers_consequential_work() {
    let offer = || {
        Some(CheapRouteOffer {
            route_id: "codex-sol-low".into(),
            model: models::SOL.into(),
            reasoning: "low".into(),
            preferred: true,
            reason: "user_hypothesis".into(),
        })
    };
    let select = |work_class| {
        routing::select(&SelectionRequest {
            work_class,
            cheap_route: offer(),
            stated_untested_threat: false,
        })
    };
    let checked = select(WorkClass::SimpleChecked);
    assert_eq!(checked.executor, routing::Executor::Sol);
    assert_eq!(checked.reasoning.as_deref(), Some("low"));
    assert!(checked.rejected.is_empty());
    for class in [
        WorkClass::Financial,
        WorkClass::Recovery,
        WorkClass::ComplexCode,
    ] {
        let result = select(class);
        assert_eq!(result.executor, routing::Executor::Opus);
        assert_eq!(result.reasoning.as_deref(), Some("xhigh"));
        assert_eq!(result.rejected.len(), 1);
    }
}

#[test]
fn policy_preview_and_dispatch_preserve_author_and_oracle_boundaries() {
    use session_command_center_preview::worker::luna::{LunaRoute, validate_route_packet};
    let mut manifest = shipped_manifest();
    manifest["workerRoutePolicy"]["cheapPrimaryRoute"] = json!("codex-sol-low");
    profiles::validate_document(&manifest).unwrap();
    let selected = routing::select_with_manifest(
        &manifest,
        &SelectionRequest {
            work_class: WorkClass::SimpleChecked,
            cheap_route: None,
            stated_untested_threat: false,
        },
    )
    .unwrap();
    assert_eq!(selected.executor, routing::Executor::Sol);
    let low = LunaRoute::from_manifest(&manifest, "codex-sol-low").unwrap();
    assert!(validate_route_packet(&low, &json!({"packet_id":"one"})).is_err());
    assert!(
        validate_route_packet(&low, &json!({"packet_id":"one","acceptance_oracles":[""]})).is_err()
    );
    validate_route_packet(
        &low,
        &json!({"packet_id":"one","acceptance_oracles":["Root checks behavior and all effects"]}),
    )
    .unwrap();
    let review = LunaRoute::from_manifest(&manifest, "codex-sol-review-high").unwrap();
    for author in ["sol", "luna", "unknown"] {
        assert!(validate_route_packet(&review, &json!({"author_family":author})).is_err());
    }
    assert!(validate_route_packet(&review, &json!({})).is_err());
    validate_route_packet(&review, &json!({"author_family":"opus"})).unwrap();
    let mut unknown = manifest.clone();
    unknown["modelFamilies"]["sol"]
        .as_object_mut()
        .unwrap()
        .remove("laboratory");
    let unknown = LunaRoute::from_manifest(&unknown, "codex-sol-review-high").unwrap();
    assert!(validate_route_packet(&unknown, &json!({"author_family":"opus"})).is_err());
}

#[test]
fn disabling_the_configured_cheap_branch_uses_the_substantive_primary() {
    for route in [json!(null), json!("claude-code-opus-high")] {
        let mut manifest = shipped_manifest();
        manifest["workerRoutePolicy"]["cheapPrimaryRoute"] = route;
        profiles::validate_document(&manifest).unwrap();
        let selected = routing::select_with_manifest(
            &manifest,
            &SelectionRequest {
                work_class: WorkClass::SimpleChecked,
                cheap_route: None,
                stated_untested_threat: false,
            },
        )
        .unwrap();
        assert_eq!(selected.executor, routing::Executor::Opus);
        assert_eq!(selected.reasoning.as_deref(), Some("high"));
    }
}

#[test]
fn policy_preview_resolves_all_model_versions_from_the_supplied_manifest() {
    let mut manifest = shipped_manifest();
    manifest["modelFamilies"]["astra"]["latest"] = json!("gpt-9.9-astra");
    manifest["modelFamilies"]["opus"]["latest"] = json!("claude-opus-9-9");
    profiles::validate_document(&manifest).unwrap();
    for (class, expected) in [
        (WorkClass::Orchestration, "gpt-9.9-astra"),
        (WorkClass::Substantive, "claude-opus-9-9"),
        (WorkClass::Financial, "claude-opus-9-9"),
        (WorkClass::Recovery, "claude-opus-9-9"),
        (WorkClass::ComplexCode, "claude-opus-9-9"),
    ] {
        let selected = routing::select_with_manifest(
            &manifest,
            &SelectionRequest {
                work_class: class,
                cheap_route: None,
                stated_untested_threat: false,
            },
        )
        .unwrap();
        assert_eq!(selected.model.as_deref(), Some(expected), "{class:?}");
    }
}

#[test]
fn policy_preview_rejects_an_offer_retired_in_the_supplied_manifest() {
    let mut manifest = shipped_manifest();
    let previous = models::latest(models::SOL);
    manifest["modelFamilies"]["sol"]["latest"] = json!("gpt-9.9-sol");
    manifest["modelFamilies"]["sol"]["retired"] = json!({previous: "retired_by_policy"});
    // The candidate target moves with the policy; historical offers stay retired.
    for target in ["openai-sol-low", "openai-sol-high", "openai-sol-xhigh"] {
        manifest["modelTargets"][target]["model"] = json!("gpt-9.9-sol");
    }
    profiles::validate_document(&manifest).unwrap();
    let selected = routing::select_with_manifest(
        &manifest,
        &SelectionRequest {
            work_class: WorkClass::SimpleChecked,
            cheap_route: Some(CheapRouteOffer {
                route_id: "codex-sol-low".into(),
                model: previous.into(),
                reasoning: "low".into(),
                preferred: true,
                reason: "old_offer".into(),
            }),
            stated_untested_threat: false,
        },
    )
    .unwrap();
    assert_eq!(selected.executor, routing::Executor::Luna);
    assert_eq!(selected.rejected.len(), 1);
}

#[test]
fn reviewer_author_identity_comes_from_the_routes_own_manifest() {
    use session_command_center_preview::worker::luna::{LunaRoute, validate_route_packet};
    let check = |manifest: &Value, author: &str| {
        let route = LunaRoute::from_manifest(manifest, "codex-sol-review-high").unwrap();
        validate_route_packet(&route, &json!({"author_family": author}))
    };
    let mut manifest = shipped_manifest();
    manifest["modelFamilies"]["trial-author"] = manifest["modelFamilies"]["opus"].clone();
    manifest["modelFamilies"]["trial-author"]["latest"] = json!("claude-trial-author-1");
    manifest["modelFamilies"]["trial-author"]["idPattern"] = json!("^claude-trial-author-[0-9]+$");
    manifest["modelFamilies"]["trial-author"]["alias"] = json!("trialauthor");
    check(&manifest, "trial-author").expect("manifest-declared independent author");
    manifest["modelFamilies"]["opus"]["laboratory"] = json!("openai");
    assert!(check(&manifest, "opus").is_err(), "same laboratory");
    manifest["modelFamilies"]["opus"]
        .as_object_mut()
        .unwrap()
        .remove("laboratory");
    assert!(check(&manifest, "opus").is_err(), "unknown laboratory");
}

#[test]
fn rejected_offers_fall_back_to_the_configured_default() {
    for (class, field, configured, expected) in [
        (
            WorkClass::SimpleChecked,
            "cheapPrimaryRoute",
            json!(null),
            routing::Executor::Opus,
        ),
        (
            WorkClass::IndependentReview,
            "reviewDefaultRoute",
            json!("codex-sol-review-high"),
            routing::Executor::Sol,
        ),
    ] {
        let mut manifest = shipped_manifest();
        manifest["workerRoutePolicy"][field] = configured;
        profiles::validate_document(&manifest).unwrap();
        let selected = routing::select_with_manifest(
            &manifest,
            &SelectionRequest {
                work_class: class,
                cheap_route: Some(CheapRouteOffer {
                    route_id: "unknown".into(),
                    model: "unknown".into(),
                    reasoning: "low".into(),
                    preferred: true,
                    reason: "invalid_offer".into(),
                }),
                stated_untested_threat: false,
            },
        )
        .unwrap();
        assert_eq!(selected.executor, expected, "{class:?}");
        assert_eq!(selected.rejected.len(), 1);
    }
}

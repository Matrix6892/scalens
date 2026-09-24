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
            if [models::OPUS, models::FABLE, models::ASTRA].contains(&family.name()) {
                "strong"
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

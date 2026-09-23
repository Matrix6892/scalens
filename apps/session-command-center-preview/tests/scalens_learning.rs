//! Comparable-evidence, lesson-coverage and honest-cost contracts for Scalens.
//!
//! Every check here is behavioural: it fixes an observation a plausible wrong
//! implementation would break, and each adversarial case names the exact
//! redundant binding that must be cross-checked.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use session_command_center_preview::opus::claude::{
    ExtraUsage, SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::prepared::{self, DelegationPhase};
use session_command_center_preview::opus::profile::{
    CohortKey, DelegationEvent, DelegationInput, FailureCause, FeedbackEvent, FeedbackInput,
    MutationEvidence, MutationVerdict, Outcome, ProfileSnapshot, ProfileStore, Recommendation,
    StoredPreparedBinding, StoredRejection, StoredUsageSnapshot, classify_mutation_evidence,
};
use session_command_center_preview::opus::{mcp, profile};
use tempfile::TempDir;

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

/// A legacy call: no explicit phase and no prepared binding.
fn untyped_delegation(store: &ProfileStore, index: usize) -> String {
    store
        .append_delegation(DelegationInput {
            delegation_id: Some(format!("legacy-{index}")),
            session_id: format!("legacy-session-{index}"),
            task_fingerprint: store.fingerprint("legacy task"),
            task_tags: vec!["rust-implementation".into()],
            cwd: "/workspace/scalens".into(),
            filesystem_access: "read-only".into(),
            effort: Some("max".into()),
            effective_effort: Some("max".into()),
            workflow: Some("code-review".into()),
            actual_models: vec!["claude-opus-5-5".into()],
            duration_ms: Some(1_000.0),
            ..DelegationInput::default()
        })
        .expect("legacy delegation")
        .delegation_id
}

/// Accepted feedback whose observations carry a recognizable marker, so a note
/// that leaks from another cohort can be identified by text.
fn accepted_feedback_marked(store: &ProfileStore, delegation_id: &str, marker: &str) {
    store
        .append_feedback(FeedbackInput {
            delegation_id: delegation_id.to_owned(),
            outcome: Outcome::Accepted,
            score: 5.0,
            revision_count: Some(0),
            strengths: vec![format!("Correct observed-only parser [{marker}]")],
            weaknesses: vec![format!("Receipt too verbose [{marker}]")],
            prompt_lessons: vec![format!("Map each oracle once [{marker}]")],
            ..FeedbackInput::default()
        })
        .expect("feedback");
}

fn accepted_feedback(store: &ProfileStore, delegation_id: &str) {
    accepted_feedback_marked(store, delegation_id, "cohort");
}

#[test]
fn untyped_legacy_history_stays_readable_but_never_advises() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    for index in 0..4 {
        let delegation_id = untyped_delegation(&store, index);
        accepted_feedback(&store, &delegation_id);
    }

    // The journal keeps every legacy record: history is never erased.
    assert_eq!(store.read_events().expect("events").len(), 8);

    let profile = store
        .build_profile(&["rust-implementation".into()])
        .expect("profile");
    assert_eq!(profile.sample_size, 4);
    assert_eq!(profile.outcomes.accepted, 4);

    // Four accepted but untyped observations are not comparable evidence.
    assert_eq!(profile.recommendation, Recommendation::InsufficientEvidence);
    assert!(
        store.adaptive_prompt_notes(&profile).is_empty(),
        "untyped legacy feedback must not be injected into a new prompt"
    );
}

const PROJECT: &str = "/workspace/scalens";

#[test]
fn applicable_profile_failures_all_fit_or_block_before_inference() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    let id = typed_delegation(&store, &Typed::default());
    let lessons = (0..5)
        .map(|n| format!("Required correction {n}"))
        .collect::<Vec<_>>();
    store
        .append_feedback(FeedbackInput {
            delegation_id: id,
            outcome: Outcome::Accepted,
            score: 4.0,
            prompt_lessons: lessons.clone(),
            ..Default::default()
        })
        .unwrap();
    let event = store
        .read_events()
        .unwrap()
        .into_iter()
        .find_map(|event| match event {
            profile::StoredEvent::Delegation(event) => Some(event),
            _ => None,
        })
        .unwrap();
    let cohort = profile::comparable_cohort(&event).unwrap();
    let mut snapshot = store
        .build_profile_for(&["rust-implementation".into()], Some(&cohort))
        .unwrap();
    let notes = store
        .bounded_adaptive_prompt_notes(&snapshot)
        .unwrap()
        .join("\n");
    for lesson in lessons {
        assert!(notes.contains(&lesson));
    }
    snapshot.comparable_evidence.prompt_lessons[0].text = "x".repeat(4097);
    assert_eq!(
        store
            .bounded_adaptive_prompt_notes(&snapshot)
            .unwrap_err()
            .code,
        "profile_lesson_capacity_conflict"
    );
}
const PROVIDER: &str = "anthropic";
const HARNESS: &str = "claude-code";
const MODEL: &str = "claude-opus-5-5";
const RELEASE: &str = "2.1.266";

fn binding(spec: &Typed<'_>) -> StoredPreparedBinding {
    StoredPreparedBinding {
        packet_id: "scalens-c-20260909".into(),
        route_id: "opus-5-xhigh".into(),
        provider: spec.provider.map(str::to_owned),
        harness: spec.harness.map(str::to_owned),
        envelope_digest: Some("a".repeat(64)),
        model: spec.model.to_owned(),
        reasoning: spec.reasoning.to_owned(),
        harness_release: spec.release.to_owned(),
        resolved_packet_digest: "b".repeat(64),
        compiled_brief_digest: "c".repeat(64),
        prepared_delegation_digest: "d".repeat(64),
        accepted_understanding_receipt_digest: Some("e".repeat(64)),
        source_epoch: "f".repeat(40),
        skills: Vec::new(),
        snapshot_baseline_commit: Some("0".repeat(40)),
        snapshot_path: Some("/worktrees/one".into()),
    }
}

/// A typed delegation: explicit phase plus a prepared binding.
struct Typed<'a> {
    index: usize,
    project: &'a str,
    provider: Option<&'a str>,
    harness: Option<&'a str>,
    model: &'a str,
    /// The models that actually answered. Empty means nothing was observed.
    actual_models: &'a [&'a str],
    release: &'a str,
    effort: &'a str,
    reasoning: &'a str,
    phase: &'a str,
    /// Older records kept only the requested effort.
    records_effective_effort: bool,
}

impl Default for Typed<'_> {
    fn default() -> Self {
        Self {
            index: 0,
            project: PROJECT,
            provider: Some(PROVIDER),
            harness: Some(HARNESS),
            model: MODEL,
            actual_models: &[MODEL],
            release: RELEASE,
            effort: "xhigh",
            reasoning: "xhigh",
            phase: "execution",
            records_effective_effort: true,
        }
    }
}

fn typed_delegation(store: &ProfileStore, spec: &Typed<'_>) -> String {
    store
        .append_delegation(DelegationInput {
            delegation_id: Some(format!("typed-{}", spec.index)),
            session_id: format!("typed-session-{}", spec.index),
            task_fingerprint: store.fingerprint("typed task"),
            task_tags: vec!["rust-implementation".into()],
            // The disposable worktree path is the cwd, the project is the source.
            cwd: format!("/worktrees/{}", spec.index),
            source_cwd: Some(spec.project.to_owned()),
            filesystem_access: "isolated-worktree".into(),
            effort: Some(spec.effort.to_owned()),
            requested_effort: Some(spec.effort.to_owned()),
            effective_effort: spec
                .records_effective_effort
                .then(|| spec.effort.to_owned()),
            workflow: Some("none".into()),
            actual_models: spec.actual_models.iter().map(|m| (*m).to_owned()).collect(),
            duration_ms: Some(1_000.0),
            phase: Some(spec.phase.to_owned()),
            prepared: Some(binding(spec)),
            ..DelegationInput::default()
        })
        .expect("typed delegation")
        .delegation_id
}

fn execution_cohort() -> CohortKey {
    CohortKey {
        project: PROJECT.to_owned(),
        provider: PROVIDER.to_owned(),
        harness: HARNESS.to_owned(),
        harness_release: RELEASE.to_owned(),
        model: MODEL.to_owned(),
        effort: "xhigh".to_owned(),
        phase: "execution".to_owned(),
    }
}

/// Seed three accepted observations in one exact cohort.
fn seed_cohort(store: &ProfileStore, spec: impl Fn(usize) -> Typed<'static>) {
    for index in 0..3 {
        let delegation_id = typed_delegation(store, &spec(index));
        accepted_feedback(store, &delegation_id);
    }
}

#[test]
fn only_the_exact_cohort_earns_an_automatic_recommendation() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    seed_cohort(&store, |index| Typed {
        index,
        ..Typed::default()
    });
    let tags = vec!["rust-implementation".to_string()];

    // Positive control: the mechanism does advise on comparable evidence.
    let matched = store
        .build_profile_for(&tags, Some(&execution_cohort()))
        .expect("cohort profile");
    let evidence = store.cohort_evidence(&matched, Some(&execution_cohort()));
    assert_eq!(evidence.comparable_sample_size, 3);
    assert_eq!(evidence.recommendation, Recommendation::DelegateConfidently);
    assert_eq!(
        store.adaptive_prompt_notes(&matched).len(),
        3,
        "cohort-exact observations are injectable"
    );

    // One changed dimension at a time is no longer comparable.
    for foreign in [
        CohortKey {
            project: "/workspace/other".into(),
            ..execution_cohort()
        },
        CohortKey {
            provider: "anthropic-api".into(),
            ..execution_cohort()
        },
        CohortKey {
            harness: "orch-native".into(),
            ..execution_cohort()
        },
        CohortKey {
            model: "claude-fable-5-1".into(),
            ..execution_cohort()
        },
        CohortKey {
            harness_release: "2.1.300".into(),
            ..execution_cohort()
        },
        CohortKey {
            effort: "max".into(),
            ..execution_cohort()
        },
        CohortKey {
            phase: "understanding".into(),
            ..execution_cohort()
        },
    ] {
        let profile = store
            .build_profile_for(&tags, Some(&foreign))
            .expect("foreign profile");
        let evidence = store.cohort_evidence(&profile, Some(&foreign));
        assert_eq!(evidence.sample_size, 0, "{foreign:?}");
        assert_eq!(evidence.comparable_sample_size, 0, "{foreign:?}");
        assert_eq!(
            evidence.recommendation,
            Recommendation::InsufficientEvidence,
            "{foreign:?}"
        );
        assert!(
            store.adaptive_prompt_notes(&profile).is_empty(),
            "{foreign:?}"
        );
        // The evidence still exists and stays readable.
        assert_eq!(profile.sample_size, 3, "{foreign:?}");
    }
}

#[test]
fn injected_notes_never_leak_from_a_neighbouring_cohort() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    // Comparable evidence exists, and so does louder evidence next door.
    for index in 0..3 {
        let delegation_id = typed_delegation(
            &store,
            &Typed {
                index,
                ..Typed::default()
            },
        );
        accepted_feedback_marked(&store, &delegation_id, "same-cohort");
    }
    for index in 3..8 {
        let delegation_id = typed_delegation(
            &store,
            &Typed {
                index,
                project: "/workspace/other",
                ..Typed::default()
            },
        );
        accepted_feedback_marked(&store, &delegation_id, "other-project");
    }

    let profile = store
        .build_profile_for(&["rust-implementation".into()], Some(&execution_cohort()))
        .expect("profile");
    let notes = store.adaptive_prompt_notes(&profile);

    assert_eq!(notes.len(), 3, "the matching cohort still contributes");
    assert!(
        notes.iter().all(|note| note.contains("same-cohort")),
        "every injected note comes from the exact cohort: {notes:?}"
    );
    assert!(
        !notes.iter().any(|note| note.contains("other-project")),
        "a neighbouring project must never reach the prompt: {notes:?}"
    );
    // The other project stays visible as history for Root to read.
    assert_eq!(profile.sample_size, 8);
    assert!(
        profile
            .observed_strengths
            .iter()
            .any(|item| item.text.contains("other-project"))
    );
}

#[test]
fn accepted_understanding_never_improves_execution_advice() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    seed_cohort(&store, |index| Typed {
        index,
        phase: "understanding",
        ..Typed::default()
    });
    let tags = vec!["rust-implementation".to_string()];
    let profile = store
        .build_profile_for(&tags, Some(&execution_cohort()))
        .expect("profile");

    assert_eq!(profile.by_cohort.len(), 1);
    let understanding = CohortKey {
        phase: "understanding".into(),
        ..execution_cohort()
    };
    assert_eq!(profile.by_cohort[&understanding.key()].accepted, 3);
    let evidence = store.cohort_evidence(&profile, Some(&execution_cohort()));
    assert_eq!(evidence.comparable_sample_size, 0);
    assert_eq!(
        evidence.recommendation,
        Recommendation::InsufficientEvidence
    );
    assert!(store.adaptive_prompt_notes(&profile).is_empty());
}

#[test]
fn redundant_bindings_are_cross_checked_before_evidence_counts() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    // Each record claims the target cohort but contradicts itself once. None of
    // them may fall back to the identity that was merely requested.
    let contradictions = [
        (
            "model_binding_mismatch",
            Typed {
                index: 0,
                actual_models: &["claude-fable-5-1"],
                ..Typed::default()
            },
        ),
        (
            "reasoning_effort_mismatch",
            Typed {
                index: 1,
                reasoning: "max",
                ..Typed::default()
            },
        ),
        (
            // No model answered, so the requested model is not the cohort model.
            "unobserved_model",
            Typed {
                index: 2,
                actual_models: &[],
                ..Typed::default()
            },
        ),
        (
            // Two models answered, so no single cohort describes the turn.
            "mixed_observed_models",
            Typed {
                index: 3,
                actual_models: &[MODEL, "claude-haiku-4-5-20251001"],
                ..Typed::default()
            },
        ),
        (
            // A legacy binding that predates provider and harness identity.
            "unknown_provider",
            Typed {
                index: 4,
                provider: None,
                ..Typed::default()
            },
        ),
        (
            "unknown_harness",
            Typed {
                index: 5,
                harness: None,
                ..Typed::default()
            },
        ),
        (
            // A binding with no effective reasoning cannot be cross-checked.
            "unknown_reasoning",
            Typed {
                index: 6,
                reasoning: "",
                ..Typed::default()
            },
        ),
        (
            "unknown_phase",
            Typed {
                index: 7,
                phase: "verification",
                ..Typed::default()
            },
        ),
        (
            // Only the requested effort survived, so the effective one is unknown.
            "unknown_effort",
            Typed {
                index: 8,
                records_effective_effort: false,
                ..Typed::default()
            },
        ),
        (
            "self_consistent",
            Typed {
                index: 9,
                ..Typed::default()
            },
        ),
    ];
    for (_, spec) in &contradictions {
        let delegation_id = typed_delegation(&store, spec);
        accepted_feedback(&store, &delegation_id);
    }
    // A phase without its prepared binding is incomplete, not comparable.
    store
        .append_delegation(DelegationInput {
            delegation_id: Some("half-bound".into()),
            session_id: "half-bound-session".into(),
            task_fingerprint: store.fingerprint("typed task"),
            task_tags: vec!["rust-implementation".into()],
            cwd: PROJECT.into(),
            filesystem_access: "isolated-worktree".into(),
            effective_effort: Some("xhigh".into()),
            actual_models: vec![MODEL.into()],
            phase: Some("execution".into()),
            ..DelegationInput::default()
        })
        .expect("half-bound delegation");
    accepted_feedback(&store, "half-bound");

    let profile = store
        .build_profile_for(&["rust-implementation".into()], Some(&execution_cohort()))
        .expect("profile");
    let reasons = &profile.comparable_evidence.exclusion_reasons;
    for (reason, _) in contradictions
        .iter()
        .filter(|(reason, _)| *reason != "self_consistent")
    {
        assert_eq!(reasons.get(*reason), Some(&1), "{reason}");
    }
    assert_eq!(reasons.get("incomplete_binding"), Some(&1));
    assert_eq!(profile.comparable_evidence.excluded_samples, 10);

    // Only the one self-consistent record remains, which is not yet enough.
    let evidence = store.cohort_evidence(&profile, Some(&execution_cohort()));
    assert_eq!(evidence.sample_size, 1);
    assert_eq!(evidence.comparable_sample_size, 0);
    assert_eq!(
        evidence.recommendation,
        Recommendation::InsufficientEvidence
    );
}

#[test]
fn a_provider_or_harness_change_cannot_borrow_the_original_cohort() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    // Three accepted turns on one provider and harness, at the same release.
    seed_cohort(&store, |index| Typed {
        index,
        ..Typed::default()
    });
    let tags = vec!["rust-implementation".to_string()];

    // The same release string on a different provider or harness is a different
    // cohort: a release number does not identify who ran the turn.
    for moved in [
        CohortKey {
            provider: "anthropic-api".into(),
            ..execution_cohort()
        },
        CohortKey {
            harness: "orch-native".into(),
            ..execution_cohort()
        },
    ] {
        let profile = store
            .build_profile_for(&tags, Some(&moved))
            .expect("profile");
        let evidence = store.cohort_evidence(&profile, Some(&moved));
        assert_eq!(evidence.comparable_sample_size, 0, "{moved:?}");
        assert_eq!(
            evidence.recommendation,
            Recommendation::InsufficientEvidence,
            "{moved:?}"
        );
        assert!(
            store.adaptive_prompt_notes(&profile).is_empty(),
            "{moved:?}"
        );
    }

    // The cohort key itself names both identities, so two cohorts that differ
    // only by provider or harness can never collide in the snapshot.
    let moved = CohortKey {
        provider: "anthropic-api".into(),
        ..execution_cohort()
    };
    assert_ne!(moved.key(), execution_cohort().key());
    assert!(execution_cohort().key().contains(PROVIDER));
    assert!(execution_cohort().key().contains(HARNESS));
}

#[test]
fn mutation_evidence_gates_the_behavioral_financial_claim() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    const ORACLE: &str = "C4-remaining-liquidity";
    const TARGET: &str = "src/economics/position.rs::remaining_liquidity";
    const ASSERTION: &str = "remaining_liquidity_tracks_destination_asset";
    let baseline = "1".repeat(64);
    let mutated = "2".repeat(64);
    // A fully bound probe: requested identity and executed identity both named.
    let probe = MutationEvidence {
        oracle_id: ORACLE.into(),
        target: TARGET.into(),
        baseline_source_digest: Some(baseline.clone()),
        mutant_target: Some(TARGET.into()),
        mutant_source_digest: Some(mutated.clone()),
        compiled: true,
        failing_assertion: Some(ASSERTION.into()),
        failing_oracle_id: Some(ORACLE.into()),
    };
    let cases = [
        // Wrong: a real failure, but it belongs to another oracle.
        (
            MutationEvidence {
                failing_assertion: Some("converts_source_and_destination_assets".into()),
                failing_oracle_id: Some("C7-fee-inventory".into()),
                ..probe.clone()
            },
            MutationVerdict::UnrelatedAssertion,
        ),
        // Compilation-only: the mutant never built, so nothing was exercised.
        (
            MutationEvidence {
                compiled: false,
                ..probe.clone()
            },
            MutationVerdict::DidNotCompile,
        ),
        // Missing: the mutant built but no named behavioural assertion failed.
        (
            MutationEvidence {
                failing_assertion: None,
                ..probe.clone()
            },
            MutationVerdict::NoBehavioralAssertion,
        ),
        // Unbound: a legacy probe that names no executed mutant at all. A
        // compile flag and a same-named oracle prove nothing on their own.
        (
            MutationEvidence {
                baseline_source_digest: None,
                mutant_target: None,
                mutant_source_digest: None,
                ..probe.clone()
            },
            MutationVerdict::IdentityUnbound,
        ),
        // Wrong target: something else was mutated than the oracle defends.
        (
            MutationEvidence {
                mutant_target: Some("src/economics/fees.rs::fee_inventory".into()),
                ..probe.clone()
            },
            MutationVerdict::TargetMismatch,
        ),
        // Nothing changed: the built source is byte-identical to the baseline.
        (
            MutationEvidence {
                mutant_source_digest: Some(baseline.clone()),
                ..probe.clone()
            },
            MutationVerdict::MutantNotApplied,
        ),
        // Proven: bound identity, real mutation, compiled, named assertion,
        // same Root oracle.
        (probe.clone(), MutationVerdict::BehavioralRegressionProven),
    ];
    for (index, (evidence, expected)) in cases.into_iter().enumerate() {
        assert_eq!(
            classify_mutation_evidence(Some(&evidence)),
            expected,
            "case {index}"
        );
        let delegation_id = untyped_delegation(&store, index);
        let stored = store
            .append_feedback(FeedbackInput {
                delegation_id,
                outcome: Outcome::Revised,
                score: 3.0,
                cause: Some(FailureCause::Validator),
                mutation_evidence: Some(evidence),
                ..FeedbackInput::default()
            })
            .expect("feedback");
        assert_eq!(stored.mutation_verdict, Some(expected), "case {index}");
        assert_eq!(
            stored.behavioral_regression_proven(),
            expected == MutationVerdict::BehavioralRegressionProven,
            "case {index}"
        );
        assert_eq!(stored.cause, Some(FailureCause::Validator), "case {index}");
        // A validator failure never erases what the attempt actually used.
        assert!(stored.mutation_evidence.is_some(), "case {index}");
    }
    // Absent evidence is unproven, not a pass.
    assert_eq!(
        classify_mutation_evidence(None),
        MutationVerdict::NotSupplied
    );
    assert!(!MutationVerdict::NotSupplied.proves_behavioral_regression());
}

#[test]
fn a_validator_rejection_keeps_the_real_cost_and_never_becomes_an_acceptance() {
    let root = temporary();
    let store = ProfileStore::new(root.path());
    let usage = StoredUsageSnapshot {
        checked_at: "2026-09-09T09:00:00.000Z".into(),
        five_hour_percent: 41.0,
        seven_day_percent: 12.5,
        seven_day_opus_percent: Some(9.0),
        seven_day_models_percent: Default::default(),
        maximum_relevant_percent: 41.0,
        extra_usage_enabled: false,
    };
    let tokens =
        json!({"input_tokens": 12_000, "output_tokens": 3_400, "cache_read_input_tokens": 88_000})
            .as_object()
            .expect("object")
            .clone();
    let rejected = store
        .append_delegation(DelegationInput {
            delegation_id: Some("refused".into()),
            session_id: "refused-session".into(),
            task_fingerprint: store.fingerprint("typed task"),
            task_tags: vec!["rust-implementation".into()],
            cwd: "/worktrees/refused".into(),
            source_cwd: Some(PROJECT.to_owned()),
            filesystem_access: "isolated-worktree".into(),
            effective_effort: Some("xhigh".into()),
            actual_models: vec![MODEL.into()],
            duration_ms: Some(184_000.0),
            subscription_usage: Some(usage),
            list_price_estimate_usd: Some(4.21),
            token_usage: Some(tokens.clone()),
            phase: Some("execution".into()),
            prepared: Some(binding(&Typed::default())),
            rejection: Some(StoredRejection {
                cause: FailureCause::Validator,
                code: "worktree_changes_outside_contract".into(),
                message: "The turn wrote outside the declared writable paths.".into(),
                stage: "post_output_allowed_changes".into(),
            }),
            ..DelegationInput::default()
        })
        .expect("rejected delegation");

    // The turn already ran, so everything it really used stays durable.
    assert!(rejected.is_rejected());
    assert_eq!(rejected.actual_models, vec![MODEL.to_owned()]);
    assert_eq!(rejected.token_usage.as_ref(), Some(&tokens));
    assert_eq!(rejected.list_price_estimate_usd, Some(4.21));
    assert_eq!(rejected.duration_ms, Some(184_000.0));
    assert_eq!(
        rejected
            .subscription_usage
            .as_ref()
            .map(|usage| usage.maximum_relevant_percent),
        Some(41.0)
    );
    let stored = store.read_events().expect("events");
    assert_eq!(stored.len(), 1, "the refused attempt is journalled");

    // The refusal is attributed, and it is never a worker score by default.
    let cause = rejected.rejection.as_ref().expect("rejection");
    assert_eq!(cause.cause, FailureCause::Validator);
    assert_eq!(cause.stage, "post_output_allowed_changes");

    // It can be recorded as the rejection it was.
    store
        .append_feedback(FeedbackInput {
            delegation_id: "refused".into(),
            outcome: Outcome::Rejected,
            score: 1.0,
            cause: Some(FailureCause::Validator),
            ..FeedbackInput::default()
        })
        .expect("a refused turn can be scored as rejected");

    // It can never be relabelled as an accepted execution.
    let store_again = ProfileStore::new(root.path());
    let error = store_again
        .append_feedback(FeedbackInput {
            delegation_id: "refused".into(),
            outcome: Outcome::Accepted,
            score: 5.0,
            ..FeedbackInput::default()
        })
        .expect_err("a refused turn is never accepted");
    assert_eq!(error.code, "rejected_turn_cannot_be_accepted");
}

#[test]
fn the_cohort_phase_list_matches_the_typed_delegation_phases() {
    // The journal cannot depend on the prepared-phase module, so the mirrored
    // list is checked here instead of being allowed to drift.
    assert_eq!(profile::COHORT_PHASES, prepared::PHASES);
    for phase in profile::COHORT_PHASES {
        assert_eq!(
            phase
                .parse::<DelegationPhase>()
                .expect("a cohort phase is a typed phase")
                .as_str(),
            *phase
        );
    }
}

#[test]
fn a_correction_turn_is_named_by_its_phase_and_money_stays_separated() {
    // Resuming a session is not a correction: understanding hands over to
    // execution on the same session id.
    for (phase, expected) in [
        (DelegationPhase::Understanding, false),
        (DelegationPhase::Execution, false),
        (DelegationPhase::Correction, true),
    ] {
        let (label, is_correction) = mcp::phase_cost_labels(Some(phase));
        assert_eq!(label, json!(phase.as_str()));
        assert_eq!(is_correction, json!(expected), "{phase}");
    }
    // A legacy untyped turn stays unknown instead of defaulting either way.
    assert_eq!(
        mcp::phase_cost_labels(None),
        (Value::Null, Value::Null),
        "an untyped turn has no known phase"
    );

    // The quota number is a preflight account observation, not task cost.
    let usage = SubscriptionUsageSnapshot {
        checked_at: "2026-09-09T09:00:00.000Z".into(),
        source: "claude usage".into(),
        billing_mode: "claude.ai_subscription".into(),
        subscription_type: "max".into(),
        subscription_confirmed: true,
        five_hour: UsageWindow {
            utilization: 41.0,
            resets_at: None,
        },
        seven_day: UsageWindow {
            utilization: 12.5,
            resets_at: None,
        },
        seven_day_opus: None,
        seven_day_models: Default::default(),
        extra_usage: ExtraUsage {
            enabled: false,
            utilization: None,
            monthly_limit: None,
            used_credits: None,
        },
        maximum_relevant_utilization: 41.0,
    };
    let reported = mcp::preflight_utilization(&usage);
    assert_eq!(
        reported["preflight_account_utilization_percent"],
        json!(41.0)
    );
    assert_eq!(
        reported["preflight_account_utilization_checked_at"],
        json!("2026-09-09T09:00:00.000Z")
    );
    assert!(reported["task_quota_consumption_percent"].is_null());
    assert_eq!(
        reported["task_quota_consumption_state"],
        json!("not_measurable_from_account_utilization")
    );
    assert!(
        reported.get("subscription_quota_percent").is_none(),
        "the account utilization is never presented as this task's quota use"
    );
    let note = reported["preflight_account_utilization_note"]
        .as_str()
        .expect("note");
    assert!(note.contains("not this task's consumption"), "{note}");
}

#[test]
fn a_profile_snapshot_written_before_cohorts_still_loads() {
    // The exact shape the previous binary persisted, with no cohort fields.
    let legacy = json!({
        "generatedAt": "2026-09-08T17:31:54.220Z",
        "filters": {"taskTags": ["rust-implementation"]},
        "sampleSize": 1,
        "comparableSampleSize": 0,
        "outcomes": {"accepted": 1, "revised": 0, "rejected": 0},
        "averageScore": 5.0,
        "recommendation": "insufficient_evidence",
        "byTag": {},
        "byWorkflow": {},
        "byEffort": {},
        "byCombination": {},
        "observedStrengths": [],
        "observedWeaknesses": [],
        "promptLessons": [],
        "evidenceRule": "legacy rule text",
    });
    let snapshot: ProfileSnapshot =
        serde_json::from_value(legacy).expect("a pre-cohort snapshot stays readable");
    assert_eq!(snapshot.sample_size, 1);
    assert!(snapshot.by_cohort.is_empty());
    assert_eq!(snapshot.comparable_evidence.sample_size, 0);
    assert_eq!(
        snapshot.comparable_evidence.recommendation,
        Recommendation::InsufficientEvidence
    );

    // A feedback record without cause or mutation evidence still round-trips.
    let feedback = json!({
        "feedbackId": "f1",
        "delegationId": "d1",
        "timestamp": "2026-09-08T17:31:54.220Z",
        "outcome": "accepted",
        "score": 5.0,
        "taskTags": [],
        "revisionCount": 0,
        "strengths": [],
        "weaknesses": [],
        "promptLessons": [],
    });
    let stored: FeedbackEvent = serde_json::from_value(feedback).expect("legacy feedback");
    assert_eq!(stored.cause, None);
    assert_eq!(stored.mutation_verdict, None);
    assert!(!stored.behavioral_regression_proven());

    // Mutation evidence written before the identity binding existed stays
    // readable, and stays unverified rather than being credited retroactively.
    let legacy_probe = json!({
        "oracleId": "C4-remaining-liquidity",
        "target": "src/economics/position.rs::remaining_liquidity",
        "compiled": true,
        "failingAssertion": "remaining_liquidity_tracks_destination_asset",
        "failingOracleId": "C4-remaining-liquidity",
    });
    let legacy_probe: MutationEvidence =
        serde_json::from_value(legacy_probe).expect("a pre-binding probe stays readable");
    assert_eq!(legacy_probe.mutant_target, None);
    assert_eq!(
        classify_mutation_evidence(Some(&legacy_probe)),
        MutationVerdict::IdentityUnbound
    );
    assert!(
        !MutationVerdict::IdentityUnbound.proves_behavioral_regression(),
        "an unbound legacy probe is history, never a pass"
    );

    // A delegation written before durable attempt cost still loads.
    let legacy_delegation = json!({
        "delegationId": "d1",
        "timestamp": "2026-09-08T17:31:54.220Z",
        "sessionId": "s1",
        "taskFingerprint": "0".repeat(64),
        "taskTags": [],
        "cwd": "/workspace/scalens",
        "filesystemAccess": "read-only",
        "actualModels": ["claude-opus-5-5"],
        "durationMs": 1000.0,
    });
    let stored: DelegationEvent =
        serde_json::from_value(legacy_delegation).expect("a pre-cost delegation stays readable");
    assert!(!stored.is_rejected());
    assert_eq!(stored.list_price_estimate_usd, None);
    assert_eq!(stored.token_usage, None);
}

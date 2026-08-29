//! Contract checks for the Rust Opus policy/profile port.

#![allow(dead_code)]
#![allow(unused_imports)]

#[path = "../src/opus/error.rs"]
mod error;
#[path = "../src/opus/policy.rs"]
mod policy;
#[path = "../src/opus/profile.rs"]
mod profile;

use std::fs;

use policy::{ClaudeWorkflow, EffortContext, EffortInput, EffortLevel, FanoutMode};
use profile::{DelegationInput, FeedbackInput, Outcome, ProfileStore, StoredEvent};
use tempfile::tempdir;

#[test]
fn event_journal_round_trips_legacy_camel_case_contract() {
    let root = tempdir().unwrap();
    let store = ProfileStore::new(root.path());
    let delegation = store
        .append_delegation(DelegationInput {
            session_id: "session-1".into(),
            task_fingerprint: store.fingerprint("task"),
            task_tags: vec!["Document Structure".into()],
            cwd: root.path().display().to_string(),
            filesystem_access: "none".into(),
            actual_models: vec!["claude-opus-5".into()],
            duration_ms: Some(12.0),
            ..DelegationInput::default()
        })
        .unwrap();
    store
        .append_feedback(FeedbackInput {
            delegation_id: delegation.delegation_id.clone(),
            outcome: Outcome::Accepted,
            score: 5.0,
            ..FeedbackInput::default()
        })
        .unwrap();

    let raw = fs::read_to_string(&store.events_path).unwrap();
    assert!(raw.contains("\"delegationId\""));
    assert!(raw.contains("\"taskTags\":[\"document-structure\"]"));
    assert!(matches!(
        store.read_events().unwrap().as_slice(),
        [StoredEvent::Delegation(_), StoredEvent::Feedback(_)]
    ));
    let snapshot = fs::read_to_string(&store.snapshot_path).unwrap();
    assert!(snapshot.contains("\"generatedAt\""));
    assert!(snapshot.contains("\"sampleSize\""));
}

#[test]
fn policy_preserves_quality_floor_and_workflow_overrides() {
    let mut context = EffortContext {
        task: "Проведи архитектурный review.".into(),
        workflow: ClaudeWorkflow::CodeReview,
        fanout: FanoutMode::None,
        ..EffortContext::default()
    };
    assert_eq!(
        policy::resolve_effort(EffortInput::Low, &context),
        EffortLevel::Xhigh
    );
    assert_eq!(
        policy::resolve_fanout(FanoutMode::None, ClaudeWorkflow::DeepResearch),
        FanoutMode::Small
    );
    context.workflow = ClaudeWorkflow::None;
    context.task = "Исправь одну опечатку.".into();
    assert_eq!(
        policy::resolve_effort(EffortInput::Auto, &context),
        EffortLevel::Low
    );
}

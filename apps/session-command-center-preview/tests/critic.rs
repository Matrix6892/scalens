use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use session_command_center_preview::critic;

fn corpus() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/deepseek-harness-orchestrator/scripts/critic_boundary_corpus.json"
    ))
    .expect("corpus")
}

fn row(defect_id: &str, outcome: &str) -> Value {
    json!({
        "schema_version": 1,
        "defect_id": defect_id,
        "ts": "2026-08-23T12:00:00Z",
        "model": "fixture-model",
        "provider": "fixture-provider",
        "harness": "fixture-harness",
        "reasoning": "high",
        "outcome": outcome,
        "evidence_handle": "fixture://evidence/1",
        "cost": {
            "input_tokens": 10,
            "output_tokens": 5,
            "cache_read_tokens": 2,
            "wall_s": 3.0,
            "critic_s": 1.0,
            "rework_s": 0.0,
            "waiting_s": 0.5,
            "provider_cost_usd": 0.0,
        },
    })
}

#[test]
fn frozen_corpus_reports_without_routing_or_promotion_authority() {
    let now = DateTime::parse_from_rfc3339("2026-08-23T13:00:00Z")
        .expect("time")
        .with_timezone(&Utc);
    let report = critic::build_report(
        &corpus(),
        &[
            row("empty_delegation_handoff", "accepted"),
            row("empty_delegation_handoff", "rejected"),
        ],
        now,
    )
    .expect("report");
    assert_eq!(report["guards"]["routing_action"], "no_change");
    assert_eq!(report["guards"]["gepa"], "shadow_only");
    assert_eq!(report["scalar_score"], Value::Null);
    assert_eq!(report["promotion_owner"], "sol");
    assert_eq!(
        critic::family_counts(&report)["empty_delegation_handoff"],
        (1, 1)
    );
}

#[test]
fn incomplete_cost_or_unknown_defect_fails_closed() {
    let mut incomplete = row("empty_delegation_handoff", "accepted");
    incomplete["cost"]
        .as_object_mut()
        .expect("cost")
        .remove("critic_s");
    assert!(critic::validate_row(&incomplete).is_err());
    let unknown = row("invented_defect", "accepted");
    assert!(critic::validate_row(&unknown).is_err());
}

#[test]
fn empty_report_makes_no_cohort_claim() {
    let now = DateTime::parse_from_rfc3339("2026-08-23T13:00:00Z")
        .expect("time")
        .with_timezone(&Utc);
    let report = critic::build_report(&corpus(), &[], now).expect("empty report");
    assert_eq!(report["cohort_claimed"], false);
    assert!(report["empty_state"].is_string());
}

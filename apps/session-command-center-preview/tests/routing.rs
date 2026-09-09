//! Recorded-failure fallback policy.
//!
//! The fixture below is a self-contained fallback group.  The policy is tested
//! against it rather than against the active catalog, because a fallback group
//! is a dispatch surface and the active catalog no longer ships one.

use serde_json::{Value, json};
use session_command_center_preview::routing;

const GROUP: &str = "cheap-readonly";
const A: &str = "a-north-alpha";
const B: &str = "b-south-alpha";
const C: &str = "c-north-beta";
const D: &str = "d-south-beta";

fn manifest() -> Value {
    let route = |provider: &str, harness: &str, target: &str| {
        json!({
            "harnessId": harness,
            "agentModeId": "mode",
            "modelTargetId": target,
            "capabilityProfileId": "cell-worker",
            "status": "proven",
            "selectionEnabled": true,
            "fallback": {
                "groupId": GROUP,
                "axes": {"provider": provider, "harness": harness},
            },
        })
    };
    json!({
        "schemaVersion": 2,
        "modelTargets": {
            "live-max": {"model": "gpt-5.6-luna", "reasoning": "max"},
            "retired-ox": {"model": "stealth/ox-alpha", "reasoning": "max"},
        },
        "routes": {
            A: route("north", "alpha", "live-max"),
            B: route("south", "alpha", "live-max"),
            C: route("north", "beta", "live-max"),
            D: route("south", "beta", "live-max"),
        },
        "fallbackGroups": {
            GROUP: {
                "routeIds": [A, B, C, D],
                "axes": ["provider", "harness"],
                "axisPreference": ["provider", "harness"],
                "zeroDeliveryCircuitThreshold": 2,
                "canaryFreshnessSeconds": 86400,
                "requiredCanaries": ["text", "tool_call"],
            },
        },
    })
}

fn request(attempted: &[&str], remaining: u64, classification: &str) -> Value {
    let manifest = manifest();
    let mut health = serde_json::Map::new();
    for route_id in manifest["fallbackGroups"][GROUP]["routeIds"]
        .as_array()
        .expect("route ids")
    {
        health.insert(
            route_id.as_str().expect("route id").to_owned(),
            json!({
                "circuit": "closed",
                "consecutive_zero_delivery": 0,
                "canaries": {"text": null, "tool_call": null},
            }),
        );
    }
    json!({
        "schema_version": 1,
        "group_id": GROUP,
        "primary_route_id": attempted[0],
        "current_route_id": attempted.last().expect("attempt"),
        "attempted_route_ids": attempted,
        "remaining_attempts": remaining,
        "failure": {
            "classification": classification,
            "phase": "post_launch",
            "durable_output_bytes": 0,
            "effect_state": "none_proven",
            "attempt_receipt_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "ledger_record_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        },
        "route_health": health,
        "now": "2026-08-23T18:00:00+00:00",
    })
}

#[test]
fn walks_one_axis_at_a_time_and_never_launches_automatically() {
    let manifest = manifest();
    let first =
        routing::decide(&manifest, &request(&[A], 3, "zero_delivery")).expect("first fallback");
    assert_eq!(first["next_route_id"], B);
    assert_eq!(first["changed_axis"], "provider");
    assert_eq!(first["automatic_launch_authorized"], false);
    let second =
        routing::decide(&manifest, &request(&[A, B], 2, "zero_delivery")).expect("second fallback");
    assert_eq!(second["next_route_id"], D);
    assert_eq!(second["changed_axis"], "harness");
}

#[test]
fn semantic_failure_rebriefs_but_effect_or_budget_stops() {
    let manifest = manifest();
    let rebrief =
        routing::decide(&manifest, &request(&[A], 1, "validator_rejection")).expect("rebrief");
    assert_eq!(rebrief["decision"], "rebrief");
    assert_eq!(rebrief["next_route_id"], A);
    let exhausted =
        routing::decide(&manifest, &request(&[A], 0, "validator_rejection")).expect("stop");
    assert_eq!(exhausted["reason"], "rebrief_budget_exhausted");
    let mut effect = request(&[A], 2, "zero_delivery");
    effect["failure"]["effect_state"] = Value::String("unknown".to_owned());
    assert_eq!(
        routing::decide(&manifest, &effect).expect("effect stop")["reason"],
        "unknown_or_present_effect_blocks_route_replay"
    );
}

#[test]
fn a_disabled_or_unproven_neighbour_is_never_proposed() {
    let mut manifest = manifest();
    manifest["routes"][B]["selectionEnabled"] = Value::Bool(false);
    manifest["routes"][C]["status"] = Value::String("declared_unproven".to_owned());
    let decision =
        routing::decide(&manifest, &request(&[A], 3, "zero_delivery")).expect("no neighbour");
    assert_eq!(decision["decision"], "stop");
    assert_eq!(decision["reason"], "no_proven_single_axis_fallback");
    let evaluations = decision["candidate_evaluations"]
        .as_array()
        .expect("evaluations");
    let reason = |route_id: &str| {
        evaluations
            .iter()
            .find(|value| value["route_id"] == route_id)
            .map(|value| value["reason"].as_str().expect("reason").to_owned())
            .expect("evaluation")
    };
    assert_eq!(reason(B), "route_disabled");
    assert_eq!(reason(C), "route_not_proven");
}

#[test]
fn a_retired_identity_is_refused_even_when_the_manifest_re_enables_it() {
    // An operator who re-enables a retired route must still not receive it.
    let mut manifest = manifest();
    manifest["routes"][B]["modelTargetId"] = Value::String("retired-ox".to_owned());
    let decision =
        routing::decide(&manifest, &request(&[A], 3, "zero_delivery")).expect("retired neighbour");
    let evaluation = decision["candidate_evaluations"]
        .as_array()
        .expect("evaluations")
        .iter()
        .find(|value| value["route_id"] == B)
        .expect("evaluation")
        .clone();
    assert_eq!(evaluation["eligible"], false);
    assert_eq!(evaluation["reason"], "retired_model_identity");
    assert_eq!(decision["next_route_id"], C);
    assert_eq!(decision["changed_axis"], "harness");

    // A retired route may not even appear in the recorded attempt chain.
    let error = routing::decide(&manifest, &request(&[A, B], 2, "zero_delivery"))
        .expect_err("retired attempt");
    assert!(error.to_string().contains("retired model identity"));
}

#[test]
fn a_group_without_resolvable_model_targets_is_refused() {
    let mut manifest = manifest();
    manifest["routes"][A]["modelTargetId"] = Value::String("missing".to_owned());
    let error =
        routing::decide(&manifest, &request(&[A], 3, "zero_delivery")).expect_err("unresolved");
    assert!(error.to_string().contains("unresolved model target"));
}

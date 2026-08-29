use serde_json::{Value, json};
use session_command_center_preview::{brief, routing};

const GROUP: &str = "ox-alpha-max";
const OC_OR: &str = "opencode-cli-openrouter-ox-alpha-max";
const OC_GO: &str = "opencode-cli-opencode-go-ox-alpha-free-max";
const DSH_OR: &str = "dsh-openrouter-ox-alpha-max";
const DSH_GO: &str = "dsh-opencode-go-ox-alpha-free-max";

fn manifest() -> Value {
    let mut value: Value = serde_json::from_slice(include_bytes!(
        "../../../plugins/deepseek-harness-orchestrator/assets/capability-profiles.json"
    ))
    .expect("manifest");
    let route_ids = value["fallbackGroups"][GROUP]["routeIds"]
        .as_array()
        .expect("route ids")
        .clone();
    for route_id in route_ids {
        let route_id = route_id.as_str().expect("route id");
        value["routes"][route_id]["selectionEnabled"] = Value::Bool(true);
    }
    value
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
    let mut manifest = manifest();
    manifest["routes"][DSH_OR]["status"] = Value::String("proven".to_owned());
    manifest["routes"][DSH_GO]["status"] = Value::String("proven".to_owned());
    let first =
        routing::decide(&manifest, &request(&[OC_OR], 3, "zero_delivery")).expect("first fallback");
    assert_eq!(first["next_route_id"], OC_GO);
    assert_eq!(first["changed_axis"], "provider");
    assert_eq!(first["automatic_launch_authorized"], false);
    let second = routing::decide(&manifest, &request(&[OC_OR, OC_GO], 2, "zero_delivery"))
        .expect("second fallback");
    assert_eq!(second["next_route_id"], DSH_GO);
    assert_eq!(second["changed_axis"], "harness");
}

#[test]
fn semantic_failure_rebriefs_but_effect_or_budget_stops() {
    let manifest = manifest();
    let rebrief =
        routing::decide(&manifest, &request(&[OC_OR], 1, "validator_rejection")).expect("rebrief");
    assert_eq!(rebrief["decision"], "rebrief");
    assert_eq!(rebrief["next_route_id"], OC_OR);
    let exhausted =
        routing::decide(&manifest, &request(&[OC_OR], 0, "validator_rejection")).expect("stop");
    assert_eq!(exhausted["reason"], "rebrief_budget_exhausted");
    let mut effect = request(&[OC_OR], 2, "zero_delivery");
    effect["failure"]["effect_state"] = Value::String("unknown".to_owned());
    assert_eq!(
        routing::decide(&manifest, &effect).expect("effect stop")["reason"],
        "unknown_or_present_effect_blocks_route_replay"
    );
}

#[test]
fn retired_routes_remain_unavailable_for_new_attempts() {
    let production: Value = serde_json::from_slice(include_bytes!(
        "../../../plugins/deepseek-harness-orchestrator/assets/capability-profiles.json"
    ))
    .expect("manifest");
    assert!(routing::decide(&production, &request(&[OC_OR], 3, "zero_delivery")).is_err());
}

#[test]
fn new_selection_requires_an_explicit_true_flag() {
    let production: Value = serde_json::from_slice(include_bytes!(
        "../../../plugins/deepseek-harness-orchestrator/assets/capability-profiles.json"
    ))
    .expect("manifest");
    assert!(brief::route_identity(&production, "dsh-pro-native").is_ok());

    let mut missing = production.clone();
    missing["routes"]["dsh-pro-native"]
        .as_object_mut()
        .expect("route")
        .remove("selectionEnabled");
    assert!(brief::route_identity(&missing, "dsh-pro-native").is_err());

    let mut malformed = production;
    malformed["routes"]["dsh-pro-native"]["selectionEnabled"] = Value::String("yes".to_owned());
    assert!(brief::route_identity(&malformed, "dsh-pro-native").is_err());
}

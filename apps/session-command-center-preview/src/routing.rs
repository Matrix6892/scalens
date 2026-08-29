//! Pure, provider-neutral route fallback policy.
//!
//! The policy evaluates an already-recorded failure.  It never launches a
//! model, consumes credentials, or authorizes automatic replay.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use thiserror::Error;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct RoutingError(String);

pub type Result<T> = std::result::Result<T, RoutingError>;

fn error(message: impl Into<String>) -> RoutingError {
    RoutingError(message.into())
}

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| error(format!("{label} must be an object")))
}

fn exact(map: &Map<String, Value>, fields: &[&str], label: &str) -> Result<()> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = fields.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(error(format!("{label} has unknown or missing fields")));
    }
    Ok(())
}

fn text(value: &Value, label: &str) -> Result<String> {
    let Some(value) = value.as_str() else {
        return Err(error(format!(
            "{label} must be a normalized non-empty string"
        )));
    };
    if value.trim().is_empty() || value != value.trim() || value.chars().any(char::is_control) {
        return Err(error(format!(
            "{label} must be a normalized non-empty string"
        )));
    }
    Ok(value.to_owned())
}

fn digest(value: &Value, label: &str) -> Result<String> {
    let value = text(value, label)?;
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(error(format!("{label} must be a lowercase SHA-256 digest")));
    }
    Ok(value)
}

fn time(value: &Value, label: &str) -> Result<DateTime<Utc>> {
    let value = text(value, label)?;
    DateTime::parse_from_rfc3339(&value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|_| error(format!("{label} must be an ISO-8601 timestamp")))
}

struct Group<'a> {
    routes: &'a Map<String, Value>,
    route_ids: Vec<String>,
    axes: Vec<String>,
    preference: Vec<String>,
    threshold: u64,
    freshness: i64,
    canaries: Vec<String>,
}

fn group<'a>(manifest: &'a Value, group_id: &str) -> Result<Group<'a>> {
    if manifest.get("schemaVersion").and_then(Value::as_u64) != Some(2) {
        return Err(error("manifest schemaVersion must be 2"));
    }
    let group = manifest
        .get("fallbackGroups")
        .and_then(Value::as_object)
        .and_then(|groups| groups.get(group_id))
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("unknown fallback group or routes: {group_id}")))?;
    let routes = manifest
        .get("routes")
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("unknown fallback group or routes: {group_id}")))?;
    exact(
        group,
        &[
            "routeIds",
            "axes",
            "axisPreference",
            "zeroDeliveryCircuitThreshold",
            "canaryFreshnessSeconds",
            "requiredCanaries",
        ],
        "fallback group",
    )?;
    let list = |field: &str, minimum: usize, label: &str| -> Result<Vec<String>> {
        let values = group[field]
            .as_array()
            .filter(|values| values.len() >= minimum)
            .ok_or_else(|| error(format!("{label} must be a unique list")))?;
        let values = values
            .iter()
            .map(|value| text(value, "fallback group value"))
            .collect::<Result<Vec<_>>>()?;
        if values.iter().collect::<BTreeSet<_>>().len() != values.len() {
            return Err(error(format!("{label} must be a unique list")));
        }
        Ok(values)
    };
    let route_ids = list("routeIds", 2, "fallback group routeIds")?;
    let axes = list("axes", 2, "fallback group axes")?;
    let preference = list("axisPreference", 1, "fallback group axisPreference")?;
    if preference.iter().collect::<BTreeSet<_>>() != axes.iter().collect::<BTreeSet<_>>() {
        return Err(error("fallback group axisPreference must order every axis"));
    }
    let threshold = group["zeroDeliveryCircuitThreshold"]
        .as_u64()
        .filter(|value| *value >= 2)
        .ok_or_else(|| error("zeroDeliveryCircuitThreshold must be at least 2"))?;
    let freshness = group["canaryFreshnessSeconds"]
        .as_i64()
        .filter(|value| *value > 0)
        .ok_or_else(|| error("canaryFreshnessSeconds must be positive"))?;
    let canaries = list("requiredCanaries", 1, "requiredCanaries")?;
    let mut coordinates = BTreeSet::new();
    for route_id in &route_ids {
        let route = routes
            .get(route_id)
            .and_then(Value::as_object)
            .ok_or_else(|| error(format!("fallback route is incomplete: {route_id}")))?;
        let fallback = route
            .get("fallback")
            .and_then(Value::as_object)
            .ok_or_else(|| error(format!("fallback route is incomplete: {route_id}")))?;
        exact(
            fallback,
            &["groupId", "axes"],
            &format!("route {route_id} fallback"),
        )?;
        if fallback["groupId"] != group_id {
            return Err(error(format!(
                "route {route_id} belongs to another fallback group"
            )));
        }
        let route_axes = fallback["axes"].as_object().ok_or_else(|| {
            error(format!(
                "route {route_id} does not bind every fallback axis"
            ))
        })?;
        if route_axes.keys().collect::<BTreeSet<_>>() != axes.iter().collect::<BTreeSet<_>>() {
            return Err(error(format!(
                "route {route_id} does not bind every fallback axis"
            )));
        }
        let values = axes
            .iter()
            .map(|axis| text(&route_axes[axis], &format!("route {route_id} axis {axis}")))
            .collect::<Result<Vec<_>>>()?;
        if !coordinates.insert(values) {
            return Err(error("fallback routes contain duplicate axis coordinates"));
        }
        if !matches!(
            route["status"].as_str(),
            Some("proven" | "declared_unproven")
        ) {
            return Err(error(format!("route {route_id} has an invalid status")));
        }
    }
    Ok(Group {
        routes,
        route_ids,
        axes,
        preference,
        threshold,
        freshness,
        canaries,
    })
}

fn axis_delta(left: &Value, right: &Value, axes: &[String]) -> Vec<String> {
    axes.iter()
        .filter(|axis| left[*axis] != right[*axis])
        .cloned()
        .collect()
}

fn route_health(
    value: &Value,
    group: &Group<'_>,
    now: DateTime<Utc>,
    label: &str,
) -> Result<(bool, &'static str)> {
    let health = object(value, label)?;
    exact(
        health,
        &["circuit", "consecutive_zero_delivery", "canaries"],
        label,
    )?;
    if !matches!(health["circuit"].as_str(), Some("closed" | "open")) {
        return Err(error(format!("{label}.circuit must be closed or open")));
    }
    let count = health["consecutive_zero_delivery"]
        .as_u64()
        .ok_or_else(|| {
            error(format!(
                "{label}.consecutive_zero_delivery must be non-negative"
            ))
        })?;
    let canaries = health["canaries"].as_object().ok_or_else(|| {
        error(format!(
            "{label}.canaries must cover requiredCanaries exactly"
        ))
    })?;
    if canaries.keys().collect::<BTreeSet<_>>() != group.canaries.iter().collect::<BTreeSet<_>>() {
        return Err(error(format!(
            "{label}.canaries must cover requiredCanaries exactly"
        )));
    }
    let mut fresh = true;
    for name in &group.canaries {
        let Some(observed) = canaries[name].as_str() else {
            fresh = false;
            continue;
        };
        let observed = time(
            &Value::String(observed.to_owned()),
            &format!("{label}.canaries.{name}"),
        )?;
        let age = (now - observed).num_seconds();
        if age < 0 {
            return Err(error(format!("{label}.canaries.{name} is in the future")));
        }
        fresh &= age <= group.freshness;
    }
    let blocked = health["circuit"] == "open" || count >= group.threshold;
    if blocked && !fresh {
        Ok((false, "circuit_open_without_fresh_canaries"))
    } else if blocked {
        Ok((true, "requalified_by_fresh_canaries"))
    } else {
        Ok((true, "healthy"))
    }
}

fn decision(
    request: &Value,
    action: &str,
    reason: &str,
    next_route_id: Option<&str>,
    changed_axis: Option<&str>,
    evaluations: Vec<Value>,
) -> Value {
    json!({
        "schema_version": 1,
        "decision": action,
        "reason": reason,
        "current_route_id": request["current_route_id"],
        "next_route_id": next_route_id,
        "changed_axis": changed_axis,
        "fresh_session_required": matches!(action, "fallback" | "rebrief"),
        "fresh_brief_required": matches!(action, "fallback" | "rebrief"),
        "selector_required": matches!(action, "fallback" | "rebrief"),
        "automatic_launch_authorized": false,
        "attempt_receipt_digest": request["failure"]["attempt_receipt_digest"],
        "ledger_record_digest": request["failure"]["ledger_record_digest"],
        "candidate_evaluations": evaluations,
    })
}

pub fn decide(manifest: &Value, request: &Value) -> Result<Value> {
    let request_map = object(request, "fallback request")?;
    exact(
        request_map,
        &[
            "schema_version",
            "group_id",
            "primary_route_id",
            "current_route_id",
            "attempted_route_ids",
            "remaining_attempts",
            "failure",
            "route_health",
            "now",
        ],
        "fallback request",
    )?;
    if request["schema_version"].as_u64() != Some(1) {
        return Err(error("fallback request schema_version is unsupported"));
    }
    let group_id = text(&request["group_id"], "group_id")?;
    let group = group(manifest, &group_id)?;
    let now = time(&request["now"], "now")?;
    let primary = text(&request["primary_route_id"], "primary_route_id")?;
    let current = text(&request["current_route_id"], "current_route_id")?;
    let attempted = request["attempted_route_ids"]
        .as_array()
        .filter(|values| !values.is_empty())
        .ok_or_else(|| error("attempted_route_ids must be a unique non-empty list"))?
        .iter()
        .map(|value| text(value, "attempted route id"))
        .collect::<Result<Vec<_>>>()?;
    if attempted.iter().collect::<BTreeSet<_>>().len() != attempted.len() {
        return Err(error("attempted_route_ids must be a unique non-empty list"));
    }
    if attempted
        .iter()
        .any(|route| !group.route_ids.contains(route))
    {
        return Err(error("attempted route is outside fallback group"));
    }
    if !group.route_ids.contains(&primary) || !group.route_ids.contains(&current) {
        return Err(error("primary/current route is outside fallback group"));
    }
    if attempted.first() != Some(&primary) || attempted.last() != Some(&current) {
        return Err(error(
            "attempted routes must start at primary and end at current",
        ));
    }
    if attempted.iter().any(|route_id| {
        group.routes[route_id]["status"] != "proven"
            || group.routes[route_id]
                .get("selectionEnabled")
                .and_then(Value::as_bool)
                == Some(false)
    }) {
        return Err(error(
            "attempted routes must have been proven before dispatch",
        ));
    }
    for pair in attempted.windows(2) {
        let delta = axis_delta(
            &group.routes[&pair[0]]["fallback"]["axes"],
            &group.routes[&pair[1]]["fallback"]["axes"],
            &group.axes,
        );
        if delta.len() != 1 {
            return Err(error("each recorded fallback must change exactly one axis"));
        }
    }
    let remaining = request["remaining_attempts"]
        .as_u64()
        .ok_or_else(|| error("remaining_attempts must be non-negative"))?;
    let failure = object(&request["failure"], "failure")?;
    exact(
        failure,
        &[
            "classification",
            "phase",
            "durable_output_bytes",
            "effect_state",
            "attempt_receipt_digest",
            "ledger_record_digest",
        ],
        "failure",
    )?;
    let classification = text(&failure["classification"], "failure.classification")?;
    if !matches!(
        failure["phase"].as_str(),
        Some("pre_effect" | "post_launch")
    ) {
        return Err(error("failure.phase is invalid"));
    }
    let output = failure["durable_output_bytes"]
        .as_u64()
        .ok_or_else(|| error("failure.durable_output_bytes must be non-negative"))?;
    if !matches!(
        failure["effect_state"].as_str(),
        Some("none_proven" | "unknown" | "present")
    ) {
        return Err(error("failure.effect_state is invalid"));
    }
    digest(
        &failure["attempt_receipt_digest"],
        "failure.attempt_receipt_digest",
    )?;
    digest(
        &failure["ledger_record_digest"],
        "failure.ledger_record_digest",
    )?;
    let health = object(&request["route_health"], "route_health")?;
    if health.keys().collect::<BTreeSet<_>>() != group.route_ids.iter().collect::<BTreeSet<_>>() {
        return Err(error("route_health must cover the fallback group exactly"));
    }
    let normalized_health = group
        .route_ids
        .iter()
        .map(|route_id| {
            Ok((
                route_id.clone(),
                route_health(
                    &health[route_id],
                    &group,
                    now,
                    &format!("route_health.{route_id}"),
                )?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;

    if failure["effect_state"] != "none_proven" {
        return Ok(decision(
            request,
            "stop",
            "unknown_or_present_effect_blocks_route_replay",
            None,
            None,
            vec![],
        ));
    }
    if matches!(
        classification.as_str(),
        "validator_rejection" | "missing_required_skill" | "invalid_machine_output"
    ) {
        return Ok(if remaining == 0 {
            decision(
                request,
                "stop",
                "rebrief_budget_exhausted",
                None,
                None,
                vec![],
            )
        } else {
            decision(
                request,
                "rebrief",
                "failure_requires_same_route_rebrief",
                Some(&current),
                None,
                vec![],
            )
        });
    }
    if classification == "incomplete_output" {
        return Ok(decision(
            request,
            "reslice_or_stop",
            "output_limit_is_not_route_fallback",
            None,
            None,
            vec![],
        ));
    }
    let fallback_eligible = matches!(
        classification.as_str(),
        "route_unavailable"
            | "authentication_unavailable"
            | "quota_unavailable"
            | "rate_limited"
            | "transport_no_delivery"
            | "zero_delivery"
    );
    if !fallback_eligible {
        return Ok(decision(
            request,
            "stop",
            "failure_class_is_not_fallback_eligible",
            None,
            None,
            vec![],
        ));
    }
    if output != 0 {
        return Ok(decision(
            request,
            "stop",
            "durable_output_blocks_route_replay",
            None,
            None,
            vec![],
        ));
    }
    if remaining == 0 {
        return Ok(decision(
            request,
            "stop",
            "fallback_attempt_budget_exhausted",
            None,
            None,
            vec![],
        ));
    }

    let current_axes = &group.routes[&current]["fallback"]["axes"];
    let preference = group
        .preference
        .iter()
        .enumerate()
        .map(|(index, axis)| (axis.as_str(), index))
        .collect::<BTreeMap<_, _>>();
    let mut evaluations = Vec::new();
    let mut neighbors = Vec::new();
    for (route_index, route_id) in group.route_ids.iter().enumerate() {
        if route_id == &current || attempted.contains(route_id) {
            continue;
        }
        let delta = axis_delta(
            current_axes,
            &group.routes[route_id]["fallback"]["axes"],
            &group.axes,
        );
        if delta.len() != 1 {
            evaluations.push(json!({
                "route_id": route_id,
                "changed_axis": Value::Null,
                "eligible": false,
                "reason": "would_change_multiple_axes",
            }));
            continue;
        }
        let axis = &delta[0];
        let candidate = &group.routes[route_id];
        let (eligible, reason) = if candidate["status"] != "proven" {
            (false, "route_not_proven")
        } else if candidate.get("selectionEnabled").and_then(Value::as_bool) == Some(false) {
            (false, "route_disabled")
        } else {
            normalized_health[route_id]
        };
        evaluations.push(json!({
            "route_id": route_id,
            "changed_axis": axis,
            "eligible": eligible,
            "reason": reason,
        }));
        if eligible {
            neighbors.push((
                preference[axis.as_str()],
                route_index,
                route_id.clone(),
                axis.clone(),
            ));
        }
    }
    neighbors.sort();
    let Some((_, _, next_route, changed_axis)) = neighbors.first() else {
        return Ok(decision(
            request,
            "stop",
            "no_proven_single_axis_fallback",
            None,
            None,
            evaluations,
        ));
    };
    Ok(decision(
        request,
        "fallback",
        "typed_zero_effect_failure_has_proven_single_axis_alternative",
        Some(next_route.as_str()),
        Some(changed_axis.as_str()),
        evaluations,
    ))
}

//! Structural validation for versioned Harness route manifests.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value};
use thiserror::Error;

use crate::worker::read_file;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ProfileError(String);

fn error(message: impl Into<String>) -> ProfileError {
    ProfileError(message.into())
}

pub fn validate(path: &Path) -> Result<(), ProfileError> {
    let bytes = read_file(path, 16 * 1024 * 1024, "capability profile registry").map_err(error)?;
    let document: Value = serde_json::from_slice(&bytes).map_err(|cause| {
        error(format!(
            "capability profile registry is invalid JSON: {cause}"
        ))
    })?;
    let root = object(&document, "registry")?;
    if integer(root, "schemaVersion")? != 2 {
        return Err(error("profile registry schemaVersion must be 2"));
    }
    let harnesses = object(field(root, "harnesses")?, "harnesses")?;
    let modes = object(field(root, "agentModes")?, "agentModes")?;
    let targets = object(field(root, "modelTargets")?, "modelTargets")?;
    let profiles = object(field(root, "capabilityProfiles")?, "capabilityProfiles")?;
    let routes = object(field(root, "routes")?, "routes")?;
    let default_route = string(root, "defaultRoute")?;
    if !routes.contains_key(default_route) {
        return Err(error("defaultRoute does not name a route"));
    }
    let policy = object(field(root, "workerRoutePolicy")?, "workerRoutePolicy")?;
    if string(policy, "primaryRoute")? != default_route {
        return Err(error(
            "defaultRoute must equal workerRoutePolicy.primaryRoute",
        ));
    }
    for name in ["primaryRoute", "secondaryRoute", "tertiaryRoute"] {
        if !routes.contains_key(string(policy, name)?) {
            return Err(error(format!(
                "worker route policy references unknown {name}"
            )));
        }
    }
    if string(policy, "retiredRouteFamily")? != "ox-alpha-max" {
        return Err(error(
            "Ox Alpha route family must remain explicitly retired",
        ));
    }
    let required_profiles = [
        "orchestration-full",
        "tool-batched",
        "cell-worker",
        "runtime-authoring",
        "read-only-worker",
        "public-read-only-worker",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    if profiles.keys().map(String::as_str).collect::<BTreeSet<_>>() != required_profiles {
        return Err(error("capability profile set is incomplete or unexpected"));
    }
    for profile in [
        "runtime-authoring",
        "read-only-worker",
        "public-read-only-worker",
    ] {
        if field(
            object(field(profiles, profile)?, profile)?,
            "primaryCheckoutWrites",
        )? != &Value::Bool(false)
        {
            return Err(error(format!(
                "{profile} must forbid primary checkout writes"
            )));
        }
    }
    if string(
        object(
            field(profiles, "public-read-only-worker")?,
            "public profile",
        )?,
        "inputPolicy",
    )? != "public_only"
    {
        return Err(error("public worker profile must accept only public input"));
    }

    let proven_modes = modes
        .iter()
        .filter(|(_, mode)| mode["status"] == "proven")
        .map(|(name, _)| name.as_str())
        .collect::<BTreeSet<_>>();
    for (route_name, route_value) in routes {
        let route = object(route_value, route_name)?;
        let harness_id = string(route, "harnessId")?;
        let mode_id = string(route, "agentModeId")?;
        let target_id = string(route, "modelTargetId")?;
        let profile_id = string(route, "capabilityProfileId")?;
        if !harnesses.contains_key(harness_id)
            || !proven_modes.contains(mode_id)
            || !targets.contains_key(target_id)
            || !profiles.contains_key(profile_id)
        {
            return Err(error(format!(
                "route {route_name} has an unresolved identity"
            )));
        }
        if !matches!(string(route, "status")?, "proven" | "declared_unproven") {
            return Err(error(format!("route {route_name} has an invalid status")));
        }
        let target = object(field(targets, target_id)?, target_id)?;
        let ox = string(target, "model")?.contains("ox-alpha");
        if ox && route.get("selectionEnabled") != Some(&Value::Bool(false)) {
            return Err(error(format!(
                "retired Ox Alpha route {route_name} must be selection-disabled"
            )));
        }
    }
    validate_primary_routes(policy, routes, targets)?;
    validate_harness_connectors(harnesses)?;
    validate_retired_fallback(root, routes, targets)?;
    Ok(())
}

fn validate_primary_routes(
    policy: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
) -> Result<(), ProfileError> {
    let expected = [
        ("primaryRoute", "gpt-5.6-luna", "max"),
        ("secondaryRoute", "deepseek-v4-flash", "max"),
        ("tertiaryRoute", "muse-spark-1.2-contributor-free", "xhigh"),
    ];
    for (policy_field, model, reasoning) in expected {
        let route_id = string(policy, policy_field)?;
        let route = object(field(routes, route_id)?, route_id)?;
        let target_id = string(route, "modelTargetId")?;
        let target = object(field(targets, target_id)?, target_id)?;
        if string(target, "model")? != model || string(target, "reasoning")? != reasoning {
            return Err(error(format!(
                "{policy_field} does not bind the expected model and reasoning"
            )));
        }
    }
    let tertiary = object(
        field(routes, string(policy, "tertiaryRoute")?)?,
        "tertiary route",
    )?;
    let target = object(
        field(targets, string(tertiary, "modelTargetId")?)?,
        "tertiary target",
    )?;
    if string(target, "inputPolicy")? != "public_only" {
        return Err(error("tertiary model must remain public-input-only"));
    }
    Ok(())
}

fn validate_harness_connectors(harnesses: &Map<String, Value>) -> Result<(), ProfileError> {
    for (name, value) in harnesses {
        let harness = object(value, name)?;
        let connector = string(harness, "connector")?;
        match string(harness, "harness")? {
            "codex-cli" if connector != "orch worker luna" => {
                return Err(error("Codex harness must use the Rust Luna runner"));
            }
            "opencode-cli" if connector != "orch worker opencode" => {
                return Err(error("OpenCode harness must use the Rust durable runner"));
            }
            "deepseek-harness" if connector != "orch worker deepseek" => {
                return Err(error("DeepSeek Harness must use the Rust runner"));
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_retired_fallback(
    root: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
) -> Result<(), ProfileError> {
    let groups = object(field(root, "fallbackGroups")?, "fallbackGroups")?;
    let group = object(field(groups, "ox-alpha-max")?, "ox-alpha-max")?;
    let route_ids = field(group, "routeIds")?
        .as_array()
        .ok_or_else(|| error("retired routeIds must be an array"))?;
    let mut coordinates = BTreeSet::new();
    for route_id in route_ids {
        let route_id = route_id
            .as_str()
            .ok_or_else(|| error("retired route id must be a string"))?;
        let route = object(field(routes, route_id)?, route_id)?;
        if route.get("selectionEnabled") != Some(&Value::Bool(false)) {
            return Err(error("retired fallback route is selectable"));
        }
        let fallback = object(field(route, "fallback")?, "fallback")?;
        let axes = object(field(fallback, "axes")?, "axes")?;
        let coordinate = (string(axes, "provider")?, string(axes, "harness")?);
        if !coordinates.insert(coordinate) {
            return Err(error("retired fallback has duplicate route coordinates"));
        }
        let target = object(
            field(targets, string(route, "modelTargetId")?)?,
            "retired target",
        )?;
        if string(target, "reasoning")? != "max" {
            return Err(error("retired Ox Alpha evidence must remain exact Max"));
        }
    }
    Ok(())
}

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, ProfileError> {
    value
        .as_object()
        .ok_or_else(|| error(format!("{label} must be an object")))
}

fn field<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a Value, ProfileError> {
    object
        .get(name)
        .ok_or_else(|| error(format!("missing profile field: {name}")))
}

fn string<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a str, ProfileError> {
    field(object, name)?
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| error(format!("profile field {name} must be a non-empty string")))
}

fn integer(object: &Map<String, Value>, name: &str) -> Result<u64, ProfileError> {
    field(object, name)?
        .as_u64()
        .ok_or_else(|| error(format!("profile field {name} must be an integer")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_registry_is_structurally_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/deepseek-harness-orchestrator/assets/capability-profiles.json");
        validate(&path).unwrap();
    }
}

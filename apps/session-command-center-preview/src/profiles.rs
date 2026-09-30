//! Structural validation for the active Harness route manifest.
//!
//! There is exactly one validator.  It accepts only a catalog that can be
//! dispatched today: the `modelFamilies` registry is well formed and declares
//! every family the code names, every active route resolves to a live identity
//! whose model target binds a registry family, no target names a retired or
//! foreign exact ID, every capability profile forbids primary checkout writes,
//! the dedicated Opus profile requires only its applicable skills, and every
//! independent reviewer the selector can name is bound read-only.
//!
//! A route binds a harness *family* (`harnessFamily`), never a release: the
//! runner observes the installed release at dispatch.  The families are
//! validated by [`crate::harness::Registry`]; a route or agent mode naming an
//! unknown family, or still naming a release through `harnessId`, is refused.
//! Release entries under `harnesses` stay readable as evidence only.
//!
//! A target's `model` is the exact ID it was qualified on, which may be older
//! than the family `latest`; runners dispatch the family.
//!
//! Retired evidence is preserved under `retiredRouteEvidence`, which keeps
//! historical receipts, session identifiers and hash-domain digests readable
//! without making any of them dispatchable again.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value};
use thiserror::Error;

use crate::harness;
use crate::models::{self, Registry};
use crate::routing::{
    self, OPUS_CONSEQUENTIAL_REASONING, OPUS_FAMILY, OPUS_SUBSTANTIVE_REASONING, ROOT_FAMILY,
    TERTIARY_FAMILY, TERTIARY_REASONING,
};
use crate::worker::read_file;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ProfileError(String);

fn error(message: impl Into<String>) -> ProfileError {
    ProfileError(message.into())
}

/// Read and validate the manifest file at `path`.
pub fn validate(path: &Path) -> Result<(), ProfileError> {
    let bytes = read_file(path, 16 * 1024 * 1024, "capability profile registry").map_err(error)?;
    let document: Value = serde_json::from_slice(&bytes).map_err(|cause| {
        error(format!(
            "capability profile registry is invalid JSON: {cause}"
        ))
    })?;
    validate_document(&document)
}

/// Validate an already-parsed manifest.  This is the deterministic seam used
/// by tests and by any caller that already holds the document.
pub fn validate_document(document: &Value) -> Result<(), ProfileError> {
    let root = object(document, "registry")?;
    if integer(root, "schemaVersion")? != 2 {
        return Err(error("profile registry schemaVersion must be 2"));
    }
    let registry = Registry::from_manifest(document).map_err(|cause| error(cause.to_string()))?;
    if let Some(missing) = models::CODE_FAMILIES
        .iter()
        .find(|family| registry.family(family).is_none())
    {
        return Err(error(format!(
            "modelFamilies must declare the code family {missing}"
        )));
    }
    let families =
        harness::Registry::from_manifest(document).map_err(|cause| error(cause.to_string()))?;
    if let Some(missing) = harness::FAMILIES
        .iter()
        .find(|family| families.family(family).is_none())
    {
        return Err(error(format!(
            "harnessFamilies must declare the code family {missing}"
        )));
    }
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

    // Route identity first: a retired target is the most useful diagnostic.
    validate_routes(routes, &families, modes, targets, profiles, &registry)?;
    validate_reviewer_routes(routes, targets, profiles)?;
    let catalog = string_list(field(root, "skillCatalog")?, "skillCatalog")?;
    validate_profiles(profiles, &catalog)?;
    validate_policy(policy, routes, targets, profiles)?;
    if let Some(route_id) = policy.get("reviewDefaultRoute") {
        let route_id = route_id
            .as_str()
            .ok_or_else(|| error("reviewDefaultRoute must name a route"))?;
        if routing::reviewer_identity(route_id).is_none() || !routes.contains_key(route_id) {
            return Err(error(
                "reviewDefaultRoute must name a declared read-only reviewer identity",
            ));
        }
    }
    if let Some(harnesses) = root.get("harnesses") {
        validate_harness_connectors(object(harnesses, "harnesses")?)?;
    }
    validate_retired_evidence(root, routes, &registry)?;
    validate_fallback_groups(root, routes, targets, &registry)?;
    // Last, so a policy diagnostic about a route names the route first.
    validate_targets(targets, &registry)?;
    Ok(())
}

/// Every model target binds one registry family of its own provider, and its
/// exact `model` has that family's shape and is not retired.
fn validate_targets(targets: &Map<String, Value>, registry: &Registry) -> Result<(), ProfileError> {
    for (target_id, value) in targets {
        let target = object(value, target_id)?;
        let family_name = string(target, "family")?;
        let family = registry.family(family_name).ok_or_else(|| {
            error(format!(
                "model target {target_id} names unknown family {family_name}"
            ))
        })?;
        if string(target, "provider")? != family.provider() {
            return Err(error(format!(
                "model target {target_id} provider differs from family {family_name}"
            )));
        }
        let model = string(target, "model")?;
        if let Some(reason) = registry.retirement(model) {
            return Err(error(format!(
                "model target {target_id} targets a retired model identity: {reason}"
            )));
        }
        if !family.matches(model) {
            return Err(error(format!(
                "model target {target_id} model {model} does not match family {family_name}"
            )));
        }
    }
    Ok(())
}

/// Every profile is finite, skill-bounded and forbids primary checkout writes.
/// Task-specific profiles beyond the legacy set are allowed.
fn validate_profiles(
    profiles: &Map<String, Value>,
    catalog: &BTreeSet<String>,
) -> Result<(), ProfileError> {
    if profiles.is_empty() {
        return Err(error("capability profile set must not be empty"));
    }
    for (name, value) in profiles {
        let profile = object(value, name)?;
        string(profile, "purpose")?;
        string(profile, "permissions")?;
        let tools = string_list(field(profile, "requiredTools")?, "requiredTools")?;
        if tools.is_empty() {
            return Err(error(format!("profile {name} must require a tool surface")));
        }
        let skills = string_list(field(profile, "requiredSkills")?, "requiredSkills")?;
        if skills.is_empty() {
            return Err(error(format!("profile {name} must require a skill")));
        }
        // A profile may require fewer skills than another profile, but never a
        // skill this repository does not publish.
        if let Some(unknown) = skills.difference(catalog).next() {
            return Err(error(format!(
                "profile {name} requires unknown skill {unknown}"
            )));
        }
        if integer(profile, "maximumParallelism")? == 0 {
            return Err(error(format!(
                "profile {name} must allow at least one Worker"
            )));
        }
        integer(profile, "maximumDepth")?;
        if field(profile, "primaryCheckoutWrites")? != &Value::Bool(false) {
            return Err(error(format!(
                "profile {name} must forbid primary checkout writes"
            )));
        }
    }
    Ok(())
}

/// Every active route resolves to one live identity and never to a retired
/// model.  [`validate_targets`] then binds every target to its family.
fn validate_routes(
    routes: &Map<String, Value>,
    families: &harness::Registry,
    modes: &Map<String, Value>,
    targets: &Map<String, Value>,
    profiles: &Map<String, Value>,
    registry: &Registry,
) -> Result<(), ProfileError> {
    for (route_name, route_value) in routes {
        let route = object(route_value, route_name)?;
        if route.contains_key("harnessId") {
            return Err(error(format!(
                "route {route_name} binds a harness release; bind a harnessFamily instead"
            )));
        }
        let family = string(route, "harnessFamily")?;
        if families.family(family).is_none() {
            return Err(error(format!(
                "route {route_name} binds unknown harness family {family}"
            )));
        }
        let mode_id = string(route, "agentModeId")?;
        let target_id = string(route, "modelTargetId")?;
        let profile_id = string(route, "capabilityProfileId")?;
        if !modes.contains_key(mode_id)
            || !targets.contains_key(target_id)
            || !profiles.contains_key(profile_id)
        {
            return Err(error(format!(
                "route {route_name} has an unresolved identity"
            )));
        }
        // Redundant bindings must agree: an agent mode names its harness
        // family and the route names both.
        let mode = object(field(modes, mode_id)?, mode_id)?;
        if mode.contains_key("harnessId") || string(mode, "harnessFamily")? != family {
            return Err(error(format!(
                "route {route_name} agent mode belongs to another harness family"
            )));
        }
        let mode_status = string(mode, "status")?;
        if !matches!(mode_status, "proven" | "declared_unproven") {
            return Err(error(format!("agent mode {mode_id} has an invalid status")));
        }
        let status = string(route, "status")?;
        if !matches!(status, "proven" | "declared_unproven") {
            return Err(error(format!("route {route_name} has an invalid status")));
        }
        let Some(&Value::Bool(selectable)) = route.get("selectionEnabled") else {
            return Err(error(format!(
                "route {route_name} must declare a boolean selectionEnabled"
            )));
        };
        if selectable
            && (status != "proven" || mode_status != "proven")
            && !observed_reviewer(route_name, route, profiles)?
        {
            return Err(error(format!(
                "route {route_name} is selectable without qualification"
            )));
        }
        let target = object(field(targets, target_id)?, target_id)?;
        let model = string(target, "model")?;
        if let Some(reason) = registry.retirement(model) {
            return Err(error(format!(
                "route {route_name} targets a retired model identity: {reason}"
            )));
        }
    }
    Ok(())
}

/// A profile that grants no write surface at all.
fn read_only(profile: &Map<String, Value>) -> bool {
    profile.get("permissions").and_then(Value::as_str) == Some("read-only")
        && !profile.contains_key("writableSurfaces")
}

/// An exact reviewer route may be selectable before a live Scalens
/// qualification only while it is read-only and cites what was observed.
///
/// This does not make it proven: preparation and fallback still require a
/// proven route, so the route is selectable for Root-verified review only.
fn observed_reviewer(
    route_name: &str,
    route: &Map<String, Value>,
    profiles: &Map<String, Value>,
) -> Result<bool, ProfileError> {
    if routing::reviewer_identity(route_name).is_none() {
        return Ok(false);
    }
    let profile_id = string(route, "capabilityProfileId")?;
    let profile = object(field(profiles, profile_id)?, profile_id)?;
    let observed = route
        .get("observationEvidence")
        .and_then(Value::as_object)
        .is_some_and(|evidence| !evidence.is_empty());
    Ok(read_only(profile) && observed)
}

/// Every reviewer identity the selector can name is bound here, to its family
/// and effort, and read-only.  A reviewer route never borrows a write profile.
fn validate_reviewer_routes(
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
    profiles: &Map<String, Value>,
) -> Result<(), ProfileError> {
    for (route_id, family, reasoning) in routing::REVIEWER_ROUTE_IDENTITIES {
        let Some(route) = routes.get(route_id) else {
            if routing::OPTIONAL_REVIEWER_ROUTE_IDS.contains(&route_id) {
                continue;
            }
            return Err(error(format!("reviewer route {route_id} is missing")));
        };
        let route = object(route, route_id)?;
        let target = object(field(targets, string(route, "modelTargetId")?)?, route_id)?;
        if string(target, "family")? != family || string(target, "reasoning")? != reasoning {
            return Err(error(format!(
                "reviewer route {route_id} does not bind its exact identity"
            )));
        }
        let profile_id = string(route, "capabilityProfileId")?;
        if !read_only(object(field(profiles, profile_id)?, profile_id)?) {
            return Err(error(format!(
                "reviewer route {route_id} must use a read-only capability profile"
            )));
        }
    }
    Ok(())
}

/// The route policy binds exactly the identities the selection policy uses.
///
/// The approved product primary is the substantive Opus Worker at `high`, so
/// `primaryRoute` and `defaultRoute` name it.  The cheap Luna identity keeps
/// its own explicitly named branch instead of occupying the primary slot, and
/// consequential work keeps Opus at `xhigh`.
fn validate_policy(
    policy: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
    profiles: &Map<String, Value>,
) -> Result<(), ProfileError> {
    let expected = [
        ("primaryRoute", OPUS_FAMILY, OPUS_SUBSTANTIVE_REASONING),
        (
            "opusSubstantiveRoute",
            OPUS_FAMILY,
            OPUS_SUBSTANTIVE_REASONING,
        ),
        (
            "opusConsequentialRoute",
            OPUS_FAMILY,
            OPUS_CONSEQUENTIAL_REASONING,
        ),
        ("tertiaryRoute", TERTIARY_FAMILY, TERTIARY_REASONING),
    ];
    for (policy_field, family, reasoning) in expected {
        let route_id = string(policy, policy_field)?;
        let route = object(field(routes, route_id)?, route_id)?;
        let target_id = string(route, "modelTargetId")?;
        let target = object(field(targets, target_id)?, target_id)?;
        if string(target, "family")? != family || string(target, "reasoning")? != reasoning {
            return Err(error(format!(
                "{policy_field} does not bind the expected model family and reasoning"
            )));
        }
    }
    if string(policy, "primaryRoute")? != string(policy, "opusSubstantiveRoute")? {
        return Err(error(
            "primaryRoute must be the substantive Opus Worker route",
        ));
    }
    if string(policy, "rootModel")? != ROOT_FAMILY {
        return Err(error(
            "workerRoutePolicy.rootModel must name the Root model family",
        ));
    }
    validate_cheap_branch(policy, routes, targets)?;
    let tertiary = object(
        field(routes, string(policy, "tertiaryRoute")?)?,
        "tertiary route",
    )?;
    let tertiary_target = object(
        field(targets, string(tertiary, "modelTargetId")?)?,
        "tertiary target",
    )?;
    if string(tertiary_target, "inputPolicy")? != "public_only" {
        return Err(error("tertiary model must remain public-input-only"));
    }
    if string(
        object(
            field(profiles, string(tertiary, "capabilityProfileId")?)?,
            "public profile",
        )?,
        "inputPolicy",
    )? != "public_only"
    {
        return Err(error("public worker profile must accept only public input"));
    }
    validate_dedicated_opus_profile(policy, routes, targets, profiles)
}

/// The cheap branch is named in the policy instead of being inferred from the
/// primary slot.
///
/// `cheapPrimaryRoute` is the only cheap branch field and must be present.  It
/// must resolve to a route whose target binds a family of
/// [`routing::CHEAP_ROUTE_IDENTITIES`] at its exact checked effort. It may also
/// be null to disable cheap dispatch. The only other route value it may
/// hold is the substantive Opus primary itself, because raising the cheap slot
/// to the approved primary costs money but never lowers quality, while pointing
/// it at any other identity would silently invent another cheap route.  The
/// retired `cheapSecondaryRoute` slot is refused as dead surface, whatever
/// value it carries.
///
/// Whether a named route may be selected today is a separate question, decided
/// by its own qualification status, so an unproven cheap route may be named
/// here while staying unselectable.
fn validate_cheap_branch(
    policy: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
) -> Result<(), ProfileError> {
    if policy.contains_key("cheapSecondaryRoute") {
        return Err(error(
            "cheapSecondaryRoute is retired; cheapPrimaryRoute is the only cheap branch field",
        ));
    }
    let Some(value) = policy.get("cheapPrimaryRoute") else {
        return Err(error(
            "workerRoutePolicy must name the cheap branch explicitly",
        ));
    };
    if value.is_null() {
        return Ok(());
    }
    let route_id = value
        .as_str()
        .ok_or_else(|| error("cheapPrimaryRoute must name a route"))?;
    let route = object(field(routes, route_id)?, route_id)?;
    let target = object(field(targets, string(route, "modelTargetId")?)?, route_id)?;
    let family = string(target, "family")?;
    let cheap = routing::CHEAP_ROUTE_IDENTITIES
        .iter()
        .any(|(id, cheap_family)| *id == route_id && *cheap_family == family)
        && routing::checked_effort(route_id) == Some(string(target, "reasoning")?);
    let substantive = string(policy, "opusSubstantiveRoute")?;
    if !cheap && route_id != substantive {
        return Err(error(
            "cheapPrimaryRoute binds neither an exact cheap identity nor the substantive primary",
        ));
    }
    Ok(())
}

/// The Opus routes share one profile, and no other model family may borrow
/// it.  That is what lets the profile require only its applicable skills.
fn validate_dedicated_opus_profile(
    policy: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
    profiles: &Map<String, Value>,
) -> Result<(), ProfileError> {
    let opus_route_id = string(policy, "opusConsequentialRoute")?;
    let opus_route = object(field(routes, opus_route_id)?, opus_route_id)?;
    let opus_profile_id = string(opus_route, "capabilityProfileId")?;
    if string(
        object(
            field(routes, string(policy, "opusSubstantiveRoute")?)?,
            "opus route",
        )?,
        "capabilityProfileId",
    )? != opus_profile_id
    {
        return Err(error("both Opus routes must share the dedicated profile"));
    }
    for (route_name, route_value) in routes {
        let route = object(route_value, route_name)?;
        if string(route, "capabilityProfileId")? != opus_profile_id {
            continue;
        }
        let target = object(
            field(targets, string(route, "modelTargetId")?)?,
            "opus target",
        )?;
        if string(target, "family")? != OPUS_FAMILY {
            return Err(error(format!(
                "route {route_name} borrows the dedicated Opus profile"
            )));
        }
    }
    let profile = object(field(profiles, opus_profile_id)?, opus_profile_id)?;
    // The dedicated profile is not forced into the legacy skill pair.  It must
    // name the skills its own packets assign and nothing else.
    let skills = string_list(field(profile, "requiredSkills")?, "requiredSkills")?;
    let applicable = string_list(field(profile, "applicableSkills")?, "applicableSkills")?;
    if skills != applicable {
        return Err(error(
            "dedicated Opus profile must require exactly its applicable skills",
        ));
    }
    Ok(())
}

fn validate_harness_connectors(harnesses: &Map<String, Value>) -> Result<(), ProfileError> {
    for (name, value) in harnesses {
        let harness = object(value, name)?;
        let connector = string(harness, "connector")?;
        match string(harness, "harness")? {
            "codex-cli" if connector != "scalens worker luna" => {
                return Err(error("Codex harness must use the Rust Luna runner"));
            }
            "opencode-cli" if connector != "scalens worker opencode" => {
                return Err(error("OpenCode harness must use the Rust durable runner"));
            }
            "deepseek-harness" if connector != "scalens worker deepseek" => {
                return Err(error("DeepSeek Harness must use the Rust runner"));
            }
            "claude-code" if connector != "scalens opus" => {
                return Err(error("Claude Code bridge must use the Rust Opus runner"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Retired evidence stays readable but never dispatchable.
fn validate_retired_evidence(
    root: &Map<String, Value>,
    routes: &Map<String, Value>,
    registry: &Registry,
) -> Result<(), ProfileError> {
    let Some(retired) = root.get("retiredRouteEvidence") else {
        return Ok(());
    };
    let retired = object(retired, "retiredRouteEvidence")?;
    for (route_id, value) in retired {
        let record = object(value, route_id)?;
        if routes.contains_key(route_id) {
            return Err(error(format!(
                "retired route {route_id} is still an active route"
            )));
        }
        string(record, "retiredOn")?;
        string(record, "retiredReason")?;
        let model = string(record, "model")?;
        if registry.retirement(model).is_none() {
            return Err(error(format!(
                "retired evidence {route_id} does not name a retired identity"
            )));
        }
        let evidence = object(field(record, "qualificationEvidence")?, "evidence")?;
        if evidence.is_empty() {
            return Err(error(format!(
                "retired evidence {route_id} must preserve its receipts"
            )));
        }
        for (key, value) in evidence {
            let Some(text) = value.as_str() else {
                return Err(error(format!(
                    "retired evidence {route_id}.{key} must be a string"
                )));
            };
            if text.is_empty() {
                return Err(error(format!(
                    "retired evidence {route_id}.{key} must be preserved"
                )));
            }
            if (key.ends_with("Sha256") || key.ends_with("LedgerRecord"))
                && (text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()))
            {
                return Err(error(format!(
                    "retired evidence {route_id}.{key} must stay a SHA-256 digest"
                )));
            }
        }
    }
    Ok(())
}

/// A fallback group is optional.  When present it may only contain live,
/// non-retired routes: a group is a dispatch surface, not an archive.
fn validate_fallback_groups(
    root: &Map<String, Value>,
    routes: &Map<String, Value>,
    targets: &Map<String, Value>,
    registry: &Registry,
) -> Result<(), ProfileError> {
    let Some(groups) = root.get("fallbackGroups") else {
        return Ok(());
    };
    let groups = object(groups, "fallbackGroups")?;
    for (group_id, value) in groups {
        let group = object(value, group_id)?;
        let route_ids = field(group, "routeIds")?
            .as_array()
            .filter(|values| values.len() >= 2)
            .ok_or_else(|| error(format!("fallback group {group_id} needs two routes")))?;
        let mut coordinates = BTreeSet::new();
        for route_id in route_ids {
            let route_id = route_id
                .as_str()
                .ok_or_else(|| error("fallback route id must be a string"))?;
            let route = object(field(routes, route_id)?, route_id)?;
            let target = object(
                field(targets, string(route, "modelTargetId")?)?,
                "fallback target",
            )?;
            if let Some(reason) = registry.retirement(string(target, "model")?) {
                return Err(error(format!(
                    "fallback group {group_id} contains a retired route: {reason}"
                )));
            }
            let fallback = object(field(route, "fallback")?, "fallback")?;
            let axes = object(field(fallback, "axes")?, "axes")?;
            if string(fallback, "groupId")? != group_id {
                return Err(error(format!(
                    "route {route_id} belongs to another fallback group"
                )));
            }
            let coordinate = axes
                .iter()
                .map(|(axis, value)| {
                    value
                        .as_str()
                        .map(|value| format!("{axis}={value}"))
                        .ok_or_else(|| error("fallback axis must be a string"))
                })
                .collect::<Result<Vec<_>, ProfileError>>()?;
            if !coordinates.insert(coordinate) {
                return Err(error(format!(
                    "fallback group {group_id} has duplicate route coordinates"
                )));
            }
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

fn string_list(value: &Value, label: &str) -> Result<BTreeSet<String>, ProfileError> {
    let values = value
        .as_array()
        .ok_or_else(|| error(format!("{label} must be a unique list of strings")))?;
    let mut unique = BTreeSet::new();
    for value in values {
        let value = value
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| error(format!("{label} must be a unique list of strings")))?;
        if !unique.insert(value.to_owned()) {
            return Err(error(format!("{label} must be a unique list of strings")));
        }
    }
    Ok(unique)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_profile_that_allows_primary_checkout_writes_is_rejected() {
        let profiles = json!({
            "scalens-worker": {
                "purpose": "Bounded packet execution in an isolated worktree.",
                "requiredTools": ["native"],
                "requiredSkills": ["orch-worker"],
                "applicableSkills": ["orch-worker"],
                "permissions": "packet-bounded",
                "maximumParallelism": 1,
                "maximumDepth": 0,
                "primaryCheckoutWrites": true
            }
        });
        let catalog = ["orch-worker".to_owned()].into_iter().collect();
        let error = validate_profiles(profiles.as_object().expect("profiles"), &catalog)
            .expect_err("primary writes must be refused");
        assert!(error.to_string().contains("primary checkout writes"));
    }

    #[test]
    fn a_profile_may_not_require_a_skill_outside_the_catalog() {
        let profiles = json!({
            "scalens-worker": {
                "purpose": "Bounded packet execution in an isolated worktree.",
                "requiredTools": ["native"],
                "requiredSkills": ["orch-worker", "cordis-authoring"],
                "applicableSkills": ["orch-worker"],
                "permissions": "packet-bounded",
                "maximumParallelism": 1,
                "maximumDepth": 0,
                "primaryCheckoutWrites": false
            }
        });
        let catalog = ["orch-worker".to_owned()].into_iter().collect();
        let error = validate_profiles(profiles.as_object().expect("profiles"), &catalog)
            .expect_err("unknown skill must be refused");
        assert!(error.to_string().contains("unknown skill"));
    }

    fn shipped() -> Value {
        serde_json::from_str(models::SHIPPED_MANIFEST).expect("shipped manifest")
    }

    #[test]
    fn the_shipped_manifest_binds_every_route_to_a_family() {
        validate_document(&shipped()).expect("shipped manifest");
    }

    #[test]
    fn a_route_bound_to_an_unknown_family_or_a_release_is_refused() {
        let mut unknown = shipped();
        unknown["routes"]["codex-luna-max"]["harnessFamily"] = json!("codex-cli-next");
        let error = validate_document(&unknown).expect_err("unknown family");
        assert!(
            error
                .to_string()
                .contains("unknown harness family codex-cli-next"),
            "{error}"
        );

        let mut release = shipped();
        release["routes"]["codex-luna-max"]["harnessId"] = json!("codex-cli-9.9.9");
        let error = validate_document(&release).expect_err("release binding");
        assert!(
            error.to_string().contains("bind a harnessFamily"),
            "{error}"
        );

        let mut mode = shipped();
        mode["agentModes"]["codex-cli-readonly"]["harnessFamily"] = json!("opencode-cli");
        let error = validate_document(&mode).expect_err("mode of another family");
        assert!(
            error.to_string().contains("another harness family"),
            "{error}"
        );

        let mut missing = shipped();
        missing["harnessFamilies"]
            .as_object_mut()
            .unwrap()
            .remove("opencode-cli");
        let error = validate_document(&missing).expect_err("missing family");
        assert!(
            error
                .to_string()
                .contains("must declare the code family opencode-cli"),
            "{error}"
        );
    }

    #[test]
    fn a_family_may_never_declare_an_authority_widening_option() {
        for (family, option) in [
            (harness::CLAUDE_CODE, "--dangerously-skip-permissions"),
            (harness::CLAUDE_CODE, "--fallback-model"),
            (
                harness::CODEX_CLI,
                "--dangerously-bypass-approvals-and-sandbox",
            ),
            (harness::OPENCODE_CLI, "--auto"),
        ] {
            let mut document = shipped();
            let optional = &mut document["harnessFamilies"][family]["optionalCapabilities"];
            optional[harness::code_optional(family)[0]]["option"] = json!(option);
            let error = validate_document(&document).expect_err(option);
            assert!(
                error.to_string().contains("is refused"),
                "{option}: {error}"
            );
        }
    }
}

//! Deterministic, provider-neutral Work Packet contracts.
//!
//! This module owns the data that is given to a Worker.  Provider routing is
//! resolved from a frozen manifest, staged skills are bound by content digest,
//! and no Worker supplied prose can widen authority.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::harness;

pub mod lint;

pub const BRIEF_VERSION: &str = "orch-brief-v2";
pub const MAX_SKILL_BYTES: usize = 256 * 1024;

const MAX_DECISION_TEXT_CHARS: usize = 4096;
const DECISION_FRAME_INSTRUCTION: &str = "Before code, give a concise decision summary covering problem and premises, solution requirements, feasible candidates, the chosen candidate with rationale, and the expected observable result. Root supplies premises in Outcome and Must know, and requirements in Deliverables, Constraints, Non-goals, Acceptance oracles and any Boundary contracts. Use stable candidate IDs and reference one in choice. One candidate is enough when its rationale explains why alternatives add no value or are excluded; never invent alternatives. Use null choice or no candidates only for needs_context or conflict and explain the missing fact or contradiction. This is a decision summary, not private chain-of-thought. Root checks its meaning against the frozen contract.";

fn decision_frame_marker() -> Value {
    json!({"schema_version": 1, "required": true, "answer_field": "decision_frame"})
}

/// A frozen marker distinguishes new Briefs from historical receipts. No
/// recompilation, task-role exemption or caller opt-out is involved.
pub fn requires_decision_frame(compiled: &Value) -> Result<bool> {
    let stable = compiled["stable_prefix"]
        .as_str()
        .ok_or_else(|| contract("compiled Brief stable prefix is invalid"))?;
    let stable: Value = serde_json::from_str(stable)
        .map_err(|error| contract(format!("compiled Brief stable prefix is not JSON: {error}")))?;
    let stable = object(&stable, "compiled Brief stable prefix")?;
    let Some(marker) = stable.get("decision_frame_contract") else {
        return Ok(false);
    };
    if *marker != decision_frame_marker() {
        return Err(contract(
            "compiled Brief decision_frame_contract is unsupported",
        ));
    }
    if !compiled["markdown"]
        .as_str()
        .is_some_and(|markdown| markdown.contains(DECISION_FRAME_INSTRUCTION))
    {
        return Err(contract(
            "decision frame instruction is missing from the compiled Brief markdown",
        ));
    }
    Ok(true)
}

pub fn decision_frame_skeleton() -> Value {
    json!({
        "schema_version": 1,
        "problem_and_premises": "",
        "solution_requirements": "",
        "candidates": [{"id": "", "approach": "", "feasibility": ""}],
        "choice": {"candidate_id": "", "rationale": ""},
        "expected_observable_result": "",
    })
}

fn decision_text(value: &Value, name: &str) -> Result<String> {
    let text = nonempty(value, name)?;
    if value.as_str().expect("validated string").chars().count() > MAX_DECISION_TEXT_CHARS {
        return Err(contract(format!(
            "{name} exceeds {MAX_DECISION_TEXT_CHARS} characters"
        )));
    }
    Ok(text)
}

/// Structural gate shared by prepared understanding and Root's delivery check.
/// It validates decision summaries, not their semantic correctness or timing.
pub fn validate_decision_frame(frame: &Value, status: &str) -> Result<()> {
    if !matches!(status, "aligned" | "needs_context" | "conflict") {
        return Err(contract(
            "decision frame status must be aligned, needs_context, or conflict",
        ));
    }
    let frame = object(frame, "decision_frame")?;
    exact_fields(
        frame,
        &[
            "schema_version",
            "problem_and_premises",
            "solution_requirements",
            "candidates",
            "choice",
            "expected_observable_result",
        ],
        "decision_frame",
    )?;
    if frame["schema_version"].as_u64() != Some(1) {
        return Err(contract("decision_frame schema_version must be 1"));
    }
    for field in [
        "problem_and_premises",
        "solution_requirements",
        "expected_observable_result",
    ] {
        decision_text(&frame[field], &format!("decision_frame.{field}"))?;
    }
    let candidates = frame["candidates"]
        .as_array()
        .ok_or_else(|| contract("decision_frame.candidates must be a list"))?;
    let mut ids = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let name = format!("decision_frame.candidates[{index}]");
        let candidate = object(candidate, &name)?;
        exact_fields(candidate, &["id", "approach", "feasibility"], &name)?;
        let id = decision_text(&candidate["id"], &format!("{name}.id"))?;
        if !ids.insert(id) {
            return Err(contract("decision_frame candidate IDs must be unique"));
        }
        decision_text(&candidate["approach"], &format!("{name}.approach"))?;
        decision_text(&candidate["feasibility"], &format!("{name}.feasibility"))?;
    }
    if frame["choice"].is_null() {
        if status == "aligned" {
            return Err(contract(
                "aligned decision_frame must choose a feasible candidate",
            ));
        }
    } else {
        let choice = object(&frame["choice"], "decision_frame.choice")?;
        exact_fields(
            choice,
            &["candidate_id", "rationale"],
            "decision_frame.choice",
        )?;
        let id = decision_text(
            &choice["candidate_id"],
            "decision_frame.choice.candidate_id",
        )?;
        if !ids.contains(&id) {
            return Err(contract(
                "decision_frame.choice must reference an existing candidate",
            ));
        }
        decision_text(&choice["rationale"], "decision_frame.choice.rationale")?;
    }
    Ok(())
}

/// Version of the Root-approved engineering control set.
///
/// The version travels inside the compiled Brief, so changing a control text
/// changes the compiled digest, the prepared envelope digest and therefore the
/// understanding that may be accepted against it. An envelope prepared under an
/// older set version stays readable and is never rewritten.
pub const PREPARATION_CONTROL_SET_VERSION: &str = "prep-controls-v2";
/// The selection-request role that receives the coding controls.
pub const IMPLEMENTATION_TASK_ROLE: &str = "implementation";
/// Stable control identities, in compiled order.
pub const PREPARATION_CONTROL_IDS: [&str; 4] = [
    "boundary-contract",
    "independent-oracle",
    "failure-paths",
    "protected-oracle",
];
const MAX_CONTROL_TEXT_CHARS: usize = 800;
const MAX_PREPARATION_CONTROLS: usize = 8;
const CONTROL_FIELDS: &[&str] = &["id", "version", "instruction", "evidence"];
const CONTROL_MARKER_FIELDS: &[&str] = &["set_version", "scope", "digest", "bound"];
const CONTROL_SCOPES: &[&str] = &[
    "implementation",
    "non_implementation",
    "unclassified_task_role",
];

/// Root-approved engineering controls as (id, version, instruction, evidence).
///
/// These are explicit engineering instructions Root accepted from observed
/// failures. They are not comparable empirical claims about any model, and no
/// project-specific lesson is ever promoted into this set: scoped lessons stay
/// in the lesson registry.
const PREPARATION_CONTROLS: [(&str, &str, &str, &str); 4] = [
    (
        "boundary-contract",
        "v2",
        "Name the actual producer and consumer of each changed value. Use this project's supplied definitions, units, identities and missing-value schema. At a risky boundary, predict the consumer-visible result of the supplied discriminating case in the existing UnderstandingReceipt fields and indexed mappings before code. Missing definition or case requires a named Context Request, not a guessed meaning or new receipt field. Root checks predictions against its independently frozen expected result; agreement between Workers and copied IDs is not proof. Preserve all relevant meanings by narrowing the packet, never by a top-N cut.",
        "Root observed individually correct components with unbound meaning, incompatible missing-value assumptions, and a review proposing receipt fields without checking the actual schema. The owner accepted scoped prediction cases inside the existing understanding turn.",
    ),
    (
        "independent-oracle",
        "v2",
        "Before accepting a fix, use a discriminating check against a plausible wrong implementation and the actual consumer. Root owns final expected results; a test repeating the implementation's assumptions proves nothing. Use a property test only for a sourced invariant with explicit input domain, units and exceptions, an independent oracle and reproducible counterexample. A bounded example or consumer test is sufficient when it detects the defect. Existing types and narrow contracts reduce sufficient context; mandatory layers, traits and whole-project refactors do not.",
        "Root observed fixtures that reproduced the implementation's assumptions about tariff, launch commit and admission time, so they passed against a wrong implementation.",
    ),
    (
        "failure-paths",
        "v2",
        "Enumerate exits before and after the external call, and check the next real consumer after success, failure, cleanup and replay when relevant. Preserved data alone does not prove reopen or resume works. Ownership and permission claims need authoritative provenance, not a directory shape or a later successful run. Preserve preexisting unknown contents. A failure after the call still records observed usage; a failure before it stays durable, and unknown cost is unknown rather than zero.",
        "Root observed failures that lost usage, cleanup that preserved source but broke the next cell-open consumer, and directory/marker assumptions that granted deletion authority over unknown content.",
    ),
    (
        "protected-oracle",
        "v1",
        "A Root-owned gate or oracle path named in a diagnostic is not a source grant. Use the supplied public contract and failure facts, never open that path or retry a denied one with another tool, and return a named Context Request stating the missing fact and why it changes the task. A missing public contract is needs_context before coding, never a weakened sandbox or a hidden error.",
        "Root observed a correction attempt terminate because it tried to read a protected Root oracle source that a diagnostic path had named.",
    ),
];

const REQUIRED_PACKET_FIELDS: &[&str] = &[
    "packet_id",
    "task_family",
    "outcome",
    "deliverables",
    "non_goals",
    "constraints",
    "acceptance_oracles",
    "context_plan",
    "authority",
    "stop_conditions",
];
const FORBIDDEN_PACKET_FIELDS: &[&str] = &[
    "provider",
    "model",
    "harness",
    "reasoning",
    "agent_mode",
    "tools_mode",
];
const REQUIRED_SIGNALS: &[&str] = &[
    "new_task_family",
    "past_understanding_error",
    "cross_disciplinary",
    "medical_or_business",
    "external_effect",
];
const SKIP_SIGNALS: &[&str] = &["exact_verification", "mechanical_change", "proven_repeat"];

#[derive(Debug, Error)]
pub enum BriefError {
    #[error("{0}")]
    Contract(String),
    #[error("skill preflight: {0}")]
    Skill(String),
    /// A packet asked a route whose capability profile is read-only for a
    /// write grant.
    #[error(
        "route {route_id} uses read-only capability profile {capability_profile} and refuses writable paths"
    )]
    ReadOnlyRoute {
        route_id: String,
        capability_profile: String,
    },
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, BriefError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteIdentity {
    pub route_id: String,
    pub provider: String,
    pub model: String,
    pub harness: String,
    pub harness_release: String,
    pub reasoning: String,
    pub agent_mode: String,
    pub capability_profile: String,
}

#[derive(Clone, Debug)]
struct LoadedRoute {
    identity: RouteIdentity,
    harness_commit: String,
    native_preset: String,
    required_skills: Vec<String>,
    input_policy: String,
    training_policy: Option<String>,
}

fn contract(message: impl Into<String>) -> BriefError {
    BriefError::Contract(message.into())
}

pub fn canonical_json(value: &Value) -> Result<String> {
    serde_json::to_string(value).map_err(|error| contract(format!("cannot encode JSON: {error}")))
}

pub fn digest(value: &Value) -> Result<String> {
    Ok(hex::encode(Sha256::digest(
        canonical_json(value)?.as_bytes(),
    )))
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn require_sha256(value: &Value, name: &str) -> Result<String> {
    let text = nonempty(value, name)?;
    if text.len() != 64
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(contract(format!(
            "{name} must be a lowercase SHA-256 digest"
        )));
    }
    Ok(text)
}

pub fn nonempty(value: &Value, name: &str) -> Result<String> {
    let Some(text) = value.as_str() else {
        return Err(contract(format!("{name} must be a non-empty string")));
    };
    let normalized = text.trim();
    if normalized.is_empty() {
        return Err(contract(format!("{name} must be a non-empty string")));
    }
    Ok(normalized.to_owned())
}

fn packet_text(value: &Value, name: &str) -> Result<String> {
    let text = nonempty(value, name)?;
    if text.contains('\n') || text.contains('\r') || text.contains("```") {
        return Err(contract(format!(
            "{name} must not inject Markdown structure"
        )));
    }
    Ok(text)
}

pub fn string_list(value: &Value, name: &str) -> Result<Vec<String>> {
    let Some(items) = value.as_array() else {
        return Err(contract(format!(
            "{name} must be a list of non-empty strings"
        )));
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| nonempty(item, &format!("{name}[{index}]")))
        .collect()
}

fn packet_string_list(value: &Value, name: &str) -> Result<Vec<String>> {
    string_list(value, name)?
        .into_iter()
        .enumerate()
        .map(|(index, item)| packet_text(&Value::String(item), &format!("{name}[{index}]")))
        .collect()
}

fn object<'a>(value: &'a Value, name: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| contract(format!("{name} must be an object")))
}

fn exact_fields(map: &Map<String, Value>, expected: &[&str], name: &str) -> Result<()> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = expected.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(contract(format!("{name} has unknown or missing fields")));
    }
    Ok(())
}

pub fn validate_packet(packet: &Value) -> Result<()> {
    let map = object(packet, "Work Packet")?;
    if map.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err(contract("Work Packet schema_version must be 1"));
    }
    let forbidden = FORBIDDEN_PACKET_FIELDS
        .iter()
        .filter(|field| map.contains_key(**field))
        .copied()
        .collect::<Vec<_>>();
    if !forbidden.is_empty() {
        return Err(contract(format!(
            "provider-specific fields belong in route facts: {}",
            forbidden.join(", ")
        )));
    }
    for field in REQUIRED_PACKET_FIELDS {
        if !map.contains_key(*field) {
            return Err(contract(format!("Work Packet missing {field}")));
        }
    }
    for field in ["packet_id", "task_family", "outcome"] {
        packet_text(&map[field], field)?;
    }
    match map
        .get("data_classification")
        .and_then(Value::as_str)
        .unwrap_or("private")
    {
        "public" | "private" | "confidential" => {}
        _ => {
            return Err(contract(
                "data_classification must be public, private, or confidential",
            ));
        }
    }
    for field in [
        "deliverables",
        "non_goals",
        "constraints",
        "acceptance_oracles",
        "stop_conditions",
    ] {
        packet_string_list(&map[field], field)?;
    }
    let context = object(&map["context_plan"], "context_plan")?;
    exact_fields(
        context,
        &["must_know", "may_discover", "excluded", "relevant_failures"],
        "context_plan",
    )?;
    for field in ["must_know", "may_discover", "excluded", "relevant_failures"] {
        packet_string_list(&context[field], &format!("context_plan.{field}"))?;
    }

    let boundaries = map
        .get("boundary_contracts")
        .map(|value| {
            value
                .as_array()
                .ok_or_else(|| contract("boundary_contracts must be a list"))
        })
        .transpose()?
        .cloned()
        .unwrap_or_default();
    let oracle_count = map["acceptance_oracles"].as_array().map_or(0, Vec::len);
    let mut contract_ids = BTreeSet::new();
    for (index, boundary) in boundaries.iter().enumerate() {
        let prefix = format!("boundary_contracts[{index}]");
        let boundary = object(boundary, &prefix)?;
        exact_fields(
            boundary,
            &["contract_id", "relation", "evidence", "oracle_index"],
            &prefix,
        )?;
        let contract_id = packet_text(&boundary["contract_id"], &format!("{prefix}.contract_id"))?;
        if !contract_ids.insert(contract_id.clone()) {
            return Err(contract(format!(
                "duplicate boundary contract_id: {contract_id}"
            )));
        }
        let relation = packet_text(&boundary["relation"], &format!("{prefix}.relation"))?;
        if !matches!(relation.as_str(), "consumes" | "provides" | "changes") {
            return Err(contract(format!(
                "{prefix}.relation must be consumes, provides, or changes"
            )));
        }
        packet_text(&boundary["evidence"], &format!("{prefix}.evidence"))?;
        let Some(oracle_index) = boundary["oracle_index"].as_u64() else {
            return Err(contract(format!(
                "{prefix}.oracle_index must reference an acceptance oracle"
            )));
        };
        if oracle_index as usize >= oracle_count {
            return Err(contract(format!(
                "{prefix}.oracle_index must reference an acceptance oracle"
            )));
        }
    }

    let authority = object(&map["authority"], "authority")?;
    exact_fields(
        authority,
        &["acceptance_owner", "worker_may_decide"],
        "authority",
    )?;
    packet_text(&authority["acceptance_owner"], "authority.acceptance_owner")?;
    packet_string_list(
        &authority["worker_may_decide"],
        "authority.worker_may_decide",
    )?;

    let lessons = map
        .get("candidate_lessons")
        .map(|value| {
            value
                .as_array()
                .ok_or_else(|| contract("candidate_lessons must contain at most 3 entries"))
        })
        .transpose()?
        .cloned()
        .unwrap_or_default();
    if lessons.len() > 3 {
        return Err(contract("candidate_lessons must contain at most 3 entries"));
    }
    for (index, lesson) in lessons.iter().enumerate() {
        let lesson = object(lesson, &format!("candidate_lessons[{index}]"))?;
        for field in [
            "version",
            "cause",
            "falsifier",
            "holdout",
            "expiry",
            "rollback",
        ] {
            packet_text(
                lesson.get(field).unwrap_or(&Value::Null),
                &format!("candidate_lessons[{index}].{field}"),
            )?;
        }
    }
    Ok(())
}

pub fn packet_context_digest(packet: &Value) -> Result<String> {
    validate_packet(packet)?;
    let map = object(packet, "Work Packet")?;
    let context = map["context_plan"].clone();
    let value = match map.get("boundary_contracts").and_then(Value::as_array) {
        Some(boundaries) if !boundaries.is_empty() => json!({
            "context_plan": context,
            "boundary_contracts": boundaries,
        }),
        _ => context,
    };
    digest(&value)
}

fn manifest_entry<'a>(manifest: &'a Value, section: &str, id: &str) -> Result<&'a Value> {
    manifest
        .get(section)
        .and_then(Value::as_object)
        .and_then(|entries| entries.get(id))
        .ok_or_else(|| contract(format!("unknown or incomplete route: {id}")))
}

fn entry_text(entry: &Value, field: &str, label: &str) -> Result<String> {
    nonempty(
        entry.get(field).unwrap_or(&Value::Null),
        &format!("{label}.{field}"),
    )
}

/// The harness family a route binds.  A route that still binds a release
/// through `harnessId` is refused: the release is observed, never declared.
fn bound_family(route: &Value, route_id: &str) -> Result<String> {
    if route.get("harnessId").is_some() {
        return Err(contract(format!(
            "route {route_id} binds a harness release; bind a harnessFamily instead"
        )));
    }
    entry_text(route, "harnessFamily", "route")
}

/// The harness family `route_id` binds, so a caller can observe that
/// harness before it prepares or compiles for the route.
pub fn route_harness_family(manifest: &Value, route_id: &str) -> Result<String> {
    bound_family(manifest_entry(manifest, "routes", route_id)?, route_id)
}

/// Load one selectable route with the harness observed for it.
///
/// The identity's `harness` is the route's family and its `harness_release`
/// and commit are the ones `observed` read from the installed executable, so
/// a prepared delegation seals what will actually run.  Error modes: an
/// unknown, unproven or unselectable route, a release-bound route, an unknown
/// family, or an observation of another family.
fn load_route(manifest: &Value, route_id: &str, observed: &harness::Seal) -> Result<LoadedRoute> {
    if manifest.get("schemaVersion").and_then(Value::as_u64) != Some(2) {
        return Err(contract("manifest schemaVersion must be 2"));
    }
    let route = manifest_entry(manifest, "routes", route_id)?;
    if route.get("status").and_then(Value::as_str) != Some("proven") {
        return Err(contract(format!("route {route_id} is not proven")));
    }
    if route.get("selectionEnabled").and_then(Value::as_bool) != Some(true) {
        return Err(contract(format!(
            "route {route_id} is not explicitly enabled for new selection"
        )));
    }
    let family = bound_family(route, route_id)?;
    let mode_id = entry_text(route, "agentModeId", "route")?;
    let model_id = entry_text(route, "modelTargetId", "route")?;
    let profile_id = entry_text(route, "capabilityProfileId", "route")?;
    harness::Registry::for_manifest(manifest)
        .and_then(|families| families.require(&family).map(|_| ()))
        .map_err(|cause| contract(format!("route {route_id}: {cause}")))?;
    if observed.family != family {
        return Err(contract(format!(
            "route {route_id} binds harness family {family}, not the observed {}",
            observed.family
        )));
    }
    if observed.release.trim().is_empty() || observed.sha256.len() != 64 {
        return Err(contract(format!(
            "route {route_id} needs an observed harness release and digest"
        )));
    }
    let mode = manifest_entry(manifest, "agentModes", &mode_id)?;
    let model = manifest_entry(manifest, "modelTargets", &model_id)?;
    let profile = manifest_entry(manifest, "capabilityProfiles", &profile_id)?;
    // A new preparation never binds a retired identity; stored packets that
    // name one stay readable because they are parsed, not loaded, here.
    if let Some(reason) = crate::routing::retired_model_identity(
        model
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    ) {
        return Err(contract(format!(
            "route {route_id} targets a retired model identity: {reason}"
        )));
    }
    let bound_model = prepared_model(manifest, route_id, model)?;
    if mode.get("status").and_then(Value::as_str) != Some("proven") {
        return Err(contract(format!("agent mode {mode_id} is not proven")));
    }
    if mode.get("harnessFamily").and_then(Value::as_str) != Some(family.as_str()) {
        return Err(contract(
            "route agent mode belongs to another harness family",
        ));
    }
    let required_skills = string_list(
        profile.get("requiredSkills").unwrap_or(&Value::Null),
        "capabilityProfile.requiredSkills",
    )?;
    Ok(LoadedRoute {
        identity: RouteIdentity {
            route_id: route_id.to_owned(),
            provider: entry_text(model, "provider", "modelTarget")?,
            model: bound_model,
            harness: family,
            harness_release: observed.release.clone(),
            reasoning: entry_text(model, "reasoning", "modelTarget")?,
            agent_mode: mode_id,
            capability_profile: profile_id,
        },
        harness_commit: format!("sha256:{}", observed.sha256),
        native_preset: entry_text(mode, "nativePreset", "agentMode")?,
        required_skills,
        input_policy: profile
            .get("inputPolicy")
            .and_then(Value::as_str)
            .unwrap_or("standard")
            .to_owned(),
        training_policy: model
            .get("trainingPolicy")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// The exact model a new preparation binds for one model target.
///
/// A target that names a registry family binds that family's latest at this
/// moment, so a prepared delegation is strict from here on.  A target without
/// a family binds its own exact `model`.
fn prepared_model(manifest: &Value, route_id: &str, target: &Value) -> Result<String> {
    let Some(family) = target.get("family").and_then(Value::as_str) else {
        return entry_text(target, "model", "modelTarget");
    };
    let registry = crate::models::Registry::for_manifest(manifest)
        .map_err(|cause| contract(format!("route {route_id}: {cause}")))?;
    registry.latest(family).map(str::to_owned).ok_or_else(|| {
        contract(format!(
            "route {route_id} names unknown model family {family}"
        ))
    })
}

/// The identity a new preparation binds: the route with the harness release
/// and digest observed for it.
pub fn route_identity(
    manifest: &Value,
    route_id: &str,
    observed: &harness::Seal,
) -> Result<RouteIdentity> {
    Ok(load_route(manifest, route_id, observed)?.identity)
}

/// Refuse a write grant on a route whose capability profile is read-only.
///
/// A packet requests writes through a nonempty
/// `execution_binding.writable_paths`; any other non-empty value there is
/// treated as a request too.  This runs before the qualification gate, so a
/// write request on a read-only reviewer route is named as such instead of
/// being hidden behind "not proven".
pub fn assert_route_write_scope(manifest: &Value, route_id: &str, packet: &Value) -> Result<()> {
    let requests_write = match packet
        .get("execution_binding")
        .and_then(|binding| binding.get("writable_paths"))
    {
        None | Some(Value::Null) => false,
        Some(Value::Array(paths)) => !paths.is_empty(),
        Some(_) => true,
    };
    if !requests_write {
        return Ok(());
    }
    let route = manifest_entry(manifest, "routes", route_id)?;
    let profile_id = entry_text(route, "capabilityProfileId", "route")?;
    let profile = manifest_entry(manifest, "capabilityProfiles", &profile_id)?;
    if matches!(
        profile.get("permissions").and_then(Value::as_str),
        Some("read-only" | "public-read-only")
    ) {
        return Err(BriefError::ReadOnlyRoute {
            route_id: route_id.to_owned(),
            capability_profile: profile_id,
        });
    }
    Ok(())
}

pub fn understanding_policy(signals: &Value) -> Result<Value> {
    let map = object(signals, "understanding signals")?;
    if map.values().any(|value| !value.is_boolean()) {
        return Err(contract("understanding signals must be a boolean object"));
    }
    let allowed = REQUIRED_SIGNALS
        .iter()
        .chain(SKIP_SIGNALS)
        .copied()
        .collect::<BTreeSet<_>>();
    let unknown = map
        .keys()
        .map(String::as_str)
        .filter(|key| !allowed.contains(key))
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        return Err(contract(format!(
            "unknown understanding signals: {}",
            unknown.join(", ")
        )));
    }
    let reasons = REQUIRED_SIGNALS
        .iter()
        .filter(|name| map.get(**name).and_then(Value::as_bool) == Some(true))
        .copied()
        .collect::<Vec<_>>();
    if !reasons.is_empty() {
        return Ok(json!({"policy": "required", "reasons": reasons}));
    }
    let skips = SKIP_SIGNALS
        .iter()
        .filter(|name| map.get(**name).and_then(Value::as_bool) == Some(true))
        .copied()
        .collect::<Vec<_>>();
    if skips.is_empty() {
        Ok(json!({"policy": "required", "reasons": ["unproven_task_class"]}))
    } else {
        Ok(json!({"policy": "skip", "reasons": skips}))
    }
}

pub fn effective_understanding_policy(packet: &Value, signals: &Value) -> Result<Value> {
    let mut policy = understanding_policy(signals)?;
    let has_boundaries = packet
        .get("boundary_contracts")
        .and_then(Value::as_array)
        .is_some_and(|items| !items.is_empty());
    if has_boundaries {
        let mut reasons = policy["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|reason| REQUIRED_SIGNALS.contains(reason))
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        reasons.insert("boundary_contract".to_owned());
        policy = json!({"policy": "required", "reasons": reasons});
    }
    Ok(policy)
}

fn preflight_skills(skills: &[String], skills_root: &Path) -> Result<Value> {
    let root = skills_root
        .canonicalize()
        .map_err(|source| BriefError::Io {
            path: skills_root.to_path_buf(),
            source,
        })?;
    let mut documents = Vec::with_capacity(skills.len());
    for name in skills {
        let handle = root.join(name);
        let skill_dir = handle.canonicalize().map_err(|_| {
            BriefError::Skill(format!(
                "required skill '{name}' is missing under {}",
                root.display()
            ))
        })?;
        if !skill_dir.starts_with(&root) {
            return Err(BriefError::Skill(format!(
                "required skill '{name}' escapes the skills root via symlink"
            )));
        }
        let skill_path = skill_dir.join("SKILL.md");
        let resolved = skill_path.canonicalize().map_err(|_| {
            BriefError::Skill(format!(
                "required skill '{name}' is not a resolvable skill directory with a SKILL.md file"
            ))
        })?;
        if !resolved.starts_with(&root) || !resolved.is_file() {
            return Err(BriefError::Skill(format!(
                "'{name}/SKILL.md' escapes the skills root via symlink"
            )));
        }
        let content = fs::read(&resolved).map_err(|source| BriefError::Io {
            path: resolved.clone(),
            source,
        })?;
        if content.len() > MAX_SKILL_BYTES {
            return Err(BriefError::Skill(format!(
                "'{name}/SKILL.md' exceeds {MAX_SKILL_BYTES} bytes"
            )));
        }
        documents.push(json!({
            "name": name,
            "skill_md_sha256": sha256_bytes(&content),
        }));
    }
    Ok(json!({
        "schema_version": 1,
        "skills_root": root.to_string_lossy(),
        "skills": skills,
        "skill_documents": documents,
    }))
}

/// Why a preparation carries, or does not carry, the coding controls.
///
/// Only an implementation Brief pays for them. Another declared role, or a
/// request that declares no role at all, records its own reason instead of
/// implying that an implementation received controls.
pub fn preparation_control_scope(task_role: Option<&str>) -> &'static str {
    match task_role {
        Some(role) if role == IMPLEMENTATION_TASK_ROLE => "implementation",
        Some(_) => "non_implementation",
        None => "unclassified_task_role",
    }
}

fn controls_for_scope(scope: &str) -> Value {
    if scope != "implementation" {
        return json!([]);
    }
    Value::Array(
        PREPARATION_CONTROLS
            .iter()
            .map(|(id, version, instruction, evidence)| {
                json!({
                    "id": id,
                    "version": version,
                    "instruction": instruction,
                    "evidence": evidence,
                })
            })
            .collect(),
    )
}

/// The controls a new preparation binds for this selection-request role.
pub fn preparation_controls(task_role: Option<&str>) -> Value {
    controls_for_scope(preparation_control_scope(task_role))
}

/// The compiled marker that makes a new-format Brief distinguishable.
fn preparation_control_marker(controls: &Value, scope: &str) -> Result<Value> {
    let bound = controls
        .as_array()
        .ok_or_else(|| contract("preparation_controls must be a list"))?
        .iter()
        .map(|control| json!({"id": control["id"], "version": control["version"]}))
        .collect::<Vec<_>>();
    Ok(json!({
        "set_version": PREPARATION_CONTROL_SET_VERSION,
        "scope": scope,
        "digest": digest(controls)?,
        "bound": bound,
    }))
}

/// Bind a PreparedDelegation's `preparation_controls` to its compiled Brief.
///
/// Every Brief this compiler produces carries the marker in its stable prefix,
/// so the two formats are distinguishable: a historical envelope has neither the
/// marker nor the field and stays valid, while a new envelope that drops the
/// field, edits a control or claims implementation scope without the mandatory
/// set is refused. The instruction text must also be present in the markdown, so
/// the controls reach the Worker instead of decorating the envelope.
pub fn assert_preparation_controls(compiled: &Value, controls: Option<&Value>) -> Result<()> {
    let stable = compiled
        .get("stable_prefix")
        .and_then(Value::as_str)
        .ok_or_else(|| contract("compiled Brief stable prefix is invalid"))?;
    let stable: Value = serde_json::from_str(stable)
        .map_err(|error| contract(format!("compiled Brief stable prefix is not JSON: {error}")))?;
    let (marker, controls) = match (stable.get("preparation_controls"), controls) {
        (None, None) => return Ok(()),
        (Some(_), None) => {
            return Err(contract(
                "PreparedDelegation is missing the preparation_controls its compiled Brief binds",
            ));
        }
        (None, Some(_)) => {
            return Err(contract(
                "preparation_controls need a compiled Brief that binds them",
            ));
        }
        (Some(marker), Some(controls)) => (marker, controls),
    };
    let marker_map = object(marker, "compiled Brief preparation_controls")?;
    exact_fields(
        marker_map,
        CONTROL_MARKER_FIELDS,
        "compiled Brief preparation_controls",
    )?;
    let scope = marker["scope"].as_str().unwrap_or_default();
    if !CONTROL_SCOPES.contains(&scope) {
        return Err(contract(
            "compiled Brief preparation control scope is unsupported",
        ));
    }
    let items = controls
        .as_array()
        .ok_or_else(|| contract("preparation_controls must be a list"))?;
    if items.len() > MAX_PREPARATION_CONTROLS {
        return Err(contract(format!(
            "preparation_controls must contain at most {MAX_PREPARATION_CONTROLS} entries"
        )));
    }
    let markdown = compiled
        .get("markdown")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut bound = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let name = format!("preparation_controls[{index}]");
        let control = object(item, &name)?;
        exact_fields(control, CONTROL_FIELDS, &name)?;
        for field in CONTROL_FIELDS {
            let text = packet_text(&control[*field], &format!("{name}.{field}"))?;
            if text.chars().count() > MAX_CONTROL_TEXT_CHARS {
                return Err(contract(format!(
                    "{name}.{field} exceeds {MAX_CONTROL_TEXT_CHARS} characters"
                )));
            }
        }
        if !markdown.contains(control["instruction"].as_str().unwrap_or_default()) {
            return Err(contract(format!(
                "{name} instruction is missing from the compiled Brief markdown"
            )));
        }
        bound.push(json!({"id": control["id"], "version": control["version"]}));
    }
    if marker["digest"] != Value::String(digest(controls)?)
        || marker["bound"] != Value::Array(bound)
    {
        return Err(contract(
            "preparation_controls do not match the compiled Brief binding",
        ));
    }
    // An envelope prepared under an older control set stays readable through its
    // own digest binding. The current set is mandatory and exact.
    if marker["set_version"] == Value::String(PREPARATION_CONTROL_SET_VERSION.to_owned())
        && *controls != controls_for_scope(scope)
    {
        return Err(contract(
            "preparation_controls are not the Root-approved set for this scope",
        ));
    }
    Ok(())
}

fn bullets(values: &[String]) -> String {
    if values.is_empty() {
        "- none".to_owned()
    } else {
        values
            .iter()
            .map(|value| format!("- {value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Compile a Brief without a declared selection-request role.
///
/// The role lives in the selection request, so a direct compile has none and its
/// control list is empty with an explicit unclassified reason.
pub fn compile_brief(
    packet: &Value,
    manifest: &Value,
    route_id: &str,
    skills: &[String],
    signals: &Value,
    skills_root: &Path,
    observed: &harness::Seal,
) -> Result<Value> {
    compile_brief_for_role(
        packet,
        manifest,
        route_id,
        skills,
        signals,
        skills_root,
        None,
        observed,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compile_brief_for_role(
    packet: &Value,
    manifest: &Value,
    route_id: &str,
    skills: &[String],
    signals: &Value,
    skills_root: &Path,
    task_role: Option<&str>,
    observed: &harness::Seal,
) -> Result<Value> {
    validate_packet(packet)?;
    assert_route_write_scope(manifest, route_id, packet)?;
    let route = load_route(manifest, route_id, observed)?;
    let classification = packet
        .get("data_classification")
        .and_then(Value::as_str)
        .unwrap_or("private");
    if route.input_policy == "public_only" && classification != "public" {
        return Err(contract(format!(
            "route {route_id} accepts only explicitly public input"
        )));
    }
    let policy = effective_understanding_policy(packet, signals)?;
    let supplied = skills.iter().cloned().collect::<BTreeSet<_>>();
    let missing = route
        .required_skills
        .iter()
        .filter(|name| !supplied.contains(*name))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(contract(format!(
            "route is missing required skills: {}",
            missing.join(", ")
        )));
    }
    let skill_preflight = preflight_skills(skills, skills_root)?;
    let mut route_facts = Map::new();
    route_facts.insert(
        "harness".into(),
        Value::String(route.identity.harness.clone()),
    );
    route_facts.insert(
        "harness_release".into(),
        Value::String(route.identity.harness_release.clone()),
    );
    route_facts.insert("harness_commit".into(), Value::String(route.harness_commit));
    route_facts.insert(
        "agent_mode".into(),
        Value::String(route.identity.agent_mode.clone()),
    );
    route_facts.insert("native_preset".into(), Value::String(route.native_preset));
    route_facts.insert(
        "model_provider".into(),
        Value::String(route.identity.provider.clone()),
    );
    route_facts.insert("model".into(), Value::String(route.identity.model.clone()));
    route_facts.insert(
        "reasoning".into(),
        Value::String(route.identity.reasoning.clone()),
    );
    route_facts.insert(
        "capability_profile".into(),
        Value::String(route.identity.capability_profile.clone()),
    );
    if route.input_policy != "standard" {
        route_facts.insert("input_policy".into(), Value::String(route.input_policy));
    }
    if let Some(training_policy) = route.training_policy {
        route_facts.insert("training_policy".into(), Value::String(training_policy));
    }
    let control_scope = preparation_control_scope(task_role);
    let controls = controls_for_scope(control_scope);
    let stable = json!({
        "brief_version": BRIEF_VERSION,
        "protocol": "orch-adaptive-briefing",
        "quality_contract": {
            "deterministic_gate": true,
            "independent_critic": true,
            "sol_acceptance": true,
            "primary_checkout_write": false,
            "real_credentials": false,
        },
        "route": route_facts,
        "skills": skills,
        "understanding_policy": policy,
        "preparation_controls": preparation_control_marker(&controls, control_scope)?,
        "decision_frame_contract": decision_frame_marker(),
    });
    let stable_text = canonical_json(&stable)?;
    let context_digest = packet_context_digest(packet)?;
    let skill_digest = digest(&json!({
        "schema_version": skill_preflight["schema_version"],
        "skill_documents": skill_preflight["skill_documents"],
    }))?;
    let map = object(packet, "Work Packet")?;
    let context = object(&map["context_plan"], "context_plan")?;
    let list = |field: &str| string_list(&map[field], field);
    let context_list = |field: &str| string_list(&context[field], &format!("context_plan.{field}"));
    let boundaries = map
        .get("boundary_contracts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut lines = vec![
        "# Scalens Adaptive Brief".to_owned(),
        String::new(),
        "## Stable cache prefix".to_owned(),
        String::new(),
        "```json".to_owned(),
        stable_text.clone(),
        "```".to_owned(),
        String::new(),
        "## Context Capsule".to_owned(),
        String::new(),
        "### Must know".to_owned(),
        bullets(&context_list("must_know")?),
        String::new(),
        "### May discover".to_owned(),
        bullets(&context_list("may_discover")?),
        String::new(),
        "### Excluded".to_owned(),
        bullets(&context_list("excluded")?),
        String::new(),
        "### Relevant prior failures".to_owned(),
        bullets(&context_list("relevant_failures")?),
        String::new(),
        "## Decision frame".to_owned(),
        String::new(),
        DECISION_FRAME_INSTRUCTION.to_owned(),
        "Use this exact decision_frame v1 shape:".to_owned(),
        "```json".to_owned(),
        canonical_json(&decision_frame_skeleton())?,
        "```".to_owned(),
        String::new(),
        "## Understanding gate".to_owned(),
        String::new(),
    ];
    if policy["policy"] == "required" {
        lines.push("Before execution, return only an orch-brief-v2 UnderstandingReceipt.".into());
        lines.push("Add decision_frame to the nine existing UnderstandingReceipt fields for this marked Brief.".into());
        let mut instruction = "Restate the observable effect and intended use. Map every deliverables[i] to acceptance_oracles[n] with the expected observation; cover every oracle or mark it irrelevant with a Brief-backed reason.".to_owned();
        if !boundaries.is_empty() {
            instruction.push_str(" Map every boundary_contracts[i] to its frozen acceptance_oracles[n]; a missing, contradictory or newly discovered boundary requires context or stop, not a guess.");
        }
        lines.push(instruction);
        // Two pilots understood the task and still failed the parser on format:
        // an invented status word and one-based oracle indices. The allowed
        // literals and the index base are stated here, at the producer.
        lines.push(
            "status must be exactly aligned, needs_context or conflict. All indices are zero-based: the first deliverable is deliverables[0] and the first acceptance oracle is acceptance_oracles[0]."
                .into(),
        );
    } else {
        lines.push("UnderstandingReceipt is skipped for this proven mechanical task.".into());
        lines.push("Return decision_frame at the beginning of the existing execution turn before code, then the delivery. Root validates the frame at delivery acceptance; no extra understanding turn or receipt digest is required. The frame does not mechanically prove pre-write ordering.".into());
        lines.push("Proceed under the frozen oracles.".into());
    }
    let control_lines = controls
        .as_array()
        .expect("control list")
        .iter()
        .map(|control| {
            format!(
                "{} ({}): {} Evidence: {}",
                control["id"].as_str().unwrap_or_default(),
                control["version"].as_str().unwrap_or_default(),
                control["instruction"].as_str().unwrap_or_default(),
                control["evidence"].as_str().unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    lines.extend([
        String::new(),
        "## Preparation controls".into(),
        String::new(),
        if control_lines.is_empty() {
            format!("- none (control scope: {control_scope})")
        } else {
            bullets(&control_lines)
        },
    ]);
    let lesson_lines = map
        .get("candidate_lessons")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(canonical_json)
        .collect::<Result<Vec<_>>>()?;
    lines.extend([
        String::new(),
        "## Candidate Lessons".into(),
        String::new(),
        bullets(&lesson_lines),
        String::new(),
        "## Task-specific tail".into(),
        String::new(),
        format!("Packet: {}", nonempty(&map["packet_id"], "packet_id")?),
        format!(
            "Task family: {}",
            nonempty(&map["task_family"], "task_family")?
        ),
    ]);
    if map.contains_key("data_classification") {
        lines.push(format!("Data classification: {classification}"));
    }
    lines.extend([
        format!("Outcome: {}", nonempty(&map["outcome"], "outcome")?),
        String::new(),
        "### Deliverables".into(),
        bullets(&list("deliverables")?),
        String::new(),
        "### Non-goals".into(),
        bullets(&list("non_goals")?),
        String::new(),
        "### Constraints".into(),
        bullets(&list("constraints")?),
    ]);
    if !boundaries.is_empty() {
        let boundary_lines = boundaries
            .iter()
            .map(canonical_json)
            .collect::<Result<Vec<_>>>()?;
        lines.extend([
            String::new(),
            "### Boundary contracts".into(),
            bullets(&boundary_lines),
        ]);
    }
    let authority = object(&map["authority"], "authority")?;
    lines.extend([
        String::new(),
        "### Acceptance oracles".into(),
        bullets(&list("acceptance_oracles")?),
        String::new(),
        "### Authority (immutable)".into(),
        format!(
            "Acceptance owner: {}",
            nonempty(&authority["acceptance_owner"], "authority.acceptance_owner")?
        ),
        "Worker may decide:".into(),
        bullets(&string_list(
            &authority["worker_may_decide"],
            "authority.worker_may_decide",
        )?),
        String::new(),
        "### Stop conditions (immutable)".into(),
        bullets(&list("stop_conditions")?),
    ]);
    let markdown = format!("{}\n", lines.join("\n"));
    Ok(json!({
        "schema_version": 1,
        "brief_version": BRIEF_VERSION,
        "packet_id": map["packet_id"],
        "route_id": route_id,
        "stable_prefix": stable_text,
        "stable_prefix_digest": sha256_bytes(stable_text.as_bytes()),
        "context_digest": context_digest,
        "skill_digest": skill_digest,
        "understanding_policy": policy,
        "invocation_plan": stable["route"],
        "markdown": markdown,
    }))
}

fn mapping_regex() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"^deliverables\[(\d+)\]\s*->\s*acceptance_oracles\[(\d+)\]\s*:\s*(.+)$")
            .expect("static mapping regex")
    })
}

fn irrelevant_regex() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"^acceptance_oracles\[(\d+)\]\s*->\s*irrelevant\s*:\s*(.+)$")
            .expect("static irrelevant regex")
    })
}

fn boundary_regex() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"^boundary_contracts\[(\d+)\]\s*->\s*acceptance_oracles\[(\d+)\]\s*:\s*(.+)$")
            .expect("static boundary regex")
    })
}

pub fn understanding_skeleton(packet: &Value) -> Result<Value> {
    validate_packet(packet)?;
    Ok(json!({
        "status": "",
        "restated_outcome": "",
        "deliverables": [],
        "non_goals": [],
        "constraints": [],
        "assumptions": [],
        "conflicts": [],
        "verification_plan": [],
        "first_action": "",
    }))
}

pub fn understanding_skeleton_for_compiled(packet: &Value, compiled: &Value) -> Result<Value> {
    let mut receipt = understanding_skeleton(packet)?;
    if requires_decision_frame(compiled)? {
        receipt["decision_frame"] = decision_frame_skeleton();
    }
    Ok(receipt)
}

/// New marked Briefs extend, rather than redefine, the legacy receipt's exact
/// field set. All original mapping/status checks run on the original fields;
/// the accepted digest includes the whole returned receipt, including the frame.
pub fn validate_understanding_for_compiled(
    receipt: &Value,
    packet: &Value,
    compiled: &Value,
    conflict_count: u64,
) -> Result<Value> {
    if !requires_decision_frame(compiled)? {
        return validate_understanding(receipt, packet, conflict_count);
    }
    let mut original_fields = object(receipt, "UnderstandingReceipt")?.clone();
    let frame = original_fields.remove("decision_frame").ok_or_else(|| {
        contract("this compiled Brief requires decision_frame in UnderstandingReceipt")
    })?;
    let mut result =
        validate_understanding(&Value::Object(original_fields), packet, conflict_count)?;
    validate_decision_frame(&frame, result["status"].as_str().expect("validated status"))?;
    result["receipt_digest"] = json!(digest(&json!({
        "packet_id": packet["packet_id"], "receipt": receipt,
    }))?);
    Ok(result)
}

pub fn validate_understanding(
    receipt: &Value,
    packet: &Value,
    conflict_count: u64,
) -> Result<Value> {
    validate_packet(packet)?;
    let receipt = object(receipt, "UnderstandingReceipt")?;
    exact_fields(
        receipt,
        &[
            "status",
            "restated_outcome",
            "deliverables",
            "non_goals",
            "constraints",
            "assumptions",
            "conflicts",
            "verification_plan",
            "first_action",
        ],
        "UnderstandingReceipt",
    )?;
    let status = receipt["status"].as_str().ok_or_else(|| {
        contract("UnderstandingReceipt status must be aligned, needs_context, or conflict")
    })?;
    if !matches!(status, "aligned" | "needs_context" | "conflict") {
        return Err(contract(
            "UnderstandingReceipt status must be aligned, needs_context, or conflict",
        ));
    }
    nonempty(&receipt["restated_outcome"], "restated_outcome")?;
    nonempty(&receipt["first_action"], "first_action")?;
    for field in [
        "deliverables",
        "non_goals",
        "constraints",
        "assumptions",
        "conflicts",
        "verification_plan",
    ] {
        string_list(&receipt[field], field)?;
    }
    let conflicts = receipt["conflicts"].as_array().expect("validated list");
    if status == "aligned" && !conflicts.is_empty() {
        return Err(contract("aligned receipt cannot contain conflicts"));
    }
    if status != "aligned" && conflicts.is_empty() {
        return Err(contract(format!(
            "{status} receipt must explain the mismatch"
        )));
    }
    let packet_map = object(packet, "Work Packet")?;
    let deliverables = packet_map["deliverables"]
        .as_array()
        .expect("validated list");
    let oracles = packet_map["acceptance_oracles"]
        .as_array()
        .expect("validated list");
    let boundaries = packet_map
        .get("boundary_contracts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut covered_deliverables = BTreeSet::new();
    let mut covered_oracles = BTreeSet::new();
    let mut covered_boundaries = BTreeSet::new();
    for (index, line) in string_list(&receipt["verification_plan"], "verification_plan")?
        .iter()
        .enumerate()
    {
        if let Some(captures) = mapping_regex().captures(line) {
            let deliverable_index = captures[1].parse::<usize>().expect("digits");
            let oracle_index = captures[2].parse::<usize>().expect("digits");
            if deliverable_index >= deliverables.len() {
                return Err(contract(format!(
                    "verification_plan[{index}] references an unknown deliverable"
                )));
            }
            if oracle_index >= oracles.len() {
                return Err(contract(format!(
                    "verification_plan[{index}] references an unknown acceptance oracle"
                )));
            }
            require_observation(&captures[3], &oracles[oracle_index], index)?;
            covered_deliverables.insert(deliverable_index);
            covered_oracles.insert(oracle_index);
        } else if let Some(captures) = boundary_regex().captures(line) {
            let boundary_index = captures[1].parse::<usize>().expect("digits");
            let oracle_index = captures[2].parse::<usize>().expect("digits");
            if boundary_index >= boundaries.len() {
                return Err(contract(format!(
                    "verification_plan[{index}] references an unknown boundary contract"
                )));
            }
            if oracle_index >= oracles.len() {
                return Err(contract(format!(
                    "verification_plan[{index}] references an unknown acceptance oracle"
                )));
            }
            if boundaries[boundary_index]["oracle_index"].as_u64() != Some(oracle_index as u64) {
                return Err(contract(format!(
                    "verification_plan[{index}] must use the boundary contract's frozen acceptance oracle"
                )));
            }
            if !covered_boundaries.insert(boundary_index) {
                return Err(contract(format!(
                    "verification_plan[{index}] maps a boundary contract more than once"
                )));
            }
            require_observation(&captures[3], &oracles[oracle_index], index)?;
            covered_oracles.insert(oracle_index);
        } else if let Some(captures) = irrelevant_regex().captures(line) {
            let oracle_index = captures[1].parse::<usize>().expect("digits");
            if oracle_index >= oracles.len() {
                return Err(contract(format!(
                    "verification_plan[{index}] references an unknown acceptance oracle"
                )));
            }
            covered_oracles.insert(oracle_index);
        } else {
            return Err(contract(format!(
                "verification_plan[{index}] must map a deliverable to an acceptance oracle or boundary contract, or mark an oracle irrelevant"
            )));
        }
    }
    if status == "aligned"
        && (covered_deliverables.len() != deliverables.len()
            || covered_oracles.len() != oracles.len()
            || covered_boundaries.len() != boundaries.len())
    {
        return Err(contract(
            "aligned receipt must cover every deliverable, boundary contract and acceptance oracle",
        ));
    }
    let receipt_value = Value::Object(receipt.clone());
    Ok(json!({
        "valid": true,
        "execute": status == "aligned",
        "stop_branch": status != "aligned" && conflict_count >= 1,
        "status": status,
        "receipt_digest": digest(&json!({
            "packet_id": packet_map["packet_id"],
            "receipt": receipt_value,
        }))?,
    }))
}

fn require_observation(observation: &str, oracle: &Value, index: usize) -> Result<()> {
    let observation = observation.trim();
    if oracle.as_str() == Some(observation)
        || ["&&", "||", ";", "`", "$("]
            .iter()
            .any(|token| observation.contains(token))
    {
        return Err(contract(format!(
            "verification_plan[{index}] must state an observation, not a shell command"
        )));
    }
    Ok(())
}

pub fn validate_attempt(
    receipt: &Value,
    packet: Option<&Value>,
    lesson_selection_digest: Option<&str>,
) -> Result<Value> {
    validate_attempt_with_skills(receipt, packet, lesson_selection_digest, None)
}

/// Prepared settlement supplies the compiler's frozen assignment, never an
/// actor's self-declared role. Standalone legacy validation keeps its pair.
pub(crate) fn validate_attempt_with_skills(
    receipt: &Value,
    packet: Option<&Value>,
    lesson_selection_digest: Option<&str>,
    expected_skills: Option<&[String]>,
) -> Result<Value> {
    let receipt = object(receipt, "AttemptReceipt")?;
    exact_fields(
        receipt,
        &[
            "schema_version",
            "packet_id",
            "status",
            "invocation_plan",
            "actors",
            "checks",
            "usage",
            "result",
        ],
        "AttemptReceipt",
    )?;
    if receipt["schema_version"].as_u64() != Some(1) {
        return Err(contract("AttemptReceipt schema_version must be 1"));
    }
    nonempty(&receipt["packet_id"], "packet_id")?;
    let status = receipt["status"].as_str().unwrap_or_default();
    if !matches!(
        status,
        "accepted_first_pass" | "accepted_after_rework" | "rejected"
    ) {
        return Err(contract("AttemptReceipt status is invalid"));
    }
    let invocation = object(
        &receipt["invocation_plan"],
        "AttemptReceipt invocation_plan",
    )?;
    let base = [
        "route_id",
        "harness",
        "harness_release",
        "model",
        "reasoning",
        "agent_mode",
        "brief_version",
        "context_digest",
        "skill_digest",
        "understanding_policy",
        "understanding_receipt_digest",
    ];
    let mut with_selection = base.to_vec();
    with_selection.push("lesson_selection_digest");
    let actual = invocation
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let base_set = base.into_iter().collect::<BTreeSet<_>>();
    let selection_set = with_selection.into_iter().collect::<BTreeSet<_>>();
    if actual != base_set && actual != selection_set {
        return Err(contract(
            "AttemptReceipt invocation_plan has unknown or missing fields",
        ));
    }
    for field in [
        "route_id",
        "harness",
        "harness_release",
        "model",
        "reasoning",
        "agent_mode",
    ] {
        nonempty(&invocation[field], &format!("invocation_plan.{field}"))?;
    }
    if invocation["brief_version"] != BRIEF_VERSION {
        return Err(contract(format!(
            "invocation_plan.brief_version must be {BRIEF_VERSION}"
        )));
    }
    require_sha256(
        &invocation["context_digest"],
        "invocation_plan.context_digest",
    )?;
    require_sha256(&invocation["skill_digest"], "invocation_plan.skill_digest")?;
    match invocation["understanding_policy"].as_str() {
        Some("required") => {
            require_sha256(
                &invocation["understanding_receipt_digest"],
                "invocation_plan.understanding_receipt_digest",
            )?;
        }
        Some("skip") if invocation["understanding_receipt_digest"].is_null() => {}
        Some("skip") => {
            return Err(contract(
                "skipped understanding must not invent a receipt digest",
            ));
        }
        _ => {
            return Err(contract(
                "invocation_plan.understanding_policy must be required or skip",
            ));
        }
    }
    if let Some(value) = invocation.get("lesson_selection_digest") {
        require_sha256(value, "invocation_plan.lesson_selection_digest")?;
    }
    if let Some(expected) = lesson_selection_digest
        && invocation
            .get("lesson_selection_digest")
            .and_then(Value::as_str)
            != Some(expected)
    {
        return Err(contract(
            "AttemptReceipt does not bind the prepared lesson selection",
        ));
    }

    let actors = receipt["actors"]
        .as_array()
        .filter(|actors| !actors.is_empty())
        .ok_or_else(|| contract("AttemptReceipt actors must be a non-empty list"))?;
    let mut actor_ids = BTreeSet::new();
    let mut sessions = BTreeSet::new();
    let mut missing_skills = Vec::new();
    for (index, actor) in actors.iter().enumerate() {
        let prefix = format!("actors[{index}]");
        let actor = object(actor, &prefix)?;
        exact_fields(
            actor,
            &[
                "actor_id",
                "session_id",
                "role",
                "model",
                "agent_mode",
                "required_skills",
                "skills_invoked",
                "skill_evidence",
            ],
            &prefix,
        )?;
        for field in ["actor_id", "session_id", "role", "model", "agent_mode"] {
            nonempty(&actor[field], &format!("{prefix}.{field}"))?;
        }
        let actor_id = actor["actor_id"].as_str().expect("validated");
        let session_id = actor["session_id"].as_str().expect("validated");
        if !actor_ids.insert(actor_id) || !sessions.insert(session_id) {
            return Err(contract(
                "AttemptReceipt actor and session identities must be unique",
            ));
        }
        let required = string_list(
            &actor["required_skills"],
            &format!("{prefix}.required_skills"),
        )?
        .into_iter()
        .collect::<BTreeSet<_>>();
        let invoked = string_list(
            &actor["skills_invoked"],
            &format!("{prefix}.skills_invoked"),
        )?
        .into_iter()
        .collect::<BTreeSet<_>>();
        let expected = expected_skills
            .map(|skills| skills.iter().map(String::as_str).collect::<BTreeSet<_>>())
            .unwrap_or_else(|| BTreeSet::from(["ponytail", "orch-worker"]));
        if expected.is_empty() || expected.iter().any(|skill| !required.contains(*skill)) {
            let requirement = if expected_skills.is_none() {
                "ponytail and orch-worker".to_owned()
            } else {
                format!(
                    "the assigned skills: {}",
                    expected.into_iter().collect::<Vec<_>>().join(", ")
                )
            };
            return Err(contract(format!("{prefix} must require {requirement}")));
        }
        let missing = required.difference(&invoked).cloned().collect::<Vec<_>>();
        if !missing.is_empty() {
            missing_skills.push((prefix.clone(), missing));
        }
        if actor["skill_evidence"] != "durable_session_log" {
            return Err(contract(format!(
                "{prefix}.skill_evidence must be durable_session_log"
            )));
        }
    }
    let checks = receipt["checks"]
        .as_array()
        .filter(|checks| !checks.is_empty())
        .ok_or_else(|| contract("AttemptReceipt checks must be a non-empty list"))?;
    let mut required_skill_failure = false;
    let mut non_pass = false;
    for (index, check) in checks.iter().enumerate() {
        let check = object(check, &format!("checks[{index}]"))?;
        exact_fields(
            check,
            &["name", "status", "evidence"],
            &format!("checks[{index}]"),
        )?;
        let name = nonempty(&check["name"], &format!("checks[{index}].name"))?;
        nonempty(&check["evidence"], &format!("checks[{index}].evidence"))?;
        let check_status = check["status"].as_str().unwrap_or_default();
        if !matches!(check_status, "pass" | "fail" | "blocked") {
            return Err(contract(format!("checks[{index}].status is invalid")));
        }
        required_skill_failure |= name == "required_skills" && check_status == "fail";
        non_pass |= check_status != "pass";
    }
    if let Some((prefix, missing)) = missing_skills.first()
        && (status != "rejected" || !required_skill_failure)
    {
        return Err(contract(format!(
            "{prefix} is missing invoked skills without a rejected required_skills check: {}",
            missing.join(", ")
        )));
    }
    if status != "rejected" && non_pass {
        return Err(contract(
            "an accepted attempt cannot contain a failed or blocked check",
        ));
    }
    let usage = object(&receipt["usage"], "AttemptReceipt usage")?;
    exact_fields(
        usage,
        &[
            "input_tokens",
            "output_tokens",
            "cache_read_tokens",
            "wall_s",
        ],
        "AttemptReceipt usage",
    )?;
    for field in ["input_tokens", "output_tokens", "cache_read_tokens"] {
        if usage[field].as_u64().is_none() {
            return Err(contract(format!(
                "usage.{field} must be a non-negative integer"
            )));
        }
    }
    let wall_s = usage["wall_s"].as_f64();
    if wall_s.is_none_or(|value| !value.is_finite() || value < 0.0) {
        return Err(contract("usage.wall_s must be a non-negative number"));
    }
    nonempty(&receipt["result"], "result")?;
    if let Some(packet) = packet {
        validate_packet(packet)?;
        if receipt["packet_id"] != packet["packet_id"] {
            return Err(contract(format!(
                "AttemptReceipt packet_id {:?} does not match Work Packet packet_id {:?}",
                receipt["packet_id"], packet["packet_id"]
            )));
        }
        let has_boundaries = packet
            .get("boundary_contracts")
            .and_then(Value::as_array)
            .is_some_and(|items| !items.is_empty());
        if has_boundaries && invocation["understanding_policy"] != "required" {
            return Err(contract(
                "a Work Packet with boundary_contracts requires understanding",
            ));
        }
        if invocation["context_digest"].as_str() != Some(&packet_context_digest(packet)?) {
            return Err(contract(
                "AttemptReceipt context_digest does not bind the Work Packet context",
            ));
        }
    }
    let receipt_value = Value::Object(receipt.clone());
    Ok(json!({"valid": true, "receipt_digest": digest(&receipt_value)?}))
}

pub fn invocation_identity(compiled: &Value) -> Result<RouteIdentity> {
    let invocation = object(
        compiled.get("invocation_plan").unwrap_or(&Value::Null),
        "compiled Brief invocation_plan",
    )?;
    let expected = [
        "harness",
        "harness_release",
        "harness_commit",
        "agent_mode",
        "native_preset",
        "model_provider",
        "model",
        "reasoning",
        "capability_profile",
    ];
    let required = expected.iter().copied().collect::<BTreeSet<_>>();
    let actual = invocation
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    if !required.is_subset(&actual)
        || actual
            .difference(&required)
            .any(|key| !matches!(*key, "input_policy" | "training_policy"))
    {
        return Err(contract(
            "compiled Brief invocation_plan has unknown or missing fields",
        ));
    }
    for field in actual {
        nonempty(
            &invocation[field],
            &format!("compiled_brief.invocation_plan.{field}"),
        )?;
    }
    Ok(RouteIdentity {
        route_id: nonempty(
            compiled.get("route_id").unwrap_or(&Value::Null),
            "compiled_brief.route_id",
        )?,
        provider: nonempty(&invocation["model_provider"], "model_provider")?,
        model: nonempty(&invocation["model"], "model")?,
        harness: nonempty(&invocation["harness"], "harness")?,
        harness_release: nonempty(&invocation["harness_release"], "harness_release")?,
        reasoning: nonempty(&invocation["reasoning"], "reasoning")?,
        agent_mode: nonempty(&invocation["agent_mode"], "agent_mode")?,
        capability_profile: nonempty(&invocation["capability_profile"], "capability_profile")?,
    })
}

pub fn route_identity_json(identity: &RouteIdentity) -> Value {
    json!({
        "route_id": identity.route_id,
        "provider": identity.provider,
        "model": identity.model,
        "harness": identity.harness,
        "harness_release": identity.harness_release,
        "reasoning": identity.reasoning,
        "agent_mode": identity.agent_mode,
    })
}

pub fn read_json(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).map_err(|source| BriefError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        contract(format!(
            "{} is not valid UTF-8 JSON: {error}",
            path.display()
        ))
    })
}

pub fn sorted_string_map(value: &Value, name: &str) -> Result<BTreeMap<String, String>> {
    let map = object(value, name)?;
    map.iter()
        .map(|(key, value)| Ok((key.clone(), nonempty(value, &format!("{name}.{key}"))?)))
        .collect()
}

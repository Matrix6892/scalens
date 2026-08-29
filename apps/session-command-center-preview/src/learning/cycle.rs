use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use serde_json::{Value, json};

use super::{
    LEDGER_NAME, LearningCycle, MAX_SELECTED_LESSONS, MAX_TEXT_CHARS, Result, contract,
    digest_text, exact_fields, lesson_id, object, text, timestamp_text, validate_event,
    validate_request,
};
use crate::brief::{self, RouteIdentity};

const PREPARED_FIELDS: &[&str] = &[
    "schema_version",
    "prepared_at",
    "resolved_packet",
    "resolved_packet_digest",
    "lesson_selection_receipt",
    "compiled_brief",
    "compiled_brief_digest",
    "route_identity",
    "route_manifest_digest",
    "accepted_understanding_receipt_digest",
    "prepared_delegation_digest",
];
const BLOCKED_FIELDS: &[&str] = &[
    "schema_version",
    "status",
    "blocked_at",
    "reason",
    "source_packet_id",
    "source_packet_digest",
    "lesson_selection_receipt",
    "route_identity",
    "route_manifest_digest",
    "preparation_blocked_digest",
];
const ROUTE_FIELDS: &[&str] = &[
    "route_id",
    "provider",
    "model",
    "harness",
    "harness_release",
    "reasoning",
    "agent_mode",
];
const COMPILED_FIELDS: &[&str] = &[
    "schema_version",
    "brief_version",
    "packet_id",
    "route_id",
    "stable_prefix",
    "stable_prefix_digest",
    "context_digest",
    "skill_digest",
    "understanding_policy",
    "invocation_plan",
    "markdown",
];

#[derive(Clone, Debug)]
pub struct PreparedDelegation(Value);

impl PreparedDelegation {
    pub fn parse(value: Value) -> Result<Self> {
        validate_prepared(&value)?;
        Ok(Self(value))
    }

    pub fn value(&self) -> &Value {
        &self.0
    }

    pub fn into_value(self) -> Value {
        self.0
    }
}

#[derive(Clone, Debug)]
pub enum PrepareOutcome {
    Ready(PreparedDelegation),
    Blocked(Value),
}

impl PrepareOutcome {
    pub fn value(&self) -> &Value {
        match self {
            Self::Ready(prepared) => prepared.value(),
            Self::Blocked(value) => value,
        }
    }

    pub fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked(_))
    }
}

impl LearningCycle {
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &self,
        packet: &Value,
        selection_request: &Value,
        manifest: &Value,
        route_id: &str,
        skills: &[String],
        signals: &Value,
        skills_root: &Path,
        accepted_understanding_receipt_digest: Option<&str>,
        now: Option<&str>,
    ) -> Result<PrepareOutcome> {
        brief::validate_packet(packet)?;
        if packet
            .get("candidate_lessons")
            .and_then(Value::as_array)
            .is_some_and(|lessons| !lessons.is_empty())
        {
            return Err(contract(
                "source packet candidate_lessons must be absent or empty",
            ));
        }
        self.require_existing_ledger()?;
        let request = validate_request(selection_request)?;
        if request.get("runtime_host_route_id").and_then(Value::as_str) != Some(route_id) {
            return Err(contract(
                "selection request must bind the exact runtime_host_route_id",
            ));
        }
        let route = brief::route_identity(manifest, route_id)?;
        validate_request_route(&request, &route)?;
        if request["profile"] != route.capability_profile {
            return Err(contract(
                "selection request profile does not match the frozen route manifest",
            ));
        }
        if request["task_family"] != packet["task_family"] {
            return Err(contract(
                "selection request task_family does not match the packet",
            ));
        }
        if request["brief_version"] != brief::BRIEF_VERSION {
            return Err(contract(
                "selection request brief_version does not match the compiler",
            ));
        }
        let policy = brief::effective_understanding_policy(packet, signals)?;
        if request["understanding_policy"] != policy["policy"] {
            return Err(contract(
                "selection request understanding_policy does not match the Brief",
            ));
        }
        if let Some(digest) = accepted_understanding_receipt_digest {
            digest_text(
                &Value::String(digest.to_owned()),
                "accepted_understanding_receipt_digest",
            )?;
        }
        let selection = self.select(&request, now)?;
        validate_selection(&selection)?;
        let route_json = brief::route_identity_json(&route);
        if selection["status"] == "blocked" {
            let mut blocked = json!({
                "schema_version": 1,
                "status": "blocked",
                "blocked_at": selection["now"],
                "reason": selection["blocking"]["reason"],
                "source_packet_id": packet["packet_id"],
                "source_packet_digest": brief::digest(packet)?,
                "lesson_selection_receipt": selection,
                "route_identity": route_json,
                "route_manifest_digest": brief::digest(manifest)?,
            });
            blocked["preparation_blocked_digest"] = Value::String(brief::digest(&blocked)?);
            validate_blocked(&blocked)?;
            return Ok(PrepareOutcome::Blocked(blocked));
        }
        let mut resolved = packet.clone();
        resolved.as_object_mut().expect("validated packet").insert(
            "candidate_lessons".to_owned(),
            selection["candidate_lessons"].clone(),
        );
        let compiled =
            brief::compile_brief(&resolved, manifest, route_id, skills, signals, skills_root)?;
        if brief::invocation_identity(&compiled)? != route {
            return Err(contract(
                "compiled Brief route identity does not match the manifest preflight",
            ));
        }
        if compiled["understanding_policy"] != policy {
            return Err(contract(
                "compiled Brief understanding policy changed after selection",
            ));
        }
        validate_compiled(&compiled, &resolved, &route)?;
        let mut prepared = json!({
            "schema_version": 1,
            "prepared_at": selection["now"],
            "resolved_packet": resolved,
            "resolved_packet_digest": brief::digest(&resolved)?,
            "lesson_selection_receipt": selection,
            "compiled_brief": compiled,
            "compiled_brief_digest": brief::digest(&compiled)?,
            "route_identity": route_json,
            "route_manifest_digest": brief::digest(manifest)?,
            "accepted_understanding_receipt_digest": accepted_understanding_receipt_digest,
        });
        prepared["prepared_delegation_digest"] = Value::String(brief::digest(&prepared)?);
        Ok(PrepareOutcome::Ready(PreparedDelegation::parse(prepared)?))
    }

    pub fn settle(
        &self,
        prepared: &PreparedDelegation,
        attempt: &Value,
        event: &Value,
    ) -> Result<Value> {
        validate_prepared(prepared.value())?;
        self.require_existing_ledger()?;
        let prepared = prepared.value();
        let packet = &prepared["resolved_packet"];
        let compiled = &prepared["compiled_brief"];
        let selection = &prepared["lesson_selection_receipt"];
        let selection_digest = selection["selection_digest"]
            .as_str()
            .expect("validated selection");
        let selected = selection["selected"]
            .as_array()
            .expect("validated selection")
            .iter()
            .map(|item| {
                json!({
                    "lesson_id": item["lesson_id"],
                    "version": item["version"],
                })
            })
            .collect::<Vec<_>>();
        let lesson_application = json!({
            "selection_digest": selection_digest,
            "selected": selected,
        });
        let attempt_result =
            brief::validate_attempt(attempt, Some(packet), Some(selection_digest))?;
        let invocation = object(
            &attempt["invocation_plan"],
            "AttemptReceipt invocation_plan",
        )?;
        let route = object(
            &prepared["route_identity"],
            "PreparedDelegation route identity",
        )?;
        let bound_understanding = prepared["accepted_understanding_receipt_digest"].as_str();
        let expected_invocation = json!({
            "route_id": route["route_id"],
            "harness": route["harness"],
            "harness_release": route["harness_release"],
            "model": route["model"],
            "reasoning": route["reasoning"],
            "agent_mode": route["agent_mode"],
            "brief_version": compiled["brief_version"],
            "context_digest": compiled["context_digest"],
            "skill_digest": compiled["skill_digest"],
            "understanding_policy": compiled["understanding_policy"]["policy"],
            "understanding_receipt_digest": bound_understanding
                .map(Value::from)
                .unwrap_or_else(|| invocation["understanding_receipt_digest"].clone()),
            "lesson_selection_digest": selection_digest,
        });
        if attempt["invocation_plan"] != expected_invocation {
            return Err(contract(
                "AttemptReceipt invocation_plan does not match PreparedDelegation",
            ));
        }
        let event = validate_event(event, false)?;
        let provenance = json!({
            "attempt_receipt_digest": attempt_result["receipt_digest"],
            "prepared_delegation_digest": prepared["prepared_delegation_digest"],
            "lesson_selection_digest": selection_digest,
        });
        for field in [
            "attempt_receipt_digest",
            "prepared_delegation_digest",
            "lesson_selection_digest",
        ] {
            if event.get(field) != provenance.get(field) {
                return Err(contract(
                    "Sol event does not bind prepared and attempt provenance",
                ));
            }
        }
        let request = &selection["request"];
        for field in [
            "deployment_namespace",
            "owner_namespace",
            "project_namespace",
            "policy_namespace",
            "task_family",
            "provider",
            "model",
            "harness",
            "profile",
            "reasoning",
            "harness_release",
            "agent_mode",
            "brief_version",
            "understanding_policy",
            "toolchain_epoch",
        ] {
            if event.get(field) != request.get(field) {
                return Err(contract(
                    "Sol event identity does not match LessonSelectionReceipt",
                ));
            }
        }
        if event["context_digest"] != compiled["context_digest"] {
            return Err(contract("Sol event context_digest mismatch"));
        }
        if event["skill_digest"] != compiled["skill_digest"] {
            return Err(contract("Sol event skill_digest mismatch"));
        }
        if event["outcome"] != attempt["status"] {
            return Err(contract(
                "Sol event outcome does not match AttemptReceipt status",
            ));
        }
        let understanding = event
            .get("understanding")
            .and_then(Value::as_object)
            .ok_or_else(|| contract("Sol event lacks understanding evidence"))?;
        if understanding["packet_digest"] != prepared["resolved_packet_digest"] {
            return Err(contract("Sol event packet_digest mismatch"));
        }
        if let Some(bound) = bound_understanding
            && understanding["final_receipt_digest"] != bound
        {
            return Err(contract(
                "Sol event final UnderstandingReceipt digest mismatch",
            ));
        }
        if let Some(route_id) = request.get("runtime_host_route_id")
            && understanding["runtime_host_route_id"] != *route_id
        {
            return Err(contract("Sol event runtime_host_route_id mismatch"));
        }
        let recorded = self.record_internal(&event, Some(&lesson_application))?;
        Ok(json!({
            "schema_version": 1,
            "settled": true,
            "idempotent": !recorded["appended"].as_bool().expect("receipt"),
            "record_digest": recorded["record_digest"],
            "evidence_handle": recorded["evidence_handle"],
            "lesson_application": lesson_application,
            "attempt_receipt_digest": provenance["attempt_receipt_digest"],
            "prepared_delegation_digest": provenance["prepared_delegation_digest"],
            "lesson_selection_digest": provenance["lesson_selection_digest"],
        }))
    }
}

fn validate_selection(value: &Value) -> Result<()> {
    let receipt = object(value, "LessonSelectionReceipt")?;
    let version = receipt["schema_version"].as_u64().unwrap_or_default();
    let mut expected = vec![
        "schema_version",
        "now",
        "request",
        "request_digest",
        "candidate_lessons",
        "selected",
        "excluded",
        "mechanism",
        "selection_digest",
    ];
    if version == 2 {
        expected.extend(["status", "applicable", "blocking"]);
    } else if version != 1 {
        return Err(contract(
            "LessonSelectionReceipt schema_version is unsupported",
        ));
    }
    exact_fields(receipt, &expected, "LessonSelectionReceipt")?;
    let request = validate_request(&receipt["request"])?;
    if request != receipt["request"] {
        return Err(contract("LessonSelectionReceipt request is not normalized"));
    }
    if receipt["request_digest"] != brief::digest(&request)? {
        return Err(contract("LessonSelectionReceipt request_digest mismatch"));
    }
    digest_text(
        &receipt["request_digest"],
        "LessonSelectionReceipt.request_digest",
    )?;
    let lessons = receipt["candidate_lessons"]
        .as_array()
        .ok_or_else(|| contract("LessonSelectionReceipt candidate_lessons must be a list"))?;
    let selected = receipt["selected"]
        .as_array()
        .ok_or_else(|| contract("LessonSelectionReceipt selected must be a list"))?;
    if lessons.len() != selected.len() || selected.len() > MAX_SELECTED_LESSONS {
        return Err(contract(
            "LessonSelectionReceipt selected lessons are inconsistent",
        ));
    }
    for (index, (lesson, selection)) in lessons.iter().zip(selected).enumerate() {
        let lesson = super::validate_lesson(
            lesson,
            &format!("LessonSelectionReceipt.candidate_lessons[{index}]"),
        )?;
        if lesson != lessons[index] {
            return Err(contract(
                "LessonSelectionReceipt lesson text is not normalized",
            ));
        }
        let selection = validate_selection_item(selection, &format!("selected[{index}]"))?;
        if selection["version"] != lesson["version"] {
            return Err(contract("LessonSelectionReceipt lesson version mismatch"));
        }
    }
    let exclusions = receipt["excluded"]
        .as_array()
        .ok_or_else(|| contract("LessonSelectionReceipt exclusions must be a list"))?;
    let mut normalized_exclusions = Vec::new();
    for exclusion in exclusions {
        let exclusion = object(exclusion, "LessonSelectionReceipt exclusion")?;
        exact_fields(
            exclusion,
            &["lesson_id", "reason"],
            "LessonSelectionReceipt exclusion",
        )?;
        normalized_exclusions.push(json!({
            "lesson_id": text(&exclusion["lesson_id"], "excluded.lesson_id", 80)?,
            "reason": text(&exclusion["reason"], "excluded.reason", MAX_TEXT_CHARS)?,
        }));
    }
    if Value::Array(normalized_exclusions.clone()) != receipt["excluded"] {
        return Err(contract(
            "LessonSelectionReceipt exclusion is not normalized",
        ));
    }
    if receipt["mechanism"]
        != json!({
            "mutates_policy": false,
            "mutates_routes": false,
            "mutates_prompts": false,
            "activation_owner": "sol",
        })
    {
        return Err(contract("LessonSelectionReceipt mechanism is not bounded"));
    }
    if version == 2 {
        let applicable = receipt["applicable"]
            .as_array()
            .ok_or_else(|| contract("LessonSelectionReceipt applicable must be a list"))?;
        let applicable = applicable
            .iter()
            .enumerate()
            .map(|(index, item)| validate_selection_item(item, &format!("applicable[{index}]")))
            .collect::<Result<Vec<_>>>()?;
        let identities = applicable
            .iter()
            .map(|item| (item["lesson_id"].as_str(), item["version"].as_str()))
            .collect::<HashSet<_>>();
        if identities.len() != applicable.len() {
            return Err(contract(
                "LessonSelectionReceipt applicable contains duplicates",
            ));
        }
        if normalized_exclusions.iter().any(|item| {
            !matches!(
                item["reason"].as_str(),
                Some("inactive" | "expired" | "scope_mismatch")
            )
        }) {
            return Err(contract(
                "LessonSelectionReceipt v2 exclusion reason is invalid",
            ));
        }
        let applicable_ids = applicable
            .iter()
            .filter_map(|item| item["lesson_id"].as_str())
            .collect::<BTreeSet<_>>();
        let excluded_ids = normalized_exclusions
            .iter()
            .filter_map(|item| item["lesson_id"].as_str())
            .collect::<Vec<_>>();
        if excluded_ids.iter().collect::<BTreeSet<_>>().len() != excluded_ids.len()
            || excluded_ids.iter().any(|id| applicable_ids.contains(id))
        {
            return Err(contract(
                "LessonSelectionReceipt lesson lists overlap or duplicate",
            ));
        }
        match receipt["status"].as_str() {
            Some("ready")
                if receipt["blocking"].is_null()
                    && receipt["selected"] == receipt["applicable"] => {}
            Some("ready") => {
                return Err(contract(
                    "ready LessonSelectionReceipt must select every applicable lesson",
                ));
            }
            Some("blocked") => {
                let blocking = object(&receipt["blocking"], "LessonSelectionReceipt blocking")?;
                exact_fields(
                    blocking,
                    &["reason", "applicable_count", "limit"],
                    "LessonSelectionReceipt blocking",
                )?;
                if !lessons.is_empty()
                    || !selected.is_empty()
                    || blocking["reason"] != "lesson_capacity_conflict"
                    || blocking["applicable_count"].as_u64() != Some(applicable.len() as u64)
                    || blocking["limit"].as_u64() != Some(MAX_SELECTED_LESSONS as u64)
                    || applicable.len() <= MAX_SELECTED_LESSONS
                {
                    return Err(contract("blocked LessonSelectionReceipt is inconsistent"));
                }
            }
            _ => {
                return Err(contract(
                    "LessonSelectionReceipt status must be ready or blocked",
                ));
            }
        }
    }
    timestamp_text(&receipt["now"], "LessonSelectionReceipt.now")?;
    let mut unsigned = receipt.clone();
    unsigned.remove("selection_digest");
    if receipt["selection_digest"] != brief::digest(&Value::Object(unsigned))? {
        return Err(contract("LessonSelectionReceipt selection_digest mismatch"));
    }
    digest_text(
        &receipt["selection_digest"],
        "LessonSelectionReceipt.selection_digest",
    )?;
    Ok(())
}

fn validate_selection_item(value: &Value, label: &str) -> Result<Value> {
    let item = object(value, label)?;
    exact_fields(item, &["lesson_id", "version", "evidence_handles"], label)?;
    let lesson_id = lesson_id(&item["lesson_id"], &format!("{label}.lesson_id"))?;
    let version = text(
        &item["version"],
        &format!("{label}.version"),
        MAX_TEXT_CHARS,
    )?;
    let handles = item["evidence_handles"]
        .as_array()
        .filter(|handles| handles.len() >= 2)
        .ok_or_else(|| contract(format!("{label} needs two evidence handles")))?;
    for handle in handles {
        let handle = handle
            .as_str()
            .ok_or_else(|| contract(format!("{label} evidence handle is invalid")))?;
        let prefix = format!("{LEDGER_NAME}#sha256=");
        let digest = handle
            .strip_prefix(&prefix)
            .ok_or_else(|| contract(format!("{label} evidence handle is invalid")))?;
        digest_text(
            &Value::String(digest.to_owned()),
            &format!("{label} evidence digest"),
        )?;
    }
    let normalized = json!({
        "lesson_id": lesson_id,
        "version": version,
        "evidence_handles": handles,
    });
    if normalized != *value {
        return Err(contract(format!("{label} entry is not normalized")));
    }
    Ok(normalized)
}

fn validate_request_route(request: &Value, route: &RouteIdentity) -> Result<()> {
    for (field, expected) in [
        ("provider", route.provider.as_str()),
        ("model", route.model.as_str()),
        ("harness", route.harness.as_str()),
        ("harness_release", route.harness_release.as_str()),
        ("reasoning", route.reasoning.as_str()),
        ("agent_mode", route.agent_mode.as_str()),
    ] {
        if request[field] != expected {
            return Err(contract(
                "selection request does not match the frozen route identity",
            ));
        }
    }
    if request.get("runtime_host_route_id").and_then(Value::as_str) != Some(route.route_id.as_str())
    {
        return Err(contract(
            "selection request must bind the exact runtime_host_route_id",
        ));
    }
    Ok(())
}

fn parse_route_identity(value: &Value, name: &str) -> Result<RouteIdentity> {
    let route = object(value, name)?;
    exact_fields(route, ROUTE_FIELDS, name)?;
    Ok(RouteIdentity {
        route_id: text(
            &route["route_id"],
            &format!("{name}.route_id"),
            MAX_TEXT_CHARS,
        )?,
        provider: text(
            &route["provider"],
            &format!("{name}.provider"),
            MAX_TEXT_CHARS,
        )?,
        model: text(&route["model"], &format!("{name}.model"), MAX_TEXT_CHARS)?,
        harness: text(
            &route["harness"],
            &format!("{name}.harness"),
            MAX_TEXT_CHARS,
        )?,
        harness_release: text(
            &route["harness_release"],
            &format!("{name}.harness_release"),
            MAX_TEXT_CHARS,
        )?,
        reasoning: text(
            &route["reasoning"],
            &format!("{name}.reasoning"),
            MAX_TEXT_CHARS,
        )?,
        agent_mode: text(
            &route["agent_mode"],
            &format!("{name}.agent_mode"),
            MAX_TEXT_CHARS,
        )?,
        capability_profile: String::new(),
    })
}

fn validate_compiled(compiled: &Value, packet: &Value, route: &RouteIdentity) -> Result<()> {
    let compiled_map = object(compiled, "compiled Brief")?;
    exact_fields(compiled_map, COMPILED_FIELDS, "compiled Brief")?;
    if compiled["schema_version"].as_u64() != Some(1)
        || compiled["brief_version"] != brief::BRIEF_VERSION
    {
        return Err(contract("compiled Brief version is unsupported"));
    }
    if compiled["packet_id"] != packet["packet_id"] {
        return Err(contract("compiled Brief packet_id mismatch"));
    }
    if brief::invocation_identity(compiled)? != *route {
        return Err(contract("compiled Brief route identity mismatch"));
    }
    if compiled["context_digest"] != brief::packet_context_digest(packet)? {
        return Err(contract("compiled Brief context digest mismatch"));
    }
    let stable = compiled["stable_prefix"]
        .as_str()
        .ok_or_else(|| contract("compiled Brief stable prefix is invalid"))?;
    if compiled["stable_prefix_digest"] != brief::sha256_bytes(stable.as_bytes()) {
        return Err(contract("compiled Brief stable prefix digest mismatch"));
    }
    digest_text(&compiled["skill_digest"], "compiled_brief.skill_digest")?;
    if compiled["markdown"].as_str().is_none_or(str::is_empty) {
        return Err(contract("compiled Brief markdown is empty"));
    }
    let policy = object(
        &compiled["understanding_policy"],
        "compiled Brief understanding policy",
    )?;
    exact_fields(
        policy,
        &["policy", "reasons"],
        "compiled Brief understanding policy",
    )?;
    if !matches!(policy["policy"].as_str(), Some("required" | "skip")) {
        return Err(contract("compiled Brief understanding policy is invalid"));
    }
    Ok(())
}

fn validate_prepared(value: &Value) -> Result<()> {
    let prepared = object(value, "PreparedDelegation")?;
    exact_fields(prepared, PREPARED_FIELDS, "PreparedDelegation")?;
    if prepared["schema_version"].as_u64() != Some(1) {
        return Err(contract("PreparedDelegation schema_version is unsupported"));
    }
    timestamp_text(&prepared["prepared_at"], "PreparedDelegation.prepared_at")?;
    let mut route = parse_route_identity(
        &prepared["route_identity"],
        "PreparedDelegation.route_identity",
    )?;
    let packet = &prepared["resolved_packet"];
    brief::validate_packet(packet)?;
    if prepared["resolved_packet_digest"] != brief::digest(packet)? {
        return Err(contract(
            "PreparedDelegation resolved packet digest mismatch",
        ));
    }
    validate_selection(&prepared["lesson_selection_receipt"])?;
    let selection = &prepared["lesson_selection_receipt"];
    if selection
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("ready")
        != "ready"
    {
        return Err(contract(
            "PreparedDelegation cannot contain a blocked selection",
        ));
    }
    validate_request_route(&selection["request"], &route)?;
    if packet
        .get("candidate_lessons")
        .cloned()
        .unwrap_or_else(|| json!([]))
        != selection["candidate_lessons"]
    {
        return Err(contract(
            "resolved packet lesson text does not byte-match LessonSelectionReceipt",
        ));
    }
    let compiled = &prepared["compiled_brief"];
    if prepared["compiled_brief_digest"] != brief::digest(compiled)? {
        return Err(contract(
            "PreparedDelegation compiled Brief digest mismatch",
        ));
    }
    route.capability_profile = compiled["invocation_plan"]["capability_profile"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    validate_compiled(compiled, packet, &route)?;
    let request = &selection["request"];
    if request["task_family"] != packet["task_family"] {
        return Err(contract(
            "LessonSelectionReceipt task_family does not match the packet",
        ));
    }
    if request["brief_version"] != compiled["brief_version"] {
        return Err(contract(
            "LessonSelectionReceipt brief_version does not match the Brief",
        ));
    }
    if request["profile"] != compiled["invocation_plan"]["capability_profile"] {
        return Err(contract(
            "LessonSelectionReceipt profile does not match the Brief",
        ));
    }
    if request["understanding_policy"] != compiled["understanding_policy"]["policy"] {
        return Err(contract(
            "LessonSelectionReceipt understanding_policy does not match the Brief",
        ));
    }
    digest_text(
        &prepared["route_manifest_digest"],
        "PreparedDelegation.route_manifest_digest",
    )?;
    if !prepared["accepted_understanding_receipt_digest"].is_null() {
        digest_text(
            &prepared["accepted_understanding_receipt_digest"],
            "PreparedDelegation.accepted_understanding_receipt_digest",
        )?;
    }
    let mut unsigned = prepared.clone();
    unsigned.remove("prepared_delegation_digest");
    if prepared["prepared_delegation_digest"] != brief::digest(&Value::Object(unsigned))? {
        return Err(contract("PreparedDelegation digest mismatch"));
    }
    digest_text(
        &prepared["prepared_delegation_digest"],
        "PreparedDelegation.prepared_delegation_digest",
    )?;
    Ok(())
}

fn validate_blocked(value: &Value) -> Result<()> {
    let blocked = object(value, "PreparationBlocked")?;
    exact_fields(blocked, BLOCKED_FIELDS, "PreparationBlocked")?;
    if blocked["schema_version"].as_u64() != Some(1) || blocked["status"] != "blocked" {
        return Err(contract(
            "PreparationBlocked version or status is unsupported",
        ));
    }
    if blocked["reason"] != "lesson_capacity_conflict" {
        return Err(contract("PreparationBlocked reason is unsupported"));
    }
    timestamp_text(&blocked["blocked_at"], "PreparationBlocked.blocked_at")?;
    text(
        &blocked["source_packet_id"],
        "PreparationBlocked.source_packet_id",
        MAX_TEXT_CHARS,
    )?;
    digest_text(
        &blocked["source_packet_digest"],
        "PreparationBlocked.source_packet_digest",
    )?;
    let route = parse_route_identity(
        &blocked["route_identity"],
        "PreparationBlocked.route_identity",
    )?;
    validate_selection(&blocked["lesson_selection_receipt"])?;
    if blocked["lesson_selection_receipt"]["status"] != "blocked" {
        return Err(contract(
            "PreparationBlocked needs a blocked LessonSelectionReceipt",
        ));
    }
    validate_request_route(&blocked["lesson_selection_receipt"]["request"], &route)?;
    digest_text(
        &blocked["route_manifest_digest"],
        "PreparationBlocked.route_manifest_digest",
    )?;
    let mut unsigned = blocked.clone();
    unsigned.remove("preparation_blocked_digest");
    if blocked["preparation_blocked_digest"] != brief::digest(&Value::Object(unsigned))? {
        return Err(contract("PreparationBlocked digest mismatch"));
    }
    digest_text(
        &blocked["preparation_blocked_digest"],
        "PreparationBlocked.preparation_blocked_digest",
    )?;
    Ok(())
}

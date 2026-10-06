use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use super::{
    LEDGER_NAME, LearningCycle, MAX_SELECTED_LESSONS, MAX_TEXT_CHARS, Result, contract,
    digest_text, exact_fields, lesson_id, object, optional_fields, text, timestamp_text,
    validate_event, validate_request,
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
        observed_harness: &crate::harness::Seal,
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
        // A read-only route never receives a write grant, whatever the ledger
        // or the lesson selection would say.
        brief::assert_route_write_scope(manifest, route_id, packet)?;
        self.require_existing_ledger()?;
        let mut request = validate_request(selection_request)?;
        if request.get("runtime_host_route_id").and_then(Value::as_str) != Some(route_id) {
            return Err(contract(
                "selection request must bind the exact runtime_host_route_id",
            ));
        }
        // The route identity seals the harness release and digest observed
        // for this preparation; a dispatch that observes another refuses.
        let route = brief::route_identity(manifest, route_id, observed_harness)?;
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
        // The coverage input identity is checked against the packet itself, not
        // taken on trust. A request that claims another context cannot let old
        // evidence cover this one.
        if let Some(context_digest) = request.get("context_digest")
            && *context_digest != Value::String(brief::packet_context_digest(packet)?)
        {
            return Err(contract(
                "selection request context_digest does not match the packet context",
            ));
        }
        request["context_digest"] = json!(brief::packet_context_digest(packet)?);
        let source_epoch = packet["execution_binding"].get("source_epoch");
        if request.get("source_epoch").is_some() && request.get("source_epoch") != source_epoch {
            return Err(contract(
                "selection request source_epoch does not match the packet snapshot",
            ));
        }
        if let Some(source_epoch) = source_epoch {
            text(
                source_epoch,
                "execution_binding.source_epoch",
                MAX_TEXT_CHARS,
            )?;
            request["source_epoch"] = source_epoch.clone();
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
        if accepted_understanding_receipt_digest.is_some() {
            return Err(contract(
                "new preparations refuse digest-only understanding acceptance: prepare without an accepted digest, then use accept-understanding with the actual Root-reviewed receipt",
            ));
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
        // The declared selection role decides who pays for the coding controls.
        // An implementation Brief always carries the Root-approved set, any other
        // declared role carries an explicit empty set, and a request without a
        // role records that absence instead of borrowing implementation controls.
        let task_role = request.get("task_role").and_then(Value::as_str);
        let preparation_controls = brief::preparation_controls(task_role);
        let compiled = brief::compile_brief_for_role(
            &resolved,
            manifest,
            route_id,
            skills,
            signals,
            skills_root,
            task_role,
            observed_harness,
        )?;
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
            "preparation_controls": preparation_controls,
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
        // The validated compiler prefix owns the assigned skill IDs. Worker
        // role text cannot remove a required skill, and no historical skill
        // invocation is invented to accommodate a prose-only assignment.
        let stable: Value = serde_json::from_str(
            compiled["stable_prefix"]
                .as_str()
                .expect("validated prefix"),
        )
        .map_err(|_| contract("compiled Brief stable prefix must be JSON"))?;
        let expected_skills = stable["skills"]
            .as_array()
            .filter(|skills| !skills.is_empty())
            .ok_or_else(|| contract("compiled Brief must bind assigned skills"))?
            .iter()
            .map(|skill| text(skill, "compiled Brief assigned skill", MAX_TEXT_CHARS))
            .collect::<Result<Vec<_>>>()?;
        if selection["request"]["task_role"] == "implementation"
            && !expected_skills.iter().any(|skill| skill == "ponytail")
        {
            return Err(contract(
                "implementation settlement requires assigned ponytail",
            ));
        }
        let attempt_result = brief::validate_attempt_with_skills(
            attempt,
            Some(packet),
            Some(selection_digest),
            Some(&expected_skills),
        )?;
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
                    "Root event does not bind prepared and attempt provenance",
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
                    "Root event identity does not match LessonSelectionReceipt",
                ));
            }
        }
        if event["context_digest"] != compiled["context_digest"] {
            return Err(contract("Root event context_digest mismatch"));
        }
        if event.get("source_epoch") != request.get("source_epoch") {
            return Err(contract(
                "Root event source_epoch does not match the prepared snapshot",
            ));
        }
        if event["skill_digest"] != compiled["skill_digest"] {
            return Err(contract("Root event skill_digest mismatch"));
        }
        if event["outcome"] != attempt["status"] {
            return Err(contract(
                "Root event outcome does not match AttemptReceipt status",
            ));
        }
        let understanding = event
            .get("understanding")
            .and_then(Value::as_object)
            .ok_or_else(|| contract("Root event lacks understanding evidence"))?;
        if understanding["packet_digest"] != prepared["resolved_packet_digest"] {
            return Err(contract("Root event packet_digest mismatch"));
        }
        if let Some(bound) = bound_understanding
            && understanding["final_receipt_digest"] != bound
        {
            return Err(contract(
                "Root event final UnderstandingReceipt digest mismatch",
            ));
        }
        if let Some(route_id) = request.get("runtime_host_route_id")
            && understanding["runtime_host_route_id"] != *route_id
        {
            return Err(contract("Root event runtime_host_route_id mismatch"));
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
    if version == 2 || version == 3 {
        expected.extend(["status", "applicable", "blocking"]);
    } else if version != 1 {
        return Err(contract(
            "LessonSelectionReceipt schema_version is unsupported",
        ));
    }
    if version == 3 {
        expected.extend(["coverage", "context_budget"]);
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
    if version == 2 || version == 3 {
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
        // A v2 receipt selects every applicable lesson. A v3 receipt selects the
        // lessons that still need instruction text, and records why each other
        // lesson needed none.
        let instruction = if version == 3 {
            validate_coverage_list(receipt, &applicable)?
        } else {
            applicable.clone()
        };
        match receipt["status"].as_str() {
            Some("ready")
                if receipt["blocking"].is_null()
                    && receipt["selected"] == Value::Array(instruction.clone()) => {}
            Some("ready") => {
                return Err(contract(
                    "ready LessonSelectionReceipt must select every lesson that needs instruction text",
                ));
            }
            Some("blocked") if version == 2 => {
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
            Some("blocked") => {
                let blocking = object(&receipt["blocking"], "LessonSelectionReceipt blocking")?;
                exact_fields(
                    blocking,
                    &[
                        "reason",
                        "applicable_count",
                        "instruction_count",
                        "limit",
                        "budget_bytes",
                        "required_bytes",
                    ],
                    "LessonSelectionReceipt blocking",
                )?;
                let required = blocking["required_bytes"]
                    .as_u64()
                    .ok_or_else(|| contract("blocked LessonSelectionReceipt is inconsistent"))?;
                let budget = blocking["budget_bytes"]
                    .as_u64()
                    .ok_or_else(|| contract("blocked LessonSelectionReceipt is inconsistent"))?;
                let over_capacity = instruction.len() > MAX_SELECTED_LESSONS;
                let reason_holds = match blocking["reason"].as_str() {
                    Some("lesson_capacity_conflict") => over_capacity,
                    Some("lesson_context_budget_conflict") => required > budget,
                    _ => false,
                };
                if !lessons.is_empty()
                    || !selected.is_empty()
                    || !reason_holds
                    || blocking["applicable_count"].as_u64() != Some(applicable.len() as u64)
                    || blocking["instruction_count"].as_u64() != Some(instruction.len() as u64)
                    || blocking["limit"].as_u64() != Some(MAX_SELECTED_LESSONS as u64)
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
        if version == 3 {
            validate_context_budget(receipt, instruction.len())?;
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

/// Check that every applicable lesson is classified exactly once, and return
/// the ordered lessons that still need instruction text.
///
/// A silent omission is impossible: the coverage list must match the applicable
/// list one for one, in the same order.
fn validate_coverage_list(
    receipt: &Map<String, Value>,
    applicable: &[Value],
) -> Result<Vec<Value>> {
    let coverage = receipt["coverage"]
        .as_array()
        .ok_or_else(|| contract("LessonSelectionReceipt coverage must be a list"))?;
    if coverage.len() != applicable.len() {
        return Err(contract(
            "LessonSelectionReceipt coverage must classify every applicable lesson",
        ));
    }
    let mut instruction = Vec::new();
    for (index, (item, lesson)) in coverage.iter().zip(applicable).enumerate() {
        let label = format!("coverage[{index}]");
        let item = object(item, &label)?;
        exact_fields(
            item,
            &[
                "lesson_id",
                "version",
                "declared_kind",
                "evidence_verified",
                "reason",
                "state",
            ],
            &label,
        )?;
        if item["lesson_id"] != lesson["lesson_id"] || item["version"] != lesson["version"] {
            return Err(contract(format!(
                "{label} does not match the applicable lesson at the same position"
            )));
        }
        if !matches!(
            item["declared_kind"].as_str(),
            Some("test" | "enforced_environment" | "understood_instruction" | "none")
        ) {
            return Err(contract(format!("{label}.declared_kind is invalid")));
        }
        if !item["evidence_verified"].is_boolean() {
            return Err(contract(format!(
                "{label}.evidence_verified must be a boolean"
            )));
        }
        // The verdict must be the named binding result, so a receipt cannot
        // assert verified coverage without saying which check produced it.
        let reason = item["reason"]
            .as_str()
            .filter(|reason| super::COVERAGE_REASONS.contains(reason))
            .ok_or_else(|| contract(format!("{label}.reason is invalid")))?;
        if (reason == "verified") != (item["evidence_verified"] == true) {
            return Err(contract(format!(
                "{label}.evidence_verified does not match its stated reason"
            )));
        }
        match item["state"].as_str() {
            // Only verified machine coverage may skip the prompt.
            Some("machine_covered")
                if item["evidence_verified"] == true
                    && matches!(
                        item["declared_kind"].as_str(),
                        Some("test" | "enforced_environment")
                    ) => {}
            Some("machine_covered") => {
                return Err(contract(format!(
                    "{label} claims machine coverage without verified test or environment evidence"
                )));
            }
            Some("instruction_required") => instruction.push(lesson.clone()),
            _ => return Err(contract(format!("{label}.state is invalid"))),
        }
    }
    Ok(instruction)
}

/// The prompt cost of the selected lesson text is bounded and self-consistent.
fn validate_context_budget(receipt: &Map<String, Value>, instruction_count: usize) -> Result<()> {
    let budget = object(
        &receipt["context_budget"],
        "LessonSelectionReceipt context_budget",
    )?;
    exact_fields(
        budget,
        &[
            "limit_bytes",
            "required_bytes",
            "used_bytes",
            "instruction_lessons",
            "limit_lessons",
        ],
        "LessonSelectionReceipt context_budget",
    )?;
    let number = |field: &str| {
        budget[field]
            .as_u64()
            .ok_or_else(|| contract(format!("context_budget.{field} must be a whole number")))
    };
    let limit_bytes = number("limit_bytes")?;
    let required_bytes = number("required_bytes")?;
    let used_bytes = number("used_bytes")?;
    if number("instruction_lessons")? != instruction_count as u64
        || number("limit_lessons")? != MAX_SELECTED_LESSONS as u64
    {
        return Err(contract("context_budget does not match the coverage list"));
    }
    // The recorded cost must be the real byte cost of the injected lesson text.
    let actual = brief::canonical_json(&receipt["candidate_lessons"])?.len() as u64;
    let ready = receipt["status"] == "ready";
    if ready {
        if used_bytes != required_bytes || used_bytes > limit_bytes || actual != required_bytes {
            return Err(contract(
                "context_budget does not bound the injected lesson text",
            ));
        }
    } else if used_bytes != 0
        || (required_bytes <= limit_bytes && instruction_count <= MAX_SELECTED_LESSONS)
    {
        return Err(contract(
            "a blocked LessonSelectionReceipt must inject no lesson text",
        ));
    }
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
    brief::requires_decision_frame(compiled)?;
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
    // `preparation_controls` is optional here only so historical envelopes stay
    // decodable. Whether a given envelope may omit it is decided by its own
    // compiled Brief, not by this field list.
    optional_fields(
        prepared,
        PREPARED_FIELDS,
        &["preparation_controls"],
        "PreparedDelegation",
    )?;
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
    if let Some(policy) = packet["execution_binding"].get("workspace_history") {
        crate::opus::workspace_history::HistoryPolicy::parse(
            policy,
            prepared["prepared_at"]
                .as_str()
                .expect("validated timestamp"),
        )
        .map_err(|cause| contract(format!("bound workspace history policy: {cause}")))?;
    }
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
    brief::assert_preparation_controls(compiled, prepared.get("preparation_controls"))?;
    let request = &selection["request"];
    if request.get("source_epoch").is_some()
        && request.get("source_epoch") != packet["execution_binding"].get("source_epoch")
    {
        return Err(contract(
            "LessonSelectionReceipt source_epoch does not match the packet snapshot",
        ));
    }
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
    // Coverage was decided against this input, so the input the receipt names
    // must be the input the Brief was compiled from.
    if let Some(context_digest) = request.get("context_digest")
        && *context_digest != compiled["context_digest"]
    {
        return Err(contract(
            "LessonSelectionReceipt context_digest does not match the Brief",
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
    if !matches!(
        blocked["reason"].as_str(),
        Some("lesson_capacity_conflict" | "lesson_context_budget_conflict")
    ) {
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

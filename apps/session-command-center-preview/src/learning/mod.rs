//! Bounded delegation learning with no policy self-promotion.
//!
//! The public surface is intentionally small.  [`LearningCycle`] prepares a
//! delegation, settles one Sol-adjudicated attempt, and evaluates lessons.
//! Registry activation remains an explicit Sol operation and is not exposed by
//! the prepare/settle wrapper.

mod confidence;
mod cycle;
mod store;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{DateTime, SecondsFormat, Utc};
use regex::Regex;
use serde_json::{Map, Number, Value, json};
use thiserror::Error;

use crate::brief;
use store::{LEDGER_NAME, REGISTRY_NAME};

pub use confidence::{score_event_log, score_records};
pub use cycle::{PrepareOutcome, PreparedDelegation};

pub const MAX_SELECTED_LESSONS: usize = 3;
const MAX_INPUT_BYTES: usize = 256 * 1024;
const MAX_TEXT_CHARS: usize = 2_000;

const NAMESPACE_FIELDS: &[&str] = &[
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
];
const SCOPE_FIELDS: &[&str] = &[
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
    "task_role",
    "runtime_host_route_id",
];
const ACTIVATION_REQUIRED_SCOPE: &[&str] = &[
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
    "provider",
    "model",
    "harness",
    "harness_release",
    "reasoning",
    "agent_mode",
    "brief_version",
    "understanding_policy",
];
const REQUEST_REQUIRED: &[&str] = &[
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
    "provider",
    "model",
    "harness",
    "harness_release",
    "reasoning",
    "agent_mode",
    "brief_version",
    "understanding_policy",
    "task_family",
    "profile",
    "toolchain_epoch",
];
const LESSON_FIELDS: &[&str] = &[
    "version",
    "cause",
    "falsifier",
    "holdout",
    "expiry",
    "rollback",
];
const EVENT_BASE_FIELDS: &[&str] = &[
    "schema_version",
    "ts",
    "task_family",
    "provider",
    "model",
    "harness",
    "profile",
    "toolchain_epoch",
    "outcome",
    "gate_covered",
    "gate_name",
    "critic_covered",
    "critic_name",
    "critic_findings_accepted",
    "critic_findings_rejected",
    "escaped_defects",
    "clean_observation",
    "cost",
    "lesson",
    "security_lesson",
    "migrated_from_record_digest",
    "attempt_receipt_digest",
    "prepared_delegation_digest",
    "lesson_selection_digest",
    "lesson_application",
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
];
const EVENT_V2_FIELDS: &[&str] = &[
    "reasoning",
    "harness_release",
    "agent_mode",
    "brief_version",
    "context_digest",
    "skill_digest",
    "understanding_policy",
    "understanding",
];
const COST_INTEGER_FIELDS: &[&str] = &[
    "input_tokens",
    "output_tokens",
    "cache_read_tokens",
    "understanding_input_tokens",
    "understanding_output_tokens",
];
const COST_NUMBER_FIELDS: &[&str] = &[
    "wall_s",
    "sol_review_s",
    "critic_s",
    "waiting_s",
    "integration_s",
    "rework_s",
    "provider_cost_usd",
    "understanding_s",
];
const CLEAN_OBSERVATION: &str = "no observed defect under these gates/critic";

#[derive(Debug, Error)]
pub enum LearningError {
    #[error("{0}")]
    Contract(String),
    #[error("{0}")]
    MissingState(String),
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Brief(#[from] brief::BriefError),
}

pub type Result<T> = std::result::Result<T, LearningError>;

#[derive(Clone, Debug)]
pub struct LearningCycle {
    root: PathBuf,
}

impl LearningCycle {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn default_local() -> Result<Self> {
        let home = env::var_os("HOME")
            .ok_or_else(|| LearningError::Contract("HOME is unavailable".to_owned()))?;
        Ok(Self::new(PathBuf::from(home).join(".codex/state/orch")))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn record(&self, event: &Value) -> Result<Value> {
        self.record_internal(event, None)
    }

    pub fn activate(&self, activation: &Value, now: Option<&str>) -> Result<Value> {
        let now = now_text(now)?;
        let activation = object(activation, "activation")?;
        exact_fields(
            activation,
            &[
                "schema_version",
                "lesson_id",
                "lesson",
                "scope",
                "evidence_record_digests",
                "expires_at",
                "decision_reason",
                "activated_by",
            ],
            "activation",
        )?;
        if activation["schema_version"].as_u64() != Some(1) {
            return Err(contract("activation schema_version is unsupported"));
        }
        let lesson_id = lesson_id(&activation["lesson_id"], "activation.lesson_id")?;
        if activation["activated_by"] != "sol" {
            return Err(contract("activation.activated_by must be sol"));
        }
        let handles = digest_list(
            &activation["evidence_record_digests"],
            "activation.evidence_record_digests",
            2,
        )?;
        let expires_at = timestamp_text(&activation["expires_at"], "activation.expires_at")?;
        if parse_timestamp(&expires_at)? <= parse_timestamp(&now)? {
            return Err(contract(
                "activation.expires_at must be later than activation time",
            ));
        }
        let entry = json!({
            "lesson_id": lesson_id,
            "status": "active",
            "lesson": validate_lesson(&activation["lesson"], "activation.lesson")?,
            "scope": validate_scope(&activation["scope"], "activation.scope")?,
            "evidence_handles": handles,
            "activated_at": now,
            "activated_by": "sol",
            "expires_at": expires_at,
            "decision_reason": text(&activation["decision_reason"], "activation.decision_reason", MAX_TEXT_CHARS)?,
            "deactivated_at": Value::Null,
            "deactivate_reason": Value::Null,
        });
        let locked = store::lock(&self.root, true)?;
        let records = read_ledger(locked.read_optional(LEDGER_NAME)?.as_deref())?;
        verify_handles(&entry, &records, Some(&now))?;
        let mut registry = read_registry(locked.read_optional(REGISTRY_NAME)?.as_deref(), &now)?;
        if parse_timestamp(&now)?
            < parse_timestamp(registry["updated_at"].as_str().expect("validated"))?
        {
            return Err(contract("activation time predates registry.updated_at"));
        }
        let lessons = registry["lessons"].as_array_mut().expect("validated");
        if lessons.iter().any(|item| item["lesson_id"] == lesson_id) {
            return Err(contract(format!("lesson_id already exists: {lesson_id}")));
        }
        lessons.push(entry.clone());
        lessons.sort_by(|left, right| left["lesson_id"].as_str().cmp(&right["lesson_id"].as_str()));
        registry["updated_at"] = Value::String(now);
        write_json(&locked, REGISTRY_NAME, &registry)?;
        Ok(entry)
    }

    pub fn deactivate(
        &self,
        lesson_id_value: &str,
        reason: &str,
        now: Option<&str>,
    ) -> Result<Value> {
        let now = now_text(now)?;
        let lesson_id = lesson_id(&Value::String(lesson_id_value.to_owned()), "lesson_id")?;
        let reason = text(
            &Value::String(reason.to_owned()),
            "deactivate_reason",
            MAX_TEXT_CHARS,
        )?;
        let locked = store::lock(&self.root, true)?;
        let mut registry = read_registry(Some(&locked.read_required(REGISTRY_NAME)?), &now)?;
        if parse_timestamp(&now)?
            < parse_timestamp(registry["updated_at"].as_str().expect("validated"))?
        {
            return Err(contract("deactivation time predates registry.updated_at"));
        }
        let lesson = registry["lessons"]
            .as_array_mut()
            .expect("validated")
            .iter_mut()
            .find(|entry| entry["lesson_id"] == lesson_id)
            .ok_or_else(|| contract(format!("unknown lesson_id: {lesson_id}")))?;
        if lesson["status"] != "active" {
            return Err(contract(format!("lesson is already inactive: {lesson_id}")));
        }
        lesson["status"] = Value::String("inactive".to_owned());
        lesson["deactivated_at"] = Value::String(now.clone());
        lesson["deactivate_reason"] = Value::String(reason);
        let result = lesson.clone();
        registry["updated_at"] = Value::String(now);
        write_json(&locked, REGISTRY_NAME, &registry)?;
        Ok(result)
    }

    pub fn select(&self, request: &Value, now: Option<&str>) -> Result<Value> {
        let request = validate_request(request)?;
        let now = now_text(now)?;
        let locked = store::lock(&self.root, true)?;
        let registry = read_registry(locked.read_optional(REGISTRY_NAME)?.as_deref(), &now)?;
        if parse_timestamp(&now)?
            < parse_timestamp(registry["updated_at"].as_str().expect("validated"))?
        {
            return Err(contract("selection time predates registry.updated_at"));
        }
        let records = read_ledger(locked.read_optional(LEDGER_NAME)?.as_deref())?;
        let now_dt = parse_timestamp(&now)?;
        for entry in registry["lessons"].as_array().expect("validated") {
            if entry["status"] == "active"
                && parse_timestamp(entry["expires_at"].as_str().expect("validated"))? > now_dt
            {
                verify_handles(entry, &records, entry["activated_at"].as_str())?;
            }
        }
        drop(locked);
        selection_receipt(&registry, &request, &now)
    }

    pub fn evaluate_lessons(&self, request: &Value, now: Option<&str>) -> Result<Value> {
        let request = validate_request(request)?;
        let now = now_text(now)?;
        let locked = store::lock(&self.root, true)?;
        let registry = read_registry(locked.read_optional(REGISTRY_NAME)?.as_deref(), &now)?;
        let records = read_ledger(locked.read_optional(LEDGER_NAME)?.as_deref())?;
        for entry in registry["lessons"].as_array().expect("validated") {
            verify_handles(entry, &records, entry["activated_at"].as_str())?;
        }
        drop(locked);
        evaluate_report(&registry, &records, &request, &now)
    }

    fn require_existing_ledger(&self) -> Result<()> {
        let locked = store::lock(&self.root, false)?;
        read_ledger(Some(&locked.read_required(LEDGER_NAME)?))?;
        Ok(())
    }

    fn record_internal(&self, event: &Value, lesson_application: Option<&Value>) -> Result<Value> {
        let mut event = validate_event(event, false)?;
        if let Some(application) = lesson_application {
            event.as_object_mut().expect("validated object").insert(
                "lesson_application".to_owned(),
                validate_lesson_application(application, "derived_lesson_application")?,
            );
            event = validate_event(&event, true)?;
        }
        let record_digest = brief::digest(&event)?;
        let mut line = brief::canonical_json(&event)?.into_bytes();
        line.push(b'\n');
        let locked = store::lock(&self.root, true)?;
        let existing = locked.read_optional(LEDGER_NAME)?.unwrap_or_default();
        let records = read_ledger(Some(&existing))?;
        if records.contains_key(&record_digest) {
            return Ok(record_receipt(false, &record_digest));
        }
        for field in ["attempt_receipt_digest", "prepared_delegation_digest"] {
            if let Some(provenance) = event.get(field).and_then(Value::as_str)
                && records.values().any(|item| item[field] == provenance)
            {
                return Err(contract(format!(
                    "{field} is already settled by a different event"
                )));
            }
        }
        verify_migration(&event, &records)?;
        if existing.len() + line.len() > 16 * 1024 * 1024 {
            return Err(contract("delegation ledger would exceed 16 MiB"));
        }
        let mut payload = existing;
        payload.extend(line);
        locked.write_atomic(LEDGER_NAME, &payload)?;
        Ok(record_receipt(true, &record_digest))
    }
}

fn contract(message: impl Into<String>) -> LearningError {
    LearningError::Contract(message.into())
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

fn text(value: &Value, name: &str, maximum: usize) -> Result<String> {
    let Some(raw) = value.as_str() else {
        return Err(contract(format!("{name} must be a non-empty string")));
    };
    let value = raw.trim();
    if value.is_empty() {
        return Err(contract(format!("{name} must be a non-empty string")));
    }
    if value.chars().count() > maximum {
        return Err(contract(format!("{name} exceeds {maximum} characters")));
    }
    if value.contains('\n')
        || value.contains('\r')
        || value.contains("```")
        || value
            .chars()
            .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return Err(contract(format!(
            "{name} must not inject multiline prompt structure"
        )));
    }
    Ok(value.to_owned())
}

fn digest_text(value: &Value, name: &str) -> Result<String> {
    let value = text(value, name, 64)?;
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(contract(format!(
            "{name} must be a lowercase SHA-256 digest"
        )));
    }
    Ok(value)
}

fn lesson_id_pattern() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| Regex::new(r"^[a-z0-9][a-z0-9._-]{2,79}$").expect("static regex"))
}

fn lesson_id(value: &Value, name: &str) -> Result<String> {
    let value = text(value, name, 80)?;
    if !lesson_id_pattern().is_match(&value) {
        return Err(contract(format!("{name} is invalid")));
    }
    Ok(value)
}

fn timestamp_pattern() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$")
            .expect("static timestamp regex")
    })
}

fn parse_timestamp(value: &str) -> Result<DateTime<Utc>> {
    if !timestamp_pattern().is_match(value) || !value.is_ascii() {
        return Err(contract(format!(
            "ts must be RFC3339 like 2026-08-21T09:00:00Z or +05:30: {value:?}"
        )));
    }
    DateTime::parse_from_rfc3339(value)
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .map_err(|_| contract(format!("ts is not parseable RFC3339: {value:?}")))
}

fn timestamp_text(value: &Value, name: &str) -> Result<String> {
    let value = text(value, name, 64)?;
    Ok(parse_timestamp(&value)?.to_rfc3339_opts(SecondsFormat::AutoSi, true))
}

fn now_text(value: Option<&str>) -> Result<String> {
    match value {
        Some(value) => timestamp_text(&Value::String(value.to_owned()), "now"),
        None => Ok(Utc::now().to_rfc3339_opts(SecondsFormat::AutoSi, true)),
    }
}

fn digest_list(value: &Value, name: &str, minimum: usize) -> Result<Vec<String>> {
    let Some(values) = value.as_array() else {
        return Err(contract(format!(
            "{name} requires at least {minimum} unique evidence record digests"
        )));
    };
    if values.len() < minimum {
        return Err(contract(format!(
            "{name} requires at least {minimum} unique evidence record digests"
        )));
    }
    let values = values
        .iter()
        .map(|value| digest_text(value, name))
        .collect::<Result<Vec<_>>>()?;
    if values.iter().collect::<BTreeSet<_>>().len() != values.len() {
        return Err(contract(format!(
            "{name} requires at least {minimum} unique evidence record digests"
        )));
    }
    Ok(values)
}

fn validate_lesson(value: &Value, name: &str) -> Result<Value> {
    let lesson = object(value, name)?;
    exact_fields(lesson, LESSON_FIELDS, name)?;
    let normalized = LESSON_FIELDS
        .iter()
        .map(|field| {
            Ok((
                (*field).to_owned(),
                Value::String(text(
                    &lesson[*field],
                    &format!("{name}.{field}"),
                    MAX_TEXT_CHARS,
                )?),
            ))
        })
        .collect::<Result<Map<_, _>>>()?;
    Ok(Value::Object(normalized))
}

fn validate_scope(value: &Value, name: &str) -> Result<Value> {
    let scope = object(value, name)?;
    let allowed = SCOPE_FIELDS.iter().copied().collect::<BTreeSet<_>>();
    let actual = scope.keys().map(String::as_str).collect::<BTreeSet<_>>();
    if !actual.is_subset(&allowed)
        || !ACTIVATION_REQUIRED_SCOPE
            .iter()
            .all(|field| scope.contains_key(*field))
    {
        return Err(contract(format!("{name} has unknown or missing fields")));
    }
    let normalized = SCOPE_FIELDS
        .iter()
        .filter_map(|field| scope.get(*field).map(|value| (*field, value)))
        .map(|(field, value)| {
            Ok((
                field.to_owned(),
                Value::String(text(value, &format!("{name}.{field}"), MAX_TEXT_CHARS)?),
            ))
        })
        .collect::<Result<Map<_, _>>>()?;
    Ok(Value::Object(normalized))
}

fn validate_request(value: &Value) -> Result<Value> {
    let request = object(value, "selection request")?;
    let mut allowed = SCOPE_FIELDS.iter().copied().collect::<BTreeSet<_>>();
    allowed.insert("schema_version");
    let actual = request.keys().map(String::as_str).collect::<BTreeSet<_>>();
    if !actual.is_subset(&allowed)
        || !REQUEST_REQUIRED
            .iter()
            .all(|field| request.contains_key(*field))
    {
        return Err(contract("selection request has unknown or missing fields"));
    }
    if request["schema_version"].as_u64() != Some(1) {
        return Err(contract("selection request schema_version is unsupported"));
    }
    let mut normalized = Map::new();
    normalized.insert("schema_version".to_owned(), json!(1));
    for field in SCOPE_FIELDS {
        if let Some(value) = request.get(*field) {
            normalized.insert(
                (*field).to_owned(),
                Value::String(text(value, &format!("request.{field}"), MAX_TEXT_CHARS)?),
            );
        }
    }
    Ok(Value::Object(normalized))
}

fn validate_understanding_event(value: &Value) -> Result<Value> {
    let understanding = object(value, "understanding")?;
    exact_fields(
        understanding,
        &[
            "initial_status",
            "sol_verdict",
            "rebrief_count",
            "mismatch_categories",
            "repair_kind",
            "initial_receipt_digest",
            "final_receipt_digest",
            "packet_digest",
            "task_role",
            "logical_parent_packet_id",
            "runtime_host_route_id",
        ],
        "understanding",
    )?;
    let initial_status = text(
        &understanding["initial_status"],
        "understanding.initial_status",
        MAX_TEXT_CHARS,
    )?;
    if !matches!(
        initial_status.as_str(),
        "aligned" | "needs_context" | "conflict"
    ) {
        return Err(contract("understanding.initial_status is invalid"));
    }
    let verdict = text(
        &understanding["sol_verdict"],
        "understanding.sol_verdict",
        MAX_TEXT_CHARS,
    )?;
    if !matches!(verdict.as_str(), "accept" | "rebrief" | "stop") {
        return Err(contract("understanding.sol_verdict is invalid"));
    }
    let rebrief_count = understanding["rebrief_count"]
        .as_u64()
        .filter(|value| *value <= 1)
        .ok_or_else(|| contract("understanding.rebrief_count must be 0 or 1"))?;
    let categories = understanding["mismatch_categories"]
        .as_array()
        .ok_or_else(|| contract("understanding.mismatch_categories is invalid"))?;
    let allowed_categories = [
        "goal",
        "outcome_vs_artifact",
        "intended_use",
        "scope",
        "context",
        "constraints",
        "acceptance",
        "evidence",
        "authority",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let mut normalized_categories = categories
        .iter()
        .map(|value| {
            let category = text(value, "understanding.mismatch_categories", MAX_TEXT_CHARS)?;
            if !allowed_categories.contains(category.as_str()) {
                return Err(contract("understanding.mismatch_categories is invalid"));
            }
            Ok(category)
        })
        .collect::<Result<Vec<_>>>()?;
    if normalized_categories.iter().collect::<BTreeSet<_>>().len() != normalized_categories.len() {
        return Err(contract("understanding.mismatch_categories is invalid"));
    }
    normalized_categories.sort();
    let repair_kind = text(
        &understanding["repair_kind"],
        "understanding.repair_kind",
        MAX_TEXT_CHARS,
    )?;
    if !matches!(
        repair_kind.as_str(),
        "none"
            | "context_added"
            | "brief_clarified"
            | "scope_narrowed"
            | "oracle_fixed"
            | "authority_escalated"
            | "stopped"
    ) {
        return Err(contract("understanding.repair_kind is invalid"));
    }
    Ok(json!({
        "initial_status": initial_status,
        "sol_verdict": verdict,
        "rebrief_count": rebrief_count,
        "mismatch_categories": normalized_categories,
        "repair_kind": repair_kind,
        "initial_receipt_digest": digest_text(&understanding["initial_receipt_digest"], "understanding.initial_receipt_digest")?,
        "final_receipt_digest": digest_text(&understanding["final_receipt_digest"], "understanding.final_receipt_digest")?,
        "packet_digest": digest_text(&understanding["packet_digest"], "understanding.packet_digest")?,
        "task_role": text(&understanding["task_role"], "understanding.task_role", MAX_TEXT_CHARS)?,
        "logical_parent_packet_id": text(&understanding["logical_parent_packet_id"], "understanding.logical_parent_packet_id", MAX_TEXT_CHARS)?,
        "runtime_host_route_id": text(&understanding["runtime_host_route_id"], "understanding.runtime_host_route_id", MAX_TEXT_CHARS)?,
    }))
}

fn validate_lesson_application(value: &Value, name: &str) -> Result<Value> {
    let application = object(value, name)?;
    exact_fields(application, &["selection_digest", "selected"], name)?;
    let selection_digest = digest_text(
        &application["selection_digest"],
        &format!("{name}.selection_digest"),
    )?;
    let selected = application["selected"]
        .as_array()
        .filter(|items| items.len() <= MAX_SELECTED_LESSONS)
        .ok_or_else(|| {
            contract(format!(
                "{name}.selected must contain at most {MAX_SELECTED_LESSONS} lessons"
            ))
        })?;
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(selected.len());
    for (index, item) in selected.iter().enumerate() {
        let prefix = format!("{name}.selected[{index}]");
        let item = object(item, &prefix)?;
        exact_fields(item, &["lesson_id", "version"], &prefix)?;
        let identity = (
            lesson_id(&item["lesson_id"], &format!("{prefix}.lesson_id"))?,
            text(
                &item["version"],
                &format!("{prefix}.version"),
                MAX_TEXT_CHARS,
            )?,
        );
        if !seen.insert(identity.clone()) {
            return Err(contract(format!(
                "{name}.selected contains a duplicate lesson"
            )));
        }
        normalized.push(json!({"lesson_id": identity.0, "version": identity.1}));
    }
    Ok(json!({"selection_digest": selection_digest, "selected": normalized}))
}

fn validate_event(value: &Value, allow_lesson_application: bool) -> Result<Value> {
    let event = object(value, "event")?;
    let version = event["schema_version"]
        .as_u64()
        .filter(|version| matches!(version, 1 | 2))
        .ok_or_else(|| contract("schema_version must be 1 or 2"))?;
    let mut allowed = EVENT_BASE_FIELDS.iter().copied().collect::<BTreeSet<_>>();
    if version == 2 {
        allowed.extend(EVENT_V2_FIELDS.iter().copied());
    }
    let unknown = event
        .keys()
        .map(String::as_str)
        .filter(|field| !allowed.contains(field))
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        return Err(contract(format!(
            "event contains unknown fields: {}",
            unknown.join(", ")
        )));
    }
    if event.contains_key("lesson_application") && !allow_lesson_application {
        return Err(contract(
            "event.lesson_application may only be derived by delegation settle",
        ));
    }
    if !NAMESPACE_FIELDS
        .iter()
        .chain(std::iter::once(&"provider"))
        .all(|field| event.contains_key(*field))
    {
        return Err(contract(
            "event is missing its explicit evidence namespace or provider",
        ));
    }
    let mut normalized = normalize_strings(value, "event")?;
    let map = normalized.as_object_mut().expect("validated object");
    map.insert(
        "ts".to_owned(),
        Value::String(timestamp_text(&map["ts"], "event.ts")?),
    );
    for field in [
        "task_family",
        "model",
        "harness",
        "profile",
        "toolchain_epoch",
        "provider",
        "deployment_namespace",
        "owner_namespace",
        "project_namespace",
        "policy_namespace",
    ] {
        text(&map[field], field, MAX_TEXT_CHARS)?;
    }
    for field in [
        "migrated_from_record_digest",
        "attempt_receipt_digest",
        "prepared_delegation_digest",
        "lesson_selection_digest",
    ] {
        if let Some(value) = map.get(field) {
            digest_text(value, &format!("event.{field}"))?;
        }
    }
    if version == 2 {
        for field in [
            "reasoning",
            "harness_release",
            "agent_mode",
            "brief_version",
            "context_digest",
            "skill_digest",
            "understanding_policy",
        ] {
            text(&map[field], field, MAX_TEXT_CHARS)?;
        }
        if !matches!(
            map["understanding_policy"].as_str(),
            Some("required" | "skip")
        ) {
            return Err(contract("understanding_policy must be required or skip"));
        }
        if map["brief_version"] == brief::BRIEF_VERSION && !map.contains_key("understanding") {
            return Err(contract("orch-brief-v2 requires understanding evidence"));
        }
        if let Some(understanding) = map.get("understanding") {
            map.insert(
                "understanding".to_owned(),
                validate_understanding_event(understanding)?,
            );
        }
    }
    if let Some(application) = map.get("lesson_application") {
        let application = validate_lesson_application(application, "lesson_application")?;
        if version == 2 {
            for field in [
                "attempt_receipt_digest",
                "prepared_delegation_digest",
                "lesson_selection_digest",
            ] {
                digest_text(&map[field], field)?;
            }
            if application["selection_digest"] != map["lesson_selection_digest"] {
                return Err(contract(
                    "lesson_application.selection_digest must match lesson_selection_digest",
                ));
            }
        }
        map.insert("lesson_application".to_owned(), application);
    }
    let outcome = map["outcome"].as_str().unwrap_or_default();
    if !matches!(
        outcome,
        "accepted_first_pass" | "accepted_after_rework" | "rejected"
    ) {
        return Err(contract(
            "outcome must be accepted_first_pass, accepted_after_rework, or rejected",
        ));
    }
    for field in ["gate_covered", "critic_covered"] {
        if !map[field].is_boolean() {
            return Err(contract(format!("{field} must be a boolean")));
        }
    }
    for field in [
        "critic_findings_accepted",
        "critic_findings_rejected",
        "escaped_defects",
    ] {
        if map[field].as_u64().is_none() {
            return Err(contract(format!("{field} must be a non-negative integer")));
        }
    }
    if map["gate_covered"] == true {
        text(&map["gate_name"], "gate_name", MAX_TEXT_CHARS)?;
    } else {
        map.remove("gate_name");
    }
    if map["critic_covered"] == true {
        text(&map["critic_name"], "critic_name", MAX_TEXT_CHARS)?;
    } else {
        map.remove("critic_name");
    }
    if let Some(clean) = map.get("clean_observation")
        && clean != CLEAN_OBSERVATION
    {
        return Err(contract(format!(
            "clean_observation must be exactly {CLEAN_OBSERVATION:?}; the mechanism never claims a model makes no errors"
        )));
    }
    if let Some(cost) = map.get_mut("cost") {
        let cost_map = object(cost, "cost")?;
        let allowed = COST_INTEGER_FIELDS
            .iter()
            .chain(COST_NUMBER_FIELDS)
            .copied()
            .collect::<BTreeSet<_>>();
        if cost_map
            .keys()
            .any(|field| !allowed.contains(field.as_str()))
        {
            return Err(contract(
                "event.cost contains unknown fields or is not an object",
            ));
        }
        let mut normalized_cost = Map::new();
        for field in COST_INTEGER_FIELDS {
            if let Some(value) = cost_map.get(*field) {
                let number = value
                    .as_u64()
                    .ok_or_else(|| contract(format!("{field} must be a non-negative integer")))?;
                normalized_cost.insert((*field).to_owned(), json!(number));
            }
        }
        for field in COST_NUMBER_FIELDS {
            if let Some(value) = cost_map.get(*field) {
                let number = value
                    .as_f64()
                    .filter(|value| value.is_finite() && *value >= 0.0)
                    .ok_or_else(|| {
                        contract(format!("{field} must be a finite non-negative number"))
                    })?;
                normalized_cost.insert(
                    (*field).to_owned(),
                    Value::Number(Number::from_f64(number).expect("finite")),
                );
            }
        }
        if normalized_cost.is_empty() {
            map.remove("cost");
        } else {
            map.insert("cost".to_owned(), Value::Object(normalized_cost));
        }
    }
    if let Some(lesson) = map.get("lesson") {
        map.insert("lesson".to_owned(), validate_lesson(lesson, "lesson")?);
    }
    if let Some(security) = map.get("security_lesson") {
        let security = object(security, "security_lesson")?;
        exact_fields(security, &["invariant", "counter_probe"], "security_lesson")?;
        map.insert(
            "security_lesson".to_owned(),
            json!({
                "invariant": text(&security["invariant"], "security_lesson.invariant", MAX_TEXT_CHARS)?,
                "counter_probe": text(&security["counter_probe"], "security_lesson.counter_probe", MAX_TEXT_CHARS)?,
            }),
        );
    }
    Ok(normalized)
}

fn normalize_strings(value: &Value, name: &str) -> Result<Value> {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| {
                Ok((
                    key.clone(),
                    normalize_strings(value, &format!("{name}.{key}"))?,
                ))
            })
            .collect::<Result<Map<_, _>>>()
            .map(Value::Object),
        Value::Array(values) => values
            .iter()
            .map(|value| normalize_strings(value, &format!("{name}[]")))
            .collect::<Result<Vec<_>>>()
            .map(Value::Array),
        Value::String(_) => Ok(Value::String(text(value, name, MAX_TEXT_CHARS)?)),
        _ => Ok(value.clone()),
    }
}

fn read_ledger(raw: Option<&[u8]>) -> Result<BTreeMap<String, Value>> {
    let Some(raw) = raw else {
        return Ok(BTreeMap::new());
    };
    let text = std::str::from_utf8(raw)
        .map_err(|error| contract(format!("delegation ledger is not UTF-8: {error}")))?;
    let mut records = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line).map_err(|error| {
            contract(format!(
                "delegation ledger line {} is invalid: {error}",
                index + 1
            ))
        })?;
        let value = validate_event_legacy_read(&value).map_err(|error| {
            contract(format!(
                "delegation ledger line {} is invalid: {error}",
                index + 1
            ))
        })?;
        let digest = brief::digest(&value)?;
        if records.insert(digest.clone(), value).is_some() {
            return Err(contract(format!(
                "delegation ledger has duplicate record digest: {digest}"
            )));
        }
    }
    for event in records.values() {
        verify_migration(event, &records)?;
    }
    Ok(records)
}

fn validate_event_legacy_read(value: &Value) -> Result<Value> {
    let map = object(value, "event")?;
    let scoped = NAMESPACE_FIELDS
        .iter()
        .chain(std::iter::once(&"provider"))
        .filter(|field| map.contains_key(**field))
        .count();
    if scoped == NAMESPACE_FIELDS.len() + 1 {
        validate_event(value, true)
    } else if scoped == 0 && !map.contains_key("migrated_from_record_digest") {
        let mut enriched = map.clone();
        for field in NAMESPACE_FIELDS {
            enriched.insert(
                (*field).to_owned(),
                Value::String("legacy-unnamespaced".to_owned()),
            );
        }
        enriched.insert(
            "provider".to_owned(),
            Value::String("legacy-unspecified".to_owned()),
        );
        let mut normalized = validate_event(&Value::Object(enriched), true)?;
        let normalized = normalized.as_object_mut().expect("object");
        for field in NAMESPACE_FIELDS {
            normalized.remove(*field);
        }
        normalized.remove("provider");
        Ok(Value::Object(normalized.clone()))
    } else {
        Err(contract(
            "namespaced evidence requires provider and all namespace fields",
        ))
    }
}

fn verify_migration(event: &Value, records: &BTreeMap<String, Value>) -> Result<()> {
    let Some(source_digest) = event
        .get("migrated_from_record_digest")
        .and_then(Value::as_str)
    else {
        return Ok(());
    };
    let source = records
        .get(source_digest)
        .ok_or_else(|| contract("migrated event source digest is absent from the ledger"))?;
    let mut original = event.as_object().expect("event object").clone();
    for field in NAMESPACE_FIELDS {
        original.remove(*field);
    }
    original.remove("provider");
    original.remove("migrated_from_record_digest");
    if Value::Object(original) != *source {
        return Err(contract("migrated event changes its source observation"));
    }
    Ok(())
}

fn record_receipt(appended: bool, digest: &str) -> Value {
    json!({
        "schema_version": 1,
        "appended": appended,
        "record_digest": digest,
        "evidence_handle": format!("{LEDGER_NAME}#sha256={digest}"),
    })
}

fn empty_registry(now: &str) -> Value {
    json!({"schema_version": 1, "updated_at": now, "lessons": []})
}

fn read_registry(raw: Option<&[u8]>, now: &str) -> Result<Value> {
    let Some(raw) = raw else {
        return Ok(empty_registry(now));
    };
    if raw.len() > MAX_INPUT_BYTES {
        return Err(contract(format!(
            "lesson registry exceeds {MAX_INPUT_BYTES} bytes"
        )));
    }
    let value: Value = serde_json::from_slice(raw)
        .map_err(|error| contract(format!("lesson registry is not valid UTF-8 JSON: {error}")))?;
    let registry = object(&value, "registry")?;
    exact_fields(
        registry,
        &["schema_version", "updated_at", "lessons"],
        "registry",
    )?;
    if registry["schema_version"].as_u64() != Some(1) {
        return Err(contract("registry schema_version is unsupported"));
    }
    let updated_at = timestamp_text(&registry["updated_at"], "registry.updated_at")?;
    let lessons = registry["lessons"]
        .as_array()
        .ok_or_else(|| contract("registry.lessons must be a list"))?;
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(lessons.len());
    for (index, entry) in lessons.iter().enumerate() {
        let prefix = format!("registry.lessons[{index}]");
        let entry = object(entry, &prefix)?;
        exact_fields(
            entry,
            &[
                "lesson_id",
                "status",
                "lesson",
                "scope",
                "evidence_handles",
                "activated_at",
                "activated_by",
                "expires_at",
                "decision_reason",
                "deactivated_at",
                "deactivate_reason",
            ],
            &prefix,
        )?;
        let id = lesson_id(&entry["lesson_id"], &format!("{prefix}.lesson_id"))?;
        if !seen.insert(id.clone()) {
            return Err(contract(format!("duplicate lesson_id: {id}")));
        }
        let status = entry["status"].as_str().unwrap_or_default();
        if !matches!(status, "active" | "inactive") {
            return Err(contract(format!(
                "{prefix}.status must be active or inactive"
            )));
        }
        let handles = digest_list(
            &entry["evidence_handles"],
            &format!("{prefix}.evidence_handles"),
            2,
        )?;
        if entry["activated_by"] != "sol" {
            return Err(contract(format!("{prefix}.activated_by must be sol")));
        }
        let activated_at =
            timestamp_text(&entry["activated_at"], &format!("{prefix}.activated_at"))?;
        let expires_at = timestamp_text(&entry["expires_at"], &format!("{prefix}.expires_at"))?;
        if parse_timestamp(&expires_at)? <= parse_timestamp(&activated_at)? {
            return Err(contract(format!(
                "{prefix}.expires_at must follow activated_at"
            )));
        }
        let (deactivated_at, deactivate_reason) = if status == "active" {
            if !entry["deactivated_at"].is_null() || !entry["deactivate_reason"].is_null() {
                return Err(contract(format!(
                    "{prefix} active lesson has deactivation fields"
                )));
            }
            (Value::Null, Value::Null)
        } else {
            let deactivated_at = timestamp_text(
                &entry["deactivated_at"],
                &format!("{prefix}.deactivated_at"),
            )?;
            if parse_timestamp(&deactivated_at)? < parse_timestamp(&activated_at)? {
                return Err(contract(format!(
                    "{prefix}.deactivated_at predates activated_at"
                )));
            }
            (
                Value::String(deactivated_at),
                Value::String(text(
                    &entry["deactivate_reason"],
                    &format!("{prefix}.deactivate_reason"),
                    MAX_TEXT_CHARS,
                )?),
            )
        };
        normalized.push(json!({
            "lesson_id": id,
            "status": status,
            "lesson": validate_lesson(&entry["lesson"], &format!("{prefix}.lesson"))?,
            "scope": validate_scope(&entry["scope"], &format!("{prefix}.scope"))?,
            "evidence_handles": handles,
            "activated_at": activated_at,
            "activated_by": "sol",
            "expires_at": expires_at,
            "decision_reason": text(&entry["decision_reason"], &format!("{prefix}.decision_reason"), MAX_TEXT_CHARS)?,
            "deactivated_at": deactivated_at,
            "deactivate_reason": deactivate_reason,
        }));
    }
    let latest = normalized
        .iter()
        .filter_map(|entry| {
            entry["deactivated_at"]
                .as_str()
                .or_else(|| entry["activated_at"].as_str())
        })
        .map(parse_timestamp)
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .max();
    if latest
        .is_some_and(|latest| parse_timestamp(&updated_at).is_ok_and(|updated| updated < latest))
    {
        return Err(contract(
            "registry.updated_at predates a lesson state change",
        ));
    }
    Ok(json!({"schema_version": 1, "updated_at": updated_at, "lessons": normalized}))
}

fn write_json(locked: &store::LockedState, name: &str, value: &Value) -> Result<()> {
    let mut bytes = brief::canonical_json(value)?.into_bytes();
    bytes.push(b'\n');
    locked.write_atomic(name, &bytes)
}

fn event_matches_scope(event: &Value, scope: &Value) -> bool {
    scope.as_object().is_some_and(|scope| {
        scope
            .iter()
            .all(|(field, expected)| event.get(field) == Some(expected))
    })
}

fn verify_handles(
    entry: &Value,
    records: &BTreeMap<String, Value>,
    activated_at: Option<&str>,
) -> Result<()> {
    let mut logical_parents = BTreeSet::new();
    let mut receipts = BTreeSet::new();
    for digest in entry["evidence_handles"].as_array().expect("validated") {
        let digest = digest.as_str().expect("validated");
        let event = records.get(digest).ok_or_else(|| {
            contract(format!(
                "lesson {} evidence is absent from the ledger: {digest}",
                entry["lesson_id"].as_str().unwrap_or_default()
            ))
        })?;
        if !event_matches_scope(event, &entry["scope"]) {
            return Err(contract(format!(
                "lesson {} evidence does not match its activation scope",
                entry["lesson_id"].as_str().unwrap_or_default()
            )));
        }
        let understanding = event
            .get("understanding")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                contract(format!(
                    "lesson {} evidence lacks a distinct attempt receipt",
                    entry["lesson_id"].as_str().unwrap_or_default()
                ))
            })?;
        if let Some(activated_at) = activated_at
            && parse_timestamp(event["ts"].as_str().expect("validated"))?
                > parse_timestamp(activated_at)?
        {
            return Err(contract(format!(
                "lesson {} evidence postdates activation",
                entry["lesson_id"].as_str().unwrap_or_default()
            )));
        }
        logical_parents.insert(
            understanding["logical_parent_packet_id"]
                .as_str()
                .unwrap_or_default(),
        );
        receipts.insert(
            understanding["final_receipt_digest"]
                .as_str()
                .unwrap_or_default(),
        );
    }
    let expected = entry["evidence_handles"]
        .as_array()
        .expect("validated")
        .len();
    if logical_parents.len() != expected || receipts.len() != expected {
        return Err(contract(format!(
            "lesson {} needs distinct adjudicated attempts",
            entry["lesson_id"].as_str().unwrap_or_default()
        )));
    }
    Ok(())
}

fn selection_entry(entry: &Value) -> Value {
    json!({
        "lesson_id": entry["lesson_id"],
        "version": entry["lesson"]["version"],
        "evidence_handles": entry["evidence_handles"]
            .as_array()
            .expect("validated")
            .iter()
            .map(|digest| format!("{LEDGER_NAME}#sha256={}", digest.as_str().expect("validated")))
            .collect::<Vec<_>>(),
    })
}

fn selection_receipt(registry: &Value, request: &Value, now: &str) -> Result<Value> {
    let now_dt = parse_timestamp(now)?;
    let mut applicable = Vec::new();
    let mut excluded = Vec::new();
    for entry in registry["lessons"].as_array().expect("validated") {
        let reason = if entry["status"] != "active" {
            Some("inactive")
        } else if parse_timestamp(entry["expires_at"].as_str().expect("validated"))? <= now_dt {
            Some("expired")
        } else if !event_matches_scope(request, &entry["scope"]) {
            Some("scope_mismatch")
        } else {
            None
        };
        if let Some(reason) = reason {
            excluded.push(json!({"lesson_id": entry["lesson_id"], "reason": reason}));
        } else {
            applicable.push(entry.clone());
        }
    }
    applicable.sort_by(|left, right| {
        let left_time = parse_timestamp(left["activated_at"].as_str().expect("validated"))
            .expect("validated timestamp");
        let right_time = parse_timestamp(right["activated_at"].as_str().expect("validated"))
            .expect("validated timestamp");
        right_time
            .cmp(&left_time)
            .then_with(|| right["lesson_id"].as_str().cmp(&left["lesson_id"].as_str()))
    });
    excluded.sort_by(|left, right| {
        left["lesson_id"]
            .as_str()
            .cmp(&right["lesson_id"].as_str())
            .then_with(|| left["reason"].as_str().cmp(&right["reason"].as_str()))
    });
    let blocked = applicable.len() > MAX_SELECTED_LESSONS;
    let included = if blocked {
        &[][..]
    } else {
        applicable.as_slice()
    };
    let request_digest = brief::digest(request)?;
    let mut result = json!({
        "schema_version": 2,
        "status": if blocked { "blocked" } else { "ready" },
        "now": now,
        "request": request,
        "request_digest": request_digest,
        "candidate_lessons": included.iter().map(|entry| entry["lesson"].clone()).collect::<Vec<_>>(),
        "applicable": applicable.iter().map(selection_entry).collect::<Vec<_>>(),
        "selected": included.iter().map(selection_entry).collect::<Vec<_>>(),
        "excluded": excluded,
        "blocking": if blocked {
            json!({
                "reason": "lesson_capacity_conflict",
                "applicable_count": applicable.len(),
                "limit": MAX_SELECTED_LESSONS,
            })
        } else {
            Value::Null
        },
        "mechanism": {
            "mutates_policy": false,
            "mutates_routes": false,
            "mutates_prompts": false,
            "activation_owner": "sol",
        },
    });
    let digest = brief::digest(&result)?;
    result["selection_digest"] = Value::String(digest);
    Ok(result)
}

fn application_contains(event: &Value, lesson_id: &str, version: &str) -> bool {
    event["lesson_application"]["selected"]
        .as_array()
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item["lesson_id"] == lesson_id && item["version"] == version)
        })
}

fn outcome_counts<'a>(events: impl IntoIterator<Item = &'a Value>) -> Value {
    let mut counts = BTreeMap::from([
        ("accepted_first_pass", 0_u64),
        ("accepted_after_rework", 0_u64),
        ("rejected", 0_u64),
    ]);
    for event in events {
        if let Some(count) = event["outcome"]
            .as_str()
            .and_then(|outcome| counts.get_mut(outcome))
        {
            *count += 1;
        }
    }
    json!(counts)
}

fn evaluate_report(
    registry: &Value,
    records: &BTreeMap<String, Value>,
    request: &Value,
    now: &str,
) -> Result<Value> {
    let now_dt = parse_timestamp(now)?;
    let mut reports = Vec::new();
    for entry in registry["lessons"].as_array().expect("validated") {
        let scope = entry["scope"].as_object().expect("validated");
        if NAMESPACE_FIELDS
            .iter()
            .chain(std::iter::once(&"provider"))
            .any(|field| request.get(*field) != scope.get(*field))
        {
            continue;
        }
        let id = entry["lesson_id"].as_str().expect("validated");
        let version = entry["lesson"]["version"].as_str().expect("validated");
        let evidence = entry["evidence_handles"]
            .as_array()
            .expect("validated")
            .iter()
            .filter_map(|digest| records.get(digest.as_str()?))
            .collect::<Vec<_>>();
        let comparable = records
            .values()
            .filter(|event| event_matches_scope(event, &entry["scope"]))
            .collect::<Vec<_>>();
        let applied = comparable
            .iter()
            .copied()
            .filter(|event| application_contains(event, id, version))
            .collect::<Vec<_>>();
        let without = comparable
            .iter()
            .copied()
            .filter(|event| {
                event.get("lesson_application").is_some()
                    && !application_contains(event, id, version)
            })
            .collect::<Vec<_>>();
        let identities = applied
            .iter()
            .filter_map(|event| {
                Some((
                    event["understanding"]["logical_parent_packet_id"].as_str()?,
                    event["understanding"]["final_receipt_digest"].as_str()?,
                ))
            })
            .collect::<BTreeSet<_>>();
        let outcomes = outcome_counts(applied.iter().copied());
        let without_outcomes = outcome_counts(without.iter().copied());
        let accepted = outcomes["accepted_first_pass"].as_u64().unwrap_or(0)
            + outcomes["accepted_after_rework"].as_u64().unwrap_or(0);
        let improvement = if applied.is_empty() {
            "unobserved"
        } else if outcomes["rejected"].as_u64().unwrap_or(0) > 0 {
            "counterevidence_observed"
        } else if accepted >= 2 && without_outcomes["rejected"].as_u64().unwrap_or(0) > 0 {
            "positive_observation_needs_holdout"
        } else {
            "insufficient_comparable_evidence"
        };
        let security = evidence
            .iter()
            .filter_map(|event| event.get("security_lesson"))
            .collect::<Vec<_>>();
        let guard_candidate = security.len() == evidence.len()
            && !security.is_empty()
            && security.iter().all(|value| *value == security[0]);
        let mismatches = scope
            .iter()
            .filter(|(field, expected)| request.get(*field) != Some(*expected))
            .map(|(field, _)| field.clone())
            .collect::<Vec<_>>();
        let dependency_fields = [
            "provider",
            "model",
            "harness",
            "harness_release",
            "reasoning",
            "agent_mode",
            "brief_version",
            "toolchain_epoch",
        ]
        .into_iter()
        .collect::<BTreeSet<_>>();
        let namespaces_match = NAMESPACE_FIELDS
            .iter()
            .all(|field| request.get(*field) == scope.get(*field));
        let expired = parse_timestamp(entry["expires_at"].as_str().expect("validated"))? <= now_dt;
        let mut stale_reasons = Vec::new();
        if expired {
            stale_reasons.push("expired".to_owned());
        }
        if namespaces_match {
            stale_reasons.extend(
                mismatches
                    .iter()
                    .filter(|field| dependency_fields.contains(field.as_str()))
                    .map(|field| format!("dependency_mismatch:{field}")),
            );
        }
        let recommendation = if entry["status"] != "active" || !stale_reasons.is_empty() {
            "retire"
        } else if outcomes["rejected"].as_u64().unwrap_or(0) > 0 {
            "narrow"
        } else if guard_candidate {
            "guard_candidate"
        } else {
            "keep"
        };
        reports.push(json!({
            "lesson_id": id,
            "version": version,
            "registry_status": entry["status"],
            "source_error_proven_by_sol": true,
            "source_evidence_count": evidence.len(),
            "source_evidence_handles": entry["evidence_handles"].as_array().expect("validated").iter().map(|digest| format!("{LEDGER_NAME}#sha256={}", digest.as_str().expect("validated"))).collect::<Vec<_>>(),
            "source_evidence_outcomes": outcome_counts(evidence.iter().copied()),
            "applicable_to_request": mismatches.is_empty() && !expired && entry["status"] == "active",
            "scope_mismatches": mismatches,
            "stale": !stale_reasons.is_empty(),
            "stale_reasons": stale_reasons,
            "applied_distinct_attempts": identities.len(),
            "outcomes_with_lesson": outcomes,
            "outcomes_without_lesson": without_outcomes,
            "improvement_evidence": improvement,
            "counterevidence_observed": outcomes["rejected"].as_u64().unwrap_or(0) > 0,
            "machine_guard_candidate": guard_candidate,
            "recommendation": recommendation,
        }));
    }
    reports.sort_by(|left, right| {
        left["lesson_id"]
            .as_str()
            .cmp(&right["lesson_id"].as_str())
            .then_with(|| left["version"].as_str().cmp(&right["version"].as_str()))
    });
    let mut result = json!({
        "schema_version": 1,
        "now": now,
        "request": request,
        "request_digest": brief::digest(request)?,
        "lessons": reports,
        "mechanism": {
            "mutates_registry": false,
            "mutates_policy": false,
            "mutates_routes": false,
            "promotion_owner": "sol",
        },
    });
    result["report_digest"] = Value::String(brief::digest(&result)?);
    Ok(result)
}

pub fn read_json(path: &Path, label: &str) -> Result<Value> {
    let bytes = std::fs::read(path).map_err(|source| LearningError::Io {
        action: "read input",
        path: path.to_path_buf(),
        source,
    })?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(contract(format!("{label} exceeds {MAX_INPUT_BYTES} bytes")));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| contract(format!("{label} is not valid UTF-8 JSON: {error}")))
}

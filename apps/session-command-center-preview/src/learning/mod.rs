//! Bounded delegation learning with no policy self-promotion.
//!
//! The public surface is intentionally small.  [`LearningCycle`] prepares a
//! delegation, settles one Root-adjudicated attempt, and evaluates lessons.
//! Registry activation remains an explicit Root operation and is not exposed by
//! the prepare/settle wrapper.

mod confidence;
mod cycle;
mod experience;
mod review;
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
pub use experience::{
    CARD_DEFAULT_BYTES, CaptureSource, CardRequest, Judgment, compile_experience_capsule,
    render_capsule_text,
};
pub use review::{ReviewError, review_panel_markdown};

pub const MAX_SELECTED_LESSONS: usize = 3;
/// Finite prompt budget for injected lesson text, in canonical JSON bytes.
///
/// The budget bounds the prompt independently of the lesson count, so a few
/// very long lessons block preparation instead of silently growing the Brief.
pub const LESSON_CONTEXT_BUDGET_BYTES: usize = 4_096;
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
const REGISTRY_ENTRY_FIELDS: &[&str] = &[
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
];
const ACTIVATION_FIELDS: &[&str] = &[
    "schema_version",
    "lesson_id",
    "lesson",
    "scope",
    "evidence_record_digests",
    "expires_at",
    "decision_reason",
    "activated_by",
];
const COVERAGE_FIELDS: &[&str] = &[
    "kind",
    "lesson_version",
    "scope_digest",
    // The relevant source/context snapshot the coverage was established on, and
    // the toolchain epoch it holds for. Both are compared against the request
    // being prepared now, so old evidence cannot cover a new input.
    "input_digest",
    "source_epoch",
    // The named gate, counter-probe or accepted receipt that enforces it.
    "oracle",
    "evidence_digest",
];
/// Why a coverage claim did or did not verify against the current input.
const COVERAGE_REASONS: &[&str] = &[
    "verified",
    "not_declared",
    "unbound_input",
    "stale_input",
    "evidence_missing",
    "oracle_mismatch",
];
/// How an applicable lesson is honoured.
///
/// `test` and `enforced_environment` are machine-checked, so they cost no
/// prompt bytes. `understood_instruction` still travels in the Brief text and
/// is only credible when an accepted UnderstandingReceipt proves it landed.
const COVERAGE_KINDS: &[&str] = &["test", "enforced_environment", "understood_instruction"];
const EVENT_BASE_FIELDS: &[&str] = &[
    "source_epoch",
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
    // Corrections, and the output a scope check rejected. Both are real cost.
    "correction_turns",
    "rejected_output_tokens",
];
const COST_NUMBER_FIELDS: &[&str] = &[
    "wall_s",
    // Root's own review time is the Root effort of the attempt.
    "sol_review_s",
    "critic_s",
    "waiting_s",
    "integration_s",
    "rework_s",
    "provider_cost_usd",
    "understanding_s",
    "observed_api_charge_usd",
    "list_price_estimate_usd",
    // Account-wide window utilization observed before the attempt. It is not
    // this attempt's consumption and is never summed as task cost. The older
    // name stays readable and keeps exactly the same meaning.
    "preflight_account_utilization_percent",
    "subscription_quota_percent",
];
/// The percentage fields. A percentage is not money and is never totalled.
const UTILIZATION_FIELDS: &[&str] = &[
    "preflight_account_utilization_percent",
    "subscription_quota_percent",
];
/// Money-like fields are never mixed. Each answers a different question, and an
/// absent field stays unknown instead of becoming a zero in a total.
const MONEY_FIELDS: &[&str] = &[
    "observed_api_charge_usd",
    "list_price_estimate_usd",
    "provider_cost_usd",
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
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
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
        Ok(Self::new(PathBuf::from(home).join(".codex/state/scalens")))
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
        // `coverage` is the one optional addition. Everything else stays exact.
        optional_fields(activation, ACTIVATION_FIELDS, &["coverage"], "activation")?;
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
        let lesson = validate_lesson(&activation["lesson"], "activation.lesson")?;
        let scope = validate_scope(&activation["scope"], "activation.scope")?;
        let mut entry = json!({
            "lesson_id": lesson_id,
            "status": "active",
            "lesson": lesson,
            "scope": scope,
            "evidence_handles": handles,
            "activated_at": now,
            "activated_by": "sol",
            "expires_at": expires_at,
            "decision_reason": text(&activation["decision_reason"], "activation.decision_reason", MAX_TEXT_CHARS)?,
            "deactivated_at": Value::Null,
            "deactivate_reason": Value::Null,
        });
        if let Some(coverage) = activation.get("coverage") {
            let coverage = validate_coverage(
                coverage,
                "activation.coverage",
                &entry["lesson"],
                &entry["scope"],
            )?;
            entry
                .as_object_mut()
                .expect("entry object")
                .insert("coverage".to_owned(), coverage);
        }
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
        selection_receipt(&registry, &records, &request, &now)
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

/// Every required field, plus a closed list of optional additions.
fn optional_fields(
    map: &Map<String, Value>,
    required: &[&str],
    optional: &[&str],
    name: &str,
) -> Result<()> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let allowed = required
        .iter()
        .chain(optional)
        .copied()
        .collect::<BTreeSet<_>>();
    if !actual.is_subset(&allowed) || !required.iter().all(|field| map.contains_key(*field)) {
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

/// Structural validation of one lesson coverage claim.
///
/// The claim is bound to the exact lesson version and scope it covers, so a
/// coverage object cannot be copied between lessons or survive a new version.
fn validate_coverage(value: &Value, name: &str, lesson: &Value, scope: &Value) -> Result<Value> {
    let coverage = object(value, name)?;
    exact_fields(coverage, COVERAGE_FIELDS, name)?;
    let kind = text(&coverage["kind"], &format!("{name}.kind"), MAX_TEXT_CHARS)?;
    if !COVERAGE_KINDS.contains(&kind.as_str()) {
        return Err(contract(format!(
            "{name}.kind must be test, enforced_environment or understood_instruction"
        )));
    }
    let lesson_version = text(
        &coverage["lesson_version"],
        &format!("{name}.lesson_version"),
        MAX_TEXT_CHARS,
    )?;
    if lesson["version"] != Value::String(lesson_version.clone()) {
        return Err(contract(format!(
            "{name}.lesson_version does not bind this lesson version"
        )));
    }
    let scope_digest = digest_text(&coverage["scope_digest"], &format!("{name}.scope_digest"))?;
    if scope_digest != brief::digest(scope)? {
        return Err(contract(format!(
            "{name}.scope_digest does not bind this lesson scope"
        )));
    }
    Ok(json!({
        "kind": kind,
        "lesson_version": lesson_version,
        "scope_digest": scope_digest,
        "input_digest": digest_text(&coverage["input_digest"], &format!("{name}.input_digest"))?,
        "source_epoch": text(&coverage["source_epoch"], &format!("{name}.source_epoch"), MAX_TEXT_CHARS)?,
        "oracle": text(&coverage["oracle"], &format!("{name}.oracle"), MAX_TEXT_CHARS)?,
        "evidence_digest": digest_text(&coverage["evidence_digest"], &format!("{name}.evidence_digest"))?,
    }))
}

/// The input a selection or report is being made for, right now.
///
/// Coverage is only credible against this: the relevant source/context digest
/// of the packet being prepared, separately from the toolchain it runs under.
#[derive(Clone, Copy, Debug, Default)]
struct CurrentInput<'a> {
    context_digest: Option<&'a str>,
    source_epoch: Option<&'a str>,
    toolchain_epoch: Option<&'a str>,
}

fn current_input(request: &Value) -> CurrentInput<'_> {
    let field = |name: &str| {
        request
            .get(name)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
    };
    CurrentInput {
        context_digest: field("context_digest"),
        source_epoch: field("source_epoch"),
        toolchain_epoch: field("toolchain_epoch"),
    }
}

/// Why a coverage claim holds, or does not hold, for the current input.
///
/// A historical passing gate is not coverage of today's packet. The claim must
/// name the same relevant source/context digest and toolchain epoch as the
/// request being prepared, and the ledger record it points at must carry that
/// same input and the named oracle. Anything else falls back to instruction.
fn coverage_binding_state(
    entry: &Value,
    records: &BTreeMap<String, Value>,
    current: CurrentInput<'_>,
) -> &'static str {
    let Some(coverage) = entry.get("coverage").and_then(Value::as_object) else {
        return "not_declared";
    };
    let scope = &entry["scope"];
    let evidence_digest = coverage["evidence_digest"].as_str().unwrap_or_default();
    let input_digest = coverage["input_digest"].as_str().unwrap_or_default();
    let source_epoch = coverage["source_epoch"].as_str().unwrap_or_default();
    let oracle = coverage["oracle"].as_str().unwrap_or_default();
    // Without a current input identity nothing can be compared, so nothing is
    // covered. The lesson travels as instruction text instead.
    let (Some(current_digest), Some(current_epoch)) =
        (current.context_digest, current.source_epoch)
    else {
        return "unbound_input";
    };
    if input_digest != current_digest || source_epoch != current_epoch {
        return "stale_input";
    }
    let bound = |event: &Value| {
        event_matches_scope(event, scope)
            && event["context_digest"] == input_digest
            && event["source_epoch"] == source_epoch
            && event.get("toolchain_epoch").and_then(Value::as_str) == current.toolchain_epoch
    };
    match coverage["kind"].as_str() {
        // The named gate of a real recorded attempt on this exact input.
        Some("test") => match records.get(evidence_digest).filter(|event| bound(event)) {
            None => "evidence_missing",
            Some(event) if event["gate_covered"] == true && event["gate_name"] == oracle => {
                "verified"
            }
            Some(_) => "oracle_mismatch",
        },
        // A deterministic counter-probe: the environment refuses the mistake.
        Some("enforced_environment") => {
            match records.get(evidence_digest).filter(|event| bound(event)) {
                None => "evidence_missing",
                Some(event) if event["security_lesson"]["counter_probe"] == oracle => "verified",
                Some(_) => "oracle_mismatch",
            }
        }
        // Accepted understanding, not a claim that an instruction was read.
        Some("understood_instruction") => {
            let candidates = records
                .values()
                .filter(|event| bound(event))
                .filter(|event| event["understanding"]["final_receipt_digest"] == evidence_digest)
                .collect::<Vec<_>>();
            if candidates.is_empty() {
                return "evidence_missing";
            }
            if candidates.iter().any(|event| {
                event["understanding"]["final_receipt_digest"] == oracle
                    && event["understanding"]["sol_verdict"] == "accept"
                    && event["understanding"]["initial_status"] == "aligned"
            }) {
                "verified"
            } else {
                "oracle_mismatch"
            }
        }
        _ => "not_declared",
    }
}

/// Does the coverage claim hold for the input being prepared right now?
fn coverage_evidence_verified(
    entry: &Value,
    records: &BTreeMap<String, Value>,
    current: CurrentInput<'_>,
) -> bool {
    coverage_binding_state(entry, records, current) == "verified"
}

/// Machine-checked coverage is the only kind that costs no prompt bytes.
fn machine_covered(
    entry: &Value,
    records: &BTreeMap<String, Value>,
    current: CurrentInput<'_>,
) -> bool {
    matches!(
        entry["coverage"]["kind"].as_str(),
        Some("test" | "enforced_environment")
    ) && coverage_evidence_verified(entry, records, current)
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
    // The relevant source/context snapshot of the packet being prepared. It is
    // optional so older requests stay readable, but without it no lesson can be
    // machine-covered: coverage has nothing current to bind to.
    allowed.insert("context_digest");
    allowed.insert("source_epoch");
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
    if let Some(value) = request.get("source_epoch") {
        normalized.insert(
            "source_epoch".to_owned(),
            Value::String(text(value, "request.source_epoch", MAX_TEXT_CHARS)?),
        );
    }
    if let Some(value) = request.get("context_digest") {
        normalized.insert(
            "context_digest".to_owned(),
            Value::String(digest_text(value, "request.context_digest")?),
        );
    }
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
    let version = event
        .get("schema_version")
        .unwrap_or(&Value::Null)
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
    if let Some(value) = map.get("source_epoch") {
        text(value, "event.source_epoch", MAX_TEXT_CHARS)?;
    }
    map.insert(
        "ts".to_owned(),
        Value::String(timestamp_text(
            map.get("ts").unwrap_or(&Value::Null),
            "event.ts",
        )?),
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
        text(
            map.get(field).unwrap_or(&Value::Null),
            field,
            MAX_TEXT_CHARS,
        )?;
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
            text(
                map.get(field).unwrap_or(&Value::Null),
                field,
                MAX_TEXT_CHARS,
            )?;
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
                digest_text(map.get(field).unwrap_or(&Value::Null), field)?;
            }
            if application["selection_digest"] != map["lesson_selection_digest"] {
                return Err(contract(
                    "lesson_application.selection_digest must match lesson_selection_digest",
                ));
            }
        }
        map.insert("lesson_application".to_owned(), application);
    }
    let outcome = map
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !matches!(
        outcome,
        "accepted_first_pass" | "accepted_after_rework" | "rejected"
    ) {
        return Err(contract(
            "outcome must be accepted_first_pass, accepted_after_rework, or rejected",
        ));
    }
    for field in ["gate_covered", "critic_covered"] {
        if !map.get(field).is_some_and(Value::is_boolean) {
            return Err(contract(format!("{field} must be a boolean")));
        }
    }
    for field in [
        "critic_findings_accepted",
        "critic_findings_rejected",
        "escaped_defects",
    ] {
        if map.get(field).and_then(Value::as_u64).is_none() {
            return Err(contract(format!("{field} must be a non-negative integer")));
        }
    }
    if map["gate_covered"] == true {
        text(
            map.get("gate_name").unwrap_or(&Value::Null),
            "gate_name",
            MAX_TEXT_CHARS,
        )?;
    } else {
        map.remove("gate_name");
    }
    if map["critic_covered"] == true {
        text(
            map.get("critic_name").unwrap_or(&Value::Null),
            "critic_name",
            MAX_TEXT_CHARS,
        )?;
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
        for field in UTILIZATION_FIELDS {
            if let Some(percent) = normalized_cost.get(*field).and_then(Value::as_f64)
                && percent > 100.0
            {
                return Err(contract(format!(
                    "{field} is a percentage between 0 and 100"
                )));
            }
        }
        // The two names mean the same observation, so recording both would
        // invite adding one account reading to another.
        if UTILIZATION_FIELDS
            .iter()
            .all(|field| normalized_cost.contains_key(*field))
        {
            return Err(contract(
                "event.cost records the preflight account utilization once, not under both names",
            ));
        }
        // The legacy field never said whether it was billed or estimated, so it
        // cannot stand next to the classified fields without double counting.
        if normalized_cost.contains_key("provider_cost_usd")
            && (normalized_cost.contains_key("observed_api_charge_usd")
                || normalized_cost.contains_key("list_price_estimate_usd"))
        {
            return Err(contract(
                "event.cost cannot mix the unclassified provider_cost_usd with observed_api_charge_usd or list_price_estimate_usd",
            ));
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
        optional_fields(entry, REGISTRY_ENTRY_FIELDS, &["coverage"], &prefix)?;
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
        let lesson = validate_lesson(&entry["lesson"], &format!("{prefix}.lesson"))?;
        let scope = validate_scope(&entry["scope"], &format!("{prefix}.scope"))?;
        let mut normalized_entry = json!({
            "lesson_id": id,
            "status": status,
            "lesson": lesson,
            "scope": scope,
            "evidence_handles": handles,
            "activated_at": activated_at,
            "activated_by": "sol",
            "expires_at": expires_at,
            "decision_reason": text(&entry["decision_reason"], &format!("{prefix}.decision_reason"), MAX_TEXT_CHARS)?,
            "deactivated_at": deactivated_at,
            "deactivate_reason": deactivate_reason,
        });
        if let Some(coverage) = entry.get("coverage") {
            let coverage = validate_coverage(
                coverage,
                &format!("{prefix}.coverage"),
                &normalized_entry["lesson"],
                &normalized_entry["scope"],
            )?;
            normalized_entry
                .as_object_mut()
                .expect("entry object")
                .insert("coverage".to_owned(), coverage);
        }
        normalized.push(normalized_entry);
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

fn selection_receipt(
    registry: &Value,
    records: &BTreeMap<String, Value>,
    request: &Value,
    now: &str,
) -> Result<Value> {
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
    // Every applicable lesson is classified. A machine-checked lesson is
    // honoured without prompt text; everything else must travel as instruction
    // text and is therefore counted against the finite budget.
    let current = current_input(request);
    let mut coverage = Vec::with_capacity(applicable.len());
    let mut instruction = Vec::new();
    for entry in &applicable {
        let reason = coverage_binding_state(entry, records, current);
        let verified = reason == "verified";
        let covered = machine_covered(entry, records, current);
        coverage.push(json!({
            "lesson_id": entry["lesson_id"],
            "version": entry["lesson"]["version"],
            "declared_kind": entry["coverage"]["kind"].as_str().unwrap_or("none"),
            "evidence_verified": verified,
            "reason": reason,
            "state": if covered { "machine_covered" } else { "instruction_required" },
        }));
        if !covered {
            instruction.push(entry.clone());
        }
    }
    let instruction_lessons = instruction
        .iter()
        .map(|entry| entry["lesson"].clone())
        .collect::<Vec<_>>();
    let required_bytes = brief::canonical_json(&Value::Array(instruction_lessons.clone()))?.len();
    let over_capacity = instruction.len() > MAX_SELECTED_LESSONS;
    let over_budget = required_bytes > LESSON_CONTEXT_BUDGET_BYTES;
    let blocked = over_capacity || over_budget;
    let included = if blocked {
        &[][..]
    } else {
        instruction.as_slice()
    };
    let request_digest = brief::digest(request)?;
    let mut result = json!({
        "schema_version": 3,
        "status": if blocked { "blocked" } else { "ready" },
        "now": now,
        "request": request,
        "request_digest": request_digest,
        "candidate_lessons": included.iter().map(|entry| entry["lesson"].clone()).collect::<Vec<_>>(),
        "applicable": applicable.iter().map(selection_entry).collect::<Vec<_>>(),
        "coverage": coverage,
        "selected": included.iter().map(selection_entry).collect::<Vec<_>>(),
        "excluded": excluded,
        "context_budget": {
            "limit_bytes": LESSON_CONTEXT_BUDGET_BYTES,
            "required_bytes": required_bytes,
            "used_bytes": if blocked { 0 } else { required_bytes },
            "instruction_lessons": instruction.len(),
            "limit_lessons": MAX_SELECTED_LESSONS,
        },
        "blocking": if blocked {
            json!({
                "reason": if over_capacity { "lesson_capacity_conflict" } else { "lesson_context_budget_conflict" },
                "applicable_count": applicable.len(),
                "instruction_count": instruction.len(),
                "limit": MAX_SELECTED_LESSONS,
                "budget_bytes": LESSON_CONTEXT_BUDGET_BYTES,
                "required_bytes": required_bytes,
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
    let report_input = current_input(request);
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
            "coverage": {
                "declared_kind": entry["coverage"]["kind"].as_str().unwrap_or("none"),
                "evidence_verified": coverage_evidence_verified(entry, records, report_input),
                "binding_state": coverage_binding_state(entry, records, report_input),
                "costs_prompt_bytes": !machine_covered(entry, records, report_input),
            },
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

//! Capture: one experience row built from a machine record plus Root's judgment.
//!
//! Root types only the judgment: verdict, cause, task family and optional
//! lessons, hidden-oracle result, review minutes and commit. Everything else is
//! read from the machine record of the attempt: a bridge job record (with its
//! invocation intent), a Luna receipt or an OpenCode receipt. A fact the record
//! does not carry stays `unknown`, and an unobserved cost stays `null`; nothing
//! is copied from a neighbouring row or guessed from a default. Token and cost
//! telemetry is kept as a `telemetry:` evidence reference, never as a charge.
//!
//! The row goes through the same append-only store and schema as
//! `experience-record`. Every captured row cites its machine record as
//! `source:<kind>:<identity>`; capturing a record that already has a row is
//! refused unless `--prior` names one of its rows, and such a correction is
//! tagged `corrects-prior` so the routing card and the ledger count only the
//! latest judgment of one attempt.

use chrono::{SecondsFormat, Utc};

use super::*;
use crate::brief::sha256_bytes;
use crate::models;
use crate::routing::WorkClass;

/// Tag prefixes and markers that captured rows carry. The card and the ledger
/// read them back; a hand-written row simply lacks them.
pub(super) const CAPTURE_PREFIX: &str = "capture:";
pub(super) const HIDDEN_ORACLE_PREFIX: &str = "hidden-oracle:";
pub(super) const SELF_CHECK_PREFIX: &str = "self-check:";
pub(super) const WORK_CLASS_PREFIX: &str = "work-class:";
pub(super) const CORRECTS_PRIOR: &str = "corrects-prior";
pub(super) const SOURCE_PREFIX: &str = "source:";
/// A lesson is one summary line of a captured row.
pub(super) const LESSON_PREFIX: &str = "lesson: ";
pub(super) const UNKNOWN: &str = "unknown";

const MAX_SOURCE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_LESSONS: usize = 6;
const MAX_LESSON_BYTES: usize = 300;
const MAX_TAGS: usize = 16;
const MAX_REF_BYTES: usize = MAX_LONG;
const JOB_SCHEMA: u64 = 1;
const RECEIPT_SCHEMA: u64 = 1;

/// The machine record one capture reads.
#[derive(Clone, Debug)]
pub enum CaptureSource {
    /// `<state_dir>/jobs/<job_id>.json` and its invocation intent.
    BridgeJob { state_dir: PathBuf, job_id: String },
    /// A validated private pre-task refusal from the bridge.
    BridgeAdmissionRefusal(PathBuf),
    /// A `scalens worker luna` receipt.
    LunaReceipt(PathBuf),
    /// A `scalens worker opencode` recovery receipt.
    OpenCodeReceipt(PathBuf),
    /// One proven pre-job refusal in a cycle's append-only admission history.
    CycleAdmissionRefusal { cycle_dir: PathBuf, ordinal: u64 },
    /// An existing cycle blocked before any dispatch.
    CycleBlocked { cycle_dir: PathBuf },
}

/// What only Root knows about one attempt.
#[derive(Clone, Debug, Default)]
pub struct Judgment {
    pub verdict: String,
    pub cause: String,
    pub task_family: String,
    pub project: String,
    pub lessons: Vec<String>,
    /// `passed`, `failed` or `none`; absent means not reported.
    pub hidden_oracle: Option<String>,
    pub root_minutes: Option<u64>,
    pub commit: Option<String>,
    pub prior: Option<String>,
    pub work_class: Option<String>,
    /// RFC 3339; the current UTC time when absent.
    pub recorded_at: Option<String>,
}

/// What a machine record says about one attempt.
struct Observed {
    /// The machine source's kind, used as the capture tag.
    kind: &'static str,
    /// The brief kind of this source, for a proposed lint rule.
    lint_kind: &'static str,
    label: String,
    source_ref: String,
    delivery: String,
    executor: Value,
    task_contract_digest: String,
    brief_digest: String,
    digest_basis: String,
    wall_ms: Option<u64>,
    estimated_usd: Option<f64>,
    task_tags: Vec<String>,
    self_check: Option<String>,
    drift: Option<String>,
    refs: Vec<String>,
    intervention: String,
}

impl LearningCycle {
    /// Captures one attempt from its machine record and records it.
    ///
    /// The receipt carries the recorded row, its source reference and the brief
    /// kind of the source (for a proposed lint rule).
    pub fn capture_experience(&self, source: &CaptureSource, judgment: &Judgment) -> Result<Value> {
        validate_judgment(judgment)?;
        let observed = match source {
            CaptureSource::BridgeJob { state_dir, job_id } => {
                observe_bridge_job(state_dir, job_id)?
            }
            CaptureSource::BridgeAdmissionRefusal(path) => observe_bridge_refusal(path)?,
            CaptureSource::LunaReceipt(path) => observe_luna(path)?,
            CaptureSource::OpenCodeReceipt(path) => observe_opencode(path)?,
            CaptureSource::CycleAdmissionRefusal { cycle_dir, ordinal } => {
                observe_cycle_refusal(cycle_dir, *ordinal)?
            }
            CaptureSource::CycleBlocked { cycle_dir } => observe_cycle_blocked(cycle_dir)?,
        };
        let recorded_at = match &judgment.recorded_at {
            Some(value) => value.clone(),
            None => Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        };
        let (mut receipt, event) = self.record_captured(
            &observed.source_ref,
            judgment.prior.as_deref(),
            |existing| build_event(&observed, judgment, existing, &recorded_at),
        )?;
        let map = receipt.as_object_mut().expect("receipt object");
        map.insert("source_ref".to_owned(), json!(observed.source_ref));
        map.insert("lint_kind".to_owned(), json!(observed.lint_kind));
        map.insert("record".to_owned(), event);
        Ok(receipt)
    }

    /// The rows that already cite bridge job `job_id` as their machine record,
    /// in experience-ID order. Read only: nothing is created or written.
    pub fn bridge_job_rows(&self, job_id: &str) -> Result<Vec<String>> {
        Ok(self
            .bridge_job_records(job_id)?
            .iter()
            .filter_map(|row| row["experience_id"].as_str().map(str::to_owned))
            .collect())
    }

    fn bridge_job_records(&self, job_id: &str) -> Result<Vec<Value>> {
        let source_ref = format!("{SOURCE_PREFIX}bridge-job:{job_id}");
        Ok(load_all(&self.root)?
            .into_iter()
            .filter(|row| {
                row["evidence_refs"]
                    .as_array()
                    .is_some_and(|refs| refs.iter().any(|item| item.as_str() == Some(&source_ref)))
            })
            .collect())
    }

    /// Compare a crash replay with the single saved capture. Only field names
    /// escape this read-only check; generated IDs and recording time do not
    /// change the meaning of a judgment.
    pub(crate) fn bridge_job_replay_conflicts(
        &self,
        state_dir: &Path,
        job_id: &str,
        judgment: &Judgment,
    ) -> Result<Vec<&'static str>> {
        validate_judgment(judgment)?;
        let rows = self.bridge_job_records(job_id)?;
        let [row] = rows.as_slice() else {
            return Err(contract(
                "judgment replay requires exactly one saved bridge job row",
            ));
        };
        let observed = observe_bridge_job(state_dir, job_id)?;
        let expected = build_event(
            &observed,
            judgment,
            &[],
            row["recorded_at"]
                .as_str()
                .expect("validated recording time"),
        )?;
        let mut conflicts = Vec::new();
        for (field, saved, proposed) in [
            (
                "verdict",
                &row["outcome"]["status"],
                &expected["outcome"]["status"],
            ),
            (
                "cause",
                &row["outcome"]["cause"],
                &expected["outcome"]["cause"],
            ),
            ("task_family", &row["task_family"], &expected["task_family"]),
            ("project", &row["project"], &expected["project"]),
            // Capture forbids CR/LF in lessons, so exact summary equality
            // preserves every lesson and its order without a lossy parser.
            (
                "lessons",
                &row["outcome"]["summary"],
                &expected["outcome"]["summary"],
            ),
            (
                "root_minutes",
                &row["cost"]["root_review_ms"],
                &expected["cost"]["root_review_ms"],
            ),
            (
                "prior",
                &row["prior_experience_id"],
                &expected["prior_experience_id"],
            ),
            (
                "source_contract",
                &row["task_contract_digest"],
                &expected["task_contract_digest"],
            ),
            (
                "source_brief",
                &row["brief_digest"],
                &expected["brief_digest"],
            ),
        ] {
            if saved != proposed {
                conflicts.push(field);
            }
        }
        let prefixed = |row: &Value, field: &str, prefix: &str| {
            strings(&row[field])
                .into_iter()
                .filter(|text| text.starts_with(prefix))
                .collect::<Vec<_>>()
        };
        for (field, container, prefix, required) in [
            ("hidden_oracle", "tags", HIDDEN_ORACLE_PREFIX, true),
            (
                "work_class",
                "tags",
                WORK_CLASS_PREFIX,
                judgment.work_class.is_some(),
            ),
            ("commit", "evidence_refs", "commit:", false),
            ("source_job", "evidence_refs", SOURCE_PREFIX, true),
        ] {
            let saved = prefixed(row, container, prefix);
            let proposed = prefixed(&expected, container, prefix);
            // Task tags can collide with judgment tags. Ambiguous legacy
            // encoding and absent mandatory fields never establish equality.
            if saved != proposed || saved.len() > 1 || (required && saved.len() != 1) {
                conflicts.push(field);
            }
        }
        if !strings(&row["tags"])
            .iter()
            .any(|tag| tag == "capture:bridge-job")
        {
            conflicts.push("capture_kind");
        }
        Ok(conflicts)
    }
}

// --------------------------------------------------------------- judgment ---

fn validate_judgment(judgment: &Judgment) -> Result<()> {
    if !matches!(
        judgment.verdict.as_str(),
        "accepted" | "revised" | "failed" | "abandoned"
    ) {
        return Err(contract(
            "--verdict must be accepted, revised, failed or abandoned",
        ));
    }
    if !matches!(
        judgment.cause.as_str(),
        "worker" | "brief" | "source" | "validator" | "environment" | "unknown"
    ) {
        return Err(contract(
            "--cause must be worker, brief, source, validator, environment or unknown",
        ));
    }
    text(&json!(judgment.task_family), "--task-family", MAX_SHORT)?;
    text(&json!(judgment.project), "--project", MAX_SHORT)?;
    if judgment.lessons.len() > MAX_LESSONS {
        return Err(contract(format!(
            "at most {MAX_LESSONS} --lesson values are accepted"
        )));
    }
    for lesson in &judgment.lessons {
        let lesson = text(&json!(lesson), "--lesson", MAX_LESSON_BYTES)?;
        if lesson.contains(['\n', '\r']) || lesson.trim() != lesson {
            return Err(contract(
                "--lesson must be one trimmed line; give several --lesson values instead",
            ));
        }
    }
    if let Some(oracle) = &judgment.hidden_oracle
        && !matches!(oracle.as_str(), "passed" | "failed" | "none")
    {
        return Err(contract("--hidden-oracle must be passed, failed or none"));
    }
    if judgment
        .root_minutes
        .is_some_and(|minutes| minutes > 10_000)
    {
        return Err(contract("--root-minutes must be at most 10000"));
    }
    if let Some(commit) = &judgment.commit {
        let shaped = (7..=64).contains(&commit.len())
            && commit
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !shaped {
            return Err(contract(
                "--commit must be 7..=64 lowercase hexadecimal characters",
            ));
        }
    }
    if let Some(prior) = &judgment.prior {
        text(&json!(prior), "--prior", MAX_SHORT)?;
    }
    if let Some(work_class) = &judgment.work_class {
        WorkClass::parse(work_class).map_err(|error| contract(format!("--work-class: {error}")))?;
    }
    if let Some(recorded_at) = &judgment.recorded_at {
        DateTime::parse_from_rfc3339(recorded_at)
            .map_err(|error| contract(format!("--now must be an RFC 3339 timestamp: {error}")))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- sources ---

/// Reads one machine record without following a symlink.
fn read_source(path: &Path, label: &str) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(|source| LearningError::Io {
        action: "inspect capture source",
        path: path.to_path_buf(),
        source,
    })?;
    if !metadata.file_type().is_file() {
        return Err(contract(format!(
            "{label} must be a regular file, not a symlink or directory: {}",
            path.display()
        )));
    }
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(contract(format!(
            "{label} exceeds {MAX_SOURCE_BYTES} bytes: {}",
            path.display()
        )));
    }
    fs::read(path).map_err(|source| LearningError::Io {
        action: "read capture source",
        path: path.to_path_buf(),
        source,
    })
}

fn parse_source(bytes: &[u8], label: &str, path: &Path) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|error| {
        contract(format!(
            "{label} {} is not valid JSON: {error}",
            path.display()
        ))
    })
}

fn string(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(string)
        .map(str::to_owned)
        .collect()
}

fn hex64(value: &Value) -> Option<String> {
    string(value)
        .filter(|text| {
            text.len() == 64
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .map(str::to_owned)
}

/// A reported duration in milliseconds; a float from the harness is rounded.
fn millis(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.is_finite() && *number >= 0.0)
            .map(|number| number.round() as u64)
    })
}

fn money(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|amount| amount.is_finite() && *amount >= 0.0)
}

/// The family an exact ID or a family name belongs to, in the shipped
/// registry. A `provider/` prefix is ignored.
pub(super) fn family_name(id: &str) -> Option<&'static str> {
    let registry = models::registry();
    let id = id.rsplit('/').next().unwrap_or(id);
    registry
        .family(id)
        .map(models::Family::name)
        .or_else(|| registry.family_of(id))
}

/// The one observed exact ID of the requested family. Mixed, absent or
/// foreign-only observations stay unknown.
fn observed_model(actual: &[String], requested: &str) -> String {
    let family = family_name(requested);
    let mut matching: Vec<&String> = actual
        .iter()
        .filter(|id| family.is_none() || family_name(id) == family)
        .collect();
    matching.sort();
    matching.dedup();
    match matching.as_slice() {
        [one] => (*one).clone(),
        _ => UNKNOWN.to_owned(),
    }
}

/// Provider and manufacturer of a family from the registry. A manufacturer is
/// only named where the provider is the manufacturer.
fn provider_of(requested: &str, observed: &str) -> (String, String) {
    let provider = family_name(observed)
        .or_else(|| family_name(requested))
        .and_then(|family| models::registry().family(family))
        .map(|family| family.provider().to_owned());
    match provider {
        Some(provider) if matches!(provider.as_str(), "anthropic" | "openai") => {
            (provider.clone(), provider)
        }
        Some(provider) => (UNKNOWN.to_owned(), provider),
        None => (UNKNOWN.to_owned(), UNKNOWN.to_owned()),
    }
}

#[allow(clippy::too_many_arguments)]
fn executor(
    role: &str,
    manufacturer: &str,
    provider: &str,
    model_requested: &str,
    model_observed: &str,
    effort_requested: &str,
    effort_observed: &str,
    harness: &str,
    harness_version: &str,
) -> Value {
    json!({
        "role": role,
        "manufacturer": manufacturer,
        "provider": provider,
        "model_requested": model_requested,
        "model_observed": model_observed,
        "effort_requested": effort_requested,
        "effort_observed": effort_observed,
        "harness": harness,
        "harness_version": harness_version,
    })
}

/// Telemetry kept as evidence, never as a charge: only scalar fields of the
/// supplied objects, bounded to one evidence reference.
fn telemetry(fields: &[(&str, &Value)]) -> Option<String> {
    let mut out = Map::new();
    out.insert("kind".to_owned(), json!("telemetry_not_billing"));
    for (name, value) in fields {
        match *value {
            Value::Null => {}
            Value::Object(map) => {
                let scalars: Map<String, Value> = map
                    .iter()
                    .filter(|(_, item)| !item.is_object() && !item.is_array())
                    .map(|(key, item)| (key.clone(), item.clone()))
                    .collect();
                if !scalars.is_empty() {
                    out.insert((*name).to_owned(), Value::Object(scalars));
                }
            }
            Value::Array(_) => {}
            scalar => {
                out.insert((*name).to_owned(), scalar.clone());
            }
        }
    }
    if out.len() == 1 {
        return None;
    }
    let text = format!("telemetry:{}", Value::Object(out));
    (text.len() <= MAX_REF_BYTES).then_some(text)
}

fn bridge_role(arguments: &Value) -> &'static str {
    match arguments["filesystem_access"].as_str() {
        Some("isolated-worktree") => "implement",
        Some("read-only") => "review",
        Some("none") => "respond",
        // A new session defaults to no filesystem; a revision inherits a mode
        // this record does not name.
        _ if arguments["session_id"].is_null() => "respond",
        _ => UNKNOWN,
    }
}

fn observe_bridge_job(state_dir: &Path, job_id: &str) -> Result<Observed> {
    uuid::Uuid::parse_str(job_id)
        .map_err(|_| contract(format!("--job must be a bridge job UUID, not {job_id}")))?;
    let path = state_dir.join("jobs").join(format!("{job_id}.json"));
    let job = parse_source(
        &read_source(&path, "bridge job record")?,
        "bridge job record",
        &path,
    )?;
    if job["schema"].as_u64() != Some(JOB_SCHEMA) || job["job_id"].as_str() != Some(job_id) {
        return Err(contract(format!(
            "{} is not a schema {JOB_SCHEMA} record of job {job_id}",
            path.display()
        )));
    }
    let status = job["status"].as_str().unwrap_or_default().to_owned();
    if !matches!(status.as_str(), "completed" | "failed" | "interrupted") {
        return Err(contract(format!(
            "job {job_id} is {status}; capture only a completed, failed or interrupted job"
        )));
    }
    let arguments = &job["arguments"];
    let result = &job["result"];
    let observed_cost = &job["error"]["details"]["observed_cost"];

    // An absent model is the bridge's default family, not an unknown one.
    let model_requested = string(&result["requested_model"])
        .or_else(|| string(&arguments["model"]))
        .unwrap_or(crate::opus::claude::DEFAULT_MODEL_FAMILY)
        .to_owned();
    let mut actual = strings(&result["actual_models"]);
    if actual.is_empty() {
        actual = strings(&observed_cost["actual_models"]);
    }
    let model_observed = observed_model(&actual, &model_requested);
    // An absent effort is the bridge's documented `auto`.
    let effort_requested = string(&result["requested_effort"])
        .or_else(|| string(&arguments["effort"]))
        .unwrap_or("auto")
        .to_owned();
    let effort_observed = string(&result["effective_effort"])
        .unwrap_or(UNKNOWN)
        .to_owned();
    let harness_version = bridge_harness_version(state_dir, job_id)?;
    let (manufacturer, provider) = provider_of(&model_requested, &model_observed);
    let role = bridge_role(arguments);

    let (brief_digest, contract_digest, basis) =
        match (string(&arguments["task"]), arguments.is_object()) {
            (Some(task), true) => (
                sha256_bytes(task.as_bytes()),
                digest(arguments)?,
                "digest-basis:brief=sha256(arguments.task);contract=sha256(canonical arguments)",
            ),
            _ => {
                let whole = digest(&job)?;
                (whole.clone(), whole, "digest-basis:source-record")
            }
        };

    let telemetry_source = &result["telemetry"];
    let wall_ms =
        millis(&telemetry_source["duration_ms"]).or_else(|| millis(&observed_cost["duration_ms"]));
    let estimated_usd = money(&telemetry_source["total_cost_usd_estimate"])
        .or_else(|| money(&observed_cost["list_price_estimate_usd"]));

    let self_check = match (status.as_str(), &result["self_check"]) {
        ("completed", Value::Null) => Some("none".to_owned()),
        (_, Value::Object(report)) => Some(
            report
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN)
                .to_owned(),
        ),
        _ => Some(UNKNOWN.to_owned()),
    };
    let drift = result["model_drift"].as_object().map(|drift| {
        format!(
            "{} {}->{}",
            drift
                .get("family")
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN),
            drift
                .get("registry_latest")
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN),
            drift
                .get("observed")
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN),
        )
    });

    let mut refs = Vec::new();
    let code = job["error"]["code"].as_str();
    refs.push(match code {
        Some(code) => format!("delivery:{status};code={code}"),
        None => format!("delivery:{status}"),
    });
    if !actual.is_empty() {
        refs.push(format!("actual-models:{}", actual.join(",")));
    }
    refs.push(format!("bridge-invocation:{job_id}"));
    if let Value::Object(worktree) = &result["worktree"] {
        let changed = worktree
            .get("changed_files")
            .and_then(Value::as_array)
            .map_or_else(|| UNKNOWN.to_owned(), |files| files.len().to_string());
        let diff = worktree
            .get("diff_sha256")
            .and_then(Value::as_str)
            .unwrap_or(UNKNOWN);
        refs.push(format!(
            "worktree:changed_files={changed};diff_sha256={diff}"
        ));
    }
    refs.push(format!(
        "turn:phase={};session={}",
        string(&arguments["phase"]).unwrap_or("legacy"),
        if arguments["session_id"].is_null() {
            "fresh"
        } else {
            "resumed"
        }
    ));
    if let Value::Object(report) = &result["self_check"] {
        let field = |name: &str| {
            report
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or("none")
                .to_owned()
        };
        refs.push(format!(
            "self-check:status={};reason={};failed_step={}",
            field("status"),
            field("reason"),
            field("failed_step")
        ));
    }
    if let Some(drift) = &drift {
        refs.push(format!("model-drift:{drift}"));
    }
    let usage = if telemetry_source.is_object() {
        &telemetry_source["usage"]
    } else {
        &observed_cost["token_usage"]
    };
    let models_used = telemetry_source["model_usage"]
        .as_object()
        .map(|models| json!(models.keys().cloned().collect::<Vec<_>>().join(",")))
        .unwrap_or(Value::Null);
    if let Some(telemetry) = telemetry(&[
        ("duration_ms", &telemetry_source["duration_ms"]),
        ("duration_api_ms", &telemetry_source["duration_api_ms"]),
        (
            "total_cost_usd_estimate",
            &telemetry_source["total_cost_usd_estimate"],
        ),
        (
            "list_price_estimate_usd",
            &observed_cost["list_price_estimate_usd"],
        ),
        ("usage", usage),
        ("model_usage_models", &models_used),
    ]) {
        refs.push(telemetry);
    }

    let mode = string(&arguments["filesystem_access"]).unwrap_or("unnamed");
    Ok(Observed {
        kind: "bridge-job",
        lint_kind: "bridge-job",
        label: format!("bridge job {job_id}"),
        source_ref: format!("{SOURCE_PREFIX}bridge-job:{job_id}"),
        delivery: status,
        executor: executor(
            role,
            &manufacturer,
            &provider,
            &model_requested,
            &model_observed,
            &effort_requested,
            &effort_observed,
            "claude-code",
            &harness_version,
        ),
        task_contract_digest: contract_digest,
        brief_digest,
        digest_basis: basis.to_owned(),
        wall_ms,
        estimated_usd,
        task_tags: strings(&arguments["task_tags"]),
        self_check,
        drift,
        refs,
        intervention: format!(
            "Delegated through the Scalens bridge as job {job_id} (filesystem {mode})."
        ),
    })
}

/// The Claude Code release the invocation attested, from the job's own
/// invocation intent. An absent intent is unknown; an intent of another
/// invocation is refused.
fn bridge_harness_version(state_dir: &Path, job_id: &str) -> Result<String> {
    let path = state_dir
        .join("invocations")
        .join(job_id)
        .join("intent.json");
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(UNKNOWN.to_owned()),
        Err(source) => {
            return Err(LearningError::Io {
                action: "inspect invocation intent",
                path,
                source,
            });
        }
        Ok(_) => {}
    }
    let intent = parse_source(
        &read_source(&path, "invocation intent")?,
        "invocation intent",
        &path,
    )?;
    if intent["contract"].as_str() != Some(crate::opus::evidence::CONTRACT)
        || intent["invocation_id"].as_str() != Some(job_id)
    {
        return Err(contract(format!(
            "{} is not the invocation intent of job {job_id}",
            path.display()
        )));
    }
    Ok(string(&intent["harness"]["attested_version"])
        .unwrap_or(UNKNOWN)
        .to_owned())
}

fn observe_luna(path: &Path) -> Result<Observed> {
    let bytes = read_source(path, "Luna receipt")?;
    let receipt = parse_source(&bytes, "Luna receipt", path)?;
    let status = receipt["status"].as_str().unwrap_or_default().to_owned();
    if receipt["schema_version"].as_u64() != Some(RECEIPT_SCHEMA)
        || !matches!(status.as_str(), "attested" | "failed")
        || !receipt["dispatch"].is_object()
    {
        return Err(contract(format!(
            "{} is not a schema {RECEIPT_SCHEMA} Luna receipt (attested or failed with dispatch)",
            path.display()
        )));
    }
    let sha = sha256_bytes(&bytes);
    let dispatch = &receipt["dispatch"];
    let attested = status == "attested";
    // A failed receipt names the route's model and effort, which were requested
    // and never observed.
    let (model_requested, model_observed, effort_requested, effort_observed, version) = if attested
    {
        (
            string(&dispatch["requested_model"]).unwrap_or(UNKNOWN),
            string(&dispatch["model"]).unwrap_or(UNKNOWN),
            string(&dispatch["requested_reasoning_effort"]).unwrap_or(UNKNOWN),
            string(&dispatch["reasoning_effort"]).unwrap_or(UNKNOWN),
            string(&dispatch["cli_version"]).unwrap_or(UNKNOWN),
        )
    } else {
        (
            string(&dispatch["model"]).unwrap_or(UNKNOWN),
            UNKNOWN,
            string(&dispatch["reasoning_effort"]).unwrap_or(UNKNOWN),
            UNKNOWN,
            UNKNOWN,
        )
    };
    let (manufacturer, provider) = provider_of(model_requested, model_observed);
    let role = if receipt["write_qualification"].is_object()
        || dispatch["permission_profile"].is_string()
    {
        "implement"
    } else {
        "review"
    };
    let bindings = &receipt["bindings"];
    let (brief_digest, contract_digest, basis) = match (
        hex64(&bindings["effective_prompt_digest"]),
        hex64(&bindings["packet_digest"]),
    ) {
        (Some(brief), Some(packet)) => (
            brief,
            packet,
            "digest-basis:brief=bindings.effective_prompt_digest;contract=bindings.packet_digest",
        ),
        _ => (sha.clone(), sha.clone(), "digest-basis:source-record"),
    };
    let drift = [&receipt["model_drift"], &dispatch["model_drift"]]
        .into_iter()
        .find_map(Value::as_object)
        .map(|drift| {
            format!(
                "{} {}->{}",
                drift
                    .get("family")
                    .and_then(Value::as_str)
                    .unwrap_or(UNKNOWN),
                drift
                    .get("registry_latest")
                    .and_then(Value::as_str)
                    .unwrap_or(UNKNOWN),
                drift
                    .get("observed")
                    .and_then(Value::as_str)
                    .unwrap_or(UNKNOWN),
            )
        });
    let mut refs = vec![match (status.as_str(), receipt["error_code"].as_str()) {
        ("failed", Some(code)) if !code.is_empty() => format!("delivery:failed;code={code}"),
        _ => format!("delivery:{status}"),
    }];
    if !attested && let Some(launched) = dispatch["worker_process_launched"].as_bool() {
        refs.push(format!(
            "worker-process:{}",
            if launched { "launched" } else { "not-launched" }
        ));
    }
    if let Some(thread) = string(&dispatch["thread_id"]) {
        refs.push(format!("luna-thread:{thread}"));
    }
    if let Some(route) = string(&receipt["route"]["route_id"]) {
        refs.push(format!("luna-route:{route}"));
    }
    if let Some(drift) = &drift {
        refs.push(format!("model-drift:{drift}"));
    }
    let evidence = &receipt["evidence"];
    let usage = if evidence["usage"].is_null() {
        ("terminal_usage", &evidence["terminal_usage"])
    } else {
        ("usage", &evidence["usage"])
    };
    if let Some(telemetry) = telemetry(&[usage, ("credits", &evidence["credits"])]) {
        refs.push(telemetry);
    }
    Ok(Observed {
        kind: "luna",
        lint_kind: "codex-cell",
        label: format!("Luna receipt {}", &sha[..16]),
        source_ref: format!("{SOURCE_PREFIX}luna-receipt:{sha}"),
        delivery: status,
        executor: executor(
            role,
            &manufacturer,
            &provider,
            model_requested,
            model_observed,
            effort_requested,
            effort_observed,
            "codex-cli",
            version,
        ),
        task_contract_digest: contract_digest,
        brief_digest,
        digest_basis: basis.to_owned(),
        wall_ms: receipt["runner_wall_ms"].as_u64(),
        estimated_usd: None,
        task_tags: Vec::new(),
        self_check: None,
        drift,
        refs,
        intervention: format!(
            "Dispatched through the Scalens Luna runner ({role}); receipt sha256 {sha}."
        ),
    })
}

fn observe_opencode(path: &Path) -> Result<Observed> {
    let bytes = read_source(path, "OpenCode receipt")?;
    let receipt = parse_source(&bytes, "OpenCode receipt", path)?;
    let status = receipt["status"].as_str().unwrap_or_default().to_owned();
    let info = match status.as_str() {
        "recovered" => &receipt["recovery"],
        "rejected" => &receipt["terminal"],
        "failed" => &receipt["dispatch"],
        _ => &Value::Null,
    };
    if receipt["schema_version"].as_u64() != Some(RECEIPT_SCHEMA) || !info.is_object() {
        return Err(contract(format!(
            "{} is not a schema {RECEIPT_SCHEMA} OpenCode receipt (recovered, rejected or failed)",
            path.display()
        )));
    }
    let sha = sha256_bytes(&bytes);
    // A failed recovery has no attested terminal identity. Requested axes
    // remain useful, but must never masquerade as the model that ran.
    let terminal = if status == "failed" {
        &Value::Null
    } else {
        info
    };
    let model_observed = string(&terminal["model_id"]).unwrap_or(UNKNOWN);
    let model_requested = string(&receipt["model_resolution"]["family"])
        .or_else(|| string(&receipt["dispatch"]["model_requested"]))
        .unwrap_or(UNKNOWN);
    let effort_requested = string(&receipt["dispatch"]["reasoning_effort"]).unwrap_or(UNKNOWN);
    let provider = string(&terminal["provider_id"]).unwrap_or(UNKNOWN);
    let effort_observed = string(&terminal["variant"]).unwrap_or(UNKNOWN);
    let mut refs = vec![match string(&receipt["classification"]) {
        Some(classification) => format!("delivery:{status};classification={classification}"),
        None => format!("delivery:{status}"),
    }];
    if status == "failed"
        && let Some(code) = string(&receipt["error_code"])
    {
        refs.push(format!("refusal-code:{code}"));
    }
    if let Some(launched) = receipt["dispatch"]["worker_process_launched"].as_bool() {
        refs.push(format!(
            "worker-process:{}",
            if launched { "launched" } else { "not-launched" }
        ));
    }
    if let Some(session) = string(&receipt["session_id"]) {
        refs.push(format!("opencode-session:{session}"));
    }
    if let Some(telemetry) = telemetry(&[
        ("tokens", &terminal["tokens"]),
        ("opencode_cost_field", &terminal["cost"]),
    ]) {
        refs.push(telemetry);
    }
    Ok(Observed {
        kind: "opencode",
        lint_kind: "opencode-cell",
        label: format!("OpenCode receipt {}", &sha[..16]),
        source_ref: format!("{SOURCE_PREFIX}opencode-receipt:{sha}"),
        delivery: status,
        executor: executor(
            UNKNOWN,
            UNKNOWN,
            provider,
            model_requested,
            model_observed,
            effort_requested,
            effort_observed,
            "opencode",
            UNKNOWN,
        ),
        task_contract_digest: sha.clone(),
        brief_digest: sha.clone(),
        digest_basis: "digest-basis:source-record".to_owned(),
        wall_ms: receipt["runner_wall_ms"].as_u64(),
        estimated_usd: None,
        task_tags: Vec::new(),
        self_check: None,
        drift: None,
        refs,
        intervention: format!(
            "Recovered through the Scalens OpenCode runner; receipt sha256 {sha}."
        ),
    })
}

fn observe_bridge_refusal(path: &Path) -> Result<Observed> {
    // The producer owns closed-schema, private-file, size, UUID, stage and
    // no-task-call validation. Do not weaken it with the generic JSON reader.
    let receipt =
        crate::opus::admission_refusal::read(path).map_err(|cause| contract(cause.to_string()))?;
    let immutable = serde_json::to_value(&receipt).map_err(|cause| contract(cause.to_string()))?;
    let source_digest = digest(&immutable)?;
    let stage = serde_json::to_value(receipt.stage).map_err(|cause| contract(cause.to_string()))?;
    let stage = stage
        .as_str()
        .expect("typed refusal stage serializes as text");
    let mut refs = vec![
        format!(
            "bridge-refusal:stage={stage};code={};request_sha256={};task_provider_call_attempted=false;at={}",
            receipt.refusal.code, receipt.request_sha256, receipt.recorded_at
        ),
        format!("refusal-reason:{}", receipt.refusal.message),
    ];
    if let Some(retry_after) = &receipt.refusal.retry_after {
        refs.push(format!("refusal-retry-after:{retry_after}"));
    }
    Ok(Observed {
        kind: "bridge-refusal",
        lint_kind: "bridge-job",
        label: format!("bridge admission refusal {}", receipt.attempt_id),
        source_ref: format!("{SOURCE_PREFIX}bridge-refusal:{}", receipt.attempt_id),
        delivery: "refused".to_owned(),
        executor: executor(
            UNKNOWN, UNKNOWN, UNKNOWN,
            receipt.requested.model_requested.as_deref().unwrap_or(&receipt.requested.model_selected),
            UNKNOWN, receipt.requested.effort_requested.as_deref().unwrap_or(UNKNOWN),
            UNKNOWN, &receipt.requested.harness_requested, UNKNOWN,
        ),
        task_contract_digest: receipt.request_sha256,
        // No brief text is retained. This field binds the complete immutable
        // validated receipt, independent of its filesystem location or layout.
        brief_digest: source_digest,
        digest_basis: "digest-basis:contract=request_sha256;brief=sha256(canonical bridge-admission-refusal receipt)".to_owned(),
        wall_ms: None,
        estimated_usd: None,
        task_tags: Vec::new(),
        self_check: None,
        drift: None,
        refs,
        intervention: "Captured a bridge admission refusal before its task-provider call; local/account probes and costs remain unobserved.".to_owned(),
    })
}

fn observe_cycle_refusal(cycle_dir: &Path, ordinal: u64) -> Result<Observed> {
    let index = ordinal
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .ok_or_else(|| contract("cycle refusal index must be a positive integer"))?;
    // load reads the bounded regular cycle file and validates the same record
    // as its controller. It does not recover jobs, create locks or dispatch.
    let cycle = crate::cycle::load(cycle_dir).map_err(|cause| contract(cause.to_string()))?;
    let refusal = cycle.admission_refusals.get(index).ok_or_else(|| {
        contract(format!(
            "cycle {} has no admission refusal {ordinal}",
            cycle.cycle_id
        ))
    })?;
    // Packet/route are fixed at start; rerouting creates another cycle. Bind
    // only those immutable facts and this event, never mutable state or errors.
    let binding = digest(&json!({
        "cycle_id": cycle.cycle_id,
        "ordinal": ordinal,
        "refusal": refusal,
        "packet": cycle.packet,
        "route": cycle.route,
    }))?;
    let cycle_id = uuid::Uuid::parse_str(&cycle.cycle_id)
        .expect("cycle load checked the UUID")
        .to_string();
    Ok(Observed {
        kind: "cycle-refusal",
        lint_kind: "bridge-job",
        label: format!("cycle {cycle_id} admission refusal {ordinal}"),
        source_ref: format!("{SOURCE_PREFIX}cycle-refusal:{cycle_id}:{ordinal}"),
        delivery: "refused".to_owned(),
        executor: executor(UNKNOWN, UNKNOWN, UNKNOWN, &cycle.route.model, UNKNOWN,
            &cycle.route.reasoning, UNKNOWN, &cycle.route.harness, UNKNOWN),
        task_contract_digest: binding.clone(),
        brief_digest: cycle.packet.digest.clone(),
        digest_basis: "digest-basis:cycle-refusal=sha256(cycle,ordinal,error,packet,route)".to_owned(),
        wall_ms: None,
        estimated_usd: None,
        task_tags: Vec::new(),
        self_check: None,
        drift: None,
        refs: vec![format!("admission-refusal:code={};action={};at={}", refusal.code, refusal.action, refusal.at),
            format!("refusal-reason:{}", crate::opus::redact::provider_text(&refusal.message)),
            format!("cycle-refusal-binding:{binding}")],
        intervention: "Captured a pre-job admission refusal from its existing cycle owner; no model execution or charge is asserted.".to_owned(),
    })
}

fn observe_cycle_blocked(cycle_dir: &Path) -> Result<Observed> {
    // Reuse the controller's bounded regular-file read and schema validation;
    // observing a saved block does not recover jobs or modify the cycle.
    let cycle = crate::cycle::load(cycle_dir).map_err(|cause| contract(cause.to_string()))?;
    if cycle.state != crate::cycle::State::Blocked {
        return Err(contract("cycle blocked capture needs the blocked state"));
    }
    let block = cycle
        .blocked
        .as_ref()
        .ok_or_else(|| contract("blocked cycle has no block"))?;
    let kind = match block.kind {
        crate::cycle::BlockKind::RouteSelectionMismatch => "route_selection_mismatch",
        crate::cycle::BlockKind::PreparationBlocked => "preparation_blocked",
        crate::cycle::BlockKind::BriefLintFindings => "brief_lint_findings",
    };
    let binding = digest(&json!({
        "cycle_id": cycle.cycle_id,
        "packet": cycle.packet,
        "route": cycle.route,
        "block": block,
    }))?;
    let cycle_id = uuid::Uuid::parse_str(&cycle.cycle_id)
        .expect("cycle load checked the UUID")
        .to_string();
    Ok(Observed {
        kind: "cycle-blocked",
        lint_kind: "bridge-job",
        label: format!("blocked cycle {cycle_id}"),
        source_ref: format!("{SOURCE_PREFIX}cycle-blocked:{cycle_id}"),
        delivery: "blocked".to_owned(),
        executor: executor(UNKNOWN, UNKNOWN, UNKNOWN, &cycle.route.model, UNKNOWN,
            &cycle.route.reasoning, UNKNOWN, &cycle.route.harness, UNKNOWN),
        task_contract_digest: binding.clone(),
        brief_digest: cycle.packet.digest.clone(),
        digest_basis: "digest-basis:cycle-blocked=sha256(cycle,packet,route,block)".to_owned(),
        wall_ms: None,
        estimated_usd: None,
        task_tags: Vec::new(),
        self_check: None,
        drift: None,
        refs: vec![format!("cycle-block:kind={kind}"),
            format!("block-reason:{}", crate::opus::redact::provider_text(&block.reason)),
            format!("cycle-blocked-binding:{binding}")],
        intervention: "Captured a saved pre-dispatch block from its existing cycle owner; no model execution or charge is asserted.".to_owned(),
    })
}

// ------------------------------------------------------------------ event ---

/// Keeps an evidence reference inside the schema bound without splitting a
/// character. The source reference itself is always short.
fn bounded(reference: String) -> String {
    if reference.len() <= MAX_REF_BYTES {
        return reference;
    }
    let mut cut = MAX_REF_BYTES;
    while !reference.is_char_boundary(cut) {
        cut -= 1;
    }
    reference[..cut].to_owned()
}

/// The identity used by capture IDs, derived only from a supported machine source.
fn captured_stem(source_ref: &str) -> Option<String> {
    if let Some(attempt_id) = source_ref.strip_prefix("source:bridge-refusal:") {
        let parsed = uuid::Uuid::parse_str(attempt_id).ok()?;
        if parsed.to_string() != attempt_id {
            return None;
        }
        return Some(format!("bridge-refusal-{attempt_id}"));
    }
    if let Some(cycle_id) = source_ref.strip_prefix("source:cycle-blocked:") {
        let parsed = uuid::Uuid::parse_str(cycle_id).ok()?;
        if parsed.to_string() != cycle_id {
            return None;
        }
        return Some(format!("cycle-blocked-{cycle_id}"));
    }
    if let Some(identity) = source_ref.strip_prefix("source:cycle-refusal:") {
        let (cycle_id, digits) = identity.split_once(':')?;
        let parsed = uuid::Uuid::parse_str(cycle_id).ok()?;
        let ordinal = digits.parse::<u64>().ok()?;
        if parsed.to_string() != cycle_id || ordinal == 0 || ordinal.to_string() != digits {
            return None;
        }
        return Some(format!("cycle-refusal-{cycle_id}-{ordinal}"));
    }
    if let Some(job_id) = source_ref.strip_prefix("source:bridge-job:") {
        uuid::Uuid::parse_str(job_id).ok()?;
        return Some(format!("bridge-job-{job_id}"));
    }
    for (prefix, kind) in [
        ("source:luna-receipt:", "luna"),
        ("source:opencode-receipt:", "opencode"),
    ] {
        if let Some(sha) = source_ref.strip_prefix(prefix) {
            if sha.len() != 64
                || !sha
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            {
                return None;
            }
            return Some(format!("{kind}-{}", &sha[..16]));
        }
    }
    None
}

/// Capture order is the generated revision number, not the caller's timestamp
/// or lexicographic ID order. Arbitrary/manual IDs have no capture revision.
pub(super) fn capture_revision(source_ref: &str, experience_id: &str) -> Option<u64> {
    let initial = format!("capture-{}", captured_stem(source_ref)?);
    if experience_id == initial {
        return Some(1);
    }
    let digits = experience_id.strip_prefix(&format!("{initial}-r"))?;
    let revision = digits.parse::<u64>().ok()?;
    (revision >= 2 && revision.to_string() == digits).then_some(revision)
}

fn build_event(
    observed: &Observed,
    judgment: &Judgment,
    existing: &[String],
    recorded_at: &str,
) -> Result<Value> {
    let stem = captured_stem(&observed.source_ref)
        .ok_or_else(|| contract("capture source has no supported machine identity"))?;
    let experience_id = if existing.is_empty() {
        format!("capture-{stem}")
    } else {
        format!("capture-{stem}-r{}", existing.len() + 1)
    };
    let oracle = judgment.hidden_oracle.as_deref().unwrap_or(UNKNOWN);

    let mut tags = vec![
        format!("{CAPTURE_PREFIX}{}", observed.kind),
        format!("{HIDDEN_ORACLE_PREFIX}{oracle}"),
    ];
    if let Some(self_check) = &observed.self_check {
        tags.push(format!("{SELF_CHECK_PREFIX}{self_check}"));
    }
    if let Some(work_class) = &judgment.work_class {
        tags.push(format!("{WORK_CLASS_PREFIX}{work_class}"));
    }
    if judgment.prior.is_some() {
        tags.push(CORRECTS_PRIOR.to_owned());
    }
    let mut overflow = Vec::new();
    for tag in &observed.task_tags {
        if tags.contains(tag) {
            continue;
        }
        if tags.len() < MAX_TAGS && tag.len() <= MAX_SHORT {
            tags.push(tag.clone());
        } else {
            overflow.push(tag.clone());
        }
    }

    let mut refs = vec![observed.source_ref.clone(), observed.digest_basis.clone()];
    refs.extend(observed.refs.iter().cloned());
    if let Some(commit) = &judgment.commit {
        refs.push(format!("commit:{commit}"));
    }
    if !overflow.is_empty() {
        refs.push(format!("task-tags-overflow:{}", overflow.join(",")));
    }
    let refs: Vec<String> = refs.into_iter().map(bounded).collect();

    let mut summary = format!(
        "Captured from {}: delivery {}; self-check {}; hidden oracle {oracle}; model drift {}.",
        observed.label,
        observed.delivery,
        observed.self_check.as_deref().unwrap_or("not applicable"),
        observed.drift.as_deref().unwrap_or("none reported"),
    );
    for lesson in &judgment.lessons {
        summary.push('\n');
        summary.push_str(LESSON_PREFIX);
        summary.push_str(lesson);
    }

    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "experience_id": experience_id,
        "recorded_at": recorded_at,
        "project": judgment.project,
        "task_family": judgment.task_family,
        "task_contract_digest": observed.task_contract_digest,
        "brief_digest": observed.brief_digest,
        "direction": {
            // Root set the brief; the machine record does not name Root's
            // identity, so it stays unknown.
            "setters": [executor(
                "set_brief", UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN,
                UNKNOWN,
            )],
            "executor": observed.executor,
            "reviewers": [],
        },
        "prior_experience_id": judgment.prior,
        "intervention": observed.intervention,
        "prediction": null,
        "outcome": {
            "status": judgment.verdict,
            "cause": judgment.cause,
            "summary": summary,
        },
        "cost": {
            "reported_usd": null,
            "estimated_usd": observed.estimated_usd,
            "wall_ms": observed.wall_ms,
            "root_review_ms": judgment.root_minutes.map(|minutes| minutes * 60_000),
        },
        "evidence_refs": refs,
        "tags": tags,
    }))
}

#[cfg(test)]
mod replay_tests {
    use super::*;

    #[test]
    fn replay_preserves_optional_unknowns_and_reads_without_writing() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().canonicalize().unwrap();
        let learning = LearningCycle::new(root.join("learning"));
        let bridge = root.join("bridge");
        let job_id = uuid::Uuid::new_v4().to_string();
        let judgment = Judgment {
            verdict: "failed".into(),
            cause: "worker".into(),
            task_family: "rust".into(),
            project: "scalens".into(),
            work_class: Some("complex_code".into()),
            ..Judgment::default()
        };
        assert!(learning.bridge_job_rows(&job_id).unwrap().is_empty());
        assert!(
            learning
                .bridge_job_replay_conflicts(&bridge, &job_id, &judgment)
                .is_err()
        );
        assert!(!learning.root.exists(), "read created the store");
        fs::create_dir_all(bridge.join("jobs")).unwrap();
        fs::write(bridge.join("jobs").join(format!("{job_id}.json")),
            serde_json::to_vec(&json!({"schema": 1, "job_id": job_id, "status": "failed",
                "arguments": {"task": "Implement arithmetic"}, "error": {"code": "fixture_failed"}})).unwrap()).unwrap();
        learning
            .capture_experience(
                &CaptureSource::BridgeJob {
                    state_dir: bridge.clone(),
                    job_id: job_id.clone(),
                },
                &judgment,
            )
            .unwrap();
        let db = learning.root.join("experience.sqlite3");
        let before = fs::read(&db).unwrap();
        assert!(
            learning
                .bridge_job_replay_conflicts(&bridge, &job_id, &judgment)
                .unwrap()
                .is_empty()
        );
        let mut changed = judgment.clone();
        changed.root_minutes = Some(0);
        assert_eq!(
            learning
                .bridge_job_replay_conflicts(&bridge, &job_id, &changed)
                .unwrap(),
            vec!["root_minutes"]
        );
        changed = judgment;
        changed.hidden_oracle = Some("none".into());
        assert_eq!(
            learning
                .bridge_job_replay_conflicts(&bridge, &job_id, &changed)
                .unwrap(),
            vec!["lessons", "hidden_oracle"]
        );
        assert_eq!(fs::read(&db).unwrap(), before, "read changed the DB");
    }
}

#[cfg(test)]
mod cycle_refusal_identity_tests {
    use super::capture_revision;

    #[test]
    fn bridge_refusal_identity_and_revision_have_one_exact_spelling() {
        let id = "a1111111-2222-4333-8444-555555555555";
        let source = format!("source:bridge-refusal:{id}");
        let initial = format!("capture-bridge-refusal-{id}");
        assert_eq!(capture_revision(&source, &initial), Some(1));
        assert_eq!(capture_revision(&source, &format!("{initial}-r2")), Some(2));
        for suffix in ["-r1", "-r02", "-r+2", "-r2-tail", "-r18446744073709551616"] {
            assert_eq!(
                capture_revision(&source, &format!("{initial}{suffix}")),
                None
            );
        }
        for identity in [
            id.to_uppercase(),
            format!("{id}:1"),
            "not-a-uuid".to_owned(),
        ] {
            assert_eq!(
                capture_revision(&format!("source:bridge-refusal:{identity}"), &initial),
                None
            );
        }
    }

    #[test]
    fn blocked_cycle_identity_and_revision_have_one_exact_spelling() {
        let id = "a1111111-2222-4333-8444-555555555555";
        let source = format!("source:cycle-blocked:{id}");
        let initial = format!("capture-cycle-blocked-{id}");
        assert_eq!(capture_revision(&source, &initial), Some(1));
        assert_eq!(capture_revision(&source, &format!("{initial}-r2")), Some(2));
        for suffix in ["-r1", "-r02", "-r+2", "-r2-tail", "-r18446744073709551616"] {
            assert_eq!(
                capture_revision(&source, &format!("{initial}{suffix}")),
                None
            );
        }
        for identity in [
            id.to_uppercase(),
            format!("{id}:1"),
            "not-a-uuid".to_owned(),
        ] {
            assert_eq!(
                capture_revision(&format!("source:cycle-blocked:{identity}"), &initial),
                None
            );
        }
        assert_eq!(
            capture_revision(
                &format!("source:cycle-blocked:{id}"),
                &format!("{initial}-1")
            ),
            None
        );
    }

    #[test]
    fn cycle_ordinal_and_revision_have_one_exact_spelling() {
        let id = "a1111111-2222-4333-8444-555555555555";
        let source = format!("source:cycle-refusal:{id}:1");
        let initial = format!("capture-cycle-refusal-{id}-1");
        assert_eq!(capture_revision(&source, &initial), Some(1));
        assert_eq!(capture_revision(&source, &format!("{initial}-r2")), Some(2));
        for suffix in ["-r1", "-r02", "-r+2", "-r2-tail", "-r18446744073709551616"] {
            assert_eq!(
                capture_revision(&source, &format!("{initial}{suffix}")),
                None
            );
        }
        for ordinal in ["0", "01", "+1", "1:2"] {
            assert_eq!(
                capture_revision(&format!("source:cycle-refusal:{id}:{ordinal}"), &initial),
                None
            );
        }
        assert_eq!(
            capture_revision(
                &format!("source:cycle-refusal:{}:1", id.to_uppercase()),
                &initial
            ),
            None
        );
        assert_eq!(
            capture_revision(&format!("source:cycle-refusal:{id}:2"), &initial),
            None
        );
    }
}

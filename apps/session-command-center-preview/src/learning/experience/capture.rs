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
    /// A `scalens worker luna` receipt.
    LunaReceipt(PathBuf),
    /// A `scalens worker opencode` recovery receipt.
    OpenCodeReceipt(PathBuf),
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
    /// `bridge-job`, `luna` or `opencode`: the capture tag.
    kind: &'static str,
    /// The brief kind of this source, for a proposed lint rule.
    lint_kind: &'static str,
    label: String,
    source_ref: String,
    stem: String,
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
            CaptureSource::LunaReceipt(path) => observe_luna(path)?,
            CaptureSource::OpenCodeReceipt(path) => observe_opencode(path)?,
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
        let source_ref = format!("{SOURCE_PREFIX}bridge-job:{job_id}");
        Ok(load_all(&self.root)?
            .iter()
            .filter(|row| {
                row["evidence_refs"]
                    .as_array()
                    .is_some_and(|refs| refs.iter().any(|item| item.as_str() == Some(&source_ref)))
            })
            .filter_map(|row| row["experience_id"].as_str().map(str::to_owned))
            .collect())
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
        stem: format!("bridge-job-{job_id}"),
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
        stem: format!("luna-{}", &sha[..16]),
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
        _ => &Value::Null,
    };
    if receipt["schema_version"].as_u64() != Some(RECEIPT_SCHEMA) || !info.is_object() {
        return Err(contract(format!(
            "{} is not a schema {RECEIPT_SCHEMA} OpenCode receipt (recovered or rejected)",
            path.display()
        )));
    }
    let sha = sha256_bytes(&bytes);
    let model_observed = string(&info["model_id"]).unwrap_or(UNKNOWN);
    let model_requested = string(&receipt["model_resolution"]["family"]).unwrap_or(UNKNOWN);
    let provider = string(&info["provider_id"]).unwrap_or(UNKNOWN);
    let effort_observed = string(&info["variant"]).unwrap_or(UNKNOWN);
    let mut refs = vec![match string(&receipt["classification"]) {
        Some(classification) => format!("delivery:{status};classification={classification}"),
        None => format!("delivery:{status}"),
    }];
    if let Some(session) = string(&receipt["session_id"]) {
        refs.push(format!("opencode-session:{session}"));
    }
    if let Some(telemetry) = telemetry(&[
        ("tokens", &info["tokens"]),
        ("opencode_cost_field", &info["cost"]),
    ]) {
        refs.push(telemetry);
    }
    Ok(Observed {
        kind: "opencode",
        lint_kind: "opencode-cell",
        label: format!("OpenCode receipt {}", &sha[..16]),
        source_ref: format!("{SOURCE_PREFIX}opencode-receipt:{sha}"),
        stem: format!("opencode-{}", &sha[..16]),
        delivery: status,
        executor: executor(
            UNKNOWN,
            UNKNOWN,
            provider,
            model_requested,
            model_observed,
            UNKNOWN,
            effort_observed,
            "opencode",
            UNKNOWN,
        ),
        task_contract_digest: sha.clone(),
        brief_digest: sha.clone(),
        digest_basis: "digest-basis:source-record".to_owned(),
        wall_ms: None,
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

fn build_event(
    observed: &Observed,
    judgment: &Judgment,
    existing: &[String],
    recorded_at: &str,
) -> Result<Value> {
    let experience_id = if existing.is_empty() {
        format!("capture-{}", observed.stem)
    } else {
        format!("capture-{}-r{}", observed.stem, existing.len() + 1)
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

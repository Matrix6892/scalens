//! Launch OpenCode once, then recover the already-durable assistant result.
//!
//! A route pins either one exact `model` (`provider/model`) or a registry
//! `family`.  A family is resolved before the launch from `opencode models`:
//! the registry latest is used only while that catalog lists it, and anything
//! else refuses with the listed candidates, so nothing runs on a guess.
//!
//! The OpenCode release is observed, never pinned ([`crate::harness`]): the
//! native executable is resolved, hashed, its release read and its options
//! probed before anything runs, and a missing required capability refuses.
//! The receipt records the observed release and digest.  When the observed
//! binary offers `--standalone`, it serves the session itself instead of a
//! background service that another release may have started.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value, json};
use thiserror::Error;

use super::process;
use super::{sha256, sha256_file_streaming, write_json_new};
use crate::harness::{self, HarnessError, Observation, Recording, opencode as capability};
use crate::models;

pub const RUNNER_VERSION: &str = "orch-opencode-durable-rust-v1";
const MAX_DB_BYTES: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum OpenCodeError {
    #[error("{cause}; failure receipt lost: {persistence}")]
    FailureReceiptLost {
        #[source]
        cause: Box<OpenCodeError>,
        persistence: String,
    },
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Failed(String),
    /// A family route whose latest the OpenCode catalog does not offer.
    /// Nothing was launched.
    #[error("{0}")]
    ModelUnresolved(models::ModelError),
    /// The observed OpenCode harness refused before anything was launched.
    #[error("{0}")]
    Harness(#[from] HarnessError),
    /// Effective configuration was unavailable or did not prove a route guard.
    #[error("{code}: {provider}/{model}#{variant}: {key}")]
    Config {
        code: &'static str,
        provider: String,
        model: String,
        variant: String,
        key: &'static str,
    },
}

impl OpenCodeError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::FailureReceiptLost { cause, .. } => cause.exit_code(),
            Self::Busy(_) => 2,
            Self::Failed(_) | Self::ModelUnresolved(_) | Self::Harness(_) | Self::Config { .. } => {
                1
            }
        }
    }
}

fn error(message: impl Into<String>) -> OpenCodeError {
    OpenCodeError::Failed(message.into())
}

#[derive(Clone, Debug)]
pub struct RecoveryRequest {
    pub opencode_binary: PathBuf,
    pub database: PathBuf,
    pub session_id: String,
    pub prompt: String,
    pub receipt: PathBuf,
    pub failure_receipt: Option<PathBuf>,
    pub timeout: Duration,
    pub route: Vec<(String, String)>,
    /// Where harness observations are cached and recorded (the bridge state).
    pub harness_state: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DatabaseEvidence {
    device: u64,
    inode: u64,
    sha256: String,
    sha256_wal: Option<String>,
    sha256_journal: Option<String>,
    shm_exists: bool,
}

pub fn recover(request: &RecoveryRequest) -> Result<Value, OpenCodeError> {
    let started = Instant::now();
    ensure_fresh_receipt(&request.receipt)?;
    if let Some(failure) = &request.failure_receipt {
        if absolute_candidate(failure)? == absolute_candidate(&request.receipt)? {
            return Err(error("success and failure receipt paths must differ"));
        }
        ensure_fresh_receipt(failure)?;
    }
    let mut progress = RecoveryProgress::default();
    match run_recovery(request, &mut progress) {
        Ok(mut receipt) => {
            receipt["runner_wall_ms"] = json!(started.elapsed().as_millis() as u64);
            receipt["dispatch"] = dispatch_facts(request, progress.launched);
            // A successful-receipt persistence error is not a failed attempt
            // and never triggers a second write to the failure path.
            write_json_new(&request.receipt, &receipt).map_err(error)?;
            Ok(receipt)
        }
        Err(cause) => {
            let mut receipt = progress.rejection.unwrap_or_else(|| {
                json!({
                    "schema_version": 1,
                    "runner_version": RUNNER_VERSION,
                    "status": "failed",
                    "session_id": request.session_id,
                    "harness_observed": progress.observation,
                    "model_resolution": progress.model_resolution,
                    "launch": progress.launch,
                })
            });
            receipt["error"] = json!(cause.to_string());
            receipt["error_code"] = json!(match &cause {
                OpenCodeError::Harness(inner) => Some(inner.code()),
                OpenCodeError::Config { code, .. } => Some(*code),
                OpenCodeError::Busy(_) => Some("opencode_baseline_busy"),
                _ => None,
            });
            receipt["dispatch"] = dispatch_facts(request, progress.launched);
            receipt["runner_wall_ms"] = json!(started.elapsed().as_millis() as u64);
            match write_failure(request, &receipt) {
                Ok(()) => Err(cause),
                Err(persistence) => Err(OpenCodeError::FailureReceiptLost {
                    cause: Box::new(cause),
                    persistence: persistence.to_string(),
                }),
            }
        }
    }
}

#[derive(Default)]
struct RecoveryProgress {
    observation: Value,
    model_resolution: Value,
    launch: Value,
    /// True only means that the run call was attempted, not successful spawn.
    launched: bool,
    rejection: Option<Value>,
}

fn dispatch_facts(request: &RecoveryRequest, launched: bool) -> Value {
    let axis = |name: &str| {
        request
            .route
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    };
    json!({
        "model_requested": axis("family").or_else(|| axis("model")),
        "reasoning_effort": axis("variant"),
        "worker_process_launched": launched,
    })
}

fn run_recovery(
    request: &RecoveryRequest,
    progress: &mut RecoveryProgress,
) -> Result<Value, OpenCodeError> {
    let database = regular_file(&request.database, "database")?;
    if request.timeout.is_zero() {
        return Err(error("timeout must be positive"));
    }
    // Fresh receipt paths have been checked before any database or CLI probe.
    let observation = harness::shipped().require(harness::OPENCODE_CLI)?.observe(
        &request.opencode_binary,
        &request.harness_state,
        Recording::Record,
    )?;
    progress.observation = observation.to_json();
    let (route, model_resolution) = resolve_route(request, Some(&observation))?;
    progress.model_resolution = model_resolution.clone();
    let command = build_observed_command(
        &observation.executable,
        &request.session_id,
        &request.prompt,
        &route,
        Some(&observation),
    )?;
    check_route_config(&observation, &route)?;
    let baseline_connection = read_only_connection(&database).map_err(map_baseline_error)?;
    let store =
        session_store(&baseline_connection, &request.session_id).map_err(map_baseline_error)?;
    let baseline = assistant_messages(&baseline_connection, store, &request.session_id)
        .map_err(map_baseline_error)?;
    drop(baseline_connection);
    let known_ids = baseline
        .iter()
        .map(|(id, _)| id.clone())
        .collect::<BTreeSet<_>>();
    let identity_before = file_identity(&database)?;

    // The bytes that run are the bytes this launch observed.
    let digest = harness::sha256_stream(&observation.executable).map_err(error)?;
    if digest != observation.sha256 {
        return Err(error(format!(
            "OpenCode changed after it was observed: {} is sha256:{digest}, observed sha256:{}",
            observation.executable.display(),
            observation.sha256
        )));
    }
    progress.launched = true;
    let launched = process::run(
        &observation.executable,
        &command[1..],
        &[],
        request.timeout,
        &[],
    )
    .map_err(|cause| error(cause.to_string()))?;
    let launch = json!({
        "count": 1,
        "argv_sha256": sha256(&serde_json::to_vec(&command).map_err(|cause| error(cause.to_string()))?),
        "timeout_s": request.timeout.as_secs(),
        "outcome": if launched.timed_out { "timeout_terminated" } else { "exited" },
        "return_code": launched.return_code,
        "stdout_sha256": sha256(&launched.stdout),
        "stderr_sha256": sha256(&launched.stderr),
    });
    progress.launch = launch.clone();
    if file_identity(&database)? != identity_before {
        return Err(error("database file was replaced during the client run"));
    }

    let connection = read_only_connection(&database).map_err(|cause| error(cause.to_string()))?;
    let before = database_evidence(&database)?;
    let candidates = assistant_messages(&connection, store, &request.session_id)
        .map_err(|cause| error(cause.to_string()))?;
    let new = candidates
        .into_iter()
        .filter(|(id, _)| !known_ids.contains(id))
        .collect::<Vec<_>>();
    if new.is_empty() {
        return Err(error("expected at least one new assistant message"));
    }
    for (message_id, step) in new.iter().take(new.len() - 1) {
        if step["finish"] != "tool-calls" {
            return Err(error(format!(
                "new message {message_id} has non-tool terminal state"
            )));
        }
        require_completed_at(step, message_id)?;
    }
    let (message_id, payload) = new.last().expect("nonempty");
    let completed_at = require_completed_at(payload, message_id)?;
    let provider_id = nonblank_string(payload, "providerID", message_id)?;
    let model_id = nonblank_string(payload, "modelID", message_id)?;
    let variant = match payload.get("variant") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => {
            return Err(error(format!(
                "new message {message_id} has non-string variant"
            )));
        }
    };
    let pinned = route.iter().cloned().collect::<BTreeMap<_, _>>();
    if let Some(model) = pinned.get("model")
        && model != &format!("{provider_id}/{model_id}")
    {
        return Err(error(format!(
            "new message {message_id} identity does not match pinned model"
        )));
    }
    if let Some(expected) = pinned.get("variant")
        && variant.as_deref() != Some(expected)
    {
        return Err(error(format!(
            "new message {message_id} variant does not match pinned variant"
        )));
    }
    let tokens = normalized_tokens(payload.get("tokens"));
    let finish = payload.get("finish").and_then(Value::as_str);
    if finish == Some("length") {
        let partial = message_text(&connection, store, &request.session_id, message_id, payload)
            .map_err(|cause| error(cause.to_string()))?;
        let after = database_evidence(&database)?;
        if after != before {
            return Err(error("database changed during the recovery window"));
        }
        let rejection = rejection_receipt(
            "incomplete_output",
            request,
            &observation,
            &launch,
            &before,
            json!({
                "message_id": message_id,
                "finish": "length",
                "completed_at": completed_at,
                "provider_id": provider_id,
                "model_id": model_id,
                "variant": variant,
                "tokens": tokens,
                "partial_text_bytes": partial.len(),
                "partial_text_sha256": sha256(partial.as_bytes()),
                "database_evidence_before": before,
                "database_evidence_after": after,
            }),
        );
        progress.rejection = Some(rejection);
        return Err(error(format!(
            "new message {message_id} has finish 'length', rejected as incomplete_output"
        )));
    }
    if finish != Some("stop") {
        return Err(error(format!(
            "new message {message_id} has unexpected finish state"
        )));
    }
    let result_text = message_text(&connection, store, &request.session_id, message_id, payload)
        .map_err(|cause| error(cause.to_string()))?;
    if result_text.trim().is_empty() {
        let after = database_evidence(&database)?;
        if after != before {
            return Err(error("database changed during the recovery window"));
        }
        let rejection = rejection_receipt(
            "zero_delivery",
            request,
            &observation,
            &launch,
            &before,
            json!({
                "message_id": message_id,
                "finish": "stop",
                "completed_at": completed_at,
                "provider_id": provider_id,
                "model_id": model_id,
                "variant": variant,
                "tokens": tokens,
                "text_bytes": result_text.len(),
                "text_sha256": sha256(result_text.as_bytes()),
                "database_evidence_before": before,
                "database_evidence_after": after,
            }),
        );
        progress.rejection = Some(rejection);
        return Err(error(format!(
            "new message {message_id} has empty text, rejected as zero_delivery"
        )));
    }
    let cost = payload
        .get("cost")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .and_then(Number::from_f64)
        .map(Value::Number)
        .unwrap_or(Value::Null);
    let after = database_evidence(&database)?;
    if after != before {
        return Err(error("database changed during the recovery window"));
    }
    drop(connection);

    let receipt = json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "recovered",
        "session_id": request.session_id,
        "harness_observed": observation.to_json(),
        "harness_capabilities": {"optional_used": optional_used(&observation)},
        "model_resolution": model_resolution,
        "launch": launch,
        "database": {"device": before.device, "inode": before.inode},
        "recovery": {
            "outcome": "recovered",
            "message_id": message_id,
            "finish": "stop",
            "completed_at": completed_at,
            "provider_id": provider_id,
            "model_id": model_id,
            "variant": variant,
            "tokens": tokens,
            "cost": cost,
            "pre_existing_assistant_messages": baseline.len(),
            "database_evidence_before": before,
            "database_evidence_after": after,
        },
        "text": result_text,
    });
    Ok(receipt)
}

fn config_error(
    code: &'static str,
    provider: &str,
    model: &str,
    variant: &str,
    key: &'static str,
) -> OpenCodeError {
    OpenCodeError::Config {
        code,
        provider: provider.to_owned(),
        model: model.to_owned(),
        variant: variant.to_owned(),
        key,
    }
}

/// Check only routes whose variant is user-defined, and every OpenRouter route.
/// The subprocess inherits the same cwd and environment as the eventual run.
fn check_route_config(
    observation: &Observation,
    route: &[(String, String)],
) -> Result<(), OpenCodeError> {
    let Some(model) = route
        .iter()
        .find(|(key, _)| key == "model")
        .map(|(_, value)| value.as_str())
    else {
        return Ok(());
    };
    let Some((provider, model_id)) = model.split_once('/') else {
        return Ok(());
    };
    if provider != "openrouter"
        && !(provider == "opencode-go"
            && models::registry().family_of(model_id) == Some(models::MIMO))
    {
        return Ok(());
    }
    let variant = route
        .iter()
        .find(|(key, _)| key == "variant")
        .map(|(_, value)| value.as_str())
        .unwrap_or("");
    let unreadable = || {
        config_error(
            "opencode_config_unreadable",
            provider,
            model_id,
            variant,
            "opencode debug config",
        )
    };
    if !observation.has(capability::DEBUG_CONFIG) {
        return Err(unreadable());
    }
    let output = process::run(
        &observation.executable,
        &["debug".into(), "config".into()],
        &[],
        Duration::from_secs(20),
        &[],
    )
    .map_err(|_| unreadable())?;
    if output.timed_out || output.return_code != 0 {
        return Err(unreadable());
    }
    let listing = std::str::from_utf8(&output.stdout).map_err(|_| unreadable())?;
    check_effective_config(
        listing,
        provider,
        model_id,
        variant,
        provider == "opencode-go",
    )
}

/// Validate a normalized `opencode debug config` listing without retaining or
/// exposing its other entries, which may contain credentials.
pub fn check_effective_config(
    listing: &str,
    provider: &str,
    model: &str,
    variant: &str,
    variant_required: bool,
) -> Result<(), OpenCodeError> {
    let unreadable = || {
        config_error(
            "opencode_config_unreadable",
            provider,
            model,
            variant,
            "opencode debug config",
        )
    };
    let documents: Value = serde_json::from_str(listing).map_err(|_| unreadable())?;
    let documents = documents.as_array().ok_or_else(unreadable)?;
    let mut settings = Value::Object(Map::new());
    let mut variants = BTreeMap::<String, Value>::new();
    for entry in documents {
        let kind = entry
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(unreadable)?;
        if kind == "directory" {
            continue;
        }
        if kind != "document" {
            return Err(unreadable());
        }
        let info = entry
            .get("info")
            .and_then(Value::as_object)
            .ok_or_else(unreadable)?;
        let Some(providers) = info.get("providers") else {
            continue;
        };
        let providers = providers.as_object().ok_or_else(unreadable)?;
        let Some(provider_entry) = providers.get(provider) else {
            continue;
        };
        let Some(model_entries) = provider_entry.get("models") else {
            continue;
        };
        let models = model_entries.as_object().ok_or_else(unreadable)?;
        let Some(model_entry) = models.get(model) else {
            continue;
        };
        if let Some(layer) = model_entry.get("settings") {
            if !layer.is_object() {
                return Err(unreadable());
            }
            merge_settings(&mut settings, layer);
        }
        if let Some(layer) = model_entry.get("variants") {
            for item in layer.as_array().ok_or_else(unreadable)? {
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(unreadable)?;
                if !item.get("settings").is_some_and(Value::is_object) {
                    return Err(unreadable());
                }
                variants.insert(id.to_owned(), item.clone());
            }
        }
    }
    if (variant_required || !variant.is_empty()) && !variants.contains_key(variant) {
        return Err(config_error(
            "opencode_variant_undefined",
            provider,
            model,
            variant,
            "variants.id",
        ));
    }
    if provider == "openrouter"
        && settings
            .pointer("/provider/data_collection")
            .and_then(Value::as_str)
            != Some("deny")
    {
        return Err(config_error(
            "openrouter_data_collection_not_denied",
            provider,
            model,
            variant,
            "settings.provider.data_collection",
        ));
    }
    Ok(())
}

fn merge_settings(target: &mut Value, layer: &Value) {
    if let (Some(target), Some(layer)) = (target.as_object_mut(), layer.as_object()) {
        for (key, value) in layer {
            merge_settings(target.entry(key).or_insert(Value::Null), value);
        }
    } else {
        *target = layer.clone();
    }
}

/// The `opencode models` listing of the OpenCode CLI behind `binary`, for a
/// read-only status report.  The harness is observed first without recording
/// anything, and a CLI that lacks a required capability is never run; `Err`
/// names why no listing was read.  The background service in OpenCode 2.0.16
/// can transiently return an empty listing with exit 0; one bounded local retry
/// precedes the `opencode_catalog_empty` refusal.
pub fn observed_catalog(manifest: &Value, binary: &Path, state: &Path) -> Result<String, String> {
    let observation = harness::Registry::for_manifest(manifest)
        .and_then(|families| {
            families
                .require(harness::OPENCODE_CLI)?
                .observe(binary, state, Recording::ReadOnly)
        })
        .map_err(|cause| cause.to_string())?;
    let listed = read_catalog(&observation.executable, Duration::from_secs(60))
        .map_err(|cause| cause.to_string())?;
    if listed.timed_out || listed.return_code != 0 {
        return Err(format!("opencode models exited {}", listed.return_code));
    }
    let listing = String::from_utf8(listed.stdout)
        .map_err(|cause| format!("opencode models is not UTF-8: {cause}"))?;
    validate_catalog(&listing, Some(&observation.release))?;
    Ok(listing)
}

/// The route to launch, with a `family` pair replaced by the exact
/// `provider/model` the OpenCode catalog offers, and the resolution evidence.
///
/// An exact `model` pair is launched as given, unless the registry retired it.
/// Error modes: both `family` and `model`, an unknown or non-OpenCode family,
/// an unreadable catalog, or a registry latest the catalog does not list.
/// Models are listed through the background service.  OpenCode 2.0.16 can
/// transiently return an empty listing with exit 0; after one bounded retry,
/// `opencode_catalog_empty` refuses the family route before any Worker spawn.
fn resolve_route(
    request: &RecoveryRequest,
    observation: Option<&Observation>,
) -> Result<(Vec<(String, String)>, Value), OpenCodeError> {
    let registry = models::registry();
    let family = request.route.iter().find(|(name, _)| name == "family");
    if let Some((_, model)) = request.route.iter().find(|(name, _)| name == "model") {
        if family.is_some() {
            return Err(error(
                "pin either a model family or an exact model, not both",
            ));
        }
        // The registry may retire the whole `provider/model` pair or the ID.
        let exact = model.split_once('/').map_or(model.as_str(), |(_, id)| id);
        if let Some(reason) = crate::routing::retired_model_identity(model)
            .or_else(|| crate::routing::retired_model_identity(exact))
        {
            return Err(error(format!("pinned model {model} is retired: {reason}")));
        }
        return Ok((request.route.clone(), Value::Null));
    }
    let Some((_, name)) = family else {
        return Ok((request.route.clone(), Value::Null));
    };
    let spec = registry
        .family(name)
        .filter(|spec| *spec.resolver() == models::Resolver::OpencodeCatalog)
        .ok_or_else(|| error(format!("{name} is not an OpenCode catalog model family")))?;
    let program = observation.map_or(&request.opencode_binary, |seen| &seen.executable);
    let listed = read_catalog(program, request.timeout.min(Duration::from_secs(120)))
        .map_err(|cause| error(format!("model_unresolved: opencode models: {cause}")))?;
    if listed.timed_out || listed.return_code != 0 {
        return Err(error(format!(
            "model_unresolved: opencode models exited {}; stderr_sha256={}",
            listed.return_code,
            sha256(&listed.stderr)
        )));
    }
    let listing = std::str::from_utf8(&listed.stdout).map_err(|cause| {
        error(format!(
            "model_unresolved: opencode models is not UTF-8: {cause}"
        ))
    })?;
    validate_catalog(listing, observation.map(|seen| seen.release.as_str())).map_err(error)?;
    let exact = spec
        .resolve_opencode_catalog(listing)
        .map_err(OpenCodeError::ModelUnresolved)?;
    let pinned = format!("{}/{exact}", spec.provider());
    let route = request
        .route
        .iter()
        .map(|(key, value)| {
            if key == "family" {
                ("model".to_owned(), pinned.clone())
            } else {
                (key.clone(), value.clone())
            }
        })
        .collect();
    Ok((
        route,
        json!({
            "family": name,
            "registry_latest": spec.latest(),
            "resolved_model": pinned,
            "catalog_sha256": sha256(&listed.stdout),
        }),
    ))
}

/// List models through the background service.  OpenCode 2.0.16 can return
/// an empty listing transiently with exit 0; retry that read once before
/// callers reject it with `opencode_catalog_empty`.
fn read_catalog(
    program: &Path,
    timeout: Duration,
) -> Result<process::ProcessOutput, process::ProcessError> {
    let started = Instant::now();
    let first = process::run(program, &models_args(), &[], timeout, &[])?;
    let remaining = timeout.saturating_sub(started.elapsed());
    // Retry only a successful empty local read, within the original time budget.
    // No Worker invocation, nonzero exit, timeout or malformed output is retried.
    if first.return_code == 0
        && !first.timed_out
        && !remaining.is_zero()
        && std::str::from_utf8(&first.stdout).is_ok_and(|text| text.trim().is_empty())
    {
        return process::run(program, &models_args(), &[], remaining, &[]);
    }
    Ok(first)
}

fn models_args() -> Vec<OsString> {
    vec![OsString::from("models")]
}

fn validate_catalog(listing: &str, release: Option<&str>) -> Result<(), String> {
    if listing.lines().map(str::trim).any(|line| {
        !line.chars().any(char::is_whitespace)
            && line
                .split_once('/')
                .is_some_and(|(provider, model)| !provider.is_empty() && !model.is_empty())
    }) {
        return Ok(());
    }
    Err(format!(
        "opencode_catalog_empty: OpenCode {} listed no provider/model entries",
        release.unwrap_or("release unknown")
    ))
}

/// The optional capabilities a launch used.
fn optional_used(observation: &Observation) -> Vec<&str> {
    [
        capability::RUN_STANDALONE,
        capability::RUN_VARIANT,
        capability::RUN_MODEL_VARIANT_SUFFIX,
    ]
    .into_iter()
    .filter(|id| observation.has(id))
    .collect()
}

/// The fallback launch argv, without any harness observation: the variant
/// is its own `--variant` flag.
pub fn build_command(
    binary: &Path,
    session_id: &str,
    prompt: &str,
    route: &[(String, String)],
) -> Result<Vec<OsString>, OpenCodeError> {
    build_observed_command(binary, session_id, prompt, route, None)
}

/// The launch argv for the observed harness: the required options, plus
/// `--standalone` when offered.  A variant is passed as `--variant` when the
/// binary offers it, else as the documented `provider/model#variant` suffix;
/// a variant this binary cannot receive refuses, naming the capability.
pub fn build_observed_command(
    binary: &Path,
    session_id: &str,
    prompt: &str,
    route: &[(String, String)],
    observation: Option<&Observation>,
) -> Result<Vec<OsString>, OpenCodeError> {
    if session_id.trim().is_empty() || session_id.starts_with('-') {
        return Err(error(
            "session id must be non-empty and may not start with a dash",
        ));
    }
    if prompt.trim().is_empty() || prompt.starts_with('-') {
        return Err(error(
            "prompt must be non-empty and may not start with a dash",
        ));
    }
    let mut names = BTreeSet::new();
    let mut command = vec![binary.as_os_str().to_owned(), "run".into()];
    if observation.is_some_and(|seen| seen.has(capability::RUN_STANDALONE)) {
        command.push("--standalone".into());
    }
    command.extend([
        "--session".into(),
        session_id.into(),
        "--format".into(),
        "json".into(),
    ]);
    for (name, value) in route {
        if !names.insert(name.as_str()) {
            return Err(error("duplicate pinned route argument"));
        }
        if !matches!(name.as_str(), "model" | "variant" | "agent") {
            return Err(error(format!("unsupported pinned route argument: {name}")));
        }
        if value.trim().is_empty() || value.starts_with('-') {
            return Err(error(format!("pinned route argument {name} is invalid")));
        }
    }
    let axis = |name: &str| {
        route
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let separate_variant = observation.is_none_or(|seen| seen.has(capability::RUN_VARIANT));
    let model = match (axis("model"), axis("variant")) {
        (Some(model), Some(variant)) if !separate_variant => {
            if !observation.is_some_and(|seen| seen.has(capability::RUN_MODEL_VARIANT_SUFFIX)) {
                return Err(OpenCodeError::Harness(HarnessError::CapabilityMissing {
                    family: harness::OPENCODE_CLI.to_owned(),
                    release: observation
                        .map(|seen| seen.release.clone())
                        .unwrap_or_default(),
                    sha256: observation
                        .map(|seen| seen.sha256.clone())
                        .unwrap_or_default(),
                    missing: vec![format!(
                        "{} or {} (the route pins variant {variant})",
                        capability::RUN_VARIANT,
                        capability::RUN_MODEL_VARIANT_SUFFIX
                    )],
                }));
            }
            if model.contains('#') || variant.contains('#') {
                return Err(error("a pinned model or variant may not contain #"));
            }
            Some(format!("{model}#{variant}"))
        }
        (Some(model), _) => Some(model.to_owned()),
        (None, Some(_)) if !separate_variant => {
            return Err(error("a variant without a model needs --variant"));
        }
        (None, _) => None,
    };
    if let Some(model) = model {
        command.extend(["--model".into(), model.into()]);
    }
    if separate_variant && let Some(variant) = axis("variant") {
        command.extend(["--variant".into(), variant.into()]);
    }
    if let Some(agent) = axis("agent") {
        command.extend(["--agent".into(), agent.into()]);
    }
    command.push(prompt.into());
    Ok(command)
}

fn rejection_receipt(
    classification: &str,
    request: &RecoveryRequest,
    observation: &Observation,
    launch: &Value,
    database: &DatabaseEvidence,
    terminal: Value,
) -> Value {
    json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "rejected",
        "classification": classification,
        "retry_allowed": false,
        "session_id": request.session_id,
        "harness_observed": observation.to_json(),
        "launch": launch,
        "database": {"device": database.device, "inode": database.inode},
        "terminal": terminal,
    })
}

fn write_failure(request: &RecoveryRequest, receipt: &Value) -> Result<(), OpenCodeError> {
    if let Some(path) = &request.failure_receipt {
        write_json_new(path, receipt).map_err(error)?;
    }
    Ok(())
}

fn read_only_connection(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(Duration::ZERO)?;
    Ok(connection)
}

fn map_baseline_error(cause: rusqlite::Error) -> OpenCodeError {
    match &cause {
        rusqlite::Error::SqliteFailure(inner, _)
            if matches!(
                inner.code,
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked
            ) =>
        {
            OpenCodeError::Busy(format!("baseline database is busy or locked: {cause}"))
        }
        _ => error(cause.to_string()),
    }
}

/// Where a session's messages live.  OpenCode 2 keeps them in
/// `session_message` with the text inline; older sessions stay in `message`
/// plus `part`.  The store is chosen once, before the launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SessionStore {
    Legacy,
    V2,
}

fn session_store(connection: &Connection, session_id: &str) -> rusqlite::Result<SessionStore> {
    let has_v2: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'session_v2')",
        [],
        |row| row.get(0),
    )?;
    if has_v2
        && connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM session_v2 WHERE id = ?1)",
            params![session_id],
            |row| row.get::<_, bool>(0),
        )?
    {
        Ok(SessionStore::V2)
    } else {
        Ok(SessionStore::Legacy)
    }
}

fn parse_row(raw: &str) -> rusqlite::Result<Value> {
    serde_json::from_str(raw).map_err(|cause| {
        rusqlite::Error::FromSqlConversionFailure(
            raw.len(),
            rusqlite::types::Type::Text,
            Box::new(cause),
        )
    })
}

/// Assistant messages in order, as legacy-shaped payloads: an OpenCode 2 row
/// gets `providerID`, `modelID` and `variant` from its `model` object.
fn assistant_messages(
    connection: &Connection,
    store: SessionStore,
    session_id: &str,
) -> rusqlite::Result<Vec<(String, Value)>> {
    let query = match store {
        SessionStore::Legacy => {
            "SELECT id, data FROM message WHERE session_id = ?1 ORDER BY time_created, id"
        }
        SessionStore::V2 => {
            "SELECT id, data FROM session_message WHERE session_id = ?1 AND type = 'assistant' ORDER BY seq"
        }
    };
    let mut statement = connection.prepare(query)?;
    let rows = statement.query_map(params![session_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut messages = Vec::new();
    for row in rows {
        let (id, raw) = row?;
        let mut payload = parse_row(&raw)?;
        if store == SessionStore::V2
            && let Some(object) = payload.as_object_mut()
        {
            let model = object.get("model").cloned().unwrap_or(Value::Null);
            object.insert("role".into(), "assistant".into());
            object.insert("providerID".into(), model["providerID"].clone());
            object.insert("modelID".into(), model["id"].clone());
            object.insert("variant".into(), model["variant"].clone());
        }
        if payload["role"] == "assistant" {
            messages.push((id, payload));
        }
    }
    Ok(messages)
}

fn message_text(
    connection: &Connection,
    store: SessionStore,
    session_id: &str,
    message_id: &str,
    payload: &Value,
) -> rusqlite::Result<String> {
    match store {
        SessionStore::Legacy => part_text(connection, session_id, message_id),
        SessionStore::V2 => text_of(payload["content"].as_array().into_iter().flatten()),
    }
}

fn text_of<'a>(parts: impl Iterator<Item = &'a Value>) -> rusqlite::Result<String> {
    let mut result = String::new();
    for part in parts {
        if part["type"] == "text" {
            let text = part["text"].as_str().ok_or_else(|| {
                rusqlite::Error::InvalidColumnType(0, "text".into(), rusqlite::types::Type::Null)
            })?;
            result.push_str(text);
        }
    }
    Ok(result)
}

fn part_text(
    connection: &Connection,
    session_id: &str,
    message_id: &str,
) -> rusqlite::Result<String> {
    let mut statement = connection.prepare(
        "SELECT data FROM part WHERE session_id = ?1 AND message_id = ?2 ORDER BY time_created, rowid",
    )?;
    let parts = statement
        .query_map(params![session_id, message_id], |row| {
            row.get::<_, String>(0)
        })?
        .map(|row| row.and_then(|raw| parse_row(&raw)))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    text_of(parts.iter())
}

fn normalized_tokens(value: Option<&Value>) -> Value {
    let mut result = Map::new();
    if let Some(object) = value.and_then(Value::as_object) {
        for name in ["input", "output"] {
            if let Some(value) = object.get(name).and_then(Value::as_u64) {
                result.insert(name.into(), Value::from(value));
            }
        }
    }
    if result.is_empty() {
        Value::Null
    } else {
        Value::Object(result)
    }
}

fn require_completed_at<'a>(
    payload: &'a Value,
    message_id: &str,
) -> Result<&'a Value, OpenCodeError> {
    let completed = payload
        .get("time")
        .and_then(Value::as_object)
        .and_then(|time| time.get("completed"))
        .filter(|value| !value.is_null() && value.as_str() != Some(""))
        .ok_or_else(|| error(format!("new message {message_id} lacks completion time")))?;
    Ok(completed)
}

fn nonblank_string(
    payload: &Value,
    field: &str,
    message_id: &str,
) -> Result<String, OpenCodeError> {
    payload
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(format!("new message {message_id} lacks {field}")))
}

fn database_evidence(path: &Path) -> Result<DatabaseEvidence, OpenCodeError> {
    let metadata =
        fs::metadata(path).map_err(|cause| error(format!("cannot inspect database: {cause}")))?;
    let sidecar = |suffix: &str| -> Result<Option<String>, OpenCodeError> {
        let path = PathBuf::from(format!("{}{suffix}", path.display()));
        path.is_file()
            .then(|| sha256_file_streaming(&path, MAX_DB_BYTES).map_err(error))
            .transpose()
    };
    Ok(DatabaseEvidence {
        device: metadata.dev(),
        inode: metadata.ino(),
        // Real OpenCode databases pass 1 GiB; hash them without loading them.
        sha256: sha256_file_streaming(path, MAX_DB_BYTES).map_err(error)?,
        sha256_wal: sidecar("-wal")?,
        sha256_journal: sidecar("-journal")?,
        shm_exists: PathBuf::from(format!("{}-shm", path.display())).exists(),
    })
}

fn file_identity(path: &Path) -> Result<(u64, u64), OpenCodeError> {
    let metadata =
        fs::metadata(path).map_err(|cause| error(format!("cannot inspect database: {cause}")))?;
    Ok((metadata.dev(), metadata.ino()))
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, OpenCodeError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!("{label} must not be a symlink")));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} does not exist: {cause}")))?;
    let metadata = fs::metadata(&path).map_err(|cause| error(cause.to_string()))?;
    if !metadata.is_file() || metadata.len() > MAX_DB_BYTES {
        return Err(error(format!("{label} must be a bounded regular file")));
    }
    Ok(path)
}

fn ensure_fresh_receipt(path: &Path) -> Result<(), OpenCodeError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(error(
            "receipt path already exists; use a fresh receipt path",
        )),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(error(format!("cannot inspect receipt path: {cause}"))),
    }
}

fn absolute_candidate(path: &Path) -> Result<PathBuf, OpenCodeError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|cause| error(cause.to_string()))?
            .join(path)
    };
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v2_database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT);
                 CREATE TABLE session_v2 (id TEXT PRIMARY KEY);
                 CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, seq INTEGER, data TEXT);
                 INSERT INTO session_v2 VALUES ('ses-2');
                 INSERT INTO message VALUES ('old', 'ses-1', 1, '{\"role\":\"assistant\"}');",
            )
            .unwrap();
        let rows = [
            (
                "final",
                "assistant",
                5,
                json!({"time":{"completed":9},"finish":"stop",
                "model":{"id":"mimo-v2.6-pro","providerID":"opencode-go","variant":"high"},
                "content":[{"type":"reasoning","text":"think"},{"type":"text","text":"Ro"},{"type":"text","text":"me"}]}),
            ),
            ("user", "user", 1, json!({"text":"Capital?"})),
            (
                "tool",
                "assistant",
                2,
                json!({"time":{"completed":3},"finish":"tool-calls",
                "model":{"id":"mimo-v2.6-pro","providerID":"opencode-go"},"content":[]}),
            ),
        ];
        for (id, kind, seq, data) in rows {
            connection
                .execute(
                    "INSERT INTO session_message VALUES (?1, 'ses-2', ?2, ?3, ?4)",
                    params![id, kind, seq, data.to_string()],
                )
                .unwrap();
        }
        connection
    }

    #[test]
    fn an_opencode_2_session_is_read_from_session_message_in_seq_order() {
        let connection = v2_database();
        let store = session_store(&connection, "ses-2").unwrap();
        assert_eq!(store, SessionStore::V2);
        let messages = assistant_messages(&connection, store, "ses-2").unwrap();
        let ids = messages
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["tool", "final"]);
        let (id, last) = messages.last().unwrap();
        assert_eq!(last["providerID"], "opencode-go");
        assert_eq!(last["modelID"], "mimo-v2.6-pro");
        assert_eq!(last["variant"], "high");
        assert_eq!(messages[0].1["variant"], Value::Null);
        let text = message_text(&connection, store, "ses-2", id, last).unwrap();
        assert_eq!(text, "Rome");
    }

    #[test]
    fn a_session_absent_from_session_v2_keeps_the_legacy_store() {
        let connection = v2_database();
        assert_eq!(
            session_store(&connection, "ses-1").unwrap(),
            SessionStore::Legacy
        );
        let legacy = Connection::open_in_memory().unwrap();
        legacy
            .execute_batch(
                "CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT);",
            )
            .unwrap();
        assert_eq!(
            session_store(&legacy, "ses-2").unwrap(),
            SessionStore::Legacy
        );
        let old = assistant_messages(&connection, SessionStore::Legacy, "ses-1").unwrap();
        assert_eq!(old.len(), 1);
    }

    #[test]
    fn command_requires_unique_allowlisted_route_axes() {
        let binary = Path::new("/bin/opencode");
        let command = build_command(
            binary,
            "session-1",
            "do the work",
            &[
                ("model".into(), "provider/model".into()),
                ("variant".into(), "max".into()),
            ],
        )
        .unwrap();
        assert_eq!(command.last().unwrap(), "do the work");
        assert!(build_command(binary, "-bad", "prompt", &[]).is_err());
        assert!(
            build_command(
                binary,
                "s",
                "prompt",
                &[("model".into(), "a".into()), ("model".into(), "b".into())]
            )
            .is_err()
        );
        assert!(
            build_command(binary, "s", "prompt", &[("temperature".into(), "1".into())]).is_err()
        );
    }

    /// A request whose `opencode models` prints `listing`.
    fn resolving(root: &Path, listing: &str, route: &[(&str, &str)]) -> RecoveryRequest {
        use std::os::unix::fs::PermissionsExt;
        let binary = root.join("opencode");
        let listing_path = root.join("listing.txt");
        std::fs::write(&listing_path, listing).unwrap();
        std::fs::write(
            &binary,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\n[ \"$1\" = models ] && cat '{}'\n",
                root.join("calls.log").display(),
                listing_path.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        RecoveryRequest {
            opencode_binary: binary,
            database: root.join("unused.db"),
            session_id: "session".into(),
            prompt: "prompt".into(),
            receipt: root.join("receipt.json"),
            failure_receipt: None,
            timeout: Duration::from_secs(30),
            harness_state: root.join("state"),
            route: route
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn a_family_resolves_to_the_listed_registry_latest() {
        let root = tempfile::tempdir().unwrap();
        let family = models::registry().family(models::GLM_FLASH).unwrap();
        let pinned = format!("{}/{}", family.provider(), family.latest());
        let listing = format!("opencode/other\n{pinned}\n");
        let request = resolving(
            root.path(),
            &listing,
            &[("family", models::GLM_FLASH), ("variant", "max")],
        );
        let (route, evidence) = resolve_route(&request, None).unwrap();
        assert_eq!(
            route,
            vec![
                ("model".to_owned(), pinned.clone()),
                ("variant".to_owned(), "max".to_owned())
            ]
        );
        assert_eq!(evidence["family"], models::GLM_FLASH);
        assert_eq!(evidence["registry_latest"], family.latest());
        assert_eq!(evidence["resolved_model"], pinned);
        assert_eq!(evidence["catalog_sha256"], sha256(listing.as_bytes()));
    }

    #[test]
    fn empty_catalog_is_retried_once_before_family_resolution() {
        let root = tempfile::tempdir().unwrap();
        let family = models::registry().family(models::GLM_FLASH).unwrap();
        let pinned = format!("{}/{}", family.provider(), family.latest());
        let request = resolving(root.path(), &pinned, &[("family", models::GLM_FLASH)]);
        let script = fs::read_to_string(&request.opencode_binary).unwrap();
        fs::write(
            &request.opencode_binary,
            script.replace(
                "[ \"$1\" = models ]",
                &format!(
                    "[ $(wc -l < '{}') -gt 1 ] || exit 0\n[ \"$1\" = models ]",
                    root.path().join("calls.log").display()
                ),
            ),
        )
        .unwrap();
        let (route, _) = resolve_route(&request, None).expect("second local catalog read recovers");
        assert_eq!(route, vec![("model".to_owned(), pinned)]);
        assert_eq!(
            fs::read_to_string(root.path().join("calls.log"))
                .unwrap()
                .lines()
                .count(),
            2
        );
    }

    #[test]
    fn empty_catalog_retry_is_bounded_and_nonzero_is_not_retried() {
        for (listing, exit, expected_calls) in [("", 0, 2), ("", 1, 1)] {
            let root = tempfile::tempdir().unwrap();
            let request = resolving(root.path(), listing, &[("family", models::GLM_FLASH)]);
            if exit != 0 {
                let script = fs::read_to_string(&request.opencode_binary).unwrap();
                fs::write(&request.opencode_binary, format!("{script}exit {exit}\n")).unwrap();
            }
            assert!(resolve_route(&request, None).is_err());
            assert_eq!(
                fs::read_to_string(root.path().join("calls.log"))
                    .unwrap()
                    .lines()
                    .count(),
                expected_calls
            );
        }
    }

    #[test]
    fn an_unlisted_latest_is_refused_naming_the_listed_candidates() {
        let root = tempfile::tempdir().unwrap();
        let family = models::registry().family(models::DEEPSEEK_FLASH).unwrap();
        let newer = format!("{}/deepseek-v99-flash", family.provider());
        let request = resolving(
            root.path(),
            &format!("{newer}\nopencode/other\n"),
            &[("family", models::DEEPSEEK_FLASH)],
        );
        match resolve_route(&request, None) {
            Err(OpenCodeError::ModelUnresolved(models::ModelError::Unresolved {
                family: name,
                candidates,
                ..
            })) => {
                assert_eq!(name, models::DEEPSEEK_FLASH);
                assert_eq!(candidates, vec![newer]);
            }
            other => panic!("an unlisted latest was not refused: {other:?}"),
        }
        let refusal = resolve_route(&request, None).unwrap_err();
        assert_eq!(refusal.exit_code(), 1);
        assert!(
            refusal.to_string().contains("model_unresolved"),
            "{refusal}"
        );
    }

    #[test]
    fn an_exact_pin_stays_exact_unless_retired_and_never_combines_with_a_family() {
        let root = tempfile::tempdir().unwrap();
        let exact = resolving(root.path(), "", &[("model", "opencode-go/glm-9.9-flash")]);
        let (route, evidence) = resolve_route(&exact, None).unwrap();
        assert_eq!(route, exact.route);
        assert_eq!(evidence, Value::Null);
        // No catalog is read for an exact pin.
        assert!(!root.path().join("calls.log").exists());
        for refused in [
            vec![("model", "opencode-go/deepseek-v4-flash")],
            vec![("model", "stealth/ox-alpha")],
            vec![("model", "openrouter/ox-alpha-2")],
            vec![("model", "x/y"), ("family", models::GLM_FLASH)],
            vec![("family", models::LUNA)],
            vec![("family", "sonnet")],
        ] {
            let request = resolving(root.path(), "", &refused);
            assert!(resolve_route(&request, None).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn token_normalization_discards_unknown_and_negative_values() {
        assert_eq!(
            normalized_tokens(Some(&json!({"input": 3, "output": -1, "cache": 9}))),
            json!({"input": 3})
        );
        assert_eq!(
            normalized_tokens(Some(&json!({"input": true}))),
            Value::Null
        );
    }

    #[test]
    fn recorded_opencode_2_0_18_variants_are_read_in_seq_order() {
        const RECORDED: &str = include_str!(
            "../../tests/fixtures/transcripts/opencode-cli/2.0.18/session-messages.jsonl"
        );

        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT PRIMARY KEY);
                 CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, seq INTEGER, data TEXT);
                 INSERT INTO session_v2 VALUES ('ses-recorded');",
            )
            .unwrap();
        let recorded_rows = RECORDED.lines().collect::<Vec<_>>();
        assert_eq!(recorded_rows.len(), 2);
        for (id, seq, data) in [
            ("message-a", 2, recorded_rows[1]),
            ("message-b", 1, recorded_rows[0]),
        ] {
            connection
                .execute(
                    "INSERT INTO session_message VALUES (?1, 'ses-recorded', 'assistant', ?2, ?3)",
                    params![id, seq, data],
                )
                .unwrap();
        }

        let store = session_store(&connection, "ses-recorded").unwrap();
        assert_eq!(store, SessionStore::V2);
        let messages = assistant_messages(&connection, store, "ses-recorded").unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            ["message-b", "message-a"]
        );

        let expected = [
            ("message-b", "default", 1_790_448_612_564_u64),
            ("message-a", "max", 1_790_448_621_213_u64),
        ];
        for ((id, payload), (expected_id, expected_variant, expected_completed)) in
            messages.iter().zip(expected)
        {
            assert_eq!(id.as_str(), expected_id);
            assert_eq!(payload["providerID"], "opencode-go");
            assert_eq!(payload["modelID"], "space-bunny-free");
            assert_eq!(payload["variant"], expected_variant);
            assert_eq!(payload["finish"], "stop");
            assert_eq!(payload["cost"], json!(0));
            assert_eq!(
                normalized_tokens(payload.get("tokens")),
                json!({"input": 23215, "output": 2})
            );
            assert_eq!(
                require_completed_at(payload, id).unwrap(),
                &json!(expected_completed)
            );
            assert_eq!(
                message_text(&connection, store, "ses-recorded", id, payload).unwrap(),
                "OK"
            );
        }
    }

    #[test]
    fn terminal_looking_recorded_message_without_completion_time_is_refused() {
        const RECORDED: &str = include_str!(
            "../../tests/fixtures/transcripts/opencode-cli/2.0.18/session-messages.jsonl"
        );

        let mut copied_recorded_row: Value =
            serde_json::from_str(RECORDED.lines().nth(1).unwrap()).unwrap();
        assert_eq!(
            copied_recorded_row
                .get_mut("time")
                .and_then(Value::as_object_mut)
                .unwrap()
                .remove("completed"),
            Some(json!(1_790_448_621_213_u64))
        );

        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT PRIMARY KEY);
                 CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, seq INTEGER, data TEXT);
                 INSERT INTO session_v2 VALUES ('ses-without-completion');",
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO session_message VALUES (?1, 'ses-without-completion', 'assistant', 1, ?2)",
                params!["message-without-completion", copied_recorded_row.to_string()],
            )
            .unwrap();

        let store = session_store(&connection, "ses-without-completion").unwrap();
        assert_eq!(store, SessionStore::V2);
        let messages = assistant_messages(&connection, store, "ses-without-completion").unwrap();
        assert_eq!(messages.len(), 1);
        let (id, payload) = &messages[0];
        assert_eq!(id, "message-without-completion");
        assert_eq!(
            message_text(&connection, store, "ses-without-completion", id, payload).unwrap(),
            "OK"
        );
        assert_eq!(payload["finish"], "stop");
        assert!(payload["time"].get("completed").is_none());
        assert!(require_completed_at(payload, id).is_err());
    }
}

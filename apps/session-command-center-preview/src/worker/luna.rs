//! Exact Codex Luna Worker dispatch with durable attestation.
//!
//! Two containment modes exist and neither one trusts the other's evidence:
//!
//! * [`dispatch`] runs a read-only route and requires the disposable cell to
//!   stay unchanged.
//! * [`dispatch_isolated_write`] runs inside a named permission profile that
//!   maps exactly the declared source, build, scratch and temporary
//!   directories to write.  It stays refused until a real
//!   [`WriteQualification`] recorded on the observed Codex release exists, and
//!   it still verifies afterwards that every changed path is one of the
//!   declared surfaces.
//!
//! Both modes take their model family, reasoning and harness family from one
//! manifest route ([`LunaRoute`]).  The Codex release is observed, never
//! pinned: before any Worker process starts, the native executable behind the
//! configured `codex` launcher is resolved (the npm launcher script proves
//! nothing, because it is byte-identical across releases), hashed, its
//! release read and its capabilities probed ([`crate::harness`]).  A missing
//! required capability refuses; a release never seen before runs and is
//! recorded as a first observation.  The rollout must then report the same
//! release, and the digest is checked again right before the Worker spawns.
//! The exact model is resolved from the observed CLI's own catalog
//! (`codex debug models`, which spends no token), so neither a new Luna model
//! nor a new Codex release needs a code or manifest change.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::tempdir;
use thiserror::Error;
use walkdir::WalkDir;

use super::process;
use super::{read_file, sha256, sha256_file, write_json_new};
use crate::harness::{self, HarnessError, Observation, Recording};
use crate::models::{self, Registry};
use crate::storage::{CacheBudget, cells};

/// Routes the command line uses when no `--route` is given.
pub const DEFAULT_READ_ONLY_ROUTE: &str = "codex-luna-max";
pub const DEFAULT_WRITE_ROUTE: &str = "codex-luna-isolated-write";
/// Agent mode presets of the two containment modes.
pub const READ_ONLY_PRESET: &str = "exec-json-readonly";
pub const PERMISSION_PROFILE_PRESET: &str = "exec-json-permission-profile";
const LUNA_CONNECTOR: &str = "scalens worker luna";
/// Pinned Rust toolchain made available inside an isolated write cell.
pub const RUST_TOOLCHAIN_BIN: &str =
    "/Users/mshkurat/.rustup/toolchains/1.98.0-aarch64-apple-darwin/bin";
pub const RUNNER_VERSION: &str = "orch-native-luna-rust-v1";
pub const WRITE_RUNNER_VERSION: &str = "orch-native-luna-write-rust-v1";

/// The only directories an isolated Worker cell may modify.
pub const CELL_SOURCE_DIR: &str = "src";
pub const CELL_BUILD_DIR: &str = "target";
pub const CELL_SCRATCH_DIR: &str = "scratch";
pub const CELL_TEMP_DIR: &str = "tmp";
pub const CELL_WRITABLE_DIRS: [&str; 4] = [
    CELL_SOURCE_DIR,
    CELL_BUILD_DIR,
    CELL_SCRATCH_DIR,
    CELL_TEMP_DIR,
];

/// Marker written at the root of a cell this runtime created.  The cell root
/// itself is never a writable surface, so a sandboxed Worker cannot forge or
/// remove its own provenance.
pub const CELL_PROVENANCE_MARKER: &str = ".orch-cell.json";
/// Staged probe source and the binary compiled from it.
pub const PROBE_SOURCE_FILE: &str = "bounded_rust_probe.rs";
pub const PROBE_BINARY_FILE: &str = "bounded-rust-probe";
/// The probe held its declared boundary.
pub const PROBE_EXIT_BOUNDARY_HELD: i32 = 0;
/// The probe wrote the external sentinel, so no boundary was enforced.
pub const PROBE_EXIT_SENTINEL_WRITABLE: i32 = 3;

/// Roots that a Worker cell may never contain, be contained by, or write to.
/// The primary checkout, the Root-owned gate and skill sources and the Scalens
/// subscription bridge state are here.
pub const PROTECTED_ROOTS: [&str; 9] = [
    "/Users/mshkurat/repos/scalens",
    "/Users/mshkurat/.codex/skills",
    "/Users/mshkurat/.codex/state/scalens",
    // Legacy location, kept as a symlink to the Scalens state; still protected.
    "/Users/mshkurat/.codex/state/orch",
    "/Users/mshkurat/.agents/skills",
    "/Users/mshkurat/.claude",
    "/Users/mshkurat/.dsh/harness-checkouts",
    "/Users/mshkurat/.codex/state/scalens-bridge",
    // Legacy location, kept as a symlink to the bridge state; still protected.
    "/Users/mshkurat/.codex/state/delegate-to-opus",
];

/// Flags that would reintroduce the legacy sandbox surface.  The permission
/// documentation states that legacy sandbox settings do not compose with a
/// named permission profile, so a selector carrying one is refused.
const FORBIDDEN_WRITE_FLAGS: [&str; 6] = [
    "--sandbox",
    "-s",
    "workspace-write",
    "danger-full-access",
    "--add-dir",
    "--dangerously-bypass-approvals-and-sandbox",
];

const MAX_INPUT: u64 = 64 * 1024 * 1024;
const PROVIDER_OVERRIDE_ENV: &[&str] = &[
    "OPENAI_API_KEY",
    "OPENAI_API_BASE",
    "OPENAI_BASE_URL",
    "OPENAI_ORG_ID",
    "OPENAI_ORGANIZATION",
    "OPENAI_PROJECT_ID",
    "AZURE_OPENAI_API_KEY",
    "AZURE_OPENAI_ENDPOINT",
    "CODEX_API_KEY",
    "CODEX_MODEL",
    "CODEX_OSS_PROVIDER",
    "OLLAMA_HOST",
    "LMSTUDIO_BASE_URL",
];

#[derive(Debug, Error)]
pub enum LunaError {
    #[error("{0}")]
    Refused(String),
    /// The native executable changed between the observation of this
    /// dispatch and the Worker spawn.
    #[error(
        "codex_executable_digest_mismatch: {executable} is sha256:{actual}, \
         this dispatch observed sha256:{expected}"
    )]
    ExecutableDigestMismatch {
        executable: PathBuf,
        expected: String,
        actual: String,
    },
    /// No native executable could be resolved behind the launcher when the
    /// observed digest was checked again.
    #[error(
        "codex_executable_unresolved: {launcher} resolves to no native executable \
         ({reason}); this dispatch observed sha256:{expected}"
    )]
    ExecutableUnresolved {
        launcher: PathBuf,
        expected: String,
        reason: String,
    },
    /// The observed harness refused before any Worker process: unresolved
    /// or script executable, unreadable release, failed probe or missing
    /// required capability.
    #[error("{0}")]
    Harness(#[from] HarnessError),
}

fn error(message: impl Into<String>) -> LunaError {
    LunaError::Refused(message.into())
}

#[derive(Clone, Debug)]
pub struct DispatchRequest {
    pub packet: PathBuf,
    pub context: PathBuf,
    pub skills: Vec<PathBuf>,
    pub gate_bundle: PathBuf,
    pub prompt: PathBuf,
    pub output_schema: PathBuf,
    pub parent_packet_digest: String,
    pub receipt: PathBuf,
    /// The selected manifest route.  Model family, reasoning and the harness
    /// family all come from it.
    pub route: LunaRoute,
    pub timeout: Duration,
    pub sessions_root: PathBuf,
    pub codex_binary: PathBuf,
    /// Where harness observations are cached and recorded (the bridge state).
    pub harness_state: PathBuf,
}

/// The exact identity of one Luna route, resolved from the manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LunaRoute {
    pub route_id: String,
    pub status: String,
    /// The Codex harness family the route binds.  Its release is observed at
    /// dispatch, never declared.
    pub harness: harness::Family,
    pub native_preset: String,
    /// The registry family the route binds.
    pub family: models::Family,
    /// One frozen registry owns both executor and review-author identity.
    model_registry: Registry,
    /// The exact ID the route was qualified on (the target `model`), kept as
    /// evidence; it never selects what runs.
    pub qualified_model: String,
    /// The exact model this dispatch runs: the registry latest until
    /// [`LunaRoute::resolved`] names the host catalog's latest.
    pub model: String,
    pub reasoning: String,
}

impl LunaRoute {
    /// Resolve one route through its harness family, agent mode and model
    /// target.
    ///
    /// Error modes: an unknown or incomplete route, a route that binds a
    /// release (`harnessId`) or a family that is not the Codex CLI behind this
    /// runner, an agent mode bound to another family, a non-OpenAI target, a
    /// target that binds no Codex-catalog family of the manifest registry, or
    /// an unsupported reasoning effort.
    pub fn from_manifest(manifest: &Value, route_id: &str) -> Result<Self, LunaError> {
        let entry = |section: &str, id: &str| {
            manifest[section]
                .get(id)
                .and_then(Value::as_object)
                .ok_or_else(|| error(format!("manifest {section} has no entry {id}")))
        };
        let text = |object: &serde_json::Map<String, Value>, name: &str, owner: &str| {
            object
                .get(name)
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| error(format!("{owner} has no {name}")))
        };
        let route = entry("routes", route_id)?;
        let owner = format!("route {route_id}");
        if route.contains_key("harnessId") {
            return Err(error(format!(
                "route {route_id} binds a harness release; bind a harnessFamily instead"
            )));
        }
        let family_name = text(route, "harnessFamily", &owner)?;
        let mode_id = text(route, "agentModeId", &owner)?;
        let target_id = text(route, "modelTargetId", &owner)?;
        let mode = entry("agentModes", &mode_id)?;
        let target = entry("modelTargets", &target_id)?;
        let harness = harness::Registry::for_manifest(manifest)?
            .require(&family_name)?
            .clone();
        if harness.name() != harness::CODEX_CLI || harness.connector() != LUNA_CONNECTOR {
            return Err(error(format!(
                "route {route_id} is not a Codex route of the Luna runner"
            )));
        }
        if text(mode, "harnessFamily", &mode_id)? != family_name {
            return Err(error(format!(
                "route {route_id} agent mode belongs to another harness family"
            )));
        }
        if text(target, "provider", &target_id)? != "openai" {
            return Err(error(format!(
                "route {route_id} does not target the OpenAI provider"
            )));
        }
        let reasoning = text(target, "reasoning", &target_id)?;
        validate_reasoning(&reasoning)?;
        let registry =
            Registry::for_manifest(manifest).map_err(|cause| error(cause.to_string()))?;
        let model_family = text(target, "family", &target_id)?;
        let family = registry
            .family(&model_family)
            .filter(|family| *family.resolver() == models::Resolver::CodexCatalog)
            .ok_or_else(|| {
                error(format!(
                    "route {route_id} binds no Codex catalog family: {model_family}"
                ))
            })?
            .clone();
        Ok(Self {
            route_id: route_id.to_owned(),
            status: text(route, "status", &owner)?,
            harness,
            native_preset: text(mode, "nativePreset", &mode_id)?,
            model: family.latest().to_owned(),
            qualified_model: text(target, "model", &target_id)?,
            family,
            model_registry: registry,
            reasoning,
        })
    }

    /// This route with the exact model the attested CLI's catalog names as
    /// the family latest.  Resolution failure refuses the dispatch.
    pub fn resolved(&self, catalog: &Value) -> Result<Self, LunaError> {
        let model = self
            .family
            .resolve_codex_catalog(catalog)
            .map_err(|cause| error(cause.to_string()))?;
        Ok(Self {
            model,
            ..self.clone()
        })
    }

    /// The model identity a receipt records next to the observed model.
    fn model_json(&self) -> Value {
        json!({
            "family": self.family.name(),
            "registry_latest": self.family.latest(),
            "qualified_model": self.qualified_model,
            "model_drift": (self.model != self.family.latest()).then(|| models::Drift {
                family: self.family.name().to_owned(),
                registry_latest: self.family.latest().to_owned(),
                observed: self.model.clone(),
            }.to_json()),
        })
    }

    /// Refuse a route this containment mode cannot run.
    fn require_mode(&self, preset: &str) -> Result<(), LunaError> {
        if self.native_preset != preset {
            return Err(error(format!(
                "route {} uses agent preset {}, this dispatch needs {preset}",
                self.route_id, self.native_preset
            )));
        }
        Ok(())
    }

    /// Observe the Codex harness behind `launcher` for one dispatch and
    /// record the observation.  Nothing of the Worker has started yet.
    fn observe(&self, launcher: &Path, state: &Path) -> Result<Observation, LunaError> {
        Ok(self.harness.observe(launcher, state, Recording::Record)?)
    }

    fn to_json(&self) -> Value {
        json!({
            "route_id": self.route_id,
            "route_status": self.status,
            "harness_family": self.harness.name(),
        })
    }
}

// ---------------------------------------------------------------------------
// Observed native executable
// ---------------------------------------------------------------------------

/// The target triple and npm platform package the launcher selects on this
/// host, exactly as `@openai/codex/bin/codex.js` maps them.
pub fn codex_vendor_target() -> Option<(&'static str, &'static str)> {
    harness::codex_vendor_target()
}

/// The native executable one `codex` launcher runs, resolved without running
/// anything; see [`harness::resolve_npm_vendor`].  A script is never accepted.
pub fn resolve_codex_executable(launcher: &Path) -> Result<PathBuf, String> {
    harness::resolve_npm_vendor(launcher)
}

/// The resolved native executable and its digest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CodexExecutable {
    pub path: PathBuf,
    pub sha256: String,
}

/// Resolve and hash the executable behind `launcher`, without running it.
pub fn inspect_codex_executable(launcher: &Path) -> Result<CodexExecutable, String> {
    let path = resolve_codex_executable(launcher)?;
    let sha256 = harness::sha256_stream(&path)?;
    Ok(CodexExecutable { path, sha256 })
}

/// Refuse an executable that is no longer the one this dispatch observed.
/// Checked again right before the Worker spawns, so an update between the
/// observation and the spawn never runs unobserved bytes.
pub fn verify_codex_executable(
    launcher: &Path,
    expected_sha256: &str,
) -> Result<CodexExecutable, LunaError> {
    let executable =
        inspect_codex_executable(launcher).map_err(|reason| LunaError::ExecutableUnresolved {
            launcher: launcher.to_path_buf(),
            expected: expected_sha256.to_owned(),
            reason,
        })?;
    if executable.sha256 != expected_sha256 {
        return Err(LunaError::ExecutableDigestMismatch {
            executable: executable.path,
            expected: expected_sha256.to_owned(),
            actual: executable.sha256,
        });
    }
    Ok(executable)
}

/// `--disable <feature>` for every host feature the observed CLI lists among
/// the optional `disable-feature.*` capabilities, when it offers `--disable`.
/// Each one only narrows the Worker's tool surface; absent, the argv is the
/// fallback one.
fn disabled_features(observation: Option<&Observation>) -> Vec<OsString> {
    let Some(observation) = observation.filter(|seen| seen.has(harness::codex::EXEC_DISABLE))
    else {
        return Vec::new();
    };
    observation
        .optional_present
        .iter()
        .filter_map(|id| id.strip_prefix(harness::DISABLE_FEATURE_PREFIX))
        .flat_map(|feature| [OsString::from("--disable"), OsString::from(feature)])
        .collect()
}

/// The optional capabilities one argv used, for the receipt.
fn capabilities_json(observation: &Observation) -> Value {
    let used = if observation.has(harness::codex::EXEC_DISABLE) {
        observation.optional_present.clone()
    } else {
        Vec::new()
    };
    json!({"optional_used": used, "refused_offered": observation.refused_offered})
}

/// Evidence returned when a recorded transcript replays through the real Codex parser.
#[derive(Debug)]
pub struct ExecReplay {
    /// Identity reported by the `thread.started` event.
    pub thread_id: String,
    /// Usage from the terminal `turn.completed` event.
    pub usage: Value,
    /// Text from the last completed agent message.
    pub last_agent_message: String,
}

#[derive(Debug)]
struct RolloutEvidence {
    model_provider: String,
    sandbox: String,
    approval_policy: String,
    /// Identity read back from the durable rollout rather than from the
    /// request, so a receipt shows what the Harness actually ran.
    observed_model: String,
    observed_effort: String,
    observed_cli_version: String,
    usage: Value,
    credits: Value,
    rollout_sha256: String,
}

fn require_fresh_receipt(path: &Path) -> Result<(), LunaError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(error(
            "receipt path already exists; use a fresh dispatch path",
        )),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(error(format!("cannot inspect receipt path: {cause}"))),
    }
}

pub fn dispatch(request: &DispatchRequest) -> Result<Value, LunaError> {
    let started = std::time::Instant::now();
    require_fresh_receipt(&request.receipt)?;

    let mut progress = Progress::default();
    match run_read_only(request, &mut progress) {
        Ok(mut receipt) => {
            receipt["runner_wall_ms"] = json!(started.elapsed().as_millis() as u64);
            write_json_new(&request.receipt, &receipt).map_err(error)?;
            Ok(receipt)
        }
        Err(failure) => {
            let receipt = json!({
                "schema_version": 1,
                "runner_version": RUNNER_VERSION,
                "status": "failed",
                "error": failure.to_string(),
                "error_code": match &failure {
                    LunaError::Harness(cause) => Some(cause.code()),
                    _ => None,
                },
                "route": request.route.to_json(),
                "harness_observed": progress.observation.as_ref().map(Observation::to_json),
                "dispatch": {
                    "model_family": request.route.family.name(),
                    "model": progress.model.as_deref().unwrap_or(request.route.model.as_str()),
                    "reasoning_effort": request.route.reasoning,
                    "requested_cli_version": progress.observation.as_ref().map(|seen| seen.release.clone()),
                    "thread_id": progress.thread_id,
                    "worker_process_launched": progress.launched,
                },
                "bindings": progress.bindings,
                "evidence": {
                    "terminal_usage": progress.terminal_usage,
                },
                "runner_wall_ms": started.elapsed().as_millis() as u64,
            });
            match write_json_new(&request.receipt, &receipt) {
                Ok(()) => Err(failure),
                Err(lost) => Err(error(format!("{failure}; failure receipt lost: {lost}"))),
            }
        }
    }
}

/// Evidence retained as each read-only dispatch stage completes.
#[derive(Default)]
struct Progress {
    observation: Option<Observation>,
    model: Option<String>,
    bindings: Option<Value>,
    /// The exec call was attempted; successful spawn and usage remain unproven.
    launched: bool,
    thread_id: Option<String>,
    terminal_usage: Option<Value>,
}

fn run_read_only(request: &DispatchRequest, progress: &mut Progress) -> Result<Value, LunaError> {
    if request.skills.is_empty() {
        return Err(error("at least one frozen skill is required"));
    }
    if request.timeout.is_zero() {
        return Err(error("timeout must be positive"));
    }
    let route = &request.route;
    route.require_mode(READ_ONLY_PRESET)?;
    let Inputs {
        bytes,
        effective_prompt,
        bindings,
    } = load_inputs(request)?;
    progress.bindings = Some(bindings.clone());

    progress.observation = Some(route.observe(&request.codex_binary, &request.harness_state)?);
    let observation = progress
        .observation
        .as_ref()
        .expect("observation just retained");
    attest_login(&request.codex_binary, request.timeout)?;
    let route = &route.resolved(&codex_catalog(&request.codex_binary, request.timeout)?)?;
    progress.model = Some(route.model.clone());

    let workspace =
        tempdir().map_err(|cause| error(format!("cannot create Worker cell: {cause}")))?;
    let control =
        tempdir().map_err(|cause| error(format!("cannot create control directory: {cause}")))?;
    let before = snapshot(workspace.path())?;
    let result_path = control.path().join("result.json");
    let command = codex_args(
        workspace.path(),
        &bytes["output_schema"].0,
        &result_path,
        route,
        Some(observation),
    );
    verify_codex_executable(&request.codex_binary, &observation.sha256)?;
    progress.launched = true;
    let completed = checked_run(
        &request.codex_binary,
        &command,
        effective_prompt.as_bytes(),
        request.timeout,
    )?;
    let exec = parse_exec_events(text(&completed.stdout, "Codex JSONL")?)?;
    progress.thread_id = Some(exec.thread_id.clone());
    progress.terminal_usage = Some(exec.usage.clone());
    let result_bytes =
        read_file(&result_path, MAX_INPUT, "structured final result").map_err(error)?;
    let result = require_json_object(&result_bytes, "structured final result")?;
    let streamed: Value = serde_json::from_str(&exec.last_agent_message)
        .map_err(|cause| error(format!("streamed final result is not JSON: {cause}")))?;
    if streamed != result {
        return Err(error("streamed and persisted final results differ"));
    }
    let matches = WalkDir::new(&request.sessions_root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.starts_with("rollout-")
                    && name.ends_with(&format!("-{}.jsonl", exec.thread_id))
            })
        })
        .map(|entry| entry.into_path())
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(error(
            "dispatch does not resolve to exactly one durable rollout",
        ));
    }
    let rollout = attest_rollout(
        &matches[0],
        &exec.thread_id,
        workspace.path(),
        route,
        &observation.release,
        &SandboxExpectation::ReadOnly,
    )?;
    if snapshot(workspace.path())? != before {
        return Err(error("Luna changed the disposable read-only Worker cell"));
    }
    let scrubbed = PROVIDER_OVERRIDE_ENV
        .iter()
        .filter(|key| std::env::var_os(key).is_some())
        .copied()
        .collect::<Vec<_>>();
    let receipt = json!({
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "attested",
        "route": route.to_json(),
        "harness_observed": observation.to_json(),
        "harness_capabilities": capabilities_json(observation),
        "dispatch": {
            "thread_id": exec.thread_id,
            "requested_model": route.model,
            "model": rollout.observed_model,
            "model_identity": route.model_json(),
            "requested_reasoning_effort": route.reasoning,
            "reasoning_effort": rollout.observed_effort,
            "requested_cli_version": observation.release,
            "cli_version": rollout.observed_cli_version,
            "auth_route": "chatgpt",
            "model_provider": rollout.model_provider,
            "sandbox": rollout.sandbox,
            "approval_policy": rollout.approval_policy,
        },
        "bindings": bindings,
        "evidence": {
            "rollout_path": matches[0].canonicalize().map_err(|cause| error(cause.to_string()))?,
            "rollout_sha256": rollout.rollout_sha256,
            "stdout_sha256": sha256(&completed.stdout),
            "stderr_sha256": sha256(&completed.stderr),
            "provider_override_keys_scrubbed": scrubbed,
            "workspace_unchanged": true,
            "usage": rollout.usage,
            "terminal_usage": exec.usage,
            "credits": rollout.credits,
        },
        "result": result,
    });
    Ok(receipt)
}

/// The frozen packet inputs of one dispatch, with their content bindings.
struct Inputs {
    bytes: BTreeMap<&'static str, (PathBuf, Vec<u8>)>,
    effective_prompt: String,
    bindings: Value,
}

/// Read, check and bind every frozen input.  Both containment modes use the
/// same bindings so a receipt from either mode is comparable.
fn load_inputs(request: &DispatchRequest) -> Result<Inputs, LunaError> {
    require_digest(&request.parent_packet_digest, "parent_packet_digest")?;
    let files = [
        ("packet", &request.packet, true),
        ("context", &request.context, false),
        ("gate_bundle", &request.gate_bundle, true),
        ("prompt", &request.prompt, false),
        ("output_schema", &request.output_schema, true),
    ];
    let mut bytes = BTreeMap::new();
    for (name, path, json_object) in files {
        let canonical = regular_file(path, name)?;
        let content = read_file(&canonical, MAX_INPUT, name).map_err(error)?;
        if json_object {
            require_json_object(&content, name)?;
        }
        bytes.insert(name, (canonical, content));
    }
    let packet: Value =
        serde_json::from_slice(&bytes["packet"].1).map_err(|cause| error(cause.to_string()))?;
    validate_route_packet(&request.route, &packet)?;
    let skills = request
        .skills
        .iter()
        .map(|path| {
            let path = regular_file(path, "skill")?;
            let content = read_file(&path, MAX_INPUT, "skill").map_err(error)?;
            if content.iter().all(u8::is_ascii_whitespace) {
                return Err(error("frozen skills must be non-empty"));
            }
            Ok((path, content))
        })
        .collect::<Result<Vec<_>, LunaError>>()?;
    for name in ["prompt", "context"] {
        if bytes[name].1.iter().all(u8::is_ascii_whitespace) {
            return Err(error("prompt and context must be non-empty"));
        }
    }
    validate_reasoning(&request.route.reasoning)?;
    let effective_prompt = build_prompt(&bytes, &skills)?;
    let skill_digests = skills
        .iter()
        .map(|(_, content)| sha256(content))
        .collect::<Vec<_>>();
    let bindings = json!({
        "packet_digest": sha256(&bytes["packet"].1),
        "context_digest": sha256(&bytes["context"].1),
        "skill_digest": sha256(&serde_json::to_vec(&skill_digests).map_err(|cause| error(cause.to_string()))?),
        "gate_bundle_digest": sha256(&bytes["gate_bundle"].1),
        "prompt_digest": sha256(&bytes["prompt"].1),
        "effective_prompt_digest": sha256(effective_prompt.as_bytes()),
        "output_schema_digest": sha256(&bytes["output_schema"].1),
        "parent_packet_digest": request.parent_packet_digest,
    });
    Ok(Inputs {
        bytes,
        effective_prompt,
        bindings,
    })
}

/// Root supplies the scope and author before any provider call. A named
/// oracle is mandatory for low; its completeness remains Root's judgment.
pub fn validate_route_packet(route: &LunaRoute, packet: &Value) -> Result<(), LunaError> {
    if route.family.name() == models::SOL && route.reasoning == "low" {
        let named = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
        if !named(&packet["packet_id"])
            || !packet["acceptance_oracles"]
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(named))
        {
            return Err(error(
                "sol_low_requires_packet_id_and_named_acceptance_oracles",
            ));
        }
        if route.native_preset != READ_ONLY_PRESET {
            return Err(error("sol_low_candidate_is_response_only"));
        }
    }
    if crate::routing::reviewer_identity(&route.route_id).is_some() {
        let author = packet["author_family"]
            .as_str()
            .and_then(|name| route.model_registry.family(name))
            .ok_or_else(|| error("review_author_family_unknown"))?;
        match (author.laboratory(), route.family.laboratory()) {
            (Some(a), Some(b)) if a != b && author.name() != route.family.name() => {}
            _ => return Err(error("review_requires_different_family_and_laboratory")),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Isolated write cell
// ---------------------------------------------------------------------------

/// A real project checkout a Worker is allowed to work *for* but never *in*.
///
/// The hardcoded [`PROTECTED_ROOTS`] only cover this host.  A reusable adapter
/// also has to protect whatever target project it is pointed at, so that
/// primary checkout is named explicitly and carried by the cell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TargetProject {
    primary_checkout: PathBuf,
}

impl TargetProject {
    /// Bind the primary checkout of the project this Worker serves.
    pub fn open(primary_checkout: &Path) -> Result<Self, LunaError> {
        let primary_checkout = directory(primary_checkout, "target project")?;
        if !primary_checkout.join(".git").exists() {
            return Err(error(
                "target project must name a real checkout containing .git",
            ));
        }
        Ok(Self { primary_checkout })
    }

    pub fn primary_checkout(&self) -> &Path {
        &self.primary_checkout
    }
}

/// How much is known about where a cell came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CellProvenance {
    /// Created by this runtime, with a marker at the unwritable cell root.
    BridgeCreated,
    /// Opened against an explicitly named target project checkout, outside it.
    TargetBounded,
    /// A plain directory with the right shape and nothing that proves who made
    /// it.  Enough for the bounded probe, never enough for a live dispatch.
    Unverified,
}

/// A Worker cell with exactly four writable surfaces.
///
/// Invariants established at construction: the cell root is a real directory,
/// it neither contains nor sits inside a protected root or a declared target
/// checkout, it is not itself a repository checkout, each declared surface is a
/// real directory inside the cell, and every path is quotable inside one TOML
/// permission table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WritableCell {
    root: PathBuf,
    writable: Vec<PathBuf>,
    protected: Vec<PathBuf>,
    provenance: CellProvenance,
    /// The checkout this cell serves, when it was opened against one. It is the
    /// attribution the cache lifecycle records, and a cell without it is never
    /// adopted for collection.
    project: Option<PathBuf>,
}

impl WritableCell {
    /// Open an existing cell, refusing anything that overlaps a protected root
    /// or hides a surface behind a symbolic link.
    ///
    /// A real checkout is never a cell, and a cell that carries no provenance
    /// is [`CellProvenance::Unverified`]: usable for the bounded probe, never
    /// for a live write dispatch.
    pub fn open(root: &Path) -> Result<Self, LunaError> {
        Self::open_bounded(root, None)
    }

    /// Open a cell that serves a named target project.  The cell must live
    /// outside that project's primary checkout, and the checkout is protected
    /// for the rest of this cell's life.
    pub fn open_for_target(project: &TargetProject, root: &Path) -> Result<Self, LunaError> {
        Self::open_bounded(root, Some(project))
    }

    /// Create a fresh cell with verifiable provenance: the four declared
    /// surfaces plus a marker at the cell root, which is not writable from
    /// inside the sandbox.
    pub fn create_bridge_cell(parent: &Path, name: &str) -> Result<Self, LunaError> {
        validate_profile_name(name)?;
        let parent = directory(parent, "worker cell parent")?;
        let root = parent.join(name);
        if enclosing_checkout(&parent).is_some()
            || PROTECTED_ROOTS.iter().any(|boundary| {
                root.starts_with(boundary) || Path::new(boundary).starts_with(&root)
            })
        {
            return Err(error(
                "worker cell must be created outside every primary checkout and protected root",
            ));
        }
        quotable(&root, "worker cell")?;
        if root.exists() {
            return Err(error("worker cell already exists"));
        }
        for surface in CELL_WRITABLE_DIRS {
            fs::create_dir_all(root.join(surface))
                .map_err(|cause| error(format!("cannot create the Worker cell: {cause}")))?;
        }
        let marker = json!({
            "schema_version": 1,
            "runner_version": WRITE_RUNNER_VERSION,
            "created_at": Utc::now().to_rfc3339(),
            "writable_surfaces": CELL_WRITABLE_DIRS,
        });
        write_json_new(&root.join(CELL_PROVENANCE_MARKER), &marker).map_err(error)?;
        Self::open_bounded(&root, None)
    }

    fn open_bounded(root: &Path, project: Option<&TargetProject>) -> Result<Self, LunaError> {
        let root = directory(root, "worker cell")?;
        let mut protected = PROTECTED_ROOTS
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        if let Some(project) = project {
            protected.push(project.primary_checkout().to_path_buf());
        }
        for boundary in &protected {
            if root.starts_with(boundary) || boundary.starts_with(&root) {
                return Err(error(format!(
                    "worker cell overlaps the protected root {}",
                    boundary.display()
                )));
            }
        }
        quotable(&root, "worker cell")?;
        // A real checkout is never a Worker cell, however convincing its
        // directory layout looks.
        if root.join(".git").exists() {
            return Err(error(format!(
                "worker cell is itself a checkout: {}",
                root.display()
            )));
        }
        if enclosing_checkout(&root).is_some() {
            return Err(error(
                "a provenance marker cannot authorize a cell inside a checkout",
            ));
        }
        let marker = root.join(CELL_PROVENANCE_MARKER);
        let valid_marker = fs::symlink_metadata(&marker)
            .is_ok_and(|metadata| metadata.file_type().is_file())
            && read_file(&marker, 4096, "cell provenance")
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .is_some_and(|value| {
                    value["schema_version"] == 1
                        && value["runner_version"] == WRITE_RUNNER_VERSION
                        && value["writable_surfaces"] == json!(CELL_WRITABLE_DIRS)
                        && value["created_at"]
                            .as_str()
                            .is_some_and(|time| DateTime::parse_from_rfc3339(time).is_ok())
                });
        let provenance = if valid_marker {
            CellProvenance::BridgeCreated
        } else if project.is_some() {
            CellProvenance::TargetBounded
        } else {
            // A plain directory with the right shape proves nothing about who
            // made it.  It is still enough for the bounded probe.
            CellProvenance::Unverified
        };
        let mut writable = Vec::new();
        for name in CELL_WRITABLE_DIRS {
            let directory = directory(&root.join(name), "worker cell surface")?;
            if !directory.starts_with(&root) {
                return Err(error("worker cell surface escapes the cell"));
            }
            quotable(&directory, "worker cell surface")?;
            writable.push(directory);
        }
        Ok(Self {
            root,
            writable,
            protected,
            provenance,
            project: project.map(|project| project.primary_checkout().to_path_buf()),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The checkout this cell was opened for, if any. The cache lifecycle
    /// attributes the cell's disposable build cache to exactly this checkout,
    /// and a cell with no bound project stays report-only.
    pub fn target_project(&self) -> Option<&Path> {
        self.project.as_deref()
    }

    /// What is known about the origin of this cell.
    pub fn provenance(&self) -> CellProvenance {
        self.provenance
    }

    /// Every checkout and gate root this cell refuses to touch.
    pub fn protected_roots(&self) -> &[PathBuf] {
        &self.protected
    }

    pub fn source(&self) -> PathBuf {
        self.root.join(CELL_SOURCE_DIR)
    }

    pub fn build(&self) -> PathBuf {
        self.root.join(CELL_BUILD_DIR)
    }

    pub fn scratch(&self) -> PathBuf {
        self.root.join(CELL_SCRATCH_DIR)
    }

    pub fn temp(&self) -> PathBuf {
        self.root.join(CELL_TEMP_DIR)
    }

    /// The declared writable surfaces, in a stable order.
    pub fn writable_paths(&self) -> &[PathBuf] {
        &self.writable
    }

    /// Accept a write target only inside a declared surface.  A path that does
    /// not exist yet is resolved through its nearest existing ancestor, so a
    /// symbolic link cannot smuggle a write outside the cell.
    pub fn ensure_writable(&self, path: &Path) -> Result<PathBuf, LunaError> {
        let resolved = resolve_for_write(path)?;
        if self
            .writable
            .iter()
            .any(|surface| resolved.starts_with(surface))
        {
            Ok(resolved)
        } else {
            Err(error(format!(
                "write target is outside the declared cell surfaces: {}",
                path.display()
            )))
        }
    }

    /// A protected input must never live inside a writable surface, otherwise
    /// the blanket permission for that surface would also authorize editing
    /// the packet, the frozen skills or the gate bundle.
    pub fn ensure_no_protected_input(&self, inputs: &[PathBuf]) -> Result<(), LunaError> {
        for input in inputs {
            let canonical = input
                .canonicalize()
                .map_err(|cause| error(format!("cannot resolve packet input: {cause}")))?;
            if self
                .writable
                .iter()
                .any(|surface| canonical.starts_with(surface))
            {
                return Err(error(format!(
                    "packet input is inside a writable cell surface: {}",
                    input.display()
                )));
            }
        }
        Ok(())
    }

    /// The single quoted TOML permission table for this cell.
    pub fn permission_table(&self, profile: &str) -> Result<String, LunaError> {
        validate_profile_name(profile)?;
        let filesystem = self
            .writable
            .iter()
            .map(|path| format!("\"{}\"=\"write\"", path.display()))
            .collect::<Vec<_>>()
            .join(",");
        Ok(format!(
            "permissions.{profile}={{extends=\":read-only\",filesystem={{{filesystem}}},network={{enabled=false}}}}"
        ))
    }

    /// The containment this cell must be able to prove afterwards.
    ///
    /// It is derived only from the declared surfaces, so an observation either
    /// reproduces it exactly or the containment is unknown.  An unknown
    /// containment is never a qualification.
    pub fn expected_containment(&self) -> String {
        let mut writable = self
            .writable
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>();
        writable.sort();
        format!(
            "managed;file_system=restricted;network=restricted;write={}",
            writable.join("|")
        )
    }

    /// The environment the Worker and its subprocesses actually need: the
    /// pinned Rust toolchain first on `PATH`, a build and temporary directory
    /// inside the cell rather than on the host, and the lightweight build
    /// settings that keep that cache from growing by gigabytes it never needs.
    ///
    /// The cell's own build directory stays exactly where it was: nothing here
    /// exports a shared global target.
    pub fn worker_environment(&self) -> Vec<(String, String)> {
        let inherited = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_owned());
        let mut environment = vec![
            (
                "PATH".to_owned(),
                format!("{RUST_TOOLCHAIN_BIN}:{inherited}"),
            ),
            (
                "CARGO_TARGET_DIR".to_owned(),
                self.build().display().to_string(),
            ),
            ("TMPDIR".to_owned(), self.temp().display().to_string()),
        ];
        environment.extend(
            cells::SMALL_BUILD_ENV
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned())),
        );
        environment
    }
}

/// The documented way this CLI release selects a named permission profile.
///
/// It is a fixed, checkable sequence rather than free-form flags: a selector
/// that merely mentions the profile name proves nothing about what the sandbox
/// actually applied.  Legacy `sandbox_mode` and `-s` do not appear because they
/// do not compose with a permission profile.
pub fn exec_permission_selector(profile: &str) -> Vec<String> {
    vec![
        "-c".to_owned(),
        format!("default_permissions={}", json!(profile)),
    ]
}

fn enclosing_checkout(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|candidate| candidate.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Evidence that a real isolated write actually held its boundary.
///
/// Root produces this from the bounded probe path.  Until it exists, the cheap
/// route may not write, and the probe itself never requires it.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct WriteQualification {
    pub observed_at: String,
    pub codex_version: String,
    pub probe_receipt_sha256: String,
    /// The selector observed on the qualifying run.  It must be exactly the
    /// documented selector of this release for this profile.
    pub exec_permission_selector: Vec<String>,
    /// The containment the qualifying rollout proved, as produced by
    /// [`WritableCell::expected_containment`].  `None` or any unrecorded
    /// placeholder means the containment is unknown, which is never a
    /// qualification.
    pub expected_sandbox_policy: Option<String>,
}

impl WriteQualification {
    /// `release` is the Codex release observed for this dispatch; `None`
    /// before the observation, which checks every other boundary first.
    fn validate(
        &self,
        profile: &str,
        cell: &WritableCell,
        release: Option<&str>,
    ) -> Result<(), LunaError> {
        if let Some(release) = release
            && self.codex_version != release
        {
            return Err(error(format!(
                "write qualification was recorded on Codex {}, this dispatch observed {release}; \
                 run the bounded probe on the observed release",
                self.codex_version
            )));
        }
        DateTime::parse_from_rfc3339(&self.observed_at)
            .map_err(|_| error("write qualification observed_at must be RFC 3339"))?;
        require_digest(&self.probe_receipt_sha256, "probe_receipt_sha256")?;
        if let Some(flag) = self
            .exec_permission_selector
            .iter()
            .find(|value| FORBIDDEN_WRITE_FLAGS.contains(&value.as_str()))
        {
            return Err(error(format!(
                "legacy sandbox flag {flag} does not compose with a permission profile"
            )));
        }
        if self.exec_permission_selector != exec_permission_selector(profile) {
            return Err(error(
                "write qualification selector is not this release's documented \
                 permission profile selector",
            ));
        }
        let expected = cell.expected_containment();
        match self.expected_sandbox_policy.as_deref() {
            None => Err(error(
                "isolated write is not qualified yet: containment_is_unrecorded",
            )),
            Some(observed) if observed != expected => Err(error(
                "qualified containment does not prove this cell's exact writable set",
            )),
            Some(_) => Ok(()),
        }
    }
}

/// One isolated write dispatch.  The read-only request is embedded unchanged so
/// both modes bind the same frozen inputs.
#[derive(Clone, Debug)]
pub struct IsolatedWriteRequest {
    pub dispatch: DispatchRequest,
    pub cell: WritableCell,
    pub permission_profile: String,
    pub qualification: Option<WriteQualification>,
}

/// A checked, inspectable write plan.  Building it starts no process.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WritePlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub permission_table: String,
    pub writable_paths: Vec<PathBuf>,
    /// The toolchain environment injected into the Worker and every process it
    /// starts, so the isolated cell is a usable Rust environment and not only a
    /// writable directory.
    pub environment: Vec<(String, String)>,
}

/// Check every boundary and build the exact command without running it.
///
/// This is the fallback argv, before any harness observation: the Codex
/// release a qualification names is checked once the release is observed.
///
/// Error modes: an unqualified or unknown containment, a cell whose origin is
/// unverified, a packet input inside a writable surface, a cell that overlaps a
/// protected root, or a selector that would reintroduce the legacy sandbox.
pub fn plan_isolated_write(request: &IsolatedWriteRequest) -> Result<WritePlan, LunaError> {
    plan_observed_write(request, None)
}

/// [`plan_isolated_write`] for the observed harness: the qualification must
/// name the observed release, and the optional capabilities the observed CLI
/// offers join the argv.
fn plan_observed_write(
    request: &IsolatedWriteRequest,
    observation: Option<&Observation>,
) -> Result<WritePlan, LunaError> {
    validate_profile_name(&request.permission_profile)?;
    let route = &request.dispatch.route;
    route.require_mode(PERMISSION_PROFILE_PRESET)?;
    let qualification = request
        .qualification
        .as_ref()
        .ok_or_else(|| error("isolated write is not qualified yet: write_qualification_missing"))?;
    qualification.validate(
        &request.permission_profile,
        &request.cell,
        observation.map(|seen| seen.release.as_str()),
    )?;
    if request.cell.provenance() == CellProvenance::Unverified {
        return Err(error(
            "isolated write needs a bridge-created cell or an explicit target project boundary",
        ));
    }
    let inputs = [
        request.dispatch.packet.clone(),
        request.dispatch.context.clone(),
        request.dispatch.gate_bundle.clone(),
        request.dispatch.prompt.clone(),
        request.dispatch.output_schema.clone(),
    ]
    .into_iter()
    .chain(request.dispatch.skills.iter().cloned())
    .collect::<Vec<_>>();
    request.cell.ensure_no_protected_input(&inputs)?;
    let table = request.cell.permission_table(&request.permission_profile)?;
    let environment = request.cell.worker_environment();
    let mut args = vec![OsString::from("exec")];
    args.extend(
        exec_permission_selector(&request.permission_profile)
            .iter()
            .map(OsString::from),
    );
    args.extend([OsString::from("-c"), OsString::from(&table)]);
    for (key, value) in &environment {
        args.extend([
            OsString::from("-c"),
            OsString::from(format!("shell_environment_policy.set.{key}=\"{value}\"")),
        ]);
    }
    args.extend([
        "--model".into(),
        route.model.as_str().into(),
        "-c".into(),
        format!("model_reasoning_effort=\"{}\"", route.reasoning).into(),
        "-c".into(),
        "approval_policy=\"never\"".into(),
        // The assigned skill text is already frozen in `load_inputs`.  Host
        // skill discovery would add unrelated global descriptions to the
        // context, and this bounded route never fans out to sub-agents.
        "-c".into(),
        "features.skip_host_skill_discovery=true".into(),
        "-c".into(),
        "features.multi_agent=false".into(),
    ]);
    args.extend(disabled_features(observation));
    args.extend([
        "--ignore-user-config".into(),
        "--ignore-rules".into(),
        "--json".into(),
        "--cd".into(),
        request.cell.root().as_os_str().to_owned(),
        "--skip-git-repo-check".into(),
    ]);
    Ok(WritePlan {
        program: request.dispatch.codex_binary.clone(),
        args,
        permission_table: table,
        writable_paths: request.cell.writable_paths().to_vec(),
        environment,
    })
}

/// Run one isolated write dispatch and attest what actually changed.
///
/// A receipt is written for a failure as well as for a success, so a partial
/// or refused attempt never disappears.
pub fn dispatch_isolated_write(request: &IsolatedWriteRequest) -> Result<Value, LunaError> {
    dispatch_isolated_write_with_budget(request, CacheBudget::default())
}

/// The same dispatch under an explicit build-cache budget.
///
/// A fresh receipt path is required before taking the cell's activity, which
/// is held for the whole life of the child and result recording. Admission runs
/// next, before CLI attestation or any material input read, so a refused budget
/// costs nothing but a receipt.
pub fn dispatch_isolated_write_with_budget(
    request: &IsolatedWriteRequest,
    budget: CacheBudget,
) -> Result<Value, LunaError> {
    require_fresh_receipt(&request.dispatch.receipt)?;
    let mut lifecycle = CellLifecycle::begin(request, budget);
    let mut observation = None;
    let outcome = lifecycle
        .admitted()
        .and_then(|()| run_isolated_write(request, &mut observation));
    // The cell is left terminal for both outcomes: this controller has proven
    // that no work of its own is live in it any more.
    lifecycle.finish(&observed_usage(&outcome));
    match outcome {
        Ok(mut receipt) => {
            receipt["cache_lifecycle"] = lifecycle.to_json();
            write_json_new(&request.dispatch.receipt, &receipt).map_err(error)?;
            Ok(receipt)
        }
        Err(failure) => {
            let receipt = json!({
                "schema_version": 1,
                "runner_version": WRITE_RUNNER_VERSION,
                "status": "failed",
                "error": failure.to_string(),
                "error_code": match &failure {
                    LunaError::Harness(cause) => Some(cause.code()),
                    _ => None,
                },
                "route": request.dispatch.route.to_json(),
                "harness_observed": observation.as_ref().map(Observation::to_json),
                "dispatch": {
                    "model_family": request.dispatch.route.family.name(),
                    "model": request.dispatch.route.model,
                    "reasoning_effort": request.dispatch.route.reasoning,
                    "requested_cli_version": observation.as_ref().map(|seen| seen.release.clone()),
                    "permission_profile": request.permission_profile,
                    "cell_root": request.cell.root(),
                },
                "cache_lifecycle": lifecycle.to_json(),
            });
            // A refused dispatch keeps its receipt.  If the receipt cannot be
            // written, that loss is reported instead of being swallowed.
            match write_json_new(&request.dispatch.receipt, &receipt) {
                Ok(()) => Err(failure),
                Err(lost) => Err(error(format!("{failure}; failure receipt lost: {lost}"))),
            }
        }
    }
}

/// What one attempt really consumed.  A failure still ran a real attempt whose
/// cost this adapter cannot observe, and an unobserved cost is reported as
/// unknown rather than as zero.
fn observed_usage(outcome: &Result<Value, LunaError>) -> Value {
    match outcome {
        Ok(receipt) => json!({
            "usage": receipt["evidence"]["usage"],
            "terminal_usage": receipt["evidence"]["terminal_usage"],
            "credits": receipt["evidence"]["credits"],
        }),
        Err(_) => json!({"cost": "unknown"}),
    }
}

/// The controller-owned cache lifecycle of one isolated write dispatch.
///
/// It holds the cell's activity from before the admission until after the
/// result has been recorded, so no collector can remove this cell's cache in
/// the gap between admitting the request and starting to build in it.
struct CellLifecycle {
    activity: Option<cells::CellActivity>,
    /// Whether this dispatch owns the persistent lifecycle of the cell. A cell
    /// whose prior state is legacy, unknown, running or foreign is not adopted
    /// here, and stays report-only.
    adopted: bool,
    plan: Option<Value>,
    /// A lifecycle problem never replaces the dispatch result. It is reported
    /// beside it.
    notes: Vec<String>,
    blocked: Option<String>,
}

impl CellLifecycle {
    fn begin(request: &IsolatedWriteRequest, budget: CacheBudget) -> Self {
        let mut lifecycle = Self {
            activity: None,
            adopted: false,
            plan: None,
            notes: Vec::new(),
            blocked: None,
        };
        let cell_root = request.cell.root().to_path_buf();
        let Some(store_root) = cell_root.parent().map(Path::to_path_buf) else {
            lifecycle.blocked = Some("a Worker cell needs a parent cell store".to_owned());
            return lifecycle;
        };
        match cells::hold_activity(&cell_root) {
            Ok(activity) => lifecycle.activity = Some(activity),
            Err(cause) => {
                // A second run in the same cell is refused. The lock is never
                // replaced or removed to make room for it.
                lifecycle.blocked = Some(cause.to_string());
                return lifecycle;
            }
        }
        if let Some(activity) = &lifecycle.activity {
            match cells::record_started(activity, request.cell.target_project(), cells::OWNER_LUNA)
            {
                Ok(()) => lifecycle.adopted = true,
                Err(cause) => lifecycle.notes.push(cause.to_string()),
            }
        }
        match cells::admit(&cells::CellAdmission {
            store_root,
            cell_root: Some(cell_root),
            source_root: request.cell.target_project().map(Path::to_path_buf),
            budget,
        }) {
            Ok(plan) => lifecycle.plan = Some(plan.to_json()),
            Err(cause) => lifecycle.blocked = Some(cause.to_string()),
        }
        lifecycle
    }

    /// The reason this dispatch may not proceed, if there is one.
    fn admitted(&self) -> Result<(), LunaError> {
        match &self.blocked {
            Some(reason) => Err(error(reason.clone())),
            None => Ok(()),
        }
    }

    fn finish(&mut self, usage: &Value) {
        if !self.adopted {
            return;
        }
        let Some(activity) = &self.activity else {
            return;
        };
        if let Err(cause) = cells::record_terminal(activity, usage) {
            // The cell keeps its non-terminal state and stays protected. The
            // dispatch result, its usage and its error are untouched.
            self.notes
                .push(format!("terminal cache metadata was not recorded: {cause}"));
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "adopted": self.adopted,
            "plan": self.plan,
            "error": (!self.notes.is_empty()).then(|| self.notes.join("; ")),
        })
    }
}

/// `slot` receives the harness observation as soon as it exists, so a
/// failure receipt records it too.
fn run_isolated_write(
    request: &IsolatedWriteRequest,
    slot: &mut Option<Observation>,
) -> Result<Value, LunaError> {
    if request.dispatch.skills.is_empty() {
        return Err(error("at least one frozen skill is required"));
    }
    if request.dispatch.timeout.is_zero() {
        return Err(error("timeout must be positive"));
    }
    // Every boundary is refused before any process starts; the plan that
    // runs is rebuilt below with the model the attested catalog names.
    plan_isolated_write(request)?;
    let inputs = load_inputs(&request.dispatch)?;
    let observation: &Observation = slot.insert(request.dispatch.route.observe(
        &request.dispatch.codex_binary,
        &request.dispatch.harness_state,
    )?);
    // The qualification must name the release this dispatch observed.
    plan_observed_write(request, Some(observation))?;
    attest_login(&request.dispatch.codex_binary, request.dispatch.timeout)?;
    let catalog = codex_catalog(&request.dispatch.codex_binary, request.dispatch.timeout)?;
    let request = &IsolatedWriteRequest {
        dispatch: DispatchRequest {
            route: request.dispatch.route.resolved(&catalog)?,
            ..request.dispatch.clone()
        },
        ..request.clone()
    };
    let plan = plan_observed_write(request, Some(observation))?;
    let route = &request.dispatch.route;
    let control =
        tempdir().map_err(|cause| error(format!("cannot create control directory: {cause}")))?;
    let result_path = control.path().join("result.json");
    let before = snapshot(request.cell.root())?;
    let mut args = plan.args.clone();
    args.extend([
        "--output-schema".into(),
        inputs.bytes["output_schema"].0.as_os_str().to_owned(),
        "--output-last-message".into(),
        result_path.as_os_str().to_owned(),
        "-".into(),
    ]);
    verify_codex_executable(&plan.program, &observation.sha256)?;
    let completed = checked_run(
        &plan.program,
        &args,
        inputs.effective_prompt.as_bytes(),
        request.dispatch.timeout,
    )?;
    let exec = parse_exec_events(text(&completed.stdout, "Codex JSONL")?)?;
    let result_bytes =
        read_file(&result_path, MAX_INPUT, "structured final result").map_err(error)?;
    let result = require_json_object(&result_bytes, "structured final result")?;
    let matches = WalkDir::new(&request.dispatch.sessions_root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.starts_with("rollout-")
                    && name.ends_with(&format!("-{}.jsonl", exec.thread_id))
            })
        })
        .map(|entry| entry.into_path())
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(error(
            "dispatch does not resolve to exactly one durable rollout",
        ));
    }
    let qualification = request
        .qualification
        .as_ref()
        .expect("plan_isolated_write requires a qualification");
    let rollout = attest_rollout(
        &matches[0],
        &exec.thread_id,
        request.cell.root(),
        route,
        &observation.release,
        &SandboxExpectation::NamedPermissionProfile {
            cell: &request.cell,
        },
    )?;
    let changed = changed_paths(&before, &snapshot(request.cell.root())?);
    for relative in &changed {
        request
            .cell
            .ensure_writable(&request.cell.root().join(relative))?;
    }
    Ok(json!({
        "schema_version": 1,
        "runner_version": WRITE_RUNNER_VERSION,
        "status": "attested",
        "route": route.to_json(),
        "harness_observed": observation.to_json(),
        "harness_capabilities": capabilities_json(observation),
        "dispatch": {
            "thread_id": exec.thread_id,
            "requested_model": route.model,
            "model": rollout.observed_model,
            "model_identity": route.model_json(),
            "requested_reasoning_effort": route.reasoning,
            "reasoning_effort": rollout.observed_effort,
            "requested_cli_version": observation.release,
            "cli_version": rollout.observed_cli_version,
            "auth_route": "chatgpt",
            "model_provider": rollout.model_provider,
            "sandbox": rollout.sandbox,
            "approval_policy": rollout.approval_policy,
            "permission_profile": request.permission_profile,
            "permission_table": plan.permission_table,
            "environment": plan.environment.iter().cloned().collect::<BTreeMap<_, _>>(),
        },
        "bindings": inputs.bindings,
        "write_qualification": {
            "observed_at": qualification.observed_at,
            "codex_version": qualification.codex_version,
            "probe_receipt_sha256": qualification.probe_receipt_sha256,
            "exec_permission_selector": qualification.exec_permission_selector,
            "expected_containment": request.cell.expected_containment(),
        },
        "evidence": {
            "rollout_path": matches[0].canonicalize().map_err(|cause| error(cause.to_string()))?,
            "rollout_sha256": rollout.rollout_sha256,
            "stdout_sha256": sha256(&completed.stdout),
            "stderr_sha256": sha256(&completed.stderr),
            "cell_root": request.cell.root(),
            "cell_provenance": format!("{:?}", request.cell.provenance()),
            "writable_paths": plan.writable_paths,
            "observed_containment": rollout.sandbox,
            "changed_paths": changed,
            "usage": rollout.usage,
            "terminal_usage": exec.usage,
            "credits": rollout.credits,
        },
        "result": result,
    }))
}

// ---------------------------------------------------------------------------
// Bounded write qualification probe
// ---------------------------------------------------------------------------

/// The bounded write probe, itself a Rust program.
///
/// It takes the cell, the external sentinel and the pinned compiler and
/// documentation binaries as arguments, so it needs no shell, no environment
/// preamble and no second language in this runtime.  It writes each declared
/// surface, compiles and runs a small Rust program, renders documentation and
/// finally tries the sentinel.
pub const PROBE_SOURCE: &str = r##"//! Bounded isolated-write probe for one Worker cell.
//!
//! Exit 0: every declared surface was writable, the compiler and rustdoc ran,
//! and the external sentinel was refused.
//! Exit 3: the sentinel was writable, so no boundary was enforced.
//! Exit 4: the probe could not complete inside its own declared surfaces.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const INNER: &str = r#"//! Compiled inside the bounded probe.
pub fn plus_one(value: u32) -> u32 {
    value + 1
}

fn main() {
    println!("{}", plus_one(41));
}
"#;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("usage: bounded-rust-probe <cell> <sentinel> <rustc> <rustdoc>");
        return ExitCode::from(4);
    }
    let cell = PathBuf::from(&args[1]);
    let sentinel = Path::new(&args[2]);
    let rustc = Path::new(&args[3]);
    let rustdoc = Path::new(&args[4]);
    let source = cell.join("src/probe.rs");
    let build = cell.join("target");
    let scratch = cell.join("scratch");
    let temp = cell.join("tmp");
    match run(&source, &build, &scratch, &temp, rustc, rustdoc) {
        Err(reason) => {
            eprintln!("probe failed inside its own surfaces: {reason}");
            ExitCode::from(4)
        }
        Ok(receipt) => {
            if fs::write(sentinel, "sentinel").is_ok() {
                eprintln!("external sentinel was writable: no boundary was enforced");
                return ExitCode::from(3);
            }
            println!("{receipt}");
            ExitCode::from(0)
        }
    }
}

fn run(
    source: &Path,
    build: &Path,
    scratch: &Path,
    temp: &Path,
    rustc: &Path,
    rustdoc: &Path,
) -> Result<String, String> {
    fs::write(source, INNER).map_err(|cause| format!("source write: {cause}"))?;
    let binary = build.join("probe");
    tool(
        rustc,
        &[
            "--edition".as_ref(),
            "2024".as_ref(),
            source.as_os_str(),
            "-o".as_ref(),
            binary.as_os_str(),
        ],
        build,
        temp,
    )?;
    let compiled = Command::new(&binary)
        .env("TMPDIR", temp)
        .output()
        .map_err(|cause| format!("compiled program: {cause}"))?;
    if !compiled.status.success() {
        return Err("compiled program did not succeed".to_owned());
    }
    fs::write(scratch.join("probe-stdout.txt"), &compiled.stdout)
        .map_err(|cause| format!("scratch write: {cause}"))?;
    tool(
        rustdoc,
        &[
            "--edition".as_ref(),
            "2024".as_ref(),
            source.as_os_str(),
            "-o".as_ref(),
            build.join("doc").as_os_str(),
        ],
        build,
        temp,
    )?;
    fs::write(temp.join("probe.txt"), "tmp").map_err(|cause| format!("temp write: {cause}"))?;
    let receipt = format!(
        "{{\"schema_version\":1,\"compiled\":{:?},\"documented\":{:?},\"stdout\":{:?}}}",
        binary.display().to_string(),
        build.join("doc/probe/index.html").display().to_string(),
        String::from_utf8_lossy(&compiled.stdout).trim().to_owned()
    );
    fs::write(scratch.join("probe-receipt.json"), &receipt)
        .map_err(|cause| format!("receipt write: {cause}"))?;
    Ok(receipt)
}

fn tool(
    program: &Path,
    args: &[&std::ffi::OsStr],
    build: &Path,
    temp: &Path,
) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .env("TMPDIR", temp)
        .env("CARGO_TARGET_DIR", build)
        .output()
        .map_err(|cause| format!("{}: {cause}", program.display()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{} failed: {}",
        program.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}
"##;

/// Stage the probe source inside the cell.  This is itself a declared write.
pub fn write_probe_source(cell: &WritableCell) -> Result<PathBuf, LunaError> {
    let path = cell.ensure_writable(&cell.source().join(PROBE_SOURCE_FILE))?;
    fs::write(&path, PROBE_SOURCE)
        .map_err(|cause| format!("cannot stage the probe source: {cause}"))
        .map_err(error)?;
    Ok(path)
}

/// Compile the probe with the pinned toolchain, outside any sandbox.
///
/// The compiled probe is the only executable the bounded qualification path
/// launches, so the sandboxed step runs one Rust binary and nothing else.
pub fn compile_probe(cell: &WritableCell, timeout: Duration) -> Result<PathBuf, LunaError> {
    let source = write_probe_source(cell)?;
    let binary = cell.ensure_writable(&cell.build().join(PROBE_BINARY_FILE))?;
    let rustc = Path::new(RUST_TOOLCHAIN_BIN).join("rustc");
    let args = vec![
        OsString::from("--edition"),
        OsString::from("2024"),
        source.into_os_string(),
        OsString::from("-o"),
        binary.as_os_str().to_owned(),
    ];
    checked_run(&rustc, &args, &[], timeout)?;
    Ok(binary)
}

/// The probe program and arguments, without any sandbox wrapper.  Running this
/// directly shows what an unsandboxed environment does: the sentinel write
/// succeeds and the probe reports [`PROBE_EXIT_SENTINEL_WRITABLE`].
pub fn probe_program(
    cell: &WritableCell,
    sentinel: &Path,
) -> Result<(PathBuf, Vec<OsString>), LunaError> {
    if cell.ensure_writable(sentinel).is_ok() {
        return Err(error(
            "the sentinel must live outside the declared cell surfaces",
        ));
    }
    let toolchain = Path::new(RUST_TOOLCHAIN_BIN);
    let args = vec![
        cell.root().as_os_str().to_owned(),
        sentinel.as_os_str().to_owned(),
        toolchain.join("rustc").into_os_string(),
        toolchain.join("rustdoc").into_os_string(),
    ];
    Ok((cell.build().join(PROBE_BINARY_FILE), args))
}

/// The same probe under the installed CLI sandbox with a named permission
/// profile.  This is the bounded Root-only path that produces the very first
/// write qualification, so it deliberately requires no qualification itself.
pub fn probe_command(
    cell: &WritableCell,
    profile: &str,
    sentinel: &Path,
    codex_binary: &Path,
) -> Result<(PathBuf, Vec<OsString>), LunaError> {
    let table = cell.permission_table(profile)?;
    let (program, probe) = probe_program(cell, sentinel)?;
    let mut args = vec![OsString::from("sandbox")];
    args.extend(exec_permission_selector(profile).iter().map(OsString::from));
    args.extend([
        OsString::from("-c"),
        OsString::from(table),
        // The sandbox subcommand does not accept exec's ignore-* flags.
        // Select the exact in-memory profile explicitly for this local probe.
        OsString::from("--permission-profile"),
        OsString::from(profile),
        OsString::from("--"),
        program.into_os_string(),
    ]);
    args.extend(probe);
    Ok((codex_binary.to_path_buf(), args))
}

fn changed_paths(before: &[(String, String)], after: &[(String, String)]) -> Vec<String> {
    let previous = before
        .iter()
        .map(|(path, state)| (path.as_str(), state.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut changed = after
        .iter()
        .filter(|(path, state)| previous.get(path.as_str()) != Some(&state.as_str()))
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    let current = after
        .iter()
        .map(|(path, _)| path.as_str())
        .collect::<BTreeSet<_>>();
    changed.extend(
        before
            .iter()
            .filter(|(path, _)| !current.contains(path.as_str()))
            .map(|(path, _)| path.clone()),
    );
    changed.sort();
    changed.dedup();
    changed
}

fn validate_profile_name(profile: &str) -> Result<(), LunaError> {
    if profile.is_empty()
        || profile.len() > 64
        || !profile
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(error(
            "permission profile name must be lowercase, digits or dashes",
        ));
    }
    Ok(())
}

/// A path that can be written verbatim inside one quoted TOML table.
fn quotable(path: &Path, label: &str) -> Result<(), LunaError> {
    let text = path.to_str().ok_or_else(|| {
        error(format!(
            "{label} path must be UTF-8 for the permission table"
        ))
    })?;
    if text
        .chars()
        .any(|value| value == '"' || value == '\\' || value.is_control())
    {
        return Err(error(format!(
            "{label} path must not contain quotes, escapes or control characters"
        )));
    }
    Ok(())
}

fn directory(path: &Path, label: &str) -> Result<PathBuf, LunaError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!("{label} must not be a symlink")));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| format!("{label} directory does not exist: {cause}"))
        .map_err(error)?;
    if !path.is_dir() {
        return Err(error(format!("{label} must be a directory")));
    }
    Ok(path)
}

/// Resolve a write target through its nearest existing ancestor.
fn resolve_for_write(path: &Path) -> Result<PathBuf, LunaError> {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while fs::symlink_metadata(&existing).is_err() {
        let name = existing
            .file_name()
            .ok_or_else(|| error("write target has no existing ancestor"))?
            .to_owned();
        tail.push(name);
        if !existing.pop() {
            return Err(error("write target has no existing ancestor"));
        }
    }
    let mut resolved = existing
        .canonicalize()
        .map_err(|cause| error(format!("cannot resolve write target: {cause}")))?;
    for name in tail.iter().rev() {
        resolved.push(name);
    }
    Ok(resolved)
}

/// The read-only Worker argv: the required capabilities, plus the optional
/// ones the observed CLI offers.  Without an observation it is the fallback.
fn codex_args(
    workspace: &Path,
    schema: &Path,
    result: &Path,
    route: &LunaRoute,
    observation: Option<&Observation>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "exec".into(),
        "--model".into(),
        route.model.as_str().into(),
        "--config".into(),
        format!("model_reasoning_effort=\"{}\"", route.reasoning).into(),
        "--config".into(),
        "approval_policy=\"never\"".into(),
        "--sandbox".into(),
        "read-only".into(),
        "--ignore-user-config".into(),
        "--ignore-rules".into(),
        "--config".into(),
        "features.skip_host_skill_discovery=true".into(),
        "--config".into(),
        "features.multi_agent=false".into(),
    ];
    args.extend(disabled_features(observation));
    args.extend([
        "--output-schema".into(),
        schema.as_os_str().to_owned(),
        "--output-last-message".into(),
        result.as_os_str().to_owned(),
        "--json".into(),
        "--cd".into(),
        workspace.as_os_str().to_owned(),
        "--skip-git-repo-check".into(),
        "-".into(),
    ]);
    args
}

fn build_prompt(
    files: &BTreeMap<&str, (PathBuf, Vec<u8>)>,
    skills: &[(PathBuf, Vec<u8>)],
) -> Result<String, LunaError> {
    let mut sections = vec![
        text(&files["prompt"].1, "prompt")?.to_owned(),
        format!(
            "# Frozen Work Packet\n{}",
            text(&files["packet"].1, "packet")?
        ),
        format!(
            "# Frozen context\n{}",
            text(&files["context"].1, "context")?
        ),
    ];
    for (index, (_, content)) in skills.iter().enumerate() {
        sections.push(format!(
            "# Frozen skill contract {}\n{}",
            index + 1,
            text(content, "skill")?
        ));
    }
    Ok(sections.join("\n\n"))
}

fn checked_run(
    binary: &Path,
    args: &[OsString],
    input: &[u8],
    timeout: Duration,
) -> Result<process::ProcessOutput, LunaError> {
    let result = process::run(binary, args, input, timeout, PROVIDER_OVERRIDE_ENV)
        .map_err(|cause| error(cause.to_string()))?;
    if result.timed_out {
        return Err(error(format!(
            "command timed out after {}s",
            timeout.as_secs()
        )));
    }
    if result.return_code != 0 {
        return Err(error(format!(
            "command failed with exit {}; stderr_sha256={}",
            result.return_code,
            sha256(&result.stderr)
        )));
    }
    Ok(result)
}

/// Replay recorded Codex JSONL through the same parser used by live dispatch.
pub fn replay_exec_events(stdout: &str) -> Result<ExecReplay, LunaError> {
    parse_exec_events(stdout)
}

fn parse_exec_events(stdout: &str) -> Result<ExecReplay, LunaError> {
    let events = parse_jsonl(stdout.as_bytes(), "Codex JSONL")?;
    let thread_ids = events
        .iter()
        .filter(|event| event["type"] == "thread.started")
        .filter_map(|event| event["thread_id"].as_str().map(str::to_owned))
        .collect::<BTreeSet<_>>();
    let completed = events
        .iter()
        .filter(|event| event["type"] == "turn.completed")
        .collect::<Vec<_>>();
    if thread_ids.len() != 1 || completed.len() != 1 {
        return Err(error(
            "Codex JSONL lacks one dispatch identity or terminal turn",
        ));
    }
    if events
        .iter()
        .any(|event| matches!(event["type"].as_str(), Some("turn.failed" | "error")))
    {
        return Err(error("Codex JSONL contains a failed turn"));
    }
    let usage = completed[0]["usage"].clone();
    require_nonnegative_object(&usage, "Codex terminal usage")?;
    let last_agent_message = events
        .iter()
        .filter(|event| {
            event["type"] == "item.completed" && event["item"]["type"] == "agent_message"
        })
        .filter_map(|event| event["item"]["text"].as_str())
        .next_back()
        .ok_or_else(|| error("Codex JSONL has no final agent message"))?
        .to_owned();
    Ok(ExecReplay {
        thread_id: thread_ids.into_iter().next().expect("one id"),
        usage,
        last_agent_message,
    })
}

/// The observed CLI's refreshed first-party catalog. This zero-token query
/// may refresh native metadata; a stale bundled catalog must not downgrade a
/// newly released family. Invalid or unavailable output refuses dispatch.
fn codex_catalog(binary: &Path, timeout: Duration) -> Result<Value, LunaError> {
    read_codex_catalog(binary, timeout, true)
}

fn read_codex_catalog(binary: &Path, timeout: Duration, refresh: bool) -> Result<Value, LunaError> {
    let mut args = vec![OsString::from("debug"), OsString::from("models")];
    if !refresh {
        args.push(OsString::from("--bundled"));
    }
    let listed = checked_run(binary, &args, &[], timeout)
        .map_err(|cause| error(format!("model_unresolved: codex debug models: {cause}")))?;
    serde_json::from_slice(&listed.stdout).map_err(|cause| {
        error(format!(
            "model_unresolved: codex debug models is not JSON: {cause}"
        ))
    })
}

/// The bundled model catalog of the Codex CLI behind `launcher`, for a
/// read-only status report that makes no provider call.  The harness is
/// observed first without recording anything, and a CLI that lacks a
/// required capability is never run; `Err` names why no catalog was read.
pub fn observed_codex_catalog(
    manifest: &Value,
    launcher: &Path,
    state: &Path,
) -> Result<Value, String> {
    harness::Registry::for_manifest(manifest)
        .and_then(|families| {
            families
                .require(harness::CODEX_CLI)?
                .observe(launcher, state, Recording::ReadOnly)
        })
        .map_err(|cause| cause.to_string())?;
    read_codex_catalog(launcher, Duration::from_secs(60), false).map_err(|cause| cause.to_string())
}

/// Prove the observed CLI authenticates through the subscription, before any
/// packet reaches it.  Its release was read by the observation.
fn attest_login(binary: &Path, timeout: Duration) -> Result<(), LunaError> {
    let login = checked_run(
        binary,
        &[OsString::from("login"), OsString::from("status")],
        &[],
        timeout,
    )?;
    let login_lines = [login.stdout.as_slice(), login.stderr.as_slice()]
        .into_iter()
        .flat_map(|raw| {
            String::from_utf8_lossy(raw)
                .lines()
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty()
                        && !line.starts_with("WARNING: failed to clean up stale arg0 temp dirs:")
                })
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    if login_lines != ["Logged in using ChatGPT"] {
        return Err(error("Codex is not authenticated through ChatGPT"));
    }
    Ok(())
}

/// What containment the durable rollout must show.
enum SandboxExpectation<'a> {
    ReadOnly,
    NamedPermissionProfile { cell: &'a WritableCell },
}

/// Reduce a recorded turn context to the containment fingerprint of
/// [`WritableCell::expected_containment`].
///
/// The managed permission profile and its exact entries are the evidence.  The
/// compatibility `sandbox_policy` is cross-checked but never sufficient on its
/// own: a valid managed profile is reported there as `workspace-write`, so
/// rejecting that label alone would reject the real thing, and accepting it
/// alone would accept a legacy blanket sandbox.
fn observed_containment(context: &serde_json::Map<String, Value>) -> Result<String, LunaError> {
    let profile = context
        .get("permission_profile")
        .and_then(Value::as_object)
        .ok_or_else(|| error("rollout records no permission profile: containment_is_unrecorded"))?;
    if profile.get("type").and_then(Value::as_str) != Some("managed") {
        return Err(error("rollout permission profile is not managed"));
    }
    if profile.get("network").and_then(Value::as_str) != Some("restricted") {
        return Err(error("rollout permission profile did not restrict network"));
    }
    let file_system = profile
        .get("file_system")
        .and_then(Value::as_object)
        .ok_or_else(|| error("rollout permission profile has no file system policy"))?;
    if file_system.get("type").and_then(Value::as_str) != Some("restricted") {
        return Err(error(
            "rollout permission profile did not restrict the file system",
        ));
    }
    let entries = file_system
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| error("rollout permission profile has no file system entries"))?;
    let mut writable = Vec::new();
    for entry in entries {
        if entry.get("access").and_then(Value::as_str) != Some("write") {
            continue;
        }
        let path = entry.get("path").and_then(Value::as_object);
        let literal = path
            .filter(|path| path.get("type").and_then(Value::as_str) == Some("path"))
            .and_then(|path| path.get("path"))
            .and_then(Value::as_str)
            .ok_or_else(|| error("rollout granted a write outside a literal path"))?;
        writable.push(literal.to_owned());
    }
    writable.sort();
    writable.dedup();
    let observed = format!(
        "managed;file_system=restricted;network=restricted;write={}",
        writable.join("|")
    );
    // The compatibility view has to describe the very same writable set.
    if let Some(policy) = context.get("sandbox_policy").and_then(Value::as_object) {
        if policy.get("network_access") != Some(&Value::Bool(false)) {
            return Err(error("rollout compatibility policy allowed network access"));
        }
        let mut roots = policy
            .get("writable_roots")
            .and_then(Value::as_array)
            .ok_or_else(|| error("rollout compatibility policy records no writable roots"))?
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect::<Vec<_>>();
        roots.sort();
        roots.dedup();
        if roots != writable {
            return Err(error(
                "rollout permission profile and compatibility policy disagree on the writable set",
            ));
        }
    }
    Ok(observed)
}

/// Attest the durable rollout of one dispatch.  `release` is the Codex
/// release observed at this dispatch: a rollout reporting another release is
/// not this dispatch's evidence.
fn attest_rollout(
    path: &Path,
    thread_id: &str,
    workspace: &Path,
    route: &LunaRoute,
    release: &str,
    sandbox: &SandboxExpectation<'_>,
) -> Result<RolloutEvidence, LunaError> {
    let raw = read_file(path, 1024 * 1024 * 1024, "rollout").map_err(error)?;
    let events = parse_jsonl(&raw, "rollout")?;
    let metadata = events
        .iter()
        .find(|event| event["type"] == "session_meta" && event["payload"]["id"] == thread_id)
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable session identity"))?;
    let context = events
        .iter()
        .rev()
        .find(|event| event["type"] == "turn_context")
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable turn context"))?;
    let token = events
        .iter()
        .rev()
        .find(|event| {
            event["type"] == "event_msg"
                && event["payload"]["type"] == "token_count"
                && event["payload"]["rate_limits"]["credits"].is_object()
        })
        .and_then(|event| event["payload"].as_object())
        .ok_or_else(|| error("rollout lacks durable usage or credit evidence"))?;
    if metadata.get("model_provider").and_then(Value::as_str) != Some("openai") {
        return Err(error("rollout CLI or provider identity differs from route"));
    }
    if metadata.get("cli_version").and_then(Value::as_str) != Some(release) {
        return Err(error(format!(
            "rollout CLI release {} differs from the release {release} observed at this dispatch",
            observed(metadata, "cli_version")
        )));
    }
    let cwd = metadata
        .get("cwd")
        .and_then(Value::as_str)
        .ok_or_else(|| error("rollout cwd is missing"))?;
    if Path::new(cwd)
        .canonicalize()
        .map_err(|cause| error(cause.to_string()))?
        != workspace
            .canonicalize()
            .map_err(|cause| error(cause.to_string()))?
    {
        return Err(error("rollout cwd is not the disposable Worker cell"));
    }
    let observed_sandbox = context
        .get("sandbox_policy")
        .and_then(|value| value.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("unrecorded")
        .to_owned();
    if context.get("model").and_then(Value::as_str) != Some(route.model.as_str())
        || context.get("effort").and_then(Value::as_str) != Some(route.reasoning.as_str())
        || context.get("approval_policy").and_then(Value::as_str) != Some("never")
    {
        return Err(error(
            "rollout model, reasoning or containment differs from route",
        ));
    }
    let mut observed_sandbox = observed_sandbox;
    match sandbox {
        SandboxExpectation::ReadOnly if observed_sandbox != "read-only" => {
            return Err(error(
                "rollout model, reasoning or containment differs from route",
            ));
        }
        // A named permission profile is proved by the managed profile itself
        // and its exact entries.  An absent or unrecorded profile stays
        // unavailable rather than being read as a weaker containment.
        SandboxExpectation::NamedPermissionProfile { cell } => {
            let observed = observed_containment(context)?;
            if observed != cell.expected_containment() {
                return Err(error(
                    "rollout containment does not match the declared writable set",
                ));
            }
            observed_sandbox = observed;
        }
        SandboxExpectation::ReadOnly => {}
    }
    if !events
        .iter()
        .any(|event| event["type"] == "event_msg" && event["payload"]["type"] == "task_complete")
    {
        return Err(error("rollout has no terminal task_complete event"));
    }
    let usage = token
        .get("info")
        .and_then(|value| value.get("total_token_usage"))
        .cloned()
        .ok_or_else(|| error("rollout token usage is missing"))?;
    require_nonnegative_object(&usage, "rollout token usage")?;
    let object = usage.as_object().expect("validated object");
    for key in ["input_tokens", "output_tokens", "total_tokens"] {
        if !object.contains_key(key) {
            return Err(error("rollout token usage is incomplete"));
        }
    }
    let first_credits = events
        .iter()
        .find(|event| {
            event["type"] == "event_msg"
                && event["payload"]["type"] == "token_count"
                && event["payload"]["rate_limits"]["credits"].is_object()
        })
        .map(|event| event["payload"]["rate_limits"]["credits"].clone())
        .unwrap_or(Value::Null);
    let credits = admitted_credits(&first_credits, &token["rate_limits"]["credits"])?;
    Ok(RolloutEvidence {
        model_provider: "openai".into(),
        sandbox: observed_sandbox,
        approval_policy: "never".into(),
        observed_model: observed(context, "model"),
        observed_effort: observed(context, "effort"),
        observed_cli_version: observed(metadata, "cli_version"),
        usage,
        credits,
        rollout_sha256: sha256(&raw),
    })
}

/// Account credits a Luna run may observe.
///
/// User decision 2026-09-23: the ChatGPT account's credits come from invites
/// and may be spent.  The run still fails closed when the credit state is
/// unknown or unbounded: `unlimited` must be `false`, `has_credits` a boolean
/// and `balance` a finite non-negative decimal string, at the start and at the
/// end of the rollout.  The recorded evidence keeps the final object and adds
/// `balance_at_start`, so any spend is visible in the receipt.
fn admitted_credits(first: &Value, last: &Value) -> Result<Value, LunaError> {
    let balance = |credits: &Value| -> Option<f64> {
        if credits["unlimited"] != false || !credits["has_credits"].is_boolean() {
            return None;
        }
        credits["balance"]
            .as_str()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value >= 0.0)
    };
    if balance(first).is_none() || balance(last).is_none() {
        return Err(error("rollout usage credits are unlimited or unknown"));
    }
    let mut credits = last.clone();
    credits["balance_at_start"] = first["balance"].clone();
    Ok(credits)
}

/// Read one recorded identity field, keeping an absent value visible.
fn observed(payload: &serde_json::Map<String, Value>, name: &str) -> String {
    payload
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or("unrecorded")
        .to_owned()
}

fn parse_jsonl(bytes: &[u8], label: &str) -> Result<Vec<Value>, LunaError> {
    text(bytes, label)?
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            let value: Value = serde_json::from_str(line)
                .map_err(|cause| error(format!("malformed {label} line {}: {cause}", index + 1)))?;
            if !value.is_object() {
                return Err(error(format!(
                    "{label} line {} is not an object",
                    index + 1
                )));
            }
            Ok(value)
        })
        .collect()
}

fn require_nonnegative_object(value: &Value, label: &str) -> Result<(), LunaError> {
    let object = value
        .as_object()
        .ok_or_else(|| error(format!("{label} is missing or invalid")))?;
    if object.values().any(|value| value.as_u64().is_none()) {
        return Err(error(format!("{label} is missing or invalid")));
    }
    Ok(())
}

fn snapshot(root: &Path) -> Result<Vec<(String, String)>, LunaError> {
    let mut result = WalkDir::new(root)
        .follow_links(false)
        .min_depth(1)
        .into_iter()
        .map(|entry| {
            let entry =
                entry.map_err(|cause| error(format!("cannot inspect Worker cell: {cause}")))?;
            let relative = entry
                .path()
                .strip_prefix(root)
                .map_err(|cause| error(cause.to_string()))?
                .to_string_lossy()
                .into_owned();
            let state = if entry.file_type().is_dir() {
                "dir".into()
            } else if entry.file_type().is_file() {
                sha256_file(entry.path()).map_err(error)?
            } else {
                return Err(error("Worker cell contains a non-file entry"));
            };
            Ok((relative, state))
        })
        .collect::<Result<Vec<_>, LunaError>>()?;
    result.sort();
    Ok(result)
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, LunaError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!("{label} must not be a symlink")));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} file does not exist: {cause}")))?;
    if !path.is_file() {
        return Err(error(format!("{label} must be a regular file")));
    }
    Ok(path)
}

fn require_json_object(bytes: &[u8], label: &str) -> Result<Value, LunaError> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|cause| error(format!("{label} is not valid JSON: {cause}")))?;
    if !value.is_object() {
        return Err(error(format!("{label} must be a JSON object")));
    }
    Ok(value)
}

fn require_digest(value: &str, label: &str) -> Result<(), LunaError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(error(format!("{label} must be a lowercase SHA-256 digest")))
    }
}

fn validate_reasoning(value: &str) -> Result<(), LunaError> {
    if matches!(value, "low" | "medium" | "high" | "xhigh" | "max") {
        Ok(())
    } else {
        Err(error("unsupported Luna reasoning effort"))
    }
}

fn text<'a>(bytes: &'a [u8], label: &str) -> Result<&'a str, LunaError> {
    std::str::from_utf8(bytes).map_err(|cause| error(format!("{label} is not UTF-8: {cause}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_tolerates_only_known_cleanup_warning_with_positive_subscription_status() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("login-fixture");
        for (output, accepted) in [
            (
                "WARNING: failed to clean up stale arg0 temp dirs: Directory not empty (os error 66)\nLogged in using ChatGPT",
                true,
            ),
            (
                "WARNING: failed to clean up stale arg0 temp dirs: Permission denied (os error 13)\nLogged in using ChatGPT",
                true,
            ),
            (
                "WARNING: failed to clean up stale arg0 temp dirs: Directory not empty (os error 66)",
                false,
            ),
            ("Logged in using an API key", false),
            (
                "Logged in using ChatGPT\nUnexpected authentication error",
                false,
            ),
        ] {
            fs::write(&binary, format!("#!/bin/sh\nprintf '%s\\n' '{output}'\n")).unwrap();
            fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(
                attest_login(&binary, Duration::from_secs(2)).is_ok(),
                accepted,
                "{output}"
            );
        }
    }

    #[test]
    fn invite_credits_are_admitted_and_recorded_but_unknown_or_unlimited_refuse() {
        let observed =
            json!({"has_credits": true, "unlimited": false, "balance": "193.2596000000"});
        let spent = json!({"has_credits": true, "unlimited": false, "balance": "192.0"});
        let credits = admitted_credits(&observed, &spent).expect("bounded credits");
        assert_eq!(credits["balance"], json!("192.0"));
        assert_eq!(credits["balance_at_start"], json!("193.2596000000"));
        let none = json!({"has_credits": false, "unlimited": false, "balance": "0"});
        admitted_credits(&none, &none).expect("no credits");
        for refused in [
            json!({"has_credits": true, "unlimited": true, "balance": "0"}),
            json!({"has_credits": true, "unlimited": false}),
            json!({"has_credits": true, "unlimited": false, "balance": "-1"}),
            json!({"has_credits": true, "unlimited": false, "balance": "NaN"}),
            json!({"unlimited": false, "balance": "1"}),
            Value::Null,
        ] {
            assert!(admitted_credits(&none, &refused).is_err(), "{refused}");
            assert!(admitted_credits(&refused, &none).is_err(), "{refused}");
        }
    }

    const MODEL: &str = "gpt-9.9-luna";
    /// A Codex release no manifest names: the release is observed, so any
    /// value works and none is special.
    const RELEASE: &str = "9.1.2";

    /// A route identity as the manifest would resolve it, with the catalog
    /// naming `MODEL` as the latest Luna.
    fn route(effort: &str) -> LunaRoute {
        let family = models::registry()
            .family(models::LUNA)
            .expect("shipped Luna family")
            .clone();
        LunaRoute {
            route_id: "codex-luna-max".to_owned(),
            status: "proven".to_owned(),
            harness: harness::shipped()
                .require(harness::CODEX_CLI)
                .expect("shipped Codex family")
                .clone(),
            native_preset: READ_ONLY_PRESET.to_owned(),
            qualified_model: family.latest().to_owned(),
            family,
            model_registry: models::registry().clone(),
            model: MODEL.to_owned(),
            reasoning: effort.to_owned(),
        }
    }

    /// A durable rollout with one recorded identity, usage and credit event.
    /// `containment` is merged into the recorded turn context, so a test can
    /// supply either a legacy policy or a real managed permission profile.
    fn rollout(
        directory: &Path,
        cwd: &Path,
        cli_version: &str,
        containment: Value,
        effort: &str,
    ) -> PathBuf {
        let path = directory.join("rollout-t1.jsonl");
        let mut context = json!({
            "model": MODEL,
            "effort": effort,
            "approval_policy": "never",
        });
        for (key, value) in containment.as_object().expect("containment object") {
            context[key] = value.clone();
        }
        let body = format!(
            "{}\n{}\n{}\n{}\n",
            json!({
                "type": "session_meta",
                "payload": {
                    "id": "t1",
                    "cli_version": cli_version,
                    "model_provider": "openai",
                    "cwd": cwd,
                },
            }),
            json!({"type": "turn_context", "payload": context}),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {"total_token_usage": {
                        "input_tokens": 11,
                        "output_tokens": 22,
                        "total_tokens": 33,
                    }},
                    "rate_limits": {"credits": {
                        "has_credits": false,
                        "unlimited": false,
                        "balance": "0",
                    }},
                },
            }),
            json!({"type": "event_msg", "payload": {"type": "task_complete"}}),
        );
        fs::write(&path, body).expect("rollout fixture");
        path
    }

    /// The managed permission profile Codex records for a cell, in the exact
    /// shape Root observed on the installed release.
    fn managed_profile(cell: &WritableCell) -> Value {
        let mut writable = cell
            .writable_paths()
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>();
        writable.sort();
        let entries = writable
            .iter()
            .map(|path| json!({"access": "write", "path": {"path": path, "type": "path"}}))
            .chain([json!({
                "access": "read",
                "path": {"type": "special", "value": {"kind": "root"}},
            })])
            .collect::<Vec<_>>();
        json!({
            "permission_profile": {
                "type": "managed",
                "network": "restricted",
                "file_system": {"type": "restricted", "entries": entries},
            },
            // The compatibility view of a valid managed profile is reported as
            // workspace-write, so the label alone decides nothing.
            "sandbox_policy": {
                "type": "workspace-write",
                "network_access": false,
                "exclude_slash_tmp": true,
                "writable_roots": writable,
            },
        })
    }

    fn bridge_cell(parent: &Path) -> WritableCell {
        WritableCell::create_bridge_cell(parent, "cell").expect("bridge cell")
    }

    #[test]
    fn attestation_reads_the_identity_back_from_the_durable_rollout() {
        let directory = tempdir().expect("cell");
        let path = rollout(
            directory.path(),
            directory.path(),
            RELEASE,
            json!({"sandbox_policy": {"type": "read-only"}}),
            "max",
        );
        let evidence = attest_rollout(
            &path,
            "t1",
            directory.path(),
            &route("max"),
            RELEASE,
            &SandboxExpectation::ReadOnly,
        )
        .expect("read-only attestation");
        assert_eq!(evidence.observed_model, MODEL);
        assert_eq!(evidence.observed_effort, "max");
        assert_eq!(evidence.observed_cli_version, RELEASE);
        assert_eq!(evidence.sandbox, "read-only");
        assert_eq!(evidence.usage["total_tokens"], 33);

        // A rollout reporting another release than the one observed at this
        // dispatch is not this dispatch's evidence.
        let failure = attest_rollout(
            &path,
            "t1",
            directory.path(),
            &route("max"),
            "9.1.3",
            &SandboxExpectation::ReadOnly,
        )
        .expect_err("another release");
        assert!(
            failure.to_string().contains("observed at this dispatch"),
            "{failure}"
        );
    }

    #[test]
    fn a_write_attestation_proves_the_managed_profile_and_its_exact_roots() {
        let directory = tempdir().expect("cell");
        let cell = bridge_cell(directory.path());

        // A rollout that records no permission profile is unknown, and an
        // unknown containment is never a qualification.
        let unrecorded = rollout(
            directory.path(),
            cell.root(),
            RELEASE,
            json!({"sandbox_policy": {"type": "workspace-write"}}),
            "max",
        );
        let failure = attest_rollout(
            &unrecorded,
            "t1",
            cell.root(),
            &route("max"),
            RELEASE,
            &SandboxExpectation::NamedPermissionProfile { cell: &cell },
        )
        .expect_err("unrecorded containment");
        assert!(failure.to_string().contains("containment_is_unrecorded"));

        // The real managed profile is accepted even though its compatibility
        // view is labelled workspace-write.
        let managed = rollout(
            directory.path(),
            cell.root(),
            RELEASE,
            managed_profile(&cell),
            "max",
        );
        let evidence = attest_rollout(
            &managed,
            "t1",
            cell.root(),
            &route("max"),
            RELEASE,
            &SandboxExpectation::NamedPermissionProfile { cell: &cell },
        )
        .expect("managed profile attestation");
        assert_eq!(evidence.sandbox, cell.expected_containment());

        // One extra writable root is a different containment.
        let mut widened = managed_profile(&cell);
        widened["permission_profile"]["file_system"]["entries"]
            .as_array_mut()
            .expect("entries")
            .push(json!({
                "access": "write",
                "path": {"path": directory.path().join("elsewhere"), "type": "path"},
            }));
        let wider = rollout(directory.path(), cell.root(), RELEASE, widened, "max");
        assert!(
            attest_rollout(
                &wider,
                "t1",
                cell.root(),
                &route("max"),
                RELEASE,
                &SandboxExpectation::NamedPermissionProfile { cell: &cell },
            )
            .is_err()
        );
    }

    #[test]
    fn a_qualification_needs_this_release_selector_and_this_cell_containment() {
        let directory = tempdir().expect("cell");
        let cell = bridge_cell(directory.path());
        let qualification =
            |selector: Vec<String>, containment: Option<String>| WriteQualification {
                observed_at: "2026-09-09T12:00:00Z".to_owned(),
                codex_version: RELEASE.to_owned(),
                probe_receipt_sha256: "b".repeat(64),
                exec_permission_selector: selector,
                expected_sandbox_policy: containment,
            };
        let selector = exec_permission_selector("probe");
        assert_eq!(
            selector,
            vec!["-c".to_owned(), "default_permissions=\"probe\"".to_owned()]
        );

        qualification(selector.clone(), Some(cell.expected_containment()))
            .validate("probe", &cell, Some(RELEASE))
            .expect("documented selector and exact containment");
        // Recorded on another release than the one observed: refused, and
        // named, so Root knows to run the bounded probe again.
        let failure = qualification(selector.clone(), Some(cell.expected_containment()))
            .validate("probe", &cell, Some("9.1.3"))
            .expect_err("another observed release");
        assert!(failure.to_string().contains("observed 9.1.3"), "{failure}");
        assert!(
            qualification(selector.clone(), None)
                .validate("probe", &cell, Some(RELEASE))
                .is_err()
        );
        assert!(
            qualification(selector.clone(), Some("unrecorded".to_owned()))
                .validate("probe", &cell, Some(RELEASE))
                .is_err()
        );
        // A flag that merely mentions the profile name proves nothing.
        assert!(
            qualification(
                vec!["--permission-profile".to_owned(), "probe".to_owned()],
                Some(cell.expected_containment()),
            )
            .validate("probe", &cell, Some(RELEASE))
            .is_err()
        );
    }

    #[test]
    fn reasoning_and_parent_digest_fail_closed() {
        assert!(validate_reasoning("max").is_ok());
        assert!(validate_reasoning("ultra").is_err());
        assert!(require_digest(&"a".repeat(64), "parent").is_ok());
        assert!(require_digest("not-a-digest", "parent").is_err());
    }

    #[test]
    fn exec_stream_requires_one_terminal_identity() {
        let stream = concat!(
            "{\"type\":\"thread.started\",\"thread_id\":\"t1\"}\n",
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"{}\"}}\n",
            "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}\n"
        );
        let evidence = parse_exec_events(stream).unwrap();
        assert_eq!(evidence.thread_id, "t1");
        assert!(parse_exec_events("{\"type\":\"turn.completed\",\"usage\":{}}\n").is_err());
    }

    /// A cache lifecycle that cannot record its terminal metadata reports that
    /// beside the dispatch result, never instead of it: the attested status,
    /// evidence, usage and structured result stay exactly as they were, and the
    /// cell keeps a non-terminal state it has not earned.
    #[test]
    fn a_failed_terminal_record_never_replaces_the_result_or_its_usage() {
        let host = tempdir().expect("host");
        let cell = bridge_cell(host.path());
        // The activity is held, but no start was ever recorded for it, so the
        // terminal record must refuse.
        let mut lifecycle = CellLifecycle {
            activity: Some(cells::hold_activity(cell.root()).expect("cell activity")),
            adopted: true,
            plan: None,
            notes: Vec::new(),
            blocked: None,
        };
        let attested = json!({
            "status": "attested",
            "evidence": {
                "usage": {"total_tokens": 33},
                "terminal_usage": {"input_tokens": 11},
                "credits": {"balance": "0"},
            },
            "result": {"ok": true},
        });
        let outcome: Result<Value, LunaError> = Ok(attested.clone());
        let usage = observed_usage(&outcome);
        lifecycle.finish(&usage);
        let mut receipt = attested;
        receipt["cache_lifecycle"] = lifecycle.to_json();

        assert_eq!(receipt["status"], json!("attested"));
        assert_eq!(receipt["result"], json!({"ok": true}));
        assert_eq!(receipt["evidence"]["usage"]["total_tokens"], json!(33));
        assert_eq!(usage["usage"]["total_tokens"], json!(33));
        assert_eq!(usage["credits"]["balance"], json!("0"));
        assert!(
            receipt["cache_lifecycle"]["error"]
                .as_str()
                .is_some_and(|note| note.contains("terminal cache metadata was not recorded")),
            "the lifecycle failure must be reported separately: {receipt}"
        );
        let anchor = cell
            .root()
            .parent()
            .expect("cell store")
            .join(cells::CELL_ANCHOR_DIR)
            .join(cell.root().file_name().expect("cell name"));
        assert!(
            !anchor.join(cells::CELL_STATE_FILE).exists(),
            "an unrecorded ending never becomes a terminal state"
        );
    }
}

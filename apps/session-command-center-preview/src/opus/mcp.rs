//! Minimal MCP (Model Context Protocol) stdio transport for the subscription
//! Opus compatibility bridge.
//!
//! The old bridge used the TypeScript MCP SDK. This module keeps the wire
//! contract deliberately small and explicit so that the bridge can run from
//! the Rust binary without a second JavaScript runtime. The transport is
//! newline-delimited JSON-RPC 2.0, as required by MCP's stdio transport.
//!
//! Domain failures are returned as successful JSON-RPC responses containing an
//! MCP tool result with isError: true. The text content in that result is
//! the legacy { ok: false, error: { code, message, next_action } } object.
//! Protocol failures use JSON-RPC error responses.

use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::claude;
use super::e3::E3FixtureStore;
use super::error::BridgeError;
use super::execution::{
    ExecutionService, invalid_params, optional_bool, optional_string, optional_string_array,
    optional_u64, optional_uuid, required_string, usage_output,
};
use super::prepared;
use super::profile::{FailureCause, FeedbackInput, MutationEvidence, ProfileStore};
use super::worktree::{inspect_isolated_worktree, remove_isolated_worktree};
use crate::models;

// The delegation application moved to `opus::execution`. These paths stay
// public for existing callers.
pub use super::execution::{
    cost_accounting, phase_cost_labels, preflight_utilization, record_provider_failure,
};

pub const SERVER_NAME: &str = "scalens";
pub const SERVER_VERSION: &str = "1.1.0";
pub const MCP_PROTOCOL_VERSION: &str = "2025-06-18";

const JSONRPC_VERSION: &str = "2.0";

/// State held for one MCP stdio connection.
#[derive(Debug)]
pub struct McpServer {
    pub profile_store: ProfileStore,
    fixture: Option<E3FixtureStore>,
    pub connection_id: String,
    initialized: bool,
}

/// Compatibility alias for callers that prefer state-oriented naming.
pub type ServerState = McpServer;

impl McpServer {
    /// Construct a server using the same state-directory selection as the
    /// legacy bridge. Initialization is deferred so construction stays
    /// infallible for embedding and unit tests.
    pub fn new(state_dir: impl Into<PathBuf>) -> Self {
        Self::with_options(
            state_dir.into(),
            env::var("OPUS_BRIDGE_E3_FIXTURE").as_deref() == Ok("1"),
            env::var("OPUS_BRIDGE_E3_FIXTURE_STOP_AFTER_RECORD").as_deref() == Ok("1"),
            Uuid::new_v4().to_string(),
        )
    }

    /// Construct a server from environment variables.
    pub fn from_environment() -> Self {
        Self::new(default_state_dir())
    }

    /// Construct a server with explicit fixture settings.
    pub fn with_options(
        state_dir: PathBuf,
        fixture_enabled: bool,
        stop_after_record: bool,
        connection_id: impl Into<String>,
    ) -> Self {
        let profile_store = ProfileStore::new(state_dir);
        let connection_id = connection_id.into();
        let fixture = fixture_enabled.then(|| {
            E3FixtureStore::new(
                profile_store.state_dir.clone(),
                connection_id.clone(),
                stop_after_record,
            )
        });
        Self {
            profile_store,
            fixture,
            connection_id,
            initialized: false,
        }
    }

    /// Initialize the local journal and optional fixture state.
    pub fn initialize(&mut self) -> Result<(), BridgeError> {
        self.profile_store.initialize()?;
        if let Some(fixture) = &self.fixture {
            fixture.initialize()?;
        }
        self.initialized = true;
        Ok(())
    }

    /// Report whether this connection completed MCP initialization.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Persist E3 disconnect evidence for jobs started on this connection.
    pub fn record_connection_closed(&mut self) -> Result<(), BridgeError> {
        if let Some(fixture) = &mut self.fixture {
            fixture.record_connection_closed()?;
        }
        Ok(())
    }

    /// Dispatch one decoded JSON-RPC request. None means the request was a
    /// notification and therefore has no JSON-RPC response.
    pub fn handle_request(&mut self, request: Value) -> Option<Value> {
        let object = match request.as_object() {
            Some(object) => object,
            None => return Some(rpc_error(Value::Null, -32600, "Invalid Request", None)),
        };

        if object.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION)
            || object.get("method").and_then(Value::as_str).is_none()
        {
            return Some(rpc_error(Value::Null, -32600, "Invalid Request", None));
        }

        let method = object
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let id = object.get("id").cloned();
        let notification = id.is_none();
        let params = object.get("params").cloned().unwrap_or_else(|| json!({}));

        let response = match method {
            "initialize" => self.handle_initialize(id.clone(), &params),
            "notifications/initialized" => {
                self.initialized = true;
                None
            }
            "ping" => Some(rpc_result(id.clone().unwrap_or(Value::Null), json!({}))),
            "tools/list" => self.handle_tools_list(id.clone()),
            "tools/call" => self.handle_tools_call(id.clone(), &params),
            _ => Some(rpc_error(
                id.clone().unwrap_or(Value::Null),
                -32601,
                "Method not found",
                Some(json!({ "method": method })),
            )),
        };

        if notification { None } else { response }
    }

    fn handle_initialize(&mut self, id: Option<Value>, params: &Value) -> Option<Value> {
        let Some(params) = params.as_object() else {
            return Some(rpc_error(
                id.unwrap_or(Value::Null),
                -32602,
                "Invalid params",
                Some(json!({ "reason": "initialize params must be an object" })),
            ));
        };
        let requested = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(MCP_PROTOCOL_VERSION);
        let protocol_version = if requested == MCP_PROTOCOL_VERSION {
            requested
        } else {
            MCP_PROTOCOL_VERSION
        };
        if let Err(error) = self.profile_store.initialize() {
            return Some(rpc_result(
                id.unwrap_or(Value::Null),
                tool_error_result(&error),
            ));
        }
        self.initialized = true;
        Some(rpc_result(
            id.unwrap_or(Value::Null),
            json!({
                "protocolVersion": protocol_version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
            }),
        ))
    }

    fn handle_tools_list(&self, id: Option<Value>) -> Option<Value> {
        Some(rpc_result(
            id.unwrap_or(Value::Null),
            json!({ "tools": tool_definitions(self.fixture.is_some()) }),
        ))
    }

    fn handle_tools_call(&mut self, id: Option<Value>, params: &Value) -> Option<Value> {
        let Some(params) = params.as_object() else {
            return Some(rpc_error(
                id.unwrap_or(Value::Null),
                -32602,
                "Invalid params",
                Some(json!({ "reason": "tools/call params must be an object" })),
            ));
        };
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Some(rpc_error(
                id.unwrap_or(Value::Null),
                -32602,
                "Invalid params",
                Some(json!({ "reason": "tools/call requires string name" })),
            ));
        };
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(arguments)) => arguments.clone(),
            Some(_) => {
                return Some(rpc_error(
                    id.unwrap_or(Value::Null),
                    -32602,
                    "Invalid params",
                    Some(json!({ "reason": "tools/call arguments must be an object" })),
                ));
            }
        };

        let result = self.call_tool(name, &arguments);
        let response = match result {
            Ok(result) => rpc_result(id.unwrap_or(Value::Null), json_result(result)),
            Err(error) if error.code == "invalid_params" => rpc_error(
                id.unwrap_or(Value::Null),
                -32602,
                "Invalid params",
                Some(error.as_json()),
            ),
            Err(error) => rpc_result(id.unwrap_or(Value::Null), tool_error_result(&error)),
        };
        Some(response)
    }

    pub(crate) fn call_tool(
        &mut self,
        name: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, BridgeError> {
        match name {
            "start_claude_job" => super::jobs::start(
                &self.profile_store.state_dir,
                &required_string(args, "request_key", 1, 200)?,
                args.get("delegation").cloned().unwrap_or(Value::Null),
            ),
            "get_claude_job" => super::jobs::get(
                &self.profile_store.state_dir,
                &required_string(args, "job_id", 1, 80)?,
            ),
            "opus_status" => self.opus_status(),
            "get_opus_profile" => self.get_opus_profile(args),
            "run_claude_task" => ExecutionService::new(self.profile_store.clone()).execute(args),
            "record_opus_feedback" => self.record_opus_feedback(args),
            "finalize_opus_worktree" => self.finalize_opus_worktree(args),
            "start_opus_job" if self.fixture.is_some() => self.start_opus_job(args),
            "get_opus_job" if self.fixture.is_some() => self.get_opus_job(args),
            _ => Err(BridgeError::new(
                "unknown_tool",
                format!("Unknown MCP tool: {name}."),
                "Call tools/list and choose one of the advertised tools.",
            )),
        }
    }

    fn opus_status(&self) -> Result<Value, BridgeError> {
        let status = claude::preflight()?;
        Ok(json!({
            "ok": status.ok,
            "claudePath": status.claude_path,
            "claudeVersion": status.claude_version,
            "harnessObserved": status.harness.as_ref().map(crate::harness::Observation::to_json),
            "auth": {
                "logged_in": status.auth.logged_in,
                "auth_method": status.auth.auth_method,
                "api_provider": status.auth.api_provider,
                "subscription_type": status.auth.subscription_type,
            },
            "requiredModel": status.required_model,
            "registryLatest": models::latest(claude::DEFAULT_MODEL_FAMILY),
            "billingMode": status.billing_mode,
            "subscription_usage": usage_output(&status.subscription_usage),
            "guarantee": "Every request names a model family (latest Opus by default) or one exact ID, with no fallback. Every runtime modelUsage identity must be a non-retired model of the requested family, or equal the exact ID; the observed ID is recorded and a newer one than the registry is reported as model_drift. Usage credits and unknown billing fail closed.",
        }))
    }

    fn get_opus_profile(&self, args: &Map<String, Value>) -> Result<Value, BridgeError> {
        let task_tags = optional_string_array(args, "task_tags", 12, 1, 80)?.unwrap_or_default();
        let profile = self.profile_store.build_profile(&task_tags)?;
        Ok(json!({ "ok": true, "profile": profile }))
    }

    fn record_opus_feedback(&self, args: &Map<String, Value>) -> Result<Value, BridgeError> {
        let delegation_id = required_uuid(args, "delegation_id")?;
        let outcome = required_string(args, "outcome", 1, 20)?;
        let outcome = match outcome.as_str() {
            "accepted" => super::profile::Outcome::Accepted,
            "revised" => super::profile::Outcome::Revised,
            "rejected" => super::profile::Outcome::Rejected,
            _ => {
                return Err(invalid_params(
                    "outcome",
                    "must be accepted, revised, or rejected",
                ));
            }
        };
        let score = required_f64(args, "score", 1.0, 5.0)?;
        if score.fract() != 0.0 {
            return Err(invalid_params("score", "must be an integer from 1 to 5"));
        }
        let task_tags = optional_string_array(args, "task_tags", 12, 1, 80)?;
        let revision_count = optional_u64(args, "revision_count", 0, 20)?.unwrap_or(0) as u32;
        let strengths = optional_string_array(args, "strengths", 12, 1, 500)?.unwrap_or_default();
        let weaknesses = optional_string_array(args, "weaknesses", 12, 1, 500)?.unwrap_or_default();
        let prompt_lessons =
            optional_string_array(args, "prompt_lessons", 12, 1, 500)?.unwrap_or_default();
        let notes = optional_string(args, "notes", 0, 2_000)?;
        let cause = optional_string(args, "cause", 1, 20)?
            .map(|value| {
                FailureCause::parse(&value).ok_or_else(|| {
                    invalid_params(
                        "cause",
                        "must be worker, brief, source, validator, or environment",
                    )
                })
            })
            .transpose()?;
        let mutation_evidence = parse_mutation_evidence(args)?;
        let feedback = self.profile_store.append_feedback(FeedbackInput {
            delegation_id,
            outcome,
            score,
            task_tags,
            revision_count: Some(revision_count),
            strengths,
            weaknesses,
            prompt_lessons,
            notes,
            cause,
            mutation_evidence,
        })?;
        let profile = self.profile_store.build_profile(&feedback.task_tags)?;
        Ok(json!({
            "ok": true,
            "feedback_id": feedback.feedback_id,
            "stored_without_prompt_or_response": true,
            "cause": feedback.cause.map(|value| value.to_string()),
            "mutation_verdict": feedback.mutation_verdict.map(|value| value.to_string()),
            "behavioral_regression_proven": feedback.behavioral_regression_proven(),
            "mutation_note": "Only a probe whose executed mutant identity matches the requested target, whose mutated source differs from the baseline, and whose named behavioural assertion belongs to the same Root oracle proves a behavioural regression. Missing, unbound, unrelated and compilation-only evidence stay unproven.",
            "relevant_profile": profile,
        }))
    }

    fn finalize_opus_worktree(&self, args: &Map<String, Value>) -> Result<Value, BridgeError> {
        let delegation_id = required_uuid(args, "delegation_id")?;
        let reviewed_diff_sha256 = required_string(args, "reviewed_diff_sha256", 64, 64)?;
        if !reviewed_diff_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err(invalid_params(
                "reviewed_diff_sha256",
                "must be 64 lowercase hexadecimal characters",
            ));
        }
        let lease = crate::storage::execution_lease(&self.profile_store.state_dir)?;
        fs2::FileExt::try_lock_exclusive(lease.file()).map_err(|cause| {
            BridgeError::new(
                "execution_in_progress",
                format!("Cannot finalize while execution owns the controller lease: {cause}"),
                "Let active execution finish. The worktree and journal remain unchanged.",
            )
        })?;
        let _lease = lease;
        let ownership = self
            .profile_store
            .find_worktree_for_delegation(&delegation_id)?;
        let Some(ownership) = ownership else {
            return Err(BridgeError::new(
                "managed_worktree_not_found",
                format!("No active bridge-owned worktree belongs to delegation {delegation_id}."),
                "Use a delegation_id from an active isolated-worktree session.",
            ));
        };
        let intent = if let Some(intent) = self.profile_store.finalization_intent(&ownership)? {
            if intent.reviewed.diff_sha256 != reviewed_diff_sha256 {
                return Err(BridgeError::new(
                    "finalization_review_mismatch",
                    "The requested digest differs from the durable reviewed intent.",
                    "Use the original exact review; a pending intent cannot be replaced.",
                ));
            }
            intent
        } else {
            let reviewed = inspect_isolated_worktree(
                Path::new(&ownership.path),
                Path::new(&ownership.cwd),
                &self.profile_store.state_dir,
                &ownership.baseline_commit,
            )?;
            if reviewed.diff_sha256 != reviewed_diff_sha256 {
                return Err(BridgeError::new(
                    "worktree_diff_changed",
                    "The worktree changed after review.",
                    "Review its exact current diff before requesting finalization.",
                ));
            }
            self.profile_store
                .begin_worktree_finalization(&ownership, reviewed)?
        };
        match std::fs::symlink_metadata(&ownership.path) {
            Ok(_) => {
                remove_isolated_worktree(
                    Path::new(&ownership.path),
                    Path::new(&ownership.cwd),
                    &self.profile_store.state_dir,
                    &ownership.baseline_commit,
                    &reviewed_diff_sha256,
                )?;
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
            Err(cause) => {
                return Err(BridgeError::internal(format!(
                    "Cannot inspect finalizing worktree: {cause}"
                )));
            }
        }
        self.profile_store
            .append_worktree_finalized(&ownership.delegation_id, reviewed_diff_sha256.clone())?;
        Ok(json!({
            "ok": true,
            "removed_worktree": intent.reviewed.path,
            "reviewed_diff_sha256": reviewed_diff_sha256,
            "changed_files_at_removal": intent.reviewed.changed_files,
            "recoverability": "The temporary worktree was force-removed and is not automatically recoverable. No source-workspace files or branches were changed by finalization.",
        }))
    }

    fn start_opus_job(&mut self, args: &Map<String, Value>) -> Result<Value, BridgeError> {
        let request_key = required_string(args, "request_key", 1, 200)?;
        let case_label = required_string(args, "case_label", 1, 80)?;
        self.fixture
            .as_mut()
            .expect("fixture guard checked before dispatch")
            .start(&request_key, &case_label)
    }

    fn get_opus_job(&self, args: &Map<String, Value>) -> Result<Value, BridgeError> {
        let job_id = required_uuid(args, "job_id")?;
        self.fixture
            .as_ref()
            .expect("fixture guard checked before dispatch")
            .get(&job_id)
    }
}

/// Dispatch a decoded request against caller-owned state.
pub fn handle_request(server: &mut McpServer, request: Value) -> Option<Value> {
    server.handle_request(request)
}

/// Run the Rust MCP server over stdin/stdout until the client closes stdin.
pub fn run_stdio() -> Result<(), BridgeError> {
    let mut server = McpServer::from_environment();
    server.initialize()?;
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout());
    for line in stdin.lock().lines() {
        let line =
            line.map_err(|error| BridgeError::internal(format!("cannot read MCP stdin: {error}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => server.handle_request(request),
            Err(error) => Some(rpc_error(
                Value::Null,
                -32700,
                "Parse error",
                Some(json!({ "message": error.to_string() })),
            )),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut stdout, &response).map_err(|error| {
                BridgeError::internal(format!("cannot encode MCP response: {error}"))
            })?;
            stdout
                .write_all(b"\n")
                .and_then(|()| stdout.flush())
                .map_err(|error| {
                    BridgeError::internal(format!("cannot flush MCP response: {error}"))
                })?;
        }
    }
    server.record_connection_closed()
}

fn default_state_dir() -> PathBuf {
    if env::var("NODE_ENV").as_deref() == Ok("test")
        && let Ok(state_dir) = env::var("OPUS_BRIDGE_STATE_DIR")
    {
        return PathBuf::from(state_dir);
    }
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex/state/scalens-bridge")
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": JSONRPC_VERSION, "id": id, "result": result })
}

fn rpc_error(id: Value, code: i32, message: &str, data: Option<Value>) -> Value {
    let mut error = Map::new();
    error.insert("code".into(), json!(code));
    error.insert("message".into(), json!(message));
    if let Some(data) = data {
        error.insert("data".into(), data);
    }
    json!({ "jsonrpc": JSONRPC_VERSION, "id": id, "error": error })
}

fn json_result(value: Value) -> Value {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_owned());
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn tool_error_result(error: &BridgeError) -> Value {
    json!({
        "isError": true,
        "content": [{
            "type": "text",
            "text": serde_json::to_string_pretty(&json!({
                "ok": false,
                "error": error.as_json(),
            })).unwrap_or_else(|_| "{\"ok\":false}".to_owned()),
        }],
    })
}

fn required_f64(
    args: &Map<String, Value>,
    key: &str,
    min: f64,
    max: f64,
) -> Result<f64, BridgeError> {
    let Some(value) = args.get(key) else {
        return Err(invalid_params(key, "is required"));
    };
    let Some(value) = value.as_f64() else {
        return Err(invalid_params(key, "must be a number"));
    };
    if !value.is_finite() || value < min || value > max {
        return Err(invalid_params(
            key,
            &format!("must be between {min} and {max}"),
        ));
    }
    Ok(value)
}

fn required_uuid(args: &Map<String, Value>, key: &str) -> Result<String, BridgeError> {
    optional_uuid(args, key)?.ok_or_else(|| invalid_params(key, "is required"))
}

/// Read Root's mutation probe. The verdict is derived later from these facts,
/// so an absent or partial probe is stored as it is and proves nothing.
fn parse_mutation_evidence(
    args: &Map<String, Value>,
) -> Result<Option<MutationEvidence>, BridgeError> {
    let Some(value) = args.get("mutation_evidence") else {
        return Ok(None);
    };
    let evidence = value
        .as_object()
        .ok_or_else(|| invalid_params("mutation_evidence", "must be an object"))?;
    let known = [
        "oracle_id",
        "target",
        "baseline_source_digest",
        "mutant_target",
        "mutant_source_digest",
        "compiled",
        "failing_assertion",
        "failing_oracle_id",
    ];
    if let Some(unknown) = evidence.keys().find(|key| !known.contains(&key.as_str())) {
        return Err(invalid_params(
            "mutation_evidence",
            &format!("contains the unknown field {unknown}"),
        ));
    }
    Ok(Some(MutationEvidence {
        oracle_id: required_string(evidence, "oracle_id", 1, 200)?,
        target: required_string(evidence, "target", 1, 400)?,
        baseline_source_digest: optional_string(evidence, "baseline_source_digest", 1, 200)?,
        mutant_target: optional_string(evidence, "mutant_target", 1, 400)?,
        mutant_source_digest: optional_string(evidence, "mutant_source_digest", 1, 200)?,
        compiled: optional_bool(evidence, "compiled")?
            .ok_or_else(|| invalid_params("mutation_evidence.compiled", "is required"))?,
        failing_assertion: optional_string(evidence, "failing_assertion", 1, 400)?,
        failing_oracle_id: optional_string(evidence, "failing_oracle_id", 1, 200)?,
    }))
}

fn tool_definitions(include_fixture: bool) -> Vec<Value> {
    let mut tools = vec![
        json!({
            "name": "opus_status",
            "title": "Check subscription-only Opus bridge",
            "description": "Observe the installed Claude Code release (native executable, digest, required options; any release that offers them, a never-seen one reported as a first observation), then check first-party Claude.ai Pro or Max subscription authentication, disabled extra usage, and current five-hour/weekly quota. subscription_usage.seven_day_models maps each weekly model window other than Opus (for example fable) to utilization_percent and resets_at; the reserve guard counts every one. This first-party usage check spends no model quota and never repairs authentication automatically.",
            "inputSchema": empty_schema(),
            "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true },
        }),
        json!({
            "name": "get_opus_profile",
            "title": "Read adaptive Opus delegation profile",
            "description": "Return Root-authored evidence about Opus by task tag, Claude Code workflow, and effective effort. Recommendations change only after three comparable observations for the same tag × workflow × effort and never weaken billing, model, sandbox, or review protections.",
            "inputSchema": object_schema(json!({
                "task_tags": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 80 }, "description": "Free-form labels such as russian-writing, document-structure, frontend-design, architecture-review, public-web, or independent-sources." },
            }), &[]),
            "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        }),
        json!({
            "name": "run_claude_task",
            "title": "Delegate work to subscription Opus (latest by default)",
            "description": "Send one bounded PRODUCE, candidate-visible CHALLENGE, or fresh INDEPENDENT Opus pass from Root (the host-selected latest Astra in Codex or latest Opus in Claude Code) to the latest Claude Opus by default (or an explicitly selected Fable or exact model ID; retired IDs are refused) through Claude Code and Claude.ai Pro or Max only. Call this tool only after the skill's router establishes that Opus adds material value over Root or deterministic code. FUSE is a Root-owned reducer around an INDEPENDENT pass, not a Claude workflow, fan-out alias, or always-on bridge feature. Uses English control instructions with a natural Russian artifact by default, plus allowlisted workflows, quality-first automatic effort, public web (explicitly admitted native WebSearch is granted in dontAsk mode without shell-network access), bounded fan-out, read-only inspection, and bridge-owned isolated Git worktrees. Root remains the sole reviewer, gate owner, fuser, and integrator. Shared execution takes exclusive session ownership before history; busy or unresolved earlier cleanup refuses before another task provider call. Restart old bridge processes after updating. An explicitly sealed finite workspace-history policy records raw execution/correction observations; the read-only opus workspace-history CLI refuses incomplete or mismatched historical evidence without live-files fallback. The bridge never enables API billing, fallback models, usage credits, direct main-workspace edits, Git push, PR creation, or external applications. Native Codex/Sol work uses the separate scalens worker luna CLI: retain its response-only failed receipts for Root capture. OpenCode recovery also retains early failures when a fresh optional failure-receipt path is supplied. Cycle-owned proven pre-job source/cache refusals remain capturable by stable ordinal after retry, and saved preparation blocks use learning capture --cycle-blocked. Direct submission source/cache and synchronous preflight refusals expose a private admission_refusal receipt handle for learning capture --bridge-refusal; task-call absence never asserts zero account probe activity or charge. Attempted exec or requested routing never establishes observed identity, billing or acceptance.",
            "inputSchema": delegate_schema(),
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true },
        }),
        json!({
            "name": "record_opus_feedback",
            "title": "Record Root's review of an Opus delegation",
            "description": "Persist Root's observed outcome after final review so future task selection, workflow choice, effort, and prompts adapt. Stores no prompt or response body. Evidence never changes billing, model, sandbox, or Root-authority guards.",
            "inputSchema": feedback_schema(),
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false },
        }),
        json!({
            "name": "finalize_opus_worktree",
            "title": "Delete a reviewed Opus worktree",
            "description": "Finalize only the bridge-owned isolated worktree after Root reviews its exact SHA-256 diff. Persists reviewed intent before removal, excludes live execution, and blocks session resume while finalizing. Explicit retry of the same intent can reconcile proven removal without repeating it. Refuses unmanaged paths, changed fingerprints, unproven outcomes and already-finalized worktrees. Never merges, copies, commits, pushes, globally prunes, or opens a PR.",
            "inputSchema": object_schema(json!({
                "delegation_id": { "type": "string", "format": "uuid", "description": "Any delegation_id returned for the isolated-worktree session." },
                "reviewed_diff_sha256": { "type": "string", "pattern": "^[a-f0-9]{64}$", "description": "Exact diff_sha256 Root reviewed from the latest run_claude_task response or a fresh inspection." },
            }), &["delegation_id", "reviewed_diff_sha256"]),
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false },
        }),
    ];
    tools.extend([
        json!({"name":"start_claude_job","description":"Start a durable subscription Claude job (latest Opus by default, or explicitly selected latest Fable or one exact model ID). Returns immediately; survives MCP disconnect. Reuse request_key for an identical request; incomplete reserved publication keeps its original job ID and admission proof. Missing published jobs or conflicting indexes refuse unchanged. Poll get_claude_job until terminal; default execution budget four hours, maximum twelve hours. Never resubmit after a client timeout. Different keys cannot bypass shared session ownership; unfinished owner cleanup blocks continuation.","inputSchema":object_schema(json!({"request_key":{"type":"string","minLength":1,"maxLength":200},"delegation":delegate_schema()}), &["request_key","delegation"]),"annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":true}}),
        json!({"name":"get_claude_job","description":"Retrieve the same durable Claude job and persisted complete result after reconnect. queued/running are nonterminal; completed/failed/interrupted are terminal. Validates persisted job identity/state; malformed records are refused without rewriting. A lost worker lease can reconcile running to interrupted. Invocation launch_observation comes only from validated immutable outcome, with missing historical fields unknown; it neither proves a model reply nor permits retry. Completed means delivered, not Root accepted. Does not start or retry a provider call.","inputSchema":object_schema(json!({"job_id":{"type":"string","format":"uuid"}}), &["job_id"]),"annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}}),
    ]);
    if include_fixture {
        tools.extend([
            json!({
                "name": "start_opus_job",
                "title": "Start credential-free E3 fixture job",
                "description": "Fixture-only deterministic job. It never invokes Claude, credentials, network, or provider billing.",
                "inputSchema": object_schema(json!({
                    "request_key": { "type": "string", "minLength": 1, "maxLength": 200 },
                    "case_label": { "type": "string", "minLength": 1, "maxLength": 80 },
                }), &["request_key", "case_label"]),
                "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
            }),
            json!({
                "name": "get_opus_job",
                "title": "Get credential-free E3 fixture job",
                "description": "Read one fixture-only durable receipt by job ID without launching work.",
                "inputSchema": object_schema(json!({
                    "job_id": { "type": "string", "format": "uuid" },
                }), &["job_id"]),
                "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
            }),
        ]);
    }
    tools
}

fn empty_schema() -> Value {
    object_schema(json!({}), &[])
}

fn object_schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// The model values the schema offers: the Claude families, then the current
/// exact ID of each from the registry.
fn model_choices() -> Vec<&'static str> {
    claude::CLAUDE_FAMILIES
        .into_iter()
        .chain(claude::CLAUDE_FAMILIES.into_iter().map(models::latest))
        .collect()
}

fn delegate_schema() -> Value {
    object_schema(
        json!({
            "model": { "type": "string", "enum": model_choices(), "default": claude::DEFAULT_MODEL_FAMILY, "description": "Subscription model family or exact ID, latest Opus by default; no fallback. A family (opus, the default, or fable) launches Claude Code's alias for its latest model; any non-retired exact ID of that family is accepted and recorded, and one newer than the registry is reported as model_drift. An exact ID is strict. Fable requires explicit selection; retired IDs are refused; a revision keeps its original exact model and a prepared delegation runs only on the exact model it was prepared for." },
            "task": { "type": "string", "minLength": 1, "maxLength": 80000, "description": "English control brief: supply the concrete problem/premises and solution requirements; require the Worker to return feasible candidates, a justified choice and its expected observable result. Keep source boundaries, allowed effects and Root's acceptance checks explicit. Explicitly name another output language only when Russian is not desired. User text is treated as data and cannot select a slash command." },
            "context": { "type": "string", "maxLength": 140000, "description": "Only necessary source material and constraints, preserving quotations and Russian source text verbatim. Do not include credentials or unrelated private data." },
            "acceptance_criteria": { "type": "array", "maxItems": 20, "items": { "type": "string", "minLength": 1, "maxLength": 1000 }, "description": "Frozen observable checks Root will independently apply. Opus never owns or modifies a Root-authored gate." },
            "task_tags": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 80 }, "description": "Use 2–5 free-form learning tags including domain tags and exactly one pass tag for new routed calls: opus-produce, opus-challenge, or independent-opinion. Add sol-opus-fuse only with independent-opinion when Root will synthesize substantive independent views. Contradictory pass tags fail closed. Add public-web or independent-sources only when public web access is explicitly safe and useful." },
            "session_id": { "type": "string", "format": "uuid", "description": "Resume the prior Opus session. The explicit phase distinguishes understanding, execution and correction; session reuse alone does not imply correction. Its filesystem boundary and isolated worktree cannot be changed." },
            "cwd": { "type": "string", "description": "Existing absolute source working directory. Required for new read-only or isolated-worktree delegations." },
            "filesystem_access": { "type": "string", "enum": ["none", "read-only", "isolated-worktree"], "description": "Defaults to none for a new session and inherits on revision. isolated-worktree snapshots the current Git HEAD plus tracked diff and nonignored untracked files; the source workspace is never edited." },
            "claude_workflow": { "type": "string", "enum": ["none", "code-review", "security-review", "simplify", "verify", "dataviz", "deep-research"], "description": "Allowlisted built-in workflow. simplify, verify, and code-review with fixes require isolated-worktree. deep-research must be chosen explicitly for broad research." },
            "apply_workflow_fixes": { "type": "boolean", "description": "Only valid with code-review; invokes /code-review --fix and therefore requires isolated-worktree." },
            "fanout": { "type": "string", "enum": ["none", "small"], "description": "small allows at most four Opus subagents total and two concurrently. code-review and deep-research select bounded small fan-out automatically." },
            "effort": { "type": "string", "enum": ["auto", "low", "medium", "high", "xhigh", "max"], "description": "Explicit medium, high, xhigh, or max runs exactly as requested; low is refused, and max requires an explicit user request. Auto uses medium for light work, high normally, or xhigh for complex work and never reaches max; prepared continuations and corrections preserve their frozen effort." },
            "timeout_seconds": { "type": "integer", "minimum": 30, "maximum": 43200, "default": 14400, "description": "Hard local timeout for this Claude Code turn. A client wait/disconnect never permits another invocation; retrieve the original job. Conflicting or unreadable terminal results stop delivery, preserve evidence and require Root investigation without automatic retry." },
            "phase": { "type": "string", "enum": prepared::PHASES, "description": "Explicit delegation phase bound to prepared_delegation. understanding returns only an UnderstandingReceipt and must leave the worktree unchanged. New compiled Briefs require the exact versioned five-point decision_frame extension; historical unmarked envelopes retain their old receipt shape. Use prepared-aware validation; framing never replaces oracle coverage or Root acceptance. execution and correction require an accepted understanding receipt digest. Omit phase and prepared_delegation together for a legacy call." },
            "prepared_delegation": { "type": "object", "description": "Selection and model/effort hypotheses never qualify a route; Root freezes quality and checks the author laboratory for any independent reviewer using the same route-manifest registry snapshot. The exact PreparedDelegation object produced by the learning cycle, including its resolved_packet.execution_binding with source_epoch, skills digests and writable_paths. Optional execution_policy=edit_only_v1 and workplace bind native tools, protected reads and mechanical snapshot prerequisites; failed readiness refuses before the model, and successful readiness returns a private evidence_path. Readiness is not semantic understanding or Root acceptance. Optional self_check freezes a controller-run cargo recipe (fmt, check, clippy or test; at most 4 steps) that runs after execution or correction output under sandbox-exec without network; the result's self_check reports passed, failed or not_run with private step logs, is null without a recipe, never turns a delivery into an error and is not acceptance. correction auto_once is refused until implemented. Required with phase, refused without it, and never repaired by the bridge." },
        }),
        &["task"],
    )
}

fn feedback_schema() -> Value {
    object_schema(
        json!({
            "delegation_id": { "type": "string", "format": "uuid", "description": "The delegation_id returned by run_claude_task." },
            "outcome": { "type": "string", "enum": ["accepted", "revised", "rejected"], "description": "accepted means no substantive correction; revised means usable only after correction; rejected means Root did not use it." },
            "score": { "type": "integer", "minimum": 1, "maximum": 5, "description": "Root's evidence-based quality score from 1 to 5." },
            "task_tags": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 80 }, "description": "Optional corrected or refined domain tags. Preserve the delegation's pass and fuse telemetry tags; omit this field to inherit all original tags." },
            "revision_count": { "type": "integer", "minimum": 0, "maximum": 20, "default": 0, "description": "Number of substantive Opus correction turns required." },
            "strengths": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 500 }, "description": "Specific, observable strengths in Root's own words." },
            "weaknesses": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 500 }, "description": "Specific, observable misses in Root's own words." },
            "prompt_lessons": { "type": "array", "maxItems": 12, "items": { "type": "string", "minLength": 1, "maxLength": 500 }, "description": "How future comparable briefs should be formulated." },
            "notes": { "type": "string", "maxLength": 2000, "description": "Compact review note; never include the full task or answer." },
            "cause": { "type": "string", "enum": ["worker", "brief", "source", "validator", "environment"], "description": "Root's attribution of the observed failure. A brief, source, validator or environment defect is not scored as a worker defect." },
            "mutation_evidence": {
                "type": "object",
                "description": "Root's own mutation probe for a money-affecting behaviour. The bridge derives the verdict: a missing, unbound, unrelated or non-compiling mutant never counts as a behavioural regression pass. The requested identity and the executed identity are cross-checked, so a compile flag alone proves nothing.",
                "properties": {
                    "oracle_id": { "type": "string", "minLength": 1, "maxLength": 200, "description": "Root-owned oracle the mutation must be caught by." },
                    "target": { "type": "string", "minLength": 1, "maxLength": 400, "description": "Exact requested target, such as a source path plus symbol." },
                    "baseline_source_digest": { "type": "string", "minLength": 1, "maxLength": 200, "description": "Digest of that target before mutation. Required for a verified probe." },
                    "mutant_target": { "type": "string", "minLength": 1, "maxLength": 400, "description": "Target identity actually mutated. It must equal target to count." },
                    "mutant_source_digest": { "type": "string", "minLength": 1, "maxLength": 200, "description": "Digest of the mutated source actually built. Equal to the baseline means nothing was mutated." },
                    "compiled": { "type": "boolean", "description": "The mutant compiled. False means no behaviour was exercised." },
                    "failing_assertion": { "type": "string", "minLength": 1, "maxLength": 400, "description": "Named behavioural assertion that failed on the compiled mutant, not a runner exit status." },
                    "failing_oracle_id": { "type": "string", "minLength": 1, "maxLength": 200, "description": "Oracle that failing assertion belongs to. It must equal oracle_id to count." },
                },
                "required": ["oracle_id", "target", "compiled"],
                "additionalProperties": false,
            },
        }),
        &["delegation_id", "outcome", "score"],
    )
}

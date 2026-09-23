//! Section B of the reliable cycle: `scalens.job-recovery.v1` on top of
//! `scalens.execution.v1`.
//!
//! One controlled provider runs through the real execution application and
//! through the one durable job lifecycle, so its preflight and call counts show
//! exactly when the external effect happens. Submission publication is checked
//! at every crash window between its durable writes: a reserved intent is
//! finished under its own identity and admission evidence, a published key
//! never recreates or substitutes its job, and no replay repeats an effect.
//!
//! The controlled provider is a Rust adapter handed to
//! `ExecutionService::with_provider`. It is test evidence, never live route
//! qualification. The detached worker `jobs::start` launches is this test
//! binary, which refuses the worker flags and exits, so every dispatch below is
//! made explicitly.

use std::cell::{Cell, RefCell};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use fs2::FileExt;
use serde_json::{Map, Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::profile::{ProfileStore, StoredEvent};
use session_command_center_preview::storage::{
    CacheBudget, DEFAULT_DISK_RESERVE_BYTES, DEFAULT_JOB_HEADROOM_BYTES, plan,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const JOB: &str = "11111111-1111-4111-8111-111111111111";
const DELIVERED: &str = "Controlled delivery for Root's review.";
const OWNER_LOST: &str =
    "Worker exited without a terminal receipt. Execution is not automatically repeated.";
/// An admission time no fresh clock produces, so a reconstruction that stamps
/// its own time is visible.
const RESERVED_AT: &str = "2026-09-20T08:15:30.123456789+00:00";
/// Below the ordinary 90 percent subscription reserve.
const ORDINARY_USAGE: f64 = 12.5;
/// Above it.
const RESERVED_USAGE: f64 = 95.0;

// ---------------------------------------------------------------- provider --

/// How often the application reached each provider operation.
#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    call: Rc<Cell<u32>>,
}

impl Calls {
    fn observed(&self) -> (u32, u32) {
        (self.preflight.get(), self.call.get())
    }
}

/// What the controlled call does once it was initiated.
enum Reply {
    Deliver,
    Fail(BridgeError),
    Panic,
}

struct Controlled {
    calls: Calls,
    utilization: f64,
    reply: Reply,
}

fn usage(utilization: f64) -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization,
        resets_at: None,
    };
    SubscriptionUsageSnapshot {
        checked_at: "2026-09-22T10:00:00Z".into(),
        source: "controlled-test-provider".into(),
        billing_mode: "claude.ai_subscription".into(),
        subscription_type: "max".into(),
        subscription_confirmed: true,
        five_hour: window.clone(),
        seven_day: window,
        seven_day_opus: None,
        seven_day_models: Default::default(),
        extra_usage: ExtraUsage {
            enabled: false,
            utilization: None,
            monthly_limit: None,
            used_credits: None,
        },
        maximum_relevant_utilization: utilization,
    }
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "2.1.278 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: "claude-opus-5-5".into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: usage(self.utilization),
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.call.set(self.calls.call.get() + 1);
        match &self.reply {
            Reply::Deliver => Ok(ClaudeResponse {
                result: DELIVERED.into(),
                session_id: request.session_id.clone(),
                actual_models: vec![request.model.clone()],
                model_usage: Map::new(),
                duration_ms: Some(1200.0),
                duration_api_ms: Some(900.0),
                total_cost_usd_estimate: Some(0.12),
                usage: object(&json!({"input_tokens": 41, "output_tokens": 19})),
                subscription_usage: preflight.subscription_usage.clone(),
                subagent_count: 0,
                max_concurrent_subagents: 0,
                permission_denial_count: 0,
            }),
            Reply::Fail(error) => Err(error.clone()),
            Reply::Panic => panic!("the controlled call failed after it was initiated"),
        }
    }
}

/// The real application with the controlled provider, constructed exactly as
/// the production executor of a durable job constructs its own.
fn execute(
    state: &Path,
    calls: &Calls,
    utilization: f64,
    reply: Reply,
    arguments: &Map<String, Value>,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        utilization,
        reply,
    };
    let mut service = ExecutionService::with_provider(store, provider);
    service.execute(arguments)
}

/// The executor of work that must never be dispatched again.
fn must_not_run(invoked: &Cell<u32>) -> Result<Value, BridgeError> {
    invoked.set(invoked.get() + 1);
    Err(BridgeError::internal("settled work reached its executor"))
}

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn object(value: &Value) -> Map<String, Value> {
    value.as_object().expect("object").clone()
}

/// A legacy delegation without filesystem access: every application check
/// runs, and no checkout or worktree is involved.
fn delegation(task: &str) -> Value {
    json!({"task": task, "model": "claude-opus-5-5"})
}

/// The digest of the exact submitted argument bytes, computed independently.
fn request_digest(arguments: &Value) -> String {
    let bytes = serde_json::to_vec(arguments).expect("argument bytes");
    hex::encode(Sha256::digest(bytes))
}

fn index_path(state: &Path, key: &str) -> PathBuf {
    let key = hex::encode(Sha256::digest(key.as_bytes()));
    state.join("jobs").join(format!("key-{key}.json"))
}

fn record_path(state: &Path, id: &str) -> PathBuf {
    state.join("jobs").join(format!("{id}.json"))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .expect("file name")
        .to_string_lossy()
        .into_owned()
}

fn read_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("durable bytes")
}

fn stored(path: &Path) -> Value {
    serde_json::from_slice(&read_bytes(path)).expect("durable JSON")
}

fn write_value(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().expect("parent")).expect("job directory");
    fs::write(path, serde_json::to_vec(value).expect("bytes")).expect("fixture");
}

/// Every job record and key index, so an invented record or index is visible.
fn json_files(state: &Path) -> Vec<String> {
    let entries = match fs::read_dir(state.join("jobs")) {
        Ok(entries) => entries,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(cause) => panic!("job directory: {cause}"),
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.expect("job entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json") && !name.ends_with(".heartbeat.json"))
        .collect();
    names.sort();
    names
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn job_id(started: &Value) -> String {
    started["job_id"].as_str().expect("job id").to_owned()
}

fn journal(state: &Path) -> Vec<StoredEvent> {
    ProfileStore::new(state).read_events().expect("journal")
}

/// Admission needs the default reserve free on the state volume.
fn assert_default_reserve_free(state: &Path) {
    let survey = plan(state, None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "this regression needs the default reserve free on the test volume, observed {free} bytes"
    );
}

/// An admission proof P that no fresh admission produces.
fn reserved_proof() -> Value {
    json!({
        "schema": 1,
        "kind": "admission_pruning_checkpoint",
        "decision": "admit",
        "block_reasons": [],
        "source_scope": "no_project",
        "free_disk_bytes": 987_654_321_u64,
        "fixture_marker": "reserved proof P, never produced by a fresh admission",
    })
}

/// A schema 2 submission index, written out field by field.
fn key_index(
    submission_state: &str,
    job_id: &str,
    digest: &str,
    created_at: &Value,
    cache_admission: &Value,
) -> Value {
    json!({
        "schema": 2,
        "submission_state": submission_state,
        "job_id": job_id,
        "request_digest": digest,
        "created_at": created_at,
        "cache_admission": cache_admission,
    })
}

// ------------------------------------------------------------ provider seam --

/// The real application reaches the controlled provider exactly once for a
/// checked delegation and records the attempt it reported. A malformed or
/// guard-refused delegation never reaches the call, and a refusal decided
/// before preflight never reaches preflight either.
#[test]
fn the_real_application_reaches_the_controlled_provider_once_or_not_at_all() {
    let state = temporary();
    let calls = Calls::default();
    let arguments = object(&delegation("controlled delivery"));
    let delivered = execute(
        state.path(),
        &calls,
        ORDINARY_USAGE,
        Reply::Deliver,
        &arguments,
    )
    .expect("a checked delegation is delivered");
    assert_eq!(calls.observed(), (1, 1));
    assert_eq!(delivered["ok"], true);
    assert_eq!(delivered["result"], DELIVERED);
    assert_eq!(delivered["billing_mode"], "claude.ai_subscription");
    let attempts = journal(state.path());
    let [StoredEvent::Delegation(attempt)] = attempts.as_slice() else {
        panic!("expected one recorded attempt, found {attempts:?}");
    };
    assert_eq!(json!(attempt.delegation_id), delivered["delegation_id"]);
    assert!(attempt.rejection.is_none());
    assert_eq!(attempt.list_price_estimate_usd, Some(0.12));

    let refusals = [
        (
            "an invalid prepared envelope",
            json!({
                "task": "refused",
                "phase": "understanding",
                "prepared_delegation": {"not": "a prepared envelope"},
            }),
            ORDINARY_USAGE,
            "prepared_delegation_invalid",
            (0, 0),
        ),
        (
            "a model outside the exact pins",
            json!({"task": "refused", "model": "claude-sonnet-5"}),
            ORDINARY_USAGE,
            "model_not_allowed",
            (0, 0),
        ),
        (
            "an unrecorded session",
            json!({"task": "refused", "session_id": "33333333-3333-4333-8333-333333333333"}),
            ORDINARY_USAGE,
            "session_not_recorded",
            (0, 0),
        ),
        (
            "the subscription quota reserve",
            delegation("refused"),
            RESERVED_USAGE,
            "subscription_quota_reserve",
            (1, 0),
        ),
    ];
    for (label, arguments, utilization, code, expected) in refusals {
        let state = temporary();
        let calls = Calls::default();
        let arguments = object(&arguments);
        let refusal = execute(
            state.path(),
            &calls,
            utilization,
            Reply::Deliver,
            &arguments,
        )
        .expect_err(label);
        assert_eq!(refusal.code, code, "{label}");
        assert_eq!(calls.observed(), expected, "{label}");
        assert!(
            journal(state.path()).is_empty(),
            "{label}: an attempt was recorded without a call"
        );
    }
}

/// The default constructor keeps the guarded Claude route. With no Claude Code
/// installed, the production worker refuses at its real preflight: the job
/// fails durably with that refusal and no attempt exists. A constructor that
/// fell back to anything unchecked would deliver or fail differently here.
#[test]
fn the_default_path_keeps_the_guarded_claude_preflight() {
    let state = temporary();
    let home = temporary();
    let path = record_path(state.path(), JOB);
    write_value(
        &path,
        &json!({
            "schema": 1,
            "job_id": JOB,
            "status": "queued",
            "created_at": "2026-09-22T10:00:00Z",
            "arguments": delegation("the default route"),
        }),
    );

    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "job-run", "--state-dir"])
        .arg(state.path())
        .args(["--job-id", JOB])
        .env_clear()
        .env("HOME", home.path())
        .current_dir(home.path())
        .output()
        .expect("scalens");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let failed = stored(&path);
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error"]["code"], "claude_not_installed");
    assert!(
        journal(state.path()).is_empty(),
        "an attempt was recorded without a provider call"
    );
}

/// No transport reaches the controlled seam: only Rust code can hand the
/// application another provider.
#[test]
fn no_transport_selects_a_controlled_provider() {
    for (name, source) in [
        ("mcp", include_str!("../src/opus/mcp.rs")),
        ("cli", include_str!("../src/cli.rs")),
        ("jobs", include_str!("../src/opus/jobs.rs")),
    ] {
        assert!(
            !source.contains("with_provider"),
            "{name} selects an execution provider"
        );
    }
}

// -------------------------------------------------------- durable lifecycle --

/// The job is durably claimed before the executor runs, the real application
/// calls the controlled provider once, and every later run, production run and
/// key replay leaves the delivered record byte for byte and calls nothing.
#[test]
fn a_delivered_job_is_claimed_before_its_call_and_never_called_again() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let key = "controlled-delivery";
    let submission = delegation("durable controlled delivery");
    let started = jobs::start(state.path(), key, submission.clone()).expect("admitted");
    let id = job_id(&started);
    let path = record_path(state.path(), &id);

    let calls = Calls::default();
    let observed = RefCell::new(None);
    jobs::run_with_executor(state.path(), &id, |arguments: &Map<String, Value>| {
        // What the executor itself sees before its only call.
        *observed.borrow_mut() = Some((stored(&path), Value::Object(arguments.clone())));
        execute(
            state.path(),
            &calls,
            ORDINARY_USAGE,
            Reply::Deliver,
            arguments,
        )
    })
    .expect("the delivery is recorded");
    let (claimed, received) = observed.into_inner().expect("the executor ran");
    assert_eq!(claimed["status"], "running");
    assert_eq!(claimed["worker_pid"], json!(std::process::id()));
    assert!(claimed["started_at"].is_string());
    assert!(claimed.get("finished_at").is_none());
    assert_eq!(received, submission);
    assert_eq!(calls.observed(), (1, 1));

    let completed = stored(&path);
    assert_eq!(completed["status"], "completed");
    assert_eq!(completed["result"]["result"], DELIVERED);
    assert_eq!(completed["created_at"], started["created_at"]);
    assert_eq!(completed["cache_admission"], started["cache_admission"]);

    let settled = read_bytes(&path);
    let files = json_files(state.path());
    let invoked = Cell::new(0);
    let refuse = |_: &Map<String, Value>| must_not_run(&invoked);
    jobs::run_with_executor(state.path(), &id, refuse).expect("replay");
    jobs::run(state.path(), &id).expect("production replay");
    let replayed = jobs::start(state.path(), key, submission).expect("key replay");
    assert_eq!(invoked.get(), 0, "a delivered job reached its executor");
    assert_eq!(calls.observed(), (1, 1), "a replay reached the provider");
    assert_eq!(replayed["job_id"], json!(id));
    assert_eq!(replayed["status"], "completed");
    assert_eq!(read_bytes(&path), settled, "the job was rewritten");
    assert_eq!(json_files(state.path()), files);
}

/// A failure after the call keeps its error and the cost the harness observed,
/// a panic is a durable failure that invents no cost, and a guard refusal after
/// preflight never reaches the call. None of them is ever invoked again.
#[test]
fn a_failed_refused_or_panicked_attempt_is_durable_and_never_repeated() {
    let observed_cost = json!({
        "actual_models": ["claude-opus-5-5"],
        "duration_ms": 4200.0,
        "list_price_estimate_usd": 0.42,
        "token_usage": {"input_tokens": 812, "output_tokens": 44},
    });
    let failure = BridgeError::with_detail_values(
        "claude_request_failed",
        "Claude Code exited after the call was initiated.",
        "Inspect Claude Code status.",
        [("observed_cost", observed_cost.clone())],
    );
    let cases = [
        (
            "provider-failure",
            ORDINARY_USAGE,
            Reply::Fail(failure),
            (1, 1),
        ),
        ("provider-panic", ORDINARY_USAGE, Reply::Panic, (1, 1)),
        ("quota-reserve", RESERVED_USAGE, Reply::Deliver, (1, 0)),
    ];
    for (label, utilization, reply, expected) in cases {
        let state = temporary();
        assert_default_reserve_free(state.path());
        let submission = delegation(label);
        let started = jobs::start(state.path(), label, submission.clone()).expect("admitted");
        let id = job_id(&started);
        let path = record_path(state.path(), &id);
        let calls = Calls::default();
        jobs::run_with_executor(state.path(), &id, |arguments: &Map<String, Value>| {
            execute(state.path(), &calls, utilization, reply, arguments)
        })
        .expect("the outcome is recorded");
        assert_eq!(calls.observed(), expected, "{label}");

        let failed = stored(&path);
        assert_eq!(failed["status"], "failed", "{label}");
        assert!(failed["finished_at"].is_string(), "{label}");
        assert_eq!(failed["arguments"], submission, "{label}");
        let error = &failed["error"];
        let attempts = journal(state.path());
        match label {
            "provider-failure" => {
                assert_eq!(error["code"], "claude_request_failed");
                assert_eq!(
                    error["details"]["rejection_stage"],
                    "provider_call_after_initiation"
                );
                assert_eq!(error["details"]["attempt_cost_recorded"], true);
                assert_eq!(error["details"]["observed_cost"], observed_cost);
                let [StoredEvent::Delegation(attempt)] = attempts.as_slice() else {
                    panic!("expected one recorded attempt, found {attempts:?}");
                };
                let rejection = attempt.rejection.as_ref().expect("rejected attempt");
                assert_eq!(rejection.code, "claude_request_failed");
                assert_eq!(attempt.list_price_estimate_usd, Some(0.42));
                assert_eq!(
                    attempt.token_usage.as_ref(),
                    observed_cost["token_usage"].as_object()
                );
            }
            "provider-panic" => {
                assert_eq!(error["code"], "internal_error");
                assert!(
                    error["message"]
                        .as_str()
                        .is_some_and(|message| message.contains("not retried")),
                    "{error}"
                );
                // Nothing reported a cost, so none is invented.
                assert!(attempts.is_empty(), "{attempts:?}");
            }
            _ => {
                assert_eq!(error["code"], "subscription_quota_reserve");
                assert!(attempts.is_empty(), "{attempts:?}");
            }
        }

        let settled = read_bytes(&path);
        let files = json_files(state.path());
        let invoked = Cell::new(0);
        let refuse = |_: &Map<String, Value>| must_not_run(&invoked);
        jobs::run_with_executor(state.path(), &id, refuse).expect("replay");
        jobs::run(state.path(), &id).expect("production replay");
        let replayed = jobs::start(state.path(), label, submission).expect("key replay");
        assert_eq!(invoked.get(), 0, "{label}");
        assert_eq!(calls.observed(), expected, "{label}");
        assert_eq!(replayed["job_id"], json!(id), "{label}");
        assert_eq!(replayed["status"], "failed", "{label}");
        assert_eq!(read_bytes(&path), settled, "{label}");
        assert_eq!(json_files(state.path()), files, "{label}");
        let backlog = jobs::failure_backlog(state.path()).expect("failure backlog");
        let entry = backlog["failures"]
            .as_array()
            .expect("failures")
            .iter()
            .find(|entry| entry["job_id"] == json!(id))
            .expect("the failure is visible to Root");
        assert_eq!(entry["status"], "failed", "{label}");
    }
}

/// The call returned and the worker died before its terminal receipt. While
/// the worker lease is held nothing moves and nothing runs. Once capturing the
/// lease proves the owner gone, the job is interrupted with its evidence intact,
/// and no run, production run or key replay ever invokes it again.
#[test]
fn an_owner_lost_after_its_call_stays_interrupted_and_is_never_repeated() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let key = "owner-lost";
    let submission = delegation("owner lost after the call");
    let started = jobs::start(state.path(), key, submission.clone()).expect("admitted");
    let id = job_id(&started);
    let path = record_path(state.path(), &id);

    let calls = Calls::default();
    let left_behind = RefCell::new(Vec::new());
    jobs::run_with_executor(state.path(), &id, |arguments: &Map<String, Value>| {
        let result = execute(
            state.path(),
            &calls,
            ORDINARY_USAGE,
            Reply::Deliver,
            arguments,
        );
        // The worker dies here: this is the record it leaves behind.
        *left_behind.borrow_mut() = read_bytes(&path);
        result
    })
    .expect("run");
    assert_eq!(calls.observed(), (1, 1));
    fs::write(&path, left_behind.into_inner()).expect("the crash window");
    let running = stored(&path);
    assert_eq!(running["status"], "running");
    assert_eq!(running["worker_pid"], json!(std::process::id()));
    assert!(running.get("finished_at").is_none());
    let crashed = read_bytes(&path);
    // The observed attempt stays recorded.
    assert_eq!(journal(state.path()).len(), 1);

    let lease = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("worker.lock"))
        .expect("worker lease file");
    lease
        .try_lock_exclusive()
        .expect("the fixture owns the worker lease");
    let owned = jobs::get(state.path(), &id).expect("an owned job is retrieved");
    assert_eq!(owned["status"], "running");
    let invoked = Cell::new(0);
    let refuse = |_: &Map<String, Value>| must_not_run(&invoked);
    let busy = jobs::run_with_executor(state.path(), &id, refuse).expect_err("busy");
    assert_eq!(busy.code, "job_busy");
    assert_eq!(read_bytes(&path), crashed, "an owned job was rewritten");
    drop(lease);

    let recovered = jobs::get(state.path(), &id).expect("a lost owner is recovered");
    assert_eq!(recovered["status"], "interrupted");
    assert_eq!(recovered["error"], OWNER_LOST);
    assert!(recovered.get("finished_at").is_none());
    let persisted = stored(&path);
    assert_eq!(persisted["worker_pid"], running["worker_pid"]);
    assert_eq!(persisted["started_at"], running["started_at"]);
    assert_eq!(persisted["created_at"], started["created_at"]);
    assert_eq!(persisted["cache_admission"], started["cache_admission"]);
    assert_eq!(persisted["arguments"], submission);

    let settled = read_bytes(&path);
    jobs::run_with_executor(state.path(), &id, refuse).expect("replay");
    jobs::run(state.path(), &id).expect("production replay");
    let replayed = jobs::start(state.path(), key, submission).expect("key replay");
    assert_eq!(invoked.get(), 0, "unknown work reached its executor");
    assert_eq!(calls.observed(), (1, 1), "unknown work was called again");
    assert_eq!(replayed["job_id"], json!(id));
    assert_eq!(replayed["status"], "interrupted");
    assert_eq!(read_bytes(&path), settled, "a settled job was rewritten");
    let backlog = jobs::failure_backlog(state.path()).expect("failure backlog");
    let entry = backlog["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .find(|entry| entry["job_id"] == json!(id))
        .expect("the interruption is visible to Root");
    assert_eq!(entry["status"], "interrupted");
}

// ------------------------------------------------------ submission recovery --

/// Crash after the reserved intent, before its job record. The same request
/// finishes that publication under the reserved job identity, carrying the
/// original admission time T and proof P byte for byte, without admitting it
/// again. Changed arguments conflict and change nothing. The finished job is
/// then published: a replay is retrieval, and the next real consumer runs it
/// exactly once.
#[test]
fn a_reserved_intent_is_finished_under_its_own_identity_and_admission_evidence() {
    let state = temporary();
    let key = "reserved-before-record";
    let submission = delegation("reserved before its record");
    let digest = request_digest(&submission);
    let proof = reserved_proof();
    let index = index_path(state.path(), key);
    let reserved = key_index("reserved", JOB, &digest, &json!(RESERVED_AT), &proof);
    write_value(&index, &reserved);

    let before = read_bytes(&index);
    let changed = delegation("different work under the same key");
    let conflict = jobs::start(state.path(), key, changed).expect_err("a changed request");
    assert_eq!(conflict.code, "request_key_conflict");
    assert_eq!(read_bytes(&index), before);
    assert_eq!(json_files(state.path()), vec![file_name(&index)]);

    let finished = jobs::start(state.path(), key, submission.clone()).expect("finished");
    assert_eq!(finished["job_id"], JOB, "a new job identity was assigned");
    assert_eq!(finished["status"], "queued");
    assert_eq!(finished["created_at"], RESERVED_AT);
    assert_eq!(finished["cache_admission"], proof, "admission ran again");
    let path = record_path(state.path(), JOB);
    let record = stored(&path);
    assert_eq!(record["created_at"], RESERVED_AT);
    let recorded_proof = serde_json::to_vec(&record["cache_admission"]).expect("bytes");
    assert_eq!(recorded_proof, serde_json::to_vec(&proof).expect("bytes"));
    assert_eq!(record["request_digest"], digest);
    assert_eq!(record["arguments"], submission);
    let ready = key_index("ready", JOB, &digest, &json!(RESERVED_AT), &proof);
    assert_eq!(stored(&index), ready);
    let expected = sorted(vec![format!("{JOB}.json"), file_name(&index)]);
    assert_eq!(json_files(state.path()), expected);

    let published = read_bytes(&path);
    let ready_bytes = read_bytes(&index);
    let replayed = jobs::start(state.path(), key, submission.clone()).expect("replay");
    assert_eq!(replayed["job_id"], JOB);
    assert_eq!(read_bytes(&path), published, "the job was rewritten");
    assert_eq!(read_bytes(&index), ready_bytes, "the index was rewritten");

    let calls = Calls::default();
    jobs::run_with_executor(state.path(), JOB, |arguments: &Map<String, Value>| {
        execute(
            state.path(),
            &calls,
            ORDINARY_USAGE,
            Reply::Deliver,
            arguments,
        )
    })
    .expect("run");
    assert_eq!(calls.observed(), (1, 1));
    let completed = stored(&path);
    assert_eq!(completed["status"], "completed");
    assert_eq!(completed["created_at"], RESERVED_AT);
    assert_eq!(completed["cache_admission"], proof);
}

/// A fresh publication writes one index of exactly six fields bound to its
/// record. Crash after the record, before the index is ready: the same request
/// adopts that exact queued record unchanged. A record that disagrees with the
/// reservation in request, time, proof or state is never adopted, replaced or
/// rewritten.
#[test]
fn a_reserved_intent_adopts_only_its_own_queued_record() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let key = "reserved-after-record";
    let submission = delegation("reserved after its record");
    let started = jobs::start(state.path(), key, submission.clone()).expect("admitted");
    let id = job_id(&started);
    let path = record_path(state.path(), &id);
    let index = index_path(state.path(), key);
    let record = stored(&path);
    let digest = request_digest(&submission);
    let (created_at, proof) = (&record["created_at"], &record["cache_admission"]);

    let published = stored(&index);
    let ready = key_index("ready", &id, &digest, created_at, proof);
    assert_eq!(published, ready);
    assert_eq!(proof["decision"], "admit");
    assert_eq!(&started["created_at"], created_at);

    let reserved = key_index("reserved", &id, &digest, created_at, proof);
    write_value(&index, &reserved);
    let record_bytes = read_bytes(&path);
    let finished = jobs::start(state.path(), key, submission.clone()).expect("adopted");
    assert_eq!(finished["job_id"], json!(id));
    assert_eq!(finished["status"], "queued");
    assert_eq!(read_bytes(&path), record_bytes, "the record was rewritten");
    assert_eq!(stored(&index), published);
    assert_eq!(json_files(state.path()).len(), 2);

    let mismatches = [
        (
            "another admission time",
            "created_at",
            json!("2026-09-21T00:00:00+00:00"),
        ),
        (
            "another admission proof",
            "cache_admission",
            json!({"decision": "admit", "fixture_marker": "another proof"}),
        ),
        (
            "another request digest",
            "request_digest",
            json!("0".repeat(64)),
        ),
        (
            "arguments under the same digest",
            "arguments",
            delegation("other arguments"),
        ),
        ("a claimed record", "status", json!("running")),
        (
            "an unreadable state",
            "status",
            json!("publishing_from_the_future"),
        ),
    ];
    for (label, field, value) in mismatches {
        let mut changed = record.clone();
        changed[field] = value;
        write_value(&path, &changed);
        write_value(&index, &reserved);
        let record_before = read_bytes(&path);
        let index_before = read_bytes(&index);
        let files = json_files(state.path());

        let refused = jobs::start(state.path(), key, submission.clone()).expect_err(label);

        if label == "an unreadable state" {
            assert_eq!(refused.code, "job_record_invalid", "{label}");
        }
        assert_eq!(read_bytes(&path), record_before, "{label}");
        assert_eq!(read_bytes(&index), index_before, "{label}");
        assert_eq!(json_files(state.path()), files, "{label}");
    }
}

/// A reserved intent whose admission time or proof is missing or malformed,
/// or an index of any other shape, is refused as it stands: no job record is
/// written, nothing is admitted and the index keeps its bytes.
#[test]
fn a_reserved_intent_without_its_admission_evidence_is_refused_unchanged() {
    let submission = delegation("reserved without evidence");
    let digest = request_digest(&submission);
    let proof = reserved_proof();
    let valid = key_index("reserved", JOB, &digest, &json!(RESERVED_AT), &proof);
    let with = |field: &str, value: Value| {
        let mut index = valid.clone();
        index[field] = value;
        index
    };
    let without = |field: &str| {
        let mut index = valid.clone();
        index.as_object_mut().expect("index object").remove(field);
        index
    };
    let cases = [
        with("created_at", json!("yesterday")),
        with("created_at", json!(1_758_000_000)),
        with("cache_admission", json!({"decision": "block"})),
        with("cache_admission", json!("admit")),
        with("cache_admission", Value::Null),
        with("submission_state", json!("publishing")),
        with("schema", json!(3)),
        with("job_id", json!("not-a-job")),
        with("note", json!("an unknown field")),
        without("created_at"),
        without("cache_admission"),
        without("schema"),
        json!([valid.clone()]),
    ];

    for index_value in cases {
        let state = temporary();
        let key = "reserved-without-evidence";
        let index = index_path(state.path(), key);
        write_value(&index, &index_value);
        let before = read_bytes(&index);

        let refused = jobs::start(state.path(), key, submission.clone());

        assert!(refused.is_err(), "{index_value}: {refused:?}");
        assert_eq!(read_bytes(&index), before, "{index_value}");
        assert_eq!(
            json_files(state.path()),
            vec![file_name(&index)],
            "{index_value}"
        );
    }
}

/// A published key never recreates or substitutes its job. A ready index whose
/// job records another request is refused, and one whose job is missing is
/// refused: nothing distinguishes a deletion after execution from incomplete
/// storage. The historical two-field index keeps exactly that meaning and is
/// never rewritten.
#[test]
fn a_published_key_never_recreates_or_substitutes_its_job() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let key = "published";
    let submission = delegation("published work");
    let started = jobs::start(state.path(), key, submission.clone()).expect("admitted");
    let id = job_id(&started);
    let path = record_path(state.path(), &id);
    let index = index_path(state.path(), key);
    let record = stored(&path);

    let repeated = jobs::start(state.path(), key, submission.clone()).expect("replay");
    assert_eq!(repeated["job_id"], json!(id));
    assert_eq!(json_files(state.path()).len(), 2);

    for (field, value) in [
        ("request_digest", json!("0".repeat(64))),
        ("arguments", delegation("other arguments")),
    ] {
        let mut changed = record.clone();
        changed[field] = value;
        write_value(&path, &changed);
        let record_before = read_bytes(&path);
        let index_before = read_bytes(&index);

        let refused = jobs::start(state.path(), key, submission.clone());

        assert!(refused.is_err(), "{field}: {refused:?}");
        assert_eq!(read_bytes(&path), record_before, "{field}");
        assert_eq!(read_bytes(&index), index_before, "{field}");
        assert_eq!(json_files(state.path()).len(), 2, "{field}");
    }

    fs::remove_file(&path).expect("the job is gone");
    let before = read_bytes(&index);
    let refused = jobs::start(state.path(), key, submission);
    assert!(refused.is_err(), "recreated: {refused:?}");
    assert_eq!(read_bytes(&index), before);
    assert_eq!(json_files(state.path()), vec![file_name(&index)]);

    // The historical two-field index.
    let state = temporary();
    let key = "historical-index";
    let submission = delegation("historical submission");
    let digest = request_digest(&submission);
    let index = index_path(state.path(), key);
    write_value(&index, &json!({"job_id": JOB, "request_digest": digest}));
    let before = read_bytes(&index);
    let refused = jobs::start(state.path(), key, submission.clone());
    assert!(refused.is_err(), "recreated: {refused:?}");
    assert_eq!(read_bytes(&index), before);
    assert_eq!(json_files(state.path()), vec![file_name(&index)]);

    let path = record_path(state.path(), JOB);
    write_value(
        &path,
        &json!({
            "schema": 1,
            "job_id": JOB,
            "status": "completed",
            "created_at": "2026-09-01T10:00:00Z",
            "request_digest": digest,
            "arguments": submission,
            "result": {"ok": true},
        }),
    );
    let record_before = read_bytes(&path);
    let retrieved = jobs::start(state.path(), key, submission).expect("retrieval");
    assert_eq!(retrieved["job_id"], JOB);
    assert_eq!(retrieved["status"], "completed");
    let changed = delegation("different work");
    let conflict = jobs::start(state.path(), key, changed).expect_err("a conflict");
    assert_eq!(conflict.code, "request_key_conflict");
    assert_eq!(read_bytes(&path), record_before);
    assert_eq!(read_bytes(&index), before, "the index was rewritten");
}

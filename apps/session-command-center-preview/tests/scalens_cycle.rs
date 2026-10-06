//! `scalens cycle`: one prepared Opus delegation as one durable command
//! sequence.
//!
//! Every case runs the real library against a real small Git checkout, a
//! temporary bridge state and a temporary learning state. Nothing reaches a
//! model: the detached launcher of a job re-executes this test binary, which
//! refuses the `opus job-run` arguments and exits, so every dispatched job
//! stays queued until a case drives it through the real execution application
//! with a controlled provider. The provider's call count shows whether
//! anything reached the model. The CLI cases cover only paths that dispatch
//! nothing.

use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::rc::Rc;
use std::time::Duration;

#[path = "fixtures/fake_harness.rs"]
mod fake_harness;

use fake_harness::{ClaudeExtras, NativeCli, claude_responses, claude_version};
use serde_json::{Map, Value, json};
#[path = "fixtures/decision_frame.rs"]
mod decision_frame;
use session_command_center_preview::brief::{self, lint};
use session_command_center_preview::cycle::{
    self, BlockKind, CycleError, Event, FinishRequest, Phase, StartRequest, State,
};
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{CaptureSource, Judgment, LearningCycle};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::evidence::TaskEvidence;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::profile::ProfileStore;
use session_command_center_preview::opus::worktree::capture_git_source_epoch;
use session_command_center_preview::storage::{
    CacheBudget, DEFAULT_DISK_RESERVE_BYTES, DEFAULT_JOB_HEADROOM_BYTES, plan,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use uuid::Uuid;

const ROUTE: &str = "claude-code-opus-5-xhigh";
const PACKET_ID: &str = "scalens-cycle-fixture";
const TASK_FAMILY: &str = "prepared-opus-dispatch";
const SKILL_NAMES: [&str; 2] = ["ponytail", "orch-worker"];
const WRITABLE_PATH: &str = "src/edited.rs";
/// The Claude Code release the fixture route is prepared on.
const HARNESS_RELEASE: &str = "2.1.220";
/// The bytes of the fixture harness whose digest the preparation seals.
const HARNESS_BYTES: &[u8] = b"sealed fixture Claude Code 2.1.220";
/// The sentence the shipped `bridge-job-write-scope` rule requires.
const WRITE_SCOPE: &str = "Write only inside your worktree and the per-call $TMPDIR.";
const EXECUTION_TEXT: &str = "Edited src/edited.rs for Root's review.";

// ---------------------------------------------------------------- provider --

enum Reply {
    Text(String),
    Fail,
    /// The call fails with this typed error after it began.
    Error(BridgeError),
    /// The preflight refuses with this typed error, so no model process
    /// starts, as a quota reserve or a provider pause does.
    Refused(BridgeError),
}

/// A provider that answers one call with a fixed reply and counts its calls.
struct Controlled {
    calls: Rc<Cell<u32>>,
    reply: Reply,
}

fn usage() -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization: 12.5,
        resets_at: None,
    };
    SubscriptionUsageSnapshot {
        checked_at: "2026-09-23T10:00:00Z".into(),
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
        maximum_relevant_utilization: 12.5,
    }
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        if let Reply::Refused(error) = &self.reply {
            return Err(error.clone());
        }
        Ok(ClaudePreflight {
            ok: true,
            claude_path: "/controlled/claude".into(),
            claude_version: claude_version(HARNESS_RELEASE),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: "claude-opus-5-5".into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: usage(),
            // A controlled adapter observes nothing; its attested version is
            // compared with the sealed release.
            harness: None,
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        let text = match &self.reply {
            Reply::Text(text) => text.clone(),
            Reply::Fail => {
                return Err(BridgeError::new(
                    "claude_call_failed",
                    "The controlled model call failed.",
                    "Inspect the fixture.",
                ));
            }
            Reply::Error(error) | Reply::Refused(error) => return Err(error.clone()),
        };
        Ok(ClaudeResponse {
            result: text,
            session_id: request.session_id.clone(),
            actual_models: vec![request.model.clone()],
            model_usage: Map::new(),
            duration_ms: Some(1200.0),
            duration_api_ms: Some(900.0),
            total_cost_usd_estimate: Some(0.12),
            usage: json!({"input_tokens": 41, "output_tokens": 19})
                .as_object()
                .expect("usage object")
                .clone(),
            subscription_usage: preflight.subscription_usage.clone(),
            subagent_count: 0,
            max_concurrent_subagents: 0,
            permission_denial_count: 0,
        })
    }
}

/// Run one queued job through the real application with the controlled
/// provider, as its detached worker would.
fn drive(bridge: &Path, job_id: &str, reply: Reply, calls: &Rc<Cell<u32>>) {
    let invocation = Uuid::parse_str(job_id).expect("job UUID");
    jobs::run_with_executor(bridge, job_id, |arguments: &Map<String, Value>| {
        let store = ProfileStore::new(bridge);
        store.initialize()?;
        let provider = Controlled {
            calls: calls.clone(),
            reply,
        };
        ExecutionService::with_provider(store, provider)
            .execute_with_invocation(arguments, invocation)
    })
    .expect("the job outcome is recorded");
}

/// A turn that stops with `code` after the call began, as a timeout or an
/// interruption does, with `retry_after` in its details when given.
fn stopped(code: &str, retry_after: Option<&str>) -> Reply {
    Reply::Error(BridgeError::with_detail_values(
        code,
        "The controlled turn stopped before it finished.",
        "Inspect the retained worktree.",
        retry_after.map(|until| ("retry_after", json!(until))),
    ))
}

/// A turn a subscription preflight refuses with `code` before any model
/// process starts, with `retry_after` in its details when given.
fn preflight_refusal(code: &str, retry_after: Option<&str>) -> Reply {
    Reply::Refused(BridgeError::with_detail_values(
        code,
        "The controlled preflight refused the turn.",
        "Wait for the provider.",
        retry_after.map(|until| ("retry_after", json!(until))),
    ))
}

// ---------------------------------------------------------------- fixtures --

fn git(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Cycle test",
            "-c",
            "user.email=cycle@invalid",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("parent directory");
    fs::write(path, bytes).expect("fixture file");
}

fn write_json(path: &Path, value: &Value) {
    write(path, &serde_json::to_vec_pretty(value).expect("JSON"));
}

fn skill_bytes(name: &str) -> String {
    format!("# {name}\n\nfixture contract\n")
}

fn skill_path(name: &str) -> String {
    format!(".claude/skills/{name}/SKILL.md")
}

fn manifest() -> Value {
    json!({
        "schemaVersion": 2,
        "agentModes": {
            "claude-code-worktree": {
                "harnessFamily": "claude-code",
                "nativePreset": "stream-json-isolated-worktree",
                "status": "proven",
            },
        },
        "modelTargets": {
            "anthropic-claude-opus-5-xhigh": {
                "provider": "anthropic",
                "model": "claude-opus-5-5",
                "reasoning": "xhigh",
            },
        },
        "capabilityProfiles": {
            "opus-bridge-worker": {
                "requiredSkills": ["ponytail", "orch-worker"],
                "inputPolicy": "standard",
            },
        },
        "routes": {
            ROUTE: {
                "harnessFamily": "claude-code",
                "agentModeId": "claude-code-worktree",
                "modelTargetId": "anthropic-claude-opus-5-xhigh",
                "capabilityProfileId": "opus-bridge-worker",
                "status": "proven",
                "selectionEnabled": true,
            },
        },
    })
}

/// The Claude Code release and digest observed when the delegation is
/// prepared. The controlled provider attests the same release.
fn observed() -> Seal {
    Seal {
        family: "claude-code".to_owned(),
        release: HARNESS_RELEASE.to_owned(),
        sha256: hex::encode(Sha256::digest(HARNESS_BYTES)),
    }
}

fn packet(source_epoch: &str, constraints: &[&str]) -> Value {
    json!({
        "schema_version": 1,
        "packet_id": PACKET_ID,
        "task_family": TASK_FAMILY,
        "outcome": "Edit one bounded file for Root's review.",
        "deliverables": ["One edited file"],
        "non_goals": ["No manifest changes"],
        "constraints": constraints,
        "acceptance_oracles": ["Root's private gate passes on the worktree"],
        "context_plan": {
            "must_know": ["cycle seam"],
            "may_discover": ["directly referenced helpers"],
            "excluded": ["credentials"],
            "relevant_failures": ["hand-assembled dispatch"],
        },
        "authority": {
            "acceptance_owner": "Root",
            "worker_may_decide": ["local implementation details"],
        },
        "stop_conditions": ["Missing binding fails closed"],
        "execution_binding": {
            "source_epoch": source_epoch,
            "skills": SKILL_NAMES
                .iter()
                .map(|name| json!({
                    "relative_path": skill_path(name),
                    "sha256": brief::sha256_bytes(skill_bytes(name).as_bytes()),
                }))
                .collect::<Vec<_>>(),
            "writable_paths": [WRITABLE_PATH],
        },
    })
}

fn selection_request() -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": "project-cycle",
        "policy_namespace": "fixture-policy-v1",
        "task_family": TASK_FAMILY,
        "provider": "anthropic",
        "model": "claude-opus-5-5",
        "harness": "claude-code",
        "profile": "opus-bridge-worker",
        "reasoning": "xhigh",
        "harness_release": "2.1.220",
        "agent_mode": "claude-code-worktree",
        "brief_version": brief::BRIEF_VERSION,
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": "implementation",
        "runtime_host_route_id": ROUTE,
    })
}

/// One ledger observation of the fixture route. `index` varies the digests.
fn observation(index: u8, outcome: &str) -> Value {
    let request = selection_request();
    let digest = |offset: u64| format!("{:064x}", u64::from(index) + offset);
    json!({
        "schema_version": 2,
        "ts": format!("2026-09-08T10:0{index}:00Z"),
        "deployment_namespace": request["deployment_namespace"],
        "owner_namespace": request["owner_namespace"],
        "project_namespace": request["project_namespace"],
        "policy_namespace": request["policy_namespace"],
        "task_family": request["task_family"],
        "provider": request["provider"],
        "model": request["model"],
        "harness": request["harness"],
        "profile": request["profile"],
        "reasoning": request["reasoning"],
        "harness_release": request["harness_release"],
        "agent_mode": request["agent_mode"],
        "brief_version": request["brief_version"],
        "understanding_policy": request["understanding_policy"],
        "toolchain_epoch": request["toolchain_epoch"],
        "context_digest": digest(100),
        "skill_digest": digest(200),
        "attempt_receipt_digest": digest(300),
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": digest(1),
            "final_receipt_digest": digest(11),
            "packet_digest": digest(21),
            "task_role": request["task_role"],
            "logical_parent_packet_id": format!("fixture-parent-{index}"),
            "runtime_host_route_id": request["runtime_host_route_id"],
        },
        "outcome": outcome,
        "gate_covered": false,
        "critic_covered": false,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    })
}

/// Activate `count` lessons in the fixture scope. More than three block
/// preparation as `lesson_capacity_conflict`.
fn seed_lessons(learning: &Path, count: usize) {
    let cycle = LearningCycle::new(learning);
    let events = [observation(1, "rejected"), observation(2, "rejected")];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record evidence")["record_digest"]
                .as_str()
                .expect("record digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let event = &events[0];
    for index in 0..count {
        cycle
            .activate(
                &json!({
                    "schema_version": 1,
                    "lesson_id": format!("cycle-capacity-lesson-{}", index + 1),
                    "lesson": {
                        "version": format!("v{}", index + 1),
                        "cause": "Selected lesson prose was not bound to its attempt.",
                        "falsifier": "Two comparable attempts preserve the selection digest.",
                        "holdout": "Bind the selected lesson receipt into the attempt.",
                        "expiry": "Review after two comparable attempts.",
                        "rollback": "Remove the lesson if binding adds more cost than value.",
                    },
                    "scope": {
                        "deployment_namespace": event["deployment_namespace"],
                        "owner_namespace": event["owner_namespace"],
                        "project_namespace": event["project_namespace"],
                        "policy_namespace": event["policy_namespace"],
                        "provider": event["provider"],
                        "model": event["model"],
                        "harness": event["harness"],
                        "reasoning": event["reasoning"],
                        "harness_release": event["harness_release"],
                        "agent_mode": event["agent_mode"],
                        "brief_version": event["brief_version"],
                        "understanding_policy": event["understanding_policy"],
                    },
                    "evidence_record_digests": digests,
                    "expires_at": "2099-01-01T00:00:00Z",
                    "decision_reason": "Root accepted two comparable fixture observations.",
                    "activated_by": "sol",
                }),
                None,
            )
            .expect("activate lesson");
    }
}

fn receipt() -> Value {
    decision_frame::with_frame(json!({
        "status": "aligned",
        "restated_outcome": "Edit one bounded file and hand the worktree to Root.",
        "deliverables": ["One edited file"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Write only inside the worktree and the per-call scratch"],
        "assumptions": [],
        "conflicts": [],
        "verification_plan": ["deliverables[0] -> acceptance_oracles[0]: Root runs the private gate on the retained worktree"],
        "first_action": "Read src/edited.rs",
    }))
}

/// An understanding turn as a model writes it: prose around one fenced
/// receipt.
fn understanding_text() -> String {
    format!(
        "I read the packet and the bound skills.\n\n```json\n{}\n```\n\nWaiting for Root.",
        serde_json::to_string_pretty(&receipt()).expect("receipt JSON")
    )
}

fn rules_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/scalens/assets/brief-lint-rules.json")
}

/// The shipped rules: `bridge-job-write-scope` requires [`WRITE_SCOPE`].
fn rules() -> lint::Rules {
    lint::Rules::parse(&fs::read(rules_path()).expect("shipped rules")).expect("rules")
}

fn assert_default_reserve_free(state: &Path) {
    let survey = plan(state, None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "a dispatching cycle needs the default reserve free on the test volume, observed {free} bytes"
    );
}

/// One checkout, one bridge state, one learning state and the input files of
/// a cycle, all under one temporary root.
struct Fixture {
    _root: TempDir,
    root: PathBuf,
    source: PathBuf,
    bridge: PathBuf,
    learning: PathBuf,
}

impl Fixture {
    fn new(constraints: &[&str]) -> Self {
        let temporary = tempfile::tempdir().expect("tempdir");
        // State paths refuse symlinks; the macOS temporary root is one.
        let root = fs::canonicalize(temporary.path()).expect("canonical tempdir");
        let source = root.join("source");
        fs::create_dir_all(&source).expect("source directory");
        git(&source, &["init", "-q", "--template="]);
        write(&source.join("tracked.txt"), b"committed\n");
        write(&source.join(WRITABLE_PATH), b"// before\n");
        for name in SKILL_NAMES {
            write(&source.join(skill_path(name)), skill_bytes(name).as_bytes());
            write(
                &root.join("staged-skills").join(name).join("SKILL.md"),
                skill_bytes(name).as_bytes(),
            );
        }
        git(&source, &["add", "-A"]);
        git(&source, &["commit", "-q", "-m", "baseline"]);
        let epoch = capture_git_source_epoch(&source).expect("source epoch");

        let bridge = root.join("bridge");
        fs::create_dir_all(&bridge).expect("bridge state");
        fs::set_permissions(&bridge, fs::Permissions::from_mode(0o700)).expect("restrict");
        let learning = root.join("learning");
        LearningCycle::new(&learning)
            .record(&observation(0, "accepted_first_pass"))
            .expect("seed ledger");

        write_json(&root.join("packet.json"), &packet(&epoch, constraints));
        write_json(&root.join("selection.json"), &selection_request());
        write_json(&root.join("manifest.json"), &manifest());
        Self {
            _root: temporary,
            root,
            source,
            bridge,
            learning,
        }
    }

    /// A fixture whose compiled Brief passes the shipped lint rules.
    fn clean() -> Self {
        Self::new(&["Rust only", WRITE_SCOPE])
    }

    fn request(&self) -> StartRequest {
        StartRequest {
            packet: self.root.join("packet.json"),
            selection_request: self.root.join("selection.json"),
            manifest: self.root.join("manifest.json"),
            skills_root: self.root.join("staged-skills"),
            skills: SKILL_NAMES.iter().map(|name| (*name).to_owned()).collect(),
            signals: None,
            work_class: "complex_code".to_owned(),
            source_cwd: self.source.clone(),
            cycle_dir: None,
            bridge_state: self.bridge.clone(),
            learning_state: self.learning.clone(),
            observed_harness: observed(),
        }
    }

    /// The CLI observes the harness it seals; a compiled fake Claude Code
    /// at the prepared release answers the read-only probes.
    fn start_args(&self, cycle_dir: &Path) -> Vec<OsString> {
        let fake = NativeCli::build(
            &self.root.join("fake-harness"),
            "claude",
            &claude_version(HARNESS_RELEASE),
            &claude_responses(&[], ClaudeExtras::default()),
        );
        let mut args: Vec<OsString> = vec!["cycle".into(), "start".into()];
        let pairs: [(&str, &Path); 12] = [
            ("--packet", &self.root.join("packet.json")),
            ("--selection-request", &self.root.join("selection.json")),
            ("--manifest", &self.root.join("manifest.json")),
            ("--skills-root", &self.root.join("staged-skills")),
            ("--lint-rules", &rules_path()),
            ("--cwd", &self.source),
            ("--cycle-dir", cycle_dir),
            ("--bridge-state", &self.bridge),
            ("--state-root", &self.learning),
            ("--work-class", Path::new("complex_code")),
            ("--harness-bin", &fake.path),
            ("--harness-state", &self.root.join("harness-state")),
        ];
        for (flag, value) in pairs {
            args.push(flag.into());
            args.push(value.as_os_str().to_owned());
        }
        for name in SKILL_NAMES {
            args.push("--skill".into());
            args.push(name.into());
        }
        args
    }
}

/// The `scalens` binary. A real provider launch would fail at once.
fn scalens(args: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(args)
        .env("OPUS_BRIDGE_CLAUDE_PATH", "/usr/bin/false")
        .output()
        .expect("scalens runs")
}

/// Every durable job the bridge state holds.
fn job_ids(bridge: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(bridge.join("jobs")) else {
        return Vec::new();
    };
    let mut ids = entries
        .filter_map(|entry| {
            let name = entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned();
            let stem = name.strip_suffix(".json")?.to_owned();
            Uuid::parse_str(&stem).is_ok().then_some(stem)
        })
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

fn job_arguments(bridge: &Path, job_id: &str) -> Value {
    let record: Value = serde_json::from_slice(
        &fs::read(bridge.join("jobs").join(format!("{job_id}.json"))).expect("job record"),
    )
    .expect("job JSON");
    record["arguments"].clone()
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).expect("file")
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

fn understanding_job(outcome: &cycle::Outcome) -> String {
    outcome
        .record
        .understanding
        .as_ref()
        .expect("understanding job")
        .job_id
        .clone()
}

fn execution_job(outcome: &cycle::Outcome) -> String {
    outcome
        .record
        .execution
        .as_ref()
        .expect("execution job")
        .job_id
        .clone()
}

/// A started cycle whose understanding turn delivered `reply`.
fn understood(fixture: &Fixture, reply: Reply, calls: &Rc<Cell<u32>>) -> cycle::Outcome {
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    assert_eq!(started.record.state, State::UnderstandingRunning);
    drive(&fixture.bridge, &understanding_job(&started), reply, calls);
    cycle::status(&started.dir).expect("status")
}

fn finish_request(verdict: &str, cause: &str) -> FinishRequest {
    FinishRequest {
        verdict: verdict.to_owned(),
        cause: cause.to_owned(),
        task_family: TASK_FAMILY.to_owned(),
        lessons: vec![],
        hidden_oracle: Some("none".to_owned()),
        root_minutes: Some(4),
        commit: None,
    }
}

fn refused_state(error: CycleError) -> State {
    match error {
        CycleError::Refused { state, .. } => state,
        other => panic!("expected a refused transition, got {other}"),
    }
}

fn seconds(value: u64) -> Duration {
    Duration::from_secs(value)
}

/// `scalens cycle <command> <dir>` with `extra` options.
fn cycle_cli(command: &str, dir: &Path, extra: &[&str]) -> Output {
    let mut args: Vec<OsString> = vec!["cycle".into(), command.into(), dir.into()];
    args.extend(extra.iter().map(OsString::from));
    scalens(&args)
}

/// The durable record of one job, as the bridge stored it.
fn job_record(bridge: &Path, job_id: &str) -> Value {
    let path = bridge.join("jobs").join(format!("{job_id}.json"));
    serde_json::from_slice(&read(&path)).expect("job JSON")
}

/// Simulate a claimed job whose worker exited without a terminal receipt.
fn forge_unowned_running_job(bridge: &Path, job_id: &str) {
    let path = bridge.join("jobs").join(format!("{job_id}.json"));
    let mut job = job_record(bridge, job_id);
    assert_eq!(job["status"], "queued");
    job["status"] = json!("running");
    job["started_at"] = job["created_at"].clone();
    job["worker_pid"] = json!(4242);
    write_json(&path, &job);
}

/// A started cycle whose accepted execution turn ended with `reply`, as
/// `status` then records it.
fn executed(fixture: &Fixture, reply: Reply, calls: &Rc<Cell<u32>>) -> cycle::Outcome {
    let ready = understood(fixture, Reply::Text(understanding_text()), calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    drive(&fixture.bridge, &execution_job(&accepted), reply, calls);
    cycle::status(&ready.dir).expect("status")
}

/// Rewrite `cycle.json` through `edit`, as a hand edit or another writer
/// would.
fn forge(dir: &Path, edit: impl FnOnce(&mut Value)) {
    let path = dir.join(cycle::RECORD_FILE);
    let mut record: Value = serde_json::from_slice(&read(&path)).expect("record JSON");
    edit(&mut record);
    write_json(&path, &record);
}

/// Rewrite an `execution_running` record as the `sealed` cycle a refused
/// execution dispatch leaves when the bridge names a retry time.
fn refused_execution_dispatch(dir: &Path, retry_after: &str) {
    forge(dir, |record| {
        record["state"] = json!("sealed");
        record["execution"] = Value::Null;
        record["last_error"] = json!({
            "action": "dispatch execution",
            "code": "provider_cooldown_active",
            "message": "The provider pause is active.",
            "at": "2026-09-24T10:00:00Z",
            "retry_after": retry_after,
        });
        let history = record["history"].as_array_mut().expect("history");
        history.truncate(4);
    });
}

/// `continue` refuses with a message naming `unmet`, and changes no cycle
/// file and no job.
fn continue_refused(fixture: &Fixture, dir: &Path, unmet: &str) -> CycleError {
    let record_path = dir.join(cycle::RECORD_FILE);
    let record = read(&record_path);
    let jobs = job_ids(&fixture.bridge);
    let error = cycle::continue_execution(dir).expect_err("a refused continue");
    let text = error.to_string();
    assert!(text.contains(unmet), "{text}");
    assert_eq!(read(&record_path), record, "a refused continue wrote");
    assert_eq!(job_ids(&fixture.bridge), jobs, "continue dispatched");
    error
}

// ------------------------------------------------------------------- cases --

/// The whole sequence through every state: start dispatches the
/// understanding turn, status extracts the receipt, Root's accept seals it and
/// dispatches the execution in the same session with the sealed object,
/// status reports the delivery, and finish records Root's judgment once.
#[test]
fn a_prepared_delegation_runs_through_every_state_as_one_sequence() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    assert_default_reserve_free(&fixture.bridge);

    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let dir = started.dir.clone();
    assert_eq!(
        dir,
        fixture.bridge.join("cycles").join(&started.record.cycle_id)
    );
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&fixture.bridge.join("cycles")), 0o700);
    for file in [
        cycle::RECORD_FILE,
        cycle::PREPARED_FILE,
        cycle::BRIEF_FILE,
        cycle::LINT_FILE,
    ] {
        assert_eq!(mode(&dir.join(file)), 0o600, "{file}");
    }
    let record = &started.record;
    assert_eq!(record.state, State::UnderstandingRunning);
    assert_eq!(record.route.route_id, ROUTE);
    assert_eq!(record.route.model, "claude-opus-5-5");
    assert_eq!(record.route.reasoning, "xhigh");
    assert_eq!(record.route.harness_release, "2.1.220");
    assert!(record.lint.as_ref().expect("lint").clean);
    let prepared_bytes = read(&dir.join(cycle::PREPARED_FILE));
    assert_eq!(
        record.prepared.as_ref().expect("prepared").sha256,
        hex::encode(Sha256::digest(&prepared_bytes))
    );
    assert_eq!(calls.get(), 0, "start reached the model");
    let text = cycle::render(&started);
    assert!(text.contains(&started.record.cycle_id), "{text}");
    assert!(
        text.contains(&format!("scalens cycle status {}", started.record.cycle_id)),
        "{text}"
    );

    // The understanding turn: the prepared object, no model or effort, no
    // session, the source checkout.
    let understanding = understanding_job(&started);
    assert_eq!(job_ids(&fixture.bridge), vec![understanding.clone()]);
    let arguments = job_arguments(&fixture.bridge, &understanding);
    let prepared: Value = serde_json::from_slice(&prepared_bytes).expect("prepared JSON");
    assert_eq!(arguments["phase"], "understanding");
    assert_eq!(arguments["task"], PACKET_ID);
    assert_eq!(arguments["prepared_delegation"], prepared);
    assert_eq!(arguments["filesystem_access"], "isolated-worktree");
    for absent in ["model", "effort", "session_id"] {
        assert!(arguments.get(absent).is_none(), "{absent} was sent");
    }

    drive(
        &fixture.bridge,
        &understanding,
        Reply::Text(understanding_text()),
        &calls,
    );
    assert_eq!(calls.get(), 1);
    let ready = cycle::status(&dir).expect("status");
    assert_eq!(ready.record.state, State::UnderstandingReady);
    let stored: Value =
        serde_json::from_slice(&read(&dir.join(cycle::RECEIPT_FILE))).expect("receipt JSON");
    assert_eq!(stored, receipt());
    let receipt_ref = ready.record.receipt.as_ref().expect("receipt");
    assert!(receipt_ref.valid, "{:?}", receipt_ref.problem);
    assert_eq!(receipt_ref.status.as_deref(), Some("aligned"));
    let session = ready
        .record
        .understanding
        .as_ref()
        .and_then(|job| job.session_id.clone())
        .expect("understanding session");
    assert!(cycle::next_action(&ready).contains("scalens cycle accept"));

    // Root's accept: the sealed object is stored and sent in the same session.
    let accepted = cycle::accept(&dir, 0).expect("accept");
    assert_eq!(accepted.record.state, State::ExecutionRunning);
    let sealed: Value =
        serde_json::from_slice(&read(&dir.join(cycle::SEALED_FILE))).expect("sealed JSON");
    assert_eq!(
        sealed["accepted_understanding_receipt_digest"],
        json!(
            accepted
                .record
                .sealed
                .as_ref()
                .expect("sealed")
                .accepted_understanding_receipt_digest
        )
    );
    let execution = execution_job(&accepted);
    let arguments = job_arguments(&fixture.bridge, &execution);
    assert_eq!(arguments["phase"], "execution");
    assert_eq!(arguments["session_id"], json!(session));
    assert_eq!(arguments["prepared_delegation"], sealed);
    for absent in ["model", "effort"] {
        assert!(arguments.get(absent).is_none(), "{absent} was sent");
    }
    assert_eq!(calls.get(), 1, "accept reached the model");

    drive(
        &fixture.bridge,
        &execution,
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    let delivered = cycle::status(&dir).expect("status");
    assert_eq!(delivered.record.state, State::ExecutionReady);
    let job = delivered.record.execution.as_ref().expect("execution");
    assert_eq!(job.job_status, "completed");
    assert_eq!(job.self_check.as_deref(), Some("none"));
    assert_eq!(job.duration_ms, Some(1200));
    let worktree = job.worktree.clone().expect("worktree");
    assert!(
        Path::new(&worktree).is_dir(),
        "the worktree was not retained"
    );
    let text = cycle::render(&delivered);
    assert!(text.contains(&format!("worktree: {worktree}")), "{text}");
    assert!(text.contains("scalens cycle finish"), "{text}");

    let finished = cycle::finish(&dir, &finish_request("accepted", "worker")).expect("finish");
    assert_eq!(finished.record.state, State::Captured);
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.phase, Phase::Execution);
    assert_eq!(capture.job_id, execution);
    assert!(!capture.adopted_existing);
    assert_eq!(
        LearningCycle::new(&fixture.learning)
            .bridge_job_rows(&execution)
            .expect("rows"),
        vec![capture.experience_id.clone()]
    );
    assert!(
        Path::new(&worktree).is_dir(),
        "the cycle removed the worktree"
    );

    // Each state exactly once, in the frozen order.
    let path = finished
        .record
        .history
        .iter()
        .map(|step| step.to)
        .collect::<Vec<_>>();
    assert_eq!(
        path,
        [
            State::Prepared,
            State::UnderstandingRunning,
            State::UnderstandingReady,
            State::Sealed,
            State::ExecutionRunning,
            State::ExecutionReady,
            State::Captured,
        ]
    );

    let before = read(&dir.join(cycle::RECORD_FILE));
    let error =
        cycle::finish(&dir, &finish_request("accepted", "worker")).expect_err("a second finish");
    assert_eq!(refused_state(error), State::Captured);
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), before);
    assert_eq!(
        LearningCycle::new(&fixture.learning)
            .bridge_job_rows(&execution)
            .expect("rows")
            .len(),
        1,
        "a second judgment was recorded"
    );
    assert_eq!(calls.get(), 2);
    assert_eq!(job_ids(&fixture.bridge).len(), 2);
}

/// Read the real saved block into experience without changing its owner.
fn capture_saved_block(fixture: &Fixture, dir: &Path) -> Value {
    let before = read(&dir.join(cycle::RECORD_FILE));
    let record = cycle::load(dir).expect("blocked record");
    let capture = LearningCycle::new(&fixture.learning)
        .capture_experience(
            &CaptureSource::CycleBlocked {
                cycle_dir: dir.to_path_buf(),
            },
            &Judgment {
                verdict: "failed".into(),
                cause: "source".into(),
                project: "scalens".into(),
                task_family: "cycle-blocked".into(),
                ..Judgment::default()
            },
        )
        .expect("capture saved block");
    assert_eq!(
        capture["source_ref"],
        format!("source:cycle-blocked:{}", record.cycle_id)
    );
    assert_eq!(
        capture["experience_id"],
        format!("capture-cycle-blocked-{}", record.cycle_id)
    );
    assert_eq!(
        read(&dir.join(cycle::RECORD_FILE)),
        before,
        "capture modified the cycle"
    );
    let refs = capture["record"]["evidence_refs"].as_array().expect("refs");
    assert!(!refs.iter().any(|value| value.as_str().is_some_and(|text| {
        text.starts_with("telemetry:")
            || text.starts_with("worker-process:")
            || text.starts_with("source:bridge-job:")
    })));
    assert!(
        job_ids(&fixture.bridge).is_empty(),
        "capture dispatched a job"
    );
    capture
}

/// Brief lint findings stop `start` with exit 1 before any job exists; the
/// Brief and the report are kept for Root.
#[test]
fn lint_findings_block_start_before_any_dispatch() {
    let fixture = Fixture::new(&["Rust only"]);
    let outcome = cycle::start(&fixture.request(), &rules()).expect("start");
    assert_eq!(outcome.record.state, State::Blocked);
    let blocked = outcome.record.blocked.as_ref().expect("blocked");
    assert_eq!(blocked.kind, BlockKind::BriefLintFindings);
    assert!(
        blocked.reason.contains("bridge-job-write-scope"),
        "{}",
        blocked.reason
    );
    assert_eq!(
        outcome.record.lint.as_ref().expect("lint").fired_rules,
        ["bridge-job-write-scope"]
    );
    assert!(outcome.dir.join(cycle::BRIEF_FILE).is_file());
    assert!(outcome.dir.join(cycle::LINT_FILE).is_file());
    assert!(outcome.record.understanding.is_none());
    assert!(job_ids(&fixture.bridge).is_empty(), "a job was dispatched");
    assert!(cycle::next_action(&outcome).contains("start a new one"));
    capture_saved_block(&fixture, &outcome.dir);

    let cli_dir = fixture.root.join("cli-cycle");
    let output = scalens(&fixture.start_args(&cli_dir));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("blocked"), "{stdout}");
    assert_eq!(cycle::load(&cli_dir).expect("record").state, State::Blocked);
    assert!(
        job_ids(&fixture.bridge).is_empty(),
        "the CLI dispatched a job"
    );
}

/// PreparationBlocked exits 3 and records `blocked` with its typed reason.
#[test]
fn a_blocked_preparation_exits_3_and_records_blocked() {
    let fixture = Fixture::clean();
    seed_lessons(&fixture.learning, 4);
    let cli_dir = fixture.root.join("cli-cycle");
    let output = scalens(&fixture.start_args(&cli_dir));
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let record = cycle::load(&cli_dir).expect("record");
    assert_eq!(record.state, State::Blocked);
    let blocked = record.blocked.as_ref().expect("blocked");
    assert_eq!(blocked.kind, BlockKind::PreparationBlocked);
    assert_eq!(blocked.reason, "lesson_capacity_conflict");
    let stored: Value =
        serde_json::from_slice(&read(&cli_dir.join(cycle::PREPARATION_BLOCKED_FILE)))
            .expect("PreparationBlocked");
    assert_eq!(stored["reason"], "lesson_capacity_conflict");
    assert!(record.prepared.is_none());
    assert!(job_ids(&fixture.bridge).is_empty(), "a job was dispatched");

    let captured = capture_saved_block(&fixture, &cli_dir);
    let learning = LearningCycle::new(&fixture.learning);
    let id = captured["experience_id"].as_str().expect("experience id");
    let before = read(&cli_dir.join(cycle::RECORD_FILE));
    let corrected = learning
        .capture_experience(
            &CaptureSource::CycleBlocked {
                cycle_dir: cli_dir.clone(),
            },
            &Judgment {
                verdict: "failed".into(),
                cause: "source".into(),
                project: "scalens".into(),
                task_family: "cycle-blocked".into(),
                prior: Some(id.to_owned()),
                lessons: vec![
                    "Если уроки не помещаются, то сократи обязательный набор перед подготовкой."
                        .into(),
                ],
                ..Judgment::default()
            },
        )
        .expect("correct block judgment");
    let corrected_id = corrected["experience_id"].as_str().expect("corrected id");
    assert_eq!(corrected_id, format!("{id}-r2"));
    assert_eq!(corrected["source_ref"], captured["source_ref"]);
    let advice = json!({"card_id":"card-cycle-preparation-blocked","card_version":1,"project":"scalens","task_family":"cycle-blocked",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Before cycle preparation",
        "instruction":"Если уроки не помещаются, то сократи обязательный набор перед подготовкой.",
        "failure_prevented":"Repeated lesson capacity conflict","evidence_ids":[corrected_id],
        "evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: One lesson capacity block is observed",
        "tags":["advisory-capsule","cycle-blocked"]});
    let prepared = learning.prepare_experience(
        &json!({"schema_version":1,"target":{"project":"scalens","task_family":"cycle-blocked","direction":null},"byte_budget":2048}),
        &json!({"schema_version":2,"candidates":[advice],"required_cards":[{"card_id":"card-cycle-preparation-blocked","card_version":1}]}))
        .expect("required advice from a real block");
    assert!(
        prepared["brief_text"]
            .as_str()
            .expect("brief text")
            .contains("уроки не помещаются")
    );
    assert_eq!(prepared["policy_effect"], "none");
    assert_eq!(
        prepared["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!([corrected_id])
    );
    assert_eq!(read(&cli_dir.join(cycle::RECORD_FILE)), before);
    assert!(
        job_ids(&fixture.bridge).is_empty(),
        "advice dispatched a job"
    );

    // A work class that selects no Opus Worker at the route's effort is the
    // same typed block, before preparation.
    let mut request = fixture.request();
    request.work_class = "substantive".to_owned();
    let mismatch = cycle::start(&request, &rules()).expect("start");
    assert_eq!(mismatch.record.state, State::Blocked);
    assert_eq!(
        mismatch.record.blocked.as_ref().expect("blocked").kind,
        BlockKind::RouteSelectionMismatch
    );
    capture_saved_block(&fixture, &mismatch.dir);
    assert!(job_ids(&fixture.bridge).is_empty(), "a job was dispatched");
}

/// `accept` needs `understanding_ready`: while the understanding job runs it
/// is refused with exit 2 and the current state, and nothing changes.
#[test]
fn accept_before_the_understanding_is_ready_is_refused() {
    let fixture = Fixture::clean();
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let dir = started.dir.clone();
    let before = read(&dir.join(cycle::RECORD_FILE));

    let error = cycle::accept(&dir, 0).expect_err("accept while running");
    assert_eq!(refused_state(error), State::UnderstandingRunning);
    let error = cycle::reject(&dir, "not yet").expect_err("reject while running");
    assert_eq!(refused_state(error), State::UnderstandingRunning);
    let error = cycle::finish(&dir, &finish_request("abandoned", "unknown"))
        .expect_err("finish while running");
    assert_eq!(refused_state(error), State::UnderstandingRunning);

    let output = scalens(&[
        "cycle".into(),
        "accept".into(),
        started.record.cycle_id.clone().into(),
        "--bridge-state".into(),
        fixture.bridge.clone().into_os_string(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("understanding_running"), "{stderr}");
    assert!(
        stderr.contains("accept needs understanding_ready"),
        "{stderr}"
    );

    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), before);
    assert!(!dir.join(cycle::SEALED_FILE).exists());
    assert_eq!(job_ids(&fixture.bridge).len(), 1);
}

/// A failed understanding job moves the cycle to `understanding_failed` with
/// the job's error code, and `finish` captures that job.
#[test]
fn a_failed_understanding_is_recorded_and_captured() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = understood(&fixture, Reply::Fail, &calls);
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    let job = failed.record.understanding.as_ref().expect("job");
    assert_eq!(job.job_status, "failed");
    assert!(job.error_code.is_some());
    assert!(cycle::next_action(&failed).contains("--verdict failed"));
    let error = cycle::accept(&failed.dir, 0).expect_err("accept a failed understanding");
    assert_eq!(refused_state(error), State::UnderstandingFailed);

    let finished = cycle::finish(&failed.dir, &finish_request("failed", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.phase, Phase::Understanding);
    assert_eq!(capture.job_id, job.job_id);
    assert_eq!(finished.record.state, State::Captured);
    assert_eq!(
        job_ids(&fixture.bridge).len(),
        1,
        "an execution was dispatched"
    );
}

/// A delivered understanding turn without one readable receipt is a failed
/// understanding, never a guess.
#[test]
fn an_unreadable_receipt_is_a_failed_understanding() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = understood(
        &fixture,
        Reply::Text("I understood the task.".to_owned()),
        &calls,
    );
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    let job = failed.record.understanding.as_ref().expect("job");
    assert_eq!(job.job_status, "completed");
    assert_eq!(
        job.error_code.as_deref(),
        Some("understanding_receipt_unreadable")
    );
    assert!(!failed.dir.join(cycle::RECEIPT_FILE).exists());
    let finished = cycle::finish(&failed.dir, &finish_request("failed", "worker")).expect("finish");
    assert_eq!(finished.record.state, State::Captured);
}

#[test]
fn status_and_accept_both_reject_missing_or_invalid_decision_frames() {
    let mut missing = receipt();
    missing.as_object_mut().unwrap().remove("decision_frame");
    let mut invalid = receipt();
    invalid["decision_frame"]["choice"]["candidate_id"] = json!("not-a-candidate");
    for receipt in [missing, invalid] {
        let fixture = Fixture::clean();
        let calls = Rc::new(Cell::new(0));
        let ready = understood(&fixture, Reply::Text(receipt.to_string()), &calls);
        let evidence = ready.record.receipt.as_ref().unwrap();
        assert!(!evidence.valid);
        assert!(
            evidence
                .problem
                .as_ref()
                .unwrap()
                .contains("decision_frame")
        );
        assert!(cycle::accept(&ready.dir, 0).is_err());
        assert!(!ready.dir.join(cycle::SEALED_FILE).exists());
        assert_eq!(
            job_ids(&fixture.bridge).len(),
            1,
            "invalid framing dispatched execution"
        );
        assert_eq!(calls.get(), 1);
    }
}

/// `status` reads job records only: repeated calls change no file, create no
/// job and reach no provider, while the job waits and after it delivered.
#[test]
fn status_is_idempotent_and_makes_no_provider_call() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let dir = started.dir.clone();
    let job = understanding_job(&started);
    let job_record = fixture.bridge.join("jobs").join(format!("{job}.json"));

    let record = read(&dir.join(cycle::RECORD_FILE));
    let queued = read(&job_record);
    for _ in 0..3 {
        let outcome = cycle::status(&dir).expect("status");
        assert_eq!(outcome.record.state, State::UnderstandingRunning);
        assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record, "status wrote");
        assert_eq!(read(&job_record), queued, "status changed the job");
    }
    assert_eq!(calls.get(), 0);

    drive(
        &fixture.bridge,
        &job,
        Reply::Text(understanding_text()),
        &calls,
    );
    assert_eq!(calls.get(), 1);
    let first = cycle::status(&dir).expect("status");
    assert_eq!(first.record.state, State::UnderstandingReady);
    let settled = read(&dir.join(cycle::RECORD_FILE));
    let delivered = read(&job_record);
    for _ in 0..3 {
        let again = cycle::status(&dir).expect("status");
        assert_eq!(again.record, first.record);
        assert_eq!(read(&dir.join(cycle::RECORD_FILE)), settled, "status wrote");
        assert_eq!(read(&job_record), delivered, "status changed the job");
    }
    assert_eq!(calls.get(), 1, "status reached the model");
    assert_eq!(job_ids(&fixture.bridge), vec![job]);

    let output = scalens(&[
        "cycle".into(),
        "status".into(),
        dir.clone().into_os_string(),
        "--json".into(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("status JSON");
    assert_eq!(report["state"], "understanding_ready");
    assert!(
        report["next_action"]
            .as_str()
            .expect("next action")
            .contains("scalens cycle accept")
    );
    assert_eq!(
        read(&dir.join(cycle::RECORD_FILE)),
        settled,
        "the CLI wrote"
    );
}

/// A prepared file that no longer matches its recorded digest is refused at
/// `accept`; nothing is sealed or dispatched.
#[test]
fn a_tampered_prepared_file_is_refused_at_accept() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    assert_eq!(ready.record.state, State::UnderstandingReady);
    let path = ready.dir.join(cycle::PREPARED_FILE);
    let mut prepared: Value = serde_json::from_slice(&read(&path)).expect("prepared JSON");
    prepared["resolved_packet"]["outcome"] = json!("Edit every file.");
    fs::write(&path, serde_json::to_vec_pretty(&prepared).expect("JSON")).expect("tamper");

    let error = cycle::accept(&ready.dir, 0).expect_err("tampered accept");
    assert!(
        error
            .to_string()
            .contains("changed after the cycle recorded it"),
        "{error}"
    );
    let record = cycle::load(&ready.dir).expect("record");
    assert_eq!(record.state, State::UnderstandingReady);
    assert!(record.sealed.is_none());
    assert!(!ready.dir.join(cycle::SEALED_FILE).exists());
    assert_eq!(
        job_ids(&fixture.bridge).len(),
        1,
        "an execution was dispatched"
    );
    assert_eq!(calls.get(), 1);
}

/// Root's rejection abandons the cycle; the understanding job is captured
/// with Root's verdict, and nothing executes.
#[test]
fn a_rejected_understanding_is_abandoned_and_captured() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let error = cycle::reject(&ready.dir, "  ").expect_err("empty reason");
    assert!(error.to_string().contains("--reason"), "{error}");
    let abandoned = cycle::reject(&ready.dir, "The plan edits the wrong file.").expect("reject");
    assert_eq!(abandoned.record.state, State::Abandoned);
    let error = cycle::accept(&ready.dir, 0).expect_err("accept after reject");
    assert_eq!(refused_state(error), State::Abandoned);
    let finished =
        cycle::finish(&ready.dir, &finish_request("abandoned", "brief")).expect("finish");
    assert_eq!(finished.record.state, State::Captured);
    assert_eq!(
        finished.record.capture.as_ref().expect("capture").phase,
        Phase::Understanding
    );
    assert_eq!(job_ids(&fixture.bridge).len(), 1);
}

/// Unsafe output paths and unclassified submission failures do not create
/// admission events or provider work.
#[test]
fn occupied_cycle_directory_and_busy_submission_do_not_invent_admission_events() {
    use fs2::FileExt;
    let fixture = Fixture::clean();
    let dir = fixture.root.join("occupied-cycle");
    fs::create_dir(&dir).unwrap();
    let keep = dir.join("keep");
    fs::write(&keep, b"keep original bytes").unwrap();
    let mut request = fixture.request();
    request.cycle_dir = Some(dir.clone());
    let error = cycle::start(&request, &rules()).expect_err("occupied cycle directory");
    assert!(error.to_string().contains("already exists"));
    assert_eq!(fs::read(&keep).unwrap(), b"keep original bytes");
    assert!(!dir.join(cycle::RECORD_FILE).exists());
    assert!(job_ids(&fixture.bridge).is_empty());

    let jobs_dir = fixture.bridge.join("jobs");
    fs::create_dir_all(&jobs_dir).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(jobs_dir.join("submit.lock"))
        .unwrap();
    held.try_lock_exclusive().unwrap();
    let busy_dir = fixture.root.join("busy-cycle");
    request.cycle_dir = Some(busy_dir.clone());
    let error = cycle::start(&request, &rules()).expect_err("busy submission");
    match error {
        CycleError::Dispatch { error, .. } => assert_eq!(error.code, "job_busy"),
        other => panic!("wrong refusal: {other}"),
    }
    let record = cycle::load(&busy_dir).unwrap();
    assert_eq!(record.last_error.unwrap().code, "job_busy");
    assert!(record.admission_refusals.is_empty());
    assert!(job_ids(&fixture.bridge).is_empty());
}

/// A typed source refusal stays prepared, remains capturable after retry,
/// and resumes the same turn once after the source is restored.
#[test]
fn a_refused_dispatch_stays_prepared_and_resume_dispatches_it() {
    let fixture = Fixture::clean();
    assert_default_reserve_free(&fixture.bridge);
    let stray = fixture.source.join("stray.txt");
    fs::write(&stray, b"moved the source\n").expect("stray file");
    let mut request = fixture.request();
    let dir = fixture.root.join("explicit-cycle");
    request.cycle_dir = Some(dir.clone());

    let error = cycle::start(&request, &rules()).expect_err("stale source");
    match &error {
        CycleError::Dispatch {
            state,
            phase,
            error,
            ..
        } => {
            assert_eq!(*state, State::Prepared);
            assert_eq!(*phase, Phase::Understanding);
            assert_eq!(error.code, "phase_source_epoch_mismatch");
        }
        other => panic!("expected a refused dispatch, got {other}"),
    }
    assert!(
        error.to_string().contains("scalens cycle resume"),
        "{error}"
    );
    let prepared = cycle::status(&dir).expect("status");
    assert_eq!(prepared.record.state, State::Prepared);
    assert_eq!(
        prepared
            .record
            .last_error
            .as_ref()
            .expect("last error")
            .code,
        "phase_source_epoch_mismatch"
    );
    assert!(
        cycle::next_action(&prepared).contains(&format!("scalens cycle resume {}", dir.display()))
    );
    assert!(job_ids(&fixture.bridge).is_empty());
    assert_eq!(prepared.record.admission_refusals.len(), 1);
    let first_refusal = prepared.record.admission_refusals[0].clone();
    let learning = LearningCycle::new(fixture.root.join("refusal-learning"));
    let source = CaptureSource::CycleAdmissionRefusal {
        cycle_dir: dir.clone(),
        ordinal: 1,
    };
    let judged = Judgment {
        verdict: "failed".into(),
        cause: "source".into(),
        task_family: TASK_FAMILY.into(),
        project: "scalens".into(),
        ..Judgment::default()
    };
    let captured = learning
        .capture_experience(&source, &judged)
        .expect("capture real admission refusal");
    assert_eq!(
        captured["source_ref"],
        format!("source:cycle-refusal:{}:1", prepared.record.cycle_id)
    );
    assert!(matches!(
        cycle::resume(&dir),
        Err(CycleError::Dispatch { .. })
    ));
    let repeated = cycle::load(&dir).expect("repeated refusal");
    assert_eq!(repeated.admission_refusals.len(), 2);
    assert_eq!(repeated.admission_refusals[0], first_refusal);
    assert!(job_ids(&fixture.bridge).is_empty());
    let second = learning
        .capture_experience(
            &CaptureSource::CycleAdmissionRefusal {
                cycle_dir: dir.clone(),
                ordinal: 2,
            },
            &judged,
        )
        .expect("distinct refused admission");
    assert_ne!(captured["experience_id"], second["experience_id"]);
    let before_dispatch = read(&dir.join(cycle::RECORD_FILE));

    fs::remove_file(&stray).expect("restore the source");
    let resumed = cycle::resume(&dir).expect("resume");
    assert_eq!(resumed.record.state, State::UnderstandingRunning);
    assert!(resumed.record.last_error.is_none());
    assert_eq!(
        resumed.record.admission_refusals,
        repeated.admission_refusals
    );
    let mut correction = judged.clone();
    correction.prior = Some(captured["experience_id"].as_str().unwrap().to_owned());
    let corrected = learning
        .capture_experience(&source, &correction)
        .expect("capture after resume");
    assert_eq!(
        corrected["record"]["task_contract_digest"],
        captured["record"]["task_contract_digest"]
    );
    assert_eq!(
        corrected["record"]["brief_digest"],
        captured["record"]["brief_digest"]
    );
    assert_eq!(corrected["source_ref"], captured["source_ref"]);
    let job = understanding_job(&resumed);
    assert_eq!(job_ids(&fixture.bridge), vec![job.clone()]);
    let error = cycle::resume(&dir).expect_err("a second resume");
    assert_eq!(refused_state(error), State::UnderstandingRunning);
    assert_eq!(job_ids(&fixture.bridge).len(), 1);

    // A crash after the bridge accepted the dispatch and before the cycle
    // recorded it leaves the old record. Resuming it returns the same job.
    fs::write(dir.join(cycle::RECORD_FILE), &before_dispatch).expect("simulate the crash");
    assert_eq!(
        cycle::status(&dir).expect("status").record.state,
        State::Prepared
    );
    let replayed = cycle::resume(&dir).expect("resume after the crash");
    assert_eq!(understanding_job(&replayed), job);
    assert_eq!(job_ids(&fixture.bridge), vec![job]);
}

/// A failed execution job moves the cycle to `execution_failed` with the
/// job's error code; `finish` captures the execution job.
#[test]
fn a_failed_execution_is_recorded_and_captured() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let execution = execution_job(&accepted);
    drive(&fixture.bridge, &execution, Reply::Fail, &calls);
    let failed = cycle::status(&ready.dir).expect("status");
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let job = failed.record.execution.as_ref().expect("execution");
    assert_eq!(job.job_status, "failed");
    assert!(job.error_code.is_some());
    assert!(cycle::next_action(&failed).contains("--verdict failed"));
    let finished = cycle::finish(&ready.dir, &finish_request("failed", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.phase, Phase::Execution);
    assert_eq!(capture.job_id, execution);
    assert_eq!(calls.get(), 2);
}

/// A capture that landed before the cycle recorded it (a crash between the
/// two) is adopted by `finish`, never recorded a second time.
#[test]
fn finish_adopts_a_capture_that_landed_before_a_crash() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let execution = execution_job(&accepted);
    drive(
        &fixture.bridge,
        &execution,
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    assert_eq!(
        cycle::status(&ready.dir).expect("status").record.state,
        State::ExecutionReady
    );
    let learning = LearningCycle::new(&fixture.learning);
    let landed = learning
        .capture_experience(
            &CaptureSource::BridgeJob {
                state_dir: fixture.bridge.clone(),
                job_id: execution.clone(),
            },
            &Judgment {
                verdict: "accepted".to_owned(),
                cause: "worker".to_owned(),
                task_family: TASK_FAMILY.to_owned(),
                project: "scalens".to_owned(),
                work_class: Some("complex_code".to_owned()),
                hidden_oracle: Some("none".to_owned()),
                root_minutes: Some(4),
                ..Judgment::default()
            },
        )
        .expect("capture before the crash");

    let finished =
        cycle::finish(&ready.dir, &finish_request("accepted", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert!(capture.adopted_existing);
    assert_eq!(json!(capture.experience_id), landed["experience_id"]);
    assert_eq!(
        learning.bridge_job_rows(&execution).expect("rows").len(),
        1,
        "a second row was recorded"
    );
}

/// A replay compares every meaningful Root field and leaves both persisted
/// owners unchanged on conflict. Explicit capture correction stays available.
#[test]
fn finish_crash_replay_refuses_each_changed_judgment_without_writes() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let execution = execution_job(&accepted);
    drive(
        &fixture.bridge,
        &execution,
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    cycle::status(&ready.dir).expect("status");
    let record_path = ready.dir.join(cycle::RECORD_FILE);
    let before_capture = read(&record_path);
    let mut original = finish_request("failed", "worker");
    original.lessons = vec![
        "private lesson first".into(),
        "private lesson second".into(),
    ];
    original.hidden_oracle = Some("passed".into());
    original.commit = Some("abcdef1".into());
    let captured = cycle::finish(&ready.dir, &original).expect("initial finish");
    let experience_id = captured
        .record
        .capture
        .as_ref()
        .unwrap()
        .experience_id
        .clone();
    fs::write(&record_path, &before_capture).expect("crash before cycle save");
    let db = fixture.learning.join("experience.sqlite3");
    let db_before = read(&db);
    let receipt_before = read(&ready.dir.join(cycle::CAPTURE_FILE));
    let db_modified = fs::metadata(&db).unwrap().modified().unwrap();
    let record_modified = fs::metadata(&record_path).unwrap().modified().unwrap();
    for field in [
        "verdict",
        "cause",
        "task_family",
        "lessons",
        "lesson_order",
        "hidden_oracle",
        "root_minutes",
        "commit",
    ] {
        let mut changed = original.clone();
        match field {
            "verdict" => changed.verdict = "accepted".into(),
            "cause" => changed.cause = "brief".into(),
            "task_family" => changed.task_family = "another-family".into(),
            "lessons" => changed.lessons[0] = "different private lesson".into(),
            "lesson_order" => changed.lessons.reverse(),
            "hidden_oracle" => changed.hidden_oracle = None,
            "root_minutes" => changed.root_minutes = Some(0),
            "commit" => changed.commit = None,
            _ => unreachable!(),
        }
        let error = cycle::finish(&ready.dir, &changed)
            .expect_err(field)
            .to_string();
        assert!(
            error.contains("finish_judgment_conflict"),
            "{field}: {error}"
        );
        assert!(
            error.contains(if field == "lesson_order" {
                "lessons"
            } else {
                field
            }),
            "{error}"
        );
        assert!(error.contains(&experience_id), "{error}");
        assert!(
            !error.contains("private lesson"),
            "private payload leaked: {error}"
        );
        assert_eq!(read(&record_path), before_capture, "{field}: cycle changed");
        assert_eq!(read(&db), db_before, "{field}: DB changed");
        assert_eq!(fs::metadata(&db).unwrap().modified().unwrap(), db_modified);
        assert_eq!(
            fs::metadata(&record_path).unwrap().modified().unwrap(),
            record_modified
        );
        assert_eq!(read(&ready.dir.join(cycle::CAPTURE_FILE)), receipt_before);
    }
    let replay = cycle::finish(&ready.dir, &original).expect("identical repeat");
    assert_eq!(replay.record.state, State::Captured);
    assert!(replay.record.capture.as_ref().unwrap().adopted_existing);
    let learning = LearningCycle::new(&fixture.learning);
    assert_eq!(
        learning.bridge_job_rows(&execution).unwrap(),
        vec![experience_id.clone()]
    );
    assert_eq!(read(&db), db_before);
    let corrected = learning
        .capture_experience(
            &CaptureSource::BridgeJob {
                state_dir: fixture.bridge.clone(),
                job_id: execution.clone(),
            },
            &Judgment {
                verdict: "accepted".into(),
                cause: "worker".into(),
                task_family: TASK_FAMILY.into(),
                project: "scalens".into(),
                prior: Some(experience_id.clone()),
                work_class: Some("complex_code".into()),
                ..Judgment::default()
            },
        )
        .expect("explicit prior correction");
    assert_eq!(corrected["record"]["prior_experience_id"], experience_id);
    assert_eq!(corrected["record"]["outcome"]["status"], "accepted");
    assert_eq!(learning.bridge_job_rows(&execution).unwrap().len(), 2);
    assert_eq!(calls.get(), 2, "finish called a provider");
}

/// Missing or ambiguous legacy capture fields do not invent a matching
/// judgment, including task-tag collisions with reserved judgment tags.
#[test]
fn finish_refuses_unknown_or_ambiguous_legacy_judgment() {
    for field in [
        "hidden_oracle",
        "work_class",
        "capture_kind",
        "ambiguous_oracle",
        "ambiguous_class",
        "project",
        "source_job",
    ] {
        let fixture = Fixture::clean();
        let calls = Rc::new(Cell::new(0));
        let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
        cycle::reject(&ready.dir, "Root rejects the plan").unwrap();
        let job = understanding_job(&ready);
        let template = LearningCycle::new(fixture.root.join("template-learning"));
        let captured = template
            .capture_experience(
                &CaptureSource::BridgeJob {
                    state_dir: fixture.bridge.clone(),
                    job_id: job.clone(),
                },
                &Judgment {
                    verdict: "abandoned".into(),
                    cause: "brief".into(),
                    task_family: TASK_FAMILY.into(),
                    project: "scalens".into(),
                    work_class: Some("complex_code".into()),
                    hidden_oracle: Some("none".into()),
                    root_minutes: Some(4),
                    ..Judgment::default()
                },
            )
            .unwrap();
        let mut legacy = captured["record"].clone();
        let tags = legacy["tags"].as_array_mut().unwrap();
        match field {
            "hidden_oracle" => {
                tags.retain(|tag| !tag.as_str().unwrap().starts_with("hidden-oracle:"))
            }
            "work_class" => tags.retain(|tag| !tag.as_str().unwrap().starts_with("work-class:")),
            "capture_kind" => tags.retain(|tag| tag != "capture:bridge-job"),
            "ambiguous_oracle" => tags.push(json!("hidden-oracle:passed")),
            "ambiguous_class" => tags.push(json!("work-class:financial")),
            "project" => legacy["project"] = json!("another-project"),
            "source_job" => legacy["evidence_refs"]
                .as_array_mut()
                .unwrap()
                .push(json!(format!("source:bridge-job:{}", uuid::Uuid::new_v4()))),
            _ => unreachable!(),
        }
        let learning = LearningCycle::new(&fixture.learning);
        learning.record_experience(&legacy).expect("legacy row");
        let record = read(&ready.dir.join(cycle::RECORD_FILE));
        let db = fixture.learning.join("experience.sqlite3");
        let db_before = read(&db);
        let error =
            cycle::finish(&ready.dir, &finish_request("abandoned", "brief")).expect_err(field);
        assert!(
            error.to_string().contains("finish_judgment_conflict"),
            "{field}: {error}"
        );
        assert_eq!(read(&ready.dir.join(cycle::RECORD_FILE)), record);
        assert_eq!(read(&db), db_before);
        assert!(!ready.dir.join(cycle::CAPTURE_FILE).exists());
        assert_eq!(learning.bridge_job_rows(&job).unwrap().len(), 1);
    }
}

/// A cycle that runs no job is ready at the first read: `wait` never pauses,
/// and the CLI prints exactly what `status` prints, plus the `wait` key in
/// JSON, and exits 0.
#[test]
fn wait_on_a_ready_cycle_returns_at_once_as_status() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    assert_eq!(ready.record.state, State::UnderstandingReady);
    let dir = ready.dir.clone();
    let record = read(&dir.join(cycle::RECORD_FILE));

    let mut pauses = Vec::new();
    let waited = cycle::wait(&dir, seconds(30), seconds(15), &mut |step| {
        pauses.push(step)
    })
    .expect("wait");
    assert!(pauses.is_empty(), "a ready cycle paused: {pauses:?}");
    assert!(!waited.timed_out);
    assert_eq!(waited.waited, Duration::ZERO);
    assert_eq!(waited.outcome.record, ready.record);
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record, "wait wrote");

    let status = cycle_cli("status", &dir, &[]);
    assert_eq!(status.status.code(), Some(0), "{status:?}");
    let output = cycle_cli("wait", &dir, &["--timeout-seconds", "30"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&status.stdout),
        "a ready wait printed something other than status"
    );

    let status: Value =
        serde_json::from_slice(&cycle_cli("status", &dir, &["--json"]).stdout).expect("JSON");
    let output = cycle_cli("wait", &dir, &["--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let mut report: Value = serde_json::from_slice(&output.stdout).expect("wait JSON");
    assert_eq!(
        report["wait"],
        json!({"timed_out": false, "waited_seconds": 0})
    );
    report.as_object_mut().expect("report").remove("wait");
    assert_eq!(report, status, "the wait report differs from status");
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record, "the CLI wrote");
    assert_eq!(calls.get(), 1);
}

/// A job that never finishes: every pause is one interval, the last one is
/// clipped to the timeout, and a zero timeout reads once. The cycle lock is
/// free during every pause, and a timeout changes neither the cycle nor the
/// job. The CLI exits 4 and says the job keeps running.
#[test]
fn wait_times_out_on_a_running_job_and_changes_nothing() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    assert_eq!(accepted.record.state, State::ExecutionRunning);
    let dir = accepted.dir.clone();
    let job_record = fixture
        .bridge
        .join("jobs")
        .join(format!("{}.json", execution_job(&accepted)));
    let record = read(&dir.join(cycle::RECORD_FILE));
    let job = read(&job_record);

    for (timeout, expected) in [(30, vec![15, 15]), (20, vec![15, 5]), (0, vec![])] {
        let mut pauses = Vec::new();
        let waited = cycle::wait(&dir, seconds(timeout), seconds(15), &mut |step| {
            pauses.push(step.as_secs());
            // Another cycle command takes the lock while `wait` pauses.
            let during = cycle::status(&dir).expect("the cycle lock is free during a pause");
            assert_eq!(during.record.state, State::ExecutionRunning);
        })
        .expect("wait");
        assert_eq!(pauses, expected, "timeout {timeout}");
        assert!(waited.timed_out, "timeout {timeout}");
        assert_eq!(waited.waited, seconds(timeout));
        assert_eq!(waited.outcome.record.state, State::ExecutionRunning);
        assert_eq!(
            read(&dir.join(cycle::RECORD_FILE)),
            record,
            "a timed-out wait wrote the cycle"
        );
        assert_eq!(read(&job_record), job, "a timed-out wait changed the job");
    }

    let id = accepted.record.cycle_id.clone();
    let bridge = fixture.bridge.to_str().expect("UTF-8 path");
    let status = cycle_cli("status", Path::new(&id), &["--bridge-state", bridge]);
    let output = cycle_cli(
        "wait",
        Path::new(&id),
        &["--bridge-state", bridge, "--timeout-seconds", "0"],
    );
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "{}wait: timed out after 0 s; the job keeps running. Run `scalens cycle wait {id}` again.\n",
            String::from_utf8_lossy(&status.stdout)
        )
    );

    let output = cycle_cli(
        "wait",
        &dir,
        &[
            "--timeout-seconds",
            "1",
            "--interval-seconds",
            "1",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("wait JSON");
    assert_eq!(report["state"], "execution_running");
    assert_eq!(
        report["wait"],
        json!({"timed_out": true, "waited_seconds": 1})
    );
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record, "the CLI wrote");
    assert_eq!(read(&job_record), job, "the CLI changed the job");
    assert_eq!(calls.get(), 1, "wait reached the model");
    assert_eq!(job_ids(&fixture.bridge).len(), 2, "wait dispatched a job");
}

/// An invalid library interval is refused before status can read or write the
/// cycle, and before the caller's pause is invoked.
#[test]
fn wait_refuses_zero_interval_before_reading_the_cycle() {
    let fixture = Fixture::clean();
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let record_path = started.dir.join(cycle::RECORD_FILE);
    let before = read(&record_path);
    let mut pauses = 0;
    let error = cycle::wait(&started.dir, seconds(5), Duration::ZERO, &mut |_| {
        pauses += 1;
    })
    .expect_err("zero interval");
    assert!(matches!(error, CycleError::WaitIntervalInvalid), "{error}");
    assert!(error.to_string().contains("cycle_wait_interval_invalid"));
    assert_eq!(pauses, 0);
    assert_eq!(read(&record_path), before, "wait changed the cycle");

    let missing = fixture.root.join("missing-cycle");
    let error = cycle::wait(&missing, seconds(5), Duration::ZERO, &mut |_| {
        pauses += 1;
    })
    .expect_err("invalid interval before a missing cycle is read");
    assert!(matches!(error, CycleError::WaitIntervalInvalid), "{error}");
    assert_eq!(pauses, 0);
    assert!(!missing.exists());
}

/// A job that finishes during a pause ends the wait at the next read, which
/// advances the cycle as `status` does.
#[test]
fn wait_advances_the_cycle_when_the_job_finishes_during_a_pause() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let job = understanding_job(&started);
    let mut reply = Some(Reply::Text(understanding_text()));
    let mut pauses = Vec::new();
    let waited = cycle::wait(&started.dir, seconds(1_800), seconds(15), &mut |step| {
        pauses.push(step);
        if let Some(reply) = reply.take() {
            drive(&fixture.bridge, &job, reply, &calls);
        }
    })
    .expect("wait");
    assert_eq!(pauses, [seconds(15)]);
    assert!(!waited.timed_out);
    assert_eq!(waited.waited, seconds(15));
    assert_eq!(waited.outcome.record.state, State::UnderstandingReady);
    assert_eq!(
        cycle::load(&started.dir).expect("record").state,
        State::UnderstandingReady
    );
    assert!(started.dir.join(cycle::RECEIPT_FILE).is_file());
    assert_eq!(calls.get(), 1);
}

/// Wait options outside their bounds, or not integers, are usage errors
/// (exit 2) before the cycle is read; the bounds themselves are accepted.
#[test]
fn wait_options_outside_their_bounds_are_refused_before_any_read() {
    let temporary = tempfile::tempdir().expect("tempdir");
    let missing = fs::canonicalize(temporary.path())
        .expect("canonical tempdir")
        .join("no-cycle");
    for (name, value) in [
        ("--timeout-seconds", "43201"),
        ("--timeout-seconds", "-1"),
        ("--timeout-seconds", "1.5"),
        ("--timeout-seconds", "soon"),
        ("--interval-seconds", "0"),
        ("--interval-seconds", "301"),
    ] {
        let output = cycle_cli("wait", &missing, &[name, value]);
        assert_eq!(output.status.code(), Some(2), "{name} {value}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(name), "{name} {value}: {stderr}");
        assert!(
            !stderr.contains("no cycle"),
            "{name} {value} read: {stderr}"
        );
    }
    for bounds in [
        ["--timeout-seconds", "0", "--interval-seconds", "1"],
        ["--timeout-seconds", "43200", "--interval-seconds", "300"],
    ] {
        let output = cycle_cli("wait", &missing, &bounds);
        assert_eq!(output.status.code(), Some(2), "{bounds:?}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("no cycle"), "{bounds:?}: {stderr}");
    }
    let output = cycle_cli("accept", &missing, &["--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--json applies only"),
        "{output:?}"
    );
    assert!(!missing.exists());
}

// ------------------------------------------------------------ continuation --

/// A dead execution owner is reconciled by status; Root may continue the
/// interrupted turn once, and an interrupted continuation spends that chance.
#[test]
fn status_recovers_an_unowned_execution_and_allows_one_continuation() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    assert_eq!(accepted.record.state, State::ExecutionRunning);
    let id = accepted.record.cycle_id.clone();
    let old_job = execution_job(&accepted);
    forge_unowned_running_job(&fixture.bridge, &old_job);

    let output = cycle_cli("status", &accepted.dir, &["--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("status JSON");
    assert_eq!(report["state"], "execution_failed");
    assert_eq!(report["record"]["execution"]["job_status"], "interrupted");
    assert_eq!(
        report["record"]["execution"]["error_code"],
        "job_interrupted"
    );
    assert_eq!(
        job_record(&fixture.bridge, &old_job)["status"],
        "interrupted"
    );
    let next = report["next_action"].as_str().expect("next action");
    assert!(
        next.starts_with(&format!("scalens cycle continue {id}   ")),
        "{next}"
    );
    assert_eq!(calls.get(), 1, "status reached the model");

    let continued = cycle::continue_execution(&accepted.dir).expect("first continue");
    assert_eq!(continued.record.state, State::ExecutionRunning);
    assert_eq!(continued.record.execution_attempts.len(), 1);
    assert_eq!(continued.record.execution_attempts[0].job_id, old_job);
    let continuation = execution_job(&continued);
    forge_unowned_running_job(&fixture.bridge, &continuation);
    let failed_again = cycle::status(&accepted.dir).expect("status after second owner loss");
    assert_eq!(failed_again.record.state, State::ExecutionFailed);
    assert_eq!(
        failed_again
            .record
            .execution
            .as_ref()
            .expect("execution")
            .job_status,
        "interrupted"
    );
    assert!(
        !cycle::next_action(&failed_again).contains("scalens cycle continue"),
        "{}",
        cycle::next_action(&failed_again)
    );
    let error = continue_refused(&fixture, &accepted.dir, "already continued");
    assert_eq!(refused_state(error), State::ExecutionFailed);
    assert_eq!(calls.get(), 1, "recovery reached the model");
}

/// An understanding turn has no continuation path after its owner is lost.
#[test]
fn status_recovers_an_unowned_understanding_without_offering_continue() {
    let fixture = Fixture::clean();
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    assert_eq!(started.record.state, State::UnderstandingRunning);
    let id = started.record.cycle_id.clone();
    let job = understanding_job(&started);
    forge_unowned_running_job(&fixture.bridge, &job);

    let output = cycle_cli("status", &started.dir, &["--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("status JSON");
    assert_eq!(report["state"], "understanding_failed");
    assert_eq!(
        report["record"]["understanding"]["job_status"],
        "interrupted"
    );
    assert_eq!(
        report["record"]["understanding"]["error_code"],
        "job_interrupted"
    );
    assert_eq!(job_record(&fixture.bridge, &job)["status"], "interrupted");
    let interrupted = cycle::status(&started.dir).expect("repeated status");
    let persisted = read(&started.dir.join(cycle::RECORD_FILE));
    let text = cycle::render(&interrupted);
    assert!(!text.contains("running for"), "{text}");
    assert!(text.contains("duration unknown"), "{text}");
    assert!(
        interrupted
            .record
            .understanding
            .as_ref()
            .unwrap()
            .finished_at
            .is_none()
    );
    let output = cycle_cli("status", &started.dir, &[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("running for"));
    assert_eq!(read(&started.dir.join(cycle::RECORD_FILE)), persisted);
    let next = report["next_action"].as_str().expect("next action");
    assert!(
        next.starts_with(&format!("scalens cycle finish {id} --verdict failed")),
        "{next}"
    );
    assert!(!next.contains("scalens cycle continue"), "{next}");
}

/// A provider retry time still ahead.
const LATER: &str = "2099-01-01T00:00:00Z";
/// A provider retry time long past.
const EARLIER: &str = "2000-01-01T00:00:00Z";

/// An execution turn stopped by a timeout continues once, and only by Root's
/// `continue`: the sealed delegation again, in the same session and retained
/// worktree, under its own request key and with a fixed context. A crash
/// before the cycle recorded the continuation replays the same job, and
/// `finish` captures the continuation, never the superseded attempt.
#[test]
fn an_interrupted_execution_continues_once_in_the_same_session() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = executed(&fixture, stopped("claude_timeout", None), &calls);
    let dir = failed.dir.clone();
    let id = failed.record.cycle_id.clone();
    let record_path = dir.join(cycle::RECORD_FILE);
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let old = failed.record.execution.clone().expect("execution");
    assert_eq!(old.error_code.as_deref(), Some("claude_timeout"));
    assert_eq!(old.retry_after, None);
    let failure = job_record(&fixture.bridge, &old.job_id);
    let details = &failure["error"]["details"];
    assert!(details["session_id"].is_string(), "{details}");
    assert!(details["retained_worktree"].is_string(), "{details}");
    assert!(details.get("retry_after").is_none(), "{details}");
    let continue_command = format!("scalens cycle continue {id}");
    let next = cycle::next_action(&failed);
    assert!(next.contains(&continue_command), "{next}");
    assert!(next.contains("--verdict failed"), "{next}");
    let output = cycle_cli("status", &dir, &[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("execution_failed"), "{stdout}");
    assert!(stdout.contains(&continue_command), "{stdout}");
    assert_eq!(job_ids(&fixture.bridge).len(), 2, "status dispatched");
    assert_eq!(calls.get(), 2);
    let before = read(&record_path);

    let continued = cycle::continue_execution(&dir).expect("continue");
    assert_eq!(continued.record.state, State::ExecutionRunning);
    let new = continued.record.execution.clone().expect("continuation");
    assert_ne!(new.job_id, old.job_id);
    let key = format!("scalens-cycle:{id}:execution-continuation-1");
    assert_eq!(new.request_key, key);
    assert_eq!(continued.record.execution_attempts, vec![old.clone()]);
    let last = continued.record.history.last().expect("history");
    assert_eq!(last.event, Event::ExecutionContinued);
    assert_eq!(last.from, Some(State::ExecutionFailed));
    assert_eq!(last.to, State::ExecutionRunning);
    assert_eq!(continued.record.last_error, None);

    // The same sealed object in the understanding session, and a context
    // that names the stopped job.
    let arguments = job_arguments(&fixture.bridge, &new.job_id);
    let sealed: Value =
        serde_json::from_slice(&read(&dir.join(cycle::SEALED_FILE))).expect("sealed JSON");
    let session = failed
        .record
        .understanding
        .as_ref()
        .and_then(|job| job.session_id.clone())
        .expect("understanding session");
    assert_eq!(arguments["phase"], "execution");
    assert_eq!(arguments["task"], PACKET_ID);
    assert_eq!(arguments["session_id"], json!(session));
    assert_eq!(arguments["prepared_delegation"], sealed);
    let context = arguments["context"].as_str().expect("context");
    assert!(context.starts_with("CONTINUATION"), "{context}");
    assert!(context.contains(&old.job_id), "{context}");
    assert!(context.contains("claude_timeout"), "{context}");
    for absent in ["model", "effort"] {
        assert!(arguments.get(absent).is_none(), "{absent} was sent");
    }
    assert_eq!(job_ids(&fixture.bridge).len(), 3);
    assert_eq!(calls.get(), 2, "continue reached the model");
    let text = cycle::render(&continued);
    let attempt_line = format!("  execution attempt 1: job {} failed", old.job_id);
    assert!(text.contains(&attempt_line), "{text}");

    // A crash after the bridge accepted the continuation and before the cycle
    // recorded it leaves the failed record; continuing it again returns the
    // same job under the same key.
    fs::write(&record_path, &before).expect("simulate the crash");
    let replayed = cycle::continue_execution(&dir).expect("continue after the crash");
    assert_eq!(execution_job(&replayed), new.job_id);
    assert_eq!(replayed.record.execution_attempts, vec![old.clone()]);
    assert_eq!(job_ids(&fixture.bridge).len(), 3, "the replay dispatched");

    drive(
        &fixture.bridge,
        &new.job_id,
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    let delivered = cycle::status(&dir).expect("status");
    assert_eq!(delivered.record.state, State::ExecutionReady);
    assert_eq!(calls.get(), 3);
    let error = continue_refused(&fixture, &dir, "continue needs execution_failed");
    assert_eq!(refused_state(error), State::ExecutionReady);

    let finished = cycle::finish(&dir, &finish_request("accepted", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    let latest = finished.record.execution.as_ref().expect("execution");
    let superseded = &finished.record.execution_attempts[0];
    assert_eq!(capture.phase, Phase::Execution);
    assert_eq!(capture.job_id, latest.job_id);
    assert_eq!(capture.job_id, new.job_id);
    assert_ne!(capture.job_id, superseded.job_id);
    let learning = LearningCycle::new(&fixture.learning);
    let rows = |job: &str| learning.bridge_job_rows(job).expect("rows");
    assert_eq!(rows(&new.job_id), vec![capture.experience_id.clone()]);
    assert!(rows(&old.job_id).is_empty(), "the attempt was captured");
    let path = finished
        .record
        .history
        .iter()
        .map(|step| step.to)
        .collect::<Vec<_>>();
    assert_eq!(
        path,
        [
            State::Prepared,
            State::UnderstandingRunning,
            State::UnderstandingReady,
            State::Sealed,
            State::ExecutionRunning,
            State::ExecutionFailed,
            State::ExecutionRunning,
            State::ExecutionReady,
            State::Captured,
        ]
    );
}

/// A continuation that stops again is never continued a second time: the
/// refusal writes nothing and dispatches nothing, `status` no longer offers
/// `continue`, and `finish` captures the latest attempt.
#[test]
fn a_continuation_that_stops_again_is_never_continued_twice() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = executed(&fixture, stopped("claude_timeout", None), &calls);
    let dir = failed.dir.clone();
    let record_path = dir.join(cycle::RECORD_FILE);
    let continued = cycle::continue_execution(&dir).expect("continue");
    let continuation = execution_job(&continued);
    drive(
        &fixture.bridge,
        &continuation,
        stopped("claude_timeout", None),
        &calls,
    );
    let again = cycle::status(&dir).expect("status");
    assert_eq!(again.record.state, State::ExecutionFailed);
    let latest = again.record.execution.as_ref().expect("execution");
    assert_eq!(latest.job_id, continuation);
    assert_eq!(latest.error_code.as_deref(), Some("claude_timeout"));
    assert_eq!(again.record.execution_attempts.len(), 1);

    let error = continue_refused(&fixture, &dir, "already continued");
    assert_eq!(refused_state(error), State::ExecutionFailed);
    let next = cycle::next_action(&again);
    assert!(!next.contains("scalens cycle continue"), "{next}");
    assert!(next.contains("--verdict failed"), "{next}");
    let before = read(&record_path);
    let output = cycle_cli("continue", &dir, &["--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("already continued"), "{stderr}");
    assert_eq!(read(&record_path), before, "the CLI wrote");
    assert_eq!(job_ids(&fixture.bridge).len(), 3, "the CLI dispatched");
    assert_eq!(calls.get(), 3);

    let finished = cycle::finish(&dir, &finish_request("failed", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.job_id, continuation);
}

/// Only an execution stopped before it finished, with the understanding
/// session and a retained worktree, continues. Every other cycle is refused
/// with the unmet condition, and nothing is written or dispatched.
#[test]
fn continue_refuses_every_other_cycle_without_writing() {
    let output = scalens(&["cycle".into()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("continue CYCLE [--json]"), "{stderr}");

    // A failure that is not an interruption.
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = executed(&fixture, stopped("claude_request_failed", None), &calls);
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let next = cycle::next_action(&failed);
    assert!(!next.contains("scalens cycle continue"), "{next}");
    let error = continue_refused(&fixture, &failed.dir, "not claude_request_failed");
    assert_eq!(refused_state(error), State::ExecutionFailed);

    // An interrupted execution, forged one condition at a time.
    let fixture = Fixture::clean();
    let failed = executed(&fixture, stopped("claude_timeout", None), &calls);
    let dir = failed.dir.clone();
    let record_path = dir.join(cycle::RECORD_FILE);
    let original = read(&record_path);
    forge(&dir, |record| {
        record["understanding"]["session_id"] = Value::Null;
    });
    let error = continue_refused(&fixture, &dir, "the understanding job's session_id");
    assert_eq!(refused_state(error), State::ExecutionFailed);

    fs::write(&record_path, &original).expect("restore");
    forge(&dir, |record| {
        record["execution"]["worktree"] = Value::Null;
        record["understanding"]["worktree"] = Value::Null;
    });
    let error = continue_refused(&fixture, &dir, "a retained worktree");
    assert_eq!(refused_state(error), State::ExecutionFailed);

    fs::write(&record_path, &original).expect("restore");
    forge(&dir, |record| {
        record["state"] = json!("sealed");
        record["execution"] = Value::Null;
        let history = record["history"].as_array_mut().expect("history");
        history.truncate(4);
    });
    let error = continue_refused(&fixture, &dir, "continue needs execution_failed");
    assert_eq!(refused_state(error), State::Sealed);

    // An understanding stopped by a timeout is no execution to continue.
    let fixture = Fixture::clean();
    let failed = understood(&fixture, stopped("claude_timeout", None), &calls);
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    let error = continue_refused(&fixture, &failed.dir, "continue needs execution_failed");
    assert_eq!(refused_state(error), State::UnderstandingFailed);
}

/// A provider retry time holds `resume` and `continue` until it passes, and
/// `status` names it; neither command waits or retries on its own. A retry
/// time that is not RFC3339 fails closed as a contract error.
#[test]
fn a_provider_retry_time_holds_resume_and_continue_until_it_passes() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let dir = accepted.dir.clone();
    let record_path = dir.join(cycle::RECORD_FILE);
    let execution = execution_job(&accepted);
    let retry = format!("retry after {LATER}");

    // A sealed cycle whose execution dispatch the bridge refused until later.
    refused_execution_dispatch(&dir, LATER);
    let sealed = cycle::status(&dir).expect("status");
    assert_eq!(sealed.record.state, State::Sealed);
    let waiting = format!("wait until {LATER}, then scalens cycle resume");
    let next = cycle::next_action(&sealed);
    assert!(next.starts_with(&waiting), "{next}");
    let text = cycle::render(&sealed);
    assert!(text.contains(&format!("({retry})")), "{text}");
    let before = read(&record_path);
    let error = cycle::resume(&dir).expect_err("resume before the retry time");
    assert!(error.to_string().contains(&retry), "{error}");
    assert_eq!(refused_state(error), State::Sealed);
    assert_eq!(read(&record_path), before, "a refused resume wrote");
    assert_eq!(job_ids(&fixture.bridge).len(), 2, "resume dispatched");

    refused_execution_dispatch(&dir, "soon");
    let before = read(&record_path);
    let error = cycle::resume(&dir).expect_err("resume with a malformed retry time");
    assert!(matches!(error, CycleError::Contract(_)), "{error}");
    assert_eq!(read(&record_path), before, "a refused resume wrote");

    // Once the retry time has passed, resume replays the pending dispatch.
    refused_execution_dispatch(&dir, EARLIER);
    let resumed = cycle::resume(&dir).expect("resume after the retry time");
    assert_eq!(resumed.record.state, State::ExecutionRunning);
    assert_eq!(resumed.record.last_error, None);
    assert_eq!(execution_job(&resumed), execution);
    assert_eq!(job_ids(&fixture.bridge).len(), 2);

    // An execution stopped until later.
    drive(
        &fixture.bridge,
        &execution,
        stopped("claude_timeout", Some(LATER)),
        &calls,
    );
    let failed = cycle::status(&dir).expect("status");
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let job = failed.record.execution.as_ref().expect("execution");
    assert_eq!(job.retry_after.as_deref(), Some(LATER));
    let text = cycle::render(&failed);
    assert!(text.contains(&retry), "{text}");
    let waiting = format!("wait until {LATER}, then scalens cycle continue");
    let next = cycle::next_action(&failed);
    assert!(next.starts_with(&waiting), "{next}");
    let error = continue_refused(&fixture, &dir, &retry);
    assert_eq!(refused_state(error), State::ExecutionFailed);

    forge(&dir, |record| {
        record["execution"]["retry_after"] = json!("soon");
    });
    let error = continue_refused(&fixture, &dir, "not an RFC3339 time");
    assert!(matches!(error, CycleError::Contract(_)), "{error}");
    let next = cycle::next_action(&cycle::status(&dir).expect("status"));
    assert!(!next.contains("scalens cycle continue"), "{next}");

    forge(&dir, |record| {
        record["execution"]["retry_after"] = json!(EARLIER);
    });
    let next = cycle::next_action(&cycle::status(&dir).expect("status"));
    assert!(next.starts_with("scalens cycle continue"), "{next}");
    let continued = cycle::continue_execution(&dir).expect("continue after the retry time");
    assert_eq!(continued.record.state, State::ExecutionRunning);
    assert_eq!(job_ids(&fixture.bridge).len(), 3);
    assert_eq!(calls.get(), 2, "a command reached the model");
}

/// A record written before continuations existed has neither
/// `execution_attempts` nor `retry_after`: it loads, encodes to the same
/// bytes, and a `status` that changes nothing leaves it alone. A history that
/// continued without a superseded attempt, or an attempt without its
/// continuation, is refused.
#[test]
fn records_without_continuations_keep_their_bytes_and_forged_ones_are_refused() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let dir = accepted.dir.clone();
    let record_path = dir.join(cycle::RECORD_FILE);
    let bytes = read(&record_path);
    let text = String::from_utf8_lossy(&bytes);
    for key in ["execution_attempts", "retry_after"] {
        assert!(!text.contains(key), "{key} was written: {text}");
    }
    let loaded = cycle::load(&dir).expect("load");
    let mut encoded = serde_json::to_vec_pretty(&loaded).expect("encode");
    encoded.push(b'\n');
    assert_eq!(encoded, bytes, "re-encoding changed the record");
    for _ in 0..3 {
        let outcome = cycle::status(&dir).expect("status");
        assert_eq!(outcome.record.state, State::ExecutionRunning);
        assert_eq!(read(&record_path), bytes, "status wrote");
    }

    drive(
        &fixture.bridge,
        &execution_job(&accepted),
        stopped("claude_timeout", None),
        &calls,
    );
    let failed = cycle::status(&dir).expect("status");
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let original = read(&record_path);
    forge(&dir, |record| {
        let history = record["history"].as_array_mut().expect("history");
        history.push(json!({
            "from": "execution_failed",
            "to": "execution_running",
            "event": "execution_continued",
            "at": "2026-09-24T10:00:00Z",
        }));
        record["state"] = json!("execution_running");
    });
    let error = cycle::load(&dir).expect_err("a continuation without its attempt");
    let text = error.to_string();
    assert!(text.contains("execution_attempts"), "{text}");
    let error = cycle::status(&dir).expect_err("status of the forged record");
    let text = error.to_string();
    assert!(text.contains("execution_attempts"), "{text}");

    fs::write(&record_path, &original).expect("restore");
    forge(&dir, |record| {
        let attempt = record["execution"].clone();
        record["execution_attempts"] = json!([attempt]);
    });
    let error = cycle::load(&dir).expect_err("an attempt without its continuation");
    let text = error.to_string();
    assert!(text.contains("execution_attempts"), "{text}");

    fs::write(&record_path, &original).expect("restore");
    assert_eq!(
        cycle::load(&dir).expect("load").state,
        State::ExecutionFailed
    );
}

// ------------------------------------------------------ preflight refusals --

/// A second prepared route to the fixture's model target.
const OTHER_ROUTE: &str = "claude-code-opus-5-xhigh-other";

/// The fixture manifest with [`OTHER_ROUTE`] beside [`ROUTE`].
fn manifest_with_other_route() -> Value {
    let mut manifest = manifest();
    let route = manifest["routes"][ROUTE].clone();
    manifest["routes"][OTHER_ROUTE] = route;
    manifest
}

/// A reroute of the cycle in `old` to [`OTHER_ROUTE`], with the fixture's
/// packet file.
fn reroute_request(fixture: &Fixture, old: &Path) -> cycle::RerouteRequest {
    let manifest = fixture.root.join("manifest-other.json");
    write_json(&manifest, &manifest_with_other_route());
    let mut selection = selection_request();
    selection["runtime_host_route_id"] = json!(OTHER_ROUTE);
    let selection_path = fixture.root.join("selection-other.json");
    write_json(&selection_path, &selection);
    cycle::RerouteRequest {
        cycle: old.to_path_buf(),
        start: StartRequest {
            selection_request: selection_path,
            manifest,
            ..fixture.request()
        },
    }
}

/// Every cycle directory in the default place of the bridge state.
fn cycle_dirs(bridge: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(bridge.join("cycles")) else {
        return Vec::new();
    };
    let mut dirs = entries
        .map(|entry| entry.expect("entry").path())
        .collect::<Vec<_>>();
    dirs.sort();
    dirs
}

/// `redispatch` refuses with a message naming `unmet`, and changes no cycle
/// file and no job.
fn redispatch_refused(fixture: &Fixture, dir: &Path, unmet: &str) -> CycleError {
    let record_path = dir.join(cycle::RECORD_FILE);
    let record = read(&record_path);
    let jobs = job_ids(&fixture.bridge);
    let error = cycle::redispatch(dir).expect_err("a refused redispatch");
    let text = error.to_string();
    assert!(text.contains(unmet), "{text}");
    assert_eq!(read(&record_path), record, "a refused redispatch wrote");
    assert_eq!(job_ids(&fixture.bridge), jobs, "redispatch dispatched");
    error
}

/// `reroute` refuses with a message naming `unmet`: it writes the old cycle
/// not at all, creates no new one and dispatches nothing.
fn reroute_refused(fixture: &Fixture, request: &cycle::RerouteRequest, unmet: &str) {
    let record_path = request.cycle.join(cycle::RECORD_FILE);
    let record = read(&record_path);
    let cycles = cycle_dirs(&fixture.bridge);
    let jobs = job_ids(&fixture.bridge);
    let error = cycle::reroute(request, &rules()).expect_err("a refused reroute");
    let text = error.to_string();
    assert!(text.contains(unmet), "{text}");
    assert_eq!(read(&record_path), record, "a refused reroute wrote");
    assert_eq!(cycle_dirs(&fixture.bridge), cycles, "a cycle was created");
    assert_eq!(job_ids(&fixture.bridge), jobs, "reroute dispatched");
}

/// An understanding turn a subscription preflight refused before any model
/// process started is repeated with the same prepared arguments under its own
/// key, never continued, and then runs as the first dispatch would have.
#[test]
fn a_preflight_refused_understanding_is_redispatched_with_the_same_arguments() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let refusal = preflight_refusal("subscription_quota_reserve", Some(EARLIER));
    let failed = understood(&fixture, refusal, &calls);
    let dir = failed.dir.clone();
    let id = failed.record.cycle_id.clone();
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    assert_eq!(calls.get(), 0, "the refused preflight reached the model");
    let refused = failed.record.understanding.clone().expect("job");
    assert_eq!(
        refused.error_code.as_deref(),
        Some("subscription_quota_reserve")
    );
    assert_eq!(refused.retry_after.as_deref(), Some(EARLIER));
    assert_eq!(refused.model_invoked, Some(false));
    let job = jobs::get(&fixture.bridge, &refused.job_id).expect("job");
    let evidence = &job["invocation_evidence"];
    assert_eq!(evidence["capture_state"], "absent_intent", "{evidence}");

    let redispatch = format!("scalens cycle redispatch {id}");
    let reroute = format!("scalens cycle reroute {id}");
    let next = cycle::next_action(&failed);
    assert!(next.starts_with(&redispatch), "{next}");
    assert!(next.contains(&reroute), "{next}");
    assert!(next.contains("--verdict failed"), "{next}");
    assert!(!next.contains("cycle continue"), "{next}");
    let output = cycle_cli("status", &dir, &["--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("status JSON");
    let reported = &report["record"]["understanding"];
    assert_eq!(reported["model_invoked"], json!(false), "{report}");
    let reported_next = report["next_action"].as_str().expect("next action");
    assert!(reported_next.starts_with(&redispatch), "{report}");

    let before = read(&dir.join(cycle::RECORD_FILE));
    let redispatched = cycle::redispatch(&dir).expect("redispatch");
    let record = &redispatched.record;
    assert_eq!(record.state, State::UnderstandingRunning);
    assert_eq!(record.preflight_refusals, vec![refused.clone()]);
    assert!(record.execution_attempts.is_empty());
    assert_eq!(record.last_error, None);
    let new = record.understanding.clone().expect("job");
    assert_ne!(new.job_id, refused.job_id);
    let key = format!("scalens-cycle:{id}:understanding-redispatch-1");
    assert_eq!(new.request_key, key);
    let last = record.history.last().expect("history");
    assert_eq!(last.event, Event::UnderstandingRedispatched);
    assert_eq!(last.from, Some(State::UnderstandingFailed));
    assert_eq!(job_ids(&fixture.bridge).len(), 2);

    // The same prepared object, checkout and flags as the refused dispatch:
    // no session and no context.
    let arguments = job_arguments(&fixture.bridge, &new.job_id);
    assert_eq!(arguments, job_arguments(&fixture.bridge, &refused.job_id));
    let prepared_bytes = read(&dir.join(cycle::PREPARED_FILE));
    let prepared: Value = serde_json::from_slice(&prepared_bytes).expect("prepared JSON");
    assert_eq!(arguments["phase"], "understanding");
    assert_eq!(arguments["prepared_delegation"], prepared);
    for absent in ["session_id", "context", "model", "effort"] {
        assert!(arguments.get(absent).is_none(), "{absent} was sent");
    }
    assert_eq!(calls.get(), 0, "redispatch reached the model");

    // A crash after the bridge accepted the redispatch and before the cycle
    // recorded it leaves the failed record; redispatching it again returns
    // the same job under the same key.
    fs::write(dir.join(cycle::RECORD_FILE), &before).expect("simulate the crash");
    let replayed = cycle::redispatch(&dir).expect("redispatch after the crash");
    assert_eq!(understanding_job(&replayed), new.job_id);
    assert_eq!(replayed.record.preflight_refusals, vec![refused.clone()]);
    assert_eq!(job_ids(&fixture.bridge).len(), 2, "the replay dispatched");

    drive(
        &fixture.bridge,
        &new.job_id,
        Reply::Text(understanding_text()),
        &calls,
    );
    let ready = cycle::status(&dir).expect("status");
    assert_eq!(ready.record.state, State::UnderstandingReady);
    assert_eq!(calls.get(), 1);
    assert_eq!(ready.record.preflight_refusals, vec![refused.clone()]);
    let delivered = ready.record.understanding.clone().expect("job");
    assert_eq!(delivered.model_invoked, Some(true));
    let text = cycle::render(&ready);
    let refusal_line = format!("preflight refusal 1: job {}", refused.job_id);
    assert!(text.contains(&refusal_line), "{text}");
    assert!(text.contains("no model process started"), "{text}");

    // The execution runs in the session of the redispatched turn.
    let accepted = cycle::accept(&dir, 0).expect("accept");
    assert_eq!(accepted.record.state, State::ExecutionRunning);
    let session = delivered.session_id.clone().expect("session");
    let arguments = job_arguments(&fixture.bridge, &execution_job(&accepted));
    assert_eq!(arguments["session_id"], json!(session));
    assert_eq!(calls.get(), 1, "accept reached the model");
}

/// An execution turn a subscription preflight refused is repeated with the
/// sealed object in the understanding session and no context. The one
/// continuation stays unspent: when the repeated turn then times out, it
/// continues once.
#[test]
fn a_preflight_refused_execution_is_redispatched_and_can_still_continue_once() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let refusal = preflight_refusal("provider_cooldown_active", Some(EARLIER));
    let failed = executed(&fixture, refusal, &calls);
    let dir = failed.dir.clone();
    let id = failed.record.cycle_id.clone();
    assert_eq!(failed.record.state, State::ExecutionFailed);
    assert_eq!(calls.get(), 1, "the refused preflight reached the model");
    let refused = failed.record.execution.clone().expect("job");
    assert_eq!(
        refused.error_code.as_deref(),
        Some("provider_cooldown_active")
    );
    assert_eq!(refused.model_invoked, Some(false));
    let redispatch = format!("scalens cycle redispatch {id}");
    let next = cycle::next_action(&failed);
    assert!(next.starts_with(&redispatch), "{next}");
    assert!(!next.contains("cycle continue"), "{next}");

    let redispatched = cycle::redispatch(&dir).expect("redispatch");
    let record = &redispatched.record;
    assert_eq!(record.state, State::ExecutionRunning);
    assert!(record.execution_attempts.is_empty());
    assert_eq!(record.preflight_refusals, vec![refused.clone()]);
    let new = record.execution.clone().expect("job");
    let key = format!("scalens-cycle:{id}:execution-redispatch-1");
    assert_eq!(new.request_key, key);
    let last = record.history.last().expect("history");
    assert_eq!(last.event, Event::ExecutionRedispatched);
    assert_eq!(last.from, Some(State::ExecutionFailed));

    // The sealed object in the understanding session, exactly as the refused
    // dispatch sent it, with no context.
    let arguments = job_arguments(&fixture.bridge, &new.job_id);
    assert_eq!(arguments, job_arguments(&fixture.bridge, &refused.job_id));
    let sealed: Value =
        serde_json::from_slice(&read(&dir.join(cycle::SEALED_FILE))).expect("sealed JSON");
    let session = failed
        .record
        .understanding
        .as_ref()
        .and_then(|job| job.session_id.clone())
        .expect("understanding session");
    assert_eq!(arguments["phase"], "execution");
    assert_eq!(arguments["session_id"], json!(session));
    assert_eq!(arguments["prepared_delegation"], sealed);
    assert!(arguments.get("context").is_none(), "{arguments}");
    assert_eq!(calls.get(), 1, "redispatch reached the model");

    // The repeated turn times out; its one continuation is still there.
    drive(
        &fixture.bridge,
        &new.job_id,
        stopped("claude_timeout", None),
        &calls,
    );
    let timed_out = cycle::status(&dir).expect("status");
    assert_eq!(timed_out.record.state, State::ExecutionFailed);
    let continue_command = format!("scalens cycle continue {id}");
    let next = cycle::next_action(&timed_out);
    assert!(next.contains(&continue_command), "{next}");
    assert!(!next.contains("cycle redispatch"), "{next}");
    let error = redispatch_refused(&fixture, &dir, "not claude_timeout");
    assert_eq!(refused_state(error), State::ExecutionFailed);

    let continued = cycle::continue_execution(&dir).expect("continue");
    let record = &continued.record;
    assert_eq!(record.state, State::ExecutionRunning);
    let stopped_job = timed_out.record.execution.clone().expect("job");
    assert_eq!(record.execution_attempts, vec![stopped_job]);
    assert_eq!(record.preflight_refusals, vec![refused.clone()]);
    let continuation = record.execution.clone().expect("job");
    let key = format!("scalens-cycle:{id}:execution-continuation-1");
    assert_eq!(continuation.request_key, key);
    drive(
        &fixture.bridge,
        &continuation.job_id,
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    let delivered = cycle::status(&dir).expect("status");
    assert_eq!(delivered.record.state, State::ExecutionReady);
    assert_eq!(calls.get(), 3);

    let finished = cycle::finish(&dir, &finish_request("accepted", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.job_id, continuation.job_id);
    let events = finished
        .record
        .history
        .iter()
        .map(|step| step.event)
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        [
            Event::Prepared,
            Event::UnderstandingDispatched,
            Event::UnderstandingDelivered,
            Event::Accepted,
            Event::ExecutionDispatched,
            Event::ExecutionFailed,
            Event::ExecutionRedispatched,
            Event::ExecutionFailed,
            Event::ExecutionContinued,
            Event::ExecutionDelivered,
            Event::Captured,
        ]
    );
}

#[test]
fn a_refused_continuation_redispatches_with_its_original_context() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = executed(&fixture, stopped("claude_timeout", None), &calls);
    let continued = cycle::continue_execution(&failed.dir).expect("continue");
    let continuation = continued.record.execution.as_ref().expect("continuation");
    let original = job_arguments(&fixture.bridge, &continuation.job_id);
    assert!(original["context"].as_str().is_some_and(|text| {
        text.contains(
            &failed
                .record
                .execution
                .as_ref()
                .expect("interrupted")
                .job_id,
        )
    }));
    drive(
        &fixture.bridge,
        &continuation.job_id,
        preflight_refusal("subscription_quota_reserve", None),
        &calls,
    );
    let refused = cycle::status(&failed.dir).expect("status");
    assert_eq!(refused.record.state, State::ExecutionFailed);
    let redispatched = cycle::redispatch(&failed.dir).expect("redispatch continuation");
    assert_eq!(
        job_arguments(&fixture.bridge, &execution_job(&redispatched)),
        original
    );
}

#[test]
fn failed_commands_observe_the_later_dispatch_refusal_retry_time() {
    let calls = Rc::new(Cell::new(0));
    let fixture = Fixture::clean();
    let failed = executed(&fixture, stopped("claude_timeout", Some(EARLIER)), &calls);
    forge(&failed.dir, |record| {
        record["last_error"] = json!({
            "action": "dispatch execution", "code": "provider_cooldown_active",
            "message": "The provider pause is active.", "at": "2026-09-24T10:00:00Z",
            "retry_after": LATER,
        });
    });
    let next = cycle::next_action(&cycle::status(&failed.dir).expect("status"));
    assert!(next.starts_with(&format!("wait until {LATER}")), "{next}");
    continue_refused(&fixture, &failed.dir, &format!("retry after {LATER}"));

    let fixture = Fixture::clean();
    let failed = understood(
        &fixture,
        preflight_refusal("subscription_quota_reserve", Some(EARLIER)),
        &calls,
    );
    forge(&failed.dir, |record| {
        record["last_error"] = json!({
            "action": "dispatch understanding", "code": "provider_cooldown_active",
            "message": "The provider pause is active.", "at": "2026-09-24T10:00:00Z",
            "retry_after": LATER,
        });
    });
    let next = cycle::next_action(&cycle::status(&failed.dir).expect("status"));
    assert!(next.starts_with(&format!("wait until {LATER}")), "{next}");
    redispatch_refused(&fixture, &failed.dir, &format!("retry after {LATER}"));
}

#[test]
fn a_refused_dispatch_records_redacted_provider_text() {
    let fixture = Fixture::clean();
    let stray = fixture.source.join("stray.txt");
    fs::write(&stray, b"changed source\n").expect("stray file");
    let mut request = fixture.request();
    let dir = fixture.root.join("prepared-for-redaction");
    request.cycle_dir = Some(dir.clone());
    assert!(matches!(
        cycle::start(&request, &rules()),
        Err(CycleError::Dispatch { .. })
    ));
    fs::remove_file(&stray).expect("restore source");
    forge(&dir, |record| {
        record["source_cwd"] = json!("/private/tmp/Bearer abc.def/missing");
    });
    assert!(matches!(
        cycle::resume(&dir),
        Err(CycleError::Dispatch { .. })
    ));
    let recorded = cycle::load(&dir).expect("load");
    let message = &recorded.last_error.expect("refusal").message;
    assert!(message.contains("[REDACTED]"), "{message}");
    assert!(!message.contains("abc.def"), "{message}");
}

/// Even an observed failed/absent native launch cannot turn an existing
/// intent into redispatch permission. Intent-only remains conservative.
#[test]
fn launch_diagnostics_never_allow_redispatch_of_an_existing_intent() {
    for launch in [
        None,
        Some("launch_failed"),
        Some("not_launched"),
        Some("not_observed"),
        Some("launched"),
    ] {
        let fixture = Fixture::clean();
        let calls = Rc::new(Cell::new(0));
        let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
        let pending = cycle::accept(&ready.dir, 0).expect("accept");
        let job = pending.record.execution.as_ref().unwrap();
        drive(
            &fixture.bridge,
            &job.job_id,
            stopped("subscription_quota_reserve", None),
            &calls,
        );
        let outcome_path = fixture
            .bridge
            .join("invocations")
            .join(&job.job_id)
            .join("outcome.json");
        match launch {
            None => fs::remove_file(&outcome_path).unwrap(),
            Some(launch) => {
                let mut outcome: Value = serde_json::from_slice(&read(&outcome_path)).unwrap();
                outcome["process"]["launch"] = json!(launch);
                write_json(&outcome_path, &outcome);
            }
        }
        let refreshed = cycle::status(&pending.dir).expect("first terminal status");
        let current = refreshed.record.execution.as_ref().unwrap();
        assert_eq!(current.model_invoked, Some(true));
        assert_eq!(
            current.launch_observation.as_str(),
            launch.unwrap_or("unknown")
        );
        let next = cycle::next_action(&refreshed);
        assert!(!next.contains("cycle redispatch"), "{next}");
        assert!(!next.contains("cycle reroute"), "{next}");
        let record = read(&pending.dir.join(cycle::RECORD_FILE));
        let jobs_before = job_ids(&fixture.bridge);
        redispatch_refused(&fixture, &pending.dir, "records an invocation intent");
        assert_eq!(read(&pending.dir.join(cycle::RECORD_FILE)), record);
        assert_eq!(job_ids(&fixture.bridge), jobs_before);
        assert_eq!(calls.get(), 2, "diagnostic permitted another model call");
    }
}

/// Malformed launch evidence keeps the bridge's typed refusal and writes
/// neither the cycle nor its terminal job or immutable evidence.
#[test]
fn malformed_launch_evidence_refuses_status_without_saving_the_cycle() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let pending = cycle::accept(&ready.dir, 0).unwrap();
    let job = pending.record.execution.as_ref().unwrap();
    drive(&fixture.bridge, &job.job_id, Reply::Fail, &calls);
    let outcome_path = fixture
        .bridge
        .join("invocations")
        .join(&job.job_id)
        .join("outcome.json");
    let mut outcome: Value = serde_json::from_slice(&read(&outcome_path)).unwrap();
    let record = read(&pending.dir.join(cycle::RECORD_FILE));
    let stored_job = job_record(&fixture.bridge, &job.job_id);
    for malformed in [
        json!(null),
        json!(false),
        json!("unknown"),
        json!("private raw payload"),
    ] {
        outcome["process"]["launch"] = malformed;
        write_json(&outcome_path, &outcome);
        let evidence_before = read(&outcome_path);
        let error = cycle::status(&pending.dir).expect_err("malformed evidence");
        match error {
            CycleError::Bridge { error, .. } => {
                assert_eq!(error.code, "invocation_evidence_invalid");
                assert!(!error.message.contains("private raw payload"));
            }
            other => panic!("wrong typed refusal: {other}"),
        }
        assert_eq!(read(&pending.dir.join(cycle::RECORD_FILE)), record);
        assert_eq!(job_record(&fixture.bridge, &job.job_id), stored_job);
        assert_eq!(read(&outcome_path), evidence_before);
        assert_eq!(calls.get(), 2);
    }
}

/// C-P3-malformed-no-write: owner-loss recovery must validate existing
/// evidence before rewriting a Running job. Ordinary owner loss still recovers.
#[test]
fn malformed_launch_evidence_refuses_owner_loss_before_job_or_cycle_writes() {
    use fs2::FileExt;

    let control = Fixture::clean();
    let started = cycle::start(&control.request(), &rules()).expect("control start");
    let job_id = understanding_job(&started);
    forge_unowned_running_job(&control.bridge, &job_id);
    let recovered = cycle::status(&started.dir).expect("normal owner-loss recovery");
    assert_eq!(recovered.record.state, State::UnderstandingFailed);
    assert_eq!(
        job_record(&control.bridge, &job_id)["status"],
        "interrupted"
    );

    let fixture = Fixture::clean();
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let job_id = understanding_job(&started);
    forge_unowned_running_job(&fixture.bridge, &job_id);
    let job_path = fixture.bridge.join("jobs").join(format!("{job_id}.json"));
    let lease = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(job_path.with_extension("worker.lock"))
        .unwrap();
    lease
        .try_lock_exclusive()
        .expect("the Running job has no owner lease");
    FileExt::unlock(&lease).unwrap();
    let invocation = TaskEvidence::create(
        &fixture.bridge,
        Uuid::parse_str(&job_id).unwrap(),
        Map::new(),
    )
    .unwrap();
    invocation.publish_outcome(None).unwrap();
    let handle = invocation.handle();
    let outcome_path = Path::new(handle["outcome"].as_str().unwrap());
    let mut outcome: Value = serde_json::from_slice(&read(outcome_path)).unwrap();
    outcome["process"]["launch"] = json!("unknown");
    write_json(outcome_path, &outcome);
    let evidence_paths: Vec<_> = ["intent", "outcome", "stdout", "stderr"]
        .into_iter()
        .map(|field| PathBuf::from(handle[field].as_str().unwrap()))
        .collect();
    let evidence_before: Vec<_> = evidence_paths.iter().map(|path| read(path)).collect();
    let cycle_path = started.dir.join(cycle::RECORD_FILE);
    let cycle_before = read(&cycle_path);
    let job_before = read(&job_path);
    assert_eq!(job_record(&fixture.bridge, &job_id)["status"], "running");

    let error = cycle::status(&started.dir)
        .expect_err("malformed evidence must refuse owner-loss recovery");
    match error {
        CycleError::Bridge { error, .. } => assert_eq!(error.code, "invocation_evidence_invalid"),
        other => panic!("wrong typed refusal: {other}"),
    }
    assert_eq!(read(&cycle_path), cycle_before, "refusal wrote the cycle");
    assert_eq!(
        evidence_paths
            .iter()
            .map(|path| read(path))
            .collect::<Vec<_>>(),
        evidence_before,
        "refusal wrote invocation evidence"
    );
    assert_eq!(
        job_ids(&fixture.bridge),
        vec![job_id.clone()],
        "refusal dispatched another job"
    );
    assert!(
        read(&job_path) == job_before,
        "C-P3-malformed-no-write: refusal rewrote Running job as {}",
        job_record(&fixture.bridge, &job_id)["status"]
    );
}

/// Only a failed turn a subscription preflight refused before any model
/// process started, once its retry time has passed, is redispatched. Every
/// other cycle is refused with the unmet condition, and nothing is written or
/// dispatched.
#[test]
fn redispatch_refuses_every_other_cycle_without_writing() {
    let output = scalens(&["cycle".into()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("redispatch CYCLE [--json]"), "{stderr}");
    assert!(stderr.contains("reroute CYCLE --packet FILE"), "{stderr}");
    let calls = Rc::new(Cell::new(0));

    // A turn stopped after its model call began.
    let fixture = Fixture::clean();
    let failed = executed(&fixture, stopped("claude_timeout", None), &calls);
    let next = cycle::next_action(&failed);
    assert!(!next.contains("cycle redispatch"), "{next}");
    let error = redispatch_refused(&fixture, &failed.dir, "not claude_timeout");
    assert_eq!(refused_state(error), State::ExecutionFailed);
    let record_path = failed.dir.join(cycle::RECORD_FILE);
    let before = read(&record_path);
    let output = cycle_cli("redispatch", &failed.dir, &["--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not claude_timeout"), "{stderr}");
    assert_eq!(read(&record_path), before, "the CLI wrote");

    // A preflight code on a job whose invocation evidence records an intent:
    // the call began, so a model process may have run.
    let fixture = Fixture::clean();
    let refusal = stopped("subscription_quota_reserve", None);
    let failed = executed(&fixture, refusal, &calls);
    let job = failed.record.execution.clone().expect("job");
    assert_eq!(job.model_invoked, Some(true));
    let recorded = jobs::get(&fixture.bridge, &job.job_id).expect("job");
    let evidence = &recorded["invocation_evidence"];
    assert_ne!(evidence["capture_state"], "absent_intent", "{evidence}");
    let next = cycle::next_action(&failed);
    assert!(!next.contains("cycle redispatch"), "{next}");
    assert!(!next.contains("cycle reroute"), "{next}");
    redispatch_refused(&fixture, &failed.dir, "records an invocation intent");

    // The same code on a job whose invocation evidence the record lacks.
    let fixture = Fixture::clean();
    let refusal = preflight_refusal("subscription_quota_reserve", None);
    let failed = understood(&fixture, refusal, &calls);
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    forge(&failed.dir, |record| {
        let job = record["understanding"].as_object_mut().expect("job");
        job.remove("model_invoked");
    });
    redispatch_refused(&fixture, &failed.dir, "records no invocation evidence");

    // A provider retry time still ahead.
    let fixture = Fixture::clean();
    let refusal = preflight_refusal("subscription_usage_unavailable", Some(LATER));
    let failed = understood(&fixture, refusal, &calls);
    let waiting = format!("wait until {LATER}, then scalens cycle redispatch");
    let next = cycle::next_action(&failed);
    assert!(next.starts_with(&waiting), "{next}");
    let retry = format!("retry after {LATER}");
    let error = redispatch_refused(&fixture, &failed.dir, &retry);
    assert_eq!(refused_state(error), State::UnderstandingFailed);

    // A prepared cycle whose understanding dispatch the bridge refused.
    let fixture = Fixture::clean();
    let stray = fixture.source.join("stray.txt");
    fs::write(&stray, b"moved the source\n").expect("stray file");
    let mut request = fixture.request();
    let dir = fixture.root.join("prepared-cycle");
    request.cycle_dir = Some(dir.clone());
    cycle::start(&request, &rules()).expect_err("stale source");
    fs::remove_file(&stray).expect("restore the source");
    let error = redispatch_refused(&fixture, &dir, "redispatch needs understanding_failed");
    assert_eq!(refused_state(error), State::Prepared);

    // A sealed cycle, then the same cycle delivered, then captured.
    let fixture = Fixture::clean();
    let ready = understood(&fixture, Reply::Text(understanding_text()), &calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    let dir = accepted.dir.clone();
    refused_execution_dispatch(&dir, EARLIER);
    let error = redispatch_refused(&fixture, &dir, "redispatch needs understanding_failed");
    assert_eq!(refused_state(error), State::Sealed);
    let resumed = cycle::resume(&dir).expect("resume");
    drive(
        &fixture.bridge,
        &execution_job(&resumed),
        Reply::Text(EXECUTION_TEXT.to_owned()),
        &calls,
    );
    let delivered = cycle::status(&dir).expect("status");
    assert_eq!(delivered.record.state, State::ExecutionReady);
    let error = redispatch_refused(&fixture, &dir, "redispatch needs understanding_failed");
    assert_eq!(refused_state(error), State::ExecutionReady);
    cycle::finish(&dir, &finish_request("accepted", "worker")).expect("finish");
    let error = redispatch_refused(&fixture, &dir, "redispatch needs understanding_failed");
    assert_eq!(refused_state(error), State::Captured);
}

/// A cycle redispatches at most three times. Its fourth refused turn still
/// offers `reroute` and `finish`, and no refused preflight reached the model.
#[test]
fn a_cycle_redispatches_at_most_three_times() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let refusal = || preflight_refusal("subscription_usage_unavailable", None);
    let failed = understood(&fixture, refusal(), &calls);
    let dir = failed.dir.clone();
    let id = failed.record.cycle_id.clone();
    for number in 1..=3 {
        let redispatched = cycle::redispatch(&dir).expect("redispatch");
        let job = redispatched.record.understanding.clone().expect("job");
        let key = format!("scalens-cycle:{id}:understanding-redispatch-{number}");
        assert_eq!(job.request_key, key);
        drive(&fixture.bridge, &job.job_id, refusal(), &calls);
        let again = cycle::status(&dir).expect("status");
        assert_eq!(again.record.state, State::UnderstandingFailed);
        assert_eq!(again.record.preflight_refusals.len(), number);
    }
    let failed = cycle::status(&dir).expect("status");
    let reroute = format!("scalens cycle reroute {id}");
    let next = cycle::next_action(&failed);
    assert!(!next.contains("cycle redispatch"), "{next}");
    assert!(next.starts_with(&reroute), "{next}");
    assert!(next.contains("--verdict failed"), "{next}");
    let error = redispatch_refused(&fixture, &dir, "at most 3 redispatches");
    assert_eq!(refused_state(error), State::UnderstandingFailed);
    assert_eq!(job_ids(&fixture.bridge).len(), 4);
    assert_eq!(calls.get(), 0, "a refused preflight reached the model");
}

/// A cycle a subscription preflight refused moves its frozen packet to
/// another route: a new cycle through `start`, with its own preparation and
/// understanding turn, linked both ways; the old cycle is abandoned and can be
/// finished. Every other reroute is refused without writing either cycle.
#[test]
fn a_preflight_refused_cycle_is_rerouted_through_a_new_cycle() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let refusal = preflight_refusal("subscription_quota_reserve", Some(LATER));
    let failed = executed(&fixture, refusal, &calls);
    assert_eq!(failed.record.state, State::ExecutionFailed);
    let old_dir = failed.dir.clone();
    let old_id = failed.record.cycle_id.clone();
    let old_path = old_dir.join(cycle::RECORD_FILE);
    let refused = failed.record.execution.clone().expect("job");
    assert_eq!(refused.model_invoked, Some(false));
    let reroute = format!("scalens cycle reroute {old_id}");
    let next = cycle::next_action(&failed);
    assert!(next.contains(&reroute), "{next}");
    let request = reroute_request(&fixture, &old_dir);

    // Another packet file and the same route are refused.
    let packet = read(&fixture.root.join("packet.json"));
    let mut changed: Value = serde_json::from_slice(&packet).expect("packet JSON");
    changed["outcome"] = json!("Edit another bounded file.");
    let changed_path = fixture.root.join("packet-changed.json");
    write_json(&changed_path, &changed);
    let mut other_packet = reroute_request(&fixture, &old_dir);
    other_packet.start.packet = changed_path;
    reroute_refused(&fixture, &other_packet, "the packet of the refused cycle");
    let mut same_route = reroute_request(&fixture, &old_dir);
    same_route.start.selection_request = fixture.root.join("selection.json");
    reroute_refused(&fixture, &same_route, "another route than");
    let cli_dir = fixture.root.join("cli-cycle");
    let mut args: Vec<OsString> = vec!["cycle".into(), "reroute".into(), old_dir.clone().into()];
    args.extend(fixture.start_args(&cli_dir).into_iter().skip(2));
    let before = read(&old_path);
    let output = scalens(&args);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("another route than"), "{stderr}");
    assert_eq!(read(&old_path), before, "the CLI wrote");
    assert!(!cli_dir.exists(), "the CLI created a cycle");

    // An old cycle stopped after its model call began, and one that delivered.
    let other = Fixture::clean();
    let timed_out = executed(&other, stopped("claude_timeout", None), &calls);
    let timed_out_request = reroute_request(&other, &timed_out.dir);
    reroute_refused(&other, &timed_out_request, "not claude_timeout");
    let third = Fixture::clean();
    let delivered = executed(&third, Reply::Text(EXECUTION_TEXT.to_owned()), &calls);
    assert_eq!(delivered.record.state, State::ExecutionReady);
    let delivered_request = reroute_request(&third, &delivered.dir);
    reroute_refused(&third, &delivered_request, "needs understanding_failed");

    // The reroute: a new cycle on the other route, through `start`, with its
    // own preparation and understanding turn.
    let calls_before = calls.get();
    let old_prepared = read(&old_dir.join(cycle::PREPARED_FILE));
    let rerouted = cycle::reroute(&request, &rules()).expect("reroute");
    let new = &rerouted.record;
    assert_ne!(rerouted.dir, old_dir);
    assert_eq!(new.state, State::UnderstandingRunning);
    assert_eq!(new.route.route_id, OTHER_ROUTE);
    assert_eq!(new.packet, failed.record.packet);
    assert!(new.receipt.is_none() && new.sealed.is_none());
    let from = cycle::ReroutedFrom {
        cycle_id: old_id.clone(),
        job_id: refused.job_id.clone(),
        error_code: "subscription_quota_reserve".to_owned(),
    };
    assert_eq!(new.rerouted_from, Some(from));
    assert_eq!(new.rerouted_to, None);
    let path: Vec<State> = new.history.iter().map(|step| step.to).collect();
    assert_eq!(path, [State::Prepared, State::UnderstandingRunning]);
    let arguments = job_arguments(&fixture.bridge, &understanding_job(&rerouted));
    let new_prepared = read(&rerouted.dir.join(cycle::PREPARED_FILE));
    let prepared: Value = serde_json::from_slice(&new_prepared).expect("prepared JSON");
    assert_eq!(arguments["phase"], "understanding");
    assert_eq!(arguments["prepared_delegation"], prepared);
    assert!(arguments.get("session_id").is_none(), "{arguments}");
    assert_eq!(prepared["route_identity"]["route_id"], OTHER_ROUTE);
    assert_ne!(new_prepared, old_prepared);
    let reloaded = cycle::load(&rerouted.dir).expect("load");
    assert_eq!(reloaded.rerouted_from, new.rerouted_from);
    let rerouted_from = format!("rerouted from: cycle {old_id}");
    let new_text = cycle::render(&rerouted);
    assert!(new_text.contains(&rerouted_from), "{new_text}");
    assert_eq!(calls.get(), calls_before, "reroute reached the model");

    // The old cycle is abandoned with its link, and finish captures the job
    // the preflight refused.
    let old = cycle::status(&old_dir).expect("status");
    assert_eq!(old.record.state, State::Abandoned);
    let to = cycle::ReroutedTo {
        cycle_id: new.cycle_id.clone(),
    };
    assert_eq!(old.record.rerouted_to, Some(to));
    let last = old.record.history.last().expect("history");
    assert_eq!(last.event, Event::Rerouted);
    assert_eq!(last.from, Some(State::ExecutionFailed));
    let rerouted_to = format!("rerouted to: cycle {}", new.cycle_id);
    let old_text = cycle::render(&old);
    assert!(old_text.contains(&rerouted_to), "{old_text}");
    let next = cycle::next_action(&old);
    assert!(next.contains("scalens cycle finish"), "{next}");
    reroute_refused(&fixture, &request, "needs understanding_failed");
    let judgment = finish_request("abandoned", "environment");
    let finished = cycle::finish(&old_dir, &judgment).expect("finish");
    assert_eq!(finished.record.state, State::Captured);
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.job_id, refused.job_id);
    assert_eq!(finished.record.rerouted_to, old.record.rerouted_to);
}

#[test]
fn reroute_replays_a_started_cycle_from_its_durable_intent() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = understood(
        &fixture,
        preflight_refusal("subscription_quota_reserve", None),
        &calls,
    );
    let request = reroute_request(&fixture, &failed.dir);
    let new_dir = fixture.root.join("reserved-reroute");
    forge(&failed.dir, |record| {
        record["reroute_intent"] = json!({
            "cycle_dir": new_dir.display().to_string(), "route_id": OTHER_ROUTE,
        });
    });
    let mut start_request = request.start.clone();
    start_request.cycle_dir = Some(new_dir.clone());
    let started = cycle::start(&start_request, &rules()).expect("start before process stop");
    let initial_job = understanding_job(&started);
    let jobs_before = job_ids(&fixture.bridge);
    let mut replay = request;
    replay.start.cycle_dir = Some(new_dir.clone());
    let rerouted = cycle::reroute(&replay, &rules()).expect("replay reroute");
    assert_eq!(rerouted.dir, new_dir);
    assert_eq!(understanding_job(&rerouted), initial_job);
    assert_eq!(job_ids(&fixture.bridge), jobs_before);
    assert_eq!(
        cycle_dirs(&fixture.bridge),
        vec![failed.dir.clone()],
        "created another cycle"
    );
    let old = cycle::load(&failed.dir).expect("old cycle");
    assert_eq!(old.state, State::Abandoned);
    assert_eq!(
        old.rerouted_to.as_ref().expect("old link").cycle_id,
        rerouted.record.cycle_id
    );
    assert_eq!(
        rerouted
            .record
            .rerouted_from
            .as_ref()
            .expect("new link")
            .cycle_id,
        old.cycle_id
    );
}

#[test]
fn reroute_refuses_a_new_cycle_that_froze_another_packet_or_the_old_route() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = understood(
        &fixture,
        preflight_refusal("subscription_quota_reserve", None),
        &calls,
    );
    let mut request = reroute_request(&fixture, &failed.dir);
    let new_dir = fixture.root.join("different-packet-cycle");
    request.start.cycle_dir = Some(new_dir.clone());
    forge(&failed.dir, |record| {
        record["reroute_intent"] = json!({
            "cycle_dir": new_dir.display().to_string(), "route_id": OTHER_ROUTE,
        });
    });
    let mut changed: Value = serde_json::from_slice(&read(&request.start.packet)).expect("packet");
    changed["outcome"] = json!("Another bounded result.");
    let changed_path = fixture.root.join("different-packet.json");
    write_json(&changed_path, &changed);
    let mut changed_request = request.start.clone();
    changed_request.packet = changed_path;
    let different = cycle::start(&changed_request, &rules()).expect("freeze changed packet");
    let old_before = read(&failed.dir.join(cycle::RECORD_FILE));
    let error = cycle::reroute(&request, &rules()).expect_err("different frozen packet");
    let text = error.to_string();
    assert!(text.contains(&failed.record.packet.digest), "{text}");
    assert!(text.contains(&different.record.packet.digest), "{text}");
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), old_before);
    assert_eq!(
        cycle::load(&failed.dir).expect("old").state,
        State::UnderstandingFailed
    );
    assert!(cycle::load(&new_dir).expect("new").rerouted_from.is_none());

    let old_route_dir = fixture.root.join("old-route-cycle");
    request.start.cycle_dir = Some(old_route_dir.clone());
    forge(&failed.dir, |record| {
        record["reroute_intent"]["cycle_dir"] = json!(old_route_dir.display().to_string());
    });
    let mut same_route = fixture.request();
    same_route.cycle_dir = Some(old_route_dir.clone());
    cycle::start(&same_route, &rules()).expect("freeze old route");
    let old_before = read(&failed.dir.join(cycle::RECORD_FILE));
    let error = cycle::reroute(&request, &rules()).expect_err("same frozen route");
    let text = error.to_string();
    assert!(text.contains(ROUTE), "{text}");
    assert!(text.contains(OTHER_ROUTE), "{text}");
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), old_before);
    assert!(
        cycle::load(&old_route_dir)
            .expect("new")
            .rerouted_from
            .is_none()
    );
}

#[test]
fn rerouted_execution_cycle_still_requires_its_execution_job() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = executed(
        &fixture,
        preflight_refusal("subscription_quota_reserve", None),
        &calls,
    );
    cycle::reroute(&reroute_request(&fixture, &failed.dir), &rules()).expect("reroute");
    forge(&failed.dir, |record| record["execution"] = Value::Null);
    let error = cycle::load(&failed.dir).expect_err("missing execution job");
    assert!(error.to_string().contains("lacks the evidence"), "{error}");
}

/// A record written before redispatches existed has neither `model_invoked`,
/// `preflight_refusals` nor `rerouted_*`: it loads, encodes to the same bytes,
/// and a `status` that changes nothing leaves it alone. A redispatch or a
/// reroute in the history without its record is refused, and so is a record
/// without its step.
#[test]
fn records_without_redispatches_keep_their_bytes_and_forged_ones_are_refused() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let refusal = preflight_refusal("provider_cooldown_active", None);
    let failed = executed(&fixture, refusal, &calls);
    let dir = failed.dir.clone();
    let path = dir.join(cycle::RECORD_FILE);
    forge(&dir, |record| {
        for phase in ["understanding", "execution"] {
            let job = record[phase].as_object_mut().expect("job");
            job.remove("model_invoked");
        }
    });
    let older = cycle::load(&dir).expect("an older record loads");
    let execution = older.execution.as_ref().expect("job");
    assert_eq!(execution.model_invoked, None);
    let mut bytes = serde_json::to_vec_pretty(&older).expect("encode");
    bytes.push(b'\n');
    fs::write(&path, &bytes).expect("write the record as an older build did");
    let text = String::from_utf8_lossy(&bytes);
    for key in [
        "model_invoked",
        "preflight_refusals",
        "rerouted_from",
        "rerouted_to",
        "reroute_intent",
    ] {
        assert!(!text.contains(key), "{key} was written: {text}");
    }
    for _ in 0..3 {
        let outcome = cycle::status(&dir).expect("status");
        assert_eq!(outcome.record, older);
        assert_eq!(read(&path), bytes, "status wrote");
    }

    // A redispatch without the refused job it superseded.
    forge(&dir, |record| {
        let history = record["history"].as_array_mut().expect("history");
        history.push(json!({
            "from": "execution_failed",
            "to": "execution_running",
            "event": "execution_redispatched",
            "at": "2026-09-24T10:00:00Z",
        }));
        record["state"] = json!("execution_running");
    });
    let error = cycle::load(&dir).expect_err("a redispatch without its refused job");
    let text = error.to_string();
    assert!(text.contains("preflight_refusals"), "{text}");
    let error = cycle::status(&dir).expect_err("status of the forged record");
    let text = error.to_string();
    assert!(text.contains("preflight_refusals"), "{text}");

    // A refused job without its redispatch.
    fs::write(&path, &bytes).expect("restore");
    forge(&dir, |record| {
        let refused = record["execution"].clone();
        record["preflight_refusals"] = json!([refused]);
    });
    let error = cycle::load(&dir).expect_err("a refused job without its redispatch");
    let text = error.to_string();
    assert!(text.contains("preflight_refusals"), "{text}");

    // A reroute without its link, and a link without its reroute.
    fs::write(&path, &bytes).expect("restore");
    forge(&dir, |record| {
        let history = record["history"].as_array_mut().expect("history");
        history.push(json!({
            "from": "execution_failed",
            "to": "abandoned",
            "event": "rerouted",
            "at": "2026-09-24T10:00:00Z",
        }));
        record["state"] = json!("abandoned");
    });
    let error = cycle::load(&dir).expect_err("a reroute without its link");
    let text = error.to_string();
    assert!(text.contains("rerouted_to"), "{text}");
    fs::write(&path, &bytes).expect("restore");
    forge(&dir, |record| {
        record["rerouted_to"] = json!({"cycle_id": Uuid::new_v4().to_string()});
    });
    let error = cycle::load(&dir).expect_err("a link without its reroute");
    let text = error.to_string();
    assert!(text.contains("rerouted_to"), "{text}");

    fs::write(&path, &bytes).expect("restore");
    assert_eq!(cycle::load(&dir).expect("load"), older);
}

// ------------------------------------------------------ Root hidden oracle --

/// `cycle wait` never holds the cycle lock while pausing, clips its last step
/// to the timeout, and a timeout changes neither the cycle nor the job.
#[test]
fn root_oracle_wait_pauses_unlocked_and_clips_the_last_step() {
    use std::time::Duration;
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let dir = started.dir.clone();
    let job = understanding_job(&started);
    let job_record = fixture.bridge.join("jobs").join(format!("{job}.json"));
    let record = read(&dir.join(cycle::RECORD_FILE));
    let queued = read(&job_record);

    let mut steps = Vec::new();
    let waited = cycle::wait(
        &dir,
        Duration::from_secs(20),
        Duration::from_secs(15),
        &mut |step| {
            // Another reader must get the lock while wait pauses.
            let inner = cycle::status(&dir).expect("status inside pause");
            assert_eq!(inner.record.state, State::UnderstandingRunning);
            steps.push(step);
        },
    )
    .expect("wait");
    assert_eq!(steps, vec![Duration::from_secs(15), Duration::from_secs(5)]);
    assert!(waited.timed_out);
    assert_eq!(waited.waited, Duration::from_secs(20));
    assert_eq!(waited.outcome.record.state, State::UnderstandingRunning);
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record, "wait wrote");
    assert_eq!(read(&job_record), queued, "wait changed the job");
    assert_eq!(calls.get(), 0);

    // Timeout zero: one poll, no pause.
    let mut paused = 0;
    let zero = cycle::wait(&dir, Duration::ZERO, Duration::from_secs(15), &mut |_| {
        paused += 1;
    })
    .expect("wait");
    assert!(zero.timed_out);
    assert_eq!(paused, 0);

    // jobs::wait over the same queued job times out without touching it.
    let mut job_steps = Vec::new();
    let (value, timed_out, job_waited) = jobs::wait(
        &fixture.bridge,
        &job,
        Duration::from_secs(30),
        Duration::from_secs(15),
        &mut |step| job_steps.push(step),
    )
    .expect("job wait");
    assert!(timed_out);
    assert_eq!(job_waited, Duration::from_secs(30));
    assert_eq!(job_steps, vec![Duration::from_secs(15); 2]);
    assert_eq!(value["status"], "queued");
    assert_eq!(read(&job_record), queued, "job wait changed the job");

    // The CLI reports the timeout as exit 4 with the wait key.
    let output = scalens(&[
        "cycle".into(),
        "wait".into(),
        dir.clone().into_os_string(),
        "--timeout-seconds".into(),
        "0".into(),
        "--json".into(),
    ]);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("wait JSON");
    assert_eq!(report["state"], "understanding_running");
    assert_eq!(report["wait"]["timed_out"], true);
    assert_eq!(report["wait"]["waited_seconds"], 0);

    // Out-of-range interval is a usage error before any read.
    let bad = scalens(&[
        "cycle".into(),
        "wait".into(),
        dir.clone().into_os_string(),
        "--interval-seconds".into(),
        "0".into(),
    ]);
    assert_eq!(bad.status.code(), Some(2), "{bad:?}");
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), record);
}

/// A job that delivers during the wait ends it at the next poll, and a
/// terminal job returns at once.
#[test]
fn root_oracle_wait_returns_when_the_job_delivers() {
    use std::time::Duration;
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    assert_default_reserve_free(&fixture.bridge);
    let started = cycle::start(&fixture.request(), &rules()).expect("start");
    let dir = started.dir.clone();
    let job = understanding_job(&started);

    let mut steps = Vec::new();
    let waited = cycle::wait(
        &dir,
        Duration::from_secs(600),
        Duration::from_secs(10),
        &mut |step| {
            if steps.is_empty() {
                drive(
                    &fixture.bridge,
                    &job,
                    Reply::Text(understanding_text()),
                    &calls,
                );
            }
            steps.push(step);
        },
    )
    .expect("wait");
    assert_eq!(steps, vec![Duration::from_secs(10)]);
    assert!(!waited.timed_out);
    assert_eq!(waited.waited, Duration::from_secs(10));
    assert_eq!(waited.outcome.record.state, State::UnderstandingReady);
    assert_eq!(calls.get(), 1);

    let mut paused = 0;
    let (value, timed_out, _) = jobs::wait(
        &fixture.bridge,
        &job,
        Duration::from_secs(60),
        Duration::from_secs(5),
        &mut |_| paused += 1,
    )
    .expect("job wait");
    assert!(!timed_out);
    assert_eq!(paused, 0);
    assert_eq!(value["status"], "completed");

    let output = scalens(&[
        "opus".into(),
        "job-wait".into(),
        "--job-id".into(),
        job.clone().into(),
        "--state-dir".into(),
        fixture.bridge.clone().into_os_string(),
        "--timeout-seconds".into(),
        "5".into(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("job JSON");
    assert_eq!(report["status"], "completed");
    assert_eq!(report["wait"]["timed_out"], false);
}

// ------------------------------------------------ Root hidden oracle (A) --

/// A provider whose model call fails with a chosen code, as a timed-out or
/// cut-off Claude Code turn does, optionally naming a retry time.
struct RootFailing {
    calls: Rc<Cell<u32>>,
    code: &'static str,
    retry_after: Option<&'static str>,
}

impl ExecutionProvider for RootFailing {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        Controlled {
            calls: self.calls.clone(),
            reply: Reply::Fail,
        }
        .preflight()
    }

    fn call(
        &mut self,
        _request: &ClaudeRequest,
        _preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        let details = self.retry_after.map(|at| ("retry_after", json!(at)));
        Err(BridgeError::with_detail_values(
            self.code,
            "The controlled turn stopped.",
            "Inspect.",
            details,
        ))
    }
}

fn root_drive_failing(
    bridge: &Path,
    job_id: &str,
    code: &'static str,
    retry_after: Option<&'static str>,
    calls: &Rc<Cell<u32>>,
) {
    let invocation = Uuid::parse_str(job_id).expect("job UUID");
    jobs::run_with_executor(bridge, job_id, |arguments: &Map<String, Value>| {
        let store = ProfileStore::new(bridge);
        store.initialize()?;
        let provider = RootFailing {
            calls: calls.clone(),
            code,
            retry_after,
        };
        ExecutionService::with_provider(store, provider)
            .execute_with_invocation(arguments, invocation)
    })
    .expect("the job outcome is recorded");
}

/// A sealed cycle whose execution failed with `code`.
fn root_failed_execution(
    fixture: &Fixture,
    code: &'static str,
    retry_after: Option<&'static str>,
    calls: &Rc<Cell<u32>>,
) -> cycle::Outcome {
    let ready = understood(fixture, Reply::Text(understanding_text()), calls);
    let accepted = cycle::accept(&ready.dir, 0).expect("accept");
    root_drive_failing(
        &fixture.bridge,
        &execution_job(&accepted),
        code,
        retry_after,
        calls,
    );
    let failed = cycle::status(&ready.dir).expect("status");
    assert_eq!(failed.record.state, State::ExecutionFailed);
    failed
}

#[test]
fn root_oracle_continue_runs_once_in_the_same_session_and_captures_the_last_attempt() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = root_failed_execution(&fixture, "claude_timeout", None, &calls);
    let dir = failed.dir.clone();
    let old = failed.record.execution.clone().expect("execution");
    assert_eq!(old.error_code.as_deref(), Some("claude_timeout"));
    assert!(
        cycle::next_action(&failed).contains("scalens cycle continue"),
        "{}",
        cycle::next_action(&failed)
    );
    let session = failed
        .record
        .understanding
        .as_ref()
        .unwrap()
        .session_id
        .clone()
        .expect("session");

    let continued = cycle::continue_execution(&dir).expect("continue");
    assert_eq!(continued.record.state, State::ExecutionRunning);
    assert_eq!(continued.record.execution_attempts, vec![old.clone()]);
    let new = continued.record.execution.clone().expect("new execution");
    assert_ne!(new.job_id, old.job_id);
    assert!(
        new.request_key.ends_with(":execution-continuation-1"),
        "{}",
        new.request_key
    );
    assert_eq!(
        continued.record.history.last().unwrap().event,
        cycle::Event::ExecutionContinued
    );
    let old_arguments = job_arguments(&fixture.bridge, &old.job_id);
    let arguments = job_arguments(&fixture.bridge, &new.job_id);
    assert_eq!(arguments["phase"], "execution");
    assert_eq!(arguments["session_id"], json!(session));
    assert_eq!(
        arguments["prepared_delegation"],
        old_arguments["prepared_delegation"]
    );
    let context = arguments["context"].as_str().expect("context");
    assert!(context.starts_with("CONTINUATION"), "{context}");
    assert!(
        context.contains(&old.job_id) && context.contains("claude_timeout"),
        "{context}"
    );
    assert_eq!(job_ids(&fixture.bridge).len(), 3);

    // The real bridge accepts the second execution turn of the same session.
    drive(
        &fixture.bridge,
        &new.job_id,
        Reply::Text(EXECUTION_TEXT.into()),
        &calls,
    );
    let ready = cycle::status(&dir).expect("status");
    assert_eq!(
        ready.record.state,
        State::ExecutionReady,
        "{:?}",
        ready.record.execution
    );
    assert!(cycle::render(&ready).contains("execution attempt 1:"));
    let finished = cycle::finish(&dir, &finish_request("accepted", "worker")).expect("finish");
    let capture = finished.record.capture.as_ref().expect("capture");
    assert_eq!(capture.job_id, new.job_id);
    assert_ne!(capture.job_id, old.job_id);
}

#[test]
fn root_oracle_a_second_continuation_and_other_failures_are_refused_without_writes() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = root_failed_execution(&fixture, "claude_output_incomplete", None, &calls);
    let dir = failed.dir.clone();
    let continued = cycle::continue_execution(&dir).expect("continue");
    root_drive_failing(
        &fixture.bridge,
        &execution_job(&continued),
        "claude_timeout",
        None,
        &calls,
    );
    let again = cycle::status(&dir).expect("status");
    assert_eq!(again.record.state, State::ExecutionFailed);
    assert!(!cycle::next_action(&again).contains("cycle continue"));
    let bytes = read(&dir.join(cycle::RECORD_FILE));
    let jobs_before = job_ids(&fixture.bridge);
    cycle::continue_execution(&dir).expect_err("a second continuation");
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), bytes);
    assert_eq!(job_ids(&fixture.bridge), jobs_before);
    let cli = cycle_cli("continue", &dir, &[]);
    assert_eq!(cli.status.code(), Some(2), "{cli:?}");
    assert_eq!(read(&dir.join(cycle::RECORD_FILE)), bytes);

    // A non-continuable code.
    let other = Fixture::clean();
    let failed = root_failed_execution(&other, "claude_request_failed", None, &calls);
    let bytes = read(&failed.dir.join(cycle::RECORD_FILE));
    let jobs_before = job_ids(&other.bridge);
    cycle::continue_execution(&failed.dir).expect_err("not continuable");
    assert!(!cycle::next_action(&failed).contains("cycle continue"));
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), bytes);
    assert_eq!(job_ids(&other.bridge), jobs_before);

    // A failed understanding is never continued.
    let third = Fixture::clean();
    let failed = understood(&third, Reply::Fail, &calls);
    assert_eq!(failed.record.state, State::UnderstandingFailed);
    let bytes = read(&failed.dir.join(cycle::RECORD_FILE));
    cycle::continue_execution(&failed.dir).expect_err("understanding");
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), bytes);
}

#[test]
fn root_oracle_retry_after_gates_continue_and_resume_and_is_shown() {
    let calls = Rc::new(Cell::new(0));
    let future = Fixture::clean();
    let failed = root_failed_execution(
        &future,
        "claude_timeout",
        Some("2099-01-01T00:00:00Z"),
        &calls,
    );
    let job = failed.record.execution.as_ref().unwrap();
    assert_eq!(job.retry_after.as_deref(), Some("2099-01-01T00:00:00Z"));
    assert!(cycle::render(&failed).contains("retry after 2099-01-01T00:00:00Z"));
    assert!(
        cycle::next_action(&failed).starts_with("wait until"),
        "{}",
        cycle::next_action(&failed)
    );
    let bytes = read(&failed.dir.join(cycle::RECORD_FILE));
    let error = cycle::continue_execution(&failed.dir).expect_err("before retry_after");
    assert!(
        error
            .to_string()
            .contains("retry after 2099-01-01T00:00:00Z"),
        "{error}"
    );
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), bytes);

    let past = Fixture::clean();
    let failed = root_failed_execution(
        &past,
        "claude_timeout",
        Some("2000-01-01T00:00:00Z"),
        &calls,
    );
    assert_eq!(
        cycle::continue_execution(&failed.dir)
            .expect("past")
            .record
            .state,
        State::ExecutionRunning
    );

    let garbage = Fixture::clean();
    let failed = root_failed_execution(&garbage, "claude_timeout", Some("tomorrow"), &calls);
    let bytes = read(&failed.dir.join(cycle::RECORD_FILE));
    cycle::continue_execution(&failed.dir).expect_err("unreadable retry_after");
    assert_eq!(read(&failed.dir.join(cycle::RECORD_FILE)), bytes);

    // resume honours last_error.retry_after on a refused dispatch.
    let fixture = Fixture::clean();
    assert_default_reserve_free(&fixture.bridge);
    let stray = fixture.source.join("stray.txt");
    fs::write(&stray, b"moved the source\n").expect("stray file");
    let mut request = fixture.request();
    let dir = fixture.root.join("retry-cycle");
    request.cycle_dir = Some(dir.clone());
    cycle::start(&request, &rules()).expect_err("stale source");
    fs::remove_file(&stray).expect("restore");
    let path = dir.join(cycle::RECORD_FILE);
    let set_retry = |at: &str| {
        let mut record: Value = serde_json::from_slice(&read(&path)).expect("record");
        record["last_error"]["retry_after"] = json!(at);
        write_json(&path, &record);
    };
    set_retry("2099-01-01T00:00:00Z");
    let prepared = cycle::status(&dir).expect("status");
    assert!(cycle::next_action(&prepared).starts_with("wait until"));
    assert!(cycle::render(&prepared).contains("(retry after 2099-01-01T00:00:00Z)"));
    let bytes = read(&path);
    let error = cycle::resume(&dir).expect_err("before retry_after");
    assert!(
        error
            .to_string()
            .contains("retry after 2099-01-01T00:00:00Z"),
        "{error}"
    );
    assert_eq!(read(&path), bytes);
    assert!(job_ids(&fixture.bridge).is_empty());
    set_retry("2000-01-01T00:00:00Z");
    assert_eq!(
        cycle::resume(&dir).expect("resume").record.state,
        State::UnderstandingRunning
    );
}

#[test]
fn root_oracle_old_records_stay_byte_identical_and_a_forged_history_is_refused() {
    let fixture = Fixture::clean();
    let calls = Rc::new(Cell::new(0));
    let failed = root_failed_execution(&fixture, "claude_timeout", None, &calls);
    let path = failed.dir.join(cycle::RECORD_FILE);
    let bytes = read(&path);
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(
        !text.contains("execution_attempts") && !text.contains("retry_after"),
        "{text}"
    );
    cycle::status(&failed.dir).expect("status");
    assert_eq!(read(&path), bytes, "status rewrote an unchanged record");

    let mut forged: Value = serde_json::from_slice(&bytes).expect("record");
    forged["state"] = json!("execution_running");
    forged["history"].as_array_mut().unwrap().push(json!({
        "from": "execution_failed", "to": "execution_running",
        "event": "execution_continued", "at": "2026-09-24T10:00:00Z"}));
    write_json(&path, &forged);
    cycle::load(&failed.dir).expect_err("continued without an attempt");
}

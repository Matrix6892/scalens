//! F4 stage 1: the controller-run self-check (`scalens.self-check.v1`).
//!
//! A controlled provider runs through the real execution application and
//! plays the model by writing into its retained worktree, so the call counts
//! show how often the model was reached. Every checkout is a real small Git
//! repository holding a tiny Cargo crate, and every recipe step runs the real
//! `cargo` under the real `/usr/bin/sandbox-exec`. The cases follow the
//! distinguishing cases of `docs/architecture/scalens-self-check-v1.md` that
//! apply before the automatic mechanical correction exists.
//!
//! A case that needs the sandbox is skipped only when `sandbox-exec` is
//! absent. Inside another Seatbelt sandbox the launcher exists but cannot
//! apply a nested profile; those cases then fail and name that cause.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use serde_json::{Map, Value, json};
#[path = "fixtures/decision_frame.rs"]
mod decision_frame;
use session_command_center_preview::brief;
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow, native_tmpdir_is_honored,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::prepared;
use session_command_center_preview::opus::profile::{ProfileStore, StoredEvent};
use session_command_center_preview::opus::self_check::{
    OUTPUT_TAIL_BYTES, SANDBOX_EXEC, STEP_HOME_MAX_BYTES,
};
use session_command_center_preview::opus::worktree::capture_git_source_epoch;
use tempfile::TempDir;

const ROUTE: &str = "claude-code-opus-5-xhigh";
const NOW: &str = "2026-09-22T10:00:00Z";
const PACKET_ID: &str = "scalens-f4-self-check-fixture";
const SKILL_NAMES: [&str; 2] = ["ponytail", "orch-worker"];
const WRITABLE_PATH: &str = "src";
const LIBRARY: &str = "src/lib.rs";
/// A synthetic Root-only file inside the fixture checkout.
const PROTECTED: &str = "gate/private_check.rs";
const COMMITTED_LIBRARY: &str = "pub fn add(left: u32, right: u32) -> u32 {\n    left + right\n}\n";

// ---------------------------------------------------------------- provider --

#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    call: Rc<Cell<u32>>,
    requests: Rc<RefCell<Vec<ClaudeRequest>>>,
}

impl Calls {
    fn observed(&self) -> (u32, u32) {
        (self.preflight.get(), self.call.get())
    }
}

/// Plays the model: each call writes `writes` into the retained worktree.
struct Controlled {
    calls: Calls,
    writes: Vec<(String, String)>,
}

fn usage() -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization: 12.5,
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
        maximum_relevant_utilization: 12.5,
    }
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "2.1.220 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: "claude-opus-5-5".into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: usage(),
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.call.set(self.calls.call.get() + 1);
        self.calls.requests.borrow_mut().push(request.clone());
        for (relative, contents) in &self.writes {
            let root = request.worktree_root.as_deref().expect("retained worktree");
            write(&Path::new(root).join(relative), contents.as_bytes());
        }
        Ok(ClaudeResponse {
            result: "Controlled delivery for Root's review.".into(),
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

fn execute(
    state: &Path,
    calls: &Calls,
    writes: &[(&str, String)],
    arguments: &Map<String, Value>,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        writes: writes
            .iter()
            .map(|(path, contents)| ((*path).to_owned(), contents.clone()))
            .collect(),
    };
    ExecutionService::with_provider(store, provider).execute(arguments)
}

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn git(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Self-check test",
            "-c",
            "user.email=self-check@invalid",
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

/// A real checkout that is itself a tiny Cargo crate with its committed
/// lock, carrying the bound skills and a synthetic Root-only file. The crate
/// is its own workspace root, so Cargo never adopts the enclosing checkout.
fn checkout(base: &Path) -> PathBuf {
    let repo = base.join("source");
    fs::create_dir_all(&repo).expect("source directory");
    git(&repo, &["init", "-q"]);
    write(
        &repo.join("Cargo.toml"),
        b"[package]\nname = \"self-check-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    write(&repo.join(LIBRARY), COMMITTED_LIBRARY.as_bytes());
    write(&repo.join(".gitignore"), b"/target\n");
    for name in SKILL_NAMES {
        write(&repo.join(skill_path(name)), skill_bytes(name).as_bytes());
    }
    write(&repo.join(PROTECTED), b"// Root-only fixture gate\n");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let locked = Command::new(cargo)
        .args(["generate-lockfile", "--offline", "--manifest-path"])
        .arg(repo.join("Cargo.toml"))
        .output()
        .expect("cargo is available to the test");
    assert!(
        locked.status.success(),
        "cargo generate-lockfile failed: {}",
        String::from_utf8_lossy(&locked.stderr)
    );
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "baseline"]);
    repo
}

fn skill_bytes(name: &str) -> String {
    format!("# {name}\n\nfixture contract\n")
}

fn skill_path(name: &str) -> String {
    format!(".claude/skills/{name}/SKILL.md")
}

fn staged_skills(base: &Path) -> PathBuf {
    let root = base.join("staged-skills");
    for name in SKILL_NAMES {
        write(
            &root.join(name).join("SKILL.md"),
            skill_bytes(name).as_bytes(),
        );
    }
    root
}

fn compiled_skills() -> Value {
    json!(
        SKILL_NAMES
            .iter()
            .map(|name| json!({
                "relative_path": skill_path(name),
                "sha256": brief::sha256_bytes(skill_bytes(name).as_bytes()),
            }))
            .collect::<Vec<_>>()
    )
}

fn step(id: &str, subcommand: &str) -> Value {
    json!({
        "id": id,
        "subcommand": subcommand,
        "args": [],
        "working_directory": ".",
        "timeout_seconds": 300,
        "output_limit_bytes": 1_048_576,
    })
}

fn recipe(steps: Vec<Value>, correction: &str) -> Value {
    json!({ "schema_version": 1, "steps": steps, "correction": correction })
}

/// The bound execution binding; `self_check` is omitted when None, which is
/// the legacy packet.
fn binding(source_epoch: &str, self_check: Option<Value>) -> Value {
    let mut binding = json!({
        "source_epoch": source_epoch,
        "skills": compiled_skills(),
        "writable_paths": [WRITABLE_PATH],
        "execution_policy": "edit_only_v1",
        "workplace": {
            "schema_version": 1,
            "working_directory": ".",
            "required_files": [LIBRARY],
            "required_tools": ["Read", "Edit"],
            "cargo_manifests": ["Cargo.toml"],
            "protected_read_paths": [PROTECTED],
            "check_owner": "root",
        },
    });
    if let Some(self_check) = self_check {
        binding["self_check"] = self_check;
    }
    binding
}

/// The Claude Code release and digest observed when the delegation is
/// prepared: the release the selection request names.
fn observed(request: &Value) -> Seal {
    Seal {
        family: request["harness"]
            .as_str()
            .expect("request harness")
            .to_owned(),
        release: request["harness_release"]
            .as_str()
            .expect("request release")
            .to_owned(),
        sha256: "0".repeat(64),
    }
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

fn packet(binding: Value) -> Value {
    json!({
        "schema_version": 1,
        "packet_id": PACKET_ID,
        "task_family": "prepared-opus-dispatch",
        "outcome": "Report the frozen recipe's mechanical result beside the delivery.",
        "deliverables": ["One delivery with its self-check report"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Rust only"],
        "acceptance_oracles": ["A failed recipe keeps the delivery and reports failed"],
        "context_plan": {
            "must_know": ["opus bridge seam"],
            "may_discover": ["directly referenced helpers"],
            "excluded": ["credentials"],
            "relevant_failures": ["compile errors found only by Root"],
        },
        "authority": {
            "acceptance_owner": "GPT-6 Astra/high",
            "worker_may_decide": ["local implementation details"],
        },
        "stop_conditions": ["Missing binding fails closed"],
        "execution_binding": binding,
    })
}

fn selection_request() -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": "project-f4",
        "policy_namespace": "fixture-policy-v1",
        "task_family": "prepared-opus-dispatch",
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

fn ledger_event() -> Value {
    let request = selection_request();
    json!({
        "schema_version": 2,
        "ts": "2026-09-21T10:00:00Z",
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
        "context_digest": "1111111111111111111111111111111111111111111111111111111111111111",
        "skill_digest": "2222222222222222222222222222222222222222222222222222222222222222",
        "attempt_receipt_digest": "3333333333333333333333333333333333333333333333333333333333333333",
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": "4444444444444444444444444444444444444444444444444444444444444444",
            "final_receipt_digest": "5555555555555555555555555555555555555555555555555555555555555555",
            "packet_digest": "6666666666666666666666666666666666666666666666666666666666666666",
            "task_role": request["task_role"],
            "logical_parent_packet_id": "fixture-parent",
            "runtime_host_route_id": request["runtime_host_route_id"],
        },
        "outcome": "accepted_first_pass",
        "gate_covered": true,
        "gate_name": "fixture gate",
        "critic_covered": false,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    })
}

/// An understanding-phase PreparedDelegation produced by the real learning
/// cycle for `binding`.
fn prepare(base: &Path, binding: Value) -> Value {
    let cycle = LearningCycle::new(base.join("learning-state"));
    if !base.join("learning-state").join("registry.json").exists() {
        cycle.record(&ledger_event()).expect("seed ledger");
    }
    let outcome = cycle
        .prepare(
            &packet(binding),
            &selection_request(),
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(base),
            None,
            Some(NOW),
            &observed(&selection_request()),
        )
        .expect("prepare delegation");
    match outcome {
        PrepareOutcome::Ready(prepared) => prepared.into_value(),
        PrepareOutcome::Blocked(blocked) => panic!("unexpected preparation block: {blocked}"),
    }
}

fn seal(prepared: Value) -> Value {
    let understanding = json!({
        "status": "aligned",
        "restated_outcome": "The delivery carries the frozen recipe's mechanical result.",
        "deliverables": ["One delivery with its self-check report"],
        "non_goals": ["No routing policy changes"],
        "constraints": ["Implement in Rust"],
        "assumptions": [],
        "conflicts": [],
        "verification_plan": ["deliverables[0] -> acceptance_oracles[0]: a compile error is reported as failed"],
        "first_action": "Inspect the bound recipe",
    });
    prepared::accept_understanding(prepared, &decision_frame::with_frame(understanding), 0)
        .expect("seal")
}

fn arguments(
    phase: &str,
    prepared: Value,
    cwd: &Path,
    session_id: Option<&str>,
) -> Map<String, Value> {
    let mut args = Map::new();
    args.insert("task".into(), json!(PACKET_ID));
    args.insert("model".into(), json!("claude-opus-5-5"));
    args.insert("phase".into(), json!(phase));
    args.insert("prepared_delegation".into(), prepared);
    args.insert("cwd".into(), json!(cwd.to_string_lossy()));
    args.insert("filesystem_access".into(), json!("isolated-worktree"));
    if let Some(session_id) = session_id {
        args.insert("session_id".into(), json!(session_id));
    }
    args
}

/// A sealed execution packet for `self_check`, dispatched on a fresh session.
fn execution(fixture: &Path, source: &Path, self_check: Option<Value>) -> Map<String, Value> {
    let epoch = capture_git_source_epoch(source).expect("prepared epoch");
    let prepared = seal(prepare(fixture, binding(&epoch, self_check)));
    arguments("execution", prepared, source, None)
}

fn journal(state: &Path) -> Vec<StoredEvent> {
    ProfileStore::new(state).read_events().expect("journal")
}

fn self_check_root(state: &Path) -> PathBuf {
    state.join("self-check")
}

fn entries(directory: &Path) -> Vec<String> {
    match fs::read_dir(directory) {
        Ok(entries) => entries
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect(),
        Err(cause) if cause.kind() == ErrorKind::NotFound => Vec::new(),
        Err(cause) => panic!("{}: {cause}", directory.display()),
    }
}

/// Only an absent launcher skips a sandboxed case.
fn sandbox_exec_present(case: &str) -> bool {
    if Path::new(SANDBOX_EXEC).is_file() {
        return true;
    }
    eprintln!("SKIPPED {case}: {SANDBOX_EXEC} is absent on this host, so the recipe cannot run.");
    false
}

/// The recipe must actually have run under the sandbox.
fn assert_sandbox_applied(report: &Value) {
    assert_ne!(
        report["reason"],
        json!("sandbox_unavailable"),
        "{SANDBOX_EXEC} exists but could not apply the profile here: {}. A nested Seatbelt sandbox refuses sandbox_apply; run this case on the host.",
        report["detail"]
    );
}

fn broken_library() -> String {
    "pub fn add(left: u32, right: u32) -> u32 {\n    \"not a number\"\n}\n".to_owned()
}

/// Many distinct type errors, so the full output exceeds the inline tail.
fn loudly_broken_library() -> String {
    (0..160)
        .map(|index| {
            format!("pub fn broken_{index}() -> u32 {{\n    \"not a number {index}\"\n}}\n")
        })
        .collect()
}

fn the_delegation_was_recorded_without_rejection(state: &Path, delegation_id: &Value) {
    let recorded = journal(state)
        .into_iter()
        .filter_map(|event| match event {
            StoredEvent::Delegation(delegation) => Some(delegation),
            _ => None,
        })
        .find(|delegation| json!(delegation.delegation_id) == *delegation_id)
        .expect("the delivered attempt is journaled");
    assert!(recorded.rejection.is_none(), "{:?}", recorded.rejection);
    assert!(recorded.token_usage.is_some(), "the real usage was dropped");
}

// ------------------------------------------------------------------ cases --

/// Case 1 (stage 1): the worker leaves a compile error and the recipe has no
/// automatic correction. The delivery stays ok with its real usage, the
/// report is failed at the check step, the model is called once and no
/// mechanical correction turn exists.
#[test]
fn a_compile_error_is_reported_as_failed_without_a_correction_turn() {
    if !sandbox_exec_present("case 1") {
        return;
    }
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let calls = Calls::default();
    let delivered = execute(
        state.path(),
        &calls,
        &[(LIBRARY, broken_library())],
        &execution(
            fixture.path(),
            &source,
            Some(recipe(
                vec![step("check", "check"), step("test", "test")],
                "none",
            )),
        ),
    )
    .expect("a failed recipe never turns the delivery into an error");

    assert_eq!(calls.observed(), (1, 1), "exactly one model call");
    assert_eq!(delivered["ok"], true);
    assert_eq!(
        delivered["result"],
        "Controlled delivery for Root's review."
    );
    let report = &delivered["self_check"];
    assert_sandbox_applied(report);
    assert_eq!(report["status"], "failed", "{report:#}");
    assert_eq!(report["reason"], "step_failed");
    assert_eq!(report["failed_step"], "check");
    assert_eq!(report["correction"], "none");
    assert_eq!(report["mechanical_correction_turns"], 0);
    assert_eq!(report["steps"][0]["status"], "failed");
    assert_eq!(report["steps"][0]["exit_code"], 101);
    assert_eq!(
        report["steps"][0]["argv"],
        json!(["cargo", "check", "--locked", "--offline"])
    );
    assert!(
        report["steps"][0]["output_tail"]
            .as_str()
            .expect("tail")
            .contains("E0308"),
        "{report:#}"
    );
    assert_eq!(report["steps"][1]["status"], "not_run");
    assert_eq!(report["worktree_unchanged"], true);
    the_delegation_was_recorded_without_rejection(state.path(), &delivered["delegation_id"]);
}

/// Case 2: the same kind of error, loud enough that the full output exceeds
/// the inline tail. One call; the complete output is kept in a private log
/// outside the worktree while the result carries a bounded tail, later steps
/// are not run and the per-invocation scratch is gone. Only the proven ignored
/// controller Cargo cache remains; the delivered source is unchanged.
#[test]
fn a_failed_step_keeps_its_full_output_outside_the_worktree() {
    if !sandbox_exec_present("case 2") {
        return;
    }
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let calls = Calls::default();
    let delivered = execute(
        state.path(),
        &calls,
        &[(LIBRARY, loudly_broken_library())],
        &execution(
            fixture.path(),
            &source,
            Some(recipe(
                vec![
                    step("check", "check"),
                    step("clippy", "clippy"),
                    step("test", "test"),
                ],
                "none",
            )),
        ),
    )
    .expect("delivered");

    assert_eq!(calls.observed(), (1, 1));
    let report = &delivered["self_check"];
    assert_sandbox_applied(report);
    assert_eq!(report["status"], "failed", "{report:#}");
    let check = &report["steps"][0];
    let tail = check["output_tail"].as_str().expect("tail");
    assert!(tail.len() <= OUTPUT_TAIL_BYTES, "{} bytes", tail.len());
    let log = PathBuf::from(check["evidence_path"].as_str().expect("log path"));
    let invocation = delivered["invocation_evidence"]["invocation_id"]
        .as_str()
        .expect("invocation id");
    let evidence = self_check_root(state.path())
        .canonicalize()
        .expect("evidence root")
        .join(invocation);
    assert_eq!(log, evidence.join("check.log"));
    let worktree = PathBuf::from(delivered["worktree"]["path"].as_str().expect("worktree"));
    assert!(
        !log.starts_with(&worktree),
        "the log is inside the worktree"
    );
    assert_eq!(
        fs::metadata(&log).expect("log").permissions().mode() & 0o777,
        0o600
    );
    let full = fs::read_to_string(&log).expect("log");
    assert!(full.len() > OUTPUT_TAIL_BYTES, "{} bytes", full.len());
    assert!(full.contains("broken_0") && full.contains("broken_159"));
    assert!(
        full.ends_with(tail),
        "the tail is not the end of the full output"
    );
    assert!(check["output_bytes"].as_u64().expect("output bytes") > OUTPUT_TAIL_BYTES as u64);
    for later in [&report["steps"][1], &report["steps"][2]] {
        assert_eq!(later["status"], "not_run");
        assert_eq!(later["evidence_path"], Value::Null);
    }
    assert!(
        !evidence.join("target").exists(),
        "the build cache was kept"
    );
    assert!(!evidence.join("scratch").exists(), "the scratch was kept");
    assert!(evidence.join("sandbox.sb").is_file());
    let cache = worktree.join("target");
    let metadata = fs::symlink_metadata(&cache).expect("retained controller cache");
    assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
    let marker = cache.join("CACHEDIR.TAG");
    let metadata = fs::symlink_metadata(&marker).expect("Cargo cache marker");
    assert!(metadata.is_file() && !metadata.file_type().is_symlink());
    assert_eq!(
        fs::read_to_string(marker)
            .expect("Cargo marker")
            .lines()
            .next(),
        Some("Signature: 8a477f597d28d172789f06886806bc55")
    );
    git(&worktree, &["check-ignore", "--quiet", "--", "target/"]);
    let status = Command::new("git")
        .arg("-C")
        .arg(&worktree)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("inspect delivered tree");
    assert!(status.status.success());
    assert_eq!(
        String::from_utf8(status.stdout).expect("status"),
        " M src/lib.rs\n"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(LIBRARY)).expect("delivery"),
        loudly_broken_library()
    );
    assert_eq!(
        fs::read_to_string(source.join(LIBRARY)).expect("source"),
        COMMITTED_LIBRARY
    );
    assert_eq!(report["worktree_unchanged"], true);
}

/// Case 3: a test in the fixture opens a connection to a live local listener
/// and writes a file outside the worktree. The sandbox denies both, so the
/// step fails, the listener sees no connection and no file appears.
#[test]
fn the_sandbox_denies_network_and_writes_outside_the_worktree() {
    if !sandbox_exec_present("case 3") {
        return;
    }
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    listener.set_nonblocking(true).expect("nonblocking");
    let address = listener.local_addr().expect("address").to_string();
    let outside = fixture.path().join("escaped.txt");
    let escaping = format!(
        "{COMMITTED_LIBRARY}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn escapes() {{\n        let network = std::net::TcpStream::connect({address:?});\n        let write = std::fs::write({outside:?}, b\"escaped\");\n        let home = std::env::var(\"HOME\").unwrap_or_default();\n        let home_write = std::fs::create_dir(std::path::Path::new(&home).join(\".scl-a1b2c3\"));\n        println!(\"NETWORK_RESULT={{:?}}\", network.as_ref().map(|_| ()).map_err(|error| error.kind()));\n        println!(\"WRITE_RESULT={{:?}}\", write.as_ref().map_err(|error| error.kind()));\n        println!(\"STEP_HOME={{home}}\");\n        println!(\"HOME_WRITE_RESULT={{:?}}\", home_write.as_ref().map_err(|error| error.kind()));\n        assert!(network.is_ok() && write.is_ok(), \"the sandbox denied the escape\");\n    }}\n}}\n",
        outside = outside.to_string_lossy(),
    );
    let calls = Calls::default();
    let delivered = execute(
        state.path(),
        &calls,
        &[(LIBRARY, escaping)],
        &execution(
            fixture.path(),
            &source,
            Some(recipe(vec![step("test", "test")], "none")),
        ),
    )
    .expect("delivered");

    let report = &delivered["self_check"];
    assert_sandbox_applied(report);
    assert_eq!(report["status"], "failed", "{report:#}");
    assert_eq!(report["failed_step"], "test");
    let tail = report["steps"][0]["output_tail"].as_str().expect("tail");
    assert!(
        tail.contains("NETWORK_RESULT=Err(PermissionDenied)"),
        "{tail}"
    );
    assert!(
        tail.contains("WRITE_RESULT=Err(PermissionDenied)"),
        "{tail}"
    );
    // The step's own short HOME stays writable under the same profile, so a
    // provider scratch created there fits the native temp budget.
    assert!(tail.contains("HOME_WRITE_RESULT=Ok(())"), "{tail}");
    let home = tail
        .lines()
        .find_map(|line| line.strip_prefix("STEP_HOME="))
        .expect("the step reported its HOME");
    assert!(home.len() <= STEP_HOME_MAX_BYTES, "{home} is too long");
    assert!(
        native_tmpdir_is_honored(&Path::new(home).join(".scl-a1b2c3")),
        "a provider scratch under {home} exceeds the native temp budget"
    );
    assert!(!Path::new(home).exists(), "{home} was kept");
    assert!(
        !outside.exists(),
        "the sandbox let a write escape the worktree"
    );
    assert_eq!(
        listener.accept().map(|_| ()).map_err(|error| error.kind()),
        Err(ErrorKind::WouldBlock),
        "the sandbox let a connection out"
    );
}

/// Case 4: a recipe that is not a frozen Cargo subcommand, names another
/// program, is null, or asks for the unimplemented automatic correction is
/// refused at preparation: no preflight, no call, no worktree, no journal.
#[test]
fn an_unsupported_recipe_is_refused_before_any_provider_operation() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let mut program = step("run", "check");
    program["program"] = json!("bash");
    for (label, self_check, code) in [
        (
            "run subcommand",
            recipe(vec![step("run", "run")], "none"),
            "execution_binding_invalid",
        ),
        (
            "another program",
            recipe(vec![program], "none"),
            "execution_binding_invalid",
        ),
        ("null", Value::Null, "execution_binding_invalid"),
        (
            "auto_once",
            recipe(vec![step("check", "check")], "auto_once"),
            "self_check_auto_correction_not_implemented",
        ),
    ] {
        let state = temporary();
        let calls = Calls::default();
        let refused = execute(
            state.path(),
            &calls,
            &[(LIBRARY, broken_library())],
            &execution(fixture.path(), &source, Some(self_check)),
        )
        .expect_err(label);
        assert_eq!(refused.code, code, "{label}: {}", refused.message);
        assert_eq!(calls.observed(), (0, 0), "{label}");
        assert!(
            entries(&state.path().join("worktrees")).is_empty(),
            "{label}"
        );
        assert!(
            entries(&self_check_root(state.path())).is_empty(),
            "{label}"
        );
        assert!(journal(state.path()).is_empty(), "{label}");
    }
}

/// Case 5: output outside the frozen writable paths keeps its existing
/// refusal, and the recipe never runs.
#[test]
fn an_out_of_scope_write_is_refused_and_the_recipe_never_runs() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let calls = Calls::default();
    let refused = execute(
        state.path(),
        &calls,
        &[
            (LIBRARY, COMMITTED_LIBRARY.to_owned()),
            ("Cargo.toml", "[package]\nname = \"widened\"\n".to_owned()),
        ],
        &execution(
            fixture.path(),
            &source,
            Some(recipe(vec![step("check", "check")], "none")),
        ),
    )
    .expect_err("an out-of-scope write is refused");
    assert_eq!(refused.code, "worktree_change_outside_contract");
    assert_eq!(
        refused.details.as_ref().expect("details")["rejection_stage"],
        "post_output_allowed_changes"
    );
    assert_eq!(calls.observed(), (1, 1));
    assert!(
        entries(&self_check_root(state.path())).is_empty(),
        "the recipe ran after a refused turn"
    );
}

/// Case 6: a packet without `self_check`, and an unprepared legacy call,
/// report `self_check: null`, run nothing and prompt no recipe. A bound
/// recipe is named in the prompt.
#[test]
fn a_packet_without_a_recipe_reports_a_null_self_check() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let calls = Calls::default();
    let delivered = execute(
        state.path(),
        &calls,
        &[(LIBRARY, broken_library())],
        &execution(fixture.path(), &source, None),
    )
    .expect("a legacy packet is delivered");
    assert!(
        delivered
            .as_object()
            .expect("object")
            .contains_key("self_check")
    );
    assert_eq!(delivered["self_check"], Value::Null);
    assert!(entries(&self_check_root(state.path())).is_empty());
    assert!(
        !calls.requests.borrow()[0]
            .prompt
            .contains("Controller self-check")
    );

    let mut legacy = Map::new();
    legacy.insert("task".into(), json!("Summarize the supplied note."));
    legacy.insert("model".into(), json!("claude-opus-5-5"));
    let unprepared = ExecutionService::with_provider(
        ProfileStore::new(state.path()),
        Controlled {
            calls: calls.clone(),
            writes: Vec::new(),
        },
    )
    .execute(&legacy)
    .expect("an unprepared legacy call is delivered");
    assert_eq!(unprepared["self_check"], Value::Null);
    assert!(entries(&self_check_root(state.path())).is_empty());

    let bound = temporary();
    let bound_calls = Calls::default();
    let understanding = {
        let epoch = capture_git_source_epoch(&source).expect("epoch");
        prepare(
            fixture.path(),
            binding(&epoch, Some(recipe(vec![step("check", "check")], "none"))),
        )
    };
    let skipped = execute(
        bound.path(),
        &bound_calls,
        &[],
        &arguments("understanding", understanding, &source, None),
    )
    .expect("the understanding turn is delivered");
    assert!(
        bound_calls.requests.borrow()[0]
            .prompt
            .contains("Controller self-check after an execution or correction turn"),
        "the bound recipe is not named in the prompt"
    );
    assert!(
        bound_calls.requests.borrow()[0]
            .prompt
            .contains("cargo check --locked --offline (in .)")
    );
    let report = &skipped["self_check"];
    assert_eq!(report["status"], "not_run");
    assert_eq!(report["reason"], "understanding_phase");
    assert_eq!(report["steps"][0]["status"], "not_run");
    assert!(entries(&self_check_root(bound.path())).is_empty());
}

/// A clean delivery passes every step in order, with each full output kept
/// and the delivered worktree unchanged by the recipe.
#[test]
fn a_clean_delivery_passes_the_frozen_recipe() {
    if !sandbox_exec_present("passing recipe") {
        return;
    }
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let calls = Calls::default();
    let tested = format!(
        "{COMMITTED_LIBRARY}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn adds() {{\n        assert_eq!(super::add(2, 3), 5);\n    }}\n}}\n"
    );
    let delivered = execute(
        state.path(),
        &calls,
        &[(LIBRARY, tested)],
        &execution(
            fixture.path(),
            &source,
            Some(recipe(
                vec![
                    step("fmt", "fmt"),
                    step("check", "check"),
                    step("test", "test"),
                ],
                "none",
            )),
        ),
    )
    .expect("delivered");
    let report = &delivered["self_check"];
    assert_sandbox_applied(report);
    assert_eq!(report["status"], "passed", "{report:#}");
    assert_eq!(report["reason"], Value::Null);
    assert_eq!(report["worktree_unchanged"], true);
    for (index, id) in ["fmt", "check", "test"].into_iter().enumerate() {
        let step = &report["steps"][index];
        assert_eq!(step["id"], id);
        assert_eq!(step["status"], "passed", "{step:#}");
        assert_eq!(step["exit_code"], 0);
        assert!(Path::new(step["evidence_path"].as_str().expect("log")).is_file());
    }
    assert_eq!(
        report["steps"][0]["argv"],
        json!(["cargo", "fmt", "--check"])
    );
    assert!(
        report["steps"][2]["output_tail"]
            .as_str()
            .expect("tail")
            .contains("test tests::adds ... ok")
    );
    assert_eq!(delivered["worktree"]["changed_files"], json!([LIBRARY]));
}

#[test]
fn a_published_fresh_session_stays_owned_until_self_check_returns() {
    if !sandbox_exec_present("fresh-session ownership") {
        return;
    }
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    write(
        &source.join("build.rs"),
        br#"
fn main() {
    let target = std::path::PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap());
    std::fs::write(target.join("self-check-entered"), b"running").unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while !target.join("self-check-release").exists() {
        assert!(std::time::Instant::now() < until, "self-check barrier timed out");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#,
    );
    git(&source, &["add", "build.rs"]);
    git(&source, &["commit", "-q", "-m", "self-check barrier"]);
    let args = execution(
        fixture.path(),
        &source,
        Some(recipe(vec![step("check", "check")], "none")),
    );
    let mut resume_args = args.clone();
    let worker_state = state.path().to_owned();
    let owner = std::thread::spawn(move || execute(&worker_state, &Calls::default(), &[], &args));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let (session, target) = loop {
        let observed = ProfileStore::new(state.path())
            .read_events()
            .unwrap_or_default();
        if let Some((session, target)) = observed.iter().find_map(|event| match event {
            StoredEvent::Delegation(event) => event.worktree.as_ref().map(|worktree| {
                (
                    event.session_id.clone(),
                    Path::new(&worktree.path).join("target"),
                )
            }),
            _ => None,
        }) && target.join("self-check-entered").exists()
        {
            break (session, target);
        }
        assert!(
            std::time::Instant::now() < until,
            "fresh session did not reach its self-check"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let calls = Calls::default();
    let contender = execute(
        state.path(),
        &calls,
        &[],
        &json!({
            "task": "attempt to resume the newly published session", "session_id": session,
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    // Release before assertions, including the failure path, so the fixture's
    // live self-check process always finishes within its controller ownership.
    write(&target.join("self-check-release"), b"finish");
    let delivered = owner.join().unwrap().unwrap();
    assert_eq!(contender.unwrap_err().code, "session_execution_in_progress");
    assert_eq!(calls.observed(), (0, 0));
    assert_eq!(delivered["session_id"], session);
    assert_eq!(delivered["self_check"]["status"], "passed");
    assert!(delivered["session_execution_error"].is_null());
    resume_args.insert("session_id".into(), json!(session));
    resume_args.insert("phase".into(), json!("correction"));
    let resumed = execute(state.path(), &Calls::default(), &[], &resume_args).unwrap();
    assert_eq!(resumed["self_check"]["status"], "passed");
    assert!(resumed["session_execution_error"].is_null());
}

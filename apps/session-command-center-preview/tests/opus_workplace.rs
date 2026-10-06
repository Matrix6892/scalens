//! Section C of the reliable cycle: `scalens.workplace.v1`.
//!
//! A controlled provider runs through the real execution application, so its
//! preflight and call counts show whether anything reached the model. Every
//! checkout is a real small Git repository and every snapshot is a real
//! bridge worktree. The cases cover strict parsing of the optional bound
//! policy and workplace, the native edit-only tool and permission settings,
//! mechanical readiness of the actual snapshot, the pinned source epoch and
//! resume of a retained snapshot after the primary checkout moved on.
//!
//! The controlled provider is test evidence, never live route qualification,
//! and generated settings are not harness qualification: Root's native
//! canaries still decide real tool behavior.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::CString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use serde_json::{Map, Value, json};
#[path = "fixtures/decision_frame.rs"]
mod decision_frame;
use session_command_center_preview::brief;
use session_command_center_preview::harness::{Observation, Seal};
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow, build_claude_args, build_claude_settings,
    enabled_claude_tools,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::policy::{
    ClaudeWorkflow, EffortLevel, ExecutionPolicy, FanoutMode, FilesystemAccess, WorkplaceSpec,
};
use session_command_center_preview::opus::prepared;
use session_command_center_preview::opus::profile::{ProfileStore, StoredEvent};
use session_command_center_preview::opus::workplace;
use session_command_center_preview::opus::worktree::capture_git_source_epoch;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const ROUTE: &str = "claude-code-opus-5-xhigh";
const NOW: &str = "2026-09-09T10:00:00Z";
const PACKET_ID: &str = "scalens-c-workplace-fixture";
const SKILL_NAMES: [&str; 2] = ["ponytail", "orch-worker"];
const WRITABLE_PATH: &str = "src/edited.rs";
/// A synthetic Root-only file inside the fixture checkout.
const PROTECTED: &str = "gate/private_check.rs";
const COMMITTED: &[u8] = b"committed\n";
/// The bytes the fixture harness commit seals, for the pinned binary cases.
const HARNESS_BYTES: &[u8] = b"sealed fixture Claude Code 2.1.220";
const ANY_EPOCH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

// ---------------------------------------------------------------- provider --

/// How often the application reached each provider operation, and the exact
/// requests it handed to the call.
#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    call: Rc<Cell<u32>>,
    requests: Rc<RefCell<Vec<ClaudeRequest>>>,
    /// Each exact binary the application asked the adapter to attest.
    pinned: Rc<RefCell<Vec<PathBuf>>>,
}

impl Calls {
    fn observed(&self) -> (u32, u32) {
        (self.preflight.get(), self.call.get())
    }
}

struct Controlled {
    calls: Calls,
    /// A primary-source write made during preflight, as a concurrent edit
    /// after the epoch admission would be.
    during_preflight: Option<(PathBuf, Vec<u8>)>,
    /// Installed harness releases, as the native adapter would report them.
    versions_dir: Option<PathBuf>,
    /// The harness the preflight observed, as the native adapter reports it.
    observed: Option<Observation>,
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
    fn harness_versions_dir(&self) -> Option<PathBuf> {
        self.versions_dir.clone()
    }

    fn preflight_pinned(&mut self, executable: &Path) -> Result<ClaudePreflight, BridgeError> {
        self.calls
            .pinned
            .borrow_mut()
            .push(executable.to_path_buf());
        self.preflight()
    }

    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        if let Some((path, bytes)) = &self.during_preflight {
            fs::write(path, bytes).expect("primary edit during preflight");
        }
        Ok(ClaudePreflight {
            ok: true,
            harness: self.observed.clone(),
            claude_path: "/controlled/claude".into(),
            // The fixture route is prepared for this release.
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

/// The real application with the controlled provider.
fn execute(
    state: &Path,
    calls: &Calls,
    during_preflight: Option<(PathBuf, Vec<u8>)>,
    arguments: &Map<String, Value>,
) -> Result<Value, BridgeError> {
    execute_with_versions(state, calls, during_preflight, None, arguments)
}

/// [`execute`] with an adapter whose preflight observed `observed`.
fn execute_observed(
    state: &Path,
    calls: &Calls,
    observed: Observation,
    arguments: &Map<String, Value>,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        during_preflight: None,
        versions_dir: None,
        observed: Some(observed),
    };
    ExecutionService::with_provider(store, provider).execute(arguments)
}

/// [`execute`] with an adapter that reports installed harness releases.
fn execute_with_versions(
    state: &Path,
    calls: &Calls,
    during_preflight: Option<(PathBuf, Vec<u8>)>,
    versions_dir: Option<PathBuf>,
    arguments: &Map<String, Value>,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        during_preflight,
        versions_dir,
        observed: None,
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
            "user.name=Workplace test",
            "-c",
            "user.email=workplace@invalid",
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

fn cargo() -> PathBuf {
    std::env::var_os("CARGO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cargo"))
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("parent directory");
    fs::write(path, bytes).expect("fixture file");
}

/// A real checkout carrying the bound skills, a tracked file, a directory, an
/// internal symlink, a synthetic Root-only file and two Cargo packages: one
/// resolvable offline with its committed lock, one whose dependency is not.
/// Preparation state lives next to it, never inside it.
fn checkout(base: &Path) -> PathBuf {
    let repo = base.join("source");
    fs::create_dir_all(&repo).expect("source directory");
    git(&repo, &["init", "-q"]);
    write(&repo.join("tracked.txt"), COMMITTED);
    write(&repo.join("sub/inner.txt"), b"inner\n");
    std::os::unix::fs::symlink("tracked.txt", repo.join("alias.txt")).expect("internal symlink");
    for name in SKILL_NAMES {
        write(&repo.join(skill_path(name)), skill_bytes(name).as_bytes());
    }
    write(&repo.join(PROTECTED), b"// Root-only fixture gate\n");
    // Each package is its own workspace root, so Cargo never adopts the
    // enclosing checkout that holds the test target.
    write(
        &repo.join("ready/Cargo.toml"),
        b"[package]\nname = \"workplace-ready\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    write(&repo.join("ready/src/lib.rs"), b"");
    let locked = Command::new(cargo())
        .args(["generate-lockfile", "--offline", "--manifest-path"])
        .arg(repo.join("ready/Cargo.toml"))
        .output()
        .expect("cargo is available to the test");
    assert!(
        locked.status.success(),
        "cargo generate-lockfile failed: {}",
        String::from_utf8_lossy(&locked.stderr)
    );
    write(
        &repo.join("absent/Cargo.toml"),
        b"[package]\nname = \"workplace-absent\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nscalens-workplace-absent-fixture = \"=0.0.1\"\n\n[workspace]\n",
    );
    write(&repo.join("absent/src/lib.rs"), b"");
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

/// The bound workplace every positive case uses.
fn workplace_spec() -> Value {
    json!({
        "schema_version": 1,
        "working_directory": ".",
        "required_files": ["tracked.txt", "sub/inner.txt"],
        "required_tools": ["Read", "Grep", "Edit"],
        "cargo_manifests": ["ready/Cargo.toml"],
        "protected_read_paths": [PROTECTED],
        "check_owner": "root",
    })
}

fn binding(source_epoch: &str, workplace: Value) -> Value {
    json!({
        "source_epoch": source_epoch,
        "skills": compiled_skills(),
        "writable_paths": [WRITABLE_PATH],
        "execution_policy": "edit_only_v1",
        "workplace": workplace,
    })
}

fn legacy_binding(source_epoch: &str) -> Value {
    json!({
        "source_epoch": source_epoch,
        "skills": compiled_skills(),
        "writable_paths": [WRITABLE_PATH],
    })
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
        sha256: hex::encode(Sha256::digest(HARNESS_BYTES)),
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
        "outcome": "Check the bound workplace before any model call.",
        "deliverables": ["One ready or refused dispatch"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Rust only"],
        "acceptance_oracles": ["A missing prerequisite is refused before the model is called"],
        "context_plan": {
            "must_know": ["opus bridge seam"],
            "may_discover": ["directly referenced helpers"],
            "excluded": ["credentials"],
            "relevant_failures": ["incomplete workplace"],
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
        "project_namespace": "project-c",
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
        "ts": "2026-09-08T10:00:00Z",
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

fn reviewed_understanding() -> Value {
    decision_frame::with_frame(json!({
        "status": "aligned",
        "restated_outcome": "The worker is dispatched only into a mechanically ready snapshot.",
        "deliverables": ["A dispatch refused before the model when a prerequisite is missing"],
        "non_goals": ["No routing policy changes"],
        "constraints": ["Implement in Rust"],
        "assumptions": [],
        "conflicts": [],
        "verification_plan": ["deliverables[0] -> acceptance_oracles[0]: a missing file is refused with zero provider calls"],
        "first_action": "Inspect the bound workplace contract",
    }))
}

fn seal(prepared: Value) -> Value {
    prepared::accept_understanding(prepared, &reviewed_understanding(), 0).expect("seal")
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

fn journal(state: &Path) -> Vec<StoredEvent> {
    ProfileStore::new(state).read_events().expect("journal")
}

fn delegations(state: &Path) -> usize {
    journal(state)
        .iter()
        .filter(|event| matches!(event, StoredEvent::Delegation(_)))
        .count()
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
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(cause) => panic!("{}: {cause}", directory.display()),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item.as_str().expect("string").to_owned())
        .collect()
}

/// `path` is absolute, so this is the native `//absolute` permission form.
fn rule(tool: &str, path: &str) -> String {
    format!("{tool}(/{path})")
}

fn tree_rule(tool: &str, path: &str) -> String {
    format!("{tool}(/{path}/**)")
}

fn offered_tools(request: &ClaudeRequest) -> String {
    let args = build_claude_args(request, None);
    let index = args
        .iter()
        .position(|arg| arg == "--tools")
        .expect("--tools");
    args[index + 1].clone()
}

fn settings_from_args(args: &[String]) -> Value {
    let index = args
        .iter()
        .position(|arg| arg == "--settings")
        .expect("--settings");
    serde_json::from_str(&args[index + 1]).expect("settings JSON")
}

// ------------------------------------------------------------ pinned epoch --

/// Root-frozen case: the prepared epoch E is valid at admission, the
/// controlled preflight changes the primary bytes to E2, and the snapshot
/// would see a stable E2. The call is refused with the typed stale-source
/// mismatch naming both epochs, after one preflight and zero model calls, and
/// no worktree or journal record exists.
///
/// With the legacy stability-only snapshot this call copies E2 and reaches the
/// provider once.
#[test]
fn a_primary_change_during_preflight_is_refused_at_snapshot_creation() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let prepared_epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let prepared = prepare(fixture.path(), binding(&prepared_epoch, workplace_spec()));
    let calls = Calls::default();

    let refused = execute(
        state.path(),
        &calls,
        Some((
            source.join("tracked.txt"),
            b"edited during preflight\n".to_vec(),
        )),
        &arguments("understanding", prepared, &source, None),
    )
    .expect_err("a snapshot of another epoch must not reach the model");

    let observed = capture_git_source_epoch(&source).expect("observed epoch");
    assert_ne!(
        observed, prepared_epoch,
        "the preflight edit kept the epoch"
    );
    assert_eq!(refused.code, "phase_source_epoch_mismatch");
    let details = refused.details.expect("mismatch details");
    assert_eq!(details["field"], json!("source_epoch"));
    assert_eq!(details["expected"], json!(prepared_epoch));
    assert_eq!(details["actual"], json!(observed));
    assert_eq!(calls.observed(), (1, 0));
    assert!(
        entries(&state.path().join("worktrees")).is_empty(),
        "a refused snapshot was retained"
    );
    assert!(
        journal(state.path()).is_empty(),
        "a refused call was journaled"
    );
    assert!(entries(&state.path().join("readiness")).is_empty());
}

/// A snapshot pinned by the first turn resumes after a legitimate primary
/// change: the retained snapshot and recorded epoch are used, the primary is
/// not read, and exactly one more call is made. The execution turn offers
/// exactly the scoped edit tools. Changing the bound workplace or dropping the
/// policy on resume is refused before preflight.
#[test]
fn a_pinned_snapshot_resumes_after_a_legitimate_primary_change() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let prepared = prepare(fixture.path(), binding(&epoch, workplace_spec()));
    let calls = Calls::default();

    let first = execute(
        state.path(),
        &calls,
        None,
        &arguments("understanding", prepared.clone(), &source, None),
    )
    .expect("the ready understanding turn is delivered");
    assert_eq!(calls.observed(), (1, 1));
    let session = first["session_id"].as_str().expect("session id").to_owned();
    let snapshot = first["worktree"]["path"]
        .as_str()
        .expect("snapshot")
        .to_owned();
    let baseline = first["worktree"]["baseline_commit"].clone();
    assert_eq!(first["prepared_binding"]["source_epoch"], json!(epoch));

    fs::write(
        source.join("tracked.txt"),
        b"integrated after the first turn\n",
    )
    .expect("change");
    assert_ne!(
        capture_git_source_epoch(&source).expect("moved epoch"),
        epoch
    );

    let resumed = execute(
        state.path(),
        &calls,
        None,
        &arguments("execution", seal(prepared), &source, Some(&session)),
    )
    .expect("the retained snapshot resumes after a primary change");
    assert_eq!(calls.observed(), (2, 2));
    assert_eq!(resumed["prepared_binding"]["source_epoch"], json!(epoch));
    assert_eq!(
        resumed["prepared_binding"]["snapshot_baseline_commit"],
        baseline
    );
    assert_eq!(resumed["worktree"]["path"], json!(snapshot));
    let readiness = &resumed["workplace_readiness"];
    assert_eq!(readiness["phase"], json!("execution"));
    assert_eq!(readiness["source_epoch"], json!(epoch));
    assert_eq!(readiness["snapshot"]["baseline_commit"], baseline);
    assert_eq!(
        fs::read(Path::new(&snapshot).join("tracked.txt")).expect("snapshot bytes"),
        COMMITTED,
        "the snapshot followed the primary checkout"
    );

    // Execution: Read/Glob/Grep plus Edit/Write scoped to the write grant.
    let execution = calls.requests.borrow()[1].clone();
    assert_eq!(
        execution.execution_policy,
        Some(ExecutionPolicy::EditOnlyV1)
    );
    assert_eq!(offered_tools(&execution), "Read,Glob,Grep,Edit,Write");
    let settings = build_claude_settings(&execution);
    let allow = strings(&settings["permissions"]["allow"]);
    let grant = format!("{snapshot}/{WRITABLE_PATH}");
    assert!(allow.contains(&rule("Edit", &grant)), "{allow:?}");
    assert!(allow.contains(&tree_rule("Edit", &grant)), "{allow:?}");
    assert!(
        !allow.iter().any(|entry| entry.starts_with("Bash")),
        "{allow:?}"
    );
    assert!(
        !allow.contains(&tree_rule("Edit", &snapshot)),
        "the whole snapshot became writable"
    );
    assert_eq!(
        allow
            .iter()
            .filter(|entry| entry.starts_with("Edit("))
            .count(),
        2,
        "{allow:?}"
    );
    let protected = format!("{snapshot}/{PROTECTED}");
    assert!(strings(&settings["permissions"]["deny"]).contains(&rule("Read", &protected)));
    assert!(strings(&settings["sandbox"]["filesystem"]["denyRead"]).contains(&protected));
    assert!(strings(&settings["sandbox"]["filesystem"]["denyWrite"]).contains(&snapshot));

    // A resumed phase cannot change its bound workplace or drop its policy.
    let mut narrower = workplace_spec();
    narrower["required_files"] = json!(["tracked.txt"]);
    for (label, other) in [
        ("changed workplace", binding(&epoch, narrower)),
        ("dropped policy", legacy_binding(&epoch)),
    ] {
        let other = seal(prepare(fixture.path(), other));
        let refused = execute(
            state.path(),
            &calls,
            None,
            &arguments("execution", other, &source, Some(&session)),
        )
        .expect_err(label);
        assert_eq!(refused.code, "session_binding_mismatch", "{label}");
        assert_eq!(
            refused.details.expect("details")["field"],
            json!("envelope_digest"),
            "{label}"
        );
        assert_eq!(calls.observed(), (2, 2), "{label} reached the provider");
    }
}

// --------------------------------------------------------------- readiness --

/// Successful readiness is persisted privately outside the worktree before
/// the call and published with its evidence path. It binds the recorded
/// epoch, the actual snapshot, both tool sets, the exact read denials and
/// write grants, and labels its digest as a normalized configuration. The
/// understanding turn offers exactly three read tools and no write rule.
#[test]
fn a_ready_workplace_is_evidenced_and_understanding_offers_three_read_tools() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let calls = Calls::default();

    let result = execute(
        state.path(),
        &calls,
        None,
        &arguments(
            "understanding",
            prepare(fixture.path(), binding(&epoch, workplace_spec())),
            &source,
            None,
        ),
    )
    .expect("a ready workplace is delivered");
    assert_eq!(calls.observed(), (1, 1));
    let snapshot = result["worktree"]["path"]
        .as_str()
        .expect("snapshot")
        .to_owned();

    let readiness = &result["workplace_readiness"];
    assert_eq!(readiness["status"], json!("ready"));
    assert_eq!(readiness["execution_policy"], json!("edit_only_v1"));
    assert_eq!(readiness["workplace"], workplace_spec());
    assert_eq!(readiness["source_epoch"], json!(epoch));
    assert_eq!(
        readiness["snapshot"]["baseline_commit"],
        result["worktree"]["baseline_commit"]
    );
    assert_eq!(
        readiness["tools"]["current"],
        json!(["Read", "Glob", "Grep"])
    );
    assert_eq!(
        readiness["tools"]["prospective"],
        json!(["Read", "Glob", "Grep", "Edit", "Write"])
    );
    assert_eq!(
        readiness["read_denied_paths"],
        json!([format!("{snapshot}/{PROTECTED}")])
    );
    assert_eq!(readiness["write_grants"], json!([]));
    assert_eq!(
        readiness["configuration"]["captured_native_invocation"],
        json!(false)
    );
    assert_eq!(
        readiness["configuration"]["per_call_scratch_excluded"],
        json!(true)
    );
    let digest = readiness["configuration"]["normalized_configuration_digest"]
        .as_str()
        .expect("digest");
    assert_eq!(digest.len(), 64);
    assert_eq!(readiness["semantic_understanding_evidence"], json!(false));
    let cargo = &readiness["prerequisites"]["cargo_manifests"][0];
    assert_eq!(cargo["manifest"], json!("ready/Cargo.toml"));
    assert_eq!(cargo["exit_code"], json!(0));
    assert_eq!(cargo["timeout_seconds"], json!(30));
    assert_eq!(cargo["output_limit_bytes"], json!(1024 * 1024));

    let evidence = PathBuf::from(readiness["evidence_path"].as_str().expect("evidence path"));
    assert!(
        !evidence.starts_with(&snapshot),
        "evidence inside the worktree"
    );
    assert_eq!(
        fs::metadata(&evidence)
            .expect("evidence file")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let mut published = readiness.clone();
    published
        .as_object_mut()
        .expect("readiness object")
        .remove("evidence_path");
    let persisted: Value =
        serde_json::from_slice(&fs::read(&evidence).expect("evidence bytes")).expect("JSON");
    assert_eq!(persisted, published);

    // The captured understanding request: three read tools, no write or shell
    // rule, Root-only reads denied, credential/source/skill guards kept.
    let request = calls.requests.borrow()[0].clone();
    assert_eq!(enabled_claude_tools(&request), ["Read", "Glob", "Grep"]);
    assert_eq!(offered_tools(&request), "Read,Glob,Grep");
    let settings = build_claude_settings(&request);
    let allow = strings(&settings["permissions"]["allow"]);
    assert!(
        !allow
            .iter()
            .any(|entry| entry.starts_with("Bash") || entry.starts_with("Edit(")),
        "{allow:?}"
    );
    let protected = format!("{snapshot}/{PROTECTED}");
    let deny = strings(&settings["permissions"]["deny"]);
    assert!(deny.contains(&rule("Read", &protected)), "{deny:?}");
    assert!(deny.contains(&tree_rule("Read", &protected)), "{deny:?}");
    let deny_read = strings(&settings["sandbox"]["filesystem"]["denyRead"]);
    assert!(deny_read.contains(&protected));
    let source_root = source.canonicalize().expect("source root");
    assert!(deny_read.contains(&source_root.to_string_lossy().into_owned()));
    assert!(deny_read.iter().any(|path| path.ends_with("/.ssh")));
    let deny_write = strings(&settings["sandbox"]["filesystem"]["denyWrite"]);
    for name in SKILL_NAMES {
        assert!(deny_write.contains(&format!("{snapshot}/{}", skill_path(name))));
    }
    assert!(request.prompt.contains("WORKPLACE MAP"));
    assert!(
        request
            .prompt
            .contains(&format!("Root-only paths, reads denied: {PROTECTED}"))
    );
    assert!(request.prompt.contains("execution policy: edit_only_v1"));
}

/// Each missing mechanical prerequisite is `workplace_not_ready` with a
/// concrete reason and next action. Nothing reaches the model, no attempt or
/// receipt is recorded, and the new worktree is retained for Root.
#[test]
fn each_missing_prerequisite_is_refused_before_the_model() {
    let fixture = temporary();
    let state = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let calls = Calls::default();

    let with = |field: &str, value: Value| {
        let mut spec = workplace_spec();
        spec[field] = value;
        binding(&epoch, spec)
    };
    let mut no_writes = binding(&epoch, {
        let mut spec = workplace_spec();
        spec["required_tools"] = json!(["Read", "Edit"]);
        spec
    });
    no_writes["writable_paths"] = json!([]);
    let cases = [
        (
            "missing_file",
            with("required_files", json!(["absent.txt"])),
        ),
        ("not_regular_file", with("required_files", json!(["sub"]))),
        ("symlink_path", with("required_files", json!(["alias.txt"]))),
        (
            "wrong_working_directory",
            with("working_directory", json!("sub")),
        ),
        ("tool_unavailable", no_writes),
        (
            "cargo_probe_failed",
            with("cargo_manifests", json!(["absent/Cargo.toml"])),
        ),
    ];
    for (index, (reason, binding)) in cases.into_iter().enumerate() {
        let refused = execute(
            state.path(),
            &calls,
            None,
            &arguments(
                "understanding",
                prepare(fixture.path(), binding),
                &source,
                None,
            ),
        )
        .expect_err(reason);
        assert_eq!(refused.code, "workplace_not_ready", "{reason}: {refused:?}");
        assert!(
            refused
                .next_action
                .contains("Nothing was sent to the model."),
            "{reason}: {}",
            refused.next_action
        );
        let details = refused.details.expect("details");
        assert_eq!(details["reason"], json!(reason));
        let retained = details["retained_worktree"]
            .as_str()
            .expect("retained worktree");
        assert!(
            Path::new(retained).is_dir(),
            "{reason}: worktree not retained"
        );
        assert_eq!(calls.observed(), (index as u32 + 1, 0), "{reason}");
    }
    assert_eq!(
        delegations(state.path()),
        0,
        "a refused call recorded an attempt"
    );
    assert!(entries(&state.path().join("readiness")).is_empty());
}

/// The readiness owner itself: a FIFO is refused without being opened, a
/// symlinked component or a symlink out of the snapshot is refused, a missing
/// cargo is typed, and a plain workplace is ready.
#[test]
fn the_readiness_owner_refuses_special_files_symlinks_and_missing_cargo() {
    let root = temporary();
    let snapshot = root.path().join("snapshot");
    write(&snapshot.join("real/file.txt"), b"plain\n");
    write(&snapshot.join("tool/Cargo.toml"), b"[package]\n");
    write(&root.path().join("outside.txt"), b"outside\n");
    std::os::unix::fs::symlink(snapshot.join("real"), snapshot.join("link")).expect("dir link");
    std::os::unix::fs::symlink(root.path().join("outside.txt"), snapshot.join("out.txt"))
        .expect("escape link");
    let fifo = CString::new(snapshot.join("pipe").to_string_lossy().into_owned()).expect("path");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0, "mkfifo");
    let empty_path = root.path().join("no-tools");
    fs::create_dir_all(&empty_path).expect("empty PATH directory");
    let no_cargo = BTreeMap::from([("PATH".to_owned(), empty_path.to_string_lossy().into_owned())]);
    let read_tools = vec!["Read".to_owned(), "Glob".to_owned(), "Grep".to_owned()];

    let spec = |files: Value, manifests: Value| {
        WorkplaceSpec::parse(
            &json!({
                "schema_version": 1,
                "working_directory": ".",
                "required_files": files,
                "required_tools": ["Read"],
                "cargo_manifests": manifests,
                "protected_read_paths": [],
                "check_owner": "root",
            }),
            &[],
            &[],
        )
        .expect("spec")
    };
    let reason = |bound: WorkplaceSpec| {
        workplace::check(&snapshot, &snapshot, &bound, &read_tools, &no_cargo)
            .expect_err("refused")
            .details
            .expect("details")["reason"]
            .clone()
    };
    assert_eq!(
        reason(spec(json!(["pipe"]), json!([]))),
        json!("not_regular_file")
    );
    assert_eq!(
        reason(spec(json!(["link/file.txt"]), json!([]))),
        json!("symlink_path")
    );
    assert_eq!(
        reason(spec(json!(["out.txt"]), json!([]))),
        json!("symlink_path")
    );
    assert_eq!(
        reason(spec(json!(["absent.txt"]), json!([]))),
        json!("missing_file")
    );
    assert_eq!(
        reason(spec(json!(["real/file.txt"]), json!(["tool/Cargo.toml"]))),
        json!("cargo_unavailable")
    );
    let ready = workplace::check(
        &snapshot,
        &snapshot,
        &spec(json!(["real/file.txt"]), json!([])),
        &read_tools,
        &no_cargo,
    )
    .expect("a plain workplace is ready");
    assert_eq!(ready["working_directory"]["matches"], json!(true));

    let protected = WorkplaceSpec::parse(
        &json!({
            "schema_version": 1,
            "working_directory": ".",
            "required_files": [],
            "required_tools": [],
            "cargo_manifests": [],
            "protected_read_paths": ["link/file.txt"],
            "check_owner": "root",
        }),
        &[],
        &[],
    )
    .expect("spec");
    assert_eq!(
        workplace::resolve_protected_paths(&snapshot, &protected)
            .expect_err("a symlinked denial leaves its target readable")
            .details
            .expect("details")["reason"],
        json!("symlink_path")
    );
}

// ----------------------------------------------------------------- parsing --

/// Old packets keep their meaning; a supplied policy or workplace is strict.
/// Every malformed, contradictory or unowned specification is refused by the
/// binding parser, and through the application before any preflight.
#[test]
fn the_bound_policy_and_workplace_are_parsed_strictly() {
    let base = temporary();
    let parse = |binding: Value| {
        let mut args = Map::new();
        args.insert("phase".into(), json!("understanding"));
        args.insert("prepared_delegation".into(), prepare(base.path(), binding));
        prepared::parse(&args)
    };

    let legacy = parse(legacy_binding(ANY_EPOCH))
        .expect("a historical packet parses")
        .expect("phase");
    assert_eq!(legacy.execution_policy, None);
    assert!(legacy.workplace.is_none());
    let mut policy_only = legacy_binding(ANY_EPOCH);
    policy_only["execution_policy"] = json!("edit_only_v1");
    let policy_only = parse(policy_only).expect("policy only").expect("phase");
    assert_eq!(
        policy_only.execution_policy,
        Some(ExecutionPolicy::EditOnlyV1)
    );
    assert!(policy_only.workplace.is_none());
    let bound = parse(binding(ANY_EPOCH, workplace_spec()))
        .expect("a valid workplace")
        .expect("phase");
    let spec = bound.workplace.expect("workplace");
    assert_eq!(spec.required_files, ["tracked.txt", "sub/inner.txt"]);
    assert_eq!(spec.protected_read_paths, [PROTECTED]);
    assert_eq!(spec.to_json(), workplace_spec());

    let with = |pointer: &str, value: Value| {
        let mut binding = binding(ANY_EPOCH, workplace_spec());
        *binding.pointer_mut(pointer).expect("pointer") = value;
        binding
    };
    let without = |object: &str, field: &str| {
        let mut binding = binding(ANY_EPOCH, workplace_spec());
        let target = if object.is_empty() {
            &mut binding
        } else {
            &mut binding[object]
        };
        target.as_object_mut().expect("object").remove(field);
        binding
    };
    let mut extra = binding(ANY_EPOCH, workplace_spec());
    extra["workplace"]["extra"] = json!(true);
    let cases = [
        (
            "unknown policy",
            with("/execution_policy", json!("edit_only_v2")),
        ),
        (
            "policy case",
            with("/execution_policy", json!("EDIT_ONLY_V1")),
        ),
        ("null policy", with("/execution_policy", Value::Null)),
        ("numeric policy", with("/execution_policy", json!(1))),
        ("workplace without policy", without("", "execution_policy")),
        ("null workplace", with("/workplace", Value::Null)),
        ("unknown field", extra),
        ("missing field", without("workplace", "cargo_manifests")),
        ("schema 2", with("/workplace/schema_version", json!(2))),
        ("schema text", with("/workplace/schema_version", json!("1"))),
        (
            "worker owns checks",
            with("/workplace/check_owner", json!("worker")),
        ),
        ("null owner", with("/workplace/check_owner", Value::Null)),
        (
            "shell tool",
            with("/workplace/required_tools", json!(["Bash"])),
        ),
        (
            "duplicate tool",
            with("/workplace/required_tools", json!(["Read", "Read"])),
        ),
        (
            "duplicate file",
            with(
                "/workplace/required_files",
                json!(["tracked.txt", "tracked.txt"]),
            ),
        ),
        (
            "traversal",
            with("/workplace/required_files", json!(["../outside.txt"])),
        ),
        (
            "absolute",
            with("/workplace/required_files", json!(["/etc/hosts"])),
        ),
        (
            "pattern",
            with("/workplace/required_files", json!(["src/*.rs"])),
        ),
        (
            "dot segment",
            with("/workplace/required_files", json!(["./tracked.txt"])),
        ),
        (
            "not a list",
            with("/workplace/required_files", json!("tracked.txt")),
        ),
        (
            "too many files",
            with(
                "/workplace/required_files",
                json!(
                    (0..65)
                        .map(|index| format!("f{index}.txt"))
                        .collect::<Vec<_>>()
                ),
            ),
        ),
        ("empty cwd", with("/workplace/working_directory", json!(""))),
        (
            "escaping cwd",
            with("/workplace/working_directory", json!("sub/../..")),
        ),
        (
            "not a manifest",
            with("/workplace/cargo_manifests", json!(["ready/Cargo.lock"])),
        ),
        (
            "required file protected",
            with("/workplace/required_files", json!([PROTECTED])),
        ),
        (
            "write grant protected",
            with("/workplace/protected_read_paths", json!(["src"])),
        ),
        (
            "skill protected",
            with("/workplace/protected_read_paths", json!([".claude/skills"])),
        ),
        (
            "duplicate protected",
            with(
                "/workplace/protected_read_paths",
                json!([PROTECTED, PROTECTED]),
            ),
        ),
    ];
    for (label, binding) in cases {
        let error = parse(binding).expect_err(label);
        assert_eq!(
            error.code, "execution_binding_invalid",
            "{label}: {error:?}"
        );
    }

    let state = temporary();
    let calls = Calls::default();
    let refused = execute(
        state.path(),
        &calls,
        None,
        &arguments(
            "understanding",
            prepare(base.path(), with("/workplace/check_owner", json!("worker"))),
            base.path(),
            None,
        ),
    )
    .expect_err("an unowned workplace is refused");
    assert_eq!(refused.code, "execution_binding_invalid");
    assert_eq!(calls.observed(), (0, 0));
}

/// edit_only_v1 offers no workflow, fanout or web tool, so such a request is
/// refused before preflight instead of silently losing that capability.
#[test]
fn edit_only_refuses_workflow_fanout_and_web_before_preflight() {
    let base = temporary();
    let state = temporary();
    let calls = Calls::default();
    let prepared = prepare(base.path(), binding(ANY_EPOCH, workplace_spec()));
    for (field, value) in [
        ("claude_workflow", json!("verify")),
        ("fanout", json!("small")),
        ("task_tags", json!(["public-web"])),
    ] {
        let mut args = arguments("understanding", prepared.clone(), base.path(), None);
        args.insert(field.into(), value);
        let refused = execute(state.path(), &calls, None, &args).expect_err(field);
        assert_eq!(refused.code, "execution_policy_incompatible", "{field}");
        assert_eq!(calls.observed(), (0, 0), "{field}");
    }
}

// ------------------------------------------------------- native settings --

fn direct_request(policy: Option<ExecutionPolicy>, writes: Option<Vec<String>>) -> ClaudeRequest {
    ClaudeRequest {
        model: "claude-opus-5-5".into(),
        prompt: "Edit the bound file.".into(),
        cwd: "/bridge/worktrees/fixture".into(),
        session_id: "44444444-4444-4444-8444-444444444444".into(),
        resume_session: false,
        effort: EffortLevel::Xhigh,
        filesystem_access: FilesystemAccess::IsolatedWorktree,
        workflow: ClaudeWorkflow::None,
        fanout: FanoutMode::None,
        web_enabled: false,
        timeout_seconds: 600,
        worktree_root: Some("/bridge/worktrees/fixture".into()),
        source_root: Some("/source/repository".into()),
        git_common_dir: Some("/source/repository/.git".into()),
        heavy_execution: false,
        protected_paths: vec![
            "/bridge/worktrees/fixture/.claude/skills/orch-worker/SKILL.md".into(),
        ],
        prepared_writable_paths: writes,
        execution_policy: policy,
        read_denied_paths: vec!["/bridge/worktrees/fixture/gate/private_check.rs".into()],
    }
}

/// Direct ClaudeRequest consumers: missing new fields read as the historical
/// policy, the historical policy keeps its tools, and edit_only_v1 never
/// offers a shell, fanout, workflow or web tool even when a request asks.
/// Only the current call's exact scratch becomes readable.
#[test]
fn edit_only_native_configuration_is_exact_and_legacy_is_unchanged() {
    let write = vec!["/bridge/worktrees/fixture/src/edited.rs".to_owned()];

    let legacy: ClaudeRequest = serde_json::from_value(json!({
        "model": "claude-opus-5-5",
        "prompt": "p",
        "cwd": "/w",
        "sessionId": "44444444-4444-4444-8444-444444444444",
        "resumeSession": false,
        "effort": "high",
        "filesystemAccess": "isolated-worktree",
        "workflow": "none",
        "fanout": "none",
        "webEnabled": false,
        "timeoutSeconds": 600,
        "worktreeRoot": "/w",
        "sourceRoot": "/s",
        "gitCommonDir": "/s/.git",
        "heavyExecution": false,
    }))
    .expect("a historical request still deserializes");
    assert_eq!(legacy.execution_policy, None);
    assert!(legacy.read_denied_paths.is_empty());
    let encoded = serde_json::to_value(direct_request(
        Some(ExecutionPolicy::EditOnlyV1),
        Some(write.clone()),
    ))
    .expect("encode");
    assert_eq!(encoded["executionPolicy"], json!("edit_only_v1"));
    assert_eq!(
        encoded["readDeniedPaths"],
        json!(["/bridge/worktrees/fixture/gate/private_check.rs"])
    );

    let historical = direct_request(None, Some(write.clone()));
    assert_eq!(offered_tools(&historical), "Read,Glob,Grep,Edit,Write,Bash");

    let mut asking = direct_request(Some(ExecutionPolicy::EditOnlyV1), Some(write.clone()));
    asking.web_enabled = true;
    asking.fanout = FanoutMode::Small;
    asking.workflow = ClaudeWorkflow::CodeReview;
    assert_eq!(offered_tools(&asking), "Read,Glob,Grep,Edit,Write");

    let unscoped = direct_request(Some(ExecutionPolicy::EditOnlyV1), None);
    assert_eq!(offered_tools(&unscoped), "Read,Glob,Grep");
    let settings = build_claude_settings(&unscoped);
    assert!(
        !strings(&settings["permissions"]["allow"])
            .iter()
            .any(|entry| entry.starts_with("Edit(") || entry.starts_with("Bash")),
        "edit_only_v1 granted writes without a prepared scope"
    );
    assert!(strings(&settings["sandbox"]["filesystem"]["allowWrite"]).is_empty());
    assert!(
        strings(&settings["sandbox"]["filesystem"]["denyWrite"])
            .contains(&"/bridge/worktrees/fixture".to_owned())
    );

    let scoped = direct_request(Some(ExecutionPolicy::EditOnlyV1), Some(write));
    let normalized = build_claude_settings(&scoped);
    let denied = "/bridge/worktrees/fixture/gate/private_check.rs";
    assert!(strings(&normalized["permissions"]["deny"]).contains(&rule("Read", denied)));
    assert!(strings(&normalized["sandbox"]["filesystem"]["denyRead"]).contains(&denied.to_owned()));
    assert!(
        strings(&normalized["sandbox"]["filesystem"]["denyWrite"])
            .contains(&"/bridge/worktrees/fixture/.claude/skills/orch-worker/SKILL.md".to_owned())
    );
    assert_eq!(
        strings(&normalized["sandbox"]["filesystem"]["allowRead"]),
        ["/source/repository/.git"],
        "the normalized configuration names no per-call scratch"
    );
    let scratch = "/Users/fixture/.scl-current";
    let invoked = settings_from_args(&build_claude_args(&scoped, Some(Path::new(scratch))));
    let allow_read = strings(&invoked["sandbox"]["filesystem"]["allowRead"]);
    assert!(allow_read.contains(&scratch.to_owned()));
    assert!(!allow_read.contains(&"/Users/fixture".to_owned()));
    let allow = strings(&invoked["permissions"]["allow"]);
    assert!(allow.contains(&rule("Read", scratch)));
    assert!(
        !allow
            .iter()
            .any(|entry| entry == &rule("Read", "/Users/fixture"))
    );
    assert!(!allow.iter().any(|entry| entry.starts_with("Bash")));
}

// F3b: an auto-updated default entry point does not refuse a delegation whose
// sealed release is still installed, and a wrong binary reaches no provider.
#[test]
fn the_sealed_harness_release_is_attested_and_a_wrong_binary_is_refused_first() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let prepared = prepare(fixture.path(), binding(&epoch, workplace_spec()));
    let versions = temporary();
    let sealed = versions.path().join("2.1.220");
    write(&sealed, HARNESS_BYTES);
    write(
        &versions.path().join("2.1.280"),
        b"the auto-updated default",
    );

    let state = temporary();
    let calls = Calls::default();
    execute_with_versions(
        state.path(),
        &calls,
        None,
        Some(versions.path().to_path_buf()),
        &arguments("understanding", prepared.clone(), &source, None),
    )
    .expect("the sealed release is delivered");
    assert_eq!(calls.observed(), (1, 1));
    assert_eq!(*calls.pinned.borrow(), vec![sealed.clone()]);

    write(&sealed, b"replaced after sealing");
    let state = temporary();
    let calls = Calls::default();
    let error = execute_with_versions(
        state.path(),
        &calls,
        None,
        Some(versions.path().to_path_buf()),
        &arguments("understanding", prepared, &source, None),
    )
    .expect_err("a binary that is not the sealed commit");
    assert_eq!(error.code, "phase_harness_pin_mismatch");
    assert_eq!(calls.observed(), (0, 0));
    assert!(calls.pinned.borrow().is_empty());
}

/// What the native adapter's preflight observed: `release` with `sha256`.
fn claude_observation(release: &str, sha256: &str) -> Observation {
    Observation {
        family: "claude-code".to_owned(),
        launcher: PathBuf::from("/controlled/claude"),
        executable: PathBuf::from("/controlled/claude"),
        release: release.to_owned(),
        version_output: format!("{release} (Claude Code)"),
        sha256: sha256.to_owned(),
        first_observation: false,
        required_missing: Vec::new(),
        optional_present: Vec::new(),
        optional_missing: Vec::new(),
        refused_offered: Vec::new(),
        probe_failures: Vec::new(),
        cached: true,
    }
}

// Design point 3: Claude Code updated itself between preparation and
// dispatch.  The same release with other bytes is refused after the
// preflight observation and before the model; the sealed bytes run, and the
// job result records what was observed.
#[test]
fn a_prepared_delegation_whose_binary_changed_is_refused_before_the_model() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let prepared = prepare(fixture.path(), binding(&epoch, workplace_spec()));
    let sealed = observed(&selection_request());

    let state = temporary();
    let calls = Calls::default();
    let error = execute_observed(
        state.path(),
        &calls,
        claude_observation(&sealed.release, &"d".repeat(64)),
        &arguments("understanding", prepared.clone(), &source, None),
    )
    .expect_err("another binary than the sealed one");
    assert_eq!(error.code, "harness_changed_since_prepare");
    assert!(error.next_action.contains("scalens learning prepare"));
    assert_eq!(calls.observed(), (1, 0), "refused before the model");

    let state = temporary();
    let calls = Calls::default();
    let result = execute_observed(
        state.path(),
        &calls,
        claude_observation(&sealed.release, &sealed.sha256),
        &arguments("understanding", prepared, &source, None),
    )
    .expect("the sealed release and digest run");
    assert_eq!(calls.observed(), (1, 1));
    assert_eq!(
        result["harness_observed"],
        json!({
            "family": "claude-code",
            "release": sealed.release,
            "sha256": sealed.sha256,
            "first_observation": false,
        })
    );
}

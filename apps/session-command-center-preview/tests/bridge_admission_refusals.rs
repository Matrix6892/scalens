//! Proven pre-task refusal sites, with no live provider or qualification.
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use serde_json::{Value, json};
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome};
use session_command_center_preview::opus::admission_refusal::{self, Receipt, Stage};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::cooldown;
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::profile::ProfileStore;
use session_command_center_preview::opus::worktree::capture_git_source_epoch;
use session_command_center_preview::{brief, models};
use tempfile::TempDir;
use uuid::Uuid;

fn model() -> &'static str {
    models::latest(models::OPUS)
}

const ROUTE: &str = "fixture-opus-xhigh";
const NOW: &str = "2026-09-09T10:00:00Z";
const PACKET_ID: &str = "scalens-b-fixture";
const SKILL_NAMES: [&str; 2] = ["ponytail", "orch-worker"];
const WRITABLE_PATH: &str = "apps/session-command-center-preview/src/opus";
const COMMITTED: &[u8] = b"committed\n";

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

/// One Git command in a fixture, with its own identity and without the ambient
/// global or system configuration.
fn git(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Admission epoch test",
            "-c",
            "user.email=admission-epoch@invalid",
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

/// A real one-commit checkout with one tracked file. The preparation state
/// lives next to it, never inside it, so preparing never moves its epoch.
fn checkout(base: &Path) -> PathBuf {
    let repo = base.join("source");
    fs::create_dir_all(&repo).expect("source directory");
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("tracked.txt"), COMMITTED).expect("tracked file");
    git(&repo, &["add", "tracked.txt"]);
    git(&repo, &["commit", "-q", "-m", "baseline"]);
    repo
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
        sha256: "1f0f6a4dbb2f4c5a9e0c58a2d1b47c3e5a6f7089badc0ffee1234567890abcde".to_owned(),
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
            "fixture-opus-target": {
                "provider": "anthropic",
                "model": model(),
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
                "modelTargetId": "fixture-opus-target",
                "capabilityProfileId": "opus-bridge-worker",
                "status": "proven",
                "selectionEnabled": true,
            },
        },
    })
}

fn packet(source_epoch: &str) -> Value {
    json!({
        "schema_version": 1,
        "packet_id": PACKET_ID,
        "task_family": "prepared-opus-dispatch",
        "outcome": "Bind explicit phases to the prepared delegation.",
        "deliverables": ["One bound dispatch"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Rust only"],
        "acceptance_oracles": ["The bound phase is refused when identity changes"],
        "context_plan": {
            "must_know": ["opus bridge seam"],
            "may_discover": ["directly referenced helpers"],
            "excluded": ["credentials"],
            "relevant_failures": ["continuation auto-max"],
        },
        "authority": {
            "acceptance_owner": "GPT-6 Astra/high",
            "worker_may_decide": ["local implementation details"],
        },
        "stop_conditions": ["Missing binding fails closed"],
        "execution_binding": {
            "source_epoch": source_epoch,
            "skills": compiled_skills(),
            "writable_paths": [WRITABLE_PATH],
        },
    })
}

fn selection_request() -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": "project-b",
        "policy_namespace": "fixture-policy-v1",
        "task_family": "prepared-opus-dispatch",
        "provider": "anthropic",
        "model": model(),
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

fn skill_bytes(name: &str) -> String {
    format!("# {name}\n\nfixture contract\n")
}

fn skill_path(name: &str) -> String {
    format!(".claude/skills/{name}/SKILL.md")
}

fn staged_skills(base: &Path) -> PathBuf {
    let root = base.join("staged-skills");
    for name in SKILL_NAMES {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create skill fixture");
        fs::write(directory.join("SKILL.md"), skill_bytes(name)).expect("write skill fixture");
    }
    root
}

/// The complete compiled skill set, in compiled order.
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

/// An understanding-phase PreparedDelegation bound to `source_epoch`, produced
/// by the real learning cycle.
fn prepared(base: &Path, source_epoch: &str) -> Value {
    let cycle = LearningCycle::new(base.join("learning-state"));
    if !base.join("learning-state").join("registry.json").exists() {
        cycle.record(&ledger_event()).expect("seed ledger");
    }
    let outcome = cycle
        .prepare(
            &packet(source_epoch),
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
        PrepareOutcome::Blocked(_) => panic!("unexpected preparation block"),
    }
}

/// A new-session durable delegation, exactly as `start_claude_job` receives it.
fn delegation(prepared: Value, cwd: &Path) -> Value {
    json!({
        "task": PACKET_ID,
        "model": model(),
        "phase": "understanding",
        "prepared_delegation": prepared,
        "cwd": cwd.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    })
}

#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    task: Rc<Cell<u32>>,
}

struct Controlled {
    calls: Calls,
    preflight_error: Option<BridgeError>,
    utilization: f64,
    versions: Option<PathBuf>,
}

impl Controlled {
    fn new(calls: &Calls) -> Self {
        Self {
            calls: calls.clone(),
            preflight_error: None,
            utilization: 12.5,
            versions: None,
        }
    }
}

impl ExecutionProvider for Controlled {
    fn harness_versions_dir(&self) -> Option<PathBuf> {
        self.versions.clone()
    }

    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        if let Some(error) = &self.preflight_error {
            return Err(error.clone());
        }
        let window = UsageWindow {
            utilization: self.utilization,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            // Deliberately differs from the preparation's attested release.
            claude_version: "2.1.280 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: model().into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: chrono::Utc::now().to_rfc3339(),
                source: "controlled".into(),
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
                maximum_relevant_utilization: self.utilization,
            },
        })
    }

    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.task.set(self.calls.task.get() + 1);
        Err(original())
    }
}

fn original() -> BridgeError {
    BridgeError::with_detail_values(
        "internal_error",
        "controlled refusal token=private-provider-secret",
        "Preserve this next action.",
        [("existing", json!("original-detail"))],
    )
}

fn args() -> Value {
    json!({"task":"private-task-marker", "context":"private-context-marker", "model":"opus", "effort":"high"})
}

fn service(state: &Path, provider: Controlled) -> ExecutionService {
    let store = ProfileStore::new(state);
    store.initialize().unwrap();
    ExecutionService::with_provider(store, provider)
}

fn receipt(error: &BridgeError, stage: Stage, arguments: &Value) -> Receipt {
    let handle = &error.details.as_ref().unwrap()["admission_refusal"];
    assert_eq!(handle["contract"], admission_refusal::CONTRACT);
    assert_eq!(handle["task_provider_call_attempted"], false);
    let path = Path::new(handle["path"].as_str().unwrap());
    let bytes = fs::read(path).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    for secret in [
        "private-task-marker",
        "private-context-marker",
        "private-provider-secret",
    ] {
        assert!(!text.contains(secret), "receipt leaked {secret}");
    }
    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    let retained = admission_refusal::read(path).unwrap();
    assert_eq!(retained.stage, stage);
    assert_eq!(retained.attempt_id, handle["attempt_id"]);
    assert_eq!(retained.request_sha256, brief::digest(arguments).unwrap());
    assert!(!retained.task_provider_call_attempted);
    assert_eq!(retained.refusal.code, error.code);
    assert_eq!(
        retained.requested.model_selected,
        arguments["model"]
            .as_str()
            .expect("fixture explicitly requests a model")
    );
    if let Some(prepared) = arguments.get("prepared_delegation") {
        assert_eq!(retained.requested.model_selected, model());
        assert_eq!(
            retained.requested.model_selected,
            prepared["route_identity"]["model"]
        );
    }
    for absent in [
        "model_observed",
        "tokens",
        "observed_charge",
        "subscription_usage",
        "harness_release",
        "arguments",
        "context",
        "argv",
        "environment",
    ] {
        assert!(
            !serde_json::to_value(&retained)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key(absent)
        );
    }
    retained
}

fn no_task_state(state: &Path) {
    assert!(!state.join("invocations").exists());
    assert!(!state.join("worktrees").exists());
    if let Ok(entries) = fs::read_dir(state.join("jobs")) {
        assert!(
            entries
                .flatten()
                .all(|entry| entry.path().extension().is_none_or(|ext| ext != "json"))
        );
    }
}

#[test]
fn direct_cache_refusals_keep_distinct_attempts_without_consuming_the_key() {
    let state = temporary();
    let arguments = json!({"task":"private-task-marker", "context":"private-context-marker",
        "model":"opus", "filesystem_access":"read-only"});
    let first = jobs::start(state.path(), "same-private-key", arguments.clone()).unwrap_err();
    assert_eq!(first.code, "cache_budget_exceeded");
    let a = receipt(&first, Stage::JobCacheAdmission, &arguments);
    let second = jobs::start(state.path(), "same-private-key", arguments.clone()).unwrap_err();
    let b = receipt(&second, Stage::JobCacheAdmission, &arguments);
    assert_ne!(a.attempt_id, b.attempt_id);
    assert_eq!(
        a.request_key_sha256,
        Some(brief::sha256_bytes(b"same-private-key"))
    );
    no_task_state(state.path());
}

#[test]
fn direct_source_and_sync_source_refusals_precede_reservation_and_preflight() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).unwrap();
    let arguments = delegation(prepared(fixture.path(), &epoch), &source);
    fs::write(source.join("tracked.txt"), "changed after preparation").unwrap();
    let state = temporary();
    let direct = jobs::start(state.path(), "source-key", arguments.clone()).unwrap_err();
    assert_eq!(direct.code, "phase_source_epoch_mismatch");
    receipt(&direct, Stage::JobSourceAdmission, &arguments);
    no_task_state(state.path());
    let calls = Calls::default();
    let sync = service(state.path(), Controlled::new(&calls))
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    assert_eq!(sync.code, direct.code);
    receipt(&sync, Stage::ExecutionSourceEpoch, &arguments);
    assert_eq!((calls.preflight.get(), calls.task.get()), (0, 0));
    no_task_state(state.path());
}

#[test]
fn preflight_429_and_shared_cooldown_record_their_exact_early_stages() {
    let state = temporary();
    let calls = Calls::default();
    let mut provider = Controlled::new(&calls);
    provider.preflight_error = Some(BridgeError::with_detail_values(
        "subscription_usage_rate_limited",
        "HTTP 429",
        "Wait.",
        [("retry_after", json!("60"))],
    ));
    let arguments = args();
    let mut application = service(state.path(), provider);
    let first = application
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    let a = receipt(&first, Stage::SubscriptionPreflight, &arguments);
    assert_eq!(first.code, "subscription_usage_rate_limited");
    assert!(
        first
            .details
            .as_ref()
            .unwrap()
            .contains_key("cooldown_until")
    );
    let second = application
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    let b = receipt(&second, Stage::ProviderCooldown, &arguments);
    assert_eq!(second.code, "provider_cooldown_active");
    assert_ne!(a.attempt_id, b.attempt_id);
    assert_eq!((calls.preflight.get(), calls.task.get()), (1, 0));
    no_task_state(state.path());
}

#[test]
fn quota_refusal_records_only_requested_identity_and_unknown_costs() {
    let state = temporary();
    let calls = Calls::default();
    let mut provider = Controlled::new(&calls);
    provider.utilization = 99.0;
    let arguments = args();
    let error = service(state.path(), provider)
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    assert_eq!(error.code, "subscription_quota_reserve");
    let retained = receipt(&error, Stage::QuotaPreflight, &arguments);
    assert_eq!(retained.requested.model_requested.as_deref(), Some("opus"));
    assert_eq!(retained.requested.effort_requested.as_deref(), Some("high"));
    assert_eq!(retained.request_key_sha256, None);
    assert_eq!((calls.preflight.get(), calls.task.get()), (1, 0));
    no_task_state(state.path());
}

#[test]
fn harness_binding_refuses_after_preflight_but_before_the_task() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).unwrap();
    let arguments = delegation(prepared(fixture.path(), &epoch), &source);
    let state = temporary();
    let calls = Calls::default();
    let error = service(state.path(), Controlled::new(&calls))
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    assert_eq!(error.code, "harness_changed_since_prepare");
    receipt(&error, Stage::HarnessBinding, &arguments);
    assert_eq!((calls.preflight.get(), calls.task.get()), (1, 0));
    no_task_state(state.path());
}

#[test]
fn harness_pin_refuses_before_preflight_when_installed_bytes_differ() {
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).unwrap();
    let arguments = delegation(prepared(fixture.path(), &epoch), &source);
    let versions = fixture.path().join("versions");
    fs::create_dir(&versions).unwrap();
    fs::write(versions.join("2.1.220"), "different installed bytes").unwrap();
    fs::set_permissions(versions.join("2.1.220"), fs::Permissions::from_mode(0o700)).unwrap();
    let state = temporary();
    let calls = Calls::default();
    let mut provider = Controlled::new(&calls);
    provider.versions = Some(versions);
    let error = service(state.path(), provider)
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    assert_eq!(error.code, "phase_harness_pin_mismatch");
    receipt(&error, Stage::HarnessPin, &arguments);
    assert_eq!((calls.preflight.get(), calls.task.get()), (0, 0));
    no_task_state(state.path());
}

#[test]
fn occupied_and_symlink_refusal_roots_preserve_original_error_and_contents() {
    for symlink_root in [false, true] {
        let state = temporary();
        let retained = state.path().join("retained");
        fs::write(&retained, "original occupant").unwrap();
        let destination = state.path().join(admission_refusal::DIRECTORY);
        if symlink_root {
            symlink(&retained, &destination).unwrap();
        } else {
            fs::write(&destination, "original occupant").unwrap();
        }
        let calls = Calls::default();
        let mut provider = Controlled::new(&calls);
        provider.preflight_error = Some(original());
        let error = service(state.path(), provider)
            .execute(args().as_object().unwrap())
            .unwrap_err();
        let expected = original();
        assert_eq!(
            (&error.code, &error.message, &error.next_action),
            (&expected.code, &expected.message, &expected.next_action)
        );
        let details = error.details.unwrap();
        assert_eq!(details["existing"], "original-detail");
        assert!(details.contains_key("admission_refusal_persistence_error"));
        assert!(!details.contains_key("admission_refusal"));
        assert_eq!(fs::read_to_string(&retained).unwrap(), "original occupant");
        assert_eq!(
            fs::read_to_string(&destination).unwrap(),
            "original occupant"
        );
        assert_eq!(
            fs::symlink_metadata(&destination)
                .unwrap()
                .file_type()
                .is_symlink(),
            symlink_root
        );
        assert_eq!(calls.task.get(), 0);
    }
}

#[test]
fn malformed_and_postcall_errors_have_no_admission_receipt() {
    for malformed in [true, false] {
        let state = temporary();
        let calls = Calls::default();
        let arguments = if malformed {
            json!({"task":false})
        } else {
            args()
        };
        let error = service(state.path(), Controlled::new(&calls))
            .execute(arguments.as_object().unwrap())
            .unwrap_err();
        assert!(!state.path().join(admission_refusal::DIRECTORY).exists());
        assert!(
            !error
                .details
                .as_ref()
                .is_some_and(|details| details.contains_key("admission_refusal"))
        );
        assert_eq!(calls.task.get(), u32::from(!malformed));
        if !malformed {
            assert!(
                error
                    .details
                    .as_ref()
                    .unwrap()
                    .contains_key("invocation_evidence")
            );
        }
    }
    let state = temporary();
    jobs::start(
        state.path(),
        "malformed",
        json!({"phase":"unknown","task":"x"}),
    )
    .unwrap_err();
    assert!(!state.path().join(admission_refusal::DIRECTORY).exists());
}

#[test]
fn durable_execution_uses_its_existing_job_failure_boundary() {
    let state = temporary();
    let calls = Calls::default();
    cooldown::record_rate_limit(state.path(), chrono::Utc::now(), Some("60"), "429").unwrap();
    let error = service(state.path(), Controlled::new(&calls))
        .execute_with_invocation(args().as_object().unwrap(), Uuid::new_v4())
        .unwrap_err();
    assert_eq!(error.code, "provider_cooldown_active");
    assert!(!state.path().join(admission_refusal::DIRECTORY).exists());
    assert_eq!((calls.preflight.get(), calls.task.get()), (0, 0));
}

#[test]
fn receipt_read_is_closed_bounded_private_and_identity_checked() {
    let state = temporary();
    let arguments = args();
    let calls = Calls::default();
    let mut provider = Controlled::new(&calls);
    provider.preflight_error = Some(original());
    let error = service(state.path(), provider)
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    let valid = receipt(&error, Stage::SubscriptionPreflight, &arguments);
    let original_path = PathBuf::from(
        error.details.unwrap()["admission_refusal"]["path"]
            .as_str()
            .unwrap(),
    );
    let other_root = temporary();
    let copy = other_root.path().join(format!("{}.json", valid.attempt_id));
    fs::copy(&original_path, &copy).unwrap();
    assert_eq!(
        admission_refusal::read(&copy).unwrap().attempt_id,
        valid.attempt_id
    );
    let content = serde_json::to_value(valid).unwrap();
    for (key, value) in [
        ("extra", json!(1)),
        ("stage", json!("after_task")),
        ("request_sha256", json!("unknown")),
        ("task_provider_call_attempted", json!(true)),
        ("attempt_id", json!("not-an-id")),
    ] {
        let mut invalid = content.clone();
        invalid[key] = value;
        fs::write(&copy, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert_eq!(
            admission_refusal::read(&copy).unwrap_err().code,
            "admission_refusal_invalid"
        );
    }
    fs::write(&copy, serde_json::to_vec(&content).unwrap()).unwrap();
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(admission_refusal::read(&copy).is_err());
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&copy, vec![b' '; 16 * 1024 + 1]).unwrap();
    assert!(admission_refusal::read(&copy).is_err());
    fs::remove_file(&copy).unwrap();
    symlink(&original_path, &copy).unwrap();
    assert!(admission_refusal::read(&copy).is_err());
    let renamed = other_root.path().join(format!("{}.json", Uuid::new_v4()));
    fs::copy(&original_path, &renamed).unwrap();
    assert!(admission_refusal::read(&renamed).is_err());
}

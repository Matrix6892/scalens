//! Raw immutable history fixtures. Expected contents are literal byte arrays,
//! independent of the capture hashes. No provider participates.
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use session_command_center_preview::opus::evidence::TaskEvidence;
use session_command_center_preview::opus::workspace_history::{
    CONTRACT, HistoryBinding, HistoryCapture, HistoryPolicy, read_delta,
};
use session_command_center_preview::opus::worktree::{
    IsolatedWorktree, create_isolated_worktree, inspect_isolated_worktree,
};
use session_command_center_preview::storage::CacheBudget;
use tempfile::TempDir;
use uuid::Uuid;
#[path = "fixtures/decision_frame.rs"]
mod decision_frame;

fn git(path: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-10-06T15:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}
fn policy(raw: u64) -> HistoryPolicy {
    HistoryPolicy::parse(&json!({"contract":CONTRACT,"max_raw_bytes_per_side":raw,"max_session_storage_bytes":64*1024*1024,
        "max_invocations":4,"expires_at":"2026-10-07T15:00:00Z"}), "2026-10-06T15:00:00Z").unwrap()
}

struct Fixture {
    _root: TempDir,
    source: PathBuf,
    state: PathBuf,
    isolated: IsolatedWorktree,
    session: String,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let physical = root.path().canonicalize().unwrap();
        let source = physical.join("source");
        let state = physical.join("state");
        fs::create_dir_all(&source).unwrap();
        git(&source, &["init", "--quiet"]);
        fs::write(source.join("tracked.txt"), b"seed\n").unwrap();
        fs::set_permissions(
            source.join("tracked.txt"),
            fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        git(&source, &["add", "tracked.txt"]);
        git(
            &source,
            &[
                "-c",
                "user.name=History fixture",
                "-c",
                "user.email=history@invalid",
                "commit",
                "--quiet",
                "-m",
                "seed",
            ],
        );
        let isolated =
            create_isolated_worktree(&source, &state, &Uuid::new_v4().to_string()).unwrap();
        Self {
            _root: root,
            source,
            state,
            isolated,
            session: Uuid::new_v4().to_string(),
        }
    }
    fn tree(&self) -> &Path {
        Path::new(&self.isolated.path)
    }
    fn begin(&self, phase: &str, policy: HistoryPolicy) -> (HistoryCapture, HistoryBinding) {
        let id = Uuid::new_v4();
        TaskEvidence::create(&self.state, id, Map::new()).unwrap();
        let binding = HistoryBinding {
            owner_delegation_id: self.isolated.workspace_id.clone(),
            session_id: self.session.clone(),
            invocation_id: id.to_string(),
            phase: phase.into(),
            prepared_delegation_digest: "a".repeat(64),
            baseline_commit: self.isolated.baseline_commit.clone(),
        };
        let capture = HistoryCapture::begin(
            &self.state,
            &self.isolated,
            binding.clone(),
            policy,
            now(),
            CacheBudget {
                cache_bytes: 0,
                disk_reserve_bytes: 0,
                job_headroom_bytes: 0,
            },
        )
        .unwrap();
        (capture, binding)
    }
    fn directory(&self, binding: &HistoryBinding) -> PathBuf {
        self.state
            .join("invocations")
            .join(&binding.invocation_id)
            .join("workspace-history")
    }
}

fn git_state(root: &Path) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let index = String::from_utf8(git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    ))
    .unwrap();
    (
        fs::read(index.trim()).unwrap(),
        git(root, &["rev-parse", "HEAD"]),
        git(root, &["for-each-ref"]),
    )
}

fn change<'a>(delta: &'a Value, path: &str) -> &'a Value {
    delta["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["path"] == path)
        .unwrap()
}

fn content(side: &Value) -> Vec<u8> {
    hex::decode(side["content_hex"].as_str().unwrap()).unwrap()
}

#[test]
fn three_invocations_keep_exact_raw_deltas_after_restart_and_live_mutation() {
    let fixture = Fixture::new();
    let tree = fixture.tree();
    fs::write(tree.join(".gitattributes"), b"tracked.txt text eol=lf\n").unwrap();
    fs::write(tree.join("tracked.txt"), b"staged\n").unwrap();
    git(tree, &["add", "tracked.txt"]);
    fs::write(tree.join("tracked.txt"), b"dirty\r\n").unwrap();
    fs::write(tree.join("binary.bin"), [0, 255, 1]).unwrap();
    fs::write(tree.join("untracked.txt"), b"new raw\n").unwrap();
    symlink("tracked.txt", tree.join("link")).unwrap();
    let primary_before = git_state(&fixture.source);
    let managed_before = git_state(tree);
    let (mut first, first_binding) = fixture.begin("execution", policy(4096));
    first.capture_before();
    fs::write(tree.join("tracked.txt"), b"first\r\n").unwrap();
    fs::set_permissions(tree.join("tracked.txt"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(tree.join("binary.bin"), [0, 255, 2, 128]).unwrap();
    fs::remove_file(tree.join("untracked.txt")).unwrap();
    fs::write(tree.join("added.txt"), b"added\0\n").unwrap();
    fs::remove_file(tree.join("link")).unwrap();
    symlink("added.txt", tree.join("link")).unwrap();
    assert_eq!(first.finish_after()["state"], "ready");
    let cumulative = inspect_isolated_worktree(
        tree,
        tree,
        &fixture.state,
        &fixture.isolated.baseline_commit,
    )
    .unwrap();
    let (mut second, second_binding) = fixture.begin("correction", policy(4096));
    second.capture_before();
    fs::write(tree.join("tracked.txt"), b"second\n").unwrap();
    fs::remove_file(tree.join("added.txt")).unwrap();
    assert_eq!(second.finish_after()["state"], "ready");
    let (mut third, third_binding) = fixture.begin("correction", policy(4096));
    third.capture_before();
    fs::write(tree.join("tracked.txt"), b"dirty\r\n").unwrap();
    fs::set_permissions(tree.join("tracked.txt"), fs::Permissions::from_mode(0o644)).unwrap();
    fs::remove_file(tree.join("binary.bin")).unwrap();
    assert_eq!(third.finish_after()["state"], "ready");
    drop((first, second, third));
    fs::write(tree.join("tracked.txt"), b"later external overwrite").unwrap();
    let first = read_delta(&fixture.state, &first_binding).unwrap();
    assert_eq!(
        content(&change(&first, "tracked.txt")["before"]),
        b"dirty\r\n"
    );
    assert_eq!(
        content(&change(&first, "tracked.txt")["after"]),
        b"first\r\n"
    );
    assert_eq!(change(&first, "tracked.txt")["before"]["mode"], 0o644);
    assert_eq!(change(&first, "tracked.txt")["after"]["mode"], 0o755);
    assert_eq!(
        content(&change(&first, "binary.bin")["before"]),
        [0, 255, 1]
    );
    assert_eq!(
        content(&change(&first, "binary.bin")["after"]),
        [0, 255, 2, 128]
    );
    assert_eq!(content(&change(&first, "link")["before"]), b"tracked.txt");
    assert_eq!(content(&change(&first, "link")["after"]), b"added.txt");
    assert!(change(&first, "untracked.txt")["after"].is_null());
    assert!(change(&first, "added.txt")["before"].is_null());
    let second = read_delta(&fixture.state, &second_binding).unwrap();
    assert_eq!(
        content(&change(&second, "tracked.txt")["before"]),
        b"first\r\n"
    );
    assert_eq!(
        content(&change(&second, "tracked.txt")["after"]),
        b"second\n"
    );
    let third = read_delta(&fixture.state, &third_binding).unwrap();
    assert_eq!(
        content(&change(&third, "tracked.txt")["before"]),
        b"second\n"
    );
    assert_eq!(
        content(&change(&third, "tracked.txt")["after"]),
        b"dirty\r\n"
    );
    assert!(change(&third, "binary.bin")["after"].is_null());
    assert_eq!(read_delta(&fixture.state, &first_binding).unwrap(), first);
    assert_eq!(git_state(&fixture.source), primary_before);
    assert_eq!(git_state(tree), managed_before);
    assert!(cumulative.changed_files.contains(&"tracked.txt".to_owned()));
    eprintln!(
        "history fixture raw/capture/storage cost: {}",
        first["capture_cost"]
    );
}

#[test]
fn missing_corrupt_wrong_identity_and_symlink_reads_refuse_without_live_fallback() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(64));
    capture.capture_before();
    fs::write(fixture.tree().join("tracked.txt"), b"result\n").unwrap();
    assert_eq!(capture.finish_after()["state"], "ready");
    let directory = fixture.directory(&binding);
    let valid = read_delta(&fixture.state, &binding).unwrap();
    for field in ["owner", "session", "digest", "baseline", "phase"] {
        let mut wrong = binding.clone();
        match field {
            "owner" => wrong.owner_delegation_id = Uuid::new_v4().to_string(),
            "session" => wrong.session_id = Uuid::new_v4().to_string(),
            "digest" => wrong.prepared_delegation_digest = "b".repeat(64),
            "baseline" => wrong.baseline_commit = "c".repeat(40),
            _ => wrong.phase = "correction".into(),
        }
        assert_eq!(
            read_delta(&fixture.state, &wrong).unwrap_err().code,
            "workspace_history_binding_mismatch"
        );
    }
    let blob = directory.join("before/000000.raw");
    let saved = fs::read(&blob).unwrap();
    fs::write(&blob, b"different").unwrap();
    assert!(read_delta(&fixture.state, &binding).is_err());
    fs::write(&blob, &saved).unwrap();
    assert_eq!(read_delta(&fixture.state, &binding).unwrap(), valid);
    fs::remove_file(&blob).unwrap();
    symlink(fixture.tree().join("tracked.txt"), &blob).unwrap();
    assert!(read_delta(&fixture.state, &binding).is_err());
    fs::remove_file(&blob).unwrap();
    assert!(read_delta(&fixture.state, &binding).is_err());
    let after = directory.join("after");
    fs::rename(&after, directory.join("saved-after")).unwrap();
    symlink(fixture.tree(), &after).unwrap();
    assert!(read_delta(&fixture.state, &binding).is_err());
}

#[test]
fn before_only_crash_stays_pending_and_publication_never_overwrites() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(64));
    capture.capture_before();
    let directory = fixture.directory(&binding);
    let before = fs::read(directory.join("before/manifest.json")).unwrap();
    capture.capture_before();
    assert_eq!(
        fs::read(directory.join("before/manifest.json")).unwrap(),
        before
    );
    drop(capture);
    fs::write(fixture.tree().join("tracked.txt"), b"unrelated later files").unwrap();
    assert_eq!(
        read_delta(&fixture.state, &binding).unwrap_err().code,
        "workspace_history_pending"
    );
    assert!(!directory.join("terminal.json").exists());
    let reopened = HistoryCapture::begin(
        &fixture.state,
        &fixture.isolated,
        binding.clone(),
        policy(64),
        now(),
        CacheBudget {
            cache_bytes: 0,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    );
    assert!(reopened.is_err());
    assert_eq!(
        fs::read(directory.join("before/manifest.json")).unwrap(),
        before
    );
}

#[test]
fn raw_limit_boundary_mode_only_changes_and_expiry_are_explicit() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(5));
    capture.capture_before();
    fs::set_permissions(
        fixture.tree().join("tracked.txt"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    assert_eq!(capture.finish_after()["state"], "ready");
    let delta = read_delta(&fixture.state, &binding).unwrap();
    assert_eq!(content(&change(&delta, "tracked.txt")["after"]), b"seed\n");
    assert_eq!(change(&delta, "tracked.txt")["after"]["mode"], 0o600);
    let (mut larger, larger_binding) = fixture.begin("correction", policy(5));
    larger.capture_before();
    fs::write(fixture.tree().join("tracked.txt"), b"longer").unwrap();
    assert_eq!(larger.finish_after()["state"], "unavailable");
    assert_eq!(
        read_delta(&fixture.state, &larger_binding)
            .unwrap_err()
            .code,
        "workspace_history_unavailable"
    );
    let id = Uuid::new_v4();
    TaskEvidence::create(&fixture.state, id, Map::new()).unwrap();
    let mut expired = binding.clone();
    expired.invocation_id = id.to_string();
    let error = HistoryCapture::begin(
        &fixture.state,
        &fixture.isolated,
        expired,
        policy(5),
        now() + chrono::Duration::days(2),
        CacheBudget {
            cache_bytes: 0,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    );
    assert!(matches!(error,Err(error) if error.code=="workspace_history_expired"));
    // Historical data remains readable independently of the current clock.
    assert_eq!(read_delta(&fixture.state, &binding).unwrap(), delta);
}

#[test]
fn source_symlink_escape_and_configured_clean_filter_refuse() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(64));
    symlink("../../../../outside", fixture.tree().join("link")).unwrap();
    capture.capture_before();
    assert_eq!(capture.finish_after()["state"], "unavailable");
    assert!(read_delta(&fixture.state, &binding).is_err());
    fs::remove_file(fixture.tree().join("link")).unwrap();
    let marker = fixture.source.join("filter-ran");
    git(
        fixture.tree(),
        &[
            "config",
            "filter.bad.clean",
            &format!("touch {}", marker.display()),
        ],
    );
    let id = Uuid::new_v4();
    TaskEvidence::create(&fixture.state, id, Map::new()).unwrap();
    let mut other = binding;
    other.invocation_id = id.to_string();
    assert!(
        HistoryCapture::begin(
            &fixture.state,
            &fixture.isolated,
            other,
            policy(64),
            now(),
            CacheBudget {
                cache_bytes: 0,
                disk_reserve_bytes: 0,
                job_headroom_bytes: 0
            }
        )
        .is_err()
    );
    assert!(!marker.exists());
}

#[test]
fn finite_session_invocation_and_disk_reserve_quota_refuse() {
    let fixture = Fixture::new();
    let mut one = policy(64);
    one.max_invocations = 1;
    let (mut first, binding) = fixture.begin("execution", one.clone());
    first.capture_before();
    assert_eq!(first.finish_after()["state"], "ready");
    let id = Uuid::new_v4();
    TaskEvidence::create(&fixture.state, id, Map::new()).unwrap();
    let mut second = binding.clone();
    second.invocation_id = id.to_string();
    assert!(
        matches!(HistoryCapture::begin(&fixture.state,&fixture.isolated,second,one,now(),CacheBudget{cache_bytes:0,disk_reserve_bytes:0,job_headroom_bytes:0}),Err(error) if error.code=="workspace_history_quota")
    );
    let other = Fixture::new();
    let id = Uuid::new_v4();
    TaskEvidence::create(&other.state, id, Map::new()).unwrap();
    let mut blocked = binding;
    blocked.invocation_id = id.to_string();
    blocked.owner_delegation_id = other.isolated.workspace_id.clone();
    blocked.baseline_commit = other.isolated.baseline_commit.clone();
    blocked.session_id = other.session.clone();
    assert!(
        matches!(HistoryCapture::begin(&other.state,&other.isolated,blocked,policy(64),now(),CacheBudget{cache_bytes:0,disk_reserve_bytes:u64::MAX,job_headroom_bytes:0}),Err(error) if error.code=="workspace_history_quota")
    );
}

#[test]
fn policy_is_closed_and_expiry_is_bound_to_preparation_time() {
    let base = serde_json::to_value(policy(64)).unwrap();
    for (field, value) in [
        ("max_raw_bytes_per_side", json!(0)),
        ("max_invocations", json!(5)),
        ("expires_at", json!("2026-10-14T15:00:00Z")),
        ("contract", json!("unknown")),
        ("extra", json!(true)),
    ] {
        let mut changed = base.clone();
        changed[field] = value;
        assert!(HistoryPolicy::parse(&changed, "2026-10-06T15:00:00Z").is_err());
    }
    let mut absent = base;
    absent.as_object_mut().unwrap().remove("expires_at");
    assert!(HistoryPolicy::parse(&absent, "2026-10-06T15:00:00Z").is_err());
}

#[test]
fn occupied_terminal_preserves_capture_cause_and_secondary_publication_failure() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(5));
    let terminal = fixture.directory(&binding).join("terminal.json");
    fs::write(&terminal, b"occupied immutable entry").unwrap();
    fs::write(fixture.tree().join("tracked.txt"), b"sixsix").unwrap();
    capture.capture_before();
    let handle = capture.finish_after();
    assert_eq!(handle["state"], "unavailable");
    // The occupied terminal is read during admission before source capture.
    assert_eq!(handle["error"]["code"], "workspace_history_corrupt");
    assert_eq!(
        handle["publication_error"]["code"],
        "workspace_history_unavailable"
    );
    assert_eq!(fs::read(&terminal).unwrap(), b"occupied immutable entry");
    assert!(read_delta(&fixture.state, &binding).is_err());
}

#[test]
fn existing_invocation_publisher_still_syncs_and_refuses_occupied_or_symlink_outcomes() {
    let fixture = Fixture::new();
    let id = Uuid::new_v4();
    let evidence = TaskEvidence::create(&fixture.state, id, Map::new()).unwrap();
    evidence.publish_outcome(None).unwrap();
    let outcome = fixture
        .state
        .join("invocations")
        .join(id.to_string())
        .join("outcome.json");
    let retained = fs::read(&outcome).unwrap();
    assert!(evidence.publish_outcome(None).is_err());
    assert_eq!(fs::read(&outcome).unwrap(), retained);
    let id = Uuid::new_v4();
    let evidence = TaskEvidence::create(&fixture.state, id, Map::new()).unwrap();
    let outcome = fixture
        .state
        .join("invocations")
        .join(id.to_string())
        .join("outcome.json");
    let destination = fixture.state.join("outside-outcome");
    fs::write(&destination, b"preserved external file").unwrap();
    symlink(&destination, &outcome).unwrap();
    assert!(evidence.publish_outcome(None).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"preserved external file");
    assert!(
        fs::symlink_metadata(&outcome)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn cli_reads_exact_hex_delta_and_binding_failure_without_mutating_history() {
    let fixture = Fixture::new();
    let (mut capture, binding) = fixture.begin("execution", policy(64));
    capture.capture_before();
    fs::write(fixture.tree().join("tracked.txt"), [0, 255, 13, 10]).unwrap();
    assert_eq!(capture.finish_after()["state"], "ready");
    let expected = read_delta(&fixture.state, &binding).unwrap();
    let request = fixture.state.join("history-request.json");
    fs::write(&request, serde_json::to_vec(&binding).unwrap()).unwrap();
    let call = || {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["opus", "workspace-history", "--state-dir"])
            .arg(&fixture.state)
            .arg("--request")
            .arg(&request)
            .output()
            .unwrap()
    };
    let output = call();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let observed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(observed, expected);
    assert_eq!(
        content(&change(&observed, "tracked.txt")["after"]),
        [0, 255, 13, 10]
    );
    let mut wrong = binding.clone();
    wrong.prepared_delegation_digest = "b".repeat(64);
    fs::write(&request, serde_json::to_vec(&wrong).unwrap()).unwrap();
    let output = call();
    assert_eq!(output.status.code(), Some(2));
    let observed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        observed["error"]["code"],
        "workspace_history_binding_mismatch"
    );
    assert_eq!(read_delta(&fixture.state, &binding).unwrap(), expected);
}

struct ControlledProvider {
    bytes: Vec<u8>,
    fail: bool,
}

impl session_command_center_preview::opus::execution::ExecutionProvider for ControlledProvider {
    fn preflight(
        &mut self,
    ) -> Result<
        session_command_center_preview::opus::claude::ClaudePreflight,
        session_command_center_preview::opus::error::BridgeError,
    > {
        use session_command_center_preview::opus::claude::*;
        let window = UsageWindow {
            utilization: 1.0,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/fixture/no-provider".into(),
            claude_version: "2.1.220 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: session_command_center_preview::models::OPUS.into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: Utc::now().to_rfc3339(),
                source: "controlled-history-fixture".into(),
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
                maximum_relevant_utilization: 1.0,
            },
        })
    }
    fn call(
        &mut self,
        request: &session_command_center_preview::opus::claude::ClaudeRequest,
        preflight: &session_command_center_preview::opus::claude::ClaudePreflight,
    ) -> Result<
        session_command_center_preview::opus::claude::ClaudeResponse,
        session_command_center_preview::opus::error::BridgeError,
    > {
        fs::write(
            Path::new(request.worktree_root.as_ref().unwrap()).join("tracked.txt"),
            &self.bytes,
        )
        .unwrap();
        if self.fail {
            return Err(
                session_command_center_preview::opus::error::BridgeError::with_detail_values(
                    "fixture_provider_failure",
                    "controlled failure after raw write",
                    "Root reviews the failure",
                    [(
                        "observed_cost",
                        json!({"actual_models":[request.model],"duration_ms":42.0,"list_price_estimate_usd":0.125,"token_usage":{"input_tokens":17,"output_tokens":19}}),
                    )],
                ),
            );
        }
        Ok(
            session_command_center_preview::opus::claude::ClaudeResponse {
                result: "controlled delivery".into(),
                session_id: request.session_id.clone(),
                actual_models: vec![request.model.clone()],
                model_usage: Map::new(),
                duration_ms: Some(42.0),
                duration_api_ms: Some(40.0),
                total_cost_usd_estimate: Some(0.125),
                usage: json!({"input_tokens":17,"output_tokens":19})
                    .as_object()
                    .unwrap()
                    .clone(),
                subscription_usage: preflight.subscription_usage.clone(),
                subagent_count: 0,
                max_concurrent_subagents: 0,
                permission_denial_count: 0,
            },
        )
    }
}

// Reuse the frozen public preparation fixture's packet/request, then compile
// and seal a new envelope through the actual learning/prepared APIs.
fn prepared_history(fixture: &Fixture, raw: u64) -> Value {
    use session_command_center_preview::{
        brief,
        harness::Seal,
        learning::{LearningCycle, PrepareOutcome},
        models,
    };
    let legacy: Value =
        serde_json::from_str(include_str!("fixtures/prepared-decision-frame-legacy.json")).unwrap();
    let mut packet = legacy["prepared"]["resolved_packet"].clone();
    let mut request = legacy["prepared"]["lesson_selection_receipt"]["request"].clone();
    request["brief_version"] = json!(brief::BRIEF_VERSION);
    request["model"] = json!(models::latest(models::OPUS));
    let instant = Utc::now();
    let mut pilot = policy(raw);
    pilot.expires_at = (instant + chrono::Duration::days(1)).to_rfc3339();
    let staged = fixture.source.parent().unwrap().join("staged-skills");
    let mut skills = Vec::new();
    for name in ["ponytail", "orch-worker"] {
        let content = format!("# {name}\n\nfixture contract\n");
        let relative = format!(".claude/skills/{name}/SKILL.md");
        fs::create_dir_all(fixture.source.join(&relative).parent().unwrap()).unwrap();
        fs::write(fixture.source.join(&relative), content.as_bytes()).unwrap();
        fs::create_dir_all(staged.join(name)).unwrap();
        fs::write(staged.join(name).join("SKILL.md"), content.as_bytes()).unwrap();
        skills.push(
            json!({"relative_path":relative,"sha256":brief::sha256_bytes(content.as_bytes())}),
        );
    }
    packet["execution_binding"] = json!({"source_epoch":session_command_center_preview::opus::worktree::capture_git_source_epoch(&fixture.source).unwrap(),"skills":skills,"writable_paths":["tracked.txt"],"workspace_history":pilot});
    let route = request["runtime_host_route_id"].as_str().unwrap();
    let manifest = json!({"schemaVersion":2,"agentModes":{"fixture-mode":{"harnessFamily":"claude-code","nativePreset":"stream-json-isolated-worktree","status":"proven"}},
        "modelTargets":{"fixture-target":{"provider":"anthropic","model":request["model"],"reasoning":"high"}},"capabilityProfiles":{"opus-bridge-worker":{"requiredSkills":["ponytail","orch-worker"],"inputPolicy":"standard"}},
        "routes":{route:{"harnessFamily":"claude-code","agentModeId":"fixture-mode","modelTargetId":"fixture-target","capabilityProfileId":"opus-bridge-worker","status":"proven","selectionEnabled":true}}});
    // The saved request names this native agent mode; use its exact spelling.
    let mut manifest = manifest;
    manifest["agentModes"][request["agent_mode"].as_str().unwrap()] =
        manifest["agentModes"]["fixture-mode"].clone();
    manifest["routes"][route]["agentModeId"] = request["agent_mode"].clone();
    let mut event = json!({"schema_version":2,"ts":(instant-chrono::Duration::hours(1)).to_rfc3339(),"context_digest":"1".repeat(64),"skill_digest":"2".repeat(64),"attempt_receipt_digest":"3".repeat(64),
        "understanding":{"initial_status":"aligned","sol_verdict":"accept","rebrief_count":0,"mismatch_categories":[],"repair_kind":"none","initial_receipt_digest":"4".repeat(64),"final_receipt_digest":"5".repeat(64),"packet_digest":"6".repeat(64),"task_role":"implementation","logical_parent_packet_id":"fixture-parent","runtime_host_route_id":route},
        "outcome":"accepted_first_pass","gate_covered":true,"gate_name":"fixture gate","critic_covered":false,"critic_findings_accepted":0,"critic_findings_rejected":0,"escaped_defects":0});
    for field in [
        "deployment_namespace",
        "owner_namespace",
        "project_namespace",
        "policy_namespace",
        "task_family",
        "provider",
        "model",
        "harness",
        "profile",
        "reasoning",
        "harness_release",
        "agent_mode",
        "brief_version",
        "understanding_policy",
        "toolchain_epoch",
    ] {
        event[field] = request[field].clone();
    }
    let cycle = LearningCycle::new(fixture.source.parent().unwrap().join("learning"));
    cycle.record(&event).unwrap();
    let prepared = match cycle
        .prepare(
            &packet,
            &request,
            &manifest,
            route,
            &["ponytail".into(), "orch-worker".into()],
            &json!({}),
            &staged,
            None,
            Some(&instant.to_rfc3339()),
            &Seal {
                family: "claude-code".into(),
                release: "2.1.220".into(),
                sha256: "0".repeat(64),
            },
        )
        .unwrap()
    {
        PrepareOutcome::Ready(value) => value.into_value(),
        PrepareOutcome::Blocked(value) => panic!("unexpected fixture block: {value}"),
    };
    session_command_center_preview::opus::prepared::accept_understanding(
        prepared,
        &decision_frame::with_frame(legacy["receipt"].clone()),
        0,
    )
    .unwrap()
}

#[test]
fn production_hooks_capture_provider_ok_and_err_and_preserve_cost_when_history_unavailable() {
    use session_command_center_preview::opus::{
        execution::ExecutionService,
        profile::{ProfileStore, StoredEvent},
    };
    for (fail, raw) in [(false, 4096), (true, 4096), (false, 128)] {
        let fixture = Fixture::new();
        let prepared = prepared_history(&fixture, raw);
        let arguments=json!({"task":prepared["resolved_packet"]["packet_id"],"phase":"execution","prepared_delegation":prepared,
            "cwd":fixture.source,"filesystem_access":"isolated-worktree"}).as_object().unwrap().clone();
        let bytes = if raw == 128 {
            vec![b'x'; 256]
        } else {
            b"provider raw\r\n".to_vec()
        };
        let store = ProfileStore::new(&fixture.state);
        store.initialize().unwrap();
        let result = ExecutionService::with_provider(
            store.clone(),
            ControlledProvider {
                bytes: bytes.clone(),
                fail,
            },
        )
        .execute(&arguments);
        let history = if fail {
            let error = result.unwrap_err();
            assert_eq!(error.code, "fixture_provider_failure");
            let details = error.details.unwrap();
            assert_eq!(details["attempt_cost_recorded"], true);
            details["invocation_evidence"]["workspace_history"].clone()
        } else {
            let output = result.unwrap();
            assert_eq!(output["ok"], true);
            output["workspace_history"].clone()
        };
        assert_eq!(
            history["state"],
            if raw == 128 { "unavailable" } else { "ready" }
        );
        if raw != 128 {
            let binding = serde_json::from_value(history["binding"].clone()).unwrap();
            let delta = read_delta(&fixture.state, &binding).unwrap();
            assert_eq!(content(&change(&delta, "tracked.txt")["before"]), b"seed\n");
            assert_eq!(content(&change(&delta, "tracked.txt")["after"]), bytes);
        }
        let events = store.read_events().unwrap();
        let attempt = events
            .iter()
            .rev()
            .find_map(|event| match event {
                StoredEvent::Delegation(value) => Some(value),
                _ => None,
            })
            .unwrap();
        assert_eq!(attempt.list_price_estimate_usd, Some(0.125));
        assert_eq!(attempt.duration_ms, Some(42.0));
        assert_eq!(attempt.token_usage.as_ref().unwrap()["input_tokens"], 17);
    }
}

#[test]
fn production_corrections_keep_retained_owner_and_each_exact_provider_delta() {
    use session_command_center_preview::opus::{
        execution::ExecutionService, profile::ProfileStore,
    };
    let fixture = Fixture::new();
    let prepared = prepared_history(&fixture, 4096);
    let mut arguments=json!({"task":prepared["resolved_packet"]["packet_id"],"phase":"execution","prepared_delegation":prepared,
        "cwd":fixture.source,"filesystem_access":"isolated-worktree"}).as_object().unwrap().clone();
    let store = ProfileStore::new(&fixture.state);
    store.initialize().unwrap();
    let primary = git_state(&fixture.source);
    let mut bindings = Vec::new();
    let mut owner = None;
    let mut retained = None;
    for bytes in [b"first\r\n".as_slice(), b"second\n", b"seed\n"] {
        let output = ExecutionService::with_provider(
            store.clone(),
            ControlledProvider {
                bytes: bytes.to_vec(),
                fail: false,
            },
        )
        .execute(&arguments)
        .unwrap();
        let history = &output["workspace_history"];
        assert_eq!(history["state"], "ready");
        let binding: HistoryBinding = serde_json::from_value(history["binding"].clone()).unwrap();
        if let Some(owner) = &owner {
            assert_eq!(&binding.owner_delegation_id, owner);
        } else {
            owner = Some(binding.owner_delegation_id.clone());
        }
        if !bindings.is_empty() {
            assert_ne!(
                binding.owner_delegation_id,
                output["delegation_id"].as_str().unwrap_or(""),
                "resumed call has a new delegation ID but retains the original owner"
            );
        }
        bindings.push(binding);
        arguments.insert("phase".into(), json!("correction"));
        arguments.insert("session_id".into(), output["session_id"].clone());
        retained = Some(PathBuf::from(output["worktree"]["path"].as_str().unwrap()));
    }
    let tree = retained.unwrap();
    fs::write(tree.join("tracked.txt"), b"unrelated later overwrite").unwrap();
    for (index, (before, after)) in [
        (b"seed\n".as_slice(), b"first\r\n".as_slice()),
        (b"first\r\n", b"second\n"),
        (b"second\n", b"seed\n"),
    ]
    .iter()
    .enumerate()
    {
        let delta = read_delta(&fixture.state, &bindings[index]).unwrap();
        assert_eq!(content(&change(&delta, "tracked.txt")["before"]), *before);
        assert_eq!(content(&change(&delta, "tracked.txt")["after"]), *after);
    }
    assert_eq!(git_state(&fixture.source), primary);
}

#[test]
fn file_symlink_file_changes_and_missing_tracked_parent_are_exact() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.tree().join("nested")).unwrap();
    fs::write(fixture.tree().join("nested/file"), b"nested\n").unwrap();
    git(fixture.tree(), &["add", "nested/file"]);
    let (mut first, binding) = fixture.begin("execution", policy(64));
    first.capture_before();
    fs::remove_file(fixture.tree().join("tracked.txt")).unwrap();
    symlink("dangling-target", fixture.tree().join("tracked.txt")).unwrap();
    assert_eq!(first.finish_after()["state"], "ready");
    let delta = read_delta(&fixture.state, &binding).unwrap();
    assert_eq!(change(&delta, "tracked.txt")["before"]["kind"], "regular");
    assert_eq!(change(&delta, "tracked.txt")["after"]["kind"], "symlink");
    assert_eq!(
        content(&change(&delta, "tracked.txt")["after"]),
        b"dangling-target"
    );
    let (mut second, binding) = fixture.begin("correction", policy(64));
    second.capture_before();
    fs::remove_file(fixture.tree().join("tracked.txt")).unwrap();
    fs::write(fixture.tree().join("tracked.txt"), [255, 0]).unwrap();
    fs::remove_dir_all(fixture.tree().join("nested")).unwrap();
    assert_eq!(second.finish_after()["state"], "ready");
    let delta = read_delta(&fixture.state, &binding).unwrap();
    assert_eq!(change(&delta, "tracked.txt")["before"]["kind"], "symlink");
    assert_eq!(change(&delta, "tracked.txt")["after"]["kind"], "regular");
    assert_eq!(content(&change(&delta, "tracked.txt")["after"]), [255, 0]);
    assert_eq!(
        content(&change(&delta, "nested/file")["before"]),
        b"nested\n"
    );
    assert!(change(&delta, "nested/file")["after"].is_null());
}

#[test]
fn tiny_and_empty_blobs_cannot_hide_allocated_side_storage_from_quota() {
    let fixture = Fixture::new();
    fs::write(fixture.tree().join("tiny-00000"), [1]).unwrap();
    fs::write(fixture.tree().join("empty"), []).unwrap();
    let unit = fs::metadata(fixture.tree().join("tiny-00000"))
        .unwrap()
        .blocks()
        .checked_mul(512)
        .unwrap();
    assert!(
        unit > 0,
        "native allocation facts must be available for this fixture"
    );
    let count = ((8 * 1024 * 1024 + 4096) / unit + 8) as usize;
    assert!(
        count < 10_000,
        "fixture stays below the independent untracked count guard"
    );
    for index in 1..count {
        fs::write(fixture.tree().join(format!("tiny-{index:05}")), [1]).unwrap();
    }
    let (mut capture, binding) = fixture.begin("execution", policy(4096));
    capture.capture_before();
    let refused = capture.finish_after();
    assert_eq!(refused["state"], "unavailable");
    assert_eq!(refused["error"]["code"], "workspace_history_quota");
    assert!(
        !fixture
            .directory(&binding)
            .join("before/manifest.json")
            .exists()
    );
    assert_eq!(
        read_delta(&fixture.state, &binding).unwrap_err().code,
        "workspace_history_unavailable"
    );
    // Same raw contract admits the small control with exact tiny/empty bytes.
    for index in 1..count {
        fs::remove_file(fixture.tree().join(format!("tiny-{index:05}"))).unwrap();
    }
    let (mut control, control_binding) = fixture.begin("correction", policy(4096));
    control.capture_before();
    fs::write(fixture.tree().join("tiny-00000"), [2]).unwrap();
    assert_eq!(control.finish_after()["state"], "ready");
    let delta = read_delta(&fixture.state, &control_binding).unwrap();
    assert_eq!(content(&change(&delta, "tiny-00000")["before"]), [1]);
    assert_eq!(content(&change(&delta, "tiny-00000")["after"]), [2]);
    assert!(
        delta["capture_cost"]["quota_storage_bytes"]
            .as_u64()
            .unwrap()
            > delta["capture_cost"]["stored_bytes"].as_u64().unwrap()
    );
}

#[test]
fn many_empty_blobs_exhaust_the_fixed_entry_allowance() {
    let fixture = Fixture::new();
    let descriptor = fs::File::open(fixture.tree()).unwrap();
    let mut facts = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    assert_eq!(
        unsafe { libc::fstatvfs(descriptor.as_raw_fd(), facts.as_mut_ptr()) },
        0
    );
    let unit = unsafe { facts.assume_init() }.f_frsize as u64;
    assert!(unit > 0);
    // Literal empty contents are a distinct counterexample from one-byte blobs.
    const EMPTY_COUNT: usize = 3000;
    assert!(EMPTY_COUNT as u64 * unit > 8 * 1024 * 1024 + 64);
    for index in 0..EMPTY_COUNT {
        fs::write(fixture.tree().join(format!("empty-{index:05}")), []).unwrap();
    }
    let empty = fs::metadata(fixture.tree().join("empty-00000")).unwrap();
    assert_eq!(empty.len(), 0);
    eprintln!(
        "empty-entry fixture: count={EMPTY_COUNT}, native_unit={unit}, len={}, blocks={}",
        empty.len(),
        empty.blocks()
    );
    let (mut capture, binding) = fixture.begin("execution", policy(64));
    capture.capture_before();
    let refused = capture.finish_after();
    assert_eq!(refused["state"], "unavailable");
    assert_eq!(refused["error"]["code"], "workspace_history_quota");
    assert!(
        !fixture
            .directory(&binding)
            .join("before/manifest.json")
            .exists()
    );
    assert_eq!(
        read_delta(&fixture.state, &binding).unwrap_err().code,
        "workspace_history_unavailable"
    );

    // Keep one literal empty blob as a control under the identical raw cap.
    for index in 1..EMPTY_COUNT {
        fs::remove_file(fixture.tree().join(format!("empty-{index:05}"))).unwrap();
    }
    let (mut control, control_binding) = fixture.begin("correction", policy(64));
    control.capture_before();
    fs::remove_file(fixture.tree().join("empty-00000")).unwrap();
    assert_eq!(control.finish_after()["state"], "ready");
    let delta = read_delta(&fixture.state, &control_binding).unwrap();
    assert_eq!(
        content(&change(&delta, "empty-00000")["before"]),
        Vec::<u8>::new()
    );
    assert!(change(&delta, "empty-00000")["after"].is_null());
    let quota = delta["capture_cost"]["quota_storage_bytes"]
        .as_u64()
        .unwrap();
    let logical = delta["capture_cost"]["stored_bytes"].as_u64().unwrap();
    assert!(quota > logical);
    eprintln!(
        "empty-entry control: stored_bytes={logical}, quota_storage_bytes={quota}, native_unit={unit}"
    );
}

//! Session ownership through the production execution and process seams.
//! Controlled preflight replaces account probes; a local Rust executable is
//! the transport. Barriers observe its actual launch, exit and surviving child.
//! No model, paid provider or route qualification is involved.

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use session_command_center_preview::models;
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow, call_claude_with_evidence_at,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::evidence::TaskEvidence;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::profile::{DelegationInput, ProfileStore};
use session_command_center_preview::storage::worktree_collector_lease;
use tempfile::TempDir;
use uuid::Uuid;

const SESSION: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

// Only the fixture-owned surviving process group, never a host process. The
// guard cleans it even when a refusal assertion fails after owner death.
struct SurvivingGroup(i32);

impl Drop for SurvivingGroup {
    fn drop(&mut self) {
        unsafe {
            libc::kill(-self.0, libc::SIGKILL);
        }
    }
}

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(15);
    // File creation precedes its write; a complete line is the fixture barrier.
    while !fs::read(path).is_ok_and(|bytes| bytes.ends_with(b"\n")) {
        assert!(
            Instant::now() < deadline,
            "barrier not reached: {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn fixture_binary() -> &'static Path {
    static BINARY: OnceLock<(TempDir, PathBuf)> = OnceLock::new();
    &BINARY.get_or_init(|| {
        let root = temporary();
        let source = root.path().join("transport.rs");
        let binary = root.path().join("transport");
        fs::write(&source, r##"
use std::{env, fs, io::{self, Read}, path::Path, thread, time::{Duration, Instant}};
unsafe extern "C" { fn fork() -> i32; fn setsid() -> i32; }
fn wait(path: &Path) {
    let end = Instant::now() + Duration::from_secs(30);
    while !path.exists() {
        assert!(Instant::now() < end, "fixture release timed out");
        thread::sleep(Duration::from_millis(5));
    }
}
fn main() {
    let mut prompt = String::new();
    io::stdin().read_to_string(&mut prompt).unwrap();
    let args: Vec<_> = env::args().collect();
    let session = args.windows(2).find(|a| a[0] == "--resume" || a[0] == "--session-id").unwrap()[1].clone();
    let root = env::current_dir().unwrap();
    let path = |kind: &str| root.join(format!("{kind}-{session}"));
    let mode = fs::read_to_string(path("mode")).unwrap_or_else(|_| "success".into());
    let mut transport = fs::OpenOptions::new().create(true).append(true).open(path("transport")).unwrap();
    use std::io::Write;
    writeln!(transport, "{}", std::process::id()).unwrap();
    println!(r#"{{"type":"system","subtype":"init","model":"__MODEL__"}}"#);
    if mode == "hold" { wait(&path("release")); }
    if mode == "drain" || mode == "stuck" || mode == "secondary-stuck" {
        let child = unsafe { fork() };
        assert!(child >= 0);
        if child == 0 {
            assert!(unsafe { setsid() } > 0);
            fs::write(path("child"), std::process::id().to_string()).unwrap();
            wait(&path("cleanup"));
            fs::write(path("child-ended"), b"done\n").unwrap();
            return;
        }
        wait(&path("child"));
    }
    if mode == "secondary-stuck" {
        println!(r#"{{"type":"system","subtype":"init","model":"foreign-model"}}"#);
    }
    if mode == "error" {
        println!(r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"result":"controlled provider error","session_id":"{session}","modelUsage":{{"__MODEL__":{{}}}},"permission_denials":[]}}"#);
    } else {
        println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"controlled delivery","session_id":"{session}","modelUsage":{{"__MODEL__":{{}}}},"permission_denials":[]}}"#);
    }
    fs::write(path("parent-ended"), b"done\n").unwrap();
}
"##.replace("__MODEL__", models::latest(models::OPUS))).unwrap();
        let compiled = Command::new("rustc").args(["--edition=2024"])
            .arg(&source).arg("-o").arg(&binary).output().unwrap();
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        (root, binary)
    }).1
}

struct NativeFixture {
    cwd: PathBuf,
    label: String,
}

impl ExecutionProvider for NativeFixture {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        fs::write(
            self.cwd.join(format!("preflight-{}", self.label)),
            b"called",
        )
        .unwrap();
        let window = UsageWindow {
            utilization: 10.0,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: fixture_binary().display().to_string(),
            claude_version: "2.1.278 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: models::OPUS.into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: chrono::Utc::now().to_rfc3339(),
                source: "local-process-fixture".into(),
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
                maximum_relevant_utilization: 10.0,
            },
        })
    }

    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        panic!("execution must use its evidence-bearing call");
    }

    fn call_with_evidence(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
        evidence: &TaskEvidence,
    ) -> Result<ClaudeResponse, BridgeError> {
        let response =
            call_claude_with_evidence_at(fixture_binary(), request, Some(preflight), evidence);
        if self.label.ends_with("profile-fails") {
            let state = self.cwd.parent().unwrap().join("state");
            fs::rename(
                state.join("events.jsonl"),
                state.join("preserved-events.jsonl"),
            )
            .unwrap();
            fs::create_dir(state.join("events.jsonl")).unwrap();
        }
        if self.label == "outcome-fails" {
            fs::create_dir(evidence.handle()["outcome"].as_str().unwrap()).unwrap();
        }
        if self.label == "completion-fails" {
            let path = Path::new(evidence.handle()["directory"].as_str().unwrap())
                .join("session-complete.json");
            fs::write(path, b"occupied completion evidence").unwrap();
        }
        response
    }
}

struct Fixture {
    _root: TempDir,
    state: PathBuf,
    cwd: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        fixture_binary();
        let root = temporary();
        let state = root.path().join("state");
        let cwd = root.path().join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        let cwd = fs::canonicalize(cwd).unwrap();
        // Cache admission belongs to this fixture, not the host checkout's
        // target directory, whose concurrent test fixtures may disappear.
        assert!(
            Command::new("git")
                .args(["init", "--quiet"])
                .current_dir(&cwd)
                .status()
                .unwrap()
                .success()
        );
        let store = ProfileStore::new(&state);
        store.initialize().unwrap();
        for session in [SESSION, OTHER] {
            store
                .append_delegation(DelegationInput {
                    session_id: session.into(),
                    cwd: cwd.display().to_string(),
                    source_cwd: Some(cwd.display().to_string()),
                    filesystem_access: "none".into(),
                    actual_models: vec![models::latest(models::OPUS).into()],
                    ..Default::default()
                })
                .unwrap();
        }
        Self {
            _root: root,
            state,
            cwd,
        }
    }

    fn path(&self, kind: &str, session: &str) -> PathBuf {
        self.cwd.join(format!("{kind}-{session}"))
    }
    fn mode(&self, session: &str, mode: &str) {
        fs::write(self.path("mode", session), mode).unwrap();
    }
    fn release(&self, session: &str) {
        fs::write(self.path("release", session), b"go").unwrap();
    }
    fn cleanup(&self, session: &str) {
        fs::write(self.path("cleanup", session), b"go").unwrap();
        wait_for(&self.path("child-ended", session));
    }
    fn service(&self, label: &str) -> ExecutionService {
        service(&self.state, &self.cwd, label)
    }
    fn arguments(&self, session: &str) -> Map<String, Value> {
        json!({"task": "bounded session fixture", "model": models::OPUS,
            "session_id": session, "cwd": self.cwd, "filesystem_access": "none"})
        .as_object()
        .unwrap()
        .clone()
    }
    fn calls(&self, session: &str) -> usize {
        fs::read_to_string(self.path("transport", session))
            .unwrap_or_default()
            .lines()
            .count()
    }
    fn spawn(&self, session: &str, label: &str, job: Option<&str>) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "process_executor", "--nocapture"])
            .env("SCALENS_TEST_SESSION_STATE", &self.state)
            .env("SCALENS_TEST_SESSION_CWD", &self.cwd)
            .env("SCALENS_TEST_SESSION_ID", session)
            .env("SCALENS_TEST_SESSION_LABEL", label)
            .env("SCALENS_TEST_SESSION_JOB", job.unwrap_or(""))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }
    fn start(&self, key: &str) -> String {
        jobs::start(&self.state, key, Value::Object(self.arguments(SESSION))).unwrap()["job_id"]
            .as_str()
            .unwrap()
            .into()
    }
}

fn service(state: &Path, cwd: &Path, label: &str) -> ExecutionService {
    let store = ProfileStore::new(state);
    store.initialize().unwrap();
    ExecutionService::with_provider(
        store,
        NativeFixture {
            cwd: cwd.to_owned(),
            label: label.into(),
        },
    )
}

fn join(child: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "fixture controller failed: {status}");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "fixture controller did not return"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "invoked only as a controlled separate process by this suite"]
fn process_executor() {
    let Some(state) = std::env::var_os("SCALENS_TEST_SESSION_STATE") else {
        return;
    };
    let state = PathBuf::from(state);
    let cwd = PathBuf::from(std::env::var_os("SCALENS_TEST_SESSION_CWD").unwrap());
    let session = std::env::var("SCALENS_TEST_SESSION_ID").unwrap();
    let label = std::env::var("SCALENS_TEST_SESSION_LABEL").unwrap();
    let job = std::env::var("SCALENS_TEST_SESSION_JOB").unwrap();
    let mut executor = service(&state, &cwd, &label);
    let result = if job.is_empty() {
        let args = json!({"task": "bounded session fixture", "model": models::OPUS,
            "session_id": session, "cwd": cwd, "filesystem_access": "none"});
        match executor.execute(args.as_object().unwrap()) {
            Ok(delivered) => delivered,
            Err(error) => json!({"error": error.as_json()}),
        }
    } else {
        jobs::run_with_executor(&state, &job, |args| {
            executor.execute_with_invocation(args, Uuid::parse_str(&job).unwrap())
        })
        .unwrap();
        jobs::get(&state, &job).unwrap()
    };
    fs::write(
        cwd.join(format!("result-{label}")),
        serde_json::to_vec(&result).unwrap(),
    )
    .unwrap();
}

#[test]
fn two_processes_refuse_the_second_owner_before_history_and_transport() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "hold");
    let mut owner = fixture.spawn(SESSION, "owner", None);
    wait_for(&fixture.path("transport", SESSION));
    // The same identity through another state path must own the same inode.
    let alias = fixture._root.path().join("state-alias");
    symlink(&fixture.state, &alias).unwrap();
    let mut second = service(&alias, &fixture.cwd, "second");
    let args = fixture.arguments(SESSION);
    let journal = fixture.state.join("events.jsonl");
    let prior = fs::read(&journal).unwrap();
    fs::write(&journal, b"unreadable history").unwrap();
    let refused = second.execute(&args).unwrap_err();
    assert_eq!(refused.code, "session_execution_in_progress");
    let mut uppercase = args.clone();
    uppercase.insert("session_id".into(), json!(SESSION.to_uppercase()));
    assert_eq!(
        second.execute(&uppercase).unwrap_err().code,
        "session_execution_in_progress"
    );
    assert!(!fixture.cwd.join("preflight-second").exists());
    assert_eq!(fixture.calls(SESSION), 1);
    fs::write(&journal, prior).unwrap();
    fixture.release(SESSION);
    join(&mut owner);
    assert!(second.execute(&args).unwrap()["session_execution_error"].is_null());
    assert_eq!(fixture.calls(SESSION), 2);
}

#[test]
fn different_request_keys_and_wait_timeout_do_not_bypass_live_session_ownership() {
    let fixture = Fixture::new();
    let first = fixture.start("first-request-key");
    let second = fixture.start("second-request-key");
    assert_ne!(first, second);
    fixture.mode(SESSION, "hold");
    let mut owner = fixture.spawn(SESSION, "first-job", Some(&first));
    wait_for(&fixture.path("transport", SESSION));
    let (running, timed_out, waited) = jobs::wait(
        &fixture.state,
        &first,
        Duration::from_secs(1),
        Duration::from_secs(1),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(running["status"], "running");
    assert!(timed_out);
    assert_eq!(waited, Duration::from_secs(1));
    let mut contender = fixture.spawn(SESSION, "second-job", Some(&second));
    join(&mut contender);
    let refused = jobs::get(&fixture.state, &second).unwrap();
    assert_eq!(refused["status"], "failed");
    assert_eq!(refused["error"]["code"], "session_execution_in_progress");
    assert!(!fixture.cwd.join("preflight-second-job").exists());
    assert_eq!(fixture.calls(SESSION), 1);
    fixture.release(SESSION);
    join(&mut owner);
    assert_eq!(
        jobs::get(&fixture.state, &first).unwrap()["status"],
        "completed"
    );
}

#[test]
fn synchronous_and_durable_calls_share_one_owner_in_both_directions() {
    for durable_owner in [false, true] {
        let fixture = Fixture::new();
        let job = fixture.start("sync-durable");
        fixture.mode(SESSION, "hold");
        let mut owner = fixture.spawn(SESSION, "owner", durable_owner.then_some(job.as_str()));
        wait_for(&fixture.path("transport", SESSION));
        if durable_owner {
            assert_eq!(
                fixture
                    .service("sync")
                    .execute(&fixture.arguments(SESSION))
                    .unwrap_err()
                    .code,
                "session_execution_in_progress"
            );
        } else {
            let mut contender = fixture.spawn(SESSION, "durable", Some(&job));
            join(&mut contender);
            assert_eq!(
                jobs::get(&fixture.state, &job).unwrap()["error"]["code"],
                "session_execution_in_progress"
            );
        }
        assert_eq!(fixture.calls(SESSION), 1);
        fixture.release(SESSION);
        join(&mut owner);
    }
}

#[test]
fn independent_sessions_remain_parallel_and_collector_exclusion_survives() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "hold");
    let mut owner = fixture.spawn(SESSION, "owner", None);
    wait_for(&fixture.path("transport", SESSION));
    assert!(
        fixture
            .service("independent")
            .execute(&fixture.arguments(OTHER))
            .is_ok()
    );
    assert_eq!(fixture.calls(SESSION), 1);
    assert_eq!(fixture.calls(OTHER), 1);
    // The controller's shared collector lease is still held by the session.
    use fs2::FileExt;
    let controller = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(fixture.state.join("execution.lease"))
        .unwrap();
    assert_eq!(
        controller.try_lock_exclusive().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    // A separate worktree lease remains independent of the session key.
    let worktree = fixture.cwd.join("worktree");
    fs::create_dir(&worktree).unwrap();
    let lease = session_command_center_preview::storage::worktree_execution_lease(
        &fixture.state,
        &worktree,
    )
    .unwrap();
    assert_eq!(
        worktree_collector_lease(&fixture.state, &worktree)
            .unwrap_err()
            .code,
        "execution_in_progress"
    );
    drop(lease);
    worktree_collector_lease(&fixture.state, &worktree).unwrap();
    fixture.release(SESSION);
    join(&mut owner);
}

#[test]
fn ordinary_provider_error_with_reap_and_complete_drain_releases_session() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "error");
    let failed = fixture
        .service("error")
        .execute(&fixture.arguments(SESSION))
        .unwrap_err();
    assert_eq!(failed.code, "claude_request_failed");
    assert!(
        failed
            .details
            .as_ref()
            .unwrap()
            .get("session_execution_error")
            .is_none()
    );
    fixture.mode(SESSION, "success");
    assert!(
        fixture
            .service("next")
            .execute(&fixture.arguments(SESSION))
            .is_ok()
    );
    assert_eq!(fixture.calls(SESSION), 2);
}

#[test]
fn result_does_not_release_ownership_before_delayed_child_cleanup() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "drain");
    let mut owner = fixture.spawn(SESSION, "owner", None);
    wait_for(&fixture.path("parent-ended", SESSION));
    assert!(!fixture.cwd.join("result-owner").exists());
    assert_eq!(
        fixture
            .service("too-early")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_in_progress"
    );
    assert_eq!(fixture.calls(SESSION), 1);
    fixture.cleanup(SESSION);
    join(&mut owner);
    fixture.mode(SESSION, "success");
    assert!(
        fixture
            .service("after-cleanup")
            .execute(&fixture.arguments(SESSION))
            .is_ok()
    );
    assert_eq!(fixture.calls(SESSION), 2);
}

#[test]
fn incomplete_drain_keeps_resume_blocked_after_process_return() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "stuck");
    let error = fixture
        .service("stuck")
        .execute(&fixture.arguments(SESSION))
        .unwrap_err();
    assert_eq!(error.code, "claude_output_incomplete");
    let outcome: Value = serde_json::from_slice(
        &fs::read(
            error.details.as_ref().unwrap()["invocation_evidence"]["outcome"]
                .as_str()
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(outcome["process"]["launch"], "launched");
    assert_eq!(outcome["process"]["exit_code"], 0);
    assert_eq!(
        fixture
            .service("unsafe-resume")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_unresolved"
    );
    assert_eq!(fixture.calls(SESSION), 1);
    fixture.cleanup(SESSION);
}

#[test]
fn secondary_cleanup_failure_preserves_first_refusal_and_blocks_resume() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "secondary-stuck");
    let error = fixture
        .service("secondary")
        .execute(&fixture.arguments(SESSION))
        .unwrap_err();
    let outcome: Value = serde_json::from_slice(
        &fs::read(
            error.details.as_ref().unwrap()["invocation_evidence"]["outcome"]
                .as_str()
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(outcome["first_failure"]["code"], error.code);
    assert_ne!(error.code, "claude_output_incomplete");
    assert!(
        outcome["secondary_failures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|failure| {
                failure
                    .as_str()
                    .unwrap()
                    .starts_with("claude_output_incomplete:")
            })
    );
    let contender = fixture
        .service("unsafe-resume")
        .execute(&fixture.arguments(SESSION));
    fixture.cleanup(SESSION);
    assert_eq!(contender.unwrap_err().code, "session_execution_unresolved");
    assert_eq!(fixture.calls(SESSION), 1);
}

#[test]
fn owner_death_with_surviving_transport_refuses_resume_without_second_launch() {
    let fixture = Fixture::new();
    let job = fixture.start("lost-owner");
    fixture.mode(SESSION, "hold");
    let mut owner = fixture.spawn(SESSION, "owner", Some(&job));
    wait_for(&fixture.path("transport", SESSION));
    let pid: i32 = fs::read_to_string(fixture.path("transport", SESSION))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let surviving_group = SurvivingGroup(pid);
    owner.kill().unwrap();
    let killed = owner.wait().unwrap();
    assert!(!killed.success());
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        0,
        "transport must survive controller loss"
    );
    let recovered = jobs::get(&fixture.state, &job).unwrap();
    assert_eq!(recovered["status"], "interrupted");
    assert_eq!(recovered["invocation_evidence"]["capture_state"], "unknown");
    assert_eq!(
        fixture
            .service("unsafe-resume")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_unresolved"
    );
    assert!(!fixture.cwd.join("preflight-unsafe-resume").exists());
    assert_eq!(fixture.calls(SESSION), 1);
    // Fixture-owned child cleanup is explicit after proving the refusal.
    drop(surviving_group);
}

#[test]
fn invalid_identity_and_uninspectable_lease_fail_closed_without_transport() {
    let fixture = Fixture::new();
    let mut args = fixture.arguments(SESSION);
    args.insert("session_id".into(), json!("../../../../not-a-session"));
    assert_eq!(
        fixture.service("bad-id").execute(&args).unwrap_err().code,
        "invalid_params"
    );
    let leases = fixture.state.join("leases");
    fs::write(&leases, b"not a directory").unwrap();
    assert_eq!(
        fixture
            .service("bad-lock")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_lock_unavailable"
    );
    assert_eq!(fixture.calls(SESSION), 0);
    assert!(!fixture.cwd.join("preflight-bad-lock").exists());
}

#[test]
fn failed_required_publication_keeps_session_unresolved_without_replacing_provider_error() {
    for (mode, label, code) in [
        ("success", "delivery-profile-fails", "internal_error"),
        ("error", "error-profile-fails", "claude_request_failed"),
        (
            "success",
            "outcome-fails",
            "invocation_evidence_write_failed",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.mode(SESSION, mode);
        let error = fixture
            .service(label)
            .execute(&fixture.arguments(SESSION))
            .unwrap_err();
        assert_eq!(error.code, code);
        assert_eq!(
            error.details.as_ref().unwrap()["session_execution_error"]["code"],
            "session_execution_unresolved"
        );
        assert_eq!(
            fixture
                .service("unsafe-resume")
                .execute(&fixture.arguments(SESSION))
                .unwrap_err()
                .code,
            "session_execution_unresolved"
        );
        assert_eq!(fixture.calls(SESSION), 1);
        assert!(!fixture.cwd.join("preflight-unsafe-resume").exists());
    }
}

#[test]
fn separate_services_in_one_process_share_session_ownership() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "hold");
    let state = fixture.state.clone();
    let cwd = fixture.cwd.clone();
    let args = fixture.arguments(SESSION);
    let owner = std::thread::spawn(move || service(&state, &cwd, "thread-owner").execute(&args));
    wait_for(&fixture.path("transport", SESSION));
    let contender = fixture
        .service("thread-second")
        .execute(&fixture.arguments(SESSION));
    fixture.release(SESSION);
    let delivered = owner.join().unwrap().unwrap();
    assert_eq!(contender.unwrap_err().code, "session_execution_in_progress");
    assert!(delivered["session_execution_error"].is_null());
    assert_eq!(fixture.calls(SESSION), 1);
}

fn remove_new_completion(delivered: &Value) {
    fs::remove_file(
        Path::new(
            delivered["invocation_evidence"]["directory"]
                .as_str()
                .unwrap(),
        )
        .join("session-complete.json"),
    )
    .unwrap();
}

fn legacy_job(fixture: &Fixture, id: Uuid, status: &str, result: Value) {
    let root = fixture.state.join("jobs");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join(format!("{id}.json")),
        serde_json::to_vec(&json!({
            "schema": 1, "job_id": id, "status": status,
            "created_at": "2026-09-22T10:00:00Z",
            "arguments": fixture.arguments(SESSION), "result": result,
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn legacy_synchronous_unknown_outcome_blocks_a_second_transport_with_surviving_child() {
    let fixture = Fixture::new();
    fixture.mode(SESSION, "hold");
    let id = Uuid::new_v4();
    TaskEvidence::create(
        &fixture.state,
        id,
        json!({"session_id": SESSION}).as_object().unwrap().clone(),
    )
    .unwrap();
    // A pre-lease synchronous owner already launched this local transport and
    // died before publishing outcome. No P1 marker exists in this legacy state.
    let mut transport = Command::new(fixture_binary())
        .args(["--session-id", SESSION])
        .current_dir(&fixture.cwd)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let cleanup = SurvivingGroup(transport.id() as i32);
    wait_for(&fixture.path("transport", SESSION));
    assert!(transport.try_wait().unwrap().is_none());
    let refused = fixture
        .service("legacy-unsafe-resume")
        .execute(&fixture.arguments(SESSION));
    fixture.release(SESSION);
    join(&mut transport);
    drop(cleanup);
    assert_eq!(refused.unwrap_err().code, "session_execution_unresolved");
    assert!(!fixture.cwd.join("preflight-legacy-unsafe-resume").exists());
    assert_eq!(fixture.calls(SESSION), 1);
}

#[test]
fn legacy_unfinished_jobs_without_cleanup_proof_block_only_their_session() {
    for status in ["running", "interrupted"] {
        let fixture = Fixture::new();
        legacy_job(&fixture, Uuid::new_v4(), status, Value::Null);
        let refused = fixture
            .service("legacy-job")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err();
        assert_eq!(refused.code, "session_execution_unresolved");
        assert_eq!(fixture.calls(SESSION), 0);
        assert!(
            fixture
                .service("other-session")
                .execute(&fixture.arguments(OTHER))
                .is_ok()
        );
        assert_eq!(fixture.calls(OTHER), 1);
    }
}

#[test]
fn legacy_fresh_durable_job_before_self_check_blocks_until_controller_completion() {
    for status in ["running", "interrupted", "completed"] {
        let fixture = Fixture::new();
        let id = Uuid::new_v4();
        let mut fresh_arguments = fixture.arguments(SESSION);
        fresh_arguments.remove("session_id");
        let delivered = fixture
            .service("fresh-prior")
            .execute_with_invocation(&fresh_arguments, id)
            .unwrap();
        let session = delivered["session_id"].as_str().unwrap();
        remove_new_completion(&delivered);
        // Model the old controller after clean task outcome and delegation
        // publication, before it creates the self-check directory. The fresh
        // job's submitted arguments never contained its assigned session.
        legacy_job(&fixture, id, status, delivered.clone());
        let path = fixture.state.join("jobs").join(format!("{id}.json"));
        let mut job: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        job["arguments"] = Value::Object(fresh_arguments);
        fs::write(&path, serde_json::to_vec(&job).unwrap()).unwrap();
        let before = fs::read(&path).unwrap();
        assert!(job["arguments"].get("session_id").is_none());
        let intent: Value = serde_json::from_slice(
            &fs::read(delivered["invocation_evidence"]["intent"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(intent["session_id"], session);
        assert_eq!(intent["job_id"], id.to_string());
        assert!(
            !fixture
                .state
                .join("self-check")
                .join(id.to_string())
                .exists()
        );
        let next = fixture
            .service("fresh-legacy-next")
            .execute(&fixture.arguments(session));
        if status == "completed" {
            assert!(
                next.is_ok(),
                "clean completed fresh job must remain resumable"
            );
            assert_eq!(fixture.calls(session), 2);
        } else {
            assert!(
                next.is_err(),
                "unfinished fresh job admitted another transport"
            );
            assert_eq!(next.unwrap_err().code, "session_execution_unresolved");
            assert!(!fixture.cwd.join("preflight-fresh-legacy-next").exists());
            assert_eq!(fixture.calls(session), 1);
            assert!(
                fixture
                    .service("other-session")
                    .execute(&fixture.arguments(OTHER))
                    .is_ok()
            );
        }
        assert_eq!(fs::read(path).unwrap(), before);
    }
}

#[test]
fn refused_legacy_contender_does_not_block_resume_after_clean_completion() {
    let fixture = Fixture::new();
    let id = Uuid::new_v4();
    let delivered = fixture
        .service("prior")
        .execute_with_invocation(&fixture.arguments(SESSION), id)
        .unwrap();
    remove_new_completion(&delivered);
    legacy_job(&fixture, id, "running", Value::Null);
    let refusal = fixture
        .service("refused-contender")
        .execute(&fixture.arguments(SESSION))
        .unwrap_err();
    assert_eq!(refusal.code, "session_execution_unresolved");
    assert!(
        refusal
            .message
            .contains(&format!("unfinished durable job {id}"))
    );
    assert!(refusal.details.is_none());
    assert!(!fixture.cwd.join("preflight-refused-contender").exists());
    assert_eq!(fixture.calls(SESSION), 1);
    // Only the old controller finishes. No lease repair or deletion occurs.
    legacy_job(&fixture, id, "completed", delivered);
    assert!(
        fixture
            .service("after-completion")
            .execute(&fixture.arguments(SESSION))
            .is_ok()
    );
    assert_eq!(fixture.calls(SESSION), 2);
}

#[test]
fn clean_legacy_sync_and_completed_durable_self_check_remain_resumable() {
    for durable in [false, true] {
        let fixture = Fixture::new();
        let id = Uuid::new_v4();
        let mut delivered = if durable {
            fixture
                .service("prior")
                .execute_with_invocation(&fixture.arguments(SESSION), id)
                .unwrap()
        } else {
            fixture
                .service("prior")
                .execute(&fixture.arguments(SESSION))
                .unwrap()
        };
        // The existing native outcome proves the prior transport was reaped
        // and drained. Remove only the fixture's new receipt to model old state.
        remove_new_completion(&delivered);
        if durable {
            delivered["self_check"] = json!({"status": "passed", "cleanup_error": null});
            legacy_job(&fixture, id, "completed", delivered);
            fs::create_dir_all(fixture.state.join("self-check").join(id.to_string())).unwrap();
        }
        assert!(
            fixture
                .service("legacy-next")
                .execute(&fixture.arguments(SESSION))
                .is_ok()
        );
        assert_eq!(fixture.calls(SESSION), 2);
    }
}

fn ordinary_failed_self_check() -> Value {
    json!({
        "schema_version": 1, "contract": "scalens.self-check.v1",
        "status": "failed", "reason": "step_failed", "failed_step": "check",
        "cleanup_error": null,
        "steps": [
            {"id": "fmt", "status": "passed", "failure": null, "exit_code": 0, "truncated": false},
            {"id": "check", "status": "failed", "failure": "exit_status", "exit_code": 101, "truncated": false},
            {"id": "test", "status": "not_run", "failure": null, "exit_code": null, "truncated": false}
        ]
    })
}

#[test]
fn clean_legacy_completed_failed_self_check_remains_correctable() {
    let fixture = Fixture::new();
    let id = Uuid::new_v4();
    let mut delivered = fixture
        .service("prior")
        .execute_with_invocation(&fixture.arguments(SESSION), id)
        .unwrap();
    remove_new_completion(&delivered);
    delivered["self_check"] = ordinary_failed_self_check();
    legacy_job(&fixture, id, "completed", delivered);
    fs::create_dir_all(fixture.state.join("self-check").join(id.to_string())).unwrap();
    assert!(
        fixture
            .service("explicit-correction")
            .execute(&fixture.arguments(SESSION))
            .is_ok()
    );
    assert_eq!(fixture.calls(SESSION), 2);
}

#[test]
fn legacy_failed_self_check_with_uncertain_cleanup_remains_unresolved() {
    for kind in [
        "timeout",
        "output_limit",
        "runner_failed",
        "missing-steps",
        "missing-cleanup",
        "unknown-cleanup",
        "missing-failure",
        "missing-exit",
        "zero-exit",
        "wrong-step",
        "mixed-failure",
        "wrong-schema",
        "wrong-contract",
        "late-passed",
        "early-not-run",
        "missing-truncated",
    ] {
        let fixture = Fixture::new();
        let id = Uuid::new_v4();
        let mut delivered = fixture
            .service("prior")
            .execute_with_invocation(&fixture.arguments(SESSION), id)
            .unwrap();
        remove_new_completion(&delivered);
        let mut report = ordinary_failed_self_check();
        match kind {
            "timeout" | "output_limit" | "runner_failed" => {
                report["steps"][1]["failure"] = json!(kind)
            }
            "missing-steps" => {
                report.as_object_mut().unwrap().remove("steps");
            }
            "missing-cleanup" => {
                report.as_object_mut().unwrap().remove("cleanup_error");
            }
            "unknown-cleanup" => report["cleanup_error"] = json!("cleanup unknown"),
            "missing-failure" => {
                report["steps"][1]
                    .as_object_mut()
                    .unwrap()
                    .remove("failure");
            }
            "missing-exit" => {
                report["steps"][1]
                    .as_object_mut()
                    .unwrap()
                    .remove("exit_code");
            }
            "zero-exit" => report["steps"][1]["exit_code"] = json!(0),
            "wrong-step" => report["failed_step"] = json!("other"),
            "mixed-failure" => report["steps"][0]["failure"] = json!("runner_failed"),
            "wrong-schema" => report["schema_version"] = json!(0),
            "wrong-contract" => report["contract"] = json!("unknown"),
            "late-passed" => {
                report["steps"][2]["status"] = json!("passed");
                report["steps"][2]["exit_code"] = json!(0);
            }
            "early-not-run" => {
                report["steps"][0]["status"] = json!("not_run");
                report["steps"][0]["exit_code"] = Value::Null;
            }
            "missing-truncated" => {
                report["steps"][1]
                    .as_object_mut()
                    .unwrap()
                    .remove("truncated");
            }
            _ => unreachable!(),
        }
        delivered["self_check"] = report;
        legacy_job(&fixture, id, "completed", delivered);
        fs::create_dir_all(fixture.state.join("self-check").join(id.to_string())).unwrap();
        assert_eq!(
            fixture
                .service("unsafe-recipe-resume")
                .execute(&fixture.arguments(SESSION))
                .unwrap_err()
                .code,
            "session_execution_unresolved",
            "{kind}"
        );
        assert!(
            !fixture.cwd.join("preflight-unsafe-recipe-resume").exists(),
            "{kind}"
        );
        assert_eq!(fixture.calls(SESSION), 1, "{kind}");
    }
}

#[test]
fn legacy_sync_self_check_without_controller_completion_remains_unresolved() {
    let fixture = Fixture::new();
    let delivered = fixture
        .service("prior")
        .execute(&fixture.arguments(SESSION))
        .unwrap();
    remove_new_completion(&delivered);
    let id = delivered["invocation_evidence"]["invocation_id"]
        .as_str()
        .unwrap();
    fs::create_dir_all(fixture.state.join("self-check").join(id)).unwrap();
    assert_eq!(
        fixture
            .service("legacy-unsafe-selfcheck")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_unresolved"
    );
    assert_eq!(fixture.calls(SESSION), 1);
}

#[test]
fn malformed_legacy_ownership_and_completion_fail_closed_without_payload_leak() {
    for kind in [
        "unknown-owner",
        "wrong-completion",
        "malformed-outcome",
        "unknown-job",
        "wrong-job",
    ] {
        let fixture = Fixture::new();
        if kind == "unknown-owner" {
            TaskEvidence::create(
                &fixture.state,
                Uuid::new_v4(),
                json!({
                    "session_id": "private payload must never be echoed",
                })
                .as_object()
                .unwrap()
                .clone(),
            )
            .unwrap();
        } else {
            let delivered = fixture
                .service("prior")
                .execute(&fixture.arguments(SESSION))
                .unwrap();
            let evidence = &delivered["invocation_evidence"];
            if matches!(kind, "unknown-job" | "wrong-job") {
                let path = evidence["intent"].as_str().unwrap();
                let mut intent: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
                intent["job_id"] = if kind == "unknown-job" {
                    json!("private payload must never be echoed")
                } else {
                    let other_job = Uuid::new_v4();
                    legacy_job(&fixture, other_job, "completed", delivered.clone());
                    json!(other_job)
                };
                fs::write(path, serde_json::to_vec(&intent).unwrap()).unwrap();
            } else {
                let path = if kind == "wrong-completion" {
                    Path::new(evidence["directory"].as_str().unwrap()).join("session-complete.json")
                } else {
                    PathBuf::from(evidence["outcome"].as_str().unwrap())
                };
                fs::write(
                    path,
                    b"{\"private\":\"private payload must never be echoed\"}",
                )
                .unwrap();
            }
        }
        let error = fixture
            .service("unsafe")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err();
        assert_eq!(error.code, "session_execution_unresolved");
        assert!(!error.as_json().to_string().contains("private payload"));
        assert!(!fixture.cwd.join("preflight-unsafe").exists());
    }
}

#[test]
fn completion_publication_is_no_clobber_and_keeps_delivery_and_cost_observable() {
    let fixture = Fixture::new();
    let delivered = fixture
        .service("completion-fails")
        .execute(&fixture.arguments(SESSION))
        .unwrap();
    assert_eq!(delivered["result"], "controlled delivery");
    assert_eq!(
        delivered["session_execution_error"]["code"],
        "session_execution_unresolved"
    );
    let path = Path::new(
        delivered["invocation_evidence"]["directory"]
            .as_str()
            .unwrap(),
    )
    .join("session-complete.json");
    assert_eq!(fs::read(path).unwrap(), b"occupied completion evidence");
    assert!(
        !ProfileStore::new(&fixture.state)
            .read_events()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fixture
            .service("unsafe")
            .execute(&fixture.arguments(SESSION))
            .unwrap_err()
            .code,
        "session_execution_unresolved"
    );
    assert_eq!(fixture.calls(SESSION), 1);
}

#[test]
fn recovery_validates_evidence_before_writing_owner_loss() {
    let fixture = Fixture::new();
    let id = Uuid::new_v4();
    let evidence = TaskEvidence::create(
        &fixture.state,
        id,
        json!({"session_id": SESSION}).as_object().unwrap().clone(),
    )
    .unwrap();
    legacy_job(&fixture, id, "running", Value::Null);
    let record = fixture.state.join("jobs").join(format!("{id}.json"));
    let before = fs::read(&record).unwrap();
    fs::write(
        evidence.handle()["intent"].as_str().unwrap(),
        b"{\"schema_version\":0}",
    )
    .unwrap();
    assert!(jobs::get(&fixture.state, &id.to_string()).is_err());
    assert_eq!(fs::read(record).unwrap(), before);
}

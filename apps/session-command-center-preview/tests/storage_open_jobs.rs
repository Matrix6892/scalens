//! Worktree-scoped collection while unrelated durable work remains open.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::profile::{ProfileStore, WorktreeCreatedInput};
use session_command_center_preview::storage::{
    CacheBudget, CacheClass, enforce, execution_lease, plan, worktree_collector_lease,
    worktree_execution_lease,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const TERMINAL: &str = "11111111-1111-4111-8111-111111111111";
const OPEN: &str = "22222222-2222-4222-8222-222222222222";
const MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";

struct Fixture {
    state: TempDir,
    source: TempDir,
    finished: PathBuf,
    other: PathBuf,
    cache: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        // The storage scanner requires canonical bridge paths. Like the
        // existing budget fixtures, place both trees under this crate target.
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&fixture_root).unwrap();
        let state = tempfile::tempdir_in(&fixture_root).unwrap();
        let source = tempfile::tempdir_in(&fixture_root).unwrap();
        fs::create_dir(source.path().join(".git")).unwrap();
        let finished = worktree(state.path(), "finished");
        let other = worktree(state.path(), "other");
        let cache = finished.join("target");
        fs::create_dir(&cache).unwrap();
        fs::write(cache.join("CACHEDIR.TAG"), MARKER).unwrap();
        fs::write(cache.join("artifact"), vec![0; 4096]).unwrap();
        job(
            state.path(),
            TERMINAL,
            "completed",
            json!({"result":{"worktree":{"path":finished,"source_cwd":source.path()}}}),
        );
        Self {
            state,
            source,
            finished,
            other,
            cache,
        }
    }

    fn plan(&self) -> session_command_center_preview::storage::CachePlan {
        plan(self.state.path(), Some(self.source.path()), tiny()).unwrap()
    }

    fn enforce(&self) -> session_command_center_preview::storage::CachePlan {
        enforce(self.state.path(), Some(self.source.path()), tiny()).unwrap()
    }

    fn class(&self) -> CacheClass {
        self.plan()
            .entries
            .iter()
            .find(|entry| entry.path == self.cache)
            .unwrap()
            .class
    }

    fn open_on(&self, path: &Path) {
        job(
            self.state.path(),
            OPEN,
            "running",
            json!({
                "result":{"worktree":{"path":path}},
                "arguments":{"cwd":self.source.path()},
            }),
        );
    }
}

fn worktree(state: &Path, name: &str) -> PathBuf {
    let path = state.join("worktrees").join(name);
    fs::create_dir_all(&path).unwrap();
    path
}

fn job(state: &Path, id: &str, status: &str, extra: Value) {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).unwrap();
    let mut record =
        json!({"schema":1,"job_id":id,"status":status,"created_at":"2026-09-09T10:00:00Z"});
    record
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    fs::write(
        directory.join(format!("{id}.json")),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
}

fn created_event(state: &Path, delegation: &str, session: &str, path: &Path, source: &Path) {
    let event = json!({
        "event":"worktree_created",
        "delegationId":delegation,
        "sessionId":session,
        "timestamp":"2026-09-09T10:00:00Z",
        "path":path,
        "cwd":path,
        "sourceRoot":source,
        "sourceCwd":source,
        "baselineCommit":"a".repeat(40),
        "gitCommonDir":source.join(".git"),
    });
    let mut bytes = serde_json::to_vec(&event).unwrap();
    bytes.push(b'\n');
    fs::write(state.join("events.jsonl"), bytes).unwrap();
}

fn tiny() -> CacheBudget {
    CacheBudget {
        cache_bytes: 1,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 0,
    }
}

#[test]
fn t1_finished_cache_is_collected_while_a_different_job_is_open() {
    let fixture = Fixture::new();
    created_event(
        fixture.state.path(),
        "other-delegation",
        OPEN,
        &fixture.other,
        fixture.source.path(),
    );
    job(
        fixture.state.path(),
        OPEN,
        "running",
        json!({"error":{"details":{"delegation_id":"other-delegation"}}}),
    );
    assert_eq!(fixture.class(), CacheClass::Prunable);
    let applied = fixture.enforce();
    assert_eq!(applied.removed.len(), 1);
    assert_eq!(applied.removed[0].path, fixture.cache);
    assert!(!fixture.cache.exists());
}

#[test]
fn t2_unrelated_execution_and_global_holder_allow_collection() {
    let fixture = Fixture::new();
    fixture.open_on(&fixture.other);
    let _global = execution_lease(fixture.state.path()).unwrap();
    let _other = worktree_execution_lease(fixture.state.path(), &fixture.other).unwrap();
    assert_eq!(fixture.class(), CacheClass::Prunable);
    assert_eq!(fixture.enforce().removed[0].path, fixture.cache);
    assert!(!fixture.cache.exists());
}

#[test]
fn t3_held_worktree_lease_prevents_collection() {
    let fixture = Fixture::new();
    let _global = execution_lease(fixture.state.path()).unwrap();
    let _finished = worktree_execution_lease(fixture.state.path(), &fixture.finished).unwrap();
    assert_eq!(fixture.class(), CacheClass::ActiveExecution);
    assert!(fixture.enforce().removed.is_empty());
    assert!(fixture.cache.exists());
}

#[test]
fn t4_continuation_on_finished_worktree_stays_active() {
    let fixture = Fixture::new();
    created_event(
        fixture.state.path(),
        "finished-delegation",
        OPEN,
        &fixture.finished,
        fixture.source.path(),
    );
    job(
        fixture.state.path(),
        OPEN,
        "running",
        json!({"arguments":{"session_id":OPEN,"cwd":fixture.source.path()}}),
    );
    assert_eq!(fixture.class(), CacheClass::ActiveJob);
    assert!(fixture.enforce().removed.is_empty());
    assert!(fixture.cache.exists());
}

#[test]
fn t5_unknown_open_worktree_protects_every_cache_with_reason() {
    let fixture = Fixture::new();
    job(
        fixture.state.path(),
        OPEN,
        "queued",
        json!({"arguments":{"session_id":"unknown-session"}}),
    );
    let entry = fixture
        .plan()
        .entries
        .into_iter()
        .find(|entry| entry.path == fixture.cache)
        .unwrap();
    assert_eq!(entry.class, CacheClass::ActiveJob);
    assert!(entry.reason.contains("cannot be resolved"));
    assert!(fixture.enforce().removed.is_empty());
    assert!(fixture.cache.exists());
}

#[test]
fn t6_execution_refuses_a_collector_held_worktree_lease() {
    let fixture = Fixture::new();
    let _collector = worktree_collector_lease(fixture.state.path(), &fixture.finished).unwrap();
    let error = worktree_execution_lease(fixture.state.path(), &fixture.finished).unwrap_err();
    assert_eq!(error.code, "execution_lease_unavailable", "{error:?}");
}

struct NoCall;

impl ExecutionProvider for NoCall {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        let window = UsageWindow {
            utilization: 1.0,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "controlled".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: session_command_center_preview::opus::claude::selected_model(None)?,
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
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
                maximum_relevant_utilization: 1.0,
            },
        })
    }

    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        panic!("the collector-held worktree must be refused before provider work")
    }
}

#[test]
fn t6_continued_execution_checks_the_existing_worktree_lease() {
    let fixture = Fixture::new();
    let store = ProfileStore::new(fixture.state.path());
    store.initialize().unwrap();
    store
        .append_worktree_created(WorktreeCreatedInput {
            delegation_id: TERMINAL.into(),
            session_id: OPEN.into(),
            path: fixture.finished.to_string_lossy().into_owned(),
            cwd: fixture.finished.to_string_lossy().into_owned(),
            source_root: fixture.source.path().to_string_lossy().into_owned(),
            source_cwd: fixture.source.path().to_string_lossy().into_owned(),
            baseline_commit: "a".repeat(40),
            git_common_dir: fixture
                .source
                .path()
                .join(".git")
                .to_string_lossy()
                .into_owned(),
            filesystem_access: Some("isolated-worktree".into()),
            workflow: Some("none".into()),
            ..Default::default()
        })
        .unwrap();
    let _collector = worktree_collector_lease(fixture.state.path(), &fixture.finished).unwrap();
    let arguments = json!({"task":"continue", "session_id":OPEN});
    let error = ExecutionService::with_provider(store, NoCall)
        .execute(arguments.as_object().unwrap())
        .unwrap_err();
    assert_eq!(error.code, "execution_lease_unavailable", "{error:?}");
}

#[test]
fn t7_plan_creates_no_worktree_lease() {
    let fixture = Fixture::new();
    assert_eq!(fixture.class(), CacheClass::Prunable);
    assert!(!fixture.state.path().join("leases").exists());
    assert!(!fixture.state.path().join("execution.lease").exists());
}

#[test]
fn unreadable_worktree_lease_protects_every_cache() {
    let fixture = Fixture::new();
    let leases = fixture.state.path().join("leases");
    fs::create_dir(&leases).unwrap();
    let digest = hex::encode(Sha256::digest(
        fixture.finished.as_os_str().as_encoded_bytes(),
    ));
    std::os::unix::fs::symlink(
        fixture.state.path().join("elsewhere"),
        leases.join(format!("{digest}.lease")),
    )
    .unwrap();
    let entry = fixture
        .plan()
        .entries
        .into_iter()
        .find(|entry| entry.path == fixture.cache)
        .unwrap();
    assert_eq!(entry.class, CacheClass::ActiveExecution);
    assert!(entry.reason.contains("cannot be inspected"));
    assert!(fixture.enforce().removed.is_empty());
    assert!(fixture.cache.exists());
}

/// The observed defect: a fresh job runs in its own new worktree while a
/// finished job's cache waits for collection.
#[test]
fn t8_a_running_fresh_job_does_not_protect_a_finished_cache() {
    let fixture = Fixture::new();
    job(
        fixture.state.path(),
        OPEN,
        "running",
        json!({"arguments":{"task":"new work","cwd":fixture.source.path()}}),
    );
    let _global = execution_lease(fixture.state.path()).unwrap();
    let _fresh = worktree_execution_lease(fixture.state.path(), &fixture.other).unwrap();
    assert_eq!(fixture.class(), CacheClass::Prunable);
    assert_eq!(fixture.enforce().removed[0].path, fixture.cache);
    assert!(!fixture.cache.exists());
}

/// A continuation protects only its own worktree: another finished worktree's
/// cache stays collectable.
#[test]
fn t9_a_continuation_protects_only_its_own_worktree() {
    let fixture = Fixture::new();
    let other_cache = fixture.other.join("target");
    fs::create_dir(&other_cache).unwrap();
    fs::write(other_cache.join("CACHEDIR.TAG"), MARKER).unwrap();
    fs::write(other_cache.join("artifact"), vec![0; 4096]).unwrap();
    job(
        fixture.state.path(),
        "33333333-3333-4333-8333-333333333333",
        "completed",
        json!({"result":{"worktree":{"path":fixture.other,"source_cwd":fixture.source.path()}}}),
    );
    created_event(
        fixture.state.path(),
        "finished-delegation",
        OPEN,
        &fixture.finished,
        fixture.source.path(),
    );
    job(
        fixture.state.path(),
        OPEN,
        "running",
        json!({"arguments":{"session_id":OPEN,"cwd":fixture.source.path()}}),
    );
    let plan = fixture.plan();
    let class_of = |path: &Path| {
        plan.entries
            .iter()
            .find(|entry| entry.path == path)
            .unwrap()
            .class
    };
    assert_eq!(class_of(&fixture.cache), CacheClass::ActiveJob);
    assert_eq!(class_of(&other_cache), CacheClass::Prunable);
}

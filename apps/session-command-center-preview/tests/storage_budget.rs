//! The bounded admission and pruning budget for Scalens Cargo build caches.
//!
//! Every fixture here is a real directory tree under this crate's own `target`
//! directory, and every assertion goes through the public storage API or
//! through the durable job seam. No host cache is touched and no provider is
//! called: a blocked admission is proven by the absence of a job file, not by
//! observing a worker.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::storage::{
    Admission, CacheBudget, CacheClass, CachePlan, DEFAULT_CACHE_BUDGET_BYTES,
    DEFAULT_DISK_RESERVE_BYTES, DEFAULT_JOB_HEADROOM_BYTES, enforce, execution_lease, plan,
};
use tempfile::TempDir;

/// Exactly Cargo's marker. A fixture never invents a different one.
const MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# cargo cache tag\n";

const COMPLETED_JOB: &str = "11111111-1111-4111-8111-111111111111";
const SECOND_JOB: &str = "22222222-2222-4222-8222-222222222222";
const FAILED_JOB: &str = "33333333-3333-4333-8333-333333333333";
const QUEUED_JOB: &str = "44444444-4444-4444-8444-444444444444";
const FOREIGN_JOB: &str = "55555555-5555-4555-8555-555555555555";

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

/// A checkout the budget can resolve: a real `.git` and real source.
fn checkout(root: &Path) -> PathBuf {
    fs::create_dir_all(root.join(".git")).expect("git directory");
    fs::write(root.join(".git").join("HEAD"), b"ref: refs/heads/main\n").expect("git head");
    fs::create_dir_all(root.join("src")).expect("source directory");
    fs::write(root.join("src").join("keep.rs"), b"// source\n").expect("source file");
    root.to_path_buf()
}

/// A Cargo cache with the exact marker, a payload of the requested size and a
/// controlled modification time, so prune order is a property of the fixture.
fn cache(root: &Path, payload: usize, age_seconds: u64) -> PathBuf {
    let target = root.join("target");
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(target.join("CACHEDIR.TAG"), MARKER).expect("marker");
    fs::write(
        target.join("debug").join("artifact.bin"),
        vec![7u8; payload],
    )
    .expect("payload");
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 - age_seconds);
    for file in [
        target.join("CACHEDIR.TAG"),
        target.join("debug").join("artifact.bin"),
    ] {
        File::options()
            .write(true)
            .open(&file)
            .expect("open for stamp")
            .set_modified(stamp)
            .expect("stamp");
    }
    target
}

/// A legacy target that Cargo itself would refuse: no marker is ever written.
fn unmarked_cache(root: &Path, payload: usize) -> PathBuf {
    let target = root.join("target");
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(
        target.join("debug").join("artifact.bin"),
        vec![7u8; payload],
    )
    .expect("payload");
    target
}

fn worktree(state: &Path, name: &str) -> PathBuf {
    let path = state.join("worktrees").join(name);
    fs::create_dir_all(&path).expect("worktree");
    path
}

/// A durable job record written the way the job runner writes one.
fn write_job(state: &Path, id: &str, status: &str, extra: Value) {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let mut job = json!({
        "schema": 1,
        "job_id": id,
        "request_digest": format!("digest-{id}"),
        "status": status,
        "created_at": "2026-09-09T10:00:00Z",
    });
    let map = job.as_object_mut().expect("job object");
    for (key, value) in extra.as_object().expect("extra object") {
        map.insert(key.clone(), value.clone());
    }
    fs::write(
        directory.join(format!("{id}.json")),
        serde_json::to_vec(&job).expect("job bytes"),
    )
    .expect("job file");
}

/// A terminal job that registers its worktree directly on its own record.
fn terminal_job(state: &Path, id: &str, worktree: &Path) {
    write_job(
        state,
        id,
        "completed",
        json!({"result": {"worktree": {"path": worktree.to_string_lossy()}}}),
    );
}

/// A terminal failure that registers only its delegation. The worktree path is
/// resolved through the profile journal, which is the second durable link.
fn terminal_failure(state: &Path, id: &str, delegation: &str) {
    write_job(
        state,
        id,
        "failed",
        json!({"error": {"details": {"delegation_id": delegation}}}),
    );
}

fn journal(state: &Path, delegation: &str, worktree: &Path, source_root: &Path) {
    let event = json!({
        "event": "worktree_created",
        "delegationId": delegation,
        "sessionId": "session-1",
        "timestamp": "2026-09-09T10:00:00Z",
        "path": worktree.to_string_lossy(),
        "cwd": worktree.to_string_lossy(),
        "sourceRoot": source_root.to_string_lossy(),
        "sourceCwd": source_root.to_string_lossy(),
        "baselineCommit": "a".repeat(40),
        "gitCommonDir": source_root.join(".git").to_string_lossy(),
    });
    let path = state.join("events.jsonl");
    let mut line = serde_json::to_string(&event).expect("event");
    line.push('\n');
    let existing = fs::read_to_string(&path).unwrap_or_default();
    fs::write(&path, existing + &line).expect("journal");
}

fn generous() -> CacheBudget {
    CacheBudget {
        cache_bytes: u64::MAX,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 0,
    }
}

fn entry_of<'a>(
    plan: &'a CachePlan,
    path: &Path,
) -> &'a session_command_center_preview::storage::CacheEntry {
    plan.entries
        .iter()
        .find(|entry| entry.path == path)
        .unwrap_or_else(|| panic!("no entry for {}", path.display()))
}

fn measured(plan: &CachePlan, path: &Path) -> u64 {
    entry_of(plan, path)
        .measured_bytes
        .unwrap_or_else(|| panic!("unmeasured {}", path.display()))
}

// --------------------------------------------------------------- S1 gates --

/// Only a registered terminal job's cache is removable, and the surrounding
/// source, Git identity, release binary and worktree itself survive intact.
#[test]
fn only_registered_terminal_worktree_caches_are_removed() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    fs::create_dir_all(root.join("target").join("release")).expect("release directory");
    fs::write(root.join("target").join("release").join("scalens"), b"bin").expect("release binary");
    fs::write(root.join("target").join("CACHEDIR.TAG"), MARKER).expect("root marker");

    let registered = worktree(state.path(), "registered");
    let registered_cache = cache(&registered, 4096, 900);
    fs::write(registered.join("keep.rs"), b"// worktree source\n").expect("worktree source");
    terminal_job(state.path(), COMPLETED_JOB, &registered);
    journal(state.path(), "delegation-registered", &registered, &root);

    let unregistered = worktree(state.path(), "unregistered");
    let unregistered_cache = cache(&unregistered, 4096, 900);
    journal(
        state.path(),
        "delegation-unregistered",
        &unregistered,
        &root,
    );

    let legacy = worktree(state.path(), "legacy");
    let legacy_cache = unmarked_cache(&legacy, 4096);
    terminal_job(state.path(), SECOND_JOB, &legacy);
    journal(state.path(), "delegation-legacy", &legacy, &root);

    // A symlinked worktree root is refused outright rather than followed.
    let hidden = temporary();
    let hidden_cache = cache(hidden.path(), 4096, 900);
    std::os::unix::fs::symlink(hidden.path(), state.path().join("worktrees").join("linked"))
        .expect("symlink");

    let applied = enforce(
        state.path(),
        Some(&root),
        CacheBudget {
            cache_bytes: 1,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    )
    .expect("enforce");

    assert_eq!(
        applied
            .removed
            .iter()
            .map(|removal| removal.path.clone())
            .collect::<Vec<_>>(),
        vec![registered_cache.clone()],
        "only the registered terminal job's cache may be removed"
    );
    assert!(!registered_cache.exists());
    // Everything else that a careless sweep would have taken.
    assert!(registered.exists(), "the worktree itself is retained");
    assert!(registered.join("keep.rs").exists());
    assert!(unregistered_cache.exists());
    assert!(legacy_cache.exists());
    assert!(hidden_cache.exists());
    assert!(root.join("target").join("release").join("scalens").exists());
    assert!(root.join("target").join("CACHEDIR.TAG").exists());
    assert!(root.join(".git").join("HEAD").exists());
    assert!(root.join("src").join("keep.rs").exists());
    assert_eq!(
        entry_of(&applied, &unregistered_cache).class,
        CacheClass::Unregistered
    );
    assert_eq!(
        entry_of(&applied, &legacy_cache).class,
        CacheClass::UnknownMarker
    );
    assert_eq!(
        entry_of(&applied, &root.join("target")).class,
        CacheClass::ProtectedSourceRoot
    );
}

/// A queued job proves nothing about which worktree it will use, so every
/// worktree cache is protected while any durable job is active.
#[test]
fn an_active_job_protects_every_worktree_cache() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    terminal_job(state.path(), COMPLETED_JOB, &retired);
    journal(state.path(), "delegation-retired", &retired, &root);
    write_job(state.path(), QUEUED_JOB, "queued", json!({}));

    let applied = enforce(
        state.path(),
        Some(&root),
        CacheBudget {
            cache_bytes: 1,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    )
    .expect("enforce");

    assert!(applied.removed.is_empty(), "an active job blocks cleanup");
    assert!(retired_cache.exists());
    assert_eq!(
        entry_of(&applied, &retired_cache).class,
        CacheClass::ActiveJob
    );
    assert_eq!(applied.decision, Admission::Block);
}

/// An unknown identity and an unknown size are two different unknowns. Both
/// are preserved and reported, and neither is ever read as zero bytes.
#[test]
fn an_unknown_marker_is_kept_apart_from_an_unknown_size() {
    use std::os::unix::fs::PermissionsExt;

    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());

    let legacy = worktree(state.path(), "legacy");
    let legacy_cache = unmarked_cache(&legacy, 4096);
    terminal_job(state.path(), COMPLETED_JOB, &legacy);
    journal(state.path(), "delegation-legacy", &legacy, &root);

    let sealed = worktree(state.path(), "sealed");
    let sealed_cache = cache(&sealed, 4096, 900);
    terminal_job(state.path(), SECOND_JOB, &sealed);
    journal(state.path(), "delegation-sealed", &sealed, &root);
    fs::set_permissions(
        sealed_cache.join("debug"),
        fs::Permissions::from_mode(0o000),
    )
    .expect("seal");

    let observed = plan(state.path(), Some(&root), generous());

    fs::set_permissions(
        sealed_cache.join("debug"),
        fs::Permissions::from_mode(0o755),
    )
    .expect("unseal");
    let observed = observed.expect("plan");

    let legacy_entry = entry_of(&observed, &legacy_cache);
    assert_eq!(legacy_entry.class, CacheClass::UnknownMarker);
    assert!(
        legacy_entry.measured_bytes.is_some(),
        "an unknown marker still has a known size"
    );
    let sealed_entry = entry_of(&observed, &sealed_cache);
    assert_eq!(sealed_entry.class, CacheClass::UnknownBytes);
    assert_eq!(
        sealed_entry.measured_bytes, None,
        "an unreadable size is unknown, never zero"
    );
    assert!(observed.unknown_cache_paths.contains(&legacy_cache));
    assert!(observed.unknown_cache_paths.contains(&sealed_cache));
    // An unknown size blocks both admission and cleanup.
    assert_eq!(observed.decision, Admission::Block);
    let applied = enforce(state.path(), Some(&root), generous()).expect("enforce");
    assert!(applied.removed.is_empty());
    assert!(legacy_cache.exists());
    assert!(sealed_cache.exists());
}

/// A cache recorded against a different checkout is neither measured against
/// this request's budget nor removed, even under the same state root.
#[test]
fn another_projects_cache_under_the_same_state_root_is_never_removed() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let other = temporary();
    let other_root = checkout(other.path());

    let mine = worktree(state.path(), "mine");
    let mine_cache = cache(&mine, 4096, 900);
    terminal_failure(state.path(), FAILED_JOB, "delegation-mine");
    journal(state.path(), "delegation-mine", &mine, &root);

    let foreign = worktree(state.path(), "foreign");
    let foreign_cache = cache(&foreign, 4096, 900);
    terminal_job(state.path(), FOREIGN_JOB, &foreign);
    journal(state.path(), "delegation-foreign", &foreign, &other_root);

    let survey = plan(state.path(), Some(&root), generous()).expect("plan");
    assert_eq!(
        entry_of(&survey, &foreign_cache).class,
        CacheClass::OtherProject
    );
    assert_eq!(
        survey.measured_cache_bytes,
        measured(&survey, &mine_cache),
        "another project's bytes are not this project's budget"
    );

    let applied = enforce(
        state.path(),
        Some(&root),
        CacheBudget {
            cache_bytes: 1,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    )
    .expect("enforce");
    assert_eq!(
        applied
            .removed
            .iter()
            .map(|removal| removal.path.clone())
            .collect::<Vec<_>>(),
        vec![mine_cache],
        "a delegation recorded through the journal is the owner"
    );
    assert!(foreign_cache.exists());
}

// --------------------------------------------------------------- S2 gates --

/// Pruning is oldest first and stops at the budget: a still-needed newer cache
/// survives a run that only had to free one of them.
#[test]
fn pruning_is_oldest_first_and_stops_once_the_budget_is_met() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());

    let old = worktree(state.path(), "old");
    let old_cache = cache(&old, 8192, 9000);
    terminal_job(state.path(), COMPLETED_JOB, &old);
    journal(state.path(), "delegation-old", &old, &root);

    let recent = worktree(state.path(), "recent");
    let recent_cache = cache(&recent, 8192, 10);
    terminal_job(state.path(), SECOND_JOB, &recent);
    journal(state.path(), "delegation-recent", &recent, &root);

    let survey = plan(state.path(), Some(&root), generous()).expect("plan");
    let total = survey.measured_cache_bytes;
    let old_bytes = measured(&survey, &old_cache);
    // Exactly enough room once the older of the two is gone.
    let budget = CacheBudget {
        cache_bytes: total - old_bytes + 1,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 1,
    };

    let applied = enforce(state.path(), Some(&root), budget).expect("enforce");
    assert_eq!(
        applied
            .removed
            .iter()
            .map(|removal| removal.path.clone())
            .collect::<Vec<_>>(),
        vec![old_cache.clone()],
        "the newer cache is still within budget and must survive"
    );
    assert!(!old_cache.exists());
    assert!(recent_cache.exists());
    assert_eq!(applied.decision, Admission::Admit);
    assert_eq!(applied.unmet_cache_bytes, 0);
    assert!(
        applied.free_disk_bytes_after.is_some(),
        "free space is re-measured after cleanup"
    );
}

/// A budget that is already satisfied removes nothing at all.
#[test]
fn a_satisfied_budget_removes_nothing() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    terminal_job(state.path(), COMPLETED_JOB, &retired);
    journal(state.path(), "delegation-retired", &retired, &root);

    let applied = enforce(state.path(), Some(&root), generous()).expect("enforce");

    assert_eq!(applied.decision, Admission::Admit);
    assert!(applied.removed.is_empty());
    assert!(retired_cache.exists());
    assert_eq!(
        entry_of(&applied, &retired_cache).class,
        CacheClass::Prunable,
        "eligible, but there is nothing to free"
    );
}

/// The free-disk reserve is a separate axis and reports its own remainder.
#[test]
fn an_unreachable_disk_reserve_blocks_and_reports_the_remaining_limit() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());

    let survey = plan(
        state.path(),
        Some(&root),
        CacheBudget {
            cache_bytes: u64::MAX,
            disk_reserve_bytes: u64::MAX - 1,
            job_headroom_bytes: 1,
        },
    )
    .expect("plan");

    let free = survey
        .free_disk_bytes
        .expect("free disk is measurable here");
    assert_eq!(survey.decision, Admission::Block);
    assert_eq!(survey.unmet_cache_bytes, 0, "the cache axis is satisfied");
    assert_eq!(survey.unmet_disk_bytes, u64::MAX - free);
    assert!(
        survey
            .block_reasons
            .iter()
            .any(|reason| reason.contains("free disk")),
        "the disk shortfall is named: {:?}",
        survey.block_reasons
    );
}

/// A project directory that does not exist is an unknown scope, never a zero
/// sized one. A wrong implementation admits because it measured nothing.
#[test]
fn an_absent_project_is_unknown_scope_and_not_an_empty_one() {
    let state = temporary();
    let missing = state.path().join("no-such-checkout");

    let survey = plan(state.path(), Some(&missing), generous()).expect("plan");

    assert_eq!(
        survey.source_scope,
        session_command_center_preview::storage::SourceScope::Unresolved
    );
    assert_eq!(survey.decision, Admission::Block);
    assert_eq!(survey.measured_cache_bytes, 0);
    assert!(
        survey
            .block_reasons
            .iter()
            .any(|reason| reason.contains("scope is unknown")),
        "{:?}",
        survey.block_reasons
    );
}

/// The source checkout's own cache is never removed automatically, and when it
/// alone stands between the request and the budget Root gets a concrete action.
#[test]
fn the_source_checkout_cache_yields_a_root_owned_action_instead_of_a_deletion() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let root_cache = cache(&root, 8192, 900);

    let survey = plan(state.path(), Some(&root), generous()).expect("plan");
    let total = survey.measured_cache_bytes;
    let budget = CacheBudget {
        cache_bytes: total / 2,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 0,
    };

    let applied = enforce(state.path(), Some(&root), budget).expect("enforce");

    assert!(applied.removed.is_empty());
    assert!(root_cache.join("CACHEDIR.TAG").exists());
    assert_eq!(applied.decision, Admission::Block);
    assert!(applied.unmet_cache_bytes > 0);
    let action = applied.root_action.expect("a Root-owned action");
    assert!(action.contains("cargo clean"), "{action}");
    assert!(
        action.contains(&root_cache.to_string_lossy().into_owned()),
        "{action}"
    );
}

/// The structured accounting Root's gate reads, in its frozen public form.
#[test]
fn the_plan_serializes_the_frozen_public_shape() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    terminal_job(state.path(), COMPLETED_JOB, &retired);
    journal(state.path(), "delegation-retired", &retired, &root);

    let document = plan(state.path(), Some(&root), CacheBudget::default())
        .expect("plan")
        .to_json();

    assert_eq!(document["decision"], json!("admit"));
    assert_eq!(document["source_scope"], json!("project"));
    assert_eq!(
        document["budget"],
        json!({
            "cache_bytes": 8u64 * 1024 * 1024 * 1024,
            "disk_reserve_bytes": 12u64 * 1024 * 1024 * 1024,
            "job_headroom_bytes": 1024u64 * 1024 * 1024,
        }),
        "the defaults are 8 GiB of cache, 12 GiB of reserve and 1 GiB of headroom"
    );
    assert!(document["measured_cache_bytes"].as_u64().is_some());
    assert!(document["free_disk_bytes"].as_u64().is_some());
    assert_eq!(document["removed"], json!([]));
    assert_eq!(document["unknown_cache_paths"], json!([]));
    let entry = document["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|entry| entry["path"] == json!(retired_cache.to_string_lossy()))
        .expect("the measured cache is listed")
        .clone();
    assert_eq!(entry["class"], json!("prunable"));
    assert!(
        entry["reason"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );
    assert!(entry["measured_bytes"].as_u64().is_some());
    // The bounded checkpoint is named as such, not as a running quota.
    assert!(
        document["note"]
            .as_str()
            .is_some_and(|note| note.contains("not a continuous hard quota")),
        "{}",
        document["note"]
    );
}

// -------------------------------------------------------- the dispatch seam --

/// An unresolvable request source refuses the dispatch before a job file, a
/// key index, a worker or a provider call exists.
#[test]
fn a_blocked_admission_creates_no_job_index_or_worker() {
    let state = temporary();

    let error = jobs::start(
        state.path(),
        "storage-budget-key",
        json!({
            "task": "build something",
            "model": "claude-opus-5-5",
            // read-only access without a cwd cannot name a project to bound.
            "filesystem_access": "read-only",
        }),
    )
    .expect_err("an unknown cache scope must refuse the dispatch");

    assert_eq!(error.code, "cache_budget_exceeded");
    let details = error.details.expect("the plan is reported");
    assert_eq!(details["cache_plan"]["decision"], json!("block"));
    assert_eq!(details["cache_plan"]["source_scope"], json!("unresolved"));

    let written: Vec<String> = fs::read_dir(state.path().join("jobs"))
        .expect("job directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert!(
        written.is_empty(),
        "a refused admission writes neither a job nor a key index: {written:?}"
    );
}

/// A repeated request key is retrieved before admission runs, so it performs no
/// cleanup and starts no second dispatch even when the budget would refuse.
#[test]
fn a_repeated_key_is_retrieved_without_new_cleanup_or_dispatch() {
    let state = temporary();
    let survey = plan(state.path(), None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "this regression needs the default reserve free on the test volume, observed {free} bytes"
    );

    let source = temporary();
    let root = checkout(source.path());
    let submission = json!({
        "task": "bounded work",
        "model": "claude-opus-5-5",
        "cwd": root.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    });
    let started = jobs::start(state.path(), "storage-budget-repeat", submission.clone())
        .expect("the first submission is admitted");
    let id = started["job_id"].as_str().expect("job id").to_owned();
    assert_eq!(started["cache_admission"]["decision"], json!("admit"));

    // Leave a cache a premature cleanup could take, then make the very same
    // request unadmittable: its checkout is gone, so a second admission would
    // refuse instead of retrieving.
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    terminal_job(state.path(), COMPLETED_JOB, &retired);
    journal(state.path(), "delegation-retired", &retired, &root);
    source.close().expect("remove the checkout");
    assert_eq!(
        plan(state.path(), Some(&root), CacheBudget::default())
            .expect("plan")
            .decision,
        Admission::Block,
        "the fixture must be one a fresh admission would refuse"
    );

    let repeated = jobs::start(state.path(), "storage-budget-repeat", submission)
        .expect("idempotent retrieval runs before admission");

    assert_eq!(repeated["job_id"], json!(id), "the same job is returned");
    assert!(
        retired_cache.exists(),
        "a repeated key must not run any cleanup"
    );
    let jobs_written = fs::read_dir(state.path().join("jobs"))
        .expect("job directory")
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.ends_with(".json") && !name.starts_with("key-")
        })
        .count();
    assert_eq!(jobs_written, 2, "no second dispatch was created");
}

// ------------------------------------------------- source attribution gates --

/// A durable job record names both the worktree it used and the checkout it ran
/// against. A reader that keeps the path and drops the source would turn one
/// shared subscription state directory into deletion authority over every
/// project that ever borrowed it.
fn attributed_job(state: &Path, id: &str, worktree: &Path, source: &Path) {
    write_job(
        state,
        id,
        "completed",
        json!({
            "result": {
                "delegation_id": format!("delegation-{id}"),
                "worktree": {
                    "owned_by_bridge": true,
                    "path": worktree.to_string_lossy(),
                    "source_cwd": source.to_string_lossy(),
                },
            },
            "arguments": {"task": "fixture", "cwd": source.to_string_lossy()},
        }),
    );
}

fn tiny() -> CacheBudget {
    CacheBudget {
        cache_bytes: 1,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 0,
    }
}

fn removed_paths(plan: &CachePlan) -> Vec<PathBuf> {
    plan.removed
        .iter()
        .map(|removal| removal.path.clone())
        .collect()
}

/// The rejected behaviour: a terminal job in this state directory whose own
/// record points at a different checkout must never be cleanup authority, even
/// with no journal at all and a one byte budget.
#[test]
fn same_state_other_project_is_never_cleanup_authority() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());
    let other = temporary();
    let other_root = checkout(other.path());

    let foreign = worktree(state.path(), "foreign");
    let foreign_cache = cache(&foreign, 4096, 900);
    attributed_job(state.path(), FOREIGN_JOB, &foreign, &other_root);
    assert!(
        !state.path().join("events.jsonl").exists(),
        "the reproducer has no profile events at all"
    );

    let applied = enforce(state.path(), Some(&root), tiny()).expect("enforce");

    assert!(
        applied.removed.is_empty(),
        "subscription-wide state must not confer unrelated project deletion authority"
    );
    assert_eq!(
        entry_of(&applied, &foreign_cache).class,
        CacheClass::OtherProject
    );
    assert!(foreign_cache.join("CACHEDIR.TAG").exists());
    assert!(foreign_cache.join("debug").join("artifact.bin").exists());
    // The record, the foreign source and its Git identity are untouched.
    assert!(
        state
            .path()
            .join("jobs")
            .join(format!("{FOREIGN_JOB}.json"))
            .exists()
    );
    assert!(other_root.join(".git").join("HEAD").exists());
    assert!(other_root.join("src").join("keep.rs").exists());
}

/// The other half of the same boundary: direct job evidence alone, naming THIS
/// checkout, still attributes the cache and keeps it eligible.
#[test]
fn a_direct_job_record_alone_attributes_its_own_checkout() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());

    let owned = worktree(state.path(), "owned");
    let owned_cache = cache(&owned, 4096, 900);
    attributed_job(state.path(), COMPLETED_JOB, &owned, &root);
    assert!(!state.path().join("events.jsonl").exists());

    let applied = enforce(state.path(), Some(&root), tiny()).expect("enforce");

    assert_eq!(removed_paths(&applied), vec![owned_cache.clone()]);
    assert!(!owned_cache.exists());
    assert!(owned.exists(), "the worktree itself is retained");
}

/// A registered worktree whose record names no checkout at all is unknown
/// ownership, and unknown ownership never grants a deletion.
#[test]
fn an_unattributed_worktree_cache_is_preserved() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());

    let orphan = worktree(state.path(), "orphan");
    let orphan_cache = cache(&orphan, 4096, 900);
    // Registers the worktree, names no source, and there is no journal.
    terminal_job(state.path(), COMPLETED_JOB, &orphan);

    let applied = enforce(state.path(), Some(&root), tiny()).expect("enforce");

    assert!(applied.removed.is_empty());
    assert!(orphan_cache.exists());
    let entry = entry_of(&applied, &orphan_cache);
    assert_eq!(entry.class, CacheClass::UnknownOwner);
    assert!(
        entry.measured_bytes.is_some(),
        "unknown ownership is not an unknown size"
    );
    assert!(applied.unknown_cache_paths.contains(&orphan_cache));
}

/// Direct evidence and journal evidence must agree. A disagreement is unknown
/// ownership, not a majority vote.
#[test]
fn conflicting_source_evidence_never_grants_a_deletion() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());
    let other = temporary();
    let other_root = checkout(other.path());

    let disputed = worktree(state.path(), "disputed");
    let disputed_cache = cache(&disputed, 4096, 900);
    attributed_job(state.path(), COMPLETED_JOB, &disputed, &root);
    // The journal claims a different checkout for the same worktree.
    journal(
        state.path(),
        &format!("delegation-{COMPLETED_JOB}"),
        &disputed,
        &other_root,
    );

    let applied = enforce(state.path(), Some(&root), tiny()).expect("enforce");

    assert!(applied.removed.is_empty());
    assert!(disputed_cache.exists());
    assert_eq!(
        entry_of(&applied, &disputed_cache).class,
        CacheClass::UnknownOwner
    );
}

// ------------------------------------------------------ execution lease gate --

/// The lease is the exclusion that matters. Two executions hold it at once, and
/// while either is live no cache is removed however far over budget the state
/// is. Once both are released the very same cache becomes evictable.
#[test]
fn a_live_execution_lease_preserves_caches_until_it_is_released() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    attributed_job(state.path(), COMPLETED_JOB, &retired, &root);

    let first = execution_lease(state.path()).expect("one execution");
    let second = execution_lease(state.path()).expect("a second concurrent execution");

    let held = enforce(state.path(), Some(&root), tiny()).expect("enforce under lease");
    assert!(
        held.removed.is_empty(),
        "a live execution keeps every cache"
    );
    assert!(retired_cache.exists());
    assert_eq!(
        entry_of(&held, &retired_cache).class,
        CacheClass::ActiveExecution
    );
    assert_eq!(held.decision, Admission::Block);

    drop(first);
    drop(second);

    let released = enforce(state.path(), Some(&root), tiny()).expect("enforce after release");
    assert_eq!(removed_paths(&released), vec![retired_cache.clone()]);
    assert!(!retired_cache.exists());
    // The lease itself lives outside every deletable cache and survives.
    assert!(state.path().join("execution.lease").exists());
}

// ---------------------------------------------------------- read-only gate --

fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).expect("metadata").permissions().mode() & 0o7777
}

fn names_in(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(path)
        .expect("read dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// `plan` accounts and decides. It must not create, chmod or otherwise touch
/// anything, so a state directory left at 0750 is still at 0750 afterwards.
#[test]
fn plan_leaves_the_state_directory_mode_and_entries_unchanged() {
    use std::os::unix::fs::PermissionsExt;

    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());
    let retired = worktree(state.path(), "retired");
    cache(&retired, 4096, 900);
    terminal_job(state.path(), COMPLETED_JOB, &retired);
    journal(state.path(), "delegation-retired", &retired, &root);

    fs::set_permissions(state.path(), fs::Permissions::from_mode(0o750)).expect("state mode");
    fs::set_permissions(state.path().join("jobs"), fs::Permissions::from_mode(0o750))
        .expect("jobs mode");
    let before_entries = names_in(state.path());
    let before_jobs = names_in(&state.path().join("jobs"));

    let observed = plan(state.path(), Some(&root), CacheBudget::default()).expect("plan");
    assert_eq!(observed.decision, Admission::Admit);

    assert_eq!(mode_of(state.path()), 0o750, "plan re-moded the state root");
    assert_eq!(mode_of(&state.path().join("jobs")), 0o750);
    assert_eq!(
        names_in(state.path()),
        before_entries,
        "plan created a file"
    );
    assert_eq!(names_in(&state.path().join("jobs")), before_jobs);
    assert!(
        !state.path().join("execution.lease").exists(),
        "plan must not create the lease it only inspects"
    );
}

// ------------------------------------------------- first request and budget --

/// A tagged cache holding a sparse 9 GiB artifact, which costs no real disk.
fn sparse_cache(root: &Path, logical_bytes: u64) -> PathBuf {
    let target = root.join("target");
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(target.join("CACHEDIR.TAG"), MARKER).expect("marker");
    File::create(target.join("debug").join("huge.rlib"))
        .expect("sparse artifact")
        .set_len(logical_bytes)
        .expect("sparse length");
    target
}

/// The very first request, with no history at all, is refused when the current
/// source is already over the default 8 GiB budget. Nothing is dispatched.
#[test]
fn a_first_request_over_the_default_budget_is_refused_before_any_job() {
    let state = temporary();
    let source = temporary();
    let root = checkout(source.path());
    let root_cache = sparse_cache(&root, 9 * 1024 * 1024 * 1024);

    let error = jobs::start(
        state.path(),
        "first-ever-request",
        json!({
            "task": "build something",
            "model": "claude-opus-5-5",
            "cwd": root.to_string_lossy(),
            "filesystem_access": "isolated-worktree",
        }),
    )
    .expect_err("a source already over budget must refuse the first dispatch");

    assert_eq!(error.code, "cache_budget_exceeded");
    let reported = error.details.expect("the plan is reported")["cache_plan"].clone();
    assert_eq!(reported["decision"], json!("block"));
    assert_eq!(reported["source_scope"], json!("project"));
    assert!(
        reported["measured_cache_bytes"].as_u64().expect("measured") >= 9 * 1024 * 1024 * 1024,
        "the sparse artifact's logical size is what Cargo will have to keep: {reported}"
    );
    assert!(reported["unmet_cache_bytes"].as_u64().expect("unmet") > 0);
    assert!(
        reported["root_action"]
            .as_str()
            .is_some_and(|action| action.contains("cargo clean")),
        "the source checkout cache is Root's to clean: {reported}"
    );
    assert_eq!(
        reported["budget"]["cache_bytes"],
        json!(DEFAULT_CACHE_BUDGET_BYTES)
    );

    // Nothing was dispatched and nothing was cleaned.
    assert!(root_cache.join("CACHEDIR.TAG").exists());
    let written: Vec<String> = names_in(&state.path().join("jobs"))
        .into_iter()
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert!(
        written.is_empty(),
        "no job and no key index may exist: {written:?}"
    );
}

/// An unreachable disk reserve still terminates, still frees what it may, and
/// still reports the shortfall from a real reading taken after the removals.
#[test]
fn an_unreachable_disk_reserve_reports_truthful_post_removal_accounting() {
    let state = temporary();
    let mine = temporary();
    let root = checkout(mine.path());
    let retired = worktree(state.path(), "retired");
    let retired_cache = cache(&retired, 4096, 900);
    attributed_job(state.path(), COMPLETED_JOB, &retired, &root);

    let applied = enforce(
        state.path(),
        Some(&root),
        CacheBudget {
            cache_bytes: u64::MAX,
            disk_reserve_bytes: u64::MAX - 1,
            job_headroom_bytes: 1,
        },
    )
    .expect("enforce");

    assert_eq!(removed_paths(&applied), vec![retired_cache]);
    assert_eq!(applied.decision, Admission::Block);
    let after = applied
        .free_disk_bytes_after
        .expect("free space is re-read after the removals");
    assert_eq!(applied.unmet_disk_bytes, u64::MAX - after);
}

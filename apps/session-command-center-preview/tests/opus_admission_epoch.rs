//! Durable admission refuses a stale prepared source before job or key
//! reservation. Its separate admission-refusal receipt may already be durable.
//!
//! A new phase-bound session is checked against the source epoch it was
//! prepared for after an existing request key has returned its own job and
//! before storage admission, the job record, the key index or a worker exist.
//! Every checkout is a real small Git repository and every assertion goes
//! through the public durable job API. No provider is reached: the detached
//! worker is this test binary, which refuses the worker flags and exits.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use session_command_center_preview::brief;
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::worktree::capture_git_source_epoch;
use session_command_center_preview::storage::{
    CacheBudget, DEFAULT_DISK_RESERVE_BYTES, DEFAULT_JOB_HEADROOM_BYTES, plan,
};
use tempfile::TempDir;

const ROUTE: &str = "claude-code-opus-5-xhigh";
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

/// A directory Git refuses as a repository.
///
/// Its `.git` is a file that names no repository, so Git stops discovery here
/// instead of walking up into the checkout that contains the test target, and
/// the storage accounting bounds the request to this directory as well.
fn not_a_checkout(base: &Path) -> PathBuf {
    let directory = base.join("plain");
    fs::create_dir_all(&directory).expect("plain directory");
    fs::write(directory.join(".git"), b"not a repository\n").expect("marker");
    directory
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
        "model": "claude-opus-5-5",
        "phase": "understanding",
        "prepared_delegation": prepared,
        "cwd": cwd.to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    })
}

fn record_path(state: &Path, id: &str) -> PathBuf {
    state.join("jobs").join(format!("{id}.json"))
}

fn read_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("record bytes")
}

/// Every JSON file in the job directory, so an invented job record or key index
/// is visible to a test that expects none. A refusal that happens before the
/// job directory exists leaves none.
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

/// Admission needs the default reserve free on the state volume.
fn assert_default_reserve_free(state: &Path) {
    let survey = plan(state, None, CacheBudget::default()).expect("plan");
    let free = survey.free_disk_bytes.expect("free disk");
    assert!(
        free >= DEFAULT_DISK_RESERVE_BYTES + DEFAULT_JOB_HEADROOM_BYTES,
        "this regression needs the default reserve free on the test volume, observed {free} bytes"
    );
}

// ------------------------------------------------------------------- cases --

/// The control: a preparation whose source is unchanged is admitted as queued
/// work with exactly one job record and one key index. A check that compares
/// against the wrong directory or a differently computed epoch refuses it.
#[test]
fn a_prepared_source_that_still_matches_is_admitted() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("source epoch");

    let started = jobs::start(
        state.path(),
        "matching-epoch",
        delegation(prepared(fixture.path(), &epoch), &source),
    )
    .expect("a matching source is admitted");

    assert_eq!(started["status"], json!("queued"));
    assert_eq!(
        json_files(state.path()).len(),
        2,
        "admission wrote {:?}",
        json_files(state.path())
    );
}

/// Root integrated a change after preparation. Admission refuses with the
/// existing typed mismatch naming both epochs, and no job record, key index or
/// worker exists. A separate refusal receipt does not consume the key, so it is
/// admitted as new work once the prepared source is back.
///
/// Without the admission check this start returns a queued job and writes two
/// files, and the refusal only arrives later from a worker that can never run.
#[test]
fn a_stale_prepared_source_is_refused_before_job_or_key_reservation() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let fixture = temporary();
    let source = checkout(fixture.path());
    let prepared_epoch = capture_git_source_epoch(&source).expect("prepared epoch");
    let submission = delegation(prepared(fixture.path(), &prepared_epoch), &source);

    fs::write(
        source.join("tracked.txt"),
        b"integrated after preparation\n",
    )
    .expect("change");
    let observed = capture_git_source_epoch(&source).expect("observed epoch");
    assert_ne!(observed, prepared_epoch, "the change kept the epoch");

    let refused = jobs::start(state.path(), "stale-epoch", submission.clone())
        .expect_err("a stale preparation must not be admitted");

    assert_eq!(refused.code, "phase_source_epoch_mismatch");
    let details = refused.details.expect("mismatch details");
    assert_eq!(details["field"], json!("source_epoch"));
    assert_eq!(details["expected"], json!(prepared_epoch));
    assert_eq!(details["actual"], json!(observed));
    assert!(
        json_files(state.path()).is_empty(),
        "a refused admission wrote {:?}",
        json_files(state.path())
    );

    fs::write(source.join("tracked.txt"), COMMITTED).expect("restore");
    assert_eq!(
        capture_git_source_epoch(&source).expect("restored epoch"),
        prepared_epoch
    );
    let admitted = jobs::start(state.path(), "stale-epoch", submission)
        .expect("the refused key was not consumed");
    assert_eq!(admitted["status"], json!("queued"));
    assert_eq!(json_files(state.path()).len(), 2);
}

/// An admitted key is retrieval, not new admission: after the source changed it
/// still returns the same job without rewriting it. A check placed before the
/// idempotent branch refuses this replay.
#[test]
fn an_existing_key_is_retrieved_after_the_source_changed() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let fixture = temporary();
    let source = checkout(fixture.path());
    let epoch = capture_git_source_epoch(&source).expect("source epoch");
    let submission = delegation(prepared(fixture.path(), &epoch), &source);
    let started = jobs::start(state.path(), "admitted-key", submission.clone()).expect("admitted");
    let id = started["job_id"].as_str().expect("job id").to_owned();
    let path = record_path(state.path(), &id);
    let before = read_bytes(&path);

    fs::write(source.join("tracked.txt"), b"integrated after admission\n").expect("change");
    assert_ne!(
        capture_git_source_epoch(&source).expect("observed epoch"),
        epoch
    );

    let retrieved = jobs::start(state.path(), "admitted-key", submission)
        .expect("an existing key is retrieved after a source change");

    assert_eq!(retrieved["job_id"], json!(id));
    assert_eq!(retrieved["status"], json!("queued"));
    assert_eq!(json_files(state.path()).len(), 2);
    assert_eq!(read_bytes(&path), before, "retrieval rewrote the job");
}

/// A tampered preparation and a source whose epoch cannot be observed both
/// fail without a job record or key index. Only the tampered code is frozen by
/// the existing contract; the unobservable source is asserted as a refusal.
#[test]
fn a_malformed_preparation_or_an_unobservable_source_fails_without_effects() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let fixture = temporary();
    let valid = prepared(fixture.path(), &"0".repeat(64));
    let plain = not_a_checkout(fixture.path());

    let mut tampered = valid.clone();
    tampered["resolved_packet"]["outcome"] = json!("a different outcome");
    let malformed = jobs::start(state.path(), "tampered", delegation(tampered, &plain))
        .expect_err("a tampered preparation is refused");
    assert_eq!(malformed.code, "prepared_delegation_invalid");
    assert!(json_files(state.path()).is_empty());

    let unobservable = jobs::start(state.path(), "not-a-checkout", delegation(valid, &plain));
    assert!(
        unobservable.is_err(),
        "a source without an observable epoch was admitted: {unobservable:?}"
    );
    assert!(
        json_files(state.path()).is_empty(),
        "a refused admission wrote {:?}",
        json_files(state.path())
    );
}

/// Work the admission check does not own is admitted as before: a legacy
/// request never has its cwd read as Git, and a resumed session keeps the epoch
/// it recorded, which the delegation seam verifies against its retained
/// snapshot. A check applied to every cwd, or to every phase, refuses these.
#[test]
fn work_the_admission_check_does_not_own_is_admitted_as_before() {
    let state = temporary();
    assert_default_reserve_free(state.path());
    let fixture = temporary();

    let legacy = json!({
        "task": "bounded legacy work",
        "model": "claude-opus-5-5",
        "cwd": not_a_checkout(fixture.path()).to_string_lossy(),
        "filesystem_access": "isolated-worktree",
    });
    let admitted = jobs::start(state.path(), "legacy-key", legacy).expect("legacy is admitted");
    assert_eq!(admitted["status"], json!("queued"));
    assert_eq!(json_files(state.path()).len(), 2);

    let source = checkout(fixture.path());
    let mut resumed = delegation(prepared(fixture.path(), &"0".repeat(64)), &source);
    resumed["session_id"] = json!("33333333-3333-4333-8333-333333333333");
    let admitted = jobs::start(state.path(), "resumed-key", resumed)
        .expect("a resumed session is not checked against the primary source here");
    assert_eq!(admitted["status"], json!("queued"));
    assert_eq!(json_files(state.path()).len(), 4);
}

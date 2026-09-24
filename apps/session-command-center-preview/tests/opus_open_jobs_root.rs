//! Root's hidden acceptance oracle for `opus open-jobs`, written before the
//! Worker's result was read and never shown to it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use session_command_center_preview::opus::jobs::{failure_backlog, open_jobs};
use tempfile::TempDir;

const QUEUED: &str = "a1111111-1111-4111-8111-111111111111";
const RUNNING: &str = "a2222222-2222-4222-8222-222222222222";
const DONE: &str = "a3333333-3333-4333-8333-333333333333";
const FAILED: &str = "a4444444-4444-4444-8444-444444444444";
const LOST: &str = "a5555555-5555-4555-8555-555555555555";
const BROKEN: &str = "a6666666-6666-4666-8666-666666666666";
const EARLY: &str = "a7777777-7777-4777-8777-777777777777";
const SECRET: &str = "root-oracle-private-task-text";

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn write_job(state: &Path, id: &str, job: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{id}.json"));
    fs::write(&path, serde_json::to_vec(job).expect("bytes")).expect("write");
    path
}

fn seed(state: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let args = json!({"task": SECRET, "context": SECRET});
    let paths = [
        write_job(
            state,
            QUEUED,
            &json!({"schema": 1, "job_id": QUEUED, "status": "queued",
            "created_at": "2026-09-09T10:05:00Z", "arguments": args,
            "request_identity": {"phase": "legacy", "prepared_delegation_digest": null}}),
        ),
        write_job(
            state,
            EARLY,
            &json!({"schema": 1, "job_id": EARLY, "status": "queued",
            "created_at": "2026-09-09T09:00:00Z", "arguments": args}),
        ),
        write_job(
            state,
            RUNNING,
            &json!({"schema": 1, "job_id": RUNNING, "status": "running",
            "created_at": "2026-09-09T10:00:00Z", "started_at": "2026-09-09T10:01:00Z",
            "worker_pid": 4242, "cache_admission": {"decision": "admit"}, "arguments": args}),
        ),
        write_job(
            state,
            DONE,
            &json!({"schema": 1, "job_id": DONE, "status": "completed",
            "created_at": "2026-09-09T08:00:00Z", "result": {"ok": true, "delegation_id": "d"}}),
        ),
        write_job(
            state,
            FAILED,
            &json!({"schema": 1, "job_id": FAILED, "status": "failed",
            "created_at": "2026-09-09T08:00:00Z", "finished_at": "2026-09-09T08:10:00Z",
            "arguments": args, "error": {"code": "claude_request_failed", "message": SECRET,
            "next_action": "x", "details": {}}}),
        ),
        write_job(
            state,
            BROKEN,
            &json!({"schema": 1, "job_id": BROKEN,
            "status": "publishing_from_the_future", "arguments": args}),
        ),
    ];
    // Not a job: the submission index and a lock never enter the list.
    fs::write(state.join("jobs").join("key-abc.json"), b"{}").expect("index");
    fs::write(
        state.join("jobs").join(format!("{RUNNING}.worker.lock")),
        b"",
    )
    .expect("lock");
    let _ = LOST;
    paths
        .into_iter()
        .map(|p| {
            let b = fs::read(&p).unwrap();
            (p, b)
        })
        .collect()
}

#[test]
fn root_oracle_open_jobs_names_open_work_and_changes_nothing() {
    let state = temporary();
    let before = seed(state.path());

    let listing = open_jobs(state.path()).expect("open jobs");

    for (path, bytes) in &before {
        assert_eq!(
            &fs::read(path).expect("bytes"),
            bytes,
            "{} changed",
            path.display()
        );
    }
    let jobs = listing["jobs"].as_array().expect("jobs");
    let ids: Vec<&str> = jobs
        .iter()
        .map(|j| j["job_id"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(listing["schema"], 1);
    assert_eq!(listing["count"], json!(jobs.len()));
    assert_eq!(jobs.len(), 4, "{listing}");
    assert!(!ids.contains(&DONE) && !ids.contains(&FAILED));
    let kind = |id: &str| {
        jobs.iter()
            .find(|j| j["job_id"] == id)
            .unwrap_or_else(|| panic!("{id} missing"))["open_kind"]
            .clone()
    };
    assert_eq!(kind(QUEUED), "launch_unproven");
    assert_eq!(kind(EARLY), "launch_unproven");
    assert_eq!(kind(RUNNING), "owner_unverified");
    assert_eq!(kind(BROKEN), "unreadable_record");
    let broken = jobs.iter().find(|j| j["job_id"] == BROKEN).unwrap();
    assert_eq!(broken["error_code"], "job_record_invalid");
    assert!(
        broken["record"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{BROKEN}.json"))
    );
    let running = jobs.iter().find(|j| j["job_id"] == RUNNING).unwrap();
    assert_eq!(
        running["status"], "running",
        "the listing reconciled the job"
    );
    // Sort by (created_at, job_id), nulls first: the unreadable one has none.
    let valid: Vec<&str> = ids.iter().copied().filter(|id| *id != BROKEN).collect();
    assert_eq!(valid, vec![EARLY, RUNNING, QUEUED]);
    assert_eq!(ids[0], BROKEN);
    let text = listing.to_string();
    assert!(
        !text.contains(SECRET) && !text.contains("\"arguments\""),
        "{text}"
    );

    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "open-jobs", "--state-dir"])
        .arg(state.path())
        .output()
        .expect("cli");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let cli: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(cli["jobs"], listing["jobs"]);

    // The backlog stays strict over the same unreadable record. (It reconciles
    // the running job through `get`, so byte identity is checked above only.)
    assert_eq!(
        failure_backlog(state.path()).expect_err("strict").code,
        "job_record_invalid"
    );
}

#[test]
fn root_oracle_open_jobs_on_empty_state() {
    let state = temporary();
    let listing = open_jobs(state.path()).expect("missing jobs dir is empty");
    assert_eq!(listing["count"], 0);
    assert_eq!(listing["jobs"], json!([]));
}

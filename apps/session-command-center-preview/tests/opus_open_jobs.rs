//! Read-only discovery of unfinished durable Opus jobs.
//!
//! Fixtures are records in the shape the runner persists. No provider or
//! network is needed; the CLI test executes only the local scalens binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use session_command_center_preview::opus::jobs::{failure_backlog, open_jobs};
use tempfile::TempDir;

const QUEUED: &str = "33333333-3333-4333-8333-333333333333";
const RUNNING: &str = "22222222-2222-4222-8222-222222222222";
const BROKEN: &str = "11111111-1111-4111-8111-111111111111";
const PRIVATE_TASK: &str = "private-task-text-must-stay-in-the-record";

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn write_job(state: &Path, id: &str, job: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{id}.json"));
    fs::write(&path, serde_json::to_vec(job).expect("job bytes")).expect("durable record");
    path
}

fn queued(state: &Path) -> PathBuf {
    write_job(
        state,
        QUEUED,
        &json!({
            "schema": 1,
            "job_id": QUEUED,
            "status": "queued",
            "created_at": "2026-09-09T10:00:00Z",
            "request_identity": {"phase": "execution", "packet_id": "queued-packet"},
            "arguments": {"task": PRIVATE_TASK},
        }),
    )
}

fn running(state: &Path) -> PathBuf {
    write_job(
        state,
        RUNNING,
        &json!({
            "schema": 1,
            "job_id": RUNNING,
            "status": "running",
            "created_at": "2026-09-09T10:01:00Z",
            "started_at": "2026-09-09T10:02:00Z",
            "worker_pid": 4242,
            "request_identity": {"phase": "execution", "packet_id": "running-packet"},
            "arguments": {"task": PRIVATE_TASK},
        }),
    )
}

#[test]
fn lists_open_jobs_without_reconciling_or_disclosing_their_arguments() {
    let state = temporary();
    let queued_path = queued(state.path());
    let running_path = running(state.path());
    let queued_before = fs::read(&queued_path).expect("queued bytes");
    let running_before = fs::read(&running_path).expect("running bytes");

    for (id, status, extra) in [
        (
            "44444444-4444-4444-8444-444444444444",
            "completed",
            json!({"finished_at": "2026-09-09T10:03:00Z", "result": {"ok": true}}),
        ),
        (
            "55555555-5555-4555-8555-555555555555",
            "failed",
            json!({"finished_at": "2026-09-09T10:03:00Z", "error": "worker failed"}),
        ),
        (
            "66666666-6666-4666-8666-666666666666",
            "interrupted",
            json!({"started_at": "2026-09-09T10:02:00Z", "error": "owner lost"}),
        ),
    ] {
        let mut job = json!({
            "schema": 1,
            "job_id": id,
            "status": status,
            "created_at": "2026-09-09T10:00:00Z",
            "arguments": {"task": PRIVATE_TASK},
        });
        job.as_object_mut()
            .expect("object")
            .extend(extra.as_object().expect("extra object").clone());
        write_job(state.path(), id, &job);
    }

    let result = open_jobs(state.path()).expect("open jobs");
    assert_eq!(result["schema"], json!(1));
    assert_eq!(result["count"], json!(2));
    assert_eq!(
        result["jobs"][0],
        json!({
            "job_id": QUEUED,
            "status": "queued",
            "open_kind": "launch_unproven",
            "created_at": "2026-09-09T10:00:00Z",
            "started_at": null,
            "request_identity": {"phase": "execution", "packet_id": "queued-packet"},
        })
    );
    assert_eq!(
        result["jobs"][1],
        json!({
            "job_id": RUNNING,
            "status": "running",
            "open_kind": "owner_unverified",
            "created_at": "2026-09-09T10:01:00Z",
            "started_at": "2026-09-09T10:02:00Z",
            "request_identity": {"phase": "execution", "packet_id": "running-packet"},
        })
    );
    let published = serde_json::to_string(&result).expect("json");
    assert!(!published.contains("arguments"));
    assert!(!published.contains(PRIVATE_TASK));
    assert_eq!(fs::read(&queued_path).expect("queued bytes"), queued_before);
    assert_eq!(
        fs::read(&running_path).expect("running bytes"),
        running_before
    );
    assert!(
        !state
            .path()
            .join("jobs")
            .join(format!("{RUNNING}.worker.lock"))
            .exists()
    );
    assert!(!state.path().join("jobs/submit.lock").exists());
}

#[test]
fn an_unreadable_record_is_listed_beside_valid_jobs() {
    let state = temporary();
    queued(state.path());
    running(state.path());
    let broken = write_job(
        state.path(),
        BROKEN,
        &json!({"schema": 1, "job_id": BROKEN, "status": "unknown"}),
    );
    let before = fs::read(&broken).expect("broken bytes");

    let result = open_jobs(state.path()).expect("open jobs");
    assert_eq!(result["count"], json!(3));
    assert_eq!(
        result["jobs"][0],
        json!({
            "job_id": BROKEN,
            "status": null,
            "open_kind": "unreadable_record",
            "created_at": null,
            "started_at": null,
            "request_identity": null,
            "error_code": "job_record_invalid",
            "record": broken.display().to_string(),
        })
    );
    assert_eq!(result["jobs"][1]["job_id"], json!(QUEUED));
    assert_eq!(result["jobs"][2]["job_id"], json!(RUNNING));
    assert_eq!(fs::read(&broken).expect("broken bytes"), before);
    assert_eq!(
        failure_backlog(state.path())
            .expect_err("backlog refuses bad record")
            .code,
        "job_record_invalid"
    );
}

#[test]
fn missing_job_directory_is_empty_and_is_not_created() {
    let state = temporary();

    let result = open_jobs(state.path()).expect("open jobs");

    assert_eq!(result["count"], json!(0));
    assert_eq!(result["jobs"], json!([]));
    assert!(!state.path().join("jobs").exists());
}

#[test]
fn cli_prints_the_same_entries_and_exits_zero() {
    let state = temporary();
    queued(state.path());
    running(state.path());
    let expected = open_jobs(state.path()).expect("library listing");

    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "open-jobs", "--state-dir"])
        .arg(state.path())
        .output()
        .expect("scalens CLI");

    assert_eq!(output.status.code(), Some(0));
    let actual: Value = serde_json::from_slice(&output.stdout).expect("CLI JSON");
    assert_eq!(actual["jobs"], expected["jobs"]);
    assert_eq!(actual["count"], expected["count"]);
}

//! `jobs::wait` and `scalens opus job-wait`: one blocking read of a durable
//! job that returns when the job is terminal or when its timeout expires.
//!
//! Every fixture is a durable record this test wrote itself. The injected
//! pause is a logical clock, so no library case sleeps, and no provider is
//! reached. A timed-out wait is proven harmless by the record keeping its
//! bytes.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use fs2::FileExt;
use serde_json::{Value, json};
use session_command_center_preview::opus::jobs;
use tempfile::TempDir;

const JOB: &str = "11111111-1111-4111-8111-111111111111";

/// A state directory. State paths refuse symlinks; the macOS temporary root
/// is one.
fn state() -> (TempDir, PathBuf) {
    let temporary = tempfile::tempdir().expect("tempdir");
    let root = fs::canonicalize(temporary.path()).expect("canonical tempdir");
    (temporary, root)
}

/// A durable record of `JOB` in `status`, with the evidence that state has.
fn record(status: &str) -> Value {
    let mut job = json!({
        "schema": 1,
        "job_id": JOB,
        "request_digest": "request-digest",
        "status": status,
        "created_at": "2026-09-09T10:00:00Z",
        "arguments": {"task": "bounded work"},
    });
    if status != "queued" {
        job["started_at"] = json!("2026-09-09T10:01:00Z");
        job["worker_pid"] = json!(4242);
    }
    match status {
        "completed" => {
            job["finished_at"] = json!("2026-09-09T10:30:00Z");
            job["result"] = json!({"ok": true});
        }
        "failed" => {
            job["finished_at"] = json!("2026-09-09T10:30:00Z");
            job["error"] = json!({"code": "claude_request_failed"});
        }
        "interrupted" => {
            job["error"] = json!(
                "Worker exited without a terminal receipt. Execution is not automatically repeated."
            );
        }
        _ => {}
    }
    job
}

fn write_job(state: &Path, job: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{JOB}.json"));
    fs::write(&path, serde_json::to_vec(job).expect("job bytes")).expect("durable record");
    path
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).expect("record bytes")
}

fn seconds(value: u64) -> Duration {
    Duration::from_secs(value)
}

/// Hold the worker lease, as a live worker does.
fn lease(path: &Path) -> fs::File {
    let lease = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("worker.lock"))
        .expect("worker lease file");
    lease
        .try_lock_exclusive()
        .expect("the fixture owns the worker lease");
    lease
}

fn job_wait(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["opus", "job-wait"])
        .args(args)
        .output()
        .expect("scalens runs")
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("job JSON")
}

/// Completed, failed and interrupted are ready at the first read: no pause,
/// no timeout, and the record keeps its bytes.
#[test]
fn a_terminal_job_returns_at_once() {
    for status in ["completed", "failed", "interrupted"] {
        let (_temporary, state) = state();
        let path = write_job(&state, &record(status));
        let before = read(&path);
        let mut pauses = Vec::new();
        let (job, timed_out, waited) =
            jobs::wait(&state, JOB, seconds(30), seconds(15), &mut |step| {
                pauses.push(step)
            })
            .expect("wait");
        assert!(pauses.is_empty(), "{status} paused: {pauses:?}");
        assert!(!timed_out, "{status}");
        assert_eq!(waited, Duration::ZERO);
        assert_eq!(job["status"], json!(status));
        assert!(
            job.get("arguments").is_none(),
            "{status} published arguments"
        );
        assert_eq!(read(&path), before, "waiting on {status} rewrote it");
    }
}

/// Queued, and running under a held lease, keep waiting: every pause is one
/// interval, the last is clipped to the timeout and a zero timeout reads once.
/// A timeout never changes the record. Once the lease is free, `get` recovers
/// the running job as interrupted, which ends the wait.
#[test]
fn a_waiting_job_times_out_with_clipped_steps_and_keeps_its_bytes() {
    for status in ["queued", "running"] {
        let (_temporary, state) = state();
        let path = write_job(&state, &record(status));
        let before = read(&path);
        let held = lease(&path);
        for (timeout, expected) in [(30, vec![15, 15]), (20, vec![15, 5]), (0, vec![])] {
            let mut pauses = Vec::new();
            let (job, timed_out, waited) =
                jobs::wait(&state, JOB, seconds(timeout), seconds(15), &mut |step| {
                    pauses.push(step.as_secs())
                })
                .expect("wait");
            assert_eq!(pauses, expected, "{status}, timeout {timeout}");
            assert!(timed_out, "{status}, timeout {timeout}");
            assert_eq!(waited, seconds(timeout));
            assert_eq!(job["status"], json!(status));
            assert_eq!(read(&path), before, "a timed-out wait changed {status}");
        }
        drop(held);
        if status == "running" {
            let mut pauses = Vec::new();
            let (job, timed_out, _) =
                jobs::wait(&state, JOB, seconds(30), seconds(15), &mut |step| {
                    pauses.push(step)
                })
                .expect("wait");
            assert_eq!(job["status"], json!("interrupted"));
            assert!(!timed_out);
            assert!(pauses.is_empty(), "{pauses:?}");
        }
    }
}

/// A job that becomes terminal during a pause ends the wait at the next read.
#[test]
fn a_job_that_finishes_during_a_pause_ends_the_wait() {
    let (_temporary, state) = state();
    write_job(&state, &record("queued"));
    let mut pauses = Vec::new();
    let (job, timed_out, waited) =
        jobs::wait(&state, JOB, seconds(1_800), seconds(15), &mut |step| {
            pauses.push(step);
            write_job(&state, &record("completed"));
        })
        .expect("wait");
    assert_eq!(pauses, [seconds(15)]);
    assert!(!timed_out);
    assert_eq!(waited, seconds(15));
    assert_eq!(job["status"], json!("completed"));
    assert_eq!(job["result"], json!({"ok": true}));
}

/// The CLI prints the job `get` returns plus the `wait` key: exit 0 for a
/// terminal job, 4 when the timeout expired while it was still queued.
#[test]
fn job_wait_prints_the_job_with_its_wait_report() {
    let (_temporary, state) = state();
    let state_dir = state.to_str().expect("UTF-8 path");
    let path = write_job(&state, &record("completed"));
    let before = read(&path);
    let output = job_wait(&["--state-dir", state_dir, "--job-id", JOB]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let mut printed = stdout_json(&output);
    assert_eq!(
        printed["wait"],
        json!({"timed_out": false, "waited_seconds": 0})
    );
    printed.as_object_mut().expect("job").remove("wait");
    assert_eq!(printed, jobs::get(&state, JOB).expect("get"));
    assert_eq!(read(&path), before);

    let path = write_job(&state, &record("queued"));
    let before = read(&path);
    let output = job_wait(&[
        "--state-dir",
        state_dir,
        "--job-id",
        JOB,
        "--timeout-seconds",
        "1",
        "--interval-seconds",
        "1",
    ]);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    let printed = stdout_json(&output);
    assert_eq!(printed["status"], json!("queued"));
    assert_eq!(
        printed["wait"],
        json!({"timed_out": true, "waited_seconds": 1})
    );
    assert!(printed.get("arguments").is_none());
    assert_eq!(read(&path), before, "a timed-out job-wait changed the job");
}

/// Wait options outside their bounds, or not integers, are usage errors
/// (exit 2) before the state directory is read; the bounds are accepted.
#[test]
fn job_wait_options_outside_their_bounds_are_refused_before_any_read() {
    let (_temporary, root) = state();
    let missing = root.join("no-state");
    let missing_dir = missing.to_str().expect("UTF-8 path");
    for (name, value) in [
        ("--timeout-seconds", "43201"),
        ("--timeout-seconds", "-1"),
        ("--timeout-seconds", "1.5"),
        ("--interval-seconds", "0"),
        ("--interval-seconds", "301"),
        ("--interval-seconds", "often"),
    ] {
        let output = job_wait(&["--state-dir", missing_dir, "--job-id", JOB, name, value]);
        assert_eq!(output.status.code(), Some(2), "{name} {value}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(name), "{name} {value}: {stderr}");
        assert!(!missing.exists(), "{name} {value} touched the state");
    }
    let output = job_wait(&["--state-dir", missing_dir]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing --job-id"));
    assert!(!missing.exists());

    let (_temporary, state) = state();
    let state_dir = state.to_str().expect("UTF-8 path");
    write_job(&state, &record("completed"));
    for bounds in [
        ["--timeout-seconds", "0", "--interval-seconds", "300"],
        ["--timeout-seconds", "43200", "--interval-seconds", "1"],
    ] {
        let mut args = vec!["--state-dir", state_dir, "--job-id", JOB];
        args.extend(bounds);
        let output = job_wait(&args);
        assert_eq!(output.status.code(), Some(0), "{bounds:?}: {output:?}");
    }
}

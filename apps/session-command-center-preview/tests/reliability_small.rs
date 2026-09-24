//! Small command and job-wait reliability regressions without provider calls.

#[path = "fixtures/fake_harness.rs"]
mod fake_harness;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use fake_harness::{
    ClaudeExtras, CodexExtras, NativeCli, OpenCodeExtras, claude_responses, claude_version,
    codex_help, opencode_responses,
};
use serde_json::Value;
use session_command_center_preview::opus::jobs;
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");

fn manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/scalens/assets/capability-profiles.json")
}

fn harness_status(
    state: &Path,
    claude: &NativeCli,
    codex: &NativeCli,
    opencode: &NativeCli,
    json: bool,
) -> Output {
    let mut command = Command::new(SCALENS);
    command
        .args(["harness", "status", "--manifest"])
        .arg(manifest())
        .arg("--bridge-state")
        .arg(state)
        .arg("--claude-bin")
        .arg(&claude.path)
        .arg("--codex-bin")
        .arg(&codex.path)
        .arg("--opencode-bin")
        .arg(&opencode.path);
    if json {
        command.arg("--json");
    }
    command.output().expect("scalens runs")
}

#[test]
fn harness_status_exit_follows_red_rows_in_text_and_json() {
    let dir = TempDir::new().expect("temporary directory");
    let claude = NativeCli::build(
        dir.path(),
        "claude",
        &claude_version("4.5.6"),
        &claude_responses(&[], ClaudeExtras::default()),
    );
    let codex = NativeCli::build(
        dir.path(),
        "codex",
        "codex-cli 3.4.5",
        &codex_help(&[], &CodexExtras::default()),
    );
    let opencode = NativeCli::build(
        dir.path(),
        "opencode",
        "5.6.7",
        &opencode_responses(OpenCodeExtras::default(), ""),
    );
    let missing_option = NativeCli::build(
        dir.path(),
        "codex-missing-model",
        "codex-cli 3.4.5",
        &codex_help(&["--model"], &CodexExtras::default()),
    );
    let state = dir.path().join("state");

    for json in [false, true] {
        let healthy = harness_status(&state, &claude, &codex, &opencode, json);
        assert_eq!(healthy.status.code(), Some(0));
        let red = harness_status(&state, &claude, &missing_option, &opencode, json);
        assert_eq!(red.status.code(), Some(1));
        if json {
            let healthy: Value = serde_json::from_slice(&healthy.stdout).expect("healthy JSON");
            let red: Value = serde_json::from_slice(&red.stdout).expect("red JSON");
            assert_eq!(healthy["status"], "amber");
            assert_eq!(red["status"], "red");
            assert!(
                red["families"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| { row["family"] == "codex-cli" && row["status"] == "red" })
            );
        } else {
            assert!(String::from_utf8_lossy(&healthy.stdout).starts_with("harness status: amber"));
            assert!(String::from_utf8_lossy(&red.stdout).starts_with("harness status: red"));
        }
    }
}

#[test]
fn luna_without_codex_on_path_refuses_before_spawning() {
    let dir = TempDir::new().expect("temporary directory");
    let receipt = dir.path().join("receipt.json");
    let sessions = dir.path().join("sessions");
    let output = Command::new(SCALENS)
        .env("PATH", "")
        .args(["worker", "luna", "--manifest"])
        .arg(manifest())
        .arg("--packet")
        .arg(dir.path().join("packet.json"))
        .arg("--context")
        .arg(dir.path().join("context.md"))
        .arg("--skill")
        .arg(dir.path().join("skill.md"))
        .arg("--gate-bundle")
        .arg(dir.path().join("gate.json"))
        .arg("--prompt")
        .arg(dir.path().join("prompt.md"))
        .arg("--output-schema")
        .arg(dir.path().join("schema.json"))
        .arg("--parent-packet-digest")
        .arg("a".repeat(64))
        .arg("--receipt")
        .arg(&receipt)
        .arg("--sessions-root")
        .arg(&sessions)
        .output()
        .expect("scalens runs");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--codex-bin"));
    assert!(!receipt.exists());
    assert!(!sessions.exists());
}

#[test]
fn models_without_codex_on_path_reports_catalog_unavailable() {
    let dir = TempDir::new().expect("temporary directory");
    let output = Command::new(SCALENS)
        .env("PATH", "")
        .args(["models", "status", "--json", "--manifest"])
        .arg(manifest())
        .arg("--bridge-state")
        .arg(dir.path())
        .output()
        .expect("scalens runs");
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).expect("models JSON");
    let codex = report["families"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["family"] == "luna")
        .expect("Luna row");
    assert_eq!(codex["host"]["status"], "unavailable");
    assert!(
        codex["host"]["detail"]
            .as_str()
            .unwrap()
            .contains("--codex-bin")
    );
}

#[test]
fn zero_wait_interval_with_timeout_returns_typed_error_immediately() {
    let dir = TempDir::new().expect("temporary directory");
    let started = Instant::now();
    let error = jobs::wait(
        dir.path(),
        "11111111-1111-4111-8111-111111111111",
        Duration::from_secs(5),
        Duration::ZERO,
        &mut |_| panic!("invalid interval must never pause"),
    )
    .expect_err("zero interval must be refused");
    assert_eq!(error.code, "job_wait_interval_invalid");
    assert!(error.message.contains("at least one second"));
    assert!(started.elapsed() < Duration::from_secs(1));
}

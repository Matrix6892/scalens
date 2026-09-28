use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};
use tempfile::tempdir;

const FROM: &str = "2026-09-25T10:00:00Z";
const TO: &str = "2026-09-25T11:00:00Z";

fn cost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scalens"))
        .arg("cost")
        .args(args)
        .output()
        .unwrap()
}

fn lines(path: &Path, values: &[Value]) {
    let text = values
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(path, format!("{text}\n")).unwrap();
}

fn assistant(at: &str, id: &str, model: &str, input: u64) -> Value {
    json!({
        "type": "assistant", "timestamp": at,
        "message": {
            "id": id, "model": model,
            "content": "SECRET-CONTENT",
            "usage": {
                "input_tokens": input,
                "output_tokens": 2,
                "cache_creation_input_tokens": 3,
                "cache_read_input_tokens": 4,
                "output_tokens_details": {"thinking_tokens": 1}
            }
        }
    })
}

fn rollout(
    at: &str,
    primary: Option<(f64, i64)>,
    secondary: Option<(f64, i64)>,
    input: u64,
) -> Value {
    fn window(value: Option<(f64, i64)>, minutes: u64) -> Value {
        value.map_or(Value::Null, |(percent, reset)| {
            json!({"used_percent": percent, "window_minutes": minutes, "resets_at": reset})
        })
    }
    json!({
        "type": "event_msg", "timestamp": at,
        "payload": {
            "type": "token_count",
            "rate_limits": {"primary": window(primary, 300), "secondary": window(secondary, 10080)},
            "info": {
                "last_token_usage": {
                    "input_tokens": input, "cached_input_tokens": 2,
                    "output_tokens": 3, "reasoning_output_tokens": 1
                },
                "total_token_usage": {"input_tokens": 99999}
            },
            "message": "SECRET-CONTENT"
        }
    })
}

fn codex_fixture(events: &[Value]) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let day = dir.path().join("2026/09/25");
    fs::create_dir_all(&day).unwrap();
    lines(&day.join("rollout-test.jsonl"), events);
    (dir, "2026/09/25/rollout-test.jsonl".into())
}

fn parsed(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("SECRET-CONTENT"));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn root_deduplicates_last_usage_groups_models_and_ignores_outside_lines() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("session.jsonl");
    lines(
        &file,
        &[
            assistant("2026-09-25T09:59:59Z", "early", "opus", 100),
            assistant(FROM, "same", "opus", 10),
            assistant(FROM, "same", "opus", 12),
            assistant(TO, "other", "fable", 7),
            assistant("2026-09-25T11:00:01Z", "late", "fable", 100),
        ],
    );
    let mut source = fs::read_to_string(&file).unwrap();
    source.push_str("{malformed SECRET-CONTENT\n");
    fs::write(&file, source).unwrap();
    let result = cost(&[
        "root",
        "--session",
        file.to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]);
    let report = parsed(&result);
    assert_eq!(report["assistant_turns"], 2);
    assert_eq!(report["skipped_lines"], 1);
    assert_eq!(report["models"]["opus"]["input_tokens"], 12);
    assert_eq!(report["models"]["fable"]["input_tokens"], 7);
    assert_eq!(report["total"]["input_tokens"], 19);
    assert_eq!(report["total"]["thinking_tokens"], 2);
}

#[test]
fn codex_reports_normal_delta_and_incremental_token_usage() {
    let (dir, _) = codex_fixture(&[
        rollout(
            "2026-09-25T09:50:00Z",
            Some((20.0, 100)),
            Some((40.0, 200)),
            9,
        ),
        rollout(FROM, Some((25.0, 100)), Some((41.0, 200)), 5),
        rollout(TO, Some((35.0, 100)), Some((46.0, 200)), 7),
        rollout("2026-09-25T11:01:00Z", Some((99.0, 100)), None, 100),
    ]);
    let result = cost(&[
        "codex",
        "--codex-sessions",
        dir.path().to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]);
    let report = parsed(&result);
    assert_eq!(report["primary"]["used_percent_before"], 25.0);
    assert_eq!(report["primary"]["used_percent_after"], 35.0);
    assert_eq!(report["primary"]["delta"], 10.0);
    assert_eq!(report["secondary"]["delta"], 5.0);
    assert_eq!(report["secondary"]["window_minutes"], 10080);
    assert_eq!(report["token_count"]["input_tokens"], 12);
    assert_eq!(report["token_count"]["cached_input_tokens"], 4);
}

#[test]
fn codex_marks_a_reset_and_missing_before_reading() {
    let (dir, _) = codex_fixture(&[
        rollout("2026-09-25T10:10:00Z", Some((70.0, 100)), None, 1),
        rollout("2026-09-25T10:40:00Z", Some((5.0, 200)), None, 1),
    ]);
    let result = cost(&[
        "codex",
        "--codex-sessions",
        dir.path().to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]);
    let report = parsed(&result);
    assert!(report["primary"]["delta"].is_null());
    assert_eq!(report["primary"]["reason"], "window_reset");
    assert_eq!(report["primary"]["note"], "no_reading_before_from");
    assert_eq!(report["primary"]["used_percent_before"], 70.0);
    assert_eq!(report["primary"]["used_percent_after"], 5.0);
}

#[test]
fn codex_window_dropped_by_newer_events_has_no_reading() {
    let (dir, _) = codex_fixture(&[
        rollout(
            "2026-09-25T09:00:00Z",
            Some((20.0, 100)),
            Some((9.0, 200)),
            1,
        ),
        rollout("2026-09-25T09:50:00Z", Some((25.0, 100)), None, 1),
        rollout(TO, Some((30.0, 100)), None, 1),
    ]);
    let result = cost(&[
        "codex",
        "--codex-sessions",
        dir.path().to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]);
    let report = parsed(&result);
    assert_eq!(report["primary"]["delta"], 5.0);
    assert!(report["secondary"]["used_percent_before"].is_null());
    assert!(report["secondary"]["used_percent_after"].is_null());
    assert!(report["secondary"]["delta"].is_null());
}

#[test]
fn invalid_intervals_exit_two() {
    for args in [
        vec![
            "root",
            "--session",
            "unused",
            "--from",
            "invalid",
            "--to",
            TO,
        ],
        vec!["codex", "--from", TO, "--to", FROM],
    ] {
        let result = cost(&args);
        assert_eq!(result.status.code(), Some(2));
        assert!(!result.stderr.is_empty());
    }
}

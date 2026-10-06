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
                }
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
    assert_eq!(report["primary"]["used_percent_before"], 20.0);
    assert_eq!(report["primary"]["used_percent_after"], 35.0);
    assert_eq!(report["primary"]["delta"], 15.0);
    assert_eq!(report["secondary"]["delta"], 6.0);
    assert_eq!(report["secondary"]["window_minutes"], 10080);
    assert_eq!(report["token_count"]["input_tokens"], 12);
    assert_eq!(report["token_count"]["cached_input_tokens"], 4);
    assert_eq!(report["primary"]["measurement_scope"], "account_wide");
    assert_eq!(report["primary"]["delta_unit"], "percentage_points");
    assert!(report["primary"]["task_attributable_delta"].is_null());
    assert_eq!(
        report["primary"]["observed_at_before"],
        "2026-09-25T09:50:00+00:00"
    );
    assert_eq!(
        report["primary"]["observed_at_after"],
        "2026-09-25T11:00:00+00:00"
    );
    assert_eq!(report["token_count_scope"], "all_scanned_codex_sessions");
    assert!(report["task_attributable_token_count"].is_null());
}

fn codex_report(events: &[Value]) -> Value {
    let (dir, _) = codex_fixture(events);
    parsed(&cost(&[
        "codex",
        "--codex-sessions",
        dir.path().to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]))
}

fn token_usage(input: u64) -> Value {
    json!({"input_tokens":input,"cached_input_tokens":0,"output_tokens":0,"reasoning_output_tokens":0})
}

fn token_event(at: &str, last: Option<Value>, total: Option<Value>) -> Value {
    json!({
        "type":"event_msg", "timestamp":at,
        "payload":{"type":"token_count", "info":{"last_token_usage":last,"total_token_usage":total}}
    })
}

#[test]
fn codex_cumulative_deltas_count_repeated_last_usage_once() {
    let report = codex_report(&[
        token_event("2026-09-25T09:50:00Z", None, Some(token_usage(100))),
        token_event(FROM, Some(token_usage(5)), Some(token_usage(105))),
        token_event(
            "2026-09-25T10:10:00Z",
            Some(token_usage(5)),
            Some(token_usage(105)),
        ),
        token_event(TO, Some(token_usage(7)), Some(token_usage(112))),
    ]);
    assert_eq!(report["token_count"]["input_tokens"], 12);
    assert_eq!(report["token_count"]["cached_input_tokens"], 0);
}

#[test]
fn codex_cumulative_only_readings_are_differences_not_summed_snapshots() {
    let report = codex_report(&[
        token_event("2026-09-25T09:50:00Z", None, Some(token_usage(100))),
        token_event(FROM, None, Some(token_usage(105))),
        token_event(TO, None, Some(token_usage(112))),
    ]);
    assert_eq!(report["token_count"]["input_tokens"], 12);
    let unknown = codex_report(&[token_event(FROM, None, Some(token_usage(105)))]);
    assert!(unknown["token_count"]["input_tokens"].is_null());
}

#[test]
fn codex_equal_last_only_calls_are_distinct_and_cumulative_gaps_do_not_double_count() {
    let last_only = codex_report(&[
        token_event(FROM, Some(token_usage(5)), None),
        token_event(TO, Some(token_usage(5)), None),
    ]);
    assert_eq!(last_only["token_count"]["input_tokens"], 10);
    let gap = codex_report(&[
        token_event("2026-09-25T09:50:00Z", None, Some(token_usage(100))),
        token_event(FROM, Some(token_usage(5)), None),
        token_event(TO, Some(token_usage(5)), Some(token_usage(110))),
    ]);
    assert_eq!(gap["token_count"]["input_tokens"], 10);
    let gap_before = codex_report(&[
        token_event("2026-09-25T09:40:00Z", None, Some(token_usage(100))),
        token_event("2026-09-25T09:50:00Z", Some(token_usage(5)), None),
        token_event(FROM, Some(token_usage(5)), Some(token_usage(110))),
    ]);
    assert_eq!(gap_before["token_count"]["input_tokens"], 5);
}

#[test]
fn codex_missing_malformed_decreasing_and_overflowing_fields_are_unknown() {
    for bad in [Value::Null, json!(-1), json!("5"), json!(1.5)] {
        let mut usage = token_usage(5);
        usage["input_tokens"] = bad;
        let report = codex_report(&[
            token_event(FROM, Some(token_usage(5)), None),
            token_event(TO, Some(usage), None),
        ]);
        assert!(report["token_count"]["input_tokens"].is_null());
        assert_eq!(report["token_count"]["cached_input_tokens"], 0);
    }
    let report = codex_report(&[
        token_event(FROM, Some(token_usage(u64::MAX)), None),
        token_event(TO, Some(token_usage(1)), None),
    ]);
    assert!(report["token_count"]["input_tokens"].is_null());
    let report = codex_report(&[
        token_event("2026-09-25T09:50:00Z", None, Some(token_usage(100))),
        token_event(FROM, Some(token_usage(5)), Some(token_usage(95))),
    ]);
    assert!(report["token_count"]["input_tokens"].is_null());
    let report = codex_report(&[token_event(FROM, Some(json!({"output_tokens":2})), None)]);
    assert!(report["token_count"]["input_tokens"].is_null());
    assert_eq!(report["token_count"]["output_tokens"], 2);
    for info in [Value::Null, json!("malformed")] {
        let mut event = token_event(TO, Some(token_usage(5)), None);
        event["payload"]["info"] = info;
        let report = codex_report(&[token_event(FROM, Some(token_usage(5)), None), event]);
        assert!(report["token_count"]["input_tokens"].is_null());
    }
}

#[test]
fn codex_cumulative_baselines_are_per_rollout() {
    let (dir, _) = codex_fixture(&[
        token_event("2026-09-25T09:50:00Z", None, Some(token_usage(100))),
        token_event(FROM, None, Some(token_usage(105))),
    ]);
    lines(
        &dir.path().join("2026/09/25/rollout-second.jsonl"),
        &[
            token_event("2026-09-25T09:50:00Z", None, Some(token_usage(1000))),
            token_event(TO, None, Some(token_usage(1007))),
        ],
    );
    let report = parsed(&cost(&[
        "codex",
        "--codex-sessions",
        dir.path().to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]));
    assert_eq!(report["token_count"]["input_tokens"], 12);
}

#[test]
fn quota_without_a_real_baseline_preserves_endpoints_but_not_delta() {
    let report = codex_report(&[
        rollout(FROM, Some((20.0, 100)), None, 1),
        rollout(TO, Some((25.0, 100)), None, 1),
    ]);
    assert_eq!(report["primary"]["used_percent_before"], 20.0);
    assert_eq!(report["primary"]["used_percent_after"], 25.0);
    assert!(report["primary"]["delta"].is_null());
    assert_eq!(report["primary"]["reason"], "no_reading_before_from");
    let stale = codex_report(&[rollout("2026-09-25T09:50:00Z", Some((20.0, 100)), None, 1)]);
    assert!(stale["primary"]["delta"].is_null());
    assert_eq!(stale["primary"]["reason"], "no_reading_in_interval");
}

#[test]
fn quota_unknown_reset_duration_invalid_or_decreasing_usage_has_no_delta() {
    for (key, bad, reason) in [
        ("resets_at", Value::Null, "unknown_reset_identity"),
        ("resets_at", json!("100"), "unknown_reset_identity"),
        ("window_minutes", Value::Null, "unknown_window_duration"),
        ("window_minutes", json!(0), "unknown_window_duration"),
        ("window_minutes", json!(600), "window_duration_changed"),
        ("used_percent", json!(-1), "invalid_usage"),
        ("used_percent", json!(101), "invalid_usage"),
        ("used_percent", json!(19), "utilization_decreased"),
    ] {
        let before = rollout("2026-09-25T09:50:00Z", Some((20.0, 100)), None, 1);
        let mut after = rollout(TO, Some((25.0, 100)), None, 1);
        after["payload"]["rate_limits"]["primary"][key] = bad;
        let report = codex_report(&[before, after]);
        assert_eq!(report["primary"]["used_percent_before"], 20.0);
        assert!(report["primary"]["delta"].is_null(), "{key}: {report}");
        assert_eq!(report["primary"]["reason"], reason);
        if key != "used_percent" {
            assert_eq!(report["primary"]["used_percent_after"], 25.0);
        }
    }
}

#[test]
fn root_missing_malformed_and_overflowing_fields_remain_unknown() {
    for bad in [Value::Null, json!("4"), json!(-1)] {
        let dir = tempdir().unwrap();
        let file = dir.path().join("session.jsonl");
        let mut second = assistant(TO, "second", "opus", 5);
        second["message"]["usage"]["input_tokens"] = bad;
        lines(&file, &[assistant(FROM, "first", "opus", 5), second]);
        let report = parsed(&cost(&[
            "root",
            "--session",
            file.to_str().unwrap(),
            "--from",
            FROM,
            "--to",
            TO,
            "--json",
        ]));
        assert!(report["total"]["input_tokens"].is_null());
        assert!(report["models"]["opus"]["input_tokens"].is_null());
        assert_eq!(report["total"]["output_tokens"], 4);
    }
    let dir = tempdir().unwrap();
    let file = dir.path().join("session.jsonl");
    lines(
        &file,
        &[
            assistant(FROM, "first", "opus", u64::MAX),
            assistant(TO, "second", "opus", 1),
        ],
    );
    let report = parsed(&cost(&[
        "root",
        "--session",
        file.to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]));
    assert!(report["total"]["input_tokens"].is_null());
    let mut missing = assistant(TO, "second", "opus", 5);
    missing["message"].as_object_mut().unwrap().remove("usage");
    lines(&file, &[assistant(FROM, "first", "opus", 5), missing]);
    let report = parsed(&cost(&[
        "root",
        "--session",
        file.to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]));
    assert_eq!(report["assistant_turns"], 2);
    assert!(report["total"]["input_tokens"].is_null());
    lines(&file, &[]);
    let report = parsed(&cost(&[
        "root",
        "--session",
        file.to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]));
    assert!(report["total"]["input_tokens"].is_null());
    lines(&file, &[assistant(FROM, "zero", "opus", 0)]);
    let report = parsed(&cost(&[
        "root",
        "--session",
        file.to_str().unwrap(),
        "--from",
        FROM,
        "--to",
        TO,
        "--json",
    ]));
    assert_eq!(report["total"]["input_tokens"], 0);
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

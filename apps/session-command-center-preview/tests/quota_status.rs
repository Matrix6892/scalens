use std::fs;
use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use session_command_center_preview::opus::claude::{
    ExtraUsage, SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::quota::{self, Status};
use tempfile::TempDir;

fn instant() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-09-25T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn usage(used: f64) -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization: used,
        resets_at: Some("2026-09-25T04:00:00+00:00".into()),
    };
    SubscriptionUsageSnapshot {
        checked_at: instant().to_rfc3339(),
        source: "Bearer sk-secret-should-never-appear".into(),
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
        maximum_relevant_utilization: used,
    }
}

fn rollout(root: &Path, day: &str, name: &str, observed: DateTime<Utc>, used: f64) {
    let dir = root.join(format!("2026/09/{day}"));
    fs::create_dir_all(&dir).unwrap();
    let event = json!({
        "timestamp": observed.to_rfc3339(),
        "type": "event_msg",
        "payload": {"type": "token_count", "rate_limits": {
            "primary": {"used_percent": used, "window_minutes": 300, "resets_at": 1790312400},
            "secondary": {"used_percent": 20.0, "window_minutes": 10080, "resets_at": 1790917200},
            "credits": {"has_credits": true, "balance": "5.00"}
        }}
    });
    let mut earlier = event.clone();
    earlier["payload"]["rate_limits"]["primary"]["used_percent"] = json!(used + 10.0);
    fs::write(
        dir.join(name),
        format!(
            "{}\n{}\n{}\n",
            json!({"timestamp": observed.to_rfc3339(), "type": "other"}),
            earlier,
            event
        ),
    )
    .unwrap();
}

fn codex<'a>(report: &'a quota::Report, window: &str) -> &'a quota::Row {
    report
        .rows
        .iter()
        .find(|row| row.subscription == "codex" && row.window == window)
        .unwrap()
}

#[test]
fn newest_rollout_and_last_rate_limit_event_win() {
    let dir = TempDir::new().unwrap();
    rollout(
        dir.path(),
        "23",
        "rollout-old.jsonl",
        instant() - TimeDelta::hours(1),
        95.0,
    );
    rollout(
        dir.path(),
        "25",
        "rollout-new.jsonl",
        instant() - TimeDelta::minutes(5),
        12.0,
    );
    let report = quota::from_readings(instant(), Ok(usage(80.0)), dir.path());
    let five = codex(&report, "five_hour");
    assert_eq!(five.used_percent, Some(12.0));
    assert_eq!(five.status, Status::Ok);
    assert_eq!(five.credits_available, Some(true));
    assert_eq!(five.resets_at.as_deref(), Some("2026-09-25T05:00:00Z"));
    assert_eq!(codex(&report, "weekly").used_percent, Some(20.0));
}

#[test]
fn a_long_session_from_an_earlier_day_wins_when_written_last() {
    let dir = TempDir::new().unwrap();
    rollout(
        dir.path(),
        "23",
        "rollout-long.jsonl",
        instant() - TimeDelta::minutes(1),
        40.0,
    );
    rollout(
        dir.path(),
        "25",
        "rollout-short.jsonl",
        instant() - TimeDelta::minutes(30),
        12.0,
    );
    let set = |day: &str, name: &str, age: std::time::Duration| {
        fs::File::options()
            .write(true)
            .open(dir.path().join(format!("2026/09/{day}/{name}")))
            .unwrap()
            .set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    };
    set(
        "23",
        "rollout-long.jsonl",
        std::time::Duration::from_secs(60),
    );
    set(
        "25",
        "rollout-short.jsonl",
        std::time::Duration::from_secs(1800),
    );
    let report = quota::from_readings(instant(), Ok(usage(12.0)), dir.path());
    assert_eq!(codex(&report, "five_hour").used_percent, Some(40.0));
}

#[test]
fn stale_codex_reading_is_unknown() {
    let dir = TempDir::new().unwrap();
    rollout(
        dir.path(),
        "24",
        "rollout-stale.jsonl",
        instant() - TimeDelta::hours(7),
        95.0,
    );
    let report = quota::from_readings(instant(), Ok(usage(12.0)), dir.path());
    let five = codex(&report, "five_hour");
    assert_eq!(five.status, Status::Unknown);
    assert_eq!(five.reason.as_deref(), Some("stale"));
    assert_eq!(five.used_percent, None);
}

#[test]
fn claude_thresholds_order_text_summary_and_json_shape() {
    let dir = TempDir::new().unwrap();
    rollout(dir.path(), "25", "rollout-new.jsonl", instant(), 60.0);
    for (used, expected) in [
        (12.0, Status::Ok),
        (80.0, Status::Low),
        (95.0, Status::Exhausted),
    ] {
        let report = quota::from_readings(instant(), Ok(usage(used)), dir.path());
        assert_eq!(
            report
                .rows
                .iter()
                .find(|row| row.subscription == "claude-max" && row.window == "five_hour")
                .unwrap()
                .status,
            expected
        );
        let serialized = serde_json::to_value(&report).unwrap();
        assert_eq!(serialized["schema_version"], 1);
        assert!(serialized["generated_at"].as_str().is_some());
        assert!(
            serialized["rows"]
                .as_array()
                .is_some_and(|rows| rows.len() >= 5)
        );
        assert!(serialized["rows"][0]["status"].as_str().is_some());
        let text = quota::text(&report);
        assert_eq!(text.lines().count(), report.rows.len() + 1);
        if used == 95.0 {
            assert!(text.lines().next().unwrap().contains("claude-max"));
            assert_eq!(quota::health(&report), "red");
            assert!(
                text.lines()
                    .last()
                    .unwrap()
                    .contains("most headroom: codex")
            );
        }
        if used == 12.0 {
            assert!(
                text.lines()
                    .last()
                    .unwrap()
                    .contains("most headroom: claude-max")
            );
        }
    }
}

#[test]
fn typed_claude_errors_and_secret_strings_never_escape() {
    let dir = TempDir::new().unwrap();
    let error = BridgeError::new(
        "subscription_auth_expired",
        "Bearer sk-secret",
        "Bearer sk-secret",
    );
    for report in [
        quota::from_readings(instant(), Err(error), dir.path()),
        quota::from_readings(instant(), Ok(usage(12.0)), dir.path()),
    ] {
        let value: Value = serde_json::to_value(&report).unwrap();
        let json = value.to_string();
        let text = quota::text(&report);
        for output in [json, text] {
            assert!(!output.contains("sk-"));
            assert!(!output.contains("Bearer"));
        }
    }
}

#[test]
fn status_thresholds_are_inclusive_at_75_and_90() {
    let dir = TempDir::new().unwrap();
    for (used, expected) in [
        (74.9, Status::Ok),
        (75.0, Status::Low),
        (89.9, Status::Low),
        (90.0, Status::Exhausted),
    ] {
        let report = quota::from_readings(instant(), Ok(usage(used)), dir.path());
        let row = report
            .rows
            .iter()
            .find(|row| row.subscription == "claude-max" && row.window == "five_hour")
            .unwrap();
        assert_eq!(row.status, expected, "{used}");
    }
}

#[test]
fn a_reading_just_under_six_hours_old_is_fresh() {
    let dir = TempDir::new().unwrap();
    rollout(
        dir.path(),
        "24",
        "rollout-edge.jsonl",
        instant() - TimeDelta::hours(6) + TimeDelta::minutes(1),
        30.0,
    );
    let report = quota::from_readings(instant(), Ok(usage(12.0)), dir.path());
    assert_eq!(codex(&report, "five_hour").status, Status::Ok);
}

#[test]
fn only_the_three_newest_day_directories_are_searched() {
    let dir = TempDir::new().unwrap();
    rollout(
        dir.path(),
        "25",
        "rollout-new.jsonl",
        instant() - TimeDelta::minutes(30),
        12.0,
    );
    for day in ["22", "23"] {
        fs::create_dir_all(dir.path().join(format!("2026/09/{day}"))).unwrap();
    }
    // Written last, but its day directory is outside the three newest.
    std::thread::sleep(std::time::Duration::from_millis(20));
    rollout(
        dir.path(),
        "21",
        "rollout-ancient.jsonl",
        instant() - TimeDelta::minutes(1),
        99.0,
    );
    let report = quota::from_readings(instant(), Ok(usage(12.0)), dir.path());
    assert_eq!(codex(&report, "five_hour").used_percent, Some(12.0));
}

fn headroom_row(subscription: &str, window: &str, used: Option<f64>, status: Status) -> quota::Row {
    quota::Row {
        subscription: subscription.to_owned(),
        window: window.to_owned(),
        used_percent: used,
        resets_at: None,
        observed_at: None,
        source: "fixture",
        status,
        reason: None,
        credits_available: None,
    }
}

fn headroom_report(rows: Vec<quota::Row>) -> quota::Report {
    quota::Report {
        schema_version: 1,
        generated_at: instant().to_rfc3339(),
        rows,
    }
}

#[test]
fn unknown_window_disqualifies_the_subscription_in_either_row_order() {
    let known = headroom_row("partial", "five_hour", Some(1.0), Status::Ok);
    let unknown = headroom_row("partial", "weekly", None, Status::Unknown);
    for mut rows in [vec![known.clone(), unknown.clone()], vec![unknown, known]] {
        rows.extend([
            headroom_row("complete", "five_hour", Some(20.0), Status::Ok),
            headroom_row("complete", "weekly", Some(30.0), Status::Ok),
        ]);
        let report = headroom_report(rows);
        assert_eq!(quota::most_headroom(&report), Some("complete"));
        assert_eq!(
            quota::text(&report).lines().last(),
            Some("most headroom: complete")
        );
    }
}

#[test]
fn no_complete_subscription_has_no_headroom_recommendation() {
    let report = headroom_report(vec![
        headroom_row("unknown", "weekly", None, Status::Unknown),
        headroom_row("partial", "five_hour", Some(1.0), Status::Ok),
        headroom_row("partial", "weekly", None, Status::Unknown),
    ]);
    assert_eq!(quota::most_headroom(&report), None);
    assert_eq!(quota::most_headroom(&headroom_report(vec![])), None);
}

#[test]
fn inconsistent_or_invalid_public_rows_cannot_win_headroom() {
    for (used, status) in [
        (None, Status::Ok),
        (Some(1.0), Status::Unknown),
        (Some(1.0), Status::Low),
        (Some(f64::NAN), Status::Ok),
        (Some(f64::INFINITY), Status::Exhausted),
        (Some(f64::NEG_INFINITY), Status::Ok),
        (Some(-1.0), Status::Ok),
        (Some(101.0), Status::Exhausted),
    ] {
        let report = headroom_report(vec![
            headroom_row("invalid", "five_hour", Some(0.0), Status::Ok),
            headroom_row("invalid", "weekly", used, status),
            headroom_row("complete", "five_hour", Some(30.0), Status::Ok),
        ]);
        assert_eq!(
            quota::most_headroom(&report),
            Some("complete"),
            "{used:?}/{status:?}"
        );
    }
}

#[test]
fn complete_subscriptions_compare_their_most_used_window() {
    let report = headroom_report(vec![
        headroom_row("bursty", "five_hour", Some(0.0), Status::Ok),
        headroom_row("bursty", "weekly", Some(100.0), Status::Exhausted),
        headroom_row("steady", "five_hour", Some(30.0), Status::Ok),
        headroom_row("steady", "weekly", Some(20.0), Status::Ok),
    ]);
    assert_eq!(quota::most_headroom(&report), Some("steady"));
    assert_eq!(
        quota::most_headroom(&headroom_report(vec![headroom_row(
            "empty",
            "weekly",
            Some(0.0),
            Status::Ok
        ),])),
        Some("empty")
    );
}

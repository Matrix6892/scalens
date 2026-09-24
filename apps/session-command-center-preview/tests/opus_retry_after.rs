//! Deterministic retry time contract checks for quota refusals.

use std::collections::BTreeMap;

use chrono::DateTime;
use serde_json::Value;
use session_command_center_preview::opus::claude::{
    ExtraUsage, SubscriptionUsageSnapshot, UsageWindow, assert_quota_available,
};

fn window(utilization: f64, resets_at: Option<&str>) -> UsageWindow {
    UsageWindow {
        utilization,
        resets_at: resets_at.map(str::to_owned),
    }
}

fn usage() -> SubscriptionUsageSnapshot {
    SubscriptionUsageSnapshot {
        checked_at: "2026-09-24T12:00:00Z".into(),
        source: "test".into(),
        billing_mode: "claude.ai_subscription".into(),
        subscription_type: "max".into(),
        subscription_confirmed: true,
        five_hour: window(0.0, None),
        seven_day: window(0.0, None),
        seven_day_opus: None,
        seven_day_models: BTreeMap::new(),
        extra_usage: ExtraUsage {
            enabled: false,
            utilization: None,
            monthly_limit: None,
            used_credits: None,
        },
        maximum_relevant_utilization: 0.0,
    }
}

fn quota_details(usage: &SubscriptionUsageSnapshot, heavy: bool) -> serde_json::Map<String, Value> {
    let error = assert_quota_available(usage, heavy).unwrap_err();
    assert_eq!(error.code, "subscription_quota_reserve");
    error.details.expect("quota refusal details")
}

#[test]
fn latest_blocking_reset_wins_with_offsets_and_ignores_later_safe_window() {
    let mut usage = usage();
    usage.five_hour = window(90.0, Some("2026-09-24T19:00:00+02:00"));
    usage.seven_day = window(93.0, Some("2026-09-24T18:30:00-01:00"));
    usage.seven_day_opus = Some(window(89.0, Some("2026-10-30T00:00:00Z")));
    usage.maximum_relevant_utilization = 93.0;

    let details = quota_details(&usage, false);
    assert_eq!(details["retry_after"], "2026-09-24T19:30:00Z");
    assert_eq!(details["threshold_percent"], 90.0);
    assert_eq!(details["seven_day_opus_percent"], 89.0);
    assert!(DateTime::parse_from_rfc3339(details["retry_after"].as_str().unwrap()).is_ok());
}

#[test]
fn any_unknown_blocking_reset_omits_retry_after() {
    for unknown in [Some("Sep 28 at 5pm (Europe/Moscow)"), None] {
        let mut usage = usage();
        usage.five_hour = window(90.0, Some("2026-09-24T18:00:00Z"));
        usage.seven_day = window(91.0, unknown);
        usage.maximum_relevant_utilization = 91.0;

        let details = quota_details(&usage, false);
        assert!(!details.contains_key("retry_after"));
    }
}

#[test]
fn weekly_model_window_participates_in_latest_reset() {
    let mut usage = usage();
    usage.five_hour = window(76.0, Some("2026-09-24T18:00:00Z"));
    usage.seven_day_models.insert(
        "fable".into(),
        window(81.0, Some("2026-09-25T01:00:00+03:00")),
    );
    usage.maximum_relevant_utilization = 81.0;

    let details = quota_details(&usage, true);
    assert_eq!(details["retry_after"], "2026-09-24T22:00:00Z");
}

//! F3: one shared provider pause after an HTTP 429.
//!
//! A controlled provider runs through the real execution application, so its
//! preflight and call counts show whether anything reached Claude.ai. A 429
//! from the usage preflight or from the task call starts a durable pause in
//! the bridge state directory; every later request inside it is refused
//! before any provider operation, and the first request after it is the single
//! recovery probe. The controlled provider is test evidence, never live route
//! qualification.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::cooldown::{self, COOLDOWN_FILE, ProviderCooldown};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::profile::ProfileStore;
use tempfile::TempDir;

const MODEL: &str = "claude-opus-5-5";

#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    call: Rc<Cell<u32>>,
}

impl Calls {
    fn observed(&self) -> (u32, u32) {
        (self.preflight.get(), self.call.get())
    }
}

/// What each controlled provider operation answers.
#[derive(Clone)]
enum Answer {
    Ok,
    Fail(BridgeError),
}

struct Controlled {
    calls: Calls,
    preflight: Answer,
    call: Answer,
}

fn usage() -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization: 12.5,
        resets_at: None,
    };
    SubscriptionUsageSnapshot {
        checked_at: chrono::Utc::now().to_rfc3339(),
        source: "controlled-test-provider".into(),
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
        maximum_relevant_utilization: 12.5,
    }
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        if let Answer::Fail(error) = &self.preflight {
            return Err(error.clone());
        }
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "2.1.280 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: MODEL.into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: usage(),
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.call.set(self.calls.call.get() + 1);
        if let Answer::Fail(error) = &self.call {
            return Err(error.clone());
        }
        Ok(ClaudeResponse {
            result: "Controlled delivery.".into(),
            session_id: request.session_id.clone(),
            actual_models: vec![request.model.clone()],
            model_usage: Map::new(),
            duration_ms: Some(1200.0),
            duration_api_ms: Some(900.0),
            total_cost_usd_estimate: Some(0.12),
            usage: json!({"input_tokens": 41, "output_tokens": 19})
                .as_object()
                .cloned()
                .unwrap_or_default(),
            subscription_usage: preflight.subscription_usage.clone(),
            subagent_count: 0,
            max_concurrent_subagents: 0,
            permission_denial_count: 0,
        })
    }
}

fn execute(
    state: &Path,
    calls: &Calls,
    preflight: Answer,
    call: Answer,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        preflight,
        call,
    };
    let arguments = json!({"task": "Summarize the controlled fixture.", "model": MODEL});
    ExecutionService::with_provider(store, provider).execute(arguments.as_object().expect("object"))
}

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn usage_rate_limited(retry_after: Option<&str>) -> BridgeError {
    BridgeError::with_detail_values(
        "subscription_usage_rate_limited",
        "Claude.ai rate limited the subscription usage check (HTTP 429).",
        "Wait.",
        [("retry_after", json!(retry_after))],
    )
}

fn call_failed(rate_limited: bool) -> BridgeError {
    BridgeError::with_detail_values(
        "claude_request_failed",
        if rate_limited {
            "API Error: 429 rate_limit_error"
        } else {
            "API Error: 500 internal"
        },
        "Inspect.",
        [
            ("exit_code", json!(1)),
            ("rate_limited", json!(rate_limited)),
        ],
    )
}

fn stored(state: &Path) -> ProviderCooldown {
    serde_json::from_slice(&fs::read(state.join(COOLDOWN_FILE)).expect("pause file"))
        .expect("pause record")
}

/// Move the stored pause into the past, as the passage of time would.
fn expire(state: &Path) {
    let mut record = stored(state);
    record.until = chrono::Utc::now() - chrono::TimeDelta::seconds(1);
    fs::write(
        state.join(COOLDOWN_FILE),
        serde_json::to_vec(&record).expect("json"),
    )
    .expect("expired pause");
}

#[test]
fn a_usage_429_pauses_every_later_request_before_any_provider_operation() {
    let state = temporary();
    let calls = Calls::default();

    let first = execute(
        state.path(),
        &calls,
        Answer::Fail(usage_rate_limited(Some("60"))),
        Answer::Ok,
    )
    .expect_err("rate limited preflight");
    assert_eq!(first.code, "subscription_usage_rate_limited");
    let details = first.details.expect("pause details");
    assert_eq!(details["cooldown_consecutive"], json!(1));
    assert!(details.contains_key("cooldown_until"));
    let pause = stored(state.path());
    assert_eq!((pause.consecutive, pause.cooldown_seconds), (1, 60));
    assert_eq!(calls.observed(), (1, 0));

    // Two more requests during the pause reach no provider operation at all,
    // even though the provider would now answer normally.
    for _ in 0..2 {
        let refused = execute(state.path(), &calls, Answer::Ok, Answer::Ok).expect_err("paused");
        assert_eq!(refused.code, "provider_cooldown_active");
        assert_eq!(refused.details.expect("details")["consecutive"], json!(1));
    }
    assert_eq!(calls.observed(), (1, 0));
    assert_eq!(
        stored(state.path()),
        pause,
        "a refusal never extends the pause"
    );
}

#[test]
fn the_first_request_after_the_pause_is_one_probe_and_success_clears_it() {
    let state = temporary();
    let calls = Calls::default();
    execute(
        state.path(),
        &calls,
        Answer::Fail(usage_rate_limited(None)),
        Answer::Ok,
    )
    .expect_err("rate limited preflight");
    expire(state.path());

    execute(state.path(), &calls, Answer::Ok, Answer::Ok).expect("the probe delivers");
    assert_eq!(calls.observed(), (2, 1));
    assert!(
        !state.path().join(COOLDOWN_FILE).exists(),
        "success clears the pause"
    );
}

#[test]
fn a_probe_that_is_rate_limited_again_pauses_longer() {
    let state = temporary();
    let calls = Calls::default();
    execute(
        state.path(),
        &calls,
        Answer::Fail(usage_rate_limited(None)),
        Answer::Ok,
    )
    .expect_err("first 429");
    assert_eq!(stored(state.path()).cooldown_seconds, 120);
    expire(state.path());

    execute(
        state.path(),
        &calls,
        Answer::Fail(usage_rate_limited(None)),
        Answer::Ok,
    )
    .expect_err("second 429");
    let pause = stored(state.path());
    assert_eq!((pause.consecutive, pause.cooldown_seconds), (2, 240));
    assert_eq!(calls.observed(), (2, 0));
}

#[test]
fn a_rate_limited_task_call_pauses_and_other_call_failures_do_not() {
    let state = temporary();
    let calls = Calls::default();
    let other = execute(
        state.path(),
        &calls,
        Answer::Ok,
        Answer::Fail(call_failed(false)),
    )
    .expect_err("ordinary failure");
    assert_eq!(other.code, "claude_request_failed");
    assert!(!state.path().join(COOLDOWN_FILE).exists());

    let limited = execute(
        state.path(),
        &calls,
        Answer::Ok,
        Answer::Fail(call_failed(true)),
    )
    .expect_err("rate limited call");
    assert_eq!(
        limited.code, "claude_request_failed",
        "the public code is unchanged"
    );
    assert_eq!(
        limited.details.expect("details")["cooldown_consecutive"],
        json!(1)
    );
    assert_eq!(stored(state.path()).reason, "claude_request_failed");
    assert_eq!(calls.observed(), (2, 2));

    let refused = execute(state.path(), &calls, Answer::Ok, Answer::Ok).expect_err("paused");
    assert_eq!(refused.code, "provider_cooldown_active");
    assert_eq!(calls.observed(), (2, 2));
}

#[test]
fn unknown_pause_state_fails_closed_before_any_provider_operation() {
    let state = temporary();
    let calls = Calls::default();
    fs::write(state.path().join(COOLDOWN_FILE), b"{\"schema_version\":9}").expect("corrupt");
    let refused = execute(state.path(), &calls, Answer::Ok, Answer::Ok).expect_err("unknown");
    assert_eq!(refused.code, "provider_cooldown_unreadable");
    assert_eq!(calls.observed(), (0, 0));
    assert_eq!(
        fs::read(state.path().join(COOLDOWN_FILE)).expect("unchanged"),
        b"{\"schema_version\":9}"
    );
}

#[test]
fn the_task_failure_classifier_separates_rate_limits_from_quota_and_auth() {
    use session_command_center_preview::opus::claude::is_rate_limit_message;
    assert!(is_rate_limit_message(
        "API Error: 429 {\"type\":\"rate_limit_error\"}"
    ));
    assert!(is_rate_limit_message("Rate limit reached, retry later"));
    assert!(!is_rate_limit_message(
        "Claude usage limit reached; resets at 5pm"
    ));
    assert!(!is_rate_limit_message("session 14290 failed"));
    // The recorded pause is the one cooldown module rule, not a second one.
    assert_eq!(cooldown::cooldown_seconds(Some("5"), 1), 30);
}

// ------------------------------------------------ Root hidden oracle (C) --

fn root_rfc3339_z(value: &Value) -> chrono::DateTime<chrono::Utc> {
    let text = value
        .as_str()
        .unwrap_or_else(|| panic!("retry_after is {value}"));
    assert!(text.ends_with('Z'), "{text}");
    chrono::DateTime::parse_from_rfc3339(text)
        .unwrap_or_else(|_| panic!("{text} is not RFC3339"))
        .with_timezone(&chrono::Utc)
}

fn root_window(utilization: f64, resets_at: Option<&str>) -> UsageWindow {
    UsageWindow {
        utilization,
        resets_at: resets_at.map(str::to_owned),
    }
}

fn root_usage(
    five_hour: UsageWindow,
    seven_day: UsageWindow,
    opus: Option<UsageWindow>,
    models: &[(&str, UsageWindow)],
) -> SubscriptionUsageSnapshot {
    let maximum = [
        Some(five_hour.utilization),
        Some(seven_day.utilization),
        opus.as_ref().map(|w| w.utilization),
    ]
    .into_iter()
    .flatten()
    .chain(models.iter().map(|(_, w)| w.utilization))
    .fold(0.0, f64::max);
    SubscriptionUsageSnapshot {
        checked_at: "2026-09-24T10:00:00Z".into(),
        source: "root-oracle".into(),
        billing_mode: "claude.ai_subscription".into(),
        subscription_type: "max".into(),
        subscription_confirmed: true,
        five_hour,
        seven_day,
        seven_day_opus: opus,
        seven_day_models: models
            .iter()
            .map(|(name, w)| ((*name).to_owned(), w.clone()))
            .collect(),
        extra_usage: ExtraUsage {
            enabled: false,
            utilization: None,
            monthly_limit: None,
            used_credits: None,
        },
        maximum_relevant_utilization: maximum,
    }
}

#[test]
fn root_oracle_quota_reserve_names_the_latest_known_reset_or_nothing() {
    use session_command_center_preview::opus::claude::assert_quota_available;
    let retry = |usage: &SubscriptionUsageSnapshot| {
        let error = assert_quota_available(usage, false).expect_err("reserve");
        assert_eq!(error.code, "subscription_quota_reserve");
        error.details.expect("details").get("retry_after").cloned()
    };
    // Two windows over 90%: the later reset wins, offsets normalize to Z.
    let usage = root_usage(
        root_window(95.0, Some("2026-09-24T15:00:00.123456+03:00")),
        root_window(91.0, Some("2026-09-28T14:00:00+00:00")),
        None,
        &[],
    );
    let at = root_rfc3339_z(&retry(&usage).expect("known"));
    assert_eq!(at.to_rfc3339(), "2026-09-28T14:00:00+00:00");
    // A fractional reset rounds up: the hint is never before the reset.
    let usage = root_usage(
        root_window(95.0, Some("2026-09-24T15:00:00.123456+03:00")),
        root_window(10.0, None),
        None,
        &[],
    );
    assert_eq!(retry(&usage), Some(json!("2026-09-24T12:00:01Z")));
    // A model window counts; an under-threshold later window does not.
    let usage = root_usage(
        root_window(20.0, Some("2030-01-01T00:00:00Z")),
        root_window(10.0, Some("2030-01-01T00:00:00Z")),
        None,
        &[("fable", root_window(93.0, Some("2026-09-27T09:30:00Z")))],
    );
    assert_eq!(
        root_rfc3339_z(&retry(&usage).expect("model window")).to_rfc3339(),
        "2026-09-27T09:30:00+00:00"
    );
    // Any over-threshold window with an unknown reset: no hint at all.
    for unknown in [None, Some("Sep 28 at 5pm (Europe/Moscow)")] {
        let usage = root_usage(
            root_window(95.0, Some("2026-09-24T15:00:00Z")),
            root_window(10.0, None),
            Some(root_window(92.0, unknown)),
            &[],
        );
        assert_eq!(retry(&usage), None, "{unknown:?}");
    }
    // Under the threshold nothing is refused.
    let usage = root_usage(root_window(10.0, None), root_window(10.0, None), None, &[]);
    assert!(assert_quota_available(&usage, false).is_ok());
}

#[test]
fn root_oracle_rate_limit_pause_is_the_retry_after_and_keeps_its_length() {
    for (header, seconds) in [
        (Some("120"), 120_u64),
        (Some("Wed, 21 Oct 2026 07:28:00 GMT"), 0),
        (Some("  "), 0),
        (None, 0),
    ] {
        let state = temporary();
        let calls = Calls::default();
        let error = execute(
            state.path(),
            &calls,
            Answer::Fail(BridgeError::with_detail_values(
                "subscription_usage_rate_limited",
                "HTTP 429",
                "Wait.",
                [("retry_after_header", json!(header))],
            )),
            Answer::Ok,
        )
        .expect_err("429");
        let details = error.details.expect("details");
        let pause = stored(state.path());
        if seconds > 0 {
            assert_eq!(pause.cooldown_seconds, seconds);
        } else {
            assert_eq!(pause.cooldown_seconds, cooldown::cooldown_seconds(None, 1));
        }
        assert_eq!(details["retry_after_header"], json!(header));
        let at = root_rfc3339_z(&details["retry_after"]);
        assert!(
            pause.until <= at && at < pause.until + chrono::TimeDelta::seconds(1),
            "{header:?}"
        );

        let refused = execute(state.path(), &calls, Answer::Ok, Answer::Ok).expect_err("paused");
        assert_eq!(refused.code, "provider_cooldown_active");
        let details = refused.details.expect("details");
        let at = root_rfc3339_z(&details["retry_after"]);
        assert!(pause.until <= at && at < pause.until + chrono::TimeDelta::seconds(1));
        assert_eq!(details["until"], json!(pause.until.to_rfc3339()));
    }
}

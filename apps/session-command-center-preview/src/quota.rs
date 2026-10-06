//! Read-only subscription quota view. Unknown sources stay visible without
//! guessing limits or reading provider credentials.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use serde_json::Value;
use walkdir::WalkDir;

use crate::opus::{claude, cooldown, error::BridgeError};

const CODEX_TAIL_BYTES: u64 = 2 * 1024 * 1024;
const NO_SOURCE: &str = "no zero-token usage source implemented";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Low,
    Exhausted,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub subscription: String,
    pub window: String,
    pub used_percent: Option<f64>,
    pub resets_at: Option<String>,
    pub observed_at: Option<String>,
    pub source: &'static str,
    pub status: Status,
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credits_available: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u8,
    pub generated_at: String,
    pub rows: Vec<Row>,
}

fn utc(value: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(value).ok().map(|time| {
        time.with_timezone(&Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    })
}

fn classify(used: Option<f64>) -> Status {
    match used.filter(|value| value.is_finite() && *value >= 0.0) {
        Some(value) if value >= 90.0 => Status::Exhausted,
        Some(value) if value >= 75.0 => Status::Low,
        Some(_) => Status::Ok,
        None => Status::Unknown,
    }
}

fn row(
    subscription: &str,
    window: String,
    used_percent: Option<f64>,
    resets_at: Option<String>,
    observed_at: Option<String>,
    reason: Option<String>,
    credits_available: Option<bool>,
) -> Row {
    let status = classify(used_percent);
    Row {
        subscription: subscription.to_owned(),
        window,
        used_percent: if status == Status::Unknown {
            None
        } else {
            used_percent
        },
        resets_at,
        observed_at,
        source: match subscription {
            "claude-max" => "claude_subscription_usage_endpoint",
            "codex" => "codex_rollout",
            _ => "unavailable",
        },
        status,
        reason: if status == Status::Unknown {
            Some(reason.unwrap_or_else(|| "invalid_usage".to_owned()))
        } else {
            None
        },
        credits_available,
    }
}

fn safe_code(code: &str) -> String {
    if !code.is_empty()
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    {
        code.to_owned()
    } else {
        "subscription_usage_unavailable".to_owned()
    }
}

fn claude_rows(
    result: Result<claude::SubscriptionUsageSnapshot, BridgeError>,
    now: DateTime<Utc>,
) -> Vec<Row> {
    match result {
        Ok(snapshot) => {
            let observed = utc(&snapshot.checked_at);
            let mut windows = vec![
                ("five_hour".to_owned(), snapshot.five_hour),
                ("seven_day".to_owned(), snapshot.seven_day),
            ];
            if let Some(opus) = snapshot.seven_day_opus {
                windows.push(("seven_day_opus".to_owned(), opus));
            }
            for (model, window) in snapshot.seven_day_models {
                if model
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
                {
                    windows.push((format!("seven_day_{model}"), window));
                }
            }
            windows
                .into_iter()
                .map(|(name, window)| {
                    let used = observed.as_ref().map(|_| window.utilization);
                    row(
                        "claude-max",
                        name,
                        used,
                        window.resets_at.as_deref().and_then(utc),
                        observed.clone(),
                        Some("invalid_observed_at".to_owned()),
                        None,
                    )
                })
                .collect()
        }
        Err(error) => ["five_hour", "seven_day", "seven_day_opus"]
            .into_iter()
            .map(|name| {
                row(
                    "claude-max",
                    name.to_owned(),
                    None,
                    None,
                    Some(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
                    Some(safe_code(&error.code)),
                    None,
                )
            })
            .collect(),
    }
}

fn newest_rollout(root: &Path) -> Option<PathBuf> {
    let mut days = WalkDir::new(root)
        .min_depth(3)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_dir())
        .map(|entry| entry.into_path())
        .collect::<Vec<_>>();
    days.sort_unstable_by(|left, right| right.cmp(left));
    // A long session keeps writing into the day directory where it started.
    days.into_iter()
        .take(3)
        .filter_map(|day| fs::read_dir(day).ok())
        .flat_map(|entries| {
            entries.filter_map(Result::ok).filter_map(|entry| {
                let name = entry.file_name();
                let name = name.to_str()?;
                if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                    return None;
                }
                let metadata = entry.metadata().ok()?;
                if !metadata.is_file() {
                    return None;
                }
                Some((metadata.modified().ok()?, entry.path()))
            })
        })
        .max_by(|left, right| left.cmp(right))
        .map(|(_, path)| path)
}

fn codex_rows(root: &Path, now: DateTime<Utc>) -> Vec<Row> {
    let Some(path) = newest_rollout(root) else {
        return unknown_codex("rollout_not_found", None);
    };
    let reading = (|| -> Option<(DateTime<Utc>, Value)> {
        let mut file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        let start = len.saturating_sub(CODEX_TAIL_BYTES);
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::new();
        file.take(CODEX_TAIL_BYTES).read_to_end(&mut bytes).ok()?;
        let tail = String::from_utf8_lossy(&bytes);
        let tail = if start == 0 {
            tail.as_ref()
        } else {
            tail.split_once('\n')?.1
        };
        let event = tail
            .lines()
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find_map(|event| {
                event
                    .get("payload")?
                    .get("rate_limits")?
                    .is_object()
                    .then_some(event)
            })?;
        let stamp = event.get("timestamp")?.as_str()?;
        let observed = DateTime::parse_from_rfc3339(stamp)
            .ok()?
            .with_timezone(&Utc);
        Some((observed, event["payload"]["rate_limits"].clone()))
    })();
    let Some((observed, limits)) = reading else {
        return unknown_codex("rate_limits_not_found", None);
    };
    let observed_at = Some(observed.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    if now.signed_duration_since(observed) > TimeDelta::hours(6) {
        return unknown_codex("stale", observed_at);
    }
    let credits = &limits["credits"];
    let credits_available = credits["has_credits"].as_bool().and_then(|has| {
        if !has {
            return Some(false);
        }
        let balance = credits["balance"]
            .as_str()
            .and_then(|text| text.parse::<f64>().ok())
            .or_else(|| credits["balance"].as_f64());
        balance
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| value > 0.0)
    });
    let mut rows = Vec::new();
    for name in ["primary", "secondary"] {
        let window = &limits[name];
        if !window.is_object() {
            continue;
        }
        let minutes = window["window_minutes"].as_u64();
        let label = match minutes {
            Some(300) => "five_hour".to_owned(),
            Some(10080) => "weekly".to_owned(),
            Some(value) => format!("{value}_minutes"),
            None => name.to_owned(),
        };
        let used = window["used_percent"].as_f64();
        let reset = window["resets_at"]
            .as_i64()
            .and_then(|seconds| DateTime::<Utc>::from_timestamp(seconds, 0))
            .map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        rows.push(row(
            "codex",
            label,
            used,
            reset,
            observed_at.clone(),
            Some("invalid_usage".to_owned()),
            credits_available,
        ));
    }
    if rows.is_empty() {
        unknown_codex("rate_limits_not_found", observed_at)
    } else {
        rows
    }
}

fn unknown_codex(reason: &str, observed_at: Option<String>) -> Vec<Row> {
    ["five_hour", "weekly"]
        .into_iter()
        .map(|window| {
            row(
                "codex",
                window.to_owned(),
                None,
                None,
                observed_at.clone(),
                Some(reason.to_owned()),
                None,
            )
        })
        .collect()
}

/// Pure assembly seam for tests: the Claude reading is injected, and Codex
/// reads only the supplied sessions directory.
pub fn from_readings(
    now: DateTime<Utc>,
    claude: Result<claude::SubscriptionUsageSnapshot, BridgeError>,
    codex_sessions: &Path,
) -> Report {
    let mut rows = claude_rows(claude, now);
    rows.extend(codex_rows(codex_sessions, now));
    for subscription in ["opencode-go", "openrouter"] {
        rows.push(row(
            subscription,
            "unknown".to_owned(),
            None,
            None,
            None,
            Some(NO_SOURCE.to_owned()),
            None,
        ));
    }
    rows.sort_by(|left, right| {
        fn rank(status: Status) -> u8 {
            match status {
                Status::Exhausted => 0,
                Status::Low => 1,
                Status::Unknown => 2,
                Status::Ok => 3,
            }
        }
        rank(left.status)
            .cmp(&rank(right.status))
            .then_with(|| {
                right
                    .used_percent
                    .unwrap_or(-1.0)
                    .total_cmp(&left.used_percent.unwrap_or(-1.0))
            })
            .then_with(|| left.subscription.cmp(&right.subscription))
            .then_with(|| left.window.cmp(&right.window))
    });
    Report {
        schema_version: 1,
        generated_at: now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        rows,
    }
}

/// The live view reads only a Codex rollout and the existing Claude usage
/// endpoint. An active bridge cooldown avoids another provider request.
pub fn status(codex_sessions: &Path, bridge_state: &Path) -> Report {
    let now = Utc::now();
    let claude = match cooldown::active_cooldown(bridge_state, now) {
        Ok(Some(record)) => Err(BridgeError::new(
            record.reason,
            "provider cooldown active",
            "Retry after the cooldown.",
        )),
        Ok(None) => claude::quota_subscription_usage(bridge_state),
        Err(_) => Err(BridgeError::new(
            "cooldown_state_unreadable",
            "provider cooldown unreadable",
            "Inspect bridge state.",
        )),
    };
    from_readings(now, claude, codex_sessions)
}

/// The doctor's view: Codex rollout files only, no network and no subprocess.
pub fn codex_status(codex_sessions: &Path) -> Report {
    let mut report = from_readings(
        Utc::now(),
        Err(BridgeError::new(
            "not_read",
            "not read",
            "Run quota status.",
        )),
        codex_sessions,
    );
    report.rows.retain(|row| row.subscription == "codex");
    report
}

pub fn default_codex_sessions() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex/sessions")
}

pub fn health(report: &Report) -> &'static str {
    if report
        .rows
        .iter()
        .any(|row| row.status == Status::Exhausted)
    {
        "red"
    } else if report
        .rows
        .iter()
        .any(|row| matches!(row.status, Status::Low | Status::Unknown))
    {
        "amber"
    } else {
        "green"
    }
}

pub fn most_headroom(report: &Report) -> Option<&str> {
    let mut subscriptions = std::collections::BTreeMap::<&str, Option<f64>>::new();
    for row in &report.rows {
        let used = row.used_percent.filter(|used| {
            used.is_finite()
                && (0.0..=100.0).contains(used)
                && row.status != Status::Unknown
                && row.status == classify(Some(*used))
        });
        // One unknown or inconsistent window disqualifies the subscription;
        // a later known window cannot turn missing headroom into a comparison.
        subscriptions
            .entry(&row.subscription)
            .and_modify(|maximum| *maximum = maximum.zip(used).map(|(a, b)| a.max(b)))
            .or_insert(used);
    }
    subscriptions
        .into_iter()
        .filter_map(|(name, maximum)| maximum.map(|used| (name, used)))
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(name, _)| name)
}

/// One short phrase per row, e.g. `weekly ok 31.0%`.
pub fn summary(report: &Report) -> String {
    report
        .rows
        .iter()
        .map(|row| {
            let used = row.used_percent.map_or_else(
                || row.reason.clone().unwrap_or_default(),
                |v| format!("{v:.1}%"),
            );
            format!(
                "{} {} {used}",
                row.window,
                format!("{:?}", row.status).to_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn text(report: &Report) -> String {
    let mut lines = Vec::new();
    for row in &report.rows {
        let used = row
            .used_percent
            .map_or_else(|| "?".to_owned(), |value| format!("{value:.1}%"));
        let reset = row.resets_at.as_deref().unwrap_or("?");
        let reason = row.reason.as_deref().unwrap_or("");
        let credits = row
            .credits_available
            .map_or_else(String::new, |value| format!(" credits_available={value}"));
        lines.push(format!(
            "{:<13} {:<20} {:<10} {:>6} reset={:<20} {}{}",
            row.subscription,
            row.window,
            format!("{:?}", row.status).to_lowercase(),
            used,
            reset,
            reason,
            credits
        ));
    }
    lines.push(format!(
        "most headroom: {}",
        most_headroom(report).unwrap_or("unknown")
    ));
    lines.join("\n")
}

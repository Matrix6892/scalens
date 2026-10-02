//! Read-only measurements from Claude transcripts and Codex rollout files.

use std::collections::BTreeMap;
use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::Serialize;
use serde_json::Value;
use walkdir::WalkDir;

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Files last modified this long before `from` are skipped: their readings are too old to matter.
const LOOKBACK_DAYS: u64 = 7;
const USAGE: &str = "usage: scalens cost root --session FILE --from RFC3339 --to RFC3339 [--json]\n       scalens cost codex --from RFC3339 --to RFC3339 [--codex-sessions DIR] [--json]";

#[derive(Clone, Copy, Serialize)]
struct ClaudeTokens {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    thinking_tokens: Option<u64>,
}

impl Default for ClaudeTokens {
    fn default() -> Self {
        Self {
            input_tokens: Some(0),
            output_tokens: Some(0),
            cache_creation_input_tokens: Some(0),
            cache_read_input_tokens: Some(0),
            thinking_tokens: Some(0),
        }
    }
}

impl ClaudeTokens {
    fn from_usage(usage: &Value) -> Self {
        Self {
            input_tokens: number(usage, "input_tokens"),
            output_tokens: number(usage, "output_tokens"),
            cache_creation_input_tokens: number(usage, "cache_creation_input_tokens"),
            cache_read_input_tokens: number(usage, "cache_read_input_tokens"),
            thinking_tokens: number(&usage["output_tokens_details"], "thinking_tokens"),
        }
    }

    fn add(&mut self, other: Self) {
        self.input_tokens = add(self.input_tokens, other.input_tokens);
        self.output_tokens = add(self.output_tokens, other.output_tokens);
        self.cache_creation_input_tokens = add(
            self.cache_creation_input_tokens,
            other.cache_creation_input_tokens,
        );
        self.cache_read_input_tokens =
            add(self.cache_read_input_tokens, other.cache_read_input_tokens);
        self.thinking_tokens = add(self.thinking_tokens, other.thinking_tokens);
    }
}

#[derive(Default, Serialize)]
struct ModelTotal {
    assistant_turns: usize,
    #[serde(flatten)]
    tokens: ClaudeTokens,
}

#[derive(Serialize)]
struct RootReport {
    from: String,
    to: String,
    assistant_turns: usize,
    skipped_lines: usize,
    models: BTreeMap<String, ModelTotal>,
    total: ClaudeTokens,
    token_count_note: &'static str,
}

#[derive(Serialize)]
struct CodexTokens {
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_output_tokens: Option<u64>,
}

/// One rollout's counter. Cumulative readings identify repeats; equal last-only
/// readings do not, so both distinct observations are counted. A gap's already
/// counted last-only usage is subtracted when a cumulative reading returns.
struct TokenCounter {
    sum: Option<u64>,
    cumulative: Option<u64>,
    accounted_since_cumulative: Option<u64>,
}

impl Default for TokenCounter {
    fn default() -> Self {
        Self {
            sum: Some(0),
            cumulative: None,
            accounted_since_cumulative: Some(0),
        }
    }
}

impl TokenCounter {
    fn observe(&mut self, total: Option<&Value>, last: &Value, key: &str, inside: bool) {
        let last = number(last, key);
        let delta = match total {
            Some(total) => {
                let current = number(total, key);
                let delta = match (current, self.cumulative) {
                    (Some(current), Some(previous)) => current
                        .checked_sub(previous)
                        .zip(self.accounted_since_cumulative)
                        .and_then(|(delta, accounted)| delta.checked_sub(accounted)),
                    (Some(_), None) => last,
                    _ => None,
                };
                self.cumulative = current;
                self.accounted_since_cumulative = Some(0);
                delta
            }
            None => {
                if self.cumulative.is_some() {
                    self.accounted_since_cumulative = add(self.accounted_since_cumulative, last);
                }
                last
            }
        };
        if inside {
            self.sum = add(self.sum, delta);
        }
    }
}

#[derive(Clone)]
struct WindowReading {
    at: DateTime<Utc>,
    /// `None` when the event's `rate_limits` no longer carries this window.
    value: Option<WindowValue>,
}

#[derive(Clone)]
struct WindowValue {
    used_percent: Option<f64>,
    window_minutes: Option<u64>,
    resets_at: Option<i64>,
}

#[derive(Default)]
struct WindowSamples {
    before: Option<WindowReading>,
    after: Option<WindowReading>,
    first_inside: Option<WindowReading>,
}

impl WindowSamples {
    fn observe(&mut self, reading: WindowReading, from: DateTime<Utc>, to: DateTime<Utc>) {
        if reading.at < from && self.before.as_ref().is_none_or(|old| old.at <= reading.at) {
            self.before = Some(reading.clone());
        }
        if reading.at <= to && self.after.as_ref().is_none_or(|old| old.at <= reading.at) {
            self.after = Some(reading.clone());
        }
        if reading.at >= from
            && reading.at <= to
            && self
                .first_inside
                .as_ref()
                .is_none_or(|old| old.at > reading.at)
        {
            self.first_inside = Some(reading);
        }
    }

    fn report(self) -> WindowReport {
        let missing_before = self.before.is_none();
        let no_inside = self.first_inside.is_none();
        let before = self.before.or(self.first_inside);
        let after = self.after;
        let before_value = before.as_ref().and_then(|reading| reading.value.as_ref());
        let after_value = after.as_ref().and_then(|reading| reading.value.as_ref());
        let window_minutes = after_value
            .and_then(|value| value.window_minutes)
            .or_else(|| before_value.and_then(|value| value.window_minutes));
        let used_percent_before = before_value.and_then(|value| value.used_percent);
        let used_percent_after = after_value.and_then(|value| value.used_percent);
        let (delta, reason) = match (before_value, after_value) {
            (Some(a), Some(b)) => match (
                a.used_percent.zip(b.used_percent),
                a.window_minutes.zip(b.window_minutes),
                a.resets_at.zip(b.resets_at),
            ) {
                (None, _, _) => (None, Some("invalid_usage")),
                (_, None, _) => (None, Some("unknown_window_duration")),
                (_, _, None) => (None, Some("unknown_reset_identity")),
                (_, _, Some((a, b))) if a != b => (None, Some("window_reset")),
                (_, Some((a, b)), _) if a != b => (None, Some("window_duration_changed")),
                _ if missing_before => (None, Some("no_reading_before_from")),
                _ if no_inside => (None, Some("no_reading_in_interval")),
                (Some((a, b)), _, _) if b < a => (None, Some("utilization_decreased")),
                (Some((a, b)), _, _) => (Some(b - a), None),
            },
            _ => (None, Some("missing_window_reading")),
        };
        WindowReport {
            window_minutes,
            used_percent_before,
            used_percent_after,
            delta,
            reason,
            note: (missing_before && before_value.is_some()).then_some("no_reading_before_from"),
            observed_at_before: before.as_ref().map(|reading| reading.at.to_rfc3339()),
            observed_at_after: after.as_ref().map(|reading| reading.at.to_rfc3339()),
            resets_at_before: before_value.and_then(|value| value.resets_at),
            resets_at_after: after_value.and_then(|value| value.resets_at),
            measurement_scope: "account_wide",
            delta_unit: "percentage_points",
            task_attributable_delta: None,
        }
    }
}

#[derive(Serialize)]
struct WindowReport {
    window_minutes: Option<u64>,
    used_percent_before: Option<f64>,
    used_percent_after: Option<f64>,
    delta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
    observed_at_before: Option<String>,
    observed_at_after: Option<String>,
    resets_at_before: Option<i64>,
    resets_at_after: Option<i64>,
    measurement_scope: &'static str,
    delta_unit: &'static str,
    task_attributable_delta: Option<f64>,
}

#[derive(Serialize)]
struct CodexReport {
    from: String,
    to: String,
    primary: WindowReport,
    secondary: WindowReport,
    token_count: Option<CodexTokens>,
    token_count_scope: &'static str,
    task_attributable_token_count: Option<CodexTokens>,
    token_count_note: &'static str,
}

pub fn run(args: &[String]) -> Result<i32> {
    let mode = args.first().map(String::as_str);
    ensure!(matches!(mode, Some("root" | "codex")), "{USAGE}");
    let mut flags = BTreeMap::new();
    let mut json = false;
    let mut index = 1;
    while index < args.len() {
        if args[index] == "--json" {
            ensure!(!json, "duplicate --json");
            json = true;
            index += 1;
        } else {
            ensure!(index + 1 < args.len(), "{} requires a value", args[index]);
            ensure!(args[index].starts_with("--"), "{USAGE}");
            ensure!(
                flags
                    .insert(args[index].as_str(), args[index + 1].as_str())
                    .is_none(),
                "duplicate {}",
                args[index]
            );
            index += 2;
        }
    }
    let from_raw = flags.remove("--from").context("missing --from")?;
    let to_raw = flags.remove("--to").context("missing --to")?;
    let from = parse_time(from_raw, "--from")?;
    let to = parse_time(to_raw, "--to")?;
    ensure!(from <= to, "--from must be at or before --to");
    match mode {
        Some("root") => {
            let path = flags.remove("--session").context("missing --session")?;
            ensure!(
                flags.is_empty(),
                "unknown option: {}",
                flags.keys().next().unwrap()
            );
            emit(&measure_root(Path::new(path), from, to)?, json)?;
        }
        Some("codex") => {
            let root = flags
                .remove("--codex-sessions")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".codex/sessions")
                });
            ensure!(
                flags.is_empty(),
                "unknown option: {}",
                flags.keys().next().unwrap()
            );
            emit(&measure_codex(&root, from, to)?, json)?;
        }
        _ => unreachable!(),
    }
    Ok(0)
}

fn parse_time(raw: &str, flag: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|time| time.with_timezone(&Utc))
        .with_context(|| format!("{flag} must be RFC3339 with an offset"))
}

fn emit(report: &impl Serialize, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string(report)?);
    } else {
        println!("{}", serde_json::to_string_pretty(report)?);
    }
    Ok(())
}

fn number(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

fn add(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    left.zip(right)
        .and_then(|(left, right)| left.checked_add(right))
}

fn read_lines(path: &Path) -> Result<Vec<Vec<u8>>> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    ensure!(
        file.metadata()?.len() <= MAX_FILE_BYTES,
        "{} exceeds the 64 MiB file limit",
        path.display()
    );
    // The cap also holds if the file grows after metadata was read.
    BufReader::new(file.take(MAX_FILE_BYTES))
        .split(b'\n')
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("cannot read {}", path.display()))
}

fn measure_root(path: &Path, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<RootReport> {
    let mut skipped_lines = 0;
    let mut by_id = BTreeMap::new();
    let mut without_id = Vec::new();
    for line in read_lines(path)? {
        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
            skipped_lines += 1;
            continue;
        };
        if value["type"] != "assistant" {
            if value.pointer("/message/usage").is_none() {
                skipped_lines += 1;
            }
            continue;
        }
        let Some(at) = value["timestamp"]
            .as_str()
            .and_then(|v| parse_time(v, "timestamp").ok())
        else {
            skipped_lines += 1;
            continue;
        };
        if at < from || at > to {
            continue;
        }
        let usage = &value["message"]["usage"];
        if !usage.is_object() {
            skipped_lines += 1;
        }
        let entry = (
            value
                .pointer("/message/model")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            ClaudeTokens::from_usage(usage),
        );
        if let Some(id) = value.pointer("/message/id").and_then(Value::as_str) {
            by_id.insert(id.to_owned(), entry);
        } else {
            without_id.push(entry);
        }
    }
    let mut report = RootReport {
        from: from.to_rfc3339(),
        to: to.to_rfc3339(),
        assistant_turns: 0,
        skipped_lines,
        models: BTreeMap::new(),
        total: ClaudeTokens::default(),
        token_count_note: "Missing, malformed or overflowing token counters remain null; tokens are not a subscription charge or active Root time.",
    };
    for (model, usage) in by_id.into_values().chain(without_id) {
        report.assistant_turns += 1;
        report.total.add(usage);
        let grouped = report.models.entry(model).or_default();
        grouped.assistant_turns += 1;
        grouped.tokens.add(usage);
    }
    if report.assistant_turns == 0 {
        report.total = ClaudeTokens::from_usage(&Value::Null);
    }
    Ok(report)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// The `YYYY/MM/DD` day directory of a rollout file under `root`.
fn rollout_day(root: &Path, file: &Path) -> Option<NaiveDate> {
    let parts = file
        .parent()?
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|part| part.to_str()?.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    match parts[..] {
        [year, month, day] => NaiveDate::from_ymd_opt(year.try_into().ok()?, month, day),
        _ => None,
    }
}

fn measure_codex(root: &Path, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<CodexReport> {
    ensure!(
        root.is_dir(),
        "Codex sessions directory is missing: {}",
        root.display()
    );
    // A rollout lives in the local-date directory of its start and may run for days.
    let oldest = from - chrono::Duration::days(LOOKBACK_DAYS as i64);
    let last_day = to.date_naive() + Days::new(1);
    let mut files = Vec::new();
    for entry in WalkDir::new(root) {
        let entry = entry.context("cannot walk Codex sessions")?;
        if entry.file_type().is_file()
            && entry.file_name().to_string_lossy().starts_with("rollout-")
            && entry.path().extension().is_some_and(|ext| ext == "jsonl")
            && rollout_day(root, entry.path()).is_some_and(|day| day <= last_day)
            && entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .is_some_and(|modified| DateTime::<Utc>::from(modified) >= oldest)
        {
            files.push(entry.path().to_path_buf());
        }
    }
    files.sort();
    let mut primary = WindowSamples::default();
    let mut secondary = WindowSamples::default();
    let mut token_totals = [Some(0); 4];
    let mut observed_tokens = false;
    const TOKEN_KEYS: [&str; 4] = [
        "input_tokens",
        "cached_input_tokens",
        "output_tokens",
        "reasoning_output_tokens",
    ];
    for file in files {
        let mut counters: [TokenCounter; 4] = std::array::from_fn(|_| TokenCounter::default());
        // Long sessions outgrow the per-file cap, so stream them line by line.
        let reader = BufReader::new(
            File::open(&file).with_context(|| format!("cannot open {}", file.display()))?,
        );
        for line in reader.split(b'\n') {
            let line = line.with_context(|| format!("cannot read {}", file.display()))?;
            if !contains(&line, b"rate_limits") && !contains(&line, b"token_count") {
                continue;
            }
            let Ok(value) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            if value["type"] != "event_msg" {
                continue;
            }
            let Some(at) = value["timestamp"]
                .as_str()
                .and_then(|v| parse_time(v, "timestamp").ok())
            else {
                continue;
            };
            let payload = &value["payload"];
            let info = &payload["info"];
            if payload["type"] == "token_count" && at <= to {
                let inside = at >= from;
                observed_tokens |= inside;
                let total = info
                    .get("total_token_usage")
                    .filter(|value| !value.is_null());
                let last = &info["last_token_usage"];
                for (counter, key) in counters.iter_mut().zip(TOKEN_KEYS) {
                    counter.observe(total, last, key, inside);
                }
            }
            let rates = &payload["rate_limits"];
            if !rates.is_object() {
                continue;
            }
            for (name, samples) in [("primary", &mut primary), ("secondary", &mut secondary)] {
                let window = &rates[name];
                let value = window.is_object().then(|| WindowValue {
                    used_percent: window["used_percent"]
                        .as_f64()
                        .filter(|used| used.is_finite() && (0.0..=100.0).contains(used)),
                    window_minutes: window["window_minutes"].as_u64().filter(|value| *value > 0),
                    resets_at: window["resets_at"].as_i64().filter(|value| *value > 0),
                });
                samples.observe(WindowReading { at, value }, from, to);
            }
        }
        for (total, counter) in token_totals.iter_mut().zip(counters) {
            *total = add(*total, counter.sum);
        }
    }
    Ok(CodexReport {
        from: from.to_rfc3339(),
        to: to.to_rfc3339(),
        primary: primary.report(),
        secondary: secondary.report(),
        token_count: observed_tokens.then_some(CodexTokens {
            input_tokens: token_totals[0],
            cached_input_tokens: token_totals[1],
            output_tokens: token_totals[2],
            reasoning_output_tokens: token_totals[3],
        }),
        token_count_scope: "all_scanned_codex_sessions",
        task_attributable_token_count: None,
        token_count_note: "Cumulative counters identify repeats; last-only observations are distinct. Missing, malformed, decreasing or overflowing counters remain null. No task attribution or subscription charge is inferred.",
    })
}

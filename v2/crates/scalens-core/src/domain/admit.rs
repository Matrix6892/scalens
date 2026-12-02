use super::attempt::profile::format_utc;
use super::output_contract::UniqueJson;
use serde::{Deserialize, Deserializer, Serialize, de};

#[derive(Clone, Copy)]
pub enum DataClass { Public, Private }

impl DataClass {
    pub fn parse(raw: Option<&str>) -> Result<Self, &'static str> {
        match raw {
            Some("public") => Ok(Self::Public),
            None | Some("private") => Ok(Self::Private),
            Some(_) => Err("expected --data-class public or private"),
        }
    }
}

pub enum PinSelection {
    None,
    All(String),
    Named(String, String),
}

impl PinSelection {
    pub fn parse(pins: Option<&str>, tools: Option<&str>) -> Result<Self, &'static str> {
        match (pins, tools) {
            (Some(file), Some(names)) => Ok(Self::Named(file.into(), names.into())),
            (Some(file), None) => Ok(Self::All(file.into())),
            (None, None) => Ok(Self::None),
            (None, Some(_)) => Err("--tools requires --pins"),
        }
    }
}

#[derive(Serialize)]
pub struct AdmissionReport {
    admitted: bool,
    block_reason: Option<&'static str>,
    checks: Vec<CheckReport>,
}

#[derive(Serialize)]
struct CheckReport {
    check: &'static str,
    ok: bool,
    failure_class: Option<&'static str>,
}

pub struct Request {
    pub model: String,
    pub effort: Option<String>,
    pub role: Option<String>,
    pub data_class: DataClass,
    pub active_slots: u32,
    pub slot_cap: Option<u32>,
    pub free_qa_headroom: u32,
    pub depth: u32,
}

struct Check {
    name: &'static str,
    failure_class: Option<&'static str>,
    block_reason: &'static str,
    ok: bool,
}

#[derive(Default)]
pub struct Admission {
    checks: Vec<Check>,
}

impl Admission {
    fn check(
        &mut self,
        name: &'static str,
        fc: Option<&'static str>,
        reason: &'static str,
        ok: bool,
    ) {
        self.checks.push(Check {
            name,
            failure_class: fc,
            block_reason: reason,
            ok,
        });
    }

    pub fn pins(&mut self, ok: bool) {
        self.check("pins", Some("FC-14"), "BLOCKED_ENVIRONMENT", ok);
    }

    pub fn scratch(&mut self, ok: bool) {
        self.check("scratch", Some("FC-25"), "BLOCKED_ENVIRONMENT", ok);
    }

    pub fn allowed(&self) -> bool {
        self.checks.iter().all(|check| check.ok)
    }

    pub fn deny_summary(&self) -> Option<String> {
        let blocked = self.checks.iter().find(|check| !check.ok)?;
        Some(match blocked.failure_class {
            Some(fc) => format!(
                "{fc}: admission check '{}' failed ({})",
                blocked.name, blocked.block_reason
            ),
            None => format!(
                "Admission check '{}' failed ({})",
                blocked.name, blocked.block_reason
            ),
        })
    }

    pub fn report(&self) -> AdmissionReport {
        let blocked = self.checks.iter().find(|c| !c.ok);
        let checks: Vec<_> = self
            .checks
            .iter()
            .map(|c| {
                CheckReport { check: c.name, ok: c.ok, failure_class: if c.ok { None } else { c.failure_class } }
            })
            .collect();
        AdmissionReport { admitted: blocked.is_none(), block_reason: blocked.map(|c| c.block_reason), checks }
    }
}

fn is_training_endpoint(model: &str, free: bool) -> bool {
    free || ["contributor", "muse-spark", "deepseek"].iter().any(|id| model.contains(id))
}

fn slot_cap(request: &Request) -> u32 {
    request.slot_cap.unwrap_or(if request.model.to_ascii_lowercase().contains("opencode-go") { 8 } else { 6 })
}

pub fn preflight(request: &Request) -> Admission {
    let model = request.model.to_ascii_lowercase();
    let dead = [
        "step-5-preview",
        "minimax-m3.1-flash",
        "glm-5.3-flash-free",
        "inkling-2-small-free",
    ]
    .iter()
    .any(|id| model.ends_with(id));
    let free = model.contains("-free") || model.contains("big-pickle");
    let training = is_training_endpoint(&model, free);
    let free_author = free
        && request
            .role
            .as_deref()
            .is_some_and(|r| r.eq_ignore_ascii_case("author"));
    let cap = slot_cap(request);
    let terra_effort = !model.contains("terra")
        || request
            .effort
            .as_deref()
            .is_some_and(|e| e.eq_ignore_ascii_case("max"));
    let mut report = Admission::default();
    report.check("availability", Some("FC-17"), "BLOCKED_UNAVAILABLE", !dead);
    report.check(
        "privacy",
        Some("FC-28"),
        "BLOCKED_PRIVACY",
        !training || matches!(request.data_class, DataClass::Public),
    );
    report.check(
        "qa_headroom",
        Some("FC-30"),
        "BLOCKED_QUOTA",
        !free_author || request.free_qa_headroom >= 2,
    );
    report.check(
        "slots",
        Some("FC-21"),
        "RATE_LIMITED",
        request.active_slots < cap,
    );
    report.check("depth", None, "BOUNDARY_VIOLATION", request.depth <= 1);
    report.check("effort", Some("FC-31"), "BOUNDARY_VIOLATION", terra_effort);
    report
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFleetPolicy {
    version: u32,
    default_codex_provider: String,
    #[serde(default)]
    off_peak_fleet_provider: Option<String>,
    peak_swap_model: String,
    off_peak_fleet_model: String,
    off_peak_slot_cap: u32,
    peak_utc_windows_mon_fri: Vec<Window>,
}

pub struct FleetPolicy(RawFleetPolicy);

impl<'de> Deserialize<'de> for FleetPolicy {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let UniqueJson(doc) = UniqueJson::deserialize(deserializer)?;
        if !doc.is_object() {
            return Err(de::Error::custom("fleet policy must be a JSON object"));
        }
        if let Some(windows) = doc.get("peak_utc_windows_mon_fri").and_then(|v| v.as_array())
            && windows.iter().any(|w| !w.is_object())
        {
            return Err(de::Error::custom("each peak window must be a JSON object"));
        }
        let raw: RawFleetPolicy = serde_json::from_value(doc).map_err(de::Error::custom)?;
        Ok(Self(raw))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window { start_hour: u8, end_hour: u8 }

#[derive(Serialize)]
pub struct RoutingWindow {
    window: &'static str,
    recommended_model: String,
    recommended_provider: Option<String>,
    effective_slot_cap: u32,
    next_boundary_utc: String,
}

fn bare_model(model: &str) -> &str {
    model.rsplit_once('/').map_or(model, |(_, tail)| tail)
}

impl FleetPolicy {
    pub fn route(&mut self, request: &mut Request, ts: &str) -> Result<RoutingWindow, String> {
        let p = &mut self.0;
        let windows = &mut p.peak_utc_windows_mon_fri;
        windows.sort_unstable_by_key(|w| w.start_hour);
        let bad_id = |s: &str| s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control());
        if p.version != 1 || p.off_peak_slot_cap == 0 || windows.is_empty()
            || windows.iter().any(|w| w.start_hour >= w.end_hour || w.end_hour > 24)
            || windows.iter().zip(windows.iter().skip(1)).any(|(a, b)| a.end_hour > b.start_hour)
            || [&p.default_codex_provider, &p.peak_swap_model, &p.off_peak_fleet_model].iter().any(|s| bad_id(s))
            || p.off_peak_fleet_provider.as_deref().is_some_and(bad_id)
        {
            return Err("invalid fleet policy version, IDs, cap or weekday windows".into());
        }
        let hour = parse_utc_seconds(ts).ok_or("expected --utc-ts RFC3339 timestamp")?.div_euclid(3600);
        let is_peak = |hour: i64| {
            (hour.div_euclid(24) + 3).rem_euclid(7) < 5 && windows.iter().any(|w| {
                (i64::from(w.start_hour)..i64::from(w.end_hour)).contains(&hour.rem_euclid(24))
            })
        };
        let peak = is_peak(hour);
        let boundary = (hour + 1..=hour + 168).find(|&h| is_peak(h) != peak)
            .ok_or("missing fleet window boundary")?;
        let effective_slot_cap = if peak { slot_cap(request) } else { slot_cap(request).min(p.off_peak_slot_cap) };
        if !peak && bare_model(&request.model).eq_ignore_ascii_case(bare_model(&p.off_peak_fleet_model)) {
            request.slot_cap = Some(effective_slot_cap);
        }
        Ok(RoutingWindow {
            window: if peak { "peak" } else { "off_peak" },
            recommended_model: if peak { &p.peak_swap_model } else { &p.off_peak_fleet_model }.clone(),
            recommended_provider: if peak { Some(p.default_codex_provider.clone()) } else { p.off_peak_fleet_provider.clone() },
            effective_slot_cap, next_boundary_utc: format_utc(boundary * 3600)?,
        })
    }
}

fn digits(s: &str, width: usize) -> Option<i64> {
    (s.len() == width && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}

fn hours_minutes(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (digits(h, 2)?, digits(m, 2)?);
    (h < 24 && m < 60).then_some(h * 3600 + m * 60)
}

fn parse_utc_seconds(ts: &str) -> Option<i64> {
    let (date, clock) = ts.split_once(['T', 't'])?;
    let (year, md) = date.split_once('-')?;
    let (month, day) = md.split_once('-')?;
    let (year, month, day) = (digits(year, 4)?, digits(month, 2)?, digits(day, 2)?);
    let month_days = match month {
        2 => 28 + i64::from(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=month_days).contains(&day) { return None; }
    let (clock, offset) = if let Some(clock) = clock.strip_suffix(['Z', 'z']) { (clock, 0) }
        else {
            let (clock, offset) = clock.split_at_checked(clock.find(['+', '-'])?)?;
            (clock, hours_minutes(offset.get(1..)?)? * if offset.starts_with('-') { -1 } else { 1 })
        };
    let (hm, sec) = clock.rsplit_once(':')?;
    let sec = if let Some((sec, fraction)) = sec.split_once('.') {
        if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) { return None; }
        sec
    } else { sec };
    let sec = digits(sec, 2)?;
    if sec > 59 { return None; }
    // Gregorian days since 1970-01-01, counting leap days at the end of each March-based year.
    let y = year - i64::from(month <= 2);
    let m = if month <= 2 { month + 9 } else { month - 3 };
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 719_469;
    Some(days * 86_400 + hours_minutes(hm)? + sec - offset)
}

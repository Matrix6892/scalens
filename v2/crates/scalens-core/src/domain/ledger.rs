use serde::{Deserialize, Serialize};
pub use super::fplint::FplintScope;
use super::types::{EventOutcome, LogDigest, NonNegativeFinite};
use std::ops::Deref;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { Author, Reviewer, Orchestrator, Watchdog, Autofix }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawEvent {
    pub project: String,
    pub model: String,
    pub effort: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub coordinator: Option<String>,
    pub role: Role,
    pub failure_class: Option<String>,
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub steps: Option<u32>,
    pub wall_secs: Option<NonNegativeFinite>,
    pub outcome: EventOutcome,
    #[serde(default)] pub attempt_id: Option<String>,
    #[serde(default)] pub task_class: Option<String>,
    #[serde(default)] pub rework_count: Option<u8>,
    #[serde(default)] pub pending_questions: Option<u32>,
    #[serde(default)] pub fplint_clean: Option<bool>,
    #[serde(default)] pub end_to_end_verified: Option<bool>,
    #[serde(default)] pub multiplier: Option<NonNegativeFinite>,
    #[serde(default)] pub ts: Option<String>,
    #[serde(default)] pub campaign_id: Option<String>,
    #[serde(default)] pub wave_id: Option<String>,
    #[serde(default)] pub incident_id: Option<String>,
    #[serde(default)] pub protocol_version: Option<String>,
    #[serde(default)] pub sop_sha256: Option<LogDigest>,
    #[serde(default)] pub block_reason: Option<String>,
    #[serde(default)] pub activated_gates: Option<Vec<String>>,
    #[serde(default)] pub eligible_failure_classes: Option<Vec<String>>,
    #[serde(default)] pub fplint_policy_version: Option<u8>,
    #[serde(default)] pub module_fplint: Option<FplintScope>,
    #[serde(default)] pub changed_fplint: Option<FplintScope>,
    #[serde(default)] pub full_crate_fplint: Option<FplintScope>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawEvent", into = "RawEvent")]
pub struct Event(RawEvent);

impl TryFrom<RawEvent> for Event {
    type Error = String;
    fn try_from(e: RawEvent) -> Result<Self, String> {
        if [&e.project, &e.model, &e.effort].iter().any(|s| s.trim().is_empty()) {
            return Err("empty project, model or effort".into());
        }
        match (e.fplint_policy_version, &e.module_fplint, &e.changed_fplint, &e.full_crate_fplint) {
            (None, None, None, None) => {}
            (None, ..) => return Err("fplint scopes require fplint_policy_version=2".into()),
            (Some(2), Some(_), Some(_), Some(f)) if e.fplint_clean == f.passed() => {}
            (Some(2), Some(_), Some(_), Some(_)) => return Err("fplint_clean must match full_crate_fplint.status".into()),
            (Some(2), ..) => return Err("fplint_policy_version=2 requires module_fplint, changed_fplint, and full_crate_fplint".into()),
            (Some(_), ..) => return Err("unsupported fplint_policy_version".into()),
        }
        Ok(Self(e))
    }
}

impl From<Event> for RawEvent {
    fn from(event: Event) -> Self { event.0 }
}

impl Deref for Event {
    type Target = RawEvent;
    fn deref(&self) -> &Self::Target { &self.0 }
}

impl Event {
    pub fn set_incident_id(&mut self, id: String) {
        self.0.incident_id = Some(id);
    }

    pub(super) fn finish_telemetry(&mut self, elapsed: NonNegativeFinite) {
        self.0.wall_secs.get_or_insert(elapsed);
        self.0.rework_count.get_or_insert(0);
        self.0.pending_questions.get_or_insert(0);
    }
}

#[derive(Serialize)]
pub struct Compression {
    recommendations: Vec<Recommendation>,
}

#[derive(Serialize)]
pub(super) struct Recommendation {
    pub failure_class: String,
    pub incidents: usize,
    pub projects: BTreeSet<String>,
    pub recommendation: &'static str,
}

pub fn compress(events: &[Event]) -> Compression {
    Compression { recommendations: recommendations(events) }
}

pub(super) fn recommendations<'a>(events: impl IntoIterator<Item = &'a Event>) -> Vec<Recommendation> {
    let mut groups: BTreeMap<&str, Vec<&Event>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for e in events {
        let key = e.incident_id.as_deref().map(|id| (true, id))
            .or_else(|| e.attempt_id.as_deref().map(|id| (false, id)));
        if let Some(class) = e.failure_class.as_deref()
            && key.is_none_or(|id| seen.insert((class, e.project.as_str(), id)))
        {
            groups.entry(class).or_default().push(e);
        }
    }
    let mut recommendations = Vec::new();
    for (class, rows) in groups {
        let projects: BTreeSet<_> = rows.iter().map(|e| e.project.as_str()).collect();
        if projects.len() < 2 && rows.len() < 3 {
            continue;
        }
        let recommendation = if rows.iter().all(|e| matches!(e.outcome.as_str(), "retired" | "stale")) { "retire_stale" }
        else if class.eq_ignore_ascii_case("FC-9") || class.to_ascii_lowercase().contains("agents") { "update_agents_override" }
        else if class.contains("fplint") || class.contains("rust") { "promote_to_fplint" }
        else if class.contains("brief") || class.contains("scope") { "promote_to_brief_lint" }
        else { "compress_principle" };
        recommendations.push(Recommendation { failure_class: class.into(), incidents: rows.len(),
            projects: projects.into_iter().map(str::to_owned).collect(), recommendation });
    }
    recommendations
}

pub(super) fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    sorted_median(&values)
}

pub(super) fn sorted_median(values: &[f64]) -> Option<f64> {
    let hi = values.len() / 2;
    if !values.len().is_multiple_of(2) {
        return values.get(hi).copied();
    }
    let lo = values.len().checked_sub(1)? / 2;
    Some(f64::midpoint(*values.get(lo)?, *values.get(hi)?))
}

#[test]
fn median_preserves_subnormal_values() {
    assert_eq!(sorted_median(&[5e-324]), Some(5e-324));
    assert_eq!(sorted_median(&[5e-324, 5e-324]), Some(5e-324));
    assert_eq!(sorted_median(&[10.0, 20.0]), Some(15.0));
}

pub(super) fn qa(rows: &[&Event]) -> (Option<f64>, usize) {
    let (mut bugs, mut cuts, mut samples) = (0.0, 0.0, 0usize);
    let mut partial = false;
    for e in rows {
        match (e.verified_bugs, e.paranoia_cut) {
            (Some(b), Some(c)) => {
                bugs += f64::from(b);
                cuts += f64::from(c);
                samples += 1;
            }
            (None, None) => {}
            _ if matches!(e.role, Role::Reviewer | Role::Watchdog) => partial = true,
            _ => {}
        }
    }
    let precision = if !partial && samples > 0 && bugs + cuts > 0.0 {
        Some(bugs / (bugs + cuts))
    } else {
        None
    };
    (precision, samples)
}

#[derive(Serialize)]
struct PanelRow {
    model: String,
    effort: String,
    precision: Option<f64>,
    precision_samples: usize,
    median_steps: Option<f64>,
    median_wall_secs: Option<f64>,
    failure_classes: BTreeMap<String, usize>,
    events: usize,
}

fn summary(rows: &[&Event], model: &str, effort: &str) -> PanelRow {
    let (precision, samples) = qa(rows);
    let mut failures = BTreeMap::new();
    for e in rows {
        *failures.entry(e.failure_class.as_deref().unwrap_or("unknown").to_owned()).or_insert(0usize) += 1;
    }
    let steps = rows.iter().filter_map(|e| e.steps.map(f64::from)).collect();
    let seconds = rows.iter().filter_map(|e| e.wall_secs.map(f64::from)).collect();
    PanelRow { model: model.into(), effort: effort.into(), precision, precision_samples: samples, median_steps: median(steps),
        median_wall_secs: median(seconds), failure_classes: failures, events: rows.len() }
}

pub(super) fn routes<'a>(events: impl IntoIterator<Item = &'a Event>) -> BTreeMap<(&'a str, &'a str), Vec<&'a Event>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for e in events {
        groups.entry((e.model.as_str(), e.effort.as_str())).or_default().push(e);
    }
    groups
}

#[derive(Serialize)]
pub struct Panel {
    panel: Vec<PanelRow>,
}

pub fn panel(events: &[Event]) -> Panel {
    let rows: Vec<_> = routes(events)
        .into_iter()
        .map(|((model, effort), events)| summary(&events, model, effort))
        .collect();
    Panel { panel: rows }
}

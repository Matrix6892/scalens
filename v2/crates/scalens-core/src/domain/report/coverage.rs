use super::{Event, OutcomeClass, escaped, number, table};
use crate::domain::ledger::Role;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct CoverageReport {
    rows: usize,
    fields: FieldCoverage,
    blocked: BlockedCoverage,
    eligible_by_fc: Vec<FcCoverage>,
    unknown_by_fc: Vec<UnknownFcCoverage>,
    fc_families: Vec<FcFamilyCoverage>,
    route_fragmentation: RouteFragmentation,
}

#[derive(Default, Serialize)]
struct FieldCoverage {
    ts: usize,
    coordinator: usize,
    attempt_id: usize,
    incident_id: usize,
    task_class: usize,
    activated_gates: usize,
    eligible_failure_classes: usize,
    block_reason: usize,
    failure_class: usize,
    wall_secs: usize,
    complete_attribution: usize,
}

#[derive(Serialize)]
struct BlockedCoverage {
    total_blocked_outcomes: usize,
    with_block_reason: usize,
    missing_block_reason: usize,
}

#[derive(Serialize)]
struct FcCoverage {
    failure_class: String,
    #[serde(flatten)]
    counts: FcCounts,
}

#[derive(Serialize)]
struct FcCounts {
    incidents_total: usize,
    eligible_attempts: usize,
    eligible_incidents: usize,
    repeat_fc_rate_per_10_runs: Option<f64>,
}

#[derive(Serialize)]
struct UnknownFcCoverage {
    failure_class: String,
    rows_missing_eligibility: usize,
    unattributed_incidents: usize,
}

#[derive(Serialize)]
struct FcFamilyCoverage {
    family: String,
    raw_labels: Vec<String>,
    #[serde(flatten)]
    counts: FcCounts,
    unattributed_incidents: usize,
}

#[derive(Serialize)]
struct RouteFragmentation {
    raw_model_role_pairs: usize,
    raw_model_effort_routes: usize,
    raw_model_fc_pairs: usize,
    provider_qualified_models: usize,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum IncidentId {
    Recorded(String),
    Row(usize),
}

type IncidentKey = (String, IncidentId);

#[derive(Default)]
struct Failures {
    raw_labels: BTreeSet<String>,
    attempts: BTreeSet<(String, String)>,
    incidents: BTreeSet<IncidentKey>,
    eligible: BTreeSet<IncidentKey>,
    unattributed: BTreeSet<IncidentKey>,
    unknown_rows: usize,
}

impl Failures {
    fn observe_label(&mut self, label: &str, attempt: Option<(&str, &str)>) {
        self.raw_labels.insert(label.into());
        self.attempts.extend(attempt.map(|(project, id)| (project.into(), id.into())));
    }

    fn observe_incident(&mut self, label: &str, incident: &IncidentKey, eligible: bool) {
        self.raw_labels.insert(label.into());
        self.incidents.insert(incident.clone());
        if eligible {
            self.eligible.insert(incident.clone());
        } else {
            self.unattributed.insert(incident.clone());
            self.unknown_rows += 1;
        }
    }

    fn counts(&self) -> FcCounts {
        FcCounts {
            incidents_total: self.incidents.len(),
            eligible_attempts: self.attempts.len(),
            eligible_incidents: self.eligible.len(),
            repeat_fc_rate_per_10_runs: (!self.attempts.is_empty()).then(|| {
                let incidents = self.eligible.iter().fold(0.0, |n, _| n + 1.0);
                let attempts = self.attempts.iter().fold(0.0, |n, _| n + 1.0);
                10.0 * incidents / attempts
            }),
        }
    }
}

fn nonblank(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

fn labels(values: &Option<Vec<String>>) -> impl Iterator<Item = &str> + Clone {
    values.iter().flatten().map(String::as_str).filter(|value| !value.trim().is_empty())
}

impl FieldCoverage {
    fn observe(&mut self, event: &Event) {
        let ts = nonblank(&event.ts).is_some();
        let coordinator = nonblank(&event.coordinator).is_some();
        let attempt = nonblank(&event.attempt_id).is_some();
        let gates = labels(&event.activated_gates).next().is_some();
        let eligibility = labels(&event.eligible_failure_classes).next().is_some();
        self.ts += usize::from(ts);
        self.coordinator += usize::from(coordinator);
        self.attempt_id += usize::from(attempt);
        self.incident_id += usize::from(nonblank(&event.incident_id).is_some());
        self.task_class += usize::from(nonblank(&event.task_class).is_some());
        self.activated_gates += usize::from(gates);
        self.eligible_failure_classes += usize::from(eligibility);
        self.block_reason += usize::from(nonblank(&event.block_reason).is_some());
        self.failure_class += usize::from(nonblank(&event.failure_class).is_some());
        self.wall_secs += usize::from(event.wall_secs.is_some());
        self.complete_attribution += usize::from(ts && coordinator && attempt && gates && eligibility);
    }
}

fn family(label: &str) -> &str {
    match label {
        "FC-4" | "FC-4-silent-clean" => "FC-4",
        _ => label,
    }
}

#[derive(Default)]
struct FailureCoverage {
    raw: BTreeMap<String, Failures>,
    families: BTreeMap<String, Failures>,
}

impl FailureCoverage {
    fn observe(&mut self, index: usize, event: &Event) {
        let project = event.project.as_str();
        let attempt_id = nonblank(&event.attempt_id);
        let attempt = attempt_id.map(|id| (project, id));
        let mut eligible = labels(&event.eligible_failure_classes);
        for label in eligible.clone() {
            self.raw.entry(label.into()).or_default().observe_label(label, attempt);
            self.families.entry(family(label).into()).or_default().observe_label(label, attempt);
        }
        if let Some(label) = nonblank(&event.failure_class) {
            let incident_id = nonblank(&event.incident_id).or(attempt_id);
            let incident_id = incident_id.map_or(IncidentId::Row(index), |id| IncidentId::Recorded(id.into()));
            let incident = (project.into(), incident_id);
            let raw_eligible = attempt.is_some() && eligible.clone().any(|value| value == label);
            let family_eligible = attempt.is_some() && eligible.any(|value| family(value) == family(label));
            self.raw.entry(label.into()).or_default().observe_incident(label, &incident, raw_eligible);
            self.families.entry(family(label).into()).or_default().observe_incident(label, &incident, family_eligible);
        }
    }
}

fn fragmentation(rows: &[&Event]) -> RouteFragmentation {
    let mut roles = BTreeMap::<_, Vec<Role>>::new();
    let mut routes = BTreeSet::new();
    let mut failures = BTreeSet::new();
    let mut qualified = BTreeSet::new();
    for event in rows {
        let model = event.model.as_str();
        let model_roles = roles.entry(model).or_default();
        if !model_roles.contains(&event.role) {
            model_roles.push(event.role.clone());
        }
        routes.insert((model, event.effort.as_str()));
        failures.insert((model, event.failure_class.as_deref()));
        if model.contains('/') {
            qualified.insert(model);
        }
    }
    RouteFragmentation {
        raw_model_role_pairs: roles.values().map(Vec::len).sum(),
        raw_model_effort_routes: routes.len(),
        raw_model_fc_pairs: failures.len(),
        provider_qualified_models: qualified.len(),
    }
}

pub fn analyze(events: &[Event], project: Option<&str>) -> CoverageReport {
    let rows: Vec<_> = events.iter().filter(|e| project.is_none_or(|p| e.project == p)).collect();
    let mut fields = FieldCoverage::default();
    let mut failures = FailureCoverage::default();
    let mut blocked = BlockedCoverage { total_blocked_outcomes: 0, with_block_reason: 0, missing_block_reason: 0 };
    for (index, event) in rows.iter().enumerate() {
        fields.observe(event);
        failures.observe(index, event);
        if event.outcome.class() == OutcomeClass::Blocked {
            blocked.total_blocked_outcomes += 1;
            blocked.with_block_reason += usize::from(nonblank(&event.block_reason).is_some());
        }
    }
    blocked.missing_block_reason = blocked.total_blocked_outcomes - blocked.with_block_reason;
    CoverageReport {
        rows: rows.len(),
        fields,
        blocked,
        eligible_by_fc: failures.raw.iter().map(|(failure_class, data)| {
            FcCoverage { failure_class: failure_class.clone(), counts: data.counts() }
        }).collect(),
        unknown_by_fc: failures.raw.into_iter().filter(|(_, data)| data.unknown_rows > 0).map(|(failure_class, data)| {
            UnknownFcCoverage {
                failure_class, rows_missing_eligibility: data.unknown_rows,
                unattributed_incidents: data.unattributed.difference(&data.eligible).count(),
            }
        }).collect(),
        fc_families: failures.families.into_iter().map(|(family, data)| FcFamilyCoverage {
            family, counts: data.counts(),
            unattributed_incidents: data.unattributed.difference(&data.eligible).count(),
            raw_labels: data.raw_labels.into_iter().collect(),
        }).collect(),
        route_fragmentation: fragmentation(&rows),
    }
}

fn count_cells(counts: &FcCounts) -> [String; 4] {
    [counts.incidents_total.to_string(), counts.eligible_attempts.to_string(),
        counts.eligible_incidents.to_string(), number(counts.repeat_fc_rate_per_10_runs)]
}

fn metrics<const N: usize>(md: &mut String, title: &str, rows: [(&str, usize); N]) {
    table(md, title, "metric count", rows.map(|(name, count)| [name.into(), count.to_string()]));
}

pub fn markdown(report: &CoverageReport) -> String {
    let mut md = format!("# Scalens telemetry coverage\n\nRows: {}\n", report.rows);
    let f = &report.fields;
    metrics(&mut md, "Field coverage", [
        ("ts", f.ts), ("coordinator", f.coordinator), ("attempt_id", f.attempt_id),
        ("incident_id", f.incident_id), ("task_class", f.task_class), ("activated_gates", f.activated_gates),
        ("eligible_failure_classes", f.eligible_failure_classes), ("block_reason", f.block_reason),
        ("failure_class", f.failure_class), ("wall_secs", f.wall_secs), ("complete_attribution", f.complete_attribution),
    ]);
    let b = &report.blocked;
    metrics(&mut md, "Blocked outcomes", [
        ("total_blocked_outcomes", b.total_blocked_outcomes), ("with_block_reason", b.with_block_reason),
        ("missing_block_reason", b.missing_block_reason),
    ]);
    table(&mut md, "Explicit eligibility by failure class",
        "failure_class incidents_total eligible_attempts eligible_incidents repeat_fc_rate_per_10_runs",
        report.eligible_by_fc.iter().map(|row| {
            let [total, attempts, eligible, rate] = count_cells(&row.counts);
            [escaped(&row.failure_class), total, attempts, eligible, rate]
        }));
    table(&mut md, "Unknown eligibility by failure class", "failure_class rows_missing_eligibility unattributed_incidents",
        report.unknown_by_fc.iter().map(|row| [
            escaped(&row.failure_class), row.rows_missing_eligibility.to_string(), row.unattributed_incidents.to_string(),
        ]));
    table(&mut md, "Failure class families",
        "family raw_labels incidents_total eligible_attempts eligible_incidents repeat_fc_rate_per_10_runs unattributed_incidents",
        report.fc_families.iter().map(|row| {
            let [total, attempts, eligible, rate] = count_cells(&row.counts);
            let raw_labels = row.raw_labels.iter().map(|label| escaped(label)).collect::<Vec<_>>().join(", ");
            [escaped(&row.family), raw_labels, total, attempts, eligible, rate, row.unattributed_incidents.to_string()]
        }));
    let r = &report.route_fragmentation;
    metrics(&mut md, "Route fragmentation", [
        ("raw_model_role_pairs", r.raw_model_role_pairs), ("raw_model_effort_routes", r.raw_model_effort_routes),
        ("raw_model_fc_pairs", r.raw_model_fc_pairs), ("provider_qualified_models", r.provider_qualified_models),
    ]);
    md
}

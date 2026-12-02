pub mod coverage;

use super::{ledger::{self, Event, FplintScope, Recommendation}, types::OutcomeClass};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
struct ScopeCounts {
    module: usize,
    changed: usize,
    full: usize,
}

#[derive(Serialize)]
struct FplintBreakdown {
    legacy_fplint_clean: Option<f64>,
    fplint_scope_counts: ScopeCounts,
}

fn fplint_metrics(rows: &[&Event]) -> (Option<f64>, Option<FplintBreakdown>) {
    let v2: Vec<_> = rows.iter().filter(|e| e.fplint_policy_version == Some(2)).collect();
    if v2.is_empty() {
        return (rate(rows.iter().filter_map(|e| e.fplint_clean)), None);
    }
    let n = |pick: fn(&Event) -> Option<&FplintScope>| v2.iter().filter_map(|e| pick(e)?.passed()).count();
    let breakdown = FplintBreakdown {
        legacy_fplint_clean: rate(rows.iter().filter(|e| e.fplint_policy_version.is_none()).filter_map(|e| e.fplint_clean)),
        fplint_scope_counts: ScopeCounts {
            module: n(|e| e.module_fplint.as_ref()),
            changed: n(|e| e.changed_fplint.as_ref()),
            full: n(|e| e.full_crate_fplint.as_ref()),
        },
    };
    (rate(v2.iter().filter_map(|e| e.full_crate_fplint.as_ref()?.passed())), Some(breakdown))
}

fn counts(rows: &[&Event]) -> (usize, usize, usize) {
    let count = |outcome| rows.iter().filter(|e| e.outcome.class() == outcome).count();
    use OutcomeClass::*;
    (count(Verified), count(FalsifiedHonest), count(Blocked) + count(Crashed))
}

fn rate(data: impl Iterator<Item = bool>) -> Option<f64> {
    let (yes, n) = data.fold((0., 0.), |(yes, n), passed| (yes + f64::from(u8::from(passed)), n + 1.));
    (n > 0.).then(|| yes / n)
}

#[derive(Serialize)]
struct RouteRow {
    model: String,
    effort: String,
    runs: usize,
    verified_rate: Option<f64>,
    median_wall_secs: Option<f64>,
    qa_precision: Option<f64>,
}

#[derive(Serialize)]
struct FullRow {
    #[serde(flatten)]
    route: RouteRow,
    honest_falsified: usize,
    blocked_or_crashed: usize,
    p95_wall_secs: Option<f64>,
    qa_samples: usize,
    pending_questions_total: u64,
    fplint_clean_rate: Option<f64>,
    end_to_end_verified_rate: Option<f64>,
    #[serde(flatten)]
    fplint: Option<FplintBreakdown>,
}

fn matrix<'a>(events: impl IntoIterator<Item = &'a Event>) -> impl Iterator<Item = FullRow> {
    ledger::routes(events).into_iter().map(|((model, effort), rows)| {
        let mut wall: Vec<_> = rows.iter().filter_map(|e| e.wall_secs.map(f64::from)).collect();
        wall.sort_by(f64::total_cmp);
        let (qa_precision, qa_samples) = ledger::qa(&rows);
        let (_, honest_falsified, blocked_or_crashed) = counts(&rows);
        let (fplint_clean_rate, fplint) = fplint_metrics(&rows);
        FullRow {
            route: RouteRow { model: model.into(), effort: effort.into(), runs: rows.len(),
                verified_rate: rate(rows.iter().map(|e| e.outcome.class() == OutcomeClass::Verified)),
                median_wall_secs: ledger::sorted_median(&wall), qa_precision },
            honest_falsified, blocked_or_crashed, qa_samples, fplint_clean_rate, fplint,
            p95_wall_secs: (wall.len() - wall.len() / 20).checked_sub(1).and_then(|i| wall.get(i).copied()),
            pending_questions_total: rows.iter().filter_map(|e| e.pending_questions.map(u64::from)).sum(),
            end_to_end_verified_rate: rate(rows.iter().filter_map(|e| e.end_to_end_verified)),
        }
    })
}

#[derive(Serialize)]
struct Routing {
    task_class: String,
    routes: Vec<RouteRow>,
    recommended: Option<Recommended>,
}

#[derive(Serialize)]
struct Recommended {
    model: String,
    effort: String,
    sample_size: usize,
}

fn routing(classes: BTreeMap<&str, Vec<&Event>>) -> Vec<Routing> {
    classes.into_iter().map(|(task_class, events)| {
        let routes: Vec<_> = matrix(events).map(|row| row.route).collect();
        let score = |r: &RouteRow| (
            r.verified_rate.unwrap_or_default(), r.qa_precision.unwrap_or(-1.),
            -r.median_wall_secs.unwrap_or(f64::INFINITY), r.runs,
        );
        let recommended = routes.iter().rev()
            .filter(|r| r.verified_rate.unwrap_or_default() > 0.)
            .max_by(|a, b| score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal))
            .map(|r| Recommended { model: r.model.clone(), effort: r.effort.clone(), sample_size: r.runs });
        Routing { task_class: task_class.into(), routes, recommended }
    }).collect()
}

#[derive(Serialize)]
struct Pair {
    coordinator: String,
    #[serde(flatten)]
    route: RouteRow,
    blocked_or_crashed: usize,
}

fn pairs(rows: &[&Event]) -> Vec<Pair> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for &event in rows {
        groups.entry(event.coordinator.as_deref().unwrap_or("unattributed")).or_default().push(event);
    }
    groups.into_iter().flat_map(|(coordinator, events)| matrix(events)
        .map(move |r| Pair { coordinator: coordinator.into(), route: r.route, blocked_or_crashed: r.blocked_or_crashed })).collect()
}

#[derive(Serialize)]
struct RepeatRate {
    campaign_id: String,
    protocol_version: String,
    failure_class: String,
    incidents: usize,
    eligible_attempts: usize,
    repeat_fc_rate_per_10_runs: Option<f64>,
}

pub(super) fn nonblank(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

pub(super) fn labels(values: &Option<Vec<String>>) -> impl Iterator<Item = &str> + Clone {
    values.iter().flatten().map(String::as_str).filter(|value| !value.trim().is_empty())
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IncidentId {
    Incident(String),
    Attempt(String),
    Row(usize),
}

type IncidentKey = (String, IncidentId);

#[derive(Default)]
pub(super) struct Evidence {
    attempts: BTreeSet<(String, String)>,
    pub(super) incidents: BTreeSet<IncidentKey>,
    pub(super) eligible: BTreeSet<IncidentKey>,
    unknown_rows: usize,
}

impl Evidence {
    pub(super) fn observe_attempt(&mut self, event: &Event) {
        self.attempts.extend(nonblank(&event.attempt_id).map(|id| (event.project.clone(), id.into())));
    }

    pub(super) fn observe_incident(&mut self, index: usize, event: &Event, listed: bool) {
        let attempt = nonblank(&event.attempt_id);
        let id = nonblank(&event.incident_id)
            .map(|s| IncidentId::Incident(s.into()))
            .or_else(|| attempt.map(|s| IncidentId::Attempt(s.into())))
            .unwrap_or(IncidentId::Row(index));
        let key = (event.project.clone(), id);
        if listed && attempt.is_some() {
            self.eligible.insert(key.clone());
        } else {
            self.unknown_rows += 1;
        }
        self.incidents.insert(key);
    }

    pub(super) fn repeat_rate(&self) -> Option<f64> {
        let attempts = u32::try_from(self.attempts.len()).ok()?;
        let incidents = u32::try_from(self.eligible.len()).ok()?;
        (attempts > 0).then(|| 10.0 * f64::from(incidents) / f64::from(attempts))
    }
}

fn repeat_rates(rows: &[&Event]) -> Vec<RepeatRate> {
    let mut strata = BTreeMap::<_, Evidence>::new();
    for (index, &e) in rows.iter().enumerate() {
        let (camp, proto) = (e.campaign_id.as_deref().unwrap_or("default"), e.protocol_version.as_deref().unwrap_or("unversioned"));
        for label in labels(&e.eligible_failure_classes) {
            let evidence = strata.entry((camp, proto, label)).or_default();
            evidence.observe_attempt(e);
            if e.failure_class.as_deref() == Some(label) {
                evidence.observe_incident(index, e, true);
            }
        }
    }
    strata.into_iter().filter(|(_, evidence)| !evidence.attempts.is_empty())
        .map(|((camp, proto, fc), evidence)| RepeatRate {
            campaign_id: camp.into(), protocol_version: proto.into(), failure_class: fc.into(),
            incidents: evidence.eligible.len(), eligible_attempts: evidence.attempts.len(),
            repeat_fc_rate_per_10_runs: evidence.repeat_rate(),
        }).collect()
}

#[derive(Serialize)]
struct Summary {
    total_events: usize,
    projects: BTreeSet<String>,
    models: BTreeSet<String>,
    honest_falsified: usize,
    verified: usize,
    blocked_or_crashed: usize,
}

#[derive(Serialize)]
pub struct SynthesizedReport {
    summary: Summary,
    model_matrix: Vec<FullRow>,
    pair_matrix: Vec<Pair>,
    task_class_routing: Vec<Routing>,
    has_attributed_pairs: bool,
    failure_promotions: Vec<Recommendation>,
    repeat_rates: Vec<RepeatRate>,
}

pub fn synthesize(events: &[Event], project: Option<&str>) -> SynthesizedReport {
    let rows: Vec<_> = events.iter().filter(|e| project.is_none_or(|p| e.project == p)).collect();
    let (verified, honest_falsified, blocked_or_crashed) = counts(&rows);
    let mut classes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &e in &rows {
        if let Some(class) = e.task_class.as_deref() {
            classes.entry(class).or_default().push(e);
        }
    }
    SynthesizedReport {
        summary: Summary { total_events: rows.len(), honest_falsified, verified, blocked_or_crashed,
            projects: rows.iter().map(|e| e.project.clone()).collect(),
            models: rows.iter().map(|e| e.model.clone()).collect() },
        model_matrix: matrix(rows.iter().copied()).collect(), pair_matrix: pairs(&rows),
        task_class_routing: routing(classes), has_attributed_pairs: rows.iter().any(|e| e.coordinator.is_some()),
        failure_promotions: ledger::recommendations(rows.iter().copied().filter(|e| {
            nonblank(&e.attempt_id).is_some()
                && e.failure_class.as_deref().is_some_and(|fc| labels(&e.eligible_failure_classes).any(|el| el == fc))
        })), repeat_rates: repeat_rates(&rows),
    }
}

fn escaped(s: &str) -> String {
    s.replace('\\', "\\\\").replace('|', "\\|").replace(['\r', '\n'], " ")
}

fn joined(strings: &BTreeSet<String>) -> String {
    strings.iter().map(|s| escaped(s)).collect::<Vec<_>>().join(", ")
}

fn number(value: Option<f64>) -> String {
    value
        .filter(|n| n.is_finite())
        .and_then(|n| serde_json::to_string(&n).ok())
        .unwrap_or_else(|| "—".into())
}

fn table<const N: usize>(md: &mut String, title: &str, columns: &str, rows: impl IntoIterator<Item = [String; N]>) {
    let headings = columns.split_whitespace().map(|key| key.replace('_', " ")).collect::<Vec<_>>();
    md.push_str(&format!("\n## {title}\n\n| {} |\n| {} |\n", headings.join(" | "), vec!["---"; N].join(" | ")));
    for row in rows {
        md.push_str(&format!("| {} |\n", row.join(" | ")));
    }
}

pub fn markdown(report: &SynthesizedReport) -> String {
    let mut md = "# Scalens empirical playbook\n".to_owned();
    let s = &report.summary;
    table(&mut md, "Summary", "total_events projects models verified honest_falsified blocked_or_crashed",
        [[s.total_events.to_string(), joined(&s.projects), joined(&s.models), s.verified.to_string(),
            s.honest_falsified.to_string(), s.blocked_or_crashed.to_string()]]);
    table(&mut md, "Model × Effort matrix", "model effort runs verified_rate honest_falsified blocked_or_crashed median_wall_secs p95_wall_secs qa_precision qa_samples pending_questions_total fplint_clean_rate end_to_end_verified_rate",
        report.model_matrix.iter().map(|r| [escaped(&r.route.model), escaped(&r.route.effort), r.route.runs.to_string(),
            number(r.route.verified_rate), r.honest_falsified.to_string(), r.blocked_or_crashed.to_string(),
            number(r.route.median_wall_secs), number(r.p95_wall_secs), number(r.route.qa_precision), r.qa_samples.to_string(),
            r.pending_questions_total.to_string(), number(r.fplint_clean_rate), number(r.end_to_end_verified_rate)]));
    if report.has_attributed_pairs {
        table(&mut md, "Pair matrix (Coordinator → Worker)", "coordinator model effort runs verified_rate median_wall_secs qa_precision blocked_or_crashed",
            report.pair_matrix.iter().map(|r| [escaped(&r.coordinator), escaped(&r.route.model), escaped(&r.route.effort),
                r.route.runs.to_string(), number(r.route.verified_rate), number(r.route.median_wall_secs),
                number(r.route.qa_precision), r.blocked_or_crashed.to_string()]));
    }
    table(&mut md, "Task-Class routing", "task_class model effort runs verified_rate median_wall_secs qa_precision recommended_sample_size",
        report.task_class_routing.iter().flat_map(|c| c.routes.iter().map(|r| [
            escaped(&c.task_class), escaped(&r.model), escaped(&r.effort), r.runs.to_string(), number(r.verified_rate),
            number(r.median_wall_secs), number(r.qa_precision), c.recommended.as_ref()
                .filter(|b| b.model == r.model && b.effort == r.effort).map_or_else(|| "—".into(), |b| b.sample_size.to_string())])));
    table(&mut md, "Failure-Class promotions", "failure_class incidents projects recommendation",
        report.failure_promotions.iter().map(|r| [escaped(&r.failure_class), r.incidents.to_string(), joined(&r.projects), escaped(r.recommendation)]));
    if !report.repeat_rates.is_empty() {
        table(&mut md, "Repeat Failure-Class rates", "campaign_id protocol_version failure_class incidents eligible_attempts repeat_fc_rate_per_10_runs",
            report.repeat_rates.iter().map(|r| [escaped(&r.campaign_id), escaped(&r.protocol_version), escaped(&r.failure_class),
                r.incidents.to_string(), r.eligible_attempts.to_string(), number(r.repeat_fc_rate_per_10_runs)]));
    }
    md
}

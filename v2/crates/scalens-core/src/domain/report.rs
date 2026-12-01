use super::ledger::{self, Event, FplintScope, FplintStatus};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn typed_pass(scope: Option<&FplintScope>) -> Option<bool> {
    match scope?.status {
        FplintStatus::Pass => Some(true),
        FplintStatus::Fail => Some(false),
        FplintStatus::Error | FplintStatus::NotRun | FplintStatus::NotApplicable => None,
    }
}

fn fplint_metrics(rows: &[&Event]) -> (Option<f64>, Option<(Option<f64>, Value)>) {
    let v2: Vec<_> = rows.iter().copied().filter(|e| e.fplint_policy_version == Some(2)).collect();
    if v2.is_empty() {
        return (rate(rows.iter().filter_map(|e| e.fplint_clean)), None);
    }
    let typed = rate(v2.iter().filter_map(|e| typed_pass(e.full_crate_fplint.as_ref())));
    let legacy = rate(rows.iter().filter(|e| e.fplint_policy_version.is_none()).filter_map(|e| e.fplint_clean));
    let n = |pick: fn(&Event) -> Option<&FplintScope>| v2.iter().filter_map(|e| typed_pass(pick(e))).count();
    let counts = json!({"module":n(|e| e.module_fplint.as_ref()),"changed":n(|e| e.changed_fplint.as_ref()),"full":n(|e| e.full_crate_fplint.as_ref())});
    (typed, Some((legacy, counts)))
}

fn is_outcome(s: &str, base: &str) -> bool {
    s == base || s.starts_with(base) && s.as_bytes().get(base.len()) == Some(&b'_')
}

fn counts(rows: &[&Event]) -> (usize, usize, usize) {
    let count = |outcome| rows.iter().filter(|e| is_outcome(&e.outcome, outcome)).count();
    (count("verified"), count("falsified_honest"), count("blocked") + count("crashed"))
}

fn rate(data: impl Iterator<Item = bool>) -> Option<f64> {
    let (yes, n) = data.fold((0., 0.), |(yes, n), passed| (yes + f64::from(u8::from(passed)), n + 1.));
    (n > 0.).then(|| yes / n)
}

fn matrix<'a>(events: impl IntoIterator<Item = &'a Event>, full: bool) -> Vec<Value> {
    ledger::routes(events)
        .into_iter()
        .map(|((model, effort), rows)| {
            let mut wall: Vec<_> = rows.iter().filter_map(|e| e.wall_secs).collect();
            wall.sort_by(f64::total_cmp);
            let (precision, samples) = ledger::qa(&rows);
            let mut row: Map<String, Value> = [
                ("model".into(), json!(model)), ("effort".into(), json!(effort)), ("runs".into(), json!(rows.len())),
                ("verified_rate".into(), json!(rate(rows.iter().map(|e| is_outcome(&e.outcome, "verified"))))),
                ("median_wall_secs".into(), json!(ledger::sorted_median(&wall))), ("qa_precision".into(), json!(precision)),
            ].into_iter().collect();
            if full {
                let (_, honest, blocked) = counts(&rows);
                let p95 = (wall.len() - wall.len() / 20).checked_sub(1).and_then(|i| wall.get(i));
                let questions: u64 = rows.iter().filter_map(|e| e.pending_questions.map(u64::from)).sum();
                let (fplint_rate, v2_meta) = fplint_metrics(&rows);
                row.extend([
                    ("honest_falsified".into(), json!(honest)), ("blocked_or_crashed".into(), json!(blocked)),
                    ("p95_wall_secs".into(), json!(p95)), ("qa_samples".into(), json!(samples)),
                    ("pending_questions_total".into(), json!(questions)),
                    ("fplint_clean_rate".into(), json!(fplint_rate)),
                    ("end_to_end_verified_rate".into(), json!(rate(rows.iter().filter_map(|e| e.end_to_end_verified)))),
                ]);
                if let Some((legacy, scope_counts)) = v2_meta {
                    row.insert("legacy_fplint_clean".into(), json!(legacy));
                    row.insert("fplint_scope_counts".into(), scope_counts);
                }
            }
            Value::Object(row)
        })
        .collect()
}

fn routing(classes: BTreeMap<&str, Vec<&Event>>) -> Vec<Value> {
    classes
        .into_iter()
        .map(|(class, events)| {
            let routes = matrix(events, false);
            // Prefer verified results, then QA precision, speed, and sample size.
            let score = |r: &Value| {
                (
                    r["verified_rate"].as_f64().unwrap_or_default(),
                    r["qa_precision"].as_f64().unwrap_or(-1.),
                    -r["median_wall_secs"].as_f64().unwrap_or(f64::INFINITY),
                    r["runs"].as_u64().unwrap_or_default(),
                )
            };
            let best = routes
                .iter()
                .rev()
                .filter(|r| r["verified_rate"].as_f64().unwrap_or_default() > 0.)
                .max_by(|a, b| {
                    score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)
                });
            json!({"task_class": class, "routes": routes, "recommended": best.map(|r|
            json!({"model":r["model"], "effort":r["effort"], "sample_size":r["runs"]}))})
        })
        .collect()
}

fn pairs(rows: &[&Event]) -> Vec<Value> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for &e in rows {
        groups.entry(e.coordinator.as_deref().unwrap_or("unattributed")).or_default().push(e);
    }
    groups.into_iter().flat_map(|(coordinator, events)| {
        matrix(events, true).into_iter().map(move |row| {
            let fields = ["model", "effort", "runs", "verified_rate", "median_wall_secs",
                "qa_precision", "blocked_or_crashed"];
            let mut pair: Map<_, _> = fields.into_iter().filter_map(|k|
                row.get(k).map(|v| (k.into(), v.clone()))).collect();
            pair.insert("coordinator".into(), json!(coordinator));
            Value::Object(pair)
        })
    }).collect()
}

type Stratum<'a> = (&'a str, &'a str, &'a str);
type IncidentKey<'a> = (Option<&'a str>, usize);

fn repeat_rates(rows: &[&Event]) -> Vec<Value> {
    let mut denom: BTreeMap<Stratum<'_>, BTreeSet<&str>> = BTreeMap::new();
    let mut numer: BTreeMap<Stratum<'_>, BTreeSet<IncidentKey<'_>>> = BTreeMap::new();
    for (i, e) in rows.iter().enumerate() {
        let Some(classes) = e.eligible_failure_classes.as_deref() else { continue };
        let (camp, proto) = (e.campaign_id.as_deref().unwrap_or("default"), e.protocol_version.as_deref().unwrap_or("unversioned"));
        let inc_key = e.incident_id.as_deref().or(e.attempt_id.as_deref()).map_or((None, i), |id| (Some(id), 0));
        for c in classes {
            let key = (camp, proto, c.as_str());
            if let Some(a) = e.attempt_id.as_deref().filter(|s| !s.is_empty()) { denom.entry(key).or_default().insert(a); }
            if e.failure_class.as_deref() == Some(c.as_str()) { numer.entry(key).or_default().insert(inc_key); }
        }
    }
    denom.into_iter().map(|((camp, proto, fc), attempts)| {
        let (n, inc) = (attempts.len(), numer.get(&(camp, proto, fc)).map_or(0, BTreeSet::len));
        let rate = u32::try_from(n).ok().filter(|&d| d > 0).and_then(|d| u32::try_from(inc).ok().map(|m| 10.0 * f64::from(m) / f64::from(d)));
        json!({"campaign_id":camp,"protocol_version":proto,"failure_class":fc,"incidents":inc,"eligible_attempts":n,"repeat_fc_rate_per_10_runs":rate})
    }).collect()
}

pub fn synthesize(events: &[Event], project: Option<&str>) -> Value {
    let rows: Vec<_> = events.iter().filter(|e| project.is_none_or(|p| e.project == p)).collect();
    let (verified, honest, blocked) = counts(&rows);
    let (projects, models): (BTreeSet<_>, BTreeSet<_>) = (rows.iter().map(|e| &e.project).collect(), rows.iter().map(|e| &e.model).collect());
    let mut classes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &e in &rows { if let Some(class) = e.task_class.as_deref() { classes.entry(class).or_default().push(e); } }
    json!({"summary":{"total_events":rows.len(),"projects":projects,"models":models,"honest_falsified":honest,"verified":verified,"blocked_or_crashed":blocked},
        "model_matrix":matrix(rows.iter().copied(), true), "pair_matrix":pairs(&rows), "task_class_routing":routing(classes),
        "has_attributed_pairs":rows.iter().any(|e| e.coordinator.is_some()),
        "failure_promotions":ledger::recommendations(rows.iter().copied()), "repeat_rates":repeat_rates(&rows)})
}

fn cell(value: Option<&Value>) -> String {
    match value.unwrap_or(&Value::Null) {
        Value::Null => "—".into(),
        Value::String(s) => s.replace('\\', "\\\\").replace('|', "\\|").replace(['\r', '\n'], " "),
        Value::Array(values) => values.iter().map(|v| cell(Some(v))).collect::<Vec<_>>().join(", "),
        other @ (Value::Number(_) | Value::Bool(_) | Value::Object(_)) => other.to_string(),
    }
}

fn table(md: &mut String, title: &str, columns: &str, rows: impl IntoIterator<Item = Value>) {
    let keys: Vec<_> = columns.split_whitespace().collect();
    let line = |cells: Vec<_>| format!("| {} |\n", cells.join(" | "));
    md.push_str(&format!("\n## {title}\n\n"));
    md.push_str(&line(keys.iter().map(|k| k.replace('_', " ")).collect()));
    md.push_str(&line(vec!["---".into(); keys.len()]));
    for row in rows {
        md.push_str(&line(keys.iter().map(|key| cell(row.get(key))).collect()));
    }
}

pub fn markdown(report: &Value) -> String {
    let mut md = "# Scalens empirical playbook\n".to_owned();
    let rows = |key: &str| report[key].as_array().into_iter().flatten().cloned();
    table(&mut md, "Summary", "total_events projects models verified honest_falsified blocked_or_crashed", [report["summary"].clone()]);
    table(&mut md, "Model × Effort matrix", "model effort runs verified_rate honest_falsified blocked_or_crashed median_wall_secs p95_wall_secs qa_precision qa_samples pending_questions_total fplint_clean_rate end_to_end_verified_rate", rows("model_matrix"));
    if report["has_attributed_pairs"] == true {
        table(&mut md, "Pair matrix (Coordinator → Worker)", "coordinator model effort runs verified_rate median_wall_secs qa_precision blocked_or_crashed", rows("pair_matrix"));
    }
    let routes = rows("task_class_routing").flat_map(|class| {
        let mut routes = class.get("routes").and_then(Value::as_array).cloned().unwrap_or_default();
        for route in routes.iter_mut().filter_map(Value::as_object_mut) {
            route.insert("task_class".into(), class.get("task_class").cloned().unwrap_or_default());
            if let Some(best) = class.get("recommended")
                && route.get("model") == best.get("model") && route.get("effort") == best.get("effort")
            {
                route.insert("recommended_sample_size".into(), best.get("sample_size").cloned().unwrap_or_default());
            }
        }
        routes
    });
    table(&mut md, "Task-Class routing", "task_class model effort runs verified_rate median_wall_secs qa_precision recommended_sample_size", routes);
    table(&mut md, "Failure-Class promotions", "failure_class incidents projects recommendation", rows("failure_promotions"));
    if report["repeat_rates"].as_array().is_some_and(|a| !a.is_empty()) {
        table(&mut md, "Repeat Failure-Class rates", "campaign_id protocol_version failure_class incidents eligible_attempts repeat_fc_rate_per_10_runs", rows("repeat_rates"));
    }
    md
}

use super::ledger::{self, Event};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn counts(rows: &[&Event]) -> (usize, usize, usize) {
    let count = |outcome| rows.iter().filter(|e| e.outcome == outcome).count();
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
                ("verified_rate".into(), json!(rate(rows.iter().map(|e| e.outcome == "verified")))),
                ("median_wall_secs".into(), json!(ledger::sorted_median(&wall))), ("qa_precision".into(), json!(precision)),
            ].into_iter().collect();
            if full {
                let (_, honest, blocked) = counts(&rows);
                let p95 = (wall.len() - wall.len() / 20).checked_sub(1).and_then(|i| wall.get(i));
                let questions: u64 = rows.iter().filter_map(|e| e.pending_questions.map(u64::from)).sum();
                row.extend([
                    ("honest_falsified".into(), json!(honest)), ("blocked_or_crashed".into(), json!(blocked)),
                    ("p95_wall_secs".into(), json!(p95)), ("qa_samples".into(), json!(samples)),
                    ("pending_questions_total".into(), json!(questions)),
                    ("fplint_clean_rate".into(), json!(rate(rows.iter().filter_map(|e| e.fplint_clean)))),
                    ("end_to_end_verified_rate".into(), json!(rate(rows.iter().filter_map(|e| e.end_to_end_verified)))),
                ]);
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

pub fn synthesize(events: &[Event], project: Option<&str>) -> Value {
    let rows: Vec<_> = events.iter().filter(|e| project.is_none_or(|p| e.project == p)).collect();
    let (verified, honest, blocked) = counts(&rows);
    let projects: BTreeSet<_> = rows.iter().map(|e| &e.project).collect();
    let models: BTreeSet<_> = rows.iter().map(|e| &e.model).collect();
    let mut classes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &e in &rows {
        if let Some(class) = e.task_class.as_deref() {
            classes.entry(class).or_default().push(e);
        }
    }
    json!({
        "summary": {"total_events":rows.len(), "projects":projects, "models":models,
            "honest_falsified":honest, "verified":verified, "blocked_or_crashed":blocked},
        "model_matrix": matrix(rows.iter().copied(), true),
        "task_class_routing": routing(classes),
        "failure_promotions": ledger::recommendations(rows),
    })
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
    table(
        &mut md,
        "Summary",
        "total_events projects models verified honest_falsified blocked_or_crashed",
        [report["summary"].clone()],
    );
    table(
        &mut md,
        "Model × Effort matrix",
        "model effort runs verified_rate honest_falsified blocked_or_crashed median_wall_secs p95_wall_secs qa_precision qa_samples pending_questions_total fplint_clean_rate end_to_end_verified_rate",
        rows("model_matrix"),
    );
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
    table(
        &mut md,
        "Task-Class routing",
        "task_class model effort runs verified_rate median_wall_secs qa_precision recommended_sample_size",
        routes,
    );
    table(
        &mut md,
        "Failure-Class promotions",
        "failure_class incidents projects recommendation",
        rows("failure_promotions"),
    );
    md
}

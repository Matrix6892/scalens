use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Author,
    Reviewer,
    Orchestrator,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub project: String,
    pub model: String,
    pub effort: String,
    pub role: Role,
    pub failure_class: Option<String>,
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub steps: Option<u32>,
    pub wall_secs: Option<f64>,
    pub outcome: String,
}

impl Event {
    pub fn validate(&self) -> Result<(), String> {
        if [&self.project, &self.model, &self.effort, &self.outcome]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err("empty project, model, effort or outcome".into());
        }
        if self.wall_secs.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err("invalid wall_secs".into());
        }
        Ok(())
    }
}

pub fn compress(events: &[Event]) -> Value {
    let mut groups: BTreeMap<&str, Vec<&Event>> = BTreeMap::new();
    for e in events {
        if let Some(class) = e.failure_class.as_deref() {
            groups.entry(class).or_default().push(e);
        }
    }
    let mut recommendations = Vec::new();
    for (class, rows) in groups {
        let projects: BTreeSet<_> = rows.iter().map(|e| &e.project).collect();
        if projects.len() < 2 && rows.len() < 3 {
            continue;
        }
        let recommendation = if rows
            .iter()
            .all(|e| e.outcome == "retired" || e.outcome == "stale")
        {
            "retire_stale"
        } else if class.contains("fplint") || class.contains("rust") {
            "promote_to_fplint"
        } else if class.contains("brief") || class.contains("scope") {
            "promote_to_brief_lint"
        } else {
            "compress_principle"
        };
        recommendations.push(json!({"failure_class":class,"incidents":rows.len(),"projects":projects,"recommendation":recommendation}));
    }
    json!({"recommendations":recommendations})
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let hi = values.len() / 2;
    let lo = values.len().checked_sub(1)? / 2;
    Some(values.get(lo)? / 2. + values.get(hi)? / 2.)
}

fn summary(rows: &[&Event], model: &str, effort: &str) -> Value {
    let (mut bugs, mut cuts, mut samples) = (0.0, 0.0, 0usize);
    let mut partial = false;
    let mut failures = BTreeMap::new();
    for e in rows {
        match (e.verified_bugs, e.paranoia_cut) {
            (Some(b), Some(c)) => {
                bugs += f64::from(b);
                cuts += f64::from(c);
                samples += 1;
            }
            (None, None) => {}
            _ => partial = true,
        }
        *failures
            .entry(e.failure_class.as_deref().unwrap_or("unknown"))
            .or_insert(0usize) += 1;
    }
    let precision = if !partial && samples > 0 && bugs + cuts > 0.0 {
        Some(bugs / (bugs + cuts))
    } else {
        None
    };
    let steps = rows.iter().filter_map(|e| e.steps.map(f64::from)).collect();
    let seconds = rows.iter().filter_map(|e| e.wall_secs).collect();
    json!({"model":model,"effort":effort,"precision":precision,"precision_samples":samples,"median_steps":median(steps),"median_wall_secs":median(seconds),"failure_classes":failures,"events":rows.len()})
}

pub fn panel(events: &[Event]) -> Value {
    let mut groups: BTreeMap<(&str, &str), Vec<&Event>> = BTreeMap::new();
    for e in events {
        groups.entry((&e.model, &e.effort)).or_default().push(e);
    }
    let rows: Vec<_> = groups
        .into_iter()
        .map(|((model, effort), events)| summary(&events, model, effort))
        .collect();
    json!({"panel":rows})
}

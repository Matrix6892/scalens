use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq, Serialize, Deserialize)]
pub enum Severity {
    P0,
    P1,
    P2,
    P3,
    P4,
}

#[derive(Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub file_line: Option<String>,
    pub counterexample: Option<String>,
    pub repro_cmd: Option<String>,
    pub decision_changed: Option<Impact>,
    pub root_cause: Option<String>,
    pub fix_cost_mins: Option<u64>,
    pub value_score: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Impact {
    Flag(bool),
    Detail(String),
}

fn concrete(s: &str) -> bool {
    !matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "" | "none" | "unknown" | "n/a" | "false" | "no" | "tbd"
    )
}

fn cut(f: &Finding) -> Option<&'static str> {
    if !f.counterexample.as_deref().is_some_and(concrete) {
        return Some("missing_counterexample");
    }
    match &f.decision_changed {
        Some(Impact::Flag(true)) => None,
        Some(Impact::Detail(s)) if concrete(s) => None,
        _ => Some("no_decision_impact"),
    }
}

pub fn triage(mut findings: Vec<Finding>, max: usize) -> Result<Value, String> {
    findings.sort_by(|a, b| {
        a.severity.cmp(&b.severity).then_with(|| {
            b.value_score
                .unwrap_or(0.)
                .total_cmp(&a.value_score.unwrap_or(0.))
        })
    });
    let mut ids = BTreeSet::new();
    let mut groups = BTreeMap::new();
    let (mut kept, mut cuts, mut merged) = (Vec::new(), Vec::new(), Vec::new());
    let mut discretionary = 0;
    for f in findings {
        if f.id.trim().is_empty() || !ids.insert(f.id.clone()) {
            return Err("empty or duplicate finding id".into());
        }
        if let Some(reason) = cut(&f) {
            cuts.push(json!({"id":f.id,"decision":"PARANOIA_CUT","reason":reason}));
            continue;
        }
        let root = f
            .root_cause
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(id) = root.and_then(|r| groups.get(r)) {
            merged.push(json!({"id":f.id,"merged_into":id}));
            continue;
        }
        if f.severity != Severity::P0 {
            if discretionary >= max && f.value_score.unwrap_or(0.) < 0.8 {
                cuts.push(json!({"id":f.id,"reason":"discretionary_cap"}));
                continue;
            }
            discretionary += 1;
        }
        if let Some(r) = root {
            groups.insert(r.to_owned(), f.id.clone());
        }
        kept.push(f);
    }
    Ok(json!({"kept":kept,"cut":cuts,"merged":merged}))
}

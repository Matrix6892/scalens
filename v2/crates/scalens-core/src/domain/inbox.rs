use super::{compiler::outcome_starts, ledger::Event};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
pub struct Coordinator {
    pub version: u32,
    pub thread_id: String,
    pub environment_id: Option<String>,
}

#[derive(PartialEq, Serialize, Deserialize)]
pub struct Incident {
    pub event: Event,
    pub summary: Option<String>,
    pub novel: bool,
    pub record_ledger: bool,
}

pub fn sanitize_summary(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(512)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn should_notify(incident: &Incident, rows: &[Event], pending: &[Incident]) -> bool {
    let e = &incident.event;
    if incident.novel
        || e.failure_class.as_deref() == Some("FC-8")
        || outcome_starts(&e.outcome, &["blocked", "crashed", "failed"])
    {
        return true;
    }
    if e.failure_class.is_none() {
        return false;
    }
    let mut ids = BTreeSet::new();
    let candidates = rows
        .iter()
        .chain(pending.iter().map(|i| &i.event))
        .chain([e]);
    candidates
        .filter(|r| r.project == e.project && r.failure_class == e.failure_class)
        .filter(|r| {
            r.incident_id
                .as_deref()
                .or(r.attempt_id.as_deref())
                .is_none_or(|id| ids.insert(id))
        })
        .take(2)
        .count()
        >= 2
}

pub fn aggregate(incidents: &[Incident]) -> Value {
    let mut classes = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    for i in incidents {
        let e = &i.event;
        *classes
            .entry(e.failure_class.as_deref().unwrap_or("unclassified"))
            .or_insert(0usize) += 1;
        let coordinator = e.coordinator.as_deref().unwrap_or("unattributed");
        *pairs.entry((coordinator, &e.model)).or_insert(0usize) += 1;
    }
    let by_class: Vec<_> = classes
        .into_iter()
        .map(|(fc, n)| json!({"failure_class":fc, "incidents":n}))
        .collect();
    let by_pair: Vec<_> = pairs
        .into_iter()
        .map(|((c, m), n)| json!({"coordinator":c, "model":m, "incidents":n}))
        .collect();
    json!({"by_failure_class":by_class, "by_pair":by_pair})
}

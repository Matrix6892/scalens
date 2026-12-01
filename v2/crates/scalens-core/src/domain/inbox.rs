use super::{compiler::outcome_starts, ledger::Event, types::AttemptId};
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "RawCoordinator", into = "RawCoordinator")]
pub struct Coordinator(RawCoordinator);

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCoordinator {
    pub version: u32,
    pub thread_id: String,
    pub environment_id: Option<String>,
}

fn valid_route_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160 && !id.contains("..")
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

impl Coordinator {
    pub fn new(thread_id: String, environment_id: Option<String>) -> Result<Self, &'static str> {
        RawCoordinator { version: 1, thread_id, environment_id }.try_into()
    }
}

impl TryFrom<RawCoordinator> for Coordinator {
    type Error = &'static str;
    fn try_from(raw: RawCoordinator) -> Result<Self, Self::Error> {
        if raw.version == 1 && valid_route_id(&raw.thread_id)
            && raw.environment_id.as_deref().is_none_or(valid_route_id)
        {
            Ok(Self(raw))
        } else {
            Err("invalid coordinator thread or environment ID or version")
        }
    }
}

impl From<Coordinator> for RawCoordinator {
    fn from(record: Coordinator) -> Self { record.0 }
}

impl Deref for Coordinator {
    type Target = RawCoordinator;
    fn deref(&self) -> &Self::Target { &self.0 }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawIncident", into = "RawIncident")]
pub struct Incident(RawIncident);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawIncident {
    // The original inbox format is version 1 with an implicit version.
    #[serde(default = "incident_version", skip_serializing)]
    version: u32,
    pub event: Event,
    pub summary: Option<String>,
    pub novel: bool,
    pub record_ledger: bool,
}

fn incident_version() -> u32 { 1 }

impl Incident {
    pub fn new(event: Event, summary: Option<String>, novel: bool, record_ledger: bool) -> Result<Self, String> {
        RawIncident { version: 1, event, summary, novel, record_ledger }.try_into()
    }
}

impl TryFrom<RawIncident> for Incident {
    type Error = String;
    fn try_from(raw: RawIncident) -> Result<Self, String> {
        if raw.version != 1 {
            return Err("unsupported incident version".into());
        }
        raw.event.incident_id.as_deref().ok_or("missing incident id")?.parse::<AttemptId>()?;
        Ok(Self(raw))
    }
}

impl From<Incident> for RawIncident {
    fn from(incident: Incident) -> Self { incident.0 }
}

impl Deref for Incident {
    type Target = RawIncident;
    fn deref(&self) -> &Self::Target { &self.0 }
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

#[derive(Serialize)]
pub struct InboxAggregate {
    by_failure_class: Vec<ClassCount>,
    by_pair: Vec<PairCount>,
}

#[derive(Serialize)]
struct ClassCount {
    failure_class: String,
    incidents: usize,
}

#[derive(Serialize)]
struct PairCount {
    coordinator: String,
    model: String,
    incidents: usize,
}

pub fn aggregate(incidents: &[Incident]) -> InboxAggregate {
    let mut classes = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    for i in incidents {
        let e = &i.event;
        *classes
            .entry(e.failure_class.as_deref().unwrap_or("unclassified"))
            .or_insert(0usize) += 1;
        let coordinator = e.coordinator.as_deref().unwrap_or("unattributed");
        *pairs.entry((coordinator, e.model.as_str())).or_insert(0usize) += 1;
    }
    let by_class: Vec<_> = classes
        .into_iter()
        .map(|(failure_class, incidents)| ClassCount { failure_class: failure_class.into(), incidents })
        .collect();
    let by_pair: Vec<_> = pairs
        .into_iter()
        .map(|((coordinator, model), incidents)| PairCount { coordinator: coordinator.into(), model: model.into(), incidents })
        .collect();
    InboxAggregate { by_failure_class: by_class, by_pair }
}

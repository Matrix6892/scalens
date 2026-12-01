use super::{ambition::Direction, ledger::Role, receipt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkPacket {
    pub version: u32,
    pub attempt_id: String,
    pub route: Route,
    pub consumer_outcome: String,
    pub input_sha256: String,
    pub writable_paths: Vec<String>,
    pub budget: Budget,
    pub criteria: Vec<Criterion>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub model: String,
    pub effort: String,
    pub role: Role,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub max_minutes: u32,
    pub max_steps: u32,
    pub max_words: u32,
    pub max_rework: u8,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    pub id: String,
    pub metric: String,
    pub unit: String,
    pub direction: Direction,
    pub floor: f64,
    pub ceiling: f64,
    pub gate_tool: String,
}

fn validate_paths(role: &Role, paths: &[String]) -> Result<(), String> {
    match role {
        Role::Reviewer | Role::Watchdog if !paths.is_empty() => return Err("reviewers cannot write".into()),
        Role::Author | Role::Autofix if paths.is_empty() => return Err("authors require writable paths".into()),
        Role::Author | Role::Autofix | Role::Reviewer | Role::Watchdog | Role::Orchestrator => {}
    }
    for path in paths {
        if path.trim().is_empty()
            || path.starts_with('/')
            || path.split('/').any(|part| part == "..")
            || path.contains(['[', ']', '{', '}', '\0'])
        {
            return Err(format!("invalid writable path {path:?}"));
        }
    }
    Ok(())
}

fn validate_criteria(criteria: &[Criterion]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    if criteria.is_empty() {
        return Err("at least one criterion is required".into());
    }
    for c in criteria {
        let ordered = match c.direction {
            Direction::Lower => c.ceiling < c.floor,
            Direction::Higher => c.ceiling > c.floor,
        };
        if c.id.trim().is_empty() || !ids.insert(c.id.trim()) {
            return Err("empty or duplicate criterion ID".into());
        }
        if [&c.metric, &c.unit, &c.gate_tool].iter().any(|s| s.trim().is_empty()) {
            return Err(format!("criterion {} requires metric, unit and gate_tool", c.id));
        }
        if !ordered || !receipt::positive(c.floor) || !receipt::positive(c.ceiling) {
            return Err(format!("invalid floor/ceiling for criterion {}", c.id));
        }
    }
    Ok(())
}

pub fn valid_attempt_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}

impl WorkPacket {
    pub fn compile(mut self) -> Result<(Self, String), String> {
        if self.version != 1 {
            return Err("expected packet version 1".into());
        }
        if !valid_attempt_id(&self.attempt_id) {
            return Err("invalid attempt_id".into());
        }
        self.route.model = self.route.model.trim().into();
        self.route.effort = self.route.effort.trim().into();
        if self.route.model.is_empty() || self.route.effort.is_empty() {
            return Err("route requires model and effort".into());
        }
        self.consumer_outcome = self.consumer_outcome.trim().into();
        if self.consumer_outcome.chars().count() < 12 {
            return Err("consumer_outcome requires a concrete description".into());
        }
        if !receipt::valid_digest(&self.input_sha256) {
            return Err("invalid input_sha256".into());
        }
        self.input_sha256.make_ascii_lowercase();
        validate_paths(&self.route.role, &self.writable_paths)?;
        let b = &self.budget;
        if b.max_minutes == 0
            || b.max_steps == 0
            || b.max_words == 0
            || !(1..=2).contains(&b.max_rework)
        {
            return Err("invalid budget; max_rework must be 1 or 2".into());
        }
        validate_criteria(&self.criteria)?;
        let bytes = serde_json::to_vec(&self).map_err(|err| err.to_string())?;
        Ok((self, receipt::sha256(&bytes)))
    }
}

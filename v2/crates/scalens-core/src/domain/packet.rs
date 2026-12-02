use super::{
    ambition::Direction,
    ledger::Role,
    types::{AttemptId, InputDigest, NonEmpty, PacketDigest, PositiveFinite},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, ops::Deref};

#[derive(Clone, Deserialize, Serialize)]
#[serde(try_from = "RawWorkPacket", into = "RawWorkPacket")]
pub struct WorkPacket(RawWorkPacket);

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawWorkPacket {
    pub version: u32,
    pub attempt_id: AttemptId,
    pub route: Route,
    pub consumer_outcome: NonEmpty,
    pub input_sha256: InputDigest,
    pub writable_paths: Vec<String>,
    pub budget: Budget,
    pub criteria: Vec<Criterion>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub model: NonEmpty,
    pub effort: NonEmpty,
    pub role: Role,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub max_minutes: u32,
    pub max_steps: u32,
    pub max_words: u32,
    pub max_rework: u8,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    pub id: String,
    pub metric: String,
    pub unit: String,
    pub direction: Direction,
    pub floor: PositiveFinite,
    pub ceiling: PositiveFinite,
    pub gate_tool: String,
}

impl TryFrom<RawWorkPacket> for WorkPacket {
    type Error = String;
    fn try_from(raw: RawWorkPacket) -> Result<Self, String> {
        if raw.version != 1 {
            return Err("expected packet version 1".into());
        }
        if raw.consumer_outcome.chars().count() < 12 {
            return Err("consumer_outcome requires a concrete description".into());
        }
        match raw.route.role {
            Role::Reviewer | Role::Watchdog if !raw.writable_paths.is_empty() => {
                return Err("reviewers cannot write".into());
            }
            Role::Author | Role::Autofix if raw.writable_paths.is_empty() => {
                return Err("authors require writable paths".into());
            }
            Role::Reviewer | Role::Watchdog | Role::Author | Role::Autofix | Role::Orchestrator => {}
        }
        for path in &raw.writable_paths {
            if path.trim().is_empty()
                || path.starts_with('/')
                || path.split('/').any(|p| p == "..")
                || path.contains(['[', ']', '{', '}', '\0'])
            {
                return Err(format!("invalid writable path {path:?}"));
            }
        }
        let b = &raw.budget;
        if b.max_minutes == 0 || b.max_steps == 0 || b.max_words == 0 || !(1..=2).contains(&b.max_rework) {
            return Err("invalid budget; max_rework must be 1 or 2".into());
        }
        if raw.criteria.is_empty() {
            return Err("at least one criterion is required".into());
        }
        let mut ids = BTreeSet::new();
        for c in &raw.criteria {
            if c.id.trim().is_empty() || !ids.insert(c.id.trim()) {
                return Err("empty or duplicate criterion ID".into());
            }
            if [&c.metric, &c.unit, &c.gate_tool].iter().any(|s| s.trim().is_empty()) {
                return Err(format!("criterion {} requires metric, unit and gate_tool", c.id));
            }
            if !c.direction.at_least_as_good(c.ceiling.into(), c.floor.into()) || c.ceiling == c.floor {
                return Err(format!("invalid floor/ceiling for criterion {}", c.id));
            }
        }
        Ok(Self(raw))
    }
}

impl From<WorkPacket> for RawWorkPacket {
    fn from(packet: WorkPacket) -> Self {
        packet.0
    }
}

impl Deref for WorkPacket {
    type Target = RawWorkPacket;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// ```compile_fail
/// use scalens_core::domain::{packet::{CompiledPacket, WorkPacket}, types::PacketDigest};
/// fn forge(packet: WorkPacket, packet_sha256: PacketDigest) -> CompiledPacket {
///     CompiledPacket { packet, packet_sha256 }
/// }
/// ```
pub struct CompiledPacket {
    packet: WorkPacket,
    packet_sha256: PacketDigest,
}

impl CompiledPacket {
    pub fn packet(&self) -> &WorkPacket {
        &self.packet
    }
    pub fn digest(&self) -> &PacketDigest {
        &self.packet_sha256
    }
    pub(super) fn into_parts(self) -> (RawWorkPacket, PacketDigest) {
        (self.packet.into(), self.packet_sha256)
    }
}

impl WorkPacket {
    pub fn compile(self) -> Result<CompiledPacket, String> {
        let bytes = serde_json::to_vec(&self).map_err(|err| err.to_string())?;
        Ok(CompiledPacket { packet: self, packet_sha256: PacketDigest::hash(&bytes) })
    }
}

pub fn is_ms_unit(unit: &str) -> bool {
    matches!(unit.trim().to_ascii_lowercase().as_str(), "ms" | "millis" | "millisecond" | "milliseconds")
}

impl Criterion {
    pub fn checked_baseline(&self, baseline: Option<f64>) -> Result<PositiveFinite, String> {
        let baseline = baseline.map(PositiveFinite::try_from).transpose()?.unwrap_or(self.floor);
        if self.direction.at_least_as_good(baseline.into(), self.floor.into()) {
            Ok(baseline)
        } else {
            Err("baseline override cannot loosen packet criterion floor".into())
        }
    }

    pub fn meets_floor(&self, observed: f64) -> bool {
        observed.is_finite() && observed >= 0. && self.direction.at_least_as_good(observed, self.floor.into())
    }
}

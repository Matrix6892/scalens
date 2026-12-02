use super::{
    admit::{self, AdmissionReport, DataClass, Request},
    ambition::Direction,
    ledger::Role,
    packet::{Budget, Criterion, RawWorkPacket, Route, WorkPacket},
    types::{AttemptId, InputDigest},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BTreeMap};

pub const STAGE0: &str = "ambition-stage0";
pub const DIRECTIVE: &str = "Stage 0 · Ambition Engine v2. Apply Anti-RL-Incrementalism: reject +5% local patches as the ambition target. Build a First-Principles Physical-Limit Ceiling Map: distinguish measured AT_CEILING from EXTREME_HEADROOM and test hypotheses up to 50,000x against physical limits and the end-to-end bottleneck. Order waves by Strategic Profit x Unlock-Multiplier and explain the dependencies. Engage the Anti-Hype Empiricism Lock: bind each claim to the frozen baseline, a reproducible measurement, a quality floor, and a falsification or rollback trigger. Keep Stage 0 read-only.";

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Standard,
    Ambition,
}

impl Mode {
    pub fn task_class(self) -> &'static str {
        match self {
            Self::Standard => "kickoff",
            Self::Ambition => STAGE0,
        }
    }
}

#[derive(Deserialize)]
pub struct Scan {
    pub files: usize,
    pub monoliths: BTreeMap<String, usize>,
}

#[derive(Serialize)]
pub struct ScanSummary {
    pub files: usize,
    pub monolith_count: usize,
    top_monoliths: Vec<Monolith>,
}

#[derive(Serialize)]
struct Monolith {
    path: String,
    loc: usize,
}

impl From<Scan> for ScanSummary {
    fn from(scan: Scan) -> Self {
        let monolith_count = scan.monoliths.len();
        let mut top: Vec<_> = scan.monoliths.into_iter().collect();
        top.sort_by_key(|(_, loc)| Reverse(*loc));
        Self {
            files: scan.files,
            monolith_count,
            top_monoliths: top
                .into_iter()
                .take(5)
                .map(|(path, loc)| Monolith { path, loc })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub struct CoverageSummary {
    pub rows: usize,
    pub complete_attribution: usize,
    pub unknown_fc_count: usize,
}

// The existing coverage report keeps its internals private. Read its stable JSON projection.
#[derive(Deserialize)]
pub struct Coverage {
    rows: usize,
    fields: CoverageFields,
    unknown_by_fc: Vec<UnknownFc>,
}

#[derive(Deserialize)]
struct UnknownFc {
    #[serde(rename = "failure_class")]
    _failure_class: String,
}

#[derive(Deserialize)]
struct CoverageFields {
    complete_attribution: usize,
}

impl From<Coverage> for CoverageSummary {
    fn from(report: Coverage) -> Self {
        Self {
            rows: report.rows,
            complete_attribution: report.fields.complete_attribution,
            unknown_fc_count: report.unknown_by_fc.len(),
        }
    }
}

#[derive(Serialize)]
pub struct Baseline {
    pub scan_summary: ScanSummary,
    pub coverage_summary: CoverageSummary,
    pub input_sha256: InputDigest,
}

impl Baseline {
    pub fn new(
        project: &str,
        scan: ScanSummary,
        coverage: CoverageSummary,
    ) -> serde_json::Result<Self> {
        let input = serde_json::to_vec(&(
            project,
            scan.files,
            scan.monolith_count,
            coverage.rows,
            coverage.complete_attribution,
        ))?;
        Ok(Self {
            scan_summary: scan,
            coverage_summary: coverage,
            input_sha256: InputDigest::hash(&input),
        })
    }

    pub fn receipt_fields(&self, id: &AttemptId, separator: &str, quote: &str) -> String {
        let scan = &self.scan_summary;
        let coverage = &self.coverage_summary;
        [
            format!("attempt={id}"),
            format!("baseline={}", self.short_digest(12)),
            format!("files={}", scan.files),
            format!("monoliths={}", scan.monolith_count),
            format!(
                "coverage={}/{}",
                coverage.complete_attribution, coverage.rows
            ),
        ]
        .map(|field| format!("{quote}{field}{quote}"))
        .join(separator)
    }

    pub fn short_digest(&self, width: usize) -> &str {
        self.input_sha256.get(..width).unwrap_or(&self.input_sha256)
    }
}

pub fn admission(model: &str, effort: Option<&str>) -> AdmissionReport {
    admit::preflight(&Request {
        model: model.into(),
        effort: effort.map(str::to_owned),
        role: Some("orchestrator".into()),
        data_class: DataClass::Private,
        active_slots: 0,
        slot_cap: None,
        free_qa_headroom: 0,
        depth: 0,
    })
    .report()
}

pub fn packet(
    id: AttemptId,
    baseline: InputDigest,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<WorkPacket, String> {
    RawWorkPacket {
        version: 1,
        attempt_id: id,
        route: Route {
            model: model.unwrap_or("local").to_owned().try_into()?,
            effort: effort.unwrap_or("unspecified").to_owned().try_into()?,
            role: Role::Orchestrator,
        },
        consumer_outcome: "Freeze a measured project baseline for the coordinator."
            .to_owned()
            .try_into()?,
        input_sha256: baseline,
        writable_paths: Vec::new(),
        budget: Budget {
            max_minutes: 1,
            max_steps: 5,
            max_words: 800,
            max_rework: 1,
        },
        criteria: vec![Criterion {
            id: "stage0".into(),
            metric: "baseline_wall_ms".into(),
            unit: "ms".into(),
            direction: Direction::Lower,
            floor: 60_000.0.try_into()?,
            ceiling: 100.0.try_into()?,
            gate_tool: "scalens-v3".into(),
        }],
    }
    .try_into()
}

#[derive(Serialize)]
pub struct Receipt {
    pub version: u8,
    pub mode: Mode,
    pub project: String,
    pub attempt_id: AttemptId,
    pub attempt_opened: bool,
    #[serde(flatten)]
    pub baseline: Baseline,
    pub admission: Option<AdmissionReport>,
    pub receipt_line: String,
    pub close_command: Option<String>,
    pub stage0_directive: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_is_read_only_and_binds_baseline() {
        let digest = InputDigest::hash(b"baseline");
        let packet = packet("test".parse().unwrap(), digest.clone(), None, None).unwrap();
        assert_eq!(packet.input_sha256, digest);
        assert!(packet.writable_paths.is_empty());
        assert_eq!(packet.criteria[0].id, "stage0");
        assert_eq!(packet.criteria[0].gate_tool, "scalens-v3");
        assert!(packet.criteria[0].meets_floor(60_000.0));
        assert!(!packet.criteria[0].meets_floor(60_001.0));
        assert_eq!(f64::from(packet.criteria[0].ceiling), 100.0);
        assert!(packet.compile().is_ok());
    }
}

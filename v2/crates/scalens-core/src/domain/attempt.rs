use super::{
    ledger::{Event, Role},
    packet::CompiledPacket,
    receipt::{GateReceipt, VerifiedGateReceipt},
    types::{AttemptId, InputDigest, Millis, NonNegativeFinite, PacketDigest, ReceiptDigest},
};
use serde::{Deserialize, Serialize};
use std::{ops::Deref, str::FromStr, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Started,
    Ambiguous,
    Completed,
    Quarantined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptOutcome {
    Verified,
    FalsifiedHonest,
    Rework,
    Blocked,
    Crashed,
    Failed,
}

impl AttemptOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::FalsifiedHonest => "falsified_honest",
            Self::Rework => "rework",
            Self::Blocked => "blocked",
            Self::Crashed => "crashed",
            Self::Failed => "failed",
        }
    }

    fn status(self) -> Status {
        match self {
            Self::Verified | Self::FalsifiedHonest | Self::Rework => Status::Completed,
            Self::Blocked | Self::Crashed | Self::Failed => Status::Quarantined,
        }
    }
}

impl FromStr for AttemptOutcome {
    type Err = String;
    fn from_str(outcome: &str) -> Result<Self, String> {
        use AttemptOutcome::*;
        [Verified, FalsifiedHonest, Rework, Blocked, Crashed, Failed]
            .into_iter()
            .find(|value| value.as_str() == outcome)
            .ok_or_else(|| "unknown attempt outcome".into())
    }
}

#[derive(Clone)]
enum Phase {
    Started,
    Ambiguous,
    Completed(Terminal),
    Quarantined(Terminal),
}

#[derive(Clone)]
struct Terminal {
    finished_unix_ms: Millis,
    wall_secs: NonNegativeFinite,
    outcome: AttemptOutcome,
    receipt_sha256: Option<ReceiptDigest>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(try_from = "RawAttemptRecord", into = "RawAttemptRecord")]
pub struct AttemptRecord {
    details: Details,
    phase: Phase,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Details {
    pub version: u32,
    pub attempt_id: AttemptId,
    pub project: String,
    pub task_class: Option<String>,
    pub packet_sha256: PacketDigest,
    pub input_sha256: InputDigest,
    pub model: String,
    pub effort: String,
    pub role: Role,
    pub worktree: Option<String>,
    pub started_unix_ms: Millis,
    pub rework_count: u8,
    pub pending_questions: u32,
    pub fplint_clean: Option<bool>,
    pub end_to_end_verified: Option<bool>,
    pub failure_class: Option<String>,
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub multiplier: Option<NonNegativeFinite>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawAttemptRecord {
    #[serde(flatten)]
    details: Details,
    status: Status,
    finished_unix_ms: Option<Millis>,
    wall_secs: Option<NonNegativeFinite>,
    outcome: Option<String>,
    receipt_sha256: Option<ReceiptDigest>,
}

impl TryFrom<RawAttemptRecord> for AttemptRecord {
    type Error = String;
    fn try_from(raw: RawAttemptRecord) -> Result<Self, String> {
        let d = &raw.details;
        if d.version != 1 || [&d.project, &d.model, &d.effort].iter().any(|s| s.trim().is_empty()) {
            return Err("invalid attempt version or empty project, model or effort".into());
        }
        let phase = match (raw.status, raw.finished_unix_ms, raw.wall_secs, raw.outcome.as_deref(), raw.receipt_sha256)
        {
            (Status::Started, None, None, None, None) => Phase::Started,
            (Status::Ambiguous, None, None, Some("pending_reconciliation"), None) => Phase::Ambiguous,
            (
                status @ (Status::Completed | Status::Quarantined),
                Some(finished_unix_ms),
                Some(wall_secs),
                Some(outcome),
                receipt_sha256,
            ) => {
                let outcome: AttemptOutcome = outcome.parse()?;
                if outcome.status() != status {
                    return Err("attempt outcome does not match status".into());
                }
                // Legacy verified journals can predate the receipt requirement.
                let terminal = Terminal { finished_unix_ms, wall_secs, outcome, receipt_sha256 };
                if status == Status::Completed { Phase::Completed(terminal) } else { Phase::Quarantined(terminal) }
            }
            _ => return Err("inconsistent attempt lifecycle fields".into()),
        };
        Ok(Self { details: raw.details, phase })
    }
}

impl From<AttemptRecord> for RawAttemptRecord {
    fn from(record: AttemptRecord) -> Self {
        let (status, terminal, outcome) = match record.phase {
            Phase::Started => (Status::Started, None, None),
            Phase::Ambiguous => (Status::Ambiguous, None, Some("pending_reconciliation")),
            Phase::Completed(ref t) => (Status::Completed, Some(t), Some(t.outcome.as_str())),
            Phase::Quarantined(ref t) => (Status::Quarantined, Some(t), Some(t.outcome.as_str())),
        };
        Self {
            details: record.details,
            status,
            outcome: outcome.map(str::to_owned),
            finished_unix_ms: terminal.map(|t| t.finished_unix_ms),
            wall_secs: terminal.map(|t| t.wall_secs),
            receipt_sha256: terminal.and_then(|t| t.receipt_sha256.clone()),
        }
    }
}

impl Deref for AttemptRecord {
    type Target = Details;
    fn deref(&self) -> &Details {
        &self.details
    }
}

pub struct Start {
    pub project: String,
    pub task_class: Option<String>,
    pub worktree: Option<String>,
    pub started_unix_ms: Millis,
}

pub fn start(packet: CompiledPacket, input: Start) -> Result<AttemptRecord, String> {
    if input.project.trim().is_empty() {
        return Err("empty project".into());
    }
    let (packet, packet_sha256) = packet.into_parts();
    let details = Details {
        version: 1,
        attempt_id: packet.attempt_id,
        project: input.project,
        task_class: input.task_class,
        packet_sha256,
        input_sha256: packet.input_sha256,
        model: packet.route.model.into(),
        effort: packet.route.effort.into(),
        role: packet.route.role,
        worktree: input.worktree,
        started_unix_ms: input.started_unix_ms,
        rework_count: 0,
        pending_questions: 0,
        fplint_clean: None,
        end_to_end_verified: None,
        failure_class: None,
        verified_bugs: None,
        paranoia_cut: None,
        multiplier: None,
    };
    Ok(AttemptRecord { details, phase: Phase::Started })
}

pub fn recover(mut record: AttemptRecord) -> Result<AttemptRecord, String> {
    match record.phase {
        Phase::Started | Phase::Ambiguous => record.phase = Phase::Ambiguous,
        Phase::Completed(_) | Phase::Quarantined(_) => return Err("cannot recover terminal attempt".into()),
    }
    Ok(record)
}

/// ```compile_fail
/// use scalens_core::domain::{attempt::FinishEvidence, receipt::GateReceipt};
/// fn wrong(receipt: GateReceipt) -> FinishEvidence { FinishEvidence::Verified(receipt) }
/// ```
/// ```compile_fail
/// use scalens_core::domain::attempt::FinishEvidence;
/// let _ = FinishEvidence::Verified(None);
/// ```
pub enum FinishEvidence {
    Verified(VerifiedGateReceipt),
    FalsifiedHonest(Option<GateReceipt>),
    Rework(Option<GateReceipt>),
    Blocked(Option<GateReceipt>),
    Crashed(Option<GateReceipt>),
    Failed(Option<GateReceipt>),
}

impl FinishEvidence {
    pub fn new(outcome: AttemptOutcome, receipt: Option<GateReceipt>) -> Result<Self, String> {
        Ok(match outcome {
            AttemptOutcome::Verified => {
                Self::Verified(receipt.ok_or("verified outcome requires --receipt")?.verify_floor()?)
            }
            AttemptOutcome::FalsifiedHonest => Self::FalsifiedHonest(receipt),
            AttemptOutcome::Rework => Self::Rework(receipt),
            AttemptOutcome::Blocked => Self::Blocked(receipt),
            AttemptOutcome::Crashed => Self::Crashed(receipt),
            AttemptOutcome::Failed => Self::Failed(receipt),
        })
    }

    fn binding(&self) -> (AttemptOutcome, Option<&GateReceipt>) {
        match self {
            Self::Verified(r) => (AttemptOutcome::Verified, Some(r.receipt())),
            Self::FalsifiedHonest(r) => (AttemptOutcome::FalsifiedHonest, r.as_ref()),
            Self::Rework(r) => (AttemptOutcome::Rework, r.as_ref()),
            Self::Blocked(r) => (AttemptOutcome::Blocked, r.as_ref()),
            Self::Crashed(r) => (AttemptOutcome::Crashed, r.as_ref()),
            Self::Failed(r) => (AttemptOutcome::Failed, r.as_ref()),
        }
    }
}

impl AttemptRecord {
    fn matches_event(&self, event: &Event, outcome: AttemptOutcome) -> bool {
        event.project == self.project
            && event.model == self.model
            && event.effort == self.effort
            && event.role == self.role
            && event.attempt_id.as_deref() == Some(self.attempt_id.as_str())
            && event.outcome.as_str() == outcome.as_str()
    }

    pub fn check_event(&self, event: &Event, outcome: AttemptOutcome) -> Result<(), String> {
        if self.matches_event(event, outcome) && event.task_class == self.task_class {
            Ok(())
        } else {
            Err("telemetry-event identity or outcome mismatches open attempt".into())
        }
    }

    pub fn check_pending_intent(&self, event: &Event, existing: Option<&Self>) -> Result<(), String> {
        let outcome = match &self.phase {
            Phase::Completed(t) | Phase::Quarantined(t) => t.outcome,
            Phase::Started | Phase::Ambiguous => return Err("pending finish intent must be terminal".into()),
        };
        if !self.matches_event(event, outcome) {
            return Err("pending finish record mismatches intent event".into());
        }
        if let Some(prior) = existing
            && (prior.attempt_id != self.attempt_id
                || prior.project != self.project
                || prior.packet_sha256 != self.packet_sha256
                || prior.input_sha256 != self.input_sha256
                || prior.model != self.model
                || prior.effort != self.effort
                || prior.role != self.role)
        {
            return Err("pending finish record mismatches stored attempt".into());
        }
        Ok(())
    }
}

pub fn finish(
    mut record: AttemptRecord,
    mut event: Event,
    finished_unix_ms: Millis,
    evidence: FinishEvidence,
) -> Result<(AttemptRecord, Event), String> {
    if matches!(record.phase, Phase::Completed(_) | Phase::Quarantined(_)) {
        return Err("attempt already terminal".into());
    }
    let (outcome, gate) = evidence.binding();
    // Task-class flags can supply or replace metadata at finish. File telemetry is
    // checked against the original class before calling finish.
    if !record.matches_event(&event, outcome) {
        return Err("telemetry-event identity or outcome mismatches open attempt".into());
    }
    if gate.is_some_and(|g| {
        g.attempt_id != record.attempt_id
            || g.packet_sha256 != record.packet_sha256
            || g.input_sha256 != record.input_sha256
    }) {
        return Err("receipt attempt_id, packet_sha256 or input_sha256 mismatch".into());
    }
    let elapsed = Duration::from_millis(finished_unix_ms.0.saturating_sub(record.started_unix_ms.0));
    let elapsed = NonNegativeFinite::try_from(elapsed.as_secs_f64())?;
    event.finish_telemetry(elapsed);
    let terminal = Terminal {
        finished_unix_ms,
        wall_secs: event.wall_secs.unwrap_or(elapsed),
        outcome,
        receipt_sha256: gate.map(|g| g.digest().clone()),
    };
    record.phase =
        if outcome.status() == Status::Completed { Phase::Completed(terminal) } else { Phase::Quarantined(terminal) };
    let d = &mut record.details;
    d.task_class.clone_from(&event.task_class);
    d.rework_count = event.rework_count.unwrap_or_default();
    d.pending_questions = event.pending_questions.unwrap_or_default();
    d.fplint_clean = event.fplint_clean;
    d.end_to_end_verified = event.end_to_end_verified;
    d.failure_class.clone_from(&event.failure_class);
    d.verified_bugs = event.verified_bugs;
    d.paranoia_cut = event.paranoia_cut;
    d.multiplier = event.multiplier;
    Ok((record, event))
}

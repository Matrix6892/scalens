use super::{
    ledger::{Event, Role},
    packet::{WorkPacket, valid_attempt_id},
    receipt,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptStatus {
    Started,
    Ambiguous,
    Completed,
    Quarantined,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptRecord {
    pub version: u32,
    pub attempt_id: String,
    pub project: String,
    pub task_class: Option<String>,
    pub packet_sha256: String,
    pub input_sha256: String,
    pub model: String,
    pub effort: String,
    pub role: Role,
    pub worktree: Option<String>,
    pub status: AttemptStatus,
    pub started_unix_ms: u64,
    pub finished_unix_ms: Option<u64>,
    pub wall_secs: Option<f64>,
    pub outcome: Option<String>,
    pub receipt_sha256: Option<String>,
    pub rework_count: u8,
    pub pending_questions: u32,
    pub fplint_clean: Option<bool>,
    pub end_to_end_verified: Option<bool>,
    pub failure_class: Option<String>,
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub multiplier: Option<f64>,
}

pub struct Start {
    pub project: String,
    pub task_class: Option<String>,
    pub worktree: Option<String>,
    pub packet_sha256: String,
    pub started_unix_ms: u64,
}

pub fn start(packet: WorkPacket, input: Start) -> Result<AttemptRecord, String> {
    if !valid_attempt_id(&packet.attempt_id) || input.project.trim().is_empty() {
        return Err("invalid attempt_id or empty project".into());
    }
    if !receipt::valid_digest(&input.packet_sha256) || !receipt::valid_digest(&packet.input_sha256)
    {
        return Err("invalid packet_sha256 or input_sha256".into());
    }
    Ok(AttemptRecord {
        version: 1,
        attempt_id: packet.attempt_id,
        project: input.project,
        task_class: input.task_class,
        packet_sha256: input.packet_sha256,
        input_sha256: packet.input_sha256,
        model: packet.route.model,
        effort: packet.route.effort,
        role: packet.route.role,
        worktree: input.worktree,
        status: AttemptStatus::Started,
        started_unix_ms: input.started_unix_ms,
        finished_unix_ms: None,
        wall_secs: None,
        outcome: None,
        receipt_sha256: None,
        rework_count: 0,
        pending_questions: 0,
        fplint_clean: None,
        end_to_end_verified: None,
        failure_class: None,
        verified_bugs: None,
        paranoia_cut: None,
        multiplier: None,
    })
}

pub fn recover(mut record: AttemptRecord) -> Result<AttemptRecord, String> {
    match record.status {
        AttemptStatus::Started => {
            record.status = AttemptStatus::Ambiguous;
            record.outcome = Some("pending_reconciliation".into());
        }
        AttemptStatus::Ambiguous => {}
        AttemptStatus::Completed | AttemptStatus::Quarantined => {
            return Err("cannot recover terminal attempt".into());
        }
    }
    Ok(record)
}

pub fn finish(
    mut record: AttemptRecord,
    mut event: Event,
    finished_unix_ms: u64,
    gate: Option<receipt::GateReceipt>,
) -> Result<(AttemptRecord, Event), String> {
    use AttemptStatus::*;
    if matches!(record.status, Completed | Quarantined) {
        return Err("attempt already terminal".into());
    }
    record.status = match event.outcome.as_str() {
        "verified" | "falsified_honest" | "rework" => Completed,
        "blocked" | "crashed" | "failed" => Quarantined,
        _ => return Err("unknown attempt outcome".into()),
    };
    if let Some(gate) = gate {
        if gate.attempt_id != record.attempt_id || gate.packet_sha256 != record.packet_sha256 {
            return Err("receipt attempt_id or packet_sha256 mismatch".into());
        }
        if event.outcome == "verified" {
            receipt::verify_gate(&gate)?;
        } else {
            receipt::verify_gate_digest(&gate)?;
        }
        record.receipt_sha256 = Some(gate.receipt_sha256);
    }
    event.wall_secs.get_or_insert_with(|| {
        std::time::Duration::from_millis(finished_unix_ms.saturating_sub(record.started_unix_ms))
            .as_secs_f64()
    });
    event.rework_count = Some(event.rework_count.unwrap_or_default());
    event.pending_questions = Some(event.pending_questions.unwrap_or_default());
    event.validate()?;
    record.finished_unix_ms = Some(finished_unix_ms);
    record.wall_secs = event.wall_secs;
    record.outcome = Some(event.outcome.clone());
    record.task_class.clone_from(&event.task_class);
    record.rework_count = event.rework_count.unwrap_or_default();
    record.pending_questions = event.pending_questions.unwrap_or_default();
    record.fplint_clean = event.fplint_clean;
    record.end_to_end_verified = event.end_to_end_verified;
    record.failure_class.clone_from(&event.failure_class);
    record.verified_bugs = event.verified_bugs;
    record.paranoia_cut = event.paranoia_cut;
    record.multiplier = event.multiplier;
    Ok((record, event))
}

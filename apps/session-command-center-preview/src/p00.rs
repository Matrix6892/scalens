//! Deterministic P00 Critic/Sol adjudication and closure-candidate ownership.
//!
//! External Python/Node checkpoint, Git and snapshot tools are transitional
//! process adapters: their runs arrive here only as digest-bound
//! `bootstrap_external` evidence. This module validates that evidence,
//! adjudicates findings and emits an immutable [`P00ClosureCandidate`]. It
//! never executes adapters, writes Git or persists files, and the adapter
//! internals remain outside Rust enforcement.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceOrigin {
    BootstrapExternal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterStep {
    pub label: String,
    pub origin: EvidenceOrigin,
    pub executable_sha256: String,
    pub script_sha256: String,
    pub argv_sha256: String,
    pub input_sha256: String,
    pub output_sha256: String,
    pub exit_code: i32,
}

impl AdapterStep {
    fn verify(&self) -> Result<(), P00Error> {
        if self.origin != EvidenceOrigin::BootstrapExternal {
            return Err(P00Error::ForeignEvidenceOrigin);
        }
        if self.label.trim().is_empty() || self.label != self.label.trim() {
            return Err(P00Error::InvalidAdapterIdentity);
        }
        for (field, value) in [
            ("executable_sha256", &self.executable_sha256),
            ("script_sha256", &self.script_sha256),
            ("argv_sha256", &self.argv_sha256),
            ("input_sha256", &self.input_sha256),
            ("output_sha256", &self.output_sha256),
        ] {
            require_64_hex(field, value)?;
        }
        if self.exit_code != 0 {
            return Err(P00Error::NonZeroExit {
                label: self.label.clone(),
                exit: self.exit_code,
            });
        }
        Ok(())
    }
}

/// Typed projection of the external checkpoint verifier receipt plus the
/// digest of the real checkpoint file that receipt verified.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointEvidence {
    pub origin: EvidenceOrigin,
    pub valid: bool,
    pub state: String,
    pub repair_count: u8,
    pub active_artifact_epoch: String,
    pub last_entry_digest: String,
    pub checkpoint_sha256: String,
    pub verifier: AdapterStep,
}

pub fn verify_checkpoint(checkpoint: &CheckpointEvidence) -> Result<String, P00Error> {
    if checkpoint.origin != EvidenceOrigin::BootstrapExternal {
        return Err(P00Error::ForeignEvidenceOrigin);
    }
    if !checkpoint.valid {
        return Err(P00Error::CheckpointNotValid);
    }
    if checkpoint.state != "accepted" {
        return Err(P00Error::CheckpointNotAccepted {
            state: checkpoint.state.clone(),
        });
    }
    if checkpoint.repair_count > 1 {
        return Err(P00Error::CheckpointRepairCountInvalid {
            repair_count: checkpoint.repair_count,
        });
    }
    for (field, value) in [
        ("active_artifact_epoch", &checkpoint.active_artifact_epoch),
        ("last_entry_digest", &checkpoint.last_entry_digest),
        ("checkpoint_sha256", &checkpoint.checkpoint_sha256),
    ] {
        require_64_hex(field, value)?;
    }
    checkpoint.verifier.verify()?;
    if checkpoint.verifier.input_sha256 != checkpoint.checkpoint_sha256 {
        return Err(P00Error::VerifierInputMismatch);
    }
    Ok(checkpoint.checkpoint_sha256.clone())
}

fn require_64_hex(field: &'static str, value: &str) -> Result<(), P00Error> {
    if value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        Ok(())
    } else {
        Err(P00Error::InvalidDigest { field })
    }
}

fn is_hex40(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenGate {
    pub name: String,
    pub epoch: String,
    pub passed: bool,
    pub evidence_sha256: String,
}

impl FrozenGate {
    fn validate(&self) -> Result<(), P00Error> {
        if self.name.trim().is_empty() {
            return Err(P00Error::InvalidGate {
                detail: "gate identity is blank",
            });
        }
        if !is_64_hex(&self.evidence_sha256) {
            return Err(P00Error::InvalidGate {
                detail: "gate evidence digest must be exactly 64 lowercase hex characters",
            });
        }
        Ok(())
    }
}

fn is_64_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolAdjudication {
    pub finding_id: String,
    pub confirmed: bool,
    pub adjudicated_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub repairable: bool,
    pub detail: String,
    pub sol_adjudications: Vec<SolAdjudication>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewRequest {
    pub epoch: String,
    pub worker: String,
    pub critic: String,
    pub sol: String,
    pub gates: Vec<FrozenGate>,
    pub findings: Vec<Finding>,
    pub completed_repairs: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Accept,
    OneRepair,
    Reject,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    FailedGate { gate: String },
    ConfirmedNonRepairableFinding { finding_id: String },
    RepairExhausted { finding_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOutcome {
    Accept,
    OneRepair { finding_id: String },
    Reject { reason: RejectReason },
}

pub fn review(request: &ReviewRequest) -> Result<ReviewOutcome, P00Error> {
    if request.worker.trim().is_empty()
        || request.critic.trim().is_empty()
        || request.sol.trim().is_empty()
    {
        return Err(P00Error::BlankActor);
    }
    if request.critic == request.worker {
        return Err(P00Error::SelfCritic);
    }
    if request.sol == request.worker {
        return Err(P00Error::DuplicateActor {
            detail: "sol equals worker",
        });
    }
    if request.sol == request.critic {
        return Err(P00Error::DuplicateActor {
            detail: "sol equals critic",
        });
    }
    if request.completed_repairs > 1 {
        return Err(P00Error::RepairCeilingExceeded {
            completed_repairs: request.completed_repairs,
        });
    }
    if request.gates.is_empty() {
        return Err(P00Error::NoFrozenGates);
    }
    for gate in &request.gates {
        gate.validate()?;
    }
    let mut seen_ids = BTreeSet::new();
    for finding in &request.findings {
        if finding.id.trim().is_empty() {
            return Err(P00Error::BlankFindingId);
        }
        if !seen_ids.insert(finding.id.as_str()) {
            return Err(P00Error::DuplicateFindingId {
                finding_id: finding.id.clone(),
            });
        }
        let sole = match finding.sol_adjudications.as_slice() {
            [] => {
                return Err(P00Error::MissingSolAdjudication {
                    finding_id: finding.id.clone(),
                });
            }
            [single] => single,
            _ => {
                return Err(P00Error::DuplicateSolAdjudication {
                    finding_id: finding.id.clone(),
                });
            }
        };
        if sole.finding_id != finding.id || sole.adjudicated_by != request.sol {
            return Err(P00Error::MissingSolAdjudication {
                finding_id: finding.id.clone(),
            });
        }
    }
    for gate in &request.gates {
        if !gate.passed || gate.epoch != request.epoch {
            return Ok(ReviewOutcome::Reject {
                reason: RejectReason::FailedGate {
                    gate: gate.name.clone(),
                },
            });
        }
    }
    let mut confirmed_repairable: Option<&Finding> = None;
    let mut confirmed_nonrepairable: Option<&Finding> = None;
    for finding in &request.findings {
        let sole = &finding.sol_adjudications[0];
        if sole.confirmed {
            if finding.repairable {
                if confirmed_repairable.is_none() {
                    confirmed_repairable = Some(finding);
                }
            } else {
                confirmed_nonrepairable = Some(finding);
            }
        }
    }
    if let Some(finding) = confirmed_nonrepairable {
        return Ok(ReviewOutcome::Reject {
            reason: RejectReason::ConfirmedNonRepairableFinding {
                finding_id: finding.id.clone(),
            },
        });
    }
    if let Some(finding) = confirmed_repairable {
        if request.completed_repairs >= 1 {
            return Ok(ReviewOutcome::Reject {
                reason: RejectReason::RepairExhausted {
                    finding_id: finding.id.clone(),
                },
            });
        }
        return Ok(ReviewOutcome::OneRepair {
            finding_id: finding.id.clone(),
        });
    }
    Ok(ReviewOutcome::Accept)
}

/// Durable evidence handle per required cost dimension. Rust enforces only
/// that every dimension carries a nonblank handle; unknown measurements stay
/// explicit inside the referenced evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompleteCostEvidence {
    pub first_pass: String,
    pub rework: String,
    pub wall_time: String,
    pub model_usage: String,
    pub cache_reads: String,
    pub waiting: String,
    pub critic: String,
    pub sol_review: String,
    pub integration: String,
    pub escaped_defects: String,
}

impl CompleteCostEvidence {
    fn validate(&self) -> Result<(), P00Error> {
        for (dimension, handle) in [
            ("first_pass", &self.first_pass),
            ("rework", &self.rework),
            ("wall_time", &self.wall_time),
            ("model_usage", &self.model_usage),
            ("cache_reads", &self.cache_reads),
            ("waiting", &self.waiting),
            ("critic", &self.critic),
            ("sol_review", &self.sol_review),
            ("integration", &self.integration),
            ("escaped_defects", &self.escaped_defects),
        ] {
            if handle.trim().is_empty() {
                return Err(P00Error::IncompleteCostVector { dimension });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitEffectFlags {
    pub push: bool,
    pub pr: bool,
    pub merge: bool,
    pub deploy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitBeforeAfter {
    pub before: String,
    pub after: String,
}

/// Smallest typed projection of the trusted `p00_git_stage.py` v1 receipt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitReceipt {
    pub schema_version: u8,
    pub status: String,
    pub checkpoint_sha256: String,
    pub artifact_manifest_sha256: String,
    pub baseline_commit: String,
    pub branch: String,
    pub commit: String,
    pub tree: String,
    pub source_epoch: GitBeforeAfter,
    pub remote_refs_sha256: GitBeforeAfter,
    pub effects: GitEffectFlags,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosureCandidateInput {
    pub epoch: String,
    pub checkpoint: CheckpointEvidence,
    pub review: ReviewRequest,
    pub cost: CompleteCostEvidence,
    pub learning_observation_handle: String,
    pub unresolved_work: Vec<String>,
    pub git: GitReceipt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct P00ClosureCandidate {
    pub evidence_origin: EvidenceOrigin,
    pub epoch: String,
    pub checkpoint: CheckpointEvidence,
    pub worker: String,
    pub critic: String,
    pub sol: String,
    pub completed_repairs: u8,
    pub review_decision: ReviewDecision,
    pub gates: Vec<FrozenGate>,
    pub findings: Vec<Finding>,
    pub cost: CompleteCostEvidence,
    pub learning_observation_handle: String,
    pub unresolved_work: Vec<String>,
    pub git: GitReceipt,
}

fn validate_non_git(
    epoch: &str,
    checkpoint: &CheckpointEvidence,
    review_request: &ReviewRequest,
    cost: &CompleteCostEvidence,
    learning_observation_handle: &str,
    _unresolved_work: &[String],
) -> Result<String, P00Error> {
    let verified_checkpoint_sha256 = verify_checkpoint(checkpoint)?;
    if checkpoint.active_artifact_epoch != epoch {
        return Err(P00Error::EpochMismatch {
            expected: epoch.to_owned(),
            found: checkpoint.active_artifact_epoch.clone(),
        });
    }
    if review_request.epoch != epoch {
        return Err(P00Error::EpochMismatch {
            expected: epoch.to_owned(),
            found: review_request.epoch.clone(),
        });
    }
    let outcome = review(review_request)?;
    if outcome != ReviewOutcome::Accept {
        return Err(P00Error::ReviewNotAccepted { got: outcome });
    }
    if review_request.completed_repairs != checkpoint.repair_count {
        return Err(P00Error::RepairCountMismatch {
            review: review_request.completed_repairs,
            checkpoint: checkpoint.repair_count,
        });
    }
    cost.validate()?;
    if learning_observation_handle.trim().is_empty() {
        return Err(P00Error::BlankLearningObservation);
    }
    Ok(verified_checkpoint_sha256)
}

/// Validate all Sol-owned closure inputs before the trusted Git effect.
pub fn validate_before_git(
    epoch: &str,
    checkpoint: &CheckpointEvidence,
    review_request: &ReviewRequest,
    cost: &CompleteCostEvidence,
    learning_observation_handle: &str,
    unresolved_work: &[String],
) -> Result<(), P00Error> {
    validate_non_git(
        epoch,
        checkpoint,
        review_request,
        cost,
        learning_observation_handle,
        unresolved_work,
    )
    .map(drop)
}

pub fn emit_closure(input: &ClosureCandidateInput) -> Result<P00ClosureCandidate, P00Error> {
    let verified_checkpoint_sha256 = validate_non_git(
        &input.epoch,
        &input.checkpoint,
        &input.review,
        &input.cost,
        &input.learning_observation_handle,
        &input.unresolved_work,
    )?;
    trust_git_receipt(
        &input.git,
        &verified_checkpoint_sha256,
        &input.checkpoint.active_artifact_epoch,
    )?;
    let request = &input.review;
    Ok(P00ClosureCandidate {
        evidence_origin: input.checkpoint.origin,
        epoch: input.epoch.clone(),
        checkpoint: input.checkpoint.clone(),
        worker: request.worker.clone(),
        critic: request.critic.clone(),
        sol: request.sol.clone(),
        completed_repairs: request.completed_repairs,
        review_decision: ReviewDecision::Accept,
        gates: request.gates.clone(),
        findings: request.findings.clone(),
        cost: input.cost.clone(),
        learning_observation_handle: input.learning_observation_handle.clone(),
        unresolved_work: input.unresolved_work.clone(),
        git: input.git.clone(),
    })
}

fn trust_git_receipt(
    receipt: &GitReceipt,
    checkpoint_sha256: &str,
    artifact_epoch: &str,
) -> Result<(), P00Error> {
    const FAIL: fn(&'static str) -> P00Error = |detail| P00Error::UntrustedGitReceipt { detail };
    if receipt.schema_version != 1 {
        return Err(FAIL("unsupported git receipt schema_version"));
    }
    if receipt.status != "committed" {
        return Err(FAIL("git receipt status is not committed"));
    }
    if !receipt.branch.starts_with("codex/") {
        return Err(FAIL("branch is not a local codex/... branch"));
    }
    for value in [&receipt.baseline_commit, &receipt.commit, &receipt.tree] {
        if !is_hex40(value) {
            return Err(FAIL("commit object ids must be 40-character hex"));
        }
    }
    if receipt.source_epoch.before != receipt.source_epoch.after {
        return Err(FAIL("source epoch drifted during delivery"));
    }
    if receipt.remote_refs_sha256.before != receipt.remote_refs_sha256.after {
        return Err(FAIL("remote refs drifted during delivery"));
    }
    if receipt.effects.push || receipt.effects.pr || receipt.effects.merge || receipt.effects.deploy
    {
        return Err(FAIL("all remote effects must be false"));
    }
    if receipt.checkpoint_sha256 != checkpoint_sha256 {
        return Err(FAIL(
            "git receipt checkpoint digest differs from the verified checkpoint",
        ));
    }
    if receipt.artifact_manifest_sha256 != artifact_epoch {
        return Err(FAIL(
            "git receipt artifact manifest digest differs from the active artifact epoch",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum P00Error {
    #[error("adapter evidence origin must be exactly \"bootstrap_external\"")]
    ForeignEvidenceOrigin,
    #[error("adapter identity must be nonblank and exact")]
    InvalidAdapterIdentity,
    #[error("{field} digest must be exactly 64 lowercase hex characters")]
    InvalidDigest { field: &'static str },
    #[error("verifier step ({label}) exited with {exit}")]
    NonZeroExit { label: String, exit: i32 },
    #[error("checkpoint evidence is not marked valid")]
    CheckpointNotValid,
    #[error("checkpoint is not accepted: {state}")]
    CheckpointNotAccepted { state: String },
    #[error("checkpoint repair_count must be 0 or 1, got {repair_count}")]
    CheckpointRepairCountInvalid { repair_count: u8 },
    #[error("verifier input digest does not bind the checkpoint_sha256")]
    VerifierInputMismatch,
    #[error("epoch mismatch: expected {expected}, found {found}")]
    EpochMismatch { expected: String, found: String },
    #[error("actor identity is blank")]
    BlankActor,
    #[error("critic identity must differ from worker identity")]
    SelfCritic,
    #[error("actor identities must be pairwise distinct: {detail}")]
    DuplicateActor { detail: &'static str },
    #[error("completed_repairs must be at most 1, got {completed_repairs}")]
    RepairCeilingExceeded { completed_repairs: u8 },
    #[error("frozen gate is invalid: {detail}")]
    InvalidGate { detail: &'static str },
    #[error("finding id is blank")]
    BlankFindingId,
    #[error("finding id is not unique: {finding_id}")]
    DuplicateFindingId { finding_id: String },
    #[error("finding {finding_id} lacks exactly one adjudication for that exact id signed by Sol")]
    MissingSolAdjudication { finding_id: String },
    #[error("finding {finding_id} carries more than one Sol adjudication")]
    DuplicateSolAdjudication { finding_id: String },
    #[error("review request carries no frozen gates")]
    NoFrozenGates,
    #[error("closure requires an accepted review, got {got:?}")]
    ReviewNotAccepted { got: ReviewOutcome },
    #[error("review completed_repairs {review} differs from checkpoint repair_count {checkpoint}")]
    RepairCountMismatch { review: u8, checkpoint: u8 },
    #[error("closure cost evidence is missing the {dimension} handle")]
    IncompleteCostVector { dimension: &'static str },
    #[error("learning observation handle is blank")]
    BlankLearningObservation,
    #[error("untrusted local git receipt: {detail}")]
    UntrustedGitReceipt { detail: &'static str },
}

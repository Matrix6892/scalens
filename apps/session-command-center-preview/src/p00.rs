//! Deterministic P00 Critic/Sol adjudication and closure-candidate ownership.
//!
//! External Python/Node checkpoint, Git and snapshot tools are transitional
//! process adapters: their runs arrive here only as digest-bound
//! `bootstrap_external` evidence. This module validates that evidence,
//! adjudicates findings and emits an immutable [`P00ClosureCandidate`]. It
//! never executes adapters, writes Git or persists files, and the adapter
//! internals remain outside Rust enforcement.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
    fn verify(&self, index: usize) -> Result<(), P00Error> {
        if self.origin != EvidenceOrigin::BootstrapExternal {
            return Err(P00Error::ForeignEvidenceOrigin);
        }
        for (field, value) in [
            ("executable", &self.executable_sha256),
            ("script", &self.script_sha256),
            ("argv", &self.argv_sha256),
            ("input", &self.input_sha256),
            ("output", &self.output_sha256),
        ] {
            require_64_hex(index, field, value)?;
        }
        if self.exit_code != 0 {
            return Err(P00Error::NonZeroExit {
                index,
                label: self.label.clone(),
                exit: self.exit_code,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointEvidence {
    pub origin: EvidenceOrigin,
    pub epoch: String,
    pub steps: Vec<AdapterStep>,
}

pub fn verify_checkpoint(checkpoint: &CheckpointEvidence) -> Result<String, P00Error> {
    if checkpoint.origin != EvidenceOrigin::BootstrapExternal {
        return Err(P00Error::ForeignEvidenceOrigin);
    }
    if checkpoint.epoch.trim().is_empty() {
        return Err(P00Error::BlankCheckpointEpoch);
    }
    if checkpoint.steps.is_empty() {
        return Err(P00Error::EmptyCheckpoint);
    }
    for (index, step) in checkpoint.steps.iter().enumerate() {
        step.verify(index)?;
    }
    Ok(checkpoint_digest(checkpoint))
}

pub fn checkpoint_digest(checkpoint: &CheckpointEvidence) -> String {
    let encoded = serde_json::to_vec(checkpoint).expect("checkpoint evidence is serializable");
    hex::encode(Sha256::digest(&encoded))
}

fn require_64_hex(step_index: usize, field: &'static str, value: &str) -> Result<(), P00Error> {
    if value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        Ok(())
    } else {
        Err(P00Error::InvalidDigest {
            step: step_index,
            field,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenGate {
    pub name: String,
    pub epoch: String,
    pub passed: bool,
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
    if request.gates.is_empty() {
        return Err(P00Error::NoFrozenGates);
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
        let matching: Vec<&SolAdjudication> = finding
            .sol_adjudications
            .iter()
            .filter(|a| a.finding_id == finding.id)
            .collect();
        let sole = match matching.as_slice() {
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
        if sole.adjudicated_by != request.sol {
            return Err(P00Error::MissingSolAdjudication {
                finding_id: finding.id.clone(),
            });
        }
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostEntry {
    pub item: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitReceipt {
    pub status_committed: bool,
    pub branch: String,
    pub commit: String,
    pub pushed: bool,
    pub pr_created: bool,
    pub merged: bool,
    pub deployed: bool,
    pub checkpoint_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosureCandidateInput {
    pub epoch: String,
    pub checkpoint: CheckpointEvidence,
    pub review: ReviewRequest,
    pub cost_vector: Vec<CostEntry>,
    pub learning_observation_handle: String,
    pub unresolved_work: Vec<String>,
    pub git: GitReceipt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosureFindingView {
    pub id: String,
    pub confirmed_by_sol: bool,
    pub repairable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct P00ClosureCandidate {
    pub evidence_origin: EvidenceOrigin,
    pub checkpoint_digest: String,
    pub epoch: String,
    pub worker: String,
    pub critic: String,
    pub sol: String,
    pub review_decision: ReviewDecision,
    pub gates_passed: Vec<String>,
    pub findings: Vec<ClosureFindingView>,
    pub cost_vector: Vec<CostEntry>,
    pub learning_observation_handle: String,
    pub unresolved_work: Vec<String>,
    pub git_branch: String,
    pub git_commit: String,
}

pub fn emit_closure(input: &ClosureCandidateInput) -> Result<P00ClosureCandidate, P00Error> {
    let verified_digest = verify_checkpoint(&input.checkpoint)?;
    if input.checkpoint.epoch != input.epoch {
        return Err(P00Error::EpochMismatch {
            expected: input.epoch.clone(),
            found: input.checkpoint.epoch.clone(),
        });
    }
    if input.review.epoch != input.epoch {
        return Err(P00Error::EpochMismatch {
            expected: input.epoch.clone(),
            found: input.review.epoch.clone(),
        });
    }
    let outcome = review(&input.review)?;
    if outcome != ReviewOutcome::Accept {
        return Err(P00Error::ReviewNotAccepted { got: outcome });
    }
    if input.cost_vector.is_empty() {
        return Err(P00Error::IncompleteCostVector);
    }
    if input.learning_observation_handle.trim().is_empty() {
        return Err(P00Error::BlankLearningObservation);
    }
    trust_git_receipt(&input.git, &verified_digest)?;
    let request = &input.review;
    Ok(P00ClosureCandidate {
        evidence_origin: input.checkpoint.origin,
        checkpoint_digest: verified_digest,
        epoch: input.epoch.clone(),
        worker: request.worker.clone(),
        critic: request.critic.clone(),
        sol: request.sol.clone(),
        review_decision: ReviewDecision::Accept,
        gates_passed: request.gates.iter().map(|g| g.name.clone()).collect(),
        findings: request
            .findings
            .iter()
            .map(|f| ClosureFindingView {
                id: f.id.clone(),
                confirmed_by_sol: f.sol_adjudications.iter().any(|a| {
                    a.finding_id == f.id && a.confirmed && a.adjudicated_by == request.sol
                }),
                repairable: f.repairable,
            })
            .collect(),
        cost_vector: input.cost_vector.clone(),
        learning_observation_handle: input.learning_observation_handle.clone(),
        unresolved_work: input.unresolved_work.clone(),
        git_branch: input.git.branch.clone(),
        git_commit: input.git.commit.clone(),
    })
}

fn trust_git_receipt(receipt: &GitReceipt, verified_digest: &str) -> Result<(), P00Error> {
    const FAIL: fn(&'static str) -> P00Error = |detail| P00Error::UntrustedGitReceipt { detail };
    if !receipt.status_committed {
        return Err(FAIL("working tree is not fully committed"));
    }
    if !receipt.branch.starts_with("codex/") {
        return Err(FAIL("branch is not a local codex/... branch"));
    }
    let commit_is_hex40 = receipt.commit.len() == 40
        && receipt
            .commit
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !commit_is_hex40 {
        return Err(FAIL("commit is not a 40-character hex object id"));
    }
    if receipt.pushed || receipt.pr_created || receipt.merged || receipt.deployed {
        return Err(FAIL("all remote effects must be false"));
    }
    if receipt.checkpoint_digest != verified_digest {
        return Err(FAIL(
            "git receipt checkpoint digest differs from the verified checkpoint",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum P00Error {
    #[error("adapter evidence origin must be exactly \"bootstrap_external\"")]
    ForeignEvidenceOrigin,
    #[error("adapter step {step}: {field} digest must be exactly 64 lowercase hex characters")]
    InvalidDigest { step: usize, field: &'static str },
    #[error("adapter step {index} ({label}) exited with {exit}")]
    NonZeroExit {
        index: usize,
        label: String,
        exit: i32,
    },
    #[error("checkpoint evidence carries no adapter steps")]
    EmptyCheckpoint,
    #[error("checkpoint evidence epoch is blank")]
    BlankCheckpointEpoch,
    #[error("epoch mismatch: expected {expected}, found {found}")]
    EpochMismatch { expected: String, found: String },
    #[error("actor identity is blank")]
    BlankActor,
    #[error("critic identity must differ from worker identity")]
    SelfCritic,
    #[error("review request carries no frozen gates")]
    NoFrozenGates,
    #[error("finding {finding_id} lacks exactly one adjudication signed by Sol")]
    MissingSolAdjudication { finding_id: String },
    #[error("finding {finding_id} carries more than one Sol adjudication")]
    DuplicateSolAdjudication { finding_id: String },
    #[error("closure requires an accepted review, got {got:?}")]
    ReviewNotAccepted { got: ReviewOutcome },
    #[error("closure cost vector is incomplete")]
    IncompleteCostVector,
    #[error("learning observation handle is blank")]
    BlankLearningObservation,
    #[error("untrusted local git receipt: {detail}")]
    UntrustedGitReceipt { detail: &'static str },
}

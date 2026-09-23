//! Durable, backward-compatible behavioural evidence for the Opus bridge.
//!
//! The journal is deliberately boring JSONL (one JSON object per line).  It
//! preserves the legacy event shapes when reading older state directories.
//! Running controllers must be refreshed before using new finalization events;
//! old binaries cannot interpret their authority. Only Root-authored feedback
//! changes the derived profile snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::error::BridgeError;
use super::policy::{ClaudeWorkflow, EffortLevel, normalized_task_tags};

pub const MAX_EVENTS: usize = 2_000;
pub const COMPACT_AT_BYTES: u64 = 2_000_000;
/// The typed delegation phases a cohort may be formed from.
///
/// This mirrors `prepared::PHASES`, which this module cannot depend on. A test
/// compares the two lists so they cannot drift apart.
pub const COHORT_PHASES: &[&str] = &["understanding", "execution", "correction"];

/// The outcome recorded by Root after reviewing a delegation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Accepted,
    #[default]
    Revised,
    Rejected,
}

impl Outcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Revised => "revised",
            Self::Rejected => "rejected",
        }
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredUsageSnapshot {
    pub checked_at: String,
    pub five_hour_percent: f64,
    pub seven_day_percent: f64,
    pub seven_day_opus_percent: Option<f64>,
    /// Every other weekly model window by label. Absent in older snapshots.
    #[serde(default)]
    pub seven_day_models_percent: BTreeMap<String, f64>,
    pub maximum_relevant_percent: f64,
    pub extra_usage_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredWorktreeSnapshot {
    pub owner_delegation_id: String,
    pub path: String,
    pub cwd: String,
    pub source_root: String,
    pub source_cwd: String,
    pub baseline_commit: String,
    pub changed_files: Vec<String>,
    pub diff_stat: String,
    pub diff_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationEvent {
    pub delegation_id: String,
    pub timestamp: String,
    pub session_id: String,
    pub task_fingerprint: String,
    pub task_tags: Vec<String>,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_cwd: Option<String>,
    pub filesystem_access: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fanout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_requests: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_concurrent_subagents: Option<u64>,
    #[serde(default)]
    pub features: Vec<String>,
    pub actual_models: Vec<String>,
    pub duration_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_usage: Option<StoredUsageSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_owner_delegation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<StoredWorktreeSnapshot>,
    /// Explicit delegation phase. Absent means a legacy call whose phase is
    /// unknown, not an execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepared: Option<StoredPreparedBinding>,
    /// The harness list-price estimate for this turn. Telemetry, never an
    /// observed API charge. Absent in older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_price_estimate_usd: Option<f64>,
    /// Token and cache counters observed for this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_usage: Option<serde_json::Map<String, serde_json::Value>>,
    /// Attributed refusal recorded when a post-output contract check rejected
    /// this turn. Its presence means the turn is not an accepted execution,
    /// while the observed model, usage, estimate, quota and duration above stay
    /// durable: a rejection must not erase what the attempt actually cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejection: Option<StoredRejection>,
}

impl DelegationEvent {
    /// A turn a validator refused. Never reportable as accepted execution.
    pub const fn is_rejected(&self) -> bool {
        self.rejection.is_some()
    }
}

/// One attributed refusal of a turn that already produced output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredRejection {
    /// Who the refusal is attributed to. A post-output contract check is a
    /// validator finding by construction, never a scored worker defect.
    pub cause: FailureCause,
    /// Stable machine code of the failing check.
    pub code: String,
    pub message: String,
    /// The stage the refusal happened at, after the model had answered.
    pub stage: String,
}

/// One skill file bound by content digest inside the frozen snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSkillBinding {
    pub relative_path: String,
    pub sha256: String,
}

/// The prepared identity a bound turn ran under.
///
/// `source_epoch` is the original primary source epoch checked before the first
/// snapshot. `snapshot_baseline_commit` is the separate immutable identity of
/// the isolated worktree, which a legitimate execution keeps while its files
/// change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPreparedBinding {
    pub packet_id: String,
    pub route_id: String,
    /// Exact provider, harness and immutable envelope digest. Absent in a
    /// binding recorded before envelope binding existed, which fails closed on
    /// resume instead of being reconstructed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope_digest: Option<String>,
    pub model: String,
    pub reasoning: String,
    pub harness_release: String,
    pub resolved_packet_digest: String,
    pub compiled_brief_digest: String,
    pub prepared_delegation_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_understanding_receipt_digest: Option<String>,
    pub source_epoch: String,
    #[serde(default)]
    pub skills: Vec<StoredSkillBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_baseline_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_path: Option<String>,
}

/// Where Root attributes the observed failure of one delegation.
///
/// The cause is Root-authored evidence, never inferred from the artifact: a
/// brief, source, validator or environment defect must not be scored as a
/// worker defect. `Unknown` is the honest state of a failure nothing has
/// attributed yet: a refused permission, a model mismatch or unreadable
/// provider output establishes none of the other causes on its own, so the
/// bridge records the observed stage and leaves the cause open for Root.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCause {
    Worker,
    Brief,
    Source,
    Validator,
    Environment,
    Unknown,
}

impl FailureCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Worker => "worker",
            Self::Brief => "brief",
            Self::Source => "source",
            Self::Validator => "validator",
            Self::Environment => "environment",
            Self::Unknown => "unknown",
        }
    }

    /// Parse a Root-attributed cause.
    ///
    /// `unknown` is deliberately absent here: recording attribution feedback
    /// means Root has attributed the failure. The legacy wire values keep their
    /// exact meaning.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "worker" => Some(Self::Worker),
            "brief" => Some(Self::Brief),
            "source" => Some(Self::Source),
            "validator" => Some(Self::Validator),
            "environment" => Some(Self::Environment),
            _ => None,
        }
    }

    /// Parse any recorded cause, including the unattributed `unknown` a failure
    /// carries until Root reviews it.
    pub fn parse_any(value: &str) -> Option<Self> {
        match value {
            "unknown" => Some(Self::Unknown),
            other => Self::parse(other),
        }
    }
}

impl std::fmt::Display for FailureCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One mutation probe Root ran against a money-affecting behaviour.
///
/// The identities are mandatory: a probe that cannot name the Root oracle it
/// defends and the exact mutated target proves nothing, and a failure produced
/// by an unrelated test is not evidence for this oracle.
///
/// The requested identity and the executed identity are recorded separately so
/// they can be cross-checked instead of trusted. `target` and
/// `baseline_source_digest` are what Root asked to be mutated; `mutant_target`
/// and `mutant_source_digest` are what the probe reports it actually built. A
/// record that carries only the requested half stays readable and unverified.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationEvidence {
    /// Root-owned oracle the mutation must be caught by.
    pub oracle_id: String,
    /// Exact requested target, such as a source path plus symbol.
    pub target: String,
    /// Digest of that target before mutation. Absent in legacy records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_source_digest: Option<String>,
    /// Target identity the probe reports it actually mutated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutant_target: Option<String>,
    /// Digest of the mutated source that was actually built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutant_source_digest: Option<String>,
    /// The mutant compiled. A mutant that never compiled tests nothing.
    pub compiled: bool,
    /// Named behavioural assertion that failed on the compiled mutant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failing_assertion: Option<String>,
    /// The oracle that failing assertion belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failing_oracle_id: Option<String>,
}

/// The derived reading of [`MutationEvidence`]. Only one variant is a pass, and
/// the bridge derives it instead of accepting a caller's claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MutationVerdict {
    /// No probe was supplied, or it did not name its oracle and target.
    NotSupplied,
    /// The probe named no executed mutant identity, so nothing can be
    /// cross-checked. Legacy records land here: readable, never a pass.
    IdentityUnbound,
    /// The mutant that was built is not the target that was requested.
    TargetMismatch,
    /// The mutated source digest equals the baseline, so nothing was mutated.
    MutantNotApplied,
    /// The mutant failed to compile, so no behaviour was exercised.
    DidNotCompile,
    /// The mutant compiled but no named behavioural assertion failed.
    NoBehavioralAssertion,
    /// A test failed, but it belongs to a different oracle.
    UnrelatedAssertion,
    /// A named behavioural assertion of this oracle failed on a compiling mutant.
    BehavioralRegressionProven,
}

impl MutationVerdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotSupplied => "not_supplied",
            Self::IdentityUnbound => "identity_unbound",
            Self::TargetMismatch => "target_mismatch",
            Self::MutantNotApplied => "mutant_not_applied",
            Self::DidNotCompile => "did_not_compile",
            Self::NoBehavioralAssertion => "no_behavioral_assertion",
            Self::UnrelatedAssertion => "unrelated_assertion",
            Self::BehavioralRegressionProven => "behavioral_regression_proven",
        }
    }

    /// Only a compiling mutant with a named behavioural assertion mapped to the
    /// same Root oracle counts as a behavioural financial regression pass.
    pub const fn proves_behavioral_regression(self) -> bool {
        matches!(self, Self::BehavioralRegressionProven)
    }
}

impl std::fmt::Display for MutationVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Classify a mutation probe. Missing, unbound, wrong and compilation-only
/// evidence all stay outside [`MutationVerdict::BehavioralRegressionProven`].
///
/// The executed identity is cross-checked against the requested identity before
/// anything the probe says about compiling or failing is believed: a compile
/// flag and a same-named oracle assertion do not show which mutant ran.
pub fn classify_mutation_evidence(evidence: Option<&MutationEvidence>) -> MutationVerdict {
    let Some(evidence) = evidence else {
        return MutationVerdict::NotSupplied;
    };
    let text = |value: &str| {
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    };
    let optional = |value: &Option<String>| value.as_deref().and_then(text);
    let (Some(oracle_id), Some(target)) = (text(&evidence.oracle_id), text(&evidence.target))
    else {
        return MutationVerdict::NotSupplied;
    };
    let (Some(baseline_digest), Some(mutant_target), Some(mutant_digest)) = (
        optional(&evidence.baseline_source_digest),
        optional(&evidence.mutant_target),
        optional(&evidence.mutant_source_digest),
    ) else {
        return MutationVerdict::IdentityUnbound;
    };
    if mutant_target != target {
        return MutationVerdict::TargetMismatch;
    }
    if mutant_digest == baseline_digest {
        return MutationVerdict::MutantNotApplied;
    }
    if !evidence.compiled {
        return MutationVerdict::DidNotCompile;
    }
    if optional(&evidence.failing_assertion).is_none() {
        return MutationVerdict::NoBehavioralAssertion;
    }
    if optional(&evidence.failing_oracle_id) != Some(oracle_id) {
        return MutationVerdict::UnrelatedAssertion;
    }
    MutationVerdict::BehavioralRegressionProven
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackEvent {
    pub feedback_id: String,
    pub delegation_id: String,
    pub timestamp: String,
    pub outcome: Outcome,
    pub score: f64,
    pub task_tags: Vec<String>,
    pub revision_count: u32,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub prompt_lessons: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Root's attribution of the observed failure. Absent in older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<FailureCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_evidence: Option<MutationEvidence>,
    /// Derived from `mutation_evidence` when the record is written. A caller
    /// cannot assert this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_verdict: Option<MutationVerdict>,
}

impl FeedbackEvent {
    /// True only when Root's own probe proved the behaviour, not the build.
    pub fn behavioral_regression_proven(&self) -> bool {
        self.mutation_verdict
            .is_some_and(MutationVerdict::proves_behavioral_regression)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeCreatedEvent {
    pub delegation_id: String,
    pub session_id: String,
    pub timestamp: String,
    pub path: String,
    pub cwd: String,
    pub source_root: String,
    pub source_cwd: String,
    pub baseline_commit: String,
    pub git_common_dir: String,
    #[serde(default)]
    pub task_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filesystem_access: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fanout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_enabled: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeFinalizedEvent {
    pub delegation_id: String,
    pub timestamp: String,
    pub reviewed_diff_sha256: String,
}

/// Root's exact reviewed intent, durable before the first removal effect.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeFinalizingEvent {
    pub delegation_id: String,
    pub timestamp: String,
    pub owner: WorktreeCreatedEvent,
    pub reviewed: super::worktree::WorktreeSnapshot,
}

/// Tagged at the `event` field to accept the exact legacy JSONL shape.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum StoredEvent {
    Delegation(DelegationEvent),
    Feedback(FeedbackEvent),
    WorktreeCreated(WorktreeCreatedEvent),
    WorktreeFinalizing(WorktreeFinalizingEvent),
    WorktreeFinalized(WorktreeFinalizedEvent),
}

impl StoredEvent {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Delegation(_) => "delegation",
            Self::Feedback(_) => "feedback",
            Self::WorktreeCreated(_) => "worktree_created",
            Self::WorktreeFinalizing(_) => "worktree_finalizing",
            Self::WorktreeFinalized(_) => "worktree_finalized",
        }
    }

    pub fn delegation_id(&self) -> Option<&str> {
        match self {
            Self::Delegation(event) => Some(&event.delegation_id),
            Self::Feedback(event) => Some(&event.delegation_id),
            Self::WorktreeCreated(event) => Some(&event.delegation_id),
            Self::WorktreeFinalizing(event) => Some(&event.delegation_id),
            Self::WorktreeFinalized(event) => Some(&event.delegation_id),
        }
    }

    pub fn timestamp(&self) -> &str {
        match self {
            Self::Delegation(event) => &event.timestamp,
            Self::Feedback(event) => &event.timestamp,
            Self::WorktreeCreated(event) => &event.timestamp,
            Self::WorktreeFinalizing(event) => &event.timestamp,
            Self::WorktreeFinalized(event) => &event.timestamp,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DelegationInput {
    pub delegation_id: Option<String>,
    pub session_id: String,
    pub task_fingerprint: String,
    pub task_tags: Vec<String>,
    pub cwd: String,
    pub source_cwd: Option<String>,
    pub filesystem_access: String,
    pub effort: Option<String>,
    pub requested_effort: Option<String>,
    pub effective_effort: Option<String>,
    pub workflow: Option<String>,
    pub fanout: Option<String>,
    pub web_enabled: Option<bool>,
    pub web_requests: Option<u64>,
    pub subagent_count: Option<u64>,
    pub max_concurrent_subagents: Option<u64>,
    pub features: Option<Vec<String>>,
    pub actual_models: Vec<String>,
    pub duration_ms: Option<f64>,
    pub subscription_usage: Option<StoredUsageSnapshot>,
    pub worktree_owner_delegation_id: Option<String>,
    pub worktree: Option<StoredWorktreeSnapshot>,
    pub phase: Option<String>,
    pub prepared: Option<StoredPreparedBinding>,
    pub list_price_estimate_usd: Option<f64>,
    pub token_usage: Option<serde_json::Map<String, serde_json::Value>>,
    pub rejection: Option<StoredRejection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedbackInput {
    pub delegation_id: String,
    pub outcome: Outcome,
    pub score: f64,
    pub task_tags: Option<Vec<String>>,
    pub revision_count: Option<u32>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub prompt_lessons: Vec<String>,
    pub notes: Option<String>,
    pub cause: Option<FailureCause>,
    pub mutation_evidence: Option<MutationEvidence>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorktreeCreatedInput {
    pub delegation_id: String,
    pub session_id: String,
    pub path: String,
    pub cwd: String,
    pub source_root: String,
    pub source_cwd: String,
    pub baseline_commit: String,
    pub git_common_dir: String,
    pub task_tags: Option<Vec<String>>,
    pub filesystem_access: Option<String>,
    pub requested_effort: Option<String>,
    pub effective_effort: Option<String>,
    pub workflow: Option<String>,
    pub fanout: Option<String>,
    pub web_enabled: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedObservation {
    pub text: String,
    pub count: u32,
    pub confidence: Confidence,
    pub last_seen: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Tentative,
    Emerging,
    Established,
}

impl std::fmt::Display for Confidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Tentative => "tentative",
            Self::Emerging => "emerging",
            Self::Established => "established",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceStats {
    pub samples: usize,
    pub accepted: usize,
    pub revised: usize,
    pub rejected: usize,
    pub average_score: f64,
    pub average_revisions: f64,
}

/// The exact cohort one delegation belongs to.
///
/// Two delegations are comparable only when every dimension matches, so a
/// different project, provider, harness, harness release, model, effort or
/// phase can never lend its evidence to another cohort. Provider and harness
/// are carried as their own identities: a release string alone cannot tell one
/// harness from another.
#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CohortKey {
    pub project: String,
    pub provider: String,
    pub harness: String,
    pub harness_release: String,
    pub model: String,
    pub effort: String,
    pub phase: String,
}

impl CohortKey {
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.project,
            self.provider,
            self.harness,
            self.harness_release,
            self.model,
            self.effort,
            self.phase
        )
    }
}

/// Why a stored delegation cannot supply comparable evidence.
///
/// Every reason is fail-closed: an ambiguous record stays readable history and
/// contributes nothing automatic.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncomparableReason {
    /// No explicit phase and no prepared binding: a legacy call.
    UntypedLegacy,
    /// Only one half of the phase and prepared binding pair is present, or a
    /// stored binding lacks a dimension the cohort is made of.
    IncompleteBinding,
    UnknownProject,
    UnknownEffort,
    UnknownHarnessRelease,
    /// The binding names no provider identity.
    UnknownProvider,
    /// The binding names no harness identity.
    UnknownHarness,
    /// The phase string is not one of the typed delegation phases.
    UnknownPhase,
    /// No model was observed answering, so the cohort model is unknown. The
    /// requested model is a request, never an observation.
    UnobservedModel,
    /// More than one distinct model answered, so no single cohort applies.
    MixedObservedModels,
    /// The prepared model disagrees with the model that actually answered.
    ModelBindingMismatch,
    /// The binding carries no effective reasoning to cross-check the effort.
    UnknownReasoning,
    /// The prepared route reasoning disagrees with the recorded effort.
    ReasoningEffortMismatch,
    /// Feedback whose delegation is not in the readable window.
    UnknownDelegation,
}

impl IncomparableReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UntypedLegacy => "untyped_legacy",
            Self::IncompleteBinding => "incomplete_binding",
            Self::UnknownProject => "unknown_project",
            Self::UnknownEffort => "unknown_effort",
            Self::UnknownHarnessRelease => "unknown_harness_release",
            Self::UnknownProvider => "unknown_provider",
            Self::UnknownHarness => "unknown_harness",
            Self::UnknownPhase => "unknown_phase",
            Self::UnobservedModel => "unobserved_model",
            Self::MixedObservedModels => "mixed_observed_models",
            Self::ModelBindingMismatch => "model_binding_mismatch",
            Self::UnknownReasoning => "unknown_reasoning",
            Self::ReasoningEffortMismatch => "reasoning_effort_mismatch",
            Self::UnknownDelegation => "unknown_delegation",
        }
    }
}

impl std::fmt::Display for IncomparableReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Resolve the comparable cohort of one stored delegation.
///
/// Every dimension has to be observed or explicitly bound; nothing is borrowed
/// from the request. The model is the model that actually answered, and the
/// requested model only has to agree with it. Provider and harness identity are
/// read from the binding rather than inferred from a release string, and the
/// prepared reasoning must be present and equal to the effective effort.
pub fn comparable_cohort(
    event: &DelegationEvent,
) -> std::result::Result<CohortKey, IncomparableReason> {
    let phase = event.phase.as_deref().map(str::trim).filter(nonempty);
    let prepared = event.prepared.as_ref();
    let (phase, prepared) = match (phase, prepared) {
        (None, None) => return Err(IncomparableReason::UntypedLegacy),
        (Some(phase), Some(prepared)) => (phase, prepared),
        _ => return Err(IncomparableReason::IncompleteBinding),
    };
    if !COHORT_PHASES.contains(&phase) {
        return Err(IncomparableReason::UnknownPhase);
    }
    let project = event
        .source_cwd
        .as_deref()
        .map(str::trim)
        .filter(nonempty)
        .or_else(|| Some(event.cwd.trim()).filter(nonempty))
        .ok_or(IncomparableReason::UnknownProject)?;
    // The observed model is the cohort model. A turn with no observation is
    // history, not evidence: it must never inherit the model it asked for.
    let observed: BTreeSet<&str> = event
        .actual_models
        .iter()
        .map(|actual| actual.trim())
        .filter(nonempty)
        .collect();
    let mut observed = observed.into_iter();
    let model = observed.next().ok_or(IncomparableReason::UnobservedModel)?;
    if observed.next().is_some() {
        return Err(IncomparableReason::MixedObservedModels);
    }
    let requested_model = Some(prepared.model.trim())
        .filter(nonempty)
        .ok_or(IncomparableReason::IncompleteBinding)?;
    if requested_model != model {
        return Err(IncomparableReason::ModelBindingMismatch);
    }
    let provider = prepared
        .provider
        .as_deref()
        .map(str::trim)
        .filter(nonempty)
        .ok_or(IncomparableReason::UnknownProvider)?;
    let harness = prepared
        .harness
        .as_deref()
        .map(str::trim)
        .filter(nonempty)
        .ok_or(IncomparableReason::UnknownHarness)?;
    let harness_release = Some(prepared.harness_release.trim())
        .filter(nonempty)
        .ok_or(IncomparableReason::UnknownHarnessRelease)?;
    // Only the recorded effective effort counts. A record that kept just the
    // requested effort cannot say what the turn actually ran at.
    let effort = event
        .effective_effort
        .as_deref()
        .map(str::trim)
        .filter(nonempty)
        .ok_or(IncomparableReason::UnknownEffort)?;
    let reasoning = Some(prepared.reasoning.trim())
        .filter(nonempty)
        .ok_or(IncomparableReason::UnknownReasoning)?;
    if reasoning != effort {
        return Err(IncomparableReason::ReasoningEffortMismatch);
    }
    Ok(CohortKey {
        project: project.to_owned(),
        provider: provider.to_owned(),
        harness: harness.to_owned(),
        harness_release: harness_release.to_owned(),
        model: model.to_owned(),
        effort: effort.to_owned(),
        phase: phase.to_owned(),
    })
}

fn nonempty(value: &&str) -> bool {
    !value.is_empty()
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
    #[default]
    InsufficientEvidence,
    DelegateConfidently,
    DelegateWithStrictCriteria,
    PreferSolUnlessIndependentViewIsValuable,
}

impl Recommendation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InsufficientEvidence => "insufficient_evidence",
            Self::DelegateConfidently => "delegate_confidently",
            Self::DelegateWithStrictCriteria => "delegate_with_strict_criteria",
            Self::PreferSolUnlessIndependentViewIsValuable => {
                "prefer_sol_unless_independent_view_is_valuable"
            }
        }
    }

    fn severity(self) -> u8 {
        match self {
            Self::InsufficientEvidence => 0,
            Self::DelegateConfidently => 1,
            Self::DelegateWithStrictCriteria => 2,
            Self::PreferSolUnlessIndependentViewIsValuable => 3,
        }
    }
}

impl std::fmt::Display for Recommendation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSnapshot {
    pub generated_at: String,
    pub filters: ProfileFilters,
    pub sample_size: usize,
    pub comparable_sample_size: usize,
    pub outcomes: OutcomeCounts,
    pub average_score: Option<f64>,
    pub recommendation: Recommendation,
    pub by_tag: BTreeMap<String, EvidenceStats>,
    pub by_workflow: BTreeMap<String, EvidenceStats>,
    pub by_effort: BTreeMap<String, EvidenceStats>,
    pub by_combination: BTreeMap<String, EvidenceStats>,
    pub observed_strengths: Vec<RankedObservation>,
    pub observed_weaknesses: Vec<RankedObservation>,
    pub prompt_lessons: Vec<RankedObservation>,
    pub evidence_rule: String,
    /// Comparable statistics per exact project, model, harness release, effort
    /// and phase cohort. Older snapshots simply lack the field.
    #[serde(default)]
    pub by_cohort: BTreeMap<String, EvidenceStats>,
    /// The only evidence that may change behaviour automatically.
    #[serde(default)]
    pub comparable_evidence: ComparableEvidence,
}

/// Cohort-exact evidence, kept apart from readable history.
///
/// `strengths`, `weaknesses` and `prompt_lessons` here are the only
/// observations that may be injected into a new prompt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparableEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cohort: Option<CohortKey>,
    pub sample_size: usize,
    pub excluded_samples: usize,
    pub exclusion_reasons: BTreeMap<String, usize>,
    pub recommendation: Recommendation,
    pub strengths: Vec<RankedObservation>,
    pub weaknesses: Vec<RankedObservation>,
    pub prompt_lessons: Vec<RankedObservation>,
}

/// The cohort reading used for one candidate delegation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CohortEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub sample_size: usize,
    pub comparable_sample_size: usize,
    pub recommendation: Recommendation,
    pub excluded_samples: usize,
    pub exclusion_reasons: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFilters {
    pub task_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeCounts {
    pub accepted: usize,
    pub revised: usize,
    pub rejected: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CombinationEvidence {
    pub keys: Vec<String>,
    pub sample_size: usize,
    pub comparable_sample_size: usize,
    pub recommendation: Recommendation,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionContext {
    pub delegation: Option<DelegationEvent>,
    pub worktree: Option<WorktreeCreatedEvent>,
    pub finalizing: bool,
}

#[derive(Clone, Debug)]
pub struct ProfileStore {
    pub state_dir: PathBuf,
    pub events_path: PathBuf,
    pub snapshot_path: PathBuf,
}

// Closing only our descriptor can leave a flock alive in a briefly inherited
// child descriptor. Explicit unlock releases our completed critical section.
use crate::held_lock::HeldLock as JournalLease;

// Root-chosen experimental parameters, revisable on evidence and not a product
// guarantee: a transient holder finishes one short append well within them.
const JOURNAL_LOCK_WAIT: Duration = Duration::from_secs(5);
const JOURNAL_LOCK_RETRY: Duration = Duration::from_millis(10);

/// Retry would-block contention until `wait` elapses on the monotonic clock,
/// then return that contention error. Every other lock error returns at once
/// with its original cause. Never blocks indefinitely.
fn lock_within(
    mut try_lock: impl FnMut() -> std::io::Result<()>,
    wait: Duration,
) -> std::io::Result<()> {
    let deadline = Instant::now() + wait;
    loop {
        match try_lock() {
            Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(cause);
                }
                std::thread::sleep(JOURNAL_LOCK_RETRY.min(remaining));
            }
            other => return other,
        }
    }
}

pub type Result<T> = std::result::Result<T, BridgeError>;

impl ProfileStore {
    pub fn new(state_dir: impl Into<PathBuf>) -> Self {
        let state_dir = state_dir.into();
        Self {
            events_path: state_dir.join("events.jsonl"),
            snapshot_path: state_dir.join("profile.json"),
            state_dir,
        }
    }

    pub fn default_local() -> Self {
        let state_dir = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".codex/state/scalens-bridge");
        Self::new(state_dir)
    }

    pub fn fingerprint(&self, task: &str) -> String {
        hex::encode(Sha256::digest(task.as_bytes()))
    }

    pub fn initialize(&self) -> Result<()> {
        fs::create_dir_all(&self.state_dir)
            .map_err(|cause| internal(format!("cannot create profile state: {cause}")))?;
        fs::set_permissions(&self.state_dir, fs::Permissions::from_mode(0o700))
            .map_err(|cause| internal(format!("cannot secure profile state: {cause}")))?;
        Ok(())
    }

    pub fn append_delegation(&self, input: DelegationInput) -> Result<DelegationEvent> {
        let event = DelegationEvent {
            delegation_id: input
                .delegation_id
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            timestamp: now_string(),
            session_id: input.session_id,
            task_fingerprint: input.task_fingerprint,
            task_tags: normalized_task_tags(&input.task_tags),
            cwd: input.cwd,
            source_cwd: input.source_cwd,
            filesystem_access: input.filesystem_access,
            effort: input.effort,
            requested_effort: input.requested_effort,
            effective_effort: input.effective_effort,
            workflow: input.workflow,
            fanout: input.fanout,
            web_enabled: input.web_enabled,
            web_requests: input.web_requests,
            subagent_count: input.subagent_count,
            max_concurrent_subagents: input.max_concurrent_subagents,
            features: safe_features(input.features.as_deref().unwrap_or_default()),
            actual_models: input.actual_models,
            duration_ms: input.duration_ms,
            subscription_usage: input.subscription_usage,
            worktree_owner_delegation_id: input.worktree_owner_delegation_id,
            worktree: input.worktree,
            phase: input.phase,
            prepared: input.prepared,
            list_price_estimate_usd: input.list_price_estimate_usd,
            token_usage: input.token_usage,
            rejection: input.rejection,
        };
        self.append_event(StoredEvent::Delegation(event.clone()))?;
        Ok(event)
    }

    pub fn append_worktree_created(
        &self,
        input: WorktreeCreatedInput,
    ) -> Result<WorktreeCreatedEvent> {
        let events = self.read_events()?;
        if events.iter().any(|event| {
            matches!(event, StoredEvent::WorktreeCreated(value) if value.delegation_id == input.delegation_id)
        }) {
            return Err(BridgeError::new(
                "worktree_already_recorded",
                format!(
                    "A managed worktree already exists for delegation {}.",
                    input.delegation_id
                ),
                "Resume the existing session instead of creating another worktree.",
            ));
        }
        let event = WorktreeCreatedEvent {
            delegation_id: input.delegation_id,
            session_id: input.session_id,
            timestamp: now_string(),
            path: input.path,
            cwd: input.cwd,
            source_root: input.source_root,
            source_cwd: input.source_cwd,
            baseline_commit: input.baseline_commit,
            git_common_dir: input.git_common_dir,
            task_tags: normalized_task_tags(input.task_tags.as_deref().unwrap_or_default()),
            filesystem_access: input.filesystem_access,
            requested_effort: input.requested_effort,
            effective_effort: input.effective_effort,
            workflow: input.workflow,
            fanout: input.fanout,
            web_enabled: input.web_enabled,
        };
        self.append_event(StoredEvent::WorktreeCreated(event.clone()))?;
        Ok(event)
    }

    pub fn finalization_intent(
        &self,
        owner: &WorktreeCreatedEvent,
    ) -> Result<Option<WorktreeFinalizingEvent>> {
        let mut found: Option<WorktreeFinalizingEvent> = None;
        for event in self.read_events()? {
            if let StoredEvent::WorktreeFinalizing(intent) = event
                && intent.delegation_id == owner.delegation_id
            {
                if &intent.owner != owner
                    || intent.reviewed.path != owner.path
                    || intent.reviewed.cwd != owner.cwd
                    || intent.reviewed.baseline_commit != owner.baseline_commit
                    || found.as_ref().is_some_and(|old| old != &intent)
                {
                    return Err(internal(
                        "Conflicting worktree finalization identity; preserve the journal.",
                    ));
                }
                found = Some(intent);
            }
        }
        Ok(found)
    }

    pub fn begin_worktree_finalization(
        &self,
        owner: &WorktreeCreatedEvent,
        reviewed: super::worktree::WorktreeSnapshot,
    ) -> Result<WorktreeFinalizingEvent> {
        if self
            .find_worktree_for_delegation(&owner.delegation_id)?
            .as_ref()
            != Some(owner)
            || reviewed.path != owner.path
            || reviewed.cwd != owner.cwd
            || reviewed.baseline_commit != owner.baseline_commit
        {
            return Err(internal(
                "Finalization must bind the current managed owner and reviewed snapshot.",
            ));
        }
        if let Some(existing) = self.finalization_intent(owner)? {
            if existing.reviewed != reviewed {
                return Err(internal(
                    "Finalization intent cannot be replaced by another review.",
                ));
            }
            return Ok(existing);
        }
        let actual = super::worktree::inspect_isolated_worktree(
            std::path::Path::new(&owner.path),
            std::path::Path::new(&owner.cwd),
            &self.state_dir,
            &owner.baseline_commit,
        )?;
        if actual != reviewed {
            return Err(internal(
                "The worktree changed before its reviewed intent was recorded.",
            ));
        }
        let intent = WorktreeFinalizingEvent {
            delegation_id: owner.delegation_id.clone(),
            timestamp: now_string(),
            owner: owner.clone(),
            reviewed,
        };
        self.append_event(StoredEvent::WorktreeFinalizing(intent.clone()))?;
        Ok(intent)
    }

    pub fn append_worktree_finalized(
        &self,
        delegation_id: &str,
        reviewed_diff_sha256: impl Into<String>,
    ) -> Result<WorktreeFinalizedEvent> {
        let ownership = self.find_worktree_for_delegation(delegation_id)?;
        let Some(ownership) = ownership else {
            return Err(BridgeError::new(
                "managed_worktree_not_found",
                format!("No active managed worktree belongs to delegation {delegation_id}."),
                "Use a delegation_id returned for an isolated-worktree session.",
            ));
        };
        let reviewed_diff_sha256 = reviewed_diff_sha256.into();
        let intent = self
            .finalization_intent(&ownership)?
            .ok_or_else(|| internal("Finalization completion requires durable reviewed intent."))?;
        if intent.reviewed.diff_sha256 != reviewed_diff_sha256 {
            return Err(internal(
                "Completion digest differs from the durable finalization intent.",
            ));
        }
        super::worktree::assert_finalization_removed(&ownership, &self.state_dir)?;
        let event = WorktreeFinalizedEvent {
            delegation_id: ownership.delegation_id,
            timestamp: now_string(),
            reviewed_diff_sha256,
        };
        self.append_event(StoredEvent::WorktreeFinalized(event.clone()))?;
        Ok(event)
    }

    pub fn append_feedback(&self, input: FeedbackInput) -> Result<FeedbackEvent> {
        let events = self.read_events()?;
        let delegation = events.iter().rev().find_map(|event| match event {
            StoredEvent::Delegation(value) if value.delegation_id == input.delegation_id => {
                Some(value)
            }
            _ => None,
        });
        let Some(delegation) = delegation else {
            return Err(BridgeError::new(
                "delegation_not_found",
                format!(
                    "Unknown delegation_id {}; record feedback using an ID returned by run_claude_task.",
                    input.delegation_id
                ),
                "Use the delegation_id from a successful run_claude_task call.",
            ));
        };
        // A turn a post-output validator refused stays refused. Its cost is
        // durable evidence, but it can never be re-labelled accepted execution.
        if let Some(rejection) = delegation.rejection.as_ref()
            && input.outcome == Outcome::Accepted
        {
            return Err(BridgeError::new(
                "rejected_turn_cannot_be_accepted",
                format!(
                    "Delegation {} was rejected by the {} check ({}); it cannot be recorded as accepted.",
                    input.delegation_id, rejection.stage, rejection.code
                ),
                "Record this attempt as rejected, or delegate a corrected turn and accept that one.",
            ));
        }
        if let Some(existing) = events.iter().find_map(|event| match event {
            StoredEvent::Feedback(value) if value.delegation_id == input.delegation_id => {
                Some(value)
            }
            _ => None,
        }) {
            return Err(BridgeError::new(
                "feedback_already_recorded",
                format!(
                    "Feedback {} is already recorded for delegation {}.",
                    existing.feedback_id, input.delegation_id
                ),
                "Do not duplicate evidence. Use the existing profile entry for future decisions.",
            ));
        }
        let task_tags = input
            .task_tags
            .filter(|tags| !tags.is_empty())
            .unwrap_or_else(|| delegation.task_tags.clone());
        let event = FeedbackEvent {
            feedback_id: Uuid::new_v4().to_string(),
            delegation_id: input.delegation_id,
            timestamp: now_string(),
            outcome: input.outcome,
            score: input.score,
            task_tags: normalized_task_tags(&task_tags),
            revision_count: input.revision_count.unwrap_or(0),
            strengths: normalize_notes(&input.strengths),
            weaknesses: normalize_notes(&input.weaknesses),
            prompt_lessons: normalize_notes(&input.prompt_lessons),
            notes: input.notes.and_then(|notes| {
                let notes = notes.trim().to_owned();
                (!notes.is_empty()).then_some(notes)
            }),
            cause: input.cause,
            // The verdict is derived here, so no caller can store a pass it did
            // not prove, and a validator failure never erases the probe itself.
            mutation_verdict: input
                .mutation_evidence
                .as_ref()
                .map(|evidence| classify_mutation_evidence(Some(evidence))),
            mutation_evidence: input.mutation_evidence,
        };
        self.append_event(StoredEvent::Feedback(event.clone()))?;
        let snapshot = self.build_profile(&[])?;
        self.write_snapshot(&snapshot)?;
        Ok(event)
    }

    pub fn find_cwd_for_session(&self, session_id: &str) -> Result<Option<String>> {
        Ok(self
            .find_session_context(session_id)?
            .delegation
            .map(|value| value.cwd))
    }

    pub fn find_session_context(&self, session_id: &str) -> Result<SessionContext> {
        let events = self.read_events()?;
        let delegation = events.iter().rev().find_map(|event| match event {
            StoredEvent::Delegation(value) if value.session_id == session_id => Some(value.clone()),
            _ => None,
        });
        let owner_id = delegation.as_ref().and_then(|value| {
            value.worktree_owner_delegation_id.clone().or_else(|| {
                value
                    .worktree
                    .as_ref()
                    .map(|worktree| worktree.owner_delegation_id.clone())
            })
        });
        let direct_worktree = events.iter().rev().find_map(|event| match event {
            StoredEvent::WorktreeCreated(value)
                if value.session_id == session_id
                    || owner_id.as_deref() == Some(value.delegation_id.as_str()) =>
            {
                Some(value.clone())
            }
            _ => None,
        });
        let finalized = finalized_worktree_ids(&events);
        let worktree = direct_worktree.filter(|value| !finalized.contains(&value.delegation_id));
        let finalizing = match &worktree {
            Some(owner) => self.finalization_intent(owner)?.is_some(),
            None => false,
        };
        Ok(SessionContext {
            delegation,
            worktree,
            finalizing,
        })
    }

    pub fn find_worktree_for_delegation(
        &self,
        delegation_id: &str,
    ) -> Result<Option<WorktreeCreatedEvent>> {
        let events = self.read_events()?;
        let delegation = events.iter().rev().find_map(|event| match event {
            StoredEvent::Delegation(value) if value.delegation_id == delegation_id => Some(value),
            _ => None,
        });
        let owner_id = delegation
            .and_then(|value| {
                value.worktree_owner_delegation_id.as_deref().or_else(|| {
                    value
                        .worktree
                        .as_ref()
                        .map(|worktree| worktree.owner_delegation_id.as_str())
                })
            })
            .unwrap_or(delegation_id);
        let worktree = events.iter().rev().find_map(|event| match event {
            StoredEvent::WorktreeCreated(value) if value.delegation_id == owner_id => {
                Some(value.clone())
            }
            _ => None,
        });
        if finalized_worktree_ids(&events).contains(owner_id) {
            Ok(None)
        } else {
            Ok(worktree)
        }
    }

    pub fn previous_effective_effort(&self, session_id: &str) -> Result<Option<EffortLevel>> {
        let context = self.find_session_context(session_id)?;
        let candidate = context
            .delegation
            .as_ref()
            .and_then(|value| {
                value
                    .effective_effort
                    .as_deref()
                    .or(value.effort.as_deref())
            })
            .or_else(|| {
                context
                    .worktree
                    .as_ref()
                    .and_then(|value| value.effective_effort.as_deref())
            });
        Ok(candidate.and_then(|value| value.parse().ok()))
    }

    /// Read the profile without a candidate cohort. No cohort means no
    /// comparable evidence, so nothing is recommended automatically.
    pub fn build_profile(&self, task_tags: &[String]) -> Result<ProfileSnapshot> {
        self.build_profile_for(task_tags, None)
    }

    pub fn build_profile_for(
        &self,
        task_tags: &[String],
        cohort: Option<&CohortKey>,
    ) -> Result<ProfileSnapshot> {
        let filters = normalized_task_tags(task_tags);
        let events = recent_events(&self.read_events()?);
        let delegations = events
            .iter()
            .filter_map(|event| match event {
                StoredEvent::Delegation(value) => {
                    Some((value.delegation_id.clone(), value.clone()))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        let all_feedback = events
            .iter()
            .filter_map(|event| match event {
                StoredEvent::Feedback(value) => Some(value.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let selected = if filters.is_empty() {
            all_feedback
        } else {
            all_feedback
                .into_iter()
                .filter(|event| event.task_tags.iter().any(|tag| filters.contains(tag)))
                .collect::<Vec<_>>()
        };
        let outcomes = OutcomeCounts {
            accepted: selected
                .iter()
                .filter(|event| event.outcome == Outcome::Accepted)
                .count(),
            revised: selected
                .iter()
                .filter(|event| event.outcome == Outcome::Revised)
                .count(),
            rejected: selected
                .iter()
                .filter(|event| event.outcome == Outcome::Rejected)
                .count(),
        };
        let average_score = (!selected.is_empty()).then(|| {
            round_two(selected.iter().map(|event| event.score).sum::<f64>() / selected.len() as f64)
        });

        let mut tag_groups: BTreeMap<String, Vec<FeedbackEvent>> = BTreeMap::new();
        let mut workflow_groups: BTreeMap<String, Vec<FeedbackEvent>> = BTreeMap::new();
        let mut effort_groups: BTreeMap<String, Vec<FeedbackEvent>> = BTreeMap::new();
        let mut combination_groups: BTreeMap<String, Vec<FeedbackEvent>> = BTreeMap::new();
        for feedback in &selected {
            let delegation = delegations.get(&feedback.delegation_id);
            let workflow_name = workflow_name(delegation);
            let effort_name = effective_effort(delegation);
            workflow_groups
                .entry(workflow_name.to_owned())
                .or_default()
                .push(feedback.clone());
            effort_groups
                .entry(effort_name.to_owned())
                .or_default()
                .push(feedback.clone());
            for tag in &feedback.task_tags {
                tag_groups
                    .entry(tag.clone())
                    .or_default()
                    .push(feedback.clone());
                combination_groups
                    .entry(format!("{tag}|{workflow_name}|{effort_name}"))
                    .or_default()
                    .push(feedback.clone());
            }
        }
        let by_tag = map_stats(&tag_groups);
        let by_workflow = map_stats(&workflow_groups);
        let by_effort = map_stats(&effort_groups);
        let by_combination = map_stats(&combination_groups);

        // Only cohort-exact evidence may change anything automatically. Every
        // other record stays readable history with a named exclusion reason.
        let mut cohort_groups: BTreeMap<String, Vec<FeedbackEvent>> = BTreeMap::new();
        let mut matching = Vec::new();
        let mut excluded_samples = 0;
        let mut exclusion_reasons: BTreeMap<String, usize> = BTreeMap::new();
        for feedback in &selected {
            let resolved = delegations
                .get(&feedback.delegation_id)
                .ok_or(IncomparableReason::UnknownDelegation)
                .and_then(comparable_cohort);
            match resolved {
                Ok(key) => {
                    if cohort.is_some_and(|candidate| *candidate == key) {
                        matching.push(feedback.clone());
                    }
                    cohort_groups
                        .entry(key.key())
                        .or_default()
                        .push(feedback.clone());
                }
                Err(reason) => {
                    excluded_samples += 1;
                    *exclusion_reasons
                        .entry(reason.as_str().to_owned())
                        .or_default() += 1;
                }
            }
        }
        let by_cohort = map_stats(&cohort_groups);
        let comparable_stats = stats_for(&matching);
        let recommendation = if cohort.is_some() {
            recommendation_for_stats(&comparable_stats)
        } else {
            Recommendation::InsufficientEvidence
        };
        let comparable_evidence = ComparableEvidence {
            cohort: cohort.cloned(),
            sample_size: matching.len(),
            excluded_samples,
            exclusion_reasons,
            recommendation,
            strengths: rank_observations(&matching, |event| &event.strengths),
            weaknesses: rank_observations(&matching, |event| &event.weaknesses),
            prompt_lessons: rank_observations(&matching, |event| &event.prompt_lessons),
        };

        Ok(ProfileSnapshot {
            generated_at: now_string(),
            filters: ProfileFilters { task_tags: filters },
            sample_size: selected.len(),
            comparable_sample_size: comparable_evidence.sample_size,
            outcomes,
            average_score,
            recommendation,
            by_tag,
            by_workflow,
            by_effort,
            by_combination,
            observed_strengths: rank_observations(&selected, |event| &event.strengths),
            observed_weaknesses: rank_observations(&selected, |event| &event.weaknesses),
            prompt_lessons: rank_observations(&selected, |event| &event.prompt_lessons),
            evidence_rule: "Recommendations and injected notes change only after 3 observations in the exact same project, model, harness release, effective effort and phase cohort. Untyped legacy history and any other cohort stay readable evidence only. Root still reviews every result.".to_owned(),
            by_cohort,
            comparable_evidence,
        })
    }

    /// Read the candidate cohort's own evidence. An unknown or unmatched cohort
    /// yields insufficient evidence rather than a neighbouring cohort's result.
    pub fn cohort_evidence(
        &self,
        profile: &ProfileSnapshot,
        cohort: Option<&CohortKey>,
    ) -> CohortEvidence {
        let stats = cohort
            .map(CohortKey::key)
            .and_then(|key| profile.by_cohort.get(&key).cloned());
        let comparable_sample_size = stats
            .as_ref()
            .filter(|stats| stats.samples >= 3)
            .map_or(0, |stats| stats.samples);
        CohortEvidence {
            key: cohort.map(CohortKey::key),
            sample_size: stats.as_ref().map_or(0, |stats| stats.samples),
            comparable_sample_size,
            recommendation: stats.as_ref().map_or(
                Recommendation::InsufficientEvidence,
                recommendation_for_stats,
            ),
            excluded_samples: profile.comparable_evidence.excluded_samples,
            exclusion_reasons: profile.comparable_evidence.exclusion_reasons.clone(),
        }
    }

    pub fn combination_evidence(
        &self,
        profile: &ProfileSnapshot,
        task_tags: &[String],
        workflow: ClaudeWorkflow,
        effort: EffortLevel,
    ) -> CombinationEvidence {
        let keys = normalized_task_tags(task_tags)
            .into_iter()
            .map(|tag| format!("{tag}|{workflow}|{effort}"))
            .collect::<Vec<_>>();
        let observed = keys
            .iter()
            .filter_map(|key| profile.by_combination.get(key))
            .collect::<Vec<_>>();
        let comparable = observed
            .iter()
            .filter(|stats| stats.samples >= 3)
            .copied()
            .collect::<Vec<_>>();
        let recommendation = comparable
            .iter()
            .fold(Recommendation::InsufficientEvidence, |current, stats| {
                max_recommendation(current, recommendation_for_stats(stats))
            });
        CombinationEvidence {
            keys,
            sample_size: observed
                .iter()
                .map(|stats| stats.samples)
                .max()
                .unwrap_or(0),
            comparable_sample_size: comparable
                .iter()
                .map(|stats| stats.samples)
                .max()
                .unwrap_or(0),
            recommendation,
        }
    }

    /// Notes injected into a new prompt.
    ///
    /// Only cohort-exact observations qualify: untyped legacy history and other
    /// projects, models, harness releases, efforts or phases inject nothing.
    pub fn adaptive_prompt_notes(&self, profile: &ProfileSnapshot) -> Vec<String> {
        let evidence = &profile.comparable_evidence;
        if evidence.sample_size == 0 {
            return Vec::new();
        }
        let mut notes = Vec::new();
        for item in evidence.strengths.iter().take(3) {
            notes.push(format!(
                "Leverage observed strength ({}): {}",
                item.confidence, item.text
            ));
        }
        for item in &evidence.weaknesses {
            notes.push(format!(
                "Control observed risk ({}): {}",
                item.confidence, item.text
            ));
        }
        for item in &evidence.prompt_lessons {
            notes.push(format!(
                "Apply Root's prompt lesson ({}): {}",
                item.confidence, item.text
            ));
        }
        notes
    }

    /// Keep every applicable risk or stop before inference. Root can narrow the
    /// packet or consolidate duplicate rules; capacity never silently drops one.
    pub fn bounded_adaptive_prompt_notes(&self, profile: &ProfileSnapshot) -> Result<Vec<String>> {
        let notes = self.adaptive_prompt_notes(profile);
        let bytes = notes.iter().map(|note| note.len() + 3).sum::<usize>();
        if bytes > 4096 {
            return Err(BridgeError::new(
                "profile_lesson_capacity_conflict",
                format!("Applicable profile notes require {bytes} bytes; the budget is 4096"),
                "Narrow the packet or consolidate applicable rules before dispatch",
            ));
        }
        Ok(notes)
    }

    /// Read every valid record.  Malformed/unknown lines remain ignorable,
    /// matching the legacy reader and allowing a later record to be useful.
    pub fn read_events(&self) -> Result<Vec<StoredEvent>> {
        self.initialize()?;
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.events_path)
        {
            Ok(file) => file,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(cause) => return Err(internal(format!("cannot read profile events: {cause}"))),
        };
        let reader = BufReader::new(file);
        let mut events = Vec::new();
        for line in reader.lines() {
            let line =
                line.map_err(|cause| internal(format!("cannot read profile events: {cause}")))?;
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(event) = serde_json::from_str::<StoredEvent>(&line) {
                events.push(event);
            }
        }
        Ok(events)
    }

    fn append_event(&self, event: StoredEvent) -> Result<()> {
        self.append_event_within(event, JOURNAL_LOCK_WAIT)
    }

    fn append_event_within(&self, event: StoredEvent, lock_wait: Duration) -> Result<()> {
        self.initialize()?;
        // Serialize append/compaction; the controller lease separately excludes
        // provider execution during finalization. Never lock inside a cache.
        let journal_lease = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600)
            .open(self.state_dir.join("profile.lease"))
            .map_err(|cause| internal(format!("cannot open profile lease: {cause}")))?;
        // Brief contention must not discard this durable record at once.
        let try_lock = || fs2::FileExt::try_lock_exclusive(&journal_lease);
        lock_within(try_lock, lock_wait)
            .map_err(|cause| internal(format!("profile journal is busy: {cause}")))?;
        let _journal_lease = JournalLease::new(journal_lease);
        let mut options = OpenOptions::new();
        options
            .read(true)
            .create(true)
            .append(true)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600);
        let mut file = options
            .open(&self.events_path)
            .map_err(|cause| internal(format!("cannot append profile event: {cause}")))?;
        let mut line = serde_json::to_string(&event)
            .map_err(|cause| internal(format!("cannot encode profile event: {cause}")))?;
        // A torn tail must never swallow a later durable intent/completion.
        if file
            .metadata()
            .map_err(|cause| internal(cause.to_string()))?
            .len()
            > 0
        {
            file.seek(SeekFrom::End(-1))
                .map_err(|cause| internal(cause.to_string()))?;
            let mut tail = [0];
            file.read_exact(&mut tail)
                .map_err(|cause| internal(cause.to_string()))?;
            if tail[0] != b'\n' {
                return Err(internal(
                    "Incomplete profile journal tail; preserve and review it before appending.",
                ));
            }
        }
        line.push('\n');
        file.write_all(line.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|cause| internal(format!("cannot persist profile event: {cause}")))?;
        fs::set_permissions(&self.events_path, fs::Permissions::from_mode(0o600))
            .map_err(|cause| internal(format!("cannot secure profile events: {cause}")))?;
        self.sync_journal_directory()?;
        self.compact_if_needed()
    }

    fn sync_journal_directory(&self) -> Result<()> {
        File::open(&self.state_dir)
            .and_then(|directory| directory.sync_all())
            .map_err(|cause| internal(format!("cannot sync profile journal directory: {cause}")))
    }

    fn compact_if_needed(&self) -> Result<()> {
        let metadata = match fs::metadata(&self.events_path) {
            Ok(metadata) => metadata,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(cause) => return Err(internal(format!("cannot inspect profile events: {cause}"))),
        };
        if metadata.len() <= COMPACT_AT_BYTES {
            return Ok(());
        }
        let events = self.read_events()?;
        let mut kept = retained_older_events(&events);
        kept.extend(recent_events(&events));
        let temporary = self
            .state_dir
            .join(format!("events.jsonl.{}.tmp", Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|cause| {
                internal(format!("cannot create compacted profile events: {cause}"))
            })?;
        for event in kept {
            let line = serde_json::to_string(&event).map_err(|cause| {
                internal(format!("cannot encode compacted profile event: {cause}"))
            })?;
            file.write_all(line.as_bytes())
                .and_then(|()| file.write_all(b"\n"))
                .map_err(|cause| {
                    internal(format!("cannot write compacted profile events: {cause}"))
                })?;
        }
        file.sync_all()
            .map_err(|cause| internal(format!("cannot flush compacted profile events: {cause}")))?;
        drop(file);
        fs::rename(&temporary, &self.events_path).map_err(|cause| {
            internal(format!("cannot install compacted profile events: {cause}"))
        })?;
        fs::set_permissions(&self.events_path, fs::Permissions::from_mode(0o600)).map_err(
            |cause| internal(format!("cannot secure compacted profile events: {cause}")),
        )?;
        self.sync_journal_directory()
    }

    fn write_snapshot(&self, snapshot: &ProfileSnapshot) -> Result<()> {
        self.initialize()?;
        let temporary = self
            .state_dir
            .join(format!("profile.json.{}.tmp", Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|cause| internal(format!("cannot create profile snapshot: {cause}")))?;
        serde_json::to_writer_pretty(&mut file, snapshot)
            .map_err(|cause| internal(format!("cannot encode profile snapshot: {cause}")))?;
        file.write_all(b"\n")
            .and_then(|()| file.flush())
            .map_err(|cause| internal(format!("cannot persist profile snapshot: {cause}")))?;
        drop(file);
        fs::rename(&temporary, &self.snapshot_path)
            .map_err(|cause| internal(format!("cannot install profile snapshot: {cause}")))?;
        fs::set_permissions(&self.snapshot_path, fs::Permissions::from_mode(0o600))
            .map_err(|cause| internal(format!("cannot secure profile snapshot: {cause}")))?;
        Ok(())
    }
}

fn internal(message: impl Into<String>) -> BridgeError {
    BridgeError::internal(message)
}

fn now_string() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn safe_features(values: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for value in values {
        let value = value.trim();
        if !value.is_empty() && !result.iter().any(|item| item == value) {
            result.push(value.to_owned());
        }
        if result.len() == 20 {
            break;
        }
    }
    result
}

fn normalize_notes(values: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for value in values {
        let value = value.trim();
        if !value.is_empty() && !result.iter().any(|item| item == value) {
            result.push(value.to_owned());
        }
        if result.len() == 12 {
            break;
        }
    }
    result
}

fn recent_events(events: &[StoredEvent]) -> Vec<StoredEvent> {
    let start = events.len().saturating_sub(MAX_EVENTS);
    events[start..].to_vec()
}

fn finalized_worktree_ids(events: &[StoredEvent]) -> BTreeSet<String> {
    events
        .iter()
        .filter_map(|event| match event {
            StoredEvent::WorktreeFinalized(value) => Some(value.delegation_id.clone()),
            _ => None,
        })
        .collect()
}

fn active_worktree_owner_ids(events: &[StoredEvent]) -> BTreeSet<String> {
    let finalized = finalized_worktree_ids(events);
    events
        .iter()
        .filter_map(|event| match event {
            StoredEvent::WorktreeCreated(value) if !finalized.contains(&value.delegation_id) => {
                Some(value.delegation_id.clone())
            }
            _ => None,
        })
        .collect()
}

fn retained_older_events(events: &[StoredEvent]) -> Vec<StoredEvent> {
    let older_len = events.len().saturating_sub(MAX_EVENTS);
    if older_len == 0 {
        return Vec::new();
    }
    let owners = active_worktree_owner_ids(events);
    if owners.is_empty() {
        return Vec::new();
    }
    let mut owned_delegation_ids = owners.clone();
    for event in events {
        if let StoredEvent::Delegation(value) = event {
            let owner_id = value.worktree_owner_delegation_id.as_deref().or_else(|| {
                value
                    .worktree
                    .as_ref()
                    .map(|worktree| worktree.owner_delegation_id.as_str())
            });
            if let Some(owner_id) = owner_id.filter(|owner_id| owners.contains(*owner_id)) {
                owned_delegation_ids.insert(owner_id.to_owned());
                owned_delegation_ids.insert(value.delegation_id.clone());
            }
        }
    }
    events[..older_len]
        .iter()
        .filter(|event| match event {
            StoredEvent::WorktreeCreated(value) => owners.contains(&value.delegation_id),
            StoredEvent::WorktreeFinalizing(value) => owners.contains(&value.delegation_id),
            StoredEvent::Delegation(value) => owned_delegation_ids.contains(&value.delegation_id),
            StoredEvent::Feedback(value) => owned_delegation_ids.contains(&value.delegation_id),
            StoredEvent::WorktreeFinalized(_) => false,
        })
        .cloned()
        .collect()
}

fn confidence(count: u32) -> Confidence {
    match count {
        0 | 1 => Confidence::Tentative,
        2 => Confidence::Emerging,
        _ => Confidence::Established,
    }
}

#[cfg(test)]
mod journal_lease_tests {
    use super::*;

    #[test]
    fn completed_append_releases_lease_even_with_an_inherited_descriptor() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.initialize().unwrap();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(dir.path().join("profile.lease"))
            .unwrap();
        fs2::FileExt::try_lock_exclusive(&file).unwrap();
        let inherited = file.try_clone().unwrap();
        let lease = JournalLease::new(file);
        drop(lease);
        // Actual next consumer succeeds while the inherited descriptor lives.
        store.append_delegation(DelegationInput::default()).unwrap();
        assert_eq!(store.read_events().unwrap().len(), 1);
        drop(inherited);
    }

    #[test]
    fn contention_outlasting_the_wait_returns_the_busy_error_without_appending() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path());
        store.initialize().unwrap();
        let holder = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(dir.path().join("profile.lease"))
            .unwrap();
        fs2::FileExt::try_lock_exclusive(&holder).unwrap();
        // The holder outlasts the short injected wait. A blocking lock would
        // wait for this release and append, so it fails here instead of hanging.
        let held = Duration::from_millis(500);
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(held);
            fs2::FileExt::unlock(&holder).unwrap();
        });
        let event = StoredEvent::WorktreeFinalized(WorktreeFinalizedEvent {
            delegation_id: "synthetic-expired".into(),
            timestamp: now_string(),
            reviewed_diff_sha256: "a".repeat(64),
        });
        let wait = Duration::from_millis(50);
        let started = Instant::now();
        let error = store.append_event_within(event, wait).unwrap_err();
        let waited = started.elapsed();
        releaser.join().unwrap();
        assert_eq!(error.code, "internal_error");
        assert!(error.message.starts_with("profile journal is busy"));
        assert!(waited >= wait, "retried until the deadline");
        assert!(waited < held, "bounded, never blocking");
        assert!(store.read_events().unwrap().is_empty());
        // The expired attempt never held the lease: the next append proceeds.
        store.append_delegation(DelegationInput::default()).unwrap();
        assert_eq!(store.read_events().unwrap().len(), 1);
    }

    #[test]
    fn only_would_block_contention_is_retried() {
        let mut attempts = 0;
        let error = lock_within(
            || {
                attempts += 1;
                Err(std::io::Error::from_raw_os_error(libc::ENOLCK))
            },
            JOURNAL_LOCK_WAIT,
        )
        .unwrap_err();
        assert_eq!(attempts, 1, "a non-contention error returns at once");
        assert_eq!(error.raw_os_error(), Some(libc::ENOLCK));

        let mut attempts = 0;
        lock_within(
            || {
                attempts += 1;
                if attempts < 3 {
                    Err(std::io::Error::from_raw_os_error(libc::EWOULDBLOCK))
                } else {
                    Ok(())
                }
            },
            JOURNAL_LOCK_WAIT,
        )
        .unwrap();
        assert_eq!(attempts, 3, "contention is retried until it clears");
    }
}

fn rank_observations<F>(events: &[FeedbackEvent], select: F) -> Vec<RankedObservation>
where
    F: Fn(&FeedbackEvent) -> &[String],
{
    let mut grouped: BTreeMap<String, RankedObservation> = BTreeMap::new();
    for event in events {
        for raw in select(event) {
            let text = raw.trim();
            let key = text.to_lowercase();
            if text.is_empty() || key.is_empty() {
                continue;
            }
            let item = grouped.entry(key).or_insert_with(|| RankedObservation {
                text: text.to_owned(),
                count: 0,
                confidence: Confidence::Tentative,
                last_seen: event.timestamp.clone(),
            });
            item.count += 1;
            if event.timestamp > item.last_seen {
                item.last_seen = event.timestamp.clone();
            }
            item.confidence = confidence(item.count);
        }
    }
    let mut values = grouped.into_values().collect::<Vec<_>>();
    values.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| right.last_seen.cmp(&left.last_seen))
    });
    values.truncate(10);
    values
}

fn round_two(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn stats_for(events: &[FeedbackEvent]) -> EvidenceStats {
    let samples = events.len();
    EvidenceStats {
        samples,
        accepted: events
            .iter()
            .filter(|event| event.outcome == Outcome::Accepted)
            .count(),
        revised: events
            .iter()
            .filter(|event| event.outcome == Outcome::Revised)
            .count(),
        rejected: events
            .iter()
            .filter(|event| event.outcome == Outcome::Rejected)
            .count(),
        average_score: if samples == 0 {
            0.0
        } else {
            round_two(events.iter().map(|event| event.score).sum::<f64>() / samples as f64)
        },
        average_revisions: if samples == 0 {
            0.0
        } else {
            round_two(
                events
                    .iter()
                    .map(|event| event.revision_count as f64)
                    .sum::<f64>()
                    / samples as f64,
            )
        },
    }
}

fn map_stats(groups: &BTreeMap<String, Vec<FeedbackEvent>>) -> BTreeMap<String, EvidenceStats> {
    groups
        .iter()
        .map(|(key, values)| (key.clone(), stats_for(values)))
        .collect()
}

fn recommendation_for_stats(stats: &EvidenceStats) -> Recommendation {
    if stats.samples < 3 {
        return Recommendation::InsufficientEvidence;
    }
    let accepted_rate = stats.accepted as f64 / stats.samples as f64;
    let rejected_rate = stats.rejected as f64 / stats.samples as f64;
    if stats.average_score >= 4.0 && accepted_rate >= 0.6 {
        Recommendation::DelegateConfidently
    } else if stats.average_score < 2.75 || rejected_rate >= 0.4 {
        Recommendation::PreferSolUnlessIndependentViewIsValuable
    } else {
        Recommendation::DelegateWithStrictCriteria
    }
}

fn max_recommendation(left: Recommendation, right: Recommendation) -> Recommendation {
    if right.severity() > left.severity() {
        right
    } else {
        left
    }
}

fn effective_effort(event: Option<&DelegationEvent>) -> &str {
    event
        .and_then(|event| {
            event
                .effective_effort
                .as_deref()
                .or(event.effort.as_deref())
        })
        .unwrap_or("high")
}

fn workflow_name(event: Option<&DelegationEvent>) -> &str {
    event
        .and_then(|event| event.workflow.as_deref())
        .unwrap_or("none")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Read;
    use tempfile::tempdir;

    fn delegation(store: &ProfileStore, id: &str, tags: &[&str]) -> DelegationEvent {
        store
            .append_delegation(DelegationInput {
                delegation_id: Some(id.to_owned()),
                session_id: format!("session-{id}"),
                task_fingerprint: store.fingerprint(id),
                task_tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
                cwd: store.state_dir.display().to_string(),
                filesystem_access: "read-only".into(),
                effort: Some("high".into()),
                requested_effort: Some("auto".into()),
                effective_effort: Some("high".into()),
                workflow: Some("code-review".into()),
                actual_models: vec![crate::models::latest(crate::models::OPUS).into()],
                duration_ms: Some(100.0),
                ..DelegationInput::default()
            })
            .unwrap()
    }

    #[test]
    fn profile_keeps_legacy_json_names_and_conservative_recommendation() {
        let root = tempdir().unwrap();
        let store = ProfileStore::new(root.path());
        let first = delegation(&store, "one", &["Architecture Review"]);
        store
            .append_feedback(FeedbackInput {
                delegation_id: first.delegation_id,
                outcome: Outcome::Accepted,
                score: 5.0,
                prompt_lessons: vec!["Require file references".into()],
                ..FeedbackInput::default()
            })
            .unwrap();
        let profile = store
            .build_profile(&["architecture-review".into()])
            .unwrap();
        assert_eq!(profile.sample_size, 1);
        assert_eq!(profile.recommendation, Recommendation::InsufficientEvidence);
        let json = serde_json::to_value(&profile).unwrap();
        assert!(json.get("generatedAt").is_some());
        assert!(json.get("sampleSize").is_some());
        assert!(json["byCombination"]["architecture-review|code-review|high"].is_object());
    }

    #[test]
    fn duplicate_feedback_and_worktree_are_rejected_with_legacy_codes() {
        let root = tempdir().unwrap();
        let store = ProfileStore::new(root.path());
        let event = delegation(&store, "one", &["routine"]);
        let feedback = FeedbackInput {
            delegation_id: event.delegation_id.clone(),
            outcome: Outcome::Revised,
            score: 3.0,
            ..FeedbackInput::default()
        };
        store.append_feedback(feedback.clone()).unwrap();
        assert_eq!(
            store.append_feedback(feedback).unwrap_err().code,
            "feedback_already_recorded"
        );
        let worktree = WorktreeCreatedInput {
            delegation_id: "owner".into(),
            session_id: "session".into(),
            path: "/managed/worktree".into(),
            cwd: "/managed/worktree".into(),
            source_root: "/source".into(),
            source_cwd: "/source".into(),
            baseline_commit: "a".repeat(40),
            git_common_dir: "/source/.git".into(),
            ..WorktreeCreatedInput::default()
        };
        store.append_worktree_created(worktree.clone()).unwrap();
        assert_eq!(
            store.append_worktree_created(worktree).unwrap_err().code,
            "worktree_already_recorded"
        );
    }

    #[test]
    fn old_event_shape_without_workflow_metadata_is_readable() {
        let root = tempdir().unwrap();
        let store = ProfileStore::new(root.path());
        store.initialize().unwrap();
        let mut file = File::create(&store.events_path).unwrap();
        writeln!(
            file,
            "{}",
            serde_json::json!({
                "event": "delegation",
                "delegationId": "one",
                "timestamp": "2026-01-01T00:00:00Z",
                "sessionId": "session-one",
                "taskFingerprint": "a".repeat(64),
                "taskTags": ["russian-writing"],
                "cwd": "/tmp",
                "filesystemAccess": "none",
                "effort": "high",
                "actualModels": [crate::models::latest(crate::models::OPUS)],
                "durationMs": 100
            })
        )
        .unwrap();
        writeln!(
            file,
            "{}",
            serde_json::json!({
                "event": "feedback",
                "feedbackId": "feedback-one",
                "delegationId": "one",
                "timestamp": "2026-01-01T00:01:00Z",
                "outcome": "revised",
                "score": 3,
                "taskTags": ["russian-writing"],
                "revisionCount": 1,
                "strengths": ["Natural tone"],
                "weaknesses": ["Too long"],
                "promptLessons": ["Set a hard limit"]
            })
        )
        .unwrap();
        let profile = store.build_profile(&["russian-writing".into()]).unwrap();
        assert_eq!(profile.by_workflow["none"].samples, 1);
        assert_eq!(profile.by_effort["high"].samples, 1);
        assert_eq!(
            profile.by_combination["russian-writing|none|high"].samples,
            1
        );
        let mut raw = String::new();
        File::open(&store.events_path)
            .unwrap()
            .read_to_string(&mut raw)
            .unwrap();
        assert!(raw.contains("delegationId"));
    }
}

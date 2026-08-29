//! Durable, backward-compatible behavioural evidence for the Opus bridge.
//!
//! The journal is deliberately boring JSONL (one JSON object per line).  It
//! remains readable by the existing TypeScript bridge and by older state
//! directories, while the Rust implementation adds no new authority: only
//! Sol-authored feedback changes the profile snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::error::BridgeError;
use super::policy::{ClaudeWorkflow, EffortLevel, normalized_task_tags};

pub const MAX_EVENTS: usize = 2_000;
pub const COMPACT_AT_BYTES: u64 = 2_000_000;

/// The outcome recorded by Sol after reviewing a delegation.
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

/// Tagged at the `event` field to accept the exact legacy JSONL shape.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum StoredEvent {
    Delegation(DelegationEvent),
    Feedback(FeedbackEvent),
    WorktreeCreated(WorktreeCreatedEvent),
    WorktreeFinalized(WorktreeFinalizedEvent),
}

impl StoredEvent {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Delegation(_) => "delegation",
            Self::Feedback(_) => "feedback",
            Self::WorktreeCreated(_) => "worktree_created",
            Self::WorktreeFinalized(_) => "worktree_finalized",
        }
    }

    pub fn delegation_id(&self) -> Option<&str> {
        match self {
            Self::Delegation(event) => Some(&event.delegation_id),
            Self::Feedback(event) => Some(&event.delegation_id),
            Self::WorktreeCreated(event) => Some(&event.delegation_id),
            Self::WorktreeFinalized(event) => Some(&event.delegation_id),
        }
    }

    pub fn timestamp(&self) -> &str {
        match self {
            Self::Delegation(event) => &event.timestamp,
            Self::Feedback(event) => &event.timestamp,
            Self::WorktreeCreated(event) => &event.timestamp,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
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
}

#[derive(Clone, Debug)]
pub struct ProfileStore {
    pub state_dir: PathBuf,
    pub events_path: PathBuf,
    pub snapshot_path: PathBuf,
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
            .join(".codex/state/delegate-to-opus");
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
        let event = WorktreeFinalizedEvent {
            delegation_id: ownership.delegation_id,
            timestamp: now_string(),
            reviewed_diff_sha256: reviewed_diff_sha256.into(),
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
                    "Unknown delegation_id {}; record feedback using an ID returned by delegate_to_opus.",
                    input.delegation_id
                ),
                "Use the delegation_id from a successful delegate_to_opus call.",
            ));
        };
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
        Ok(SessionContext {
            delegation,
            worktree,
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

    pub fn build_profile(&self, task_tags: &[String]) -> Result<ProfileSnapshot> {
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
        let mut comparable = by_combination
            .values()
            .filter(|stats| stats.samples >= 3)
            .collect::<Vec<_>>();
        comparable.sort_by(|left, right| {
            right
                .samples
                .cmp(&left.samples)
                .then_with(|| left.average_score.total_cmp(&right.average_score))
        });
        let recommendation = comparable
            .iter()
            .fold(Recommendation::InsufficientEvidence, |current, stats| {
                max_recommendation(current, recommendation_for_stats(stats))
            });

        Ok(ProfileSnapshot {
            generated_at: now_string(),
            filters: ProfileFilters { task_tags: filters },
            sample_size: selected.len(),
            comparable_sample_size: comparable.first().map_or(0, |stats| stats.samples),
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
            evidence_rule: "Workflow/effort recommendations change only after 3 comparable observations for the same task tag × workflow × effective effort. Sol still reviews every result.".to_owned(),
        })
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

    pub fn adaptive_prompt_notes(&self, profile: &ProfileSnapshot) -> Vec<String> {
        if profile.sample_size == 0 {
            return Vec::new();
        }
        let mut notes = Vec::new();
        for item in profile.observed_strengths.iter().take(3) {
            notes.push(format!(
                "Leverage observed strength ({}): {}",
                item.confidence, item.text
            ));
        }
        for item in profile.observed_weaknesses.iter().take(4) {
            notes.push(format!(
                "Control observed risk ({}): {}",
                item.confidence, item.text
            ));
        }
        for item in profile.prompt_lessons.iter().take(4) {
            notes.push(format!(
                "Apply Sol's prompt lesson ({}): {}",
                item.confidence, item.text
            ));
        }
        notes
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
        self.initialize()?;
        let mut options = OpenOptions::new();
        options
            .create(true)
            .append(true)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600);
        let mut file = options
            .open(&self.events_path)
            .map_err(|cause| internal(format!("cannot append profile event: {cause}")))?;
        let line = serde_json::to_string(&event)
            .map_err(|cause| internal(format!("cannot encode profile event: {cause}")))?;
        file.write_all(line.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .and_then(|()| file.flush())
            .map_err(|cause| internal(format!("cannot persist profile event: {cause}")))?;
        fs::set_permissions(&self.events_path, fs::Permissions::from_mode(0o600))
            .map_err(|cause| internal(format!("cannot secure profile events: {cause}")))?;
        self.compact_if_needed()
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
        file.flush()
            .map_err(|cause| internal(format!("cannot flush compacted profile events: {cause}")))?;
        drop(file);
        fs::rename(&temporary, &self.events_path).map_err(|cause| {
            internal(format!("cannot install compacted profile events: {cause}"))
        })?;
        fs::set_permissions(&self.events_path, fs::Permissions::from_mode(0o600)).map_err(
            |cause| internal(format!("cannot secure compacted profile events: {cause}")),
        )?;
        Ok(())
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
                actual_models: vec!["claude-opus-5".into()],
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
                "actualModels": ["claude-opus-5"],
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

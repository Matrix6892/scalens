//! `scalens cycle`: one prepared (R2) Opus delegation as one durable command
//! sequence.
//!
//! The cycle removes the mechanical glue between the manual steps and keeps
//! every Root judgment manual. It calls the same Rust functions the manual
//! commands call, and repeats none of their validation:
//! [`routing::select`] (`route select`), [`LearningCycle::prepare`]
//! (`learning prepare`), [`lint::Rules::lint`] (`brief lint --kind
//! bridge-job`), [`jobs::start`] and [`jobs::get`] (`start_claude_job`,
//! `get_claude_job`), [`prepared::accept_understanding`] (`learning
//! accept-understanding`) and [`LearningCycle::capture_experience`] (`learning
//! capture --job`).
//!
//! One cycle is one directory (0700): `cycle.json` plus the files it binds by
//! digest (0600). The state is a closed enum and every transition is checked
//! against [`State::after`]. Every write is a temporary file and an atomic
//! rename under the per-cycle lock, so a crash between two steps leaves the
//! previous valid record, and `status` names the next action from its state.
//!
//! Nothing here accepts an understanding on its own, changes the route, model
//! or effort bound at `start`, merges, commits, pushes or removes a worktree.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::brief::{self, lint};
use crate::held_lock::HeldLock;
use crate::learning::{self, CaptureSource, Judgment, LearningCycle, PrepareOutcome};
use crate::opus::{error::BridgeError, evidence::LaunchObservation, jobs, prepared};
use crate::{harness, models, routing};

/// The `cycle.json` schema.
pub const SCHEMA: &str = "scalens.cycle.v1";
/// The brief kind a prepared Opus job is linted as.
pub const LINT_KIND: &str = "bridge-job";
/// The cycle record.
pub const RECORD_FILE: &str = "cycle.json";
/// The PreparedDelegation of an understanding turn.
pub const PREPARED_FILE: &str = "prepared.json";
/// The PreparationBlocked object of a blocked preparation.
pub const PREPARATION_BLOCKED_FILE: &str = "preparation-blocked.json";
/// The compiled Brief markdown that was linted.
pub const BRIEF_FILE: &str = "brief.md";
/// The brief lint report.
pub const LINT_FILE: &str = "lint.json";
/// The UnderstandingReceipt extracted from the understanding turn.
pub const RECEIPT_FILE: &str = "understanding-receipt.json";
/// The PreparedDelegation sealed by Root's acceptance.
pub const SEALED_FILE: &str = "sealed.json";
/// The experience capture receipt.
pub const CAPTURE_FILE: &str = "capture.json";

const LOCK_FILE: &str = "cycle.lock";
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REASON_CHARS: usize = 2_000;
/// The capture project the manual `learning capture` defaults to.
const CAPTURE_PROJECT: &str = "scalens";

pub type Result<T> = std::result::Result<T, CycleError>;

// ------------------------------------------------------------------ states --

/// Where one cycle stands. The set is closed: an unknown string is not a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Route, preparation and lint passed; the understanding turn is not yet
    /// dispatched.
    Prepared,
    UnderstandingRunning,
    /// The understanding job delivered and its receipt was extracted.
    UnderstandingReady,
    /// Root accepted the understanding; the execution turn is not yet
    /// dispatched.
    Sealed,
    ExecutionRunning,
    ExecutionReady,
    /// Root's judgment is recorded as an experience row. Final.
    Captured,
    /// Route selection, preparation or lint stopped the cycle before any
    /// dispatch. Final.
    Blocked,
    UnderstandingFailed,
    ExecutionFailed,
    /// Root rejected the understanding.
    Abandoned,
}

impl State {
    pub const ALL: [State; 11] = [
        State::Prepared,
        State::UnderstandingRunning,
        State::UnderstandingReady,
        State::Sealed,
        State::ExecutionRunning,
        State::ExecutionReady,
        State::Captured,
        State::Blocked,
        State::UnderstandingFailed,
        State::ExecutionFailed,
        State::Abandoned,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Prepared => "prepared",
            Self::UnderstandingRunning => "understanding_running",
            Self::UnderstandingReady => "understanding_ready",
            Self::Sealed => "sealed",
            Self::ExecutionRunning => "execution_running",
            Self::ExecutionReady => "execution_ready",
            Self::Captured => "captured",
            Self::Blocked => "blocked",
            Self::UnderstandingFailed => "understanding_failed",
            Self::ExecutionFailed => "execution_failed",
            Self::Abandoned => "abandoned",
        }
    }

    /// The one transition table. `from` is `None` for a cycle being created;
    /// every pair not listed is refused.
    pub fn after(from: Option<State>, event: Event) -> Option<State> {
        use Event as E;
        use State as S;
        Some(match (from, event) {
            (None, E::Prepared) => S::Prepared,
            (None, E::Blocked) => S::Blocked,
            (Some(S::Prepared), E::UnderstandingDispatched) => S::UnderstandingRunning,
            (Some(S::UnderstandingRunning), E::UnderstandingDelivered) => S::UnderstandingReady,
            (Some(S::UnderstandingRunning), E::UnderstandingFailed) => S::UnderstandingFailed,
            (Some(S::UnderstandingReady), E::Accepted) => S::Sealed,
            (Some(S::UnderstandingReady), E::Rejected) => S::Abandoned,
            (Some(S::Sealed), E::ExecutionDispatched) => S::ExecutionRunning,
            (Some(S::ExecutionRunning), E::ExecutionDelivered) => S::ExecutionReady,
            (Some(S::ExecutionRunning), E::ExecutionFailed) => S::ExecutionFailed,
            (Some(S::ExecutionFailed), E::ExecutionContinued) => S::ExecutionRunning,
            (Some(S::UnderstandingFailed), E::UnderstandingRedispatched) => S::UnderstandingRunning,
            (Some(S::ExecutionFailed), E::ExecutionRedispatched) => S::ExecutionRunning,
            (Some(S::UnderstandingFailed | S::ExecutionFailed), E::Rerouted) => S::Abandoned,
            (
                Some(
                    S::ExecutionReady | S::ExecutionFailed | S::UnderstandingFailed | S::Abandoned,
                ),
                E::Captured,
            ) => S::Captured,
            _ => return None,
        })
    }
}

impl fmt::Display for State {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What moves a cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Prepared,
    Blocked,
    UnderstandingDispatched,
    UnderstandingDelivered,
    UnderstandingFailed,
    Accepted,
    Rejected,
    ExecutionDispatched,
    ExecutionDelivered,
    ExecutionFailed,
    /// Root's one explicit continuation of an interrupted execution.
    ExecutionContinued,
    Captured,
    /// Root's explicit repeat of an understanding turn a subscription
    /// preflight refused before any model process started.
    UnderstandingRedispatched,
    /// The same for an execution turn.
    ExecutionRedispatched,
    /// Root moved the packet of a preflight-refused cycle to a new cycle on
    /// another route.
    Rerouted,
}

impl Event {
    pub const ALL: [Event; 15] = [
        Event::Prepared,
        Event::Blocked,
        Event::UnderstandingDispatched,
        Event::UnderstandingDelivered,
        Event::UnderstandingFailed,
        Event::Accepted,
        Event::Rejected,
        Event::ExecutionDispatched,
        Event::ExecutionDelivered,
        Event::ExecutionFailed,
        Event::ExecutionContinued,
        Event::Captured,
        Event::UnderstandingRedispatched,
        Event::ExecutionRedispatched,
        Event::Rerouted,
    ];
}

/// One of the two bridge turns of a cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Understanding,
    Execution,
}

impl Phase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Understanding => "understanding",
            Self::Execution => "execution",
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Why `start` stopped before any dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    /// The work class does not select the prepared route's executor, family
    /// or effort.
    RouteSelectionMismatch,
    /// `learning prepare` returned PreparationBlocked.
    PreparationBlocked,
    /// `brief lint --kind bridge-job` reported findings on the compiled Brief.
    BriefLintFindings,
}

// ------------------------------------------------------------------ errors --

#[derive(Debug, Error)]
pub enum CycleError {
    /// The cycle is not in a state, or lacks a condition, that allows the
    /// action. `allowed` names what the action needs.
    #[error("cycle {cycle_id} is {state}; {action} needs {allowed}")]
    Refused {
        cycle_id: String,
        state: State,
        action: &'static str,
        allowed: String,
    },
    /// The bridge refused a dispatch; the cycle stays where it was, and
    /// `command` repeats it.
    #[error(
        "cycle {cycle_id} stays {state}: the bridge refused the {phase} dispatch with {code}: {message} Next: {next_action} Then run `scalens cycle {command} {cycle_id}`.",
        code = .error.code, message = .error.message, next_action = .error.next_action
    )]
    Dispatch {
        cycle_id: String,
        state: State,
        phase: Phase,
        /// `resume`, `continue` for a continuation, or `redispatch`.
        command: &'static str,
        error: Box<BridgeError>,
    },
    /// The bridge refused a read or an acceptance; the cycle is unchanged.
    #[error(
        "cycle {cycle_id} stays {state}: {action} was refused with {code}: {message} Next: {next_action}",
        code = .error.code, message = .error.message, next_action = .error.next_action
    )]
    Bridge {
        cycle_id: String,
        state: State,
        action: &'static str,
        error: Box<BridgeError>,
    },
    #[error("{0}")]
    Contract(String),
    #[error(
        "cycle_wait_interval_invalid: Wait interval must be at least one second when timeout is nonzero."
    )]
    WaitIntervalInvalid,
    #[error(transparent)]
    Learning(#[from] learning::LearningError),
    #[error(transparent)]
    Brief(#[from] brief::BriefError),
    #[error("{action} {path}: {source}", path = .path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

fn contract(message: impl Into<String>) -> CycleError {
    CycleError::Contract(message.into())
}

fn io_error(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> CycleError {
    let path = path.to_path_buf();
    move |source| CycleError::Io {
        action,
        path,
        source,
    }
}

// ------------------------------------------------------------------ record --

/// `cycle.json`: everything one cycle established, and how it got there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CycleRecord {
    pub schema: String,
    pub cycle_id: String,
    pub state: State,
    pub created_at: String,
    pub updated_at: String,
    pub bridge_state: String,
    pub learning_state: String,
    /// The source checkout the isolated worktree snapshots.
    pub source_cwd: String,
    pub packet: PacketRef,
    pub work_class: String,
    pub route: RouteRecord,
    pub prepared: Option<PreparedRef>,
    pub lint: Option<LintRef>,
    pub blocked: Option<BlockRef>,
    pub understanding: Option<JobRef>,
    pub receipt: Option<ReceiptRef>,
    pub sealed: Option<SealedRef>,
    pub execution: Option<JobRef>,
    /// Every superseded execution job, oldest first: `continue` moves the
    /// failed execution here when the bridge accepts its continuation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub execution_attempts: Vec<JobRef>,
    /// Every job a subscription preflight refused before any model process
    /// started, oldest first: `redispatch` moves it here when the bridge
    /// accepts the repeated dispatch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preflight_refusals: Vec<JobRef>,
    /// The preflight-refused cycle whose packet `reroute` moved here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerouted_from: Option<ReroutedFrom>,
    /// The cycle `reroute` moved this cycle's packet to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerouted_to: Option<ReroutedTo>,
    /// The new cycle directory reserved before a reroute starts preparation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reroute_intent: Option<RerouteIntent>,
    pub abandoned: Option<AbandonRef>,
    pub capture: Option<CaptureRef>,
    /// The last dispatch the bridge refused. Cleared by the next dispatch.
    pub last_error: Option<ErrorRef>,
    /// Proven pre-job refusals, in admission order. Retrying clears last_error
    /// but never removes these events. Packet and route remain fixed at start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admission_refusals: Vec<ErrorRef>,
    pub history: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PacketRef {
    pub packet_id: String,
    pub task_family: String,
    /// `brief::digest` of the source packet, as PreparationBlocked records it.
    pub digest: String,
}

/// The executable route decision and the prepared route it was checked
/// against. Fixed at `start`; nothing later changes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteRecord {
    pub route_id: String,
    pub provider: String,
    pub model: String,
    pub reasoning: String,
    pub harness: String,
    pub harness_release: String,
    pub agent_mode: String,
    /// `route select` output for the work class.
    pub selection: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparedRef {
    pub file: String,
    /// SHA-256 of the file bytes.
    pub sha256: String,
    pub prepared_delegation_digest: String,
    pub compiled_brief_digest: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LintRef {
    pub file: String,
    pub clean: bool,
    pub findings: usize,
    pub fired_rules: Vec<String>,
    pub rules_version: u64,
    pub rules_digest: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockRef {
    pub kind: BlockKind,
    pub reason: String,
}

/// One dispatched bridge job, as last observed from its job record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobRef {
    pub phase: Phase,
    pub request_key: String,
    pub job_id: String,
    pub dispatched_at: String,
    /// The bridge job status: queued, running, completed, failed or
    /// interrupted.
    pub job_status: String,
    pub session_id: Option<String>,
    pub created_at: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// The typed failure code of a failed or interrupted job.
    pub error_code: Option<String>,
    pub worktree: Option<String>,
    pub diff_sha256: Option<String>,
    pub changed_files: Option<u64>,
    /// `passed`, `failed`, `not_run`, or `none` when no recipe was bound.
    pub self_check: Option<String>,
    /// The harness-reported duration of the turn.
    pub duration_ms: Option<u64>,
    /// The provider's `error.details.retry_after`: the RFC3339 time before
    /// which `continue` refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<String>,
    /// Conservative invocation admission fact, not proof a process started:
    /// `invocation_evidence.capture_state`: `false` only for `absent_intent`,
    /// `true` for any other state, absent when the job record states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_invoked: Option<bool>,
    /// Diagnostic only, from the bridge's identity-validated immutable outcome.
    /// A missing older field stays unknown and never permits redispatch.
    #[serde(default)]
    pub launch_observation: LaunchObservation,
}

/// Where a rerouted cycle's packet came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReroutedFrom {
    pub cycle_id: String,
    /// The job the subscription preflight refused.
    pub job_id: String,
    pub error_code: String,
}

/// Where a rerouted cycle's packet went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReroutedTo {
    pub cycle_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RerouteIntent {
    pub cycle_dir: String,
    pub route_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptRef {
    pub file: String,
    pub sha256: String,
    /// The receipt's own `status`: aligned, needs_context or conflict.
    pub status: Option<String>,
    /// Whether the receipt passes `brief validate-understanding` against the
    /// prepared packet. Informational: only `accept` decides.
    pub valid: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedRef {
    pub file: String,
    pub sha256: String,
    pub prepared_delegation_digest: String,
    pub accepted_understanding_receipt_digest: String,
    pub prior_conflicts: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbandonRef {
    pub reason: String,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureRef {
    pub phase: Phase,
    pub job_id: String,
    pub experience_id: String,
    /// The job already had exactly one row, which the cycle adopted instead
    /// of recording a second judgment.
    pub adopted_existing: bool,
    pub file: Option<String>,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorRef {
    pub action: String,
    pub code: String,
    pub message: String,
    pub at: String,
    /// The refusal's `details.retry_after`: the RFC3339 time before which
    /// `resume` refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub from: Option<State>,
    pub to: State,
    pub event: Event,
    pub at: String,
}

impl CycleRecord {
    /// Move along the transition table, or refuse.
    fn apply(&mut self, event: Event, action: &'static str) -> Result<()> {
        let Some(to) = State::after(Some(self.state), event) else {
            return Err(CycleError::Refused {
                cycle_id: self.cycle_id.clone(),
                state: self.state,
                action,
                allowed: State::ALL
                    .into_iter()
                    .filter(|state| State::after(Some(*state), event).is_some())
                    .map(State::as_str)
                    .collect::<Vec<_>>()
                    .join(" or "),
            });
        };
        self.history.push(Transition {
            from: Some(self.state),
            to,
            event,
            at: now(),
        });
        self.state = to;
        Ok(())
    }

    /// Refuse `action` unless the cycle is in one of `allowed`.
    fn require(&self, action: &'static str, allowed: &[State]) -> Result<()> {
        if allowed.contains(&self.state) {
            return Ok(());
        }
        Err(CycleError::Refused {
            cycle_id: self.cycle_id.clone(),
            state: self.state,
            action,
            allowed: allowed
                .iter()
                .map(|state| state.as_str())
                .collect::<Vec<_>>()
                .join(" or "),
        })
    }

    /// How many preflight-refused jobs of `phase` a redispatch superseded.
    fn refusals(&self, phase: Phase) -> usize {
        self.preflight_refusals
            .iter()
            .filter(|job| job.phase == phase)
            .count()
    }

    /// Refuse `action`, which needs `unmet`.
    fn refuse(&self, action: &'static str, unmet: String) -> CycleError {
        CycleError::Refused {
            cycle_id: self.cycle_id.clone(),
            state: self.state,
            action,
            allowed: unmet,
        }
    }

    /// Refuse `action` while the provider's `retry_after` lies ahead. A
    /// present value that is not an RFC3339 time fails closed.
    fn retry_after<'a>(&'a self, job_retry_after: Option<&'a str>) -> Result<Option<&'a str>> {
        let error_retry_after = self
            .last_error
            .as_ref()
            .and_then(|error| error.retry_after.as_deref());
        let mut latest = None;
        for text in [job_retry_after, error_retry_after].into_iter().flatten() {
            let time = retry_time(text)?;
            if latest.is_none_or(|(_, previous)| time > previous) {
                latest = Some((text, time));
            }
        }
        Ok(latest.map(|(text, _)| text))
    }

    fn require_retry_time(
        &self,
        action: &'static str,
        job_retry_after: Option<&str>,
    ) -> Result<()> {
        let Some(text) = self.retry_after(job_retry_after)? else {
            return Ok(());
        };
        if Utc::now() < retry_time(text)? {
            return Err(CycleError::Refused {
                cycle_id: self.cycle_id.clone(),
                state: self.state,
                action,
                allowed: format!("the provider's retry time to pass: retry after {text}"),
            });
        }
        Ok(())
    }

    /// A record is read only when its history replays through the transition
    /// table to its state and it holds what that state needs.
    fn check(&self) -> Result<()> {
        if self.schema != SCHEMA {
            return Err(contract(format!(
                "{RECORD_FILE} declares schema {}, not {SCHEMA}",
                self.schema
            )));
        }
        Uuid::parse_str(&self.cycle_id)
            .map_err(|_| contract(format!("{RECORD_FILE} names no cycle UUID")))?;
        for refusal in &self.admission_refusals {
            if !matches!(
                refusal.action.as_str(),
                "dispatch understanding" | "dispatch execution"
            ) || !admission_refusal_code(&refusal.code)
                || DateTime::parse_from_rfc3339(&refusal.at).is_err()
                || self.prepared.is_none()
                || self.lint.as_ref().is_none_or(|lint| !lint.clean)
                || (refusal.action == "dispatch execution"
                    && !self
                        .history
                        .iter()
                        .any(|step| step.event == Event::Accepted))
            {
                return Err(contract(format!(
                    "{RECORD_FILE} contains an invalid admission refusal"
                )));
            }
        }
        let mut current = None;
        for step in &self.history {
            if step.from != current || State::after(step.from, step.event) != Some(step.to) {
                return Err(contract(format!(
                    "{RECORD_FILE} history does not follow the transition table at {:?} -> {}",
                    step.event, step.to
                )));
            }
            current = Some(step.to);
        }
        if current != Some(self.state) {
            return Err(contract(format!(
                "{RECORD_FILE} history does not end in its state {}",
                self.state
            )));
        }
        let continued = self
            .history
            .iter()
            .filter(|step| step.event == Event::ExecutionContinued)
            .count();
        if continued != self.execution_attempts.len() || continued > 1 {
            return Err(contract(format!(
                "{RECORD_FILE} history holds {continued} execution_continued step(s) but execution_attempts holds {} job(s); a cycle continues at most once, and each continuation supersedes one attempt",
                self.execution_attempts.len()
            )));
        }
        if let Some(attempt) = self
            .execution_attempts
            .iter()
            .find(|attempt| attempt.phase != Phase::Execution || attempt.error_code.is_none())
        {
            return Err(contract(format!(
                "{RECORD_FILE} execution_attempts holds job {}, which is not a failed execution",
                attempt.job_id
            )));
        }
        for (phase, event) in [
            (Phase::Understanding, Event::UnderstandingRedispatched),
            (Phase::Execution, Event::ExecutionRedispatched),
        ] {
            let redispatched = self
                .history
                .iter()
                .filter(|step| step.event == event)
                .count();
            let refused = self.refusals(phase);
            if redispatched != refused {
                return Err(contract(format!(
                    "{RECORD_FILE} history holds {redispatched} {phase}_redispatched step(s) but preflight_refusals holds {refused} {phase} job(s); each redispatch supersedes one refused job"
                )));
            }
        }
        if self.preflight_refusals.len() > MAX_REDISPATCHES {
            return Err(contract(format!(
                "{RECORD_FILE} preflight_refusals holds {} jobs; a cycle redispatches at most {MAX_REDISPATCHES} times",
                self.preflight_refusals.len()
            )));
        }
        if let Some(job) = self
            .preflight_refusals
            .iter()
            .find(|job| preflight_unmet(job).is_some())
        {
            return Err(contract(format!(
                "{RECORD_FILE} preflight_refusals holds job {}, which no subscription preflight refused before a model process started",
                job.job_id
            )));
        }
        let rerouted = self
            .history
            .iter()
            .any(|step| step.event == Event::Rerouted);
        if rerouted != self.rerouted_to.is_some() {
            return Err(contract(format!(
                "{RECORD_FILE} must hold rerouted_to exactly when its history holds the rerouted step"
            )));
        }
        if self.reroute_intent.is_some()
            && !matches!(
                self.state,
                State::UnderstandingFailed | State::ExecutionFailed
            )
            && self.rerouted_to.is_none()
        {
            return Err(contract(format!(
                "{RECORD_FILE} holds reroute_intent outside a failed or rerouted cycle"
            )));
        }
        use State as S;
        let prepared = self.prepared.is_some() && self.lint.as_ref().is_some_and(|lint| lint.clean);
        let understood = prepared && self.understanding.is_some();
        let failed =
            |job: &Option<JobRef>| job.as_ref().is_some_and(|job| job.error_code.is_some());
        let complete = match self.state {
            S::Prepared => prepared,
            S::UnderstandingRunning => understood,
            S::UnderstandingReady => understood && self.receipt.is_some(),
            S::UnderstandingFailed => understood && failed(&self.understanding),
            // A rerouted cycle may never have had a receipt to reject.
            S::Abandoned if self.rerouted_to.is_some() => {
                understood
                    && (!self
                        .history
                        .iter()
                        .any(|step| step.event == Event::ExecutionDispatched)
                        || self.execution.is_some())
            }
            S::Abandoned => understood && self.receipt.is_some() && self.abandoned.is_some(),
            S::Sealed => understood && self.receipt.is_some() && self.sealed.is_some(),
            S::ExecutionRunning | S::ExecutionReady => {
                understood && self.sealed.is_some() && self.execution.is_some()
            }
            S::ExecutionFailed => understood && self.sealed.is_some() && failed(&self.execution),
            S::Captured => self.capture.is_some(),
            S::Blocked => self.blocked.is_some(),
        };
        if !complete {
            return Err(contract(format!(
                "{RECORD_FILE} is {} but lacks the evidence that state needs",
                self.state
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- requests --

/// The inputs of `scalens cycle start`.
#[derive(Clone, Debug)]
pub struct StartRequest {
    pub packet: PathBuf,
    pub selection_request: PathBuf,
    pub manifest: PathBuf,
    pub skills_root: PathBuf,
    pub skills: Vec<String>,
    pub signals: Option<PathBuf>,
    /// The `route select` work class. It must select an Opus Worker at the
    /// prepared route's family and effort.
    pub work_class: String,
    pub source_cwd: PathBuf,
    /// A new directory for the cycle; `<bridge_state>/cycles/<id>` when absent.
    pub cycle_dir: Option<PathBuf>,
    pub bridge_state: PathBuf,
    pub learning_state: PathBuf,
    /// The harness release and digest observed for the prepared route; the
    /// preparation seals it and the dispatch must observe the same.
    pub observed_harness: harness::Seal,
}

/// Root's judgment for `scalens cycle finish`, as `learning capture` takes it.
#[derive(Clone, Debug, Default)]
pub struct FinishRequest {
    pub verdict: String,
    pub cause: String,
    pub task_family: String,
    pub lessons: Vec<String>,
    pub hidden_oracle: Option<String>,
    pub root_minutes: Option<u64>,
    pub commit: Option<String>,
}

/// The inputs of `scalens cycle reroute`.
#[derive(Clone, Debug)]
pub struct RerouteRequest {
    /// The directory of the cycle a subscription preflight refused.
    pub cycle: PathBuf,
    /// The new cycle, as `start` takes it: the same packet file, a selection
    /// request for another route.
    pub start: StartRequest,
}

/// A cycle after one command.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub dir: PathBuf,
    pub record: CycleRecord,
}

/// A cycle after [`wait`].
#[derive(Clone, Debug)]
pub struct Waited {
    /// The latest [`status`] of the cycle.
    pub outcome: Outcome,
    /// The timeout expired while the cycle was still running a job.
    pub timed_out: bool,
    /// The sum of the pauses `wait` requested, not wall time.
    pub waited: Duration,
}

// ---------------------------------------------------------------- commands --

/// The route a selection request prepares: its `runtime_host_route_id`.
pub fn prepared_route_id(selection_request: &Value) -> Result<String> {
    selection_request
        .get("runtime_host_route_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            contract("the selection request must name runtime_host_route_id, the prepared route")
        })
}

/// Select the route, prepare the delegation, lint its compiled Brief, record
/// the new cycle and dispatch the understanding turn.
///
/// Input errors return before the cycle directory exists. A route mismatch, a
/// PreparationBlocked or lint findings record a `blocked` cycle and dispatch
/// nothing. A dispatch the bridge refuses leaves a `prepared` cycle and
/// returns [`CycleError::Dispatch`].
pub fn start(request: &StartRequest, rules: &lint::Rules) -> Result<Outcome> {
    start_inner(request, rules, false)
}

fn start_inner(
    request: &StartRequest,
    rules: &lint::Rules,
    reroute_replay: bool,
) -> Result<Outcome> {
    let packet = learning::read_json(&request.packet, "packet")?;
    brief::validate_packet(&packet)?;
    let selection_request = learning::read_json(&request.selection_request, "selection request")?;
    let manifest = learning::read_json(&request.manifest, "route manifest")?;
    let signals = match &request.signals {
        Some(path) => learning::read_json(path, "understanding signals")?,
        None => json!({}),
    };
    let work_class = routing::WorkClass::parse(&request.work_class)
        .map_err(|error| contract(format!("--work-class: {error}")))?;
    let source_cwd = fs::canonicalize(&request.source_cwd)
        .map_err(io_error("resolve the source checkout", &request.source_cwd))?;
    if !source_cwd.is_dir() {
        return Err(contract(format!(
            "the source checkout {} is not a directory",
            source_cwd.display()
        )));
    }
    let route_id = prepared_route_id(&selection_request)?;
    let identity = brief::route_identity(&manifest, &route_id, &request.observed_harness)?;
    let selection = routing::select(&routing::SelectionRequest {
        work_class,
        cheap_route: None,
        stated_untested_threat: false,
    });
    let route = RouteRecord {
        route_id: route_id.clone(),
        provider: identity.provider.clone(),
        model: identity.model.clone(),
        reasoning: identity.reasoning.clone(),
        harness: identity.harness.clone(),
        harness_release: identity.harness_release.clone(),
        agent_mode: identity.agent_mode.clone(),
        selection: serde_json::to_value(&selection)
            .map_err(|error| contract(format!("cannot record the route selection: {error}")))?,
    };

    let mut blocked = route_mismatch(&selection, &identity)
        .map(|reason| (BlockKind::RouteSelectionMismatch, reason));
    let mut files: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut prepared_ref = None;
    let mut lint_ref = None;
    if blocked.is_none() {
        let outcome = LearningCycle::new(&request.learning_state).prepare(
            &packet,
            &selection_request,
            &manifest,
            &route_id,
            &request.skills,
            &signals,
            &request.skills_root,
            None,
            None,
            &request.observed_harness,
        )?;
        match outcome {
            PrepareOutcome::Blocked(value) => {
                let reason = value["reason"].as_str().unwrap_or("unknown").to_owned();
                files.push((PREPARATION_BLOCKED_FILE, pretty(&value)?));
                blocked = Some((BlockKind::PreparationBlocked, reason));
            }
            PrepareOutcome::Ready(prepared) => {
                let value = prepared.into_value();
                let markdown = value["compiled_brief"]["markdown"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                let report = rules.lint(markdown.as_bytes(), &[LINT_KIND.to_owned()])?;
                let mut fired = report
                    .findings
                    .iter()
                    .map(|finding| finding.rule_id.clone())
                    .collect::<Vec<_>>();
                fired.sort();
                fired.dedup();
                let bytes = pretty(&value)?;
                prepared_ref = Some(PreparedRef {
                    file: PREPARED_FILE.to_owned(),
                    sha256: sha256_hex(&bytes),
                    prepared_delegation_digest: text_field(&value, "prepared_delegation_digest"),
                    compiled_brief_digest: text_field(&value, "compiled_brief_digest"),
                });
                lint_ref = Some(LintRef {
                    file: LINT_FILE.to_owned(),
                    clean: report.clean(),
                    findings: report.findings.len(),
                    fired_rules: fired.clone(),
                    rules_version: report.rules_version,
                    rules_digest: report.rules_digest.clone(),
                });
                files.push((PREPARED_FILE, bytes));
                files.push((BRIEF_FILE, markdown.into_bytes()));
                files.push((LINT_FILE, pretty(&report.to_json())?));
                if !report.clean() {
                    blocked = Some((
                        BlockKind::BriefLintFindings,
                        format!(
                            "{} finding(s) from {}; see {LINT_FILE}",
                            report.findings.len(),
                            fired.join(", ")
                        ),
                    ));
                }
            }
        }
    }

    let cycle_id = Uuid::new_v4().to_string();
    let dir = match &request.cycle_dir {
        Some(dir) => dir.clone(),
        None => {
            let parent = request.bridge_state.join("cycles");
            fs::create_dir_all(&parent).map_err(io_error("create", &parent))?;
            fs::set_permissions(&parent, fs::Permissions::from_mode(0o700))
                .map_err(io_error("restrict", &parent))?;
            parent.join(&cycle_id)
        }
    };
    if reroute_replay && dir.exists() {
        let metadata = fs::symlink_metadata(&dir).map_err(io_error("inspect", &dir))?;
        if !metadata.file_type().is_dir() || dir.join(RECORD_FILE).exists() {
            return Err(contract(format!(
                "{} already holds a cycle or is not a directory",
                dir.display()
            )));
        }
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(io_error("restrict", &dir))?;
    } else {
        create_private_dir(&dir)?;
    }
    let _lock = lock(&dir)?;
    for (name, bytes) in &files {
        write_private(&dir.join(name), bytes)?;
    }
    let event = if blocked.is_some() {
        Event::Blocked
    } else {
        Event::Prepared
    };
    let state = State::after(None, event).expect("a new cycle is prepared or blocked");
    let created_at = now();
    let mut record = CycleRecord {
        schema: SCHEMA.to_owned(),
        cycle_id,
        state,
        created_at: created_at.clone(),
        updated_at: created_at.clone(),
        bridge_state: absolute(&request.bridge_state)?,
        learning_state: absolute(&request.learning_state)?,
        source_cwd: source_cwd.display().to_string(),
        packet: PacketRef {
            packet_id: text_field(&packet, "packet_id"),
            task_family: text_field(&packet, "task_family"),
            digest: brief::digest(&packet)?,
        },
        work_class: work_class.as_str().to_owned(),
        route,
        prepared: prepared_ref,
        lint: lint_ref,
        blocked: blocked.map(|(kind, reason)| BlockRef { kind, reason }),
        understanding: None,
        receipt: None,
        sealed: None,
        execution: None,
        execution_attempts: Vec::new(),
        preflight_refusals: Vec::new(),
        rerouted_from: None,
        rerouted_to: None,
        reroute_intent: None,
        abandoned: None,
        capture: None,
        last_error: None,
        admission_refusals: Vec::new(),
        history: vec![Transition {
            from: None,
            to: state,
            event,
            at: created_at,
        }],
    };
    save(&dir, &mut record)?;
    if record.state == State::Prepared {
        dispatch(&dir, &mut record, Phase::Understanding)?;
    }
    Ok(Outcome { dir, record })
}

/// Refresh a running job from its job record, with no provider call, and
/// advance the cycle when the job is terminal. Every other state is read only.
pub fn status(dir: &Path) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    let before = record.clone();
    match record.state {
        State::UnderstandingRunning => refresh(dir, &mut record, Phase::Understanding)?,
        State::ExecutionRunning => refresh(dir, &mut record, Phase::Execution)?,
        _ => {}
    }
    if record != before {
        save(dir, &mut record)?;
    }
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// Repeat [`status`] until the cycle leaves `understanding_running` and
/// `execution_running`, calling `pause` between two reads, or until the pauses
/// add up to `timeout`. The last step is clipped to the timeout, and a zero
/// timeout reads once. A nonzero timeout requires an interval of at least one
/// second.
///
/// The cycle lock is held only inside each `status`, never during `pause`. A
/// timeout cancels nothing and changes no cycle or job: the job keeps running
/// and the latest status is returned. An error from `status` returns at once.
pub fn wait(
    dir: &Path,
    timeout: Duration,
    interval: Duration,
    pause: &mut dyn FnMut(Duration),
) -> Result<Waited> {
    if !timeout.is_zero() && interval < Duration::from_secs(1) {
        return Err(CycleError::WaitIntervalInvalid);
    }
    let mut waited = Duration::ZERO;
    loop {
        let outcome = status(dir)?;
        if !matches!(
            outcome.record.state,
            State::UnderstandingRunning | State::ExecutionRunning
        ) {
            return Ok(Waited {
                outcome,
                timed_out: false,
                waited,
            });
        }
        if waited >= timeout {
            return Ok(Waited {
                outcome,
                timed_out: true,
                waited,
            });
        }
        let step = interval.min(timeout - waited);
        pause(step);
        waited += step;
    }
}

/// Root's explicit acceptance of the understanding: seal the stored receipt
/// into the stored preparation and dispatch the execution turn in the same
/// session. There is no other way into `sealed`.
pub fn accept(dir: &Path, prior_conflicts: u64) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require("accept", &[State::UnderstandingReady])?;
    let prepared_value = read_bound(
        dir,
        PREPARED_FILE,
        &record.prepared.as_ref().expect("checked record").sha256,
    )?;
    let receipt = read_bound(
        dir,
        RECEIPT_FILE,
        &record.receipt.as_ref().expect("checked record").sha256,
    )?;
    let sealed = prepared::accept_understanding(prepared_value, &receipt, prior_conflicts)
        .map_err(|error| CycleError::Bridge {
            cycle_id: record.cycle_id.clone(),
            state: record.state,
            action: "accept",
            error: Box::new(error),
        })?;
    let bytes = pretty(&sealed)?;
    write_private(&dir.join(SEALED_FILE), &bytes)?;
    record.sealed = Some(SealedRef {
        file: SEALED_FILE.to_owned(),
        sha256: sha256_hex(&bytes),
        prepared_delegation_digest: text_field(&sealed, "prepared_delegation_digest"),
        accepted_understanding_receipt_digest: text_field(
            &sealed,
            "accepted_understanding_receipt_digest",
        ),
        prior_conflicts,
    });
    record.apply(Event::Accepted, "accept")?;
    save(dir, &mut record)?;
    dispatch(dir, &mut record, Phase::Execution)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// Root rejects the understanding. The cycle is abandoned and waits for
/// `finish` to record the judgment.
pub fn reject(dir: &Path, reason: &str) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require("reject", &[State::UnderstandingReady])?;
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_CHARS {
        return Err(contract(format!(
            "--reason must hold 1..={MAX_REASON_CHARS} characters"
        )));
    }
    record.abandoned = Some(AbandonRef {
        reason: reason.to_owned(),
        at: now(),
    });
    record.apply(Event::Rejected, "reject")?;
    save(dir, &mut record)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// Repeat the one pending dispatch of a `prepared` or `sealed` cycle under the
/// same request key and arguments. The bridge returns the job it already has
/// for that key, so a dispatch interrupted by a crash never runs twice.
///
/// While the last refusal's `retry_after` lies ahead, `resume` refuses and
/// writes nothing; it never waits or retries on its own.
pub fn resume(dir: &Path) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require("resume", &[State::Prepared, State::Sealed])?;
    let retry_after = record
        .last_error
        .as_ref()
        .and_then(|error| error.retry_after.as_deref());
    record.require_retry_time("resume", retry_after)?;
    let phase = if record.state == State::Prepared {
        Phase::Understanding
    } else {
        Phase::Execution
    };
    dispatch(dir, &mut record, phase)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// Root's one explicit continuation of an interrupted execution turn: the
/// same sealed delegation, in the same session and retained worktree, with a
/// fixed context naming the interrupted job. Nothing else ever continues a
/// cycle, and a cycle continues at most once.
///
/// Every refusal returns before the dispatch and writes nothing. When the
/// bridge accepts, the failed execution moves to `execution_attempts` and the
/// new job becomes the execution. A dispatch the bridge refuses leaves the
/// cycle `execution_failed` with its execution and attempts unchanged and
/// returns [`CycleError::Dispatch`]. The request key and the arguments are
/// deterministic, so repeating a continuation interrupted by a crash returns
/// the job the bridge already has.
pub fn continue_execution(dir: &Path) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require("continue", &[State::ExecutionFailed])?;
    if let Some(unmet) = continuation_unmet(&record) {
        return Err(CycleError::Refused {
            cycle_id: record.cycle_id.clone(),
            state: record.state,
            action: "continue",
            allowed: unmet,
        });
    }
    let failed = record.execution.clone().expect("checked record");
    record.require_retry_time("continue", failed.retry_after.as_deref())?;
    let phase = Phase::Execution;
    let digest = &record.sealed.as_ref().expect("checked record").sha256;
    let sealed = read_bound(dir, SEALED_FILE, digest)?;
    let session = record
        .understanding
        .as_ref()
        .and_then(|job| job.session_id.clone())
        .expect("a continuable cycle has the understanding session");
    let mut arguments = delegation(&record, phase, sealed, Some(&session));
    arguments["context"] = json!(continuation_context(&failed));
    let key = request_key(&record.cycle_id, phase) + "-continuation-1";
    let job_ref = start_job(dir, &mut record, phase, key, arguments, "continue")?;
    record.execution_attempts.push(failed);
    record.execution = Some(job_ref);
    record.last_error = None;
    record.apply(Event::ExecutionContinued, "continue")?;
    save(dir, &mut record)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// The execution error codes a turn stopped by: the session and the retained
/// worktree still hold its partial work.
const CONTINUABLE_CODES: [&str; 4] = [
    "job_interrupted",
    "claude_timeout",
    "claude_output_too_large",
    "claude_output_incomplete",
];

/// What an `execution_failed` cycle lacks for `continue`, or `None` when it
/// may continue. The provider's retry time is checked when the command runs.
fn continuation_unmet(record: &CycleRecord) -> Option<String> {
    let code = record
        .execution
        .as_ref()
        .and_then(|job| job.error_code.as_deref())
        .unwrap_or("no error code");
    if !CONTINUABLE_CODES.contains(&code) {
        return Some(format!(
            "an execution stopped by {}, not {code}",
            CONTINUABLE_CODES.join(", ")
        ));
    }
    if let Some(attempt) = record.execution_attempts.first() {
        return Some(format!(
            "a first continuation, but the cycle already continued job {} once",
            attempt.job_id
        ));
    }
    if record
        .understanding
        .as_ref()
        .and_then(|job| job.session_id.as_ref())
        .is_none()
    {
        return Some("the understanding job's session_id".to_owned());
    }
    if worktree(record).is_none() {
        return Some("a retained worktree, which no job reported".to_owned());
    }
    None
}

/// The fixed instruction a continuation turn carries next to the sealed
/// delegation. Only recorded facts: a replayed continuation sends the same.
fn continuation_context(failed: &JobRef) -> String {
    format!(
        "CONTINUATION of execution job {} of the same accepted brief, which stopped with {}. \
         The retained worktree keeps the partial work of that turn: inspect it first, then \
         continue the same accepted brief from where it stopped. Do not restart the task and \
         do not revert work that is already correct.",
        failed.job_id,
        failed.error_code.as_deref().unwrap_or("no error code")
    )
}

/// The failure codes of a subscription preflight: the quota reserve, the
/// shared provider pause, and a usage read that is unavailable or rate
/// limited. The bridge checks each before it starts a model process.
pub const PREFLIGHT_CODES: [&str; 4] = [
    "subscription_quota_reserve",
    "provider_cooldown_active",
    "subscription_usage_unavailable",
    "subscription_usage_rate_limited",
];

/// How many preflight-refused turns one cycle redispatches.
const MAX_REDISPATCHES: usize = 3;

/// Root's explicit repeat of a turn a subscription preflight refused before
/// any model process started: the same arguments as the refused dispatch,
/// that is the prepared delegation, or the sealed one in the understanding
/// session, under a new request key. Nothing else ever redispatches a cycle,
/// and a cycle redispatches at most [`MAX_REDISPATCHES`] times.
///
/// Every refusal returns before the dispatch and writes nothing. When the
/// bridge accepts, the refused job moves to `preflight_refusals` and the new
/// job takes its place; `execution_attempts`, and with it the one
/// continuation, stays untouched. A dispatch the bridge refuses leaves the
/// cycle failed with its jobs unchanged and returns [`CycleError::Dispatch`].
/// The request key and the arguments are deterministic, so repeating a
/// redispatch interrupted by a crash returns the job the bridge already has.
pub fn redispatch(dir: &Path) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require(
        "redispatch",
        &[State::UnderstandingFailed, State::ExecutionFailed],
    )?;
    if let Some(unmet) = redispatch_unmet(&record) {
        return Err(record.refuse("redispatch", unmet));
    }
    let refused = failed_job(&record).expect("checked record").clone();
    record.require_retry_time("redispatch", refused.retry_after.as_deref())?;
    let (phase, event) = if record.state == State::UnderstandingFailed {
        (Phase::Understanding, Event::UnderstandingRedispatched)
    } else {
        (Phase::Execution, Event::ExecutionRedispatched)
    };
    let mut arguments = turn_arguments(dir, &record, phase)?;
    if phase == Phase::Execution
        && let Some(interrupted) = record.execution_attempts.last()
    {
        arguments["context"] = json!(continuation_context(interrupted));
    }
    let number = record.refusals(phase) + 1;
    let key = request_key(&record.cycle_id, phase) + &format!("-redispatch-{number}");
    let job_ref = start_job(dir, &mut record, phase, key, arguments, "redispatch")?;
    record.preflight_refusals.push(refused);
    match phase {
        Phase::Understanding => record.understanding = Some(job_ref),
        Phase::Execution => record.execution = Some(job_ref),
    }
    record.last_error = None;
    record.apply(event, "redispatch")?;
    save(dir, &mut record)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// Move the frozen packet of a cycle a subscription preflight refused to
/// another route: a new cycle through the unchanged [`start`], with its own
/// preparation and understanding turn, linked both ways to the old cycle,
/// which is abandoned and waits for `finish`. Nothing but the link is carried
/// over from the old cycle.
///
/// Every refusal returns before [`start`] and writes nothing. A new cycle that
/// `start` blocks is returned unlinked, and the old cycle stays as it was. A
/// new cycle whose understanding dispatch the bridge refused stays `prepared`
/// and is linked, and its [`CycleError::Dispatch`] is returned.
pub fn reroute(request: &RerouteRequest, rules: &lint::Rules) -> Result<Outcome> {
    let _lock = lock_cycle(&request.cycle)?;
    let mut old = load(&request.cycle)?;
    old.require(
        "reroute",
        &[State::UnderstandingFailed, State::ExecutionFailed],
    )?;
    let refused = failed_job(&old).expect("checked record").clone();
    if let Some(unmet) = preflight_unmet(&refused) {
        return Err(old.refuse("reroute", unmet));
    }
    let packet = learning::read_json(&request.start.packet, "packet")?;
    let digest = brief::digest(&packet)?;
    if digest != old.packet.digest {
        let unmet = format!(
            "the packet of the refused cycle, digest {}, but {} has digest {digest}",
            old.packet.digest,
            request.start.packet.display()
        );
        return Err(old.refuse("reroute", unmet));
    }
    let selection = learning::read_json(&request.start.selection_request, "selection request")?;
    let route_id = prepared_route_id(&selection)?;
    if route_id == old.route.route_id {
        let unmet = format!("a selection request for another route than {route_id}");
        return Err(old.refuse("reroute", unmet));
    }
    let proposed_dir = request.start.cycle_dir.clone().unwrap_or_else(|| {
        request
            .cycle
            .parent()
            .expect("a cycle directory has a parent")
            .join(format!("{}-reroute", old.cycle_id))
    });
    let proposed_dir = PathBuf::from(absolute(&proposed_dir)?);
    if let Some(intent) = &old.reroute_intent {
        if intent.cycle_dir != proposed_dir.to_string_lossy() || intent.route_id != route_id {
            return Err(old.refuse(
                "reroute",
                format!(
                    "the recorded reroute intent for directory {} and route {}, but the request names directory {} and route {route_id}",
                    intent.cycle_dir,
                    intent.route_id,
                    proposed_dir.display()
                ),
            ));
        }
    } else {
        if proposed_dir.exists() {
            return Err(old.refuse(
                "reroute",
                format!(
                    "an unused new cycle directory, but {} already exists",
                    proposed_dir.display()
                ),
            ));
        }
        old.reroute_intent = Some(RerouteIntent {
            cycle_dir: proposed_dir.display().to_string(),
            route_id: route_id.clone(),
        });
        save(&request.cycle, &mut old)?;
    }
    let mut start_request = request.start.clone();
    start_request.cycle_dir = Some(proposed_dir.clone());
    let started = if proposed_dir.join(RECORD_FILE).exists() {
        let existing = load(&proposed_dir)?;
        if existing.state == State::Prepared && existing.last_error.is_none() {
            resume(&proposed_dir)
        } else {
            Ok(Outcome {
                dir: proposed_dir.clone(),
                record: existing,
            })
        }
    } else {
        start_inner(&start_request, rules, true)
    };
    let dir = match &started {
        Ok(new) => new.dir.clone(),
        Err(CycleError::Dispatch { .. }) => proposed_dir,
        Err(_) => return started,
    };
    let _new_lock = lock_cycle(&dir)?;
    let mut new = load(&dir)?;
    if new.packet.digest != digest {
        return Err(old.refuse(
            "reroute",
            format!(
                "the checked packet digest {digest}, but the new cycle froze {}",
                new.packet.digest
            ),
        ));
    }
    if new.route.route_id == old.route.route_id || new.route.route_id != route_id {
        return Err(old.refuse(
            "reroute",
            format!(
                "a new route {route_id} different from the old route {}, but the new cycle froze {}",
                old.route.route_id, new.route.route_id
            ),
        ));
    }
    if new.state == State::Blocked {
        return started;
    }
    let from = ReroutedFrom {
        cycle_id: old.cycle_id.clone(),
        job_id: refused.job_id,
        error_code: refused.error_code.expect("checked preflight code"),
    };
    if new
        .rerouted_from
        .as_ref()
        .is_some_and(|existing| existing != &from)
    {
        return Err(old.refuse(
            "reroute",
            format!("the new cycle's link to cycle {}", old.cycle_id),
        ));
    }
    if new.rerouted_from.is_none() {
        new.rerouted_from = Some(from);
        save(&dir, &mut new)?;
    }
    old.rerouted_to = Some(ReroutedTo {
        cycle_id: new.cycle_id.clone(),
    });
    old.apply(Event::Rerouted, "reroute")?;
    save(&request.cycle, &mut old)?;
    started?;
    Ok(Outcome { dir, record: new })
}

/// The job an `understanding_failed` or `execution_failed` cycle failed with.
fn failed_job(record: &CycleRecord) -> Option<&JobRef> {
    match record.state {
        State::UnderstandingFailed => record.understanding.as_ref(),
        State::ExecutionFailed => record.execution.as_ref(),
        _ => None,
    }
}

/// What a failed job lacks to count as refused by a subscription preflight,
/// or `None` when it was: a preflight code, and a job record whose invocation
/// evidence shows that no model process was started.
fn preflight_unmet(job: &JobRef) -> Option<String> {
    let code = job.error_code.as_deref().unwrap_or("no error code");
    if !PREFLIGHT_CODES.contains(&code) {
        return Some(format!(
            "a job refused by a subscription preflight ({}), not {code}",
            PREFLIGHT_CODES.join(", ")
        ));
    }
    let evidence = match job.model_invoked {
        Some(false) => return None,
        Some(true) => "records an invocation intent",
        None => "records no invocation evidence",
    };
    Some(format!(
        "a job that started no model process (invocation evidence absent_intent), but job {} {evidence}",
        job.job_id
    ))
}

/// What a cycle lacks for `redispatch`, or `None` when it may redispatch. The
/// provider's retry time is checked when the command runs.
fn redispatch_unmet(record: &CycleRecord) -> Option<String> {
    let Some(job) = failed_job(record) else {
        return Some("a failed understanding or execution".to_owned());
    };
    if let Some(unmet) = preflight_unmet(job) {
        return Some(unmet);
    }
    let redispatched = record.preflight_refusals.len();
    if redispatched >= MAX_REDISPATCHES {
        return Some(format!(
            "at most {MAX_REDISPATCHES} redispatches per cycle, but it already redispatched {redispatched} times"
        ));
    }
    None
}

/// Record Root's judgment through `learning capture` for the execution job,
/// or for the understanding job when there was no execution, and close the
/// cycle. A single existing row is adopted only when its meaningful judgment
/// matches, so a crash between capture and this record never changes a
/// judgment or produces a second row.
pub fn finish(dir: &Path, request: &FinishRequest) -> Result<Outcome> {
    let _lock = lock_cycle(dir)?;
    let mut record = load(dir)?;
    record.require(
        "finish",
        &[
            State::ExecutionReady,
            State::ExecutionFailed,
            State::UnderstandingFailed,
            State::Abandoned,
        ],
    )?;
    let job = record
        .execution
        .as_ref()
        .or(record.understanding.as_ref())
        .expect("checked record")
        .clone();
    let learning = LearningCycle::new(&record.learning_state);
    let judgment = Judgment {
        verdict: request.verdict.clone(),
        cause: request.cause.clone(),
        task_family: request.task_family.clone(),
        project: CAPTURE_PROJECT.to_owned(),
        lessons: request.lessons.clone(),
        hidden_oracle: request.hidden_oracle.clone(),
        root_minutes: request.root_minutes,
        commit: request.commit.clone(),
        prior: None,
        work_class: Some(record.work_class.clone()),
        recorded_at: None,
    };
    let existing = learning.bridge_job_rows(&job.job_id)?;
    let (experience_id, adopted_existing, file) = match existing.as_slice() {
        [] => {
            let receipt = learning.capture_experience(
                &CaptureSource::BridgeJob {
                    state_dir: PathBuf::from(&record.bridge_state),
                    job_id: job.job_id.clone(),
                },
                &judgment,
            )?;
            write_private(&dir.join(CAPTURE_FILE), &pretty(&receipt)?)?;
            (
                text_field(&receipt, "experience_id"),
                false,
                Some(CAPTURE_FILE.to_owned()),
            )
        }
        [one] => {
            let conflicts = learning.bridge_job_replay_conflicts(
                Path::new(&record.bridge_state),
                &job.job_id,
                &judgment,
            )?;
            if !conflicts.is_empty() {
                return Err(contract(format!(
                    "finish_judgment_conflict: job {} is already captured as {one}; differing or unknown fields: {}. \
                     Correct it explicitly with `scalens learning capture --job {} --prior {one}`",
                    job.job_id,
                    conflicts.join(", "),
                    job.job_id,
                )));
            }
            (one.clone(), true, None)
        }
        many => {
            return Err(contract(format!(
                "job {} is already captured as {}; the cycle records no further judgment. \
                 Correct a row with `scalens learning capture --job {} --prior ID`",
                job.job_id,
                many.join(", "),
                job.job_id
            )));
        }
    };
    record.capture = Some(CaptureRef {
        phase: job.phase,
        job_id: job.job_id,
        experience_id,
        adopted_existing,
        file,
        at: now(),
    });
    record.apply(Event::Captured, "finish")?;
    save(dir, &mut record)?;
    Ok(Outcome {
        dir: dir.to_path_buf(),
        record,
    })
}

/// The cycle directory a command names: a cycle ID under
/// `<bridge_state>/cycles/`, or the path of the directory itself.
pub fn locate(reference: &str, bridge_state: &Path) -> PathBuf {
    if Uuid::parse_str(reference).is_ok() {
        bridge_state.join("cycles").join(reference)
    } else {
        PathBuf::from(reference)
    }
}

/// Read and check one cycle record.
pub fn load(dir: &Path) -> Result<CycleRecord> {
    let bytes = read_bounded(&dir.join(RECORD_FILE))?;
    let record: CycleRecord = serde_json::from_slice(&bytes).map_err(|error| {
        contract(format!(
            "{} is not a {SCHEMA} record: {error}",
            dir.join(RECORD_FILE).display()
        ))
    })?;
    record.check()?;
    Ok(record)
}

// ----------------------------------------------------------------- reports --

/// How a later command names this cycle: its ID when it lives in the default
/// place, its directory otherwise.
pub fn handle(outcome: &Outcome) -> String {
    let record = &outcome.record;
    let default = Path::new(&record.bridge_state)
        .join("cycles")
        .join(&record.cycle_id);
    if outcome.dir == default {
        record.cycle_id.clone()
    } else {
        outcome.dir.display().to_string()
    }
}

/// The one next Root command for the cycle's state.
pub fn next_action(outcome: &Outcome) -> String {
    let id = handle(outcome);
    let record = &outcome.record;
    let job_status = |job: &Option<JobRef>| {
        job.as_ref()
            .map_or("unknown", |job| job.job_status.as_str())
            .to_owned()
    };
    let action = match record.state {
        State::Prepared => {
            format!("scalens cycle resume {id}   (dispatches the understanding turn)")
        }
        State::UnderstandingRunning => format!(
            "scalens cycle status {id}   (the understanding job is {})",
            job_status(&record.understanding)
        ),
        State::UnderstandingReady => format!(
            "compare {RECEIPT_FILE} with your frozen expectations, then scalens cycle accept {id}   (or scalens cycle reject {id} --reason TEXT)"
        ),
        State::Sealed => {
            format!("scalens cycle resume {id}   (dispatches the execution turn in the same session)")
        }
        State::ExecutionRunning => format!(
            "scalens cycle status {id}   (the execution job is {})",
            job_status(&record.execution)
        ),
        State::ExecutionReady => format!(
            "run your private gate on the worktree, then scalens cycle finish {id} --verdict accepted|revised|failed|abandoned --cause C --task-family F"
        ),
        State::UnderstandingFailed | State::ExecutionFailed => format!(
            "scalens cycle finish {id} --verdict failed --cause worker|brief|source|validator|environment|unknown --task-family F"
        ),
        State::Abandoned => {
            format!("scalens cycle finish {id} --verdict abandoned --cause C --task-family F")
        }
        State::Blocked => {
            "none in this cycle: fix the reported block, then scalens cycle start a new one"
                .to_owned()
        }
        State::Captured => {
            "none: the cycle is closed; integrating, committing and finalizing the worktree stay with Root"
                .to_owned()
        }
    };
    // A continuable failure offers `continue` before `finish`, a failure a
    // subscription preflight refused offers `redispatch` and `reroute`, and a
    // provider retry time still ahead comes before the command it delays.
    let action = if failed_job(record).is_some_and(|job| {
        job.error_code.as_deref() == Some("harness_changed_since_prepare")
            && job.model_invoked == Some(false)
    }) {
        format!(
            "fresh preparation: check `scalens harness status`, then `scalens cycle start` from the same packet with the current harness and repeat understanding/acceptance; preserve this cycle and its seal, then {action}"
        )
    } else if continuable(record) {
        format!(
            "scalens cycle continue {id}   (one continuation in the same session and worktree), or {action}"
        )
    } else if preflight_refused(record) {
        let redispatch = if redispatchable(record) {
            format!("scalens cycle redispatch {id}   (same route, no preparation spent), or ")
        } else {
            String::new()
        };
        format!(
            "{redispatch}scalens cycle reroute {id} --packet FILE --selection-request FILE --work-class CLASS ..., or {action}"
        )
    } else {
        action
    };
    match pending_retry(record) {
        Some(until) => format!("wait until {until}, then {action}"),
        None => action,
    }
}

/// Whether `continue` may dispatch from the cycle as it stands, apart from
/// the time. A recorded retry time that is no RFC3339 time fails closed.
fn continuable(record: &CycleRecord) -> bool {
    let retry_after = record
        .execution
        .as_ref()
        .and_then(|job| job.retry_after.as_deref());
    record.state == State::ExecutionFailed
        && continuation_unmet(record).is_none()
        && record.retry_after(retry_after).is_ok()
}

/// Whether a subscription preflight refused the failed job of the cycle
/// before any model process started.
fn preflight_refused(record: &CycleRecord) -> bool {
    failed_job(record).is_some_and(|job| preflight_unmet(job).is_none())
}

/// Whether `redispatch` may dispatch from the cycle as it stands, apart from
/// the time. A recorded retry time that is no RFC3339 time fails closed.
fn redispatchable(record: &CycleRecord) -> bool {
    let retry_after = failed_job(record).and_then(|job| job.retry_after.as_deref());
    redispatch_unmet(record).is_none() && record.retry_after(retry_after).is_ok()
}

/// The provider retry time still ahead that the next command waits for.
fn pending_retry(record: &CycleRecord) -> Option<&str> {
    let retry_after = match record.state {
        State::Prepared | State::Sealed => record.last_error.as_ref()?.retry_after.as_deref(),
        State::ExecutionFailed if continuable(record) => record
            .retry_after(record.execution.as_ref()?.retry_after.as_deref())
            .ok()?,
        State::UnderstandingFailed | State::ExecutionFailed if redispatchable(record) => record
            .retry_after(failed_job(record)?.retry_after.as_deref())
            .ok()?,
        _ => None,
    };
    retry_after.filter(|text| retry_ahead(text))
}

/// The provider retry time a record states. Anything but an RFC3339 time
/// fails closed: the cycle never guesses when the provider takes work again.
fn retry_time(text: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|_| contract(format!("retry_after {text} is not an RFC3339 time")))
}

/// Whether `text` is an RFC3339 time still ahead.
fn retry_ahead(text: &str) -> bool {
    retry_time(text).is_ok_and(|until| Utc::now() < until)
}

/// A provider `retry_after` as the cycle records it: a string as it stands,
/// absent or null as `None`, and any other value as its JSON text, so that
/// `resume` and `continue` refuse it instead of reading it as absent.
fn retry_after_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// The machine-readable report of `status --json`.
pub fn report(outcome: &Outcome) -> Value {
    json!({
        "schema": SCHEMA,
        "cycle": handle(outcome),
        "cycle_dir": outcome.dir.display().to_string(),
        "state": outcome.record.state,
        "worktree": worktree(&outcome.record),
        "next_action": next_action(outcome),
        "record": outcome.record,
    })
}

/// The text report every cycle command prints.
pub fn render(outcome: &Outcome) -> String {
    let record = &outcome.record;
    let mut lines = vec![
        format!("cycle {}: {}", record.cycle_id, record.state),
        format!("  directory: {}", outcome.dir.display()),
        format!(
            "  packet: {} (task family {}); work class {}",
            record.packet.packet_id, record.packet.task_family, record.work_class
        ),
        format!(
            "  route: {}: {} at {}, {} {}",
            record.route.route_id,
            record.route.model,
            record.route.reasoning,
            record.route.harness,
            record.route.harness_release
        ),
    ];
    if let Some(blocked) = &record.blocked {
        lines.push(format!("  blocked: {:?}: {}", blocked.kind, blocked.reason));
    }
    if let Some(from) = &record.rerouted_from {
        lines.push(format!(
            "  rerouted from: cycle {}, whose job {} a subscription preflight refused with {}",
            from.cycle_id, from.job_id, from.error_code
        ));
    }
    for (index, job) in record.preflight_refusals.iter().enumerate() {
        lines.push(format!(
            "  {} preflight refusal {}: {}",
            job.phase,
            index + 1,
            job_line(job)
        ));
    }
    if let Some(job) = &record.understanding {
        lines.push(format!("  understanding: {}", job_line(job)));
    }
    if let Some(receipt) = &record.receipt {
        lines.push(format!(
            "  receipt: {} ({}){}",
            receipt.status.as_deref().unwrap_or("no status"),
            if receipt.valid { "valid" } else { "invalid" },
            receipt
                .problem
                .as_ref()
                .map(|problem| format!(": {problem}"))
                .unwrap_or_default()
        ));
    }
    if let Some(sealed) = &record.sealed {
        lines.push(format!(
            "  sealed: accepted understanding {}",
            sealed.accepted_understanding_receipt_digest
        ));
    }
    for (index, job) in record.execution_attempts.iter().enumerate() {
        lines.push(format!(
            "  execution attempt {}: {}",
            index + 1,
            job_line(job)
        ));
    }
    if let Some(job) = &record.execution {
        lines.push(format!("  execution: {}", job_line(job)));
    }
    if let Some(path) = worktree(record) {
        lines.push(format!("  worktree: {path}"));
    }
    if let Some(abandoned) = &record.abandoned {
        lines.push(format!("  abandoned: {}", abandoned.reason));
    }
    if let Some(to) = &record.rerouted_to {
        lines.push(format!("  rerouted to: cycle {}", to.cycle_id));
    }
    if let Some(capture) = &record.capture {
        lines.push(format!(
            "  captured: experience {} from the {} job{}",
            capture.experience_id,
            capture.phase,
            if capture.adopted_existing {
                " (adopted the row the job already had; no second judgment was recorded)"
            } else {
                ""
            }
        ));
    }
    if let Some(error) = &record.last_error {
        let retry = error
            .retry_after
            .as_ref()
            .map(|until| format!(" (retry after {until})"))
            .unwrap_or_default();
        lines.push(format!(
            "  last error: {}: {}: {}{retry}",
            error.action, error.code, error.message
        ));
    }
    lines.push(format!("next: {}", next_action(outcome)));
    lines.join("\n") + "\n"
}

fn job_line(job: &JobRef) -> String {
    let mut parts = vec![format!("job {} {}", job.job_id, job.job_status)];
    if let Some(duration) = duration(job) {
        parts.push(duration);
    }
    if let Some(session) = &job.session_id {
        parts.push(format!("session {session}"));
    }
    if let Some(code) = &job.error_code {
        parts.push(format!("error {code}"));
        if job.model_invoked == Some(false) {
            parts.push("absent invocation intent; no model process started".to_owned());
        }
    }
    parts.push(format!(
        "process launch {}",
        job.launch_observation.as_str()
    ));
    if let Some(until) = &job.retry_after {
        parts.push(format!("retry after {until}"));
    }
    if let Some(self_check) = &job.self_check {
        parts.push(format!("self-check {self_check}"));
    }
    if let Some(diff) = &job.diff_sha256 {
        parts.push(format!(
            "diff {diff} ({} changed file(s))",
            job.changed_files
                .map_or_else(|| "unknown".to_owned(), |count| count.to_string())
        ));
    }
    parts.join(", ")
}

/// Wall time from the job record: start to finish, or start to now only for a
/// running job. Terminal jobs without a finish never acquire a guessed end.
fn duration(job: &JobRef) -> Option<String> {
    let parse = |value: &Option<String>| {
        value
            .as_deref()
            .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
            .map(|time| time.with_timezone(&Utc))
    };
    let started = parse(&job.started_at)?;
    let (end, label) = match parse(&job.finished_at) {
        Some(finished) => (finished, "ran"),
        None if job.finished_at.is_some() => return Some("duration unknown".to_owned()),
        None if job.job_status == "running" => (Utc::now(), "running for"),
        None => return Some("duration unknown".to_owned()),
    };
    if end < started {
        return Some("duration unknown".to_owned());
    }
    let seconds = (end - started).num_seconds();
    let text = if seconds >= 3_600 {
        format!("{}h{:02}m", seconds / 3_600, seconds % 3_600 / 60)
    } else if seconds >= 60 {
        format!("{}m{:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{seconds}s")
    };
    Some(format!("{label} {text}"))
}

/// The retained bridge worktree, from the latest job that reported it.
fn worktree(record: &CycleRecord) -> Option<String> {
    record
        .execution
        .as_ref()
        .and_then(|job| job.worktree.clone())
        .or_else(|| {
            record
                .understanding
                .as_ref()
                .and_then(|job| job.worktree.clone())
        })
}

// ---------------------------------------------------------------- dispatch --

/// The durable request key of one turn. Deterministic, so a repeated dispatch
/// of the same turn replays the same job.
fn request_key(cycle_id: &str, phase: Phase) -> String {
    format!("scalens-cycle:{cycle_id}:{phase}")
}

/// The delegation object of one turn: the same fields Root sends by hand.
/// Model and effort are omitted, so the bridge binds the exact prepared ones.
fn delegation(record: &CycleRecord, phase: Phase, prepared: Value, session: Option<&str>) -> Value {
    let mut arguments = Map::new();
    arguments.insert("task".into(), json!(record.packet.packet_id));
    arguments.insert("phase".into(), json!(phase.as_str()));
    arguments.insert("prepared_delegation".into(), prepared);
    arguments.insert("cwd".into(), json!(record.source_cwd));
    arguments.insert("filesystem_access".into(), json!("isolated-worktree"));
    arguments.insert("claude_workflow".into(), json!("none"));
    arguments.insert("fanout".into(), json!("none"));
    if let Some(session) = session {
        arguments.insert("session_id".into(), json!(session));
    }
    Value::Object(arguments)
}

fn dispatch(dir: &Path, record: &mut CycleRecord, phase: Phase) -> Result<()> {
    let arguments = turn_arguments(dir, record, phase)?;
    let key = request_key(&record.cycle_id, phase);
    let job_ref = start_job(dir, record, phase, key, arguments, "resume")?;
    let event = match phase {
        Phase::Understanding => {
            record.understanding = Some(job_ref);
            Event::UnderstandingDispatched
        }
        Phase::Execution => {
            record.execution = Some(job_ref);
            Event::ExecutionDispatched
        }
    };
    record.last_error = None;
    record.apply(event, "dispatch")?;
    save(dir, record)
}

/// The arguments of the turn of `phase`, as its first dispatch sends them: the
/// prepared delegation, or the sealed one in the understanding session.
fn turn_arguments(dir: &Path, record: &CycleRecord, phase: Phase) -> Result<Value> {
    Ok(match phase {
        Phase::Understanding => {
            let digest = &record.prepared.as_ref().expect("checked record").sha256;
            let prepared = read_bound(dir, PREPARED_FILE, digest)?;
            delegation(record, phase, prepared, None)
        }
        Phase::Execution => {
            let digest = &record.sealed.as_ref().expect("checked record").sha256;
            let sealed = read_bound(dir, SEALED_FILE, digest)?;
            let session = record
                .understanding
                .as_ref()
                .and_then(|job| job.session_id.clone())
                .ok_or_else(|| {
                    contract(
                        "the understanding job reported no session, so the execution cannot run in the same session",
                    )
                })?;
            delegation(record, phase, sealed, Some(&session))
        }
    })
}

/// Start the job of `key` and return its reference. A refusal is saved as the
/// cycle's last error, with the cycle otherwise unchanged, and returned as
/// [`CycleError::Dispatch`] naming `command` as the way to repeat it.
fn start_job(
    dir: &Path,
    record: &mut CycleRecord,
    phase: Phase,
    key: String,
    arguments: Value,
    command: &'static str,
) -> Result<JobRef> {
    match jobs::start(Path::new(&record.bridge_state), &key, arguments) {
        Ok(job) => {
            let job_id = job["job_id"]
                .as_str()
                .ok_or_else(|| contract("the bridge returned a job without job_id"))?
                .to_owned();
            let mut job_ref = JobRef {
                phase,
                request_key: key,
                job_id,
                dispatched_at: now(),
                job_status: String::new(),
                session_id: None,
                created_at: None,
                started_at: None,
                finished_at: None,
                error_code: None,
                worktree: None,
                diff_sha256: None,
                changed_files: None,
                self_check: None,
                duration_ms: None,
                retry_after: None,
                model_invoked: None,
                launch_observation: LaunchObservation::Unknown,
            };
            observe(&mut job_ref, &job)?;
            Ok(job_ref)
        }
        Err(error) => Err(save_dispatch_refusal(dir, record, phase, command, error)),
    }
}

fn save_dispatch_refusal(
    dir: &Path,
    record: &mut CycleRecord,
    phase: Phase,
    command: &'static str,
    mut error: BridgeError,
) -> CycleError {
    let refused = refusal(phase, &error);
    if admission_refusal_code(&error.code) {
        record.admission_refusals.push(refused.clone());
    }
    record.last_error = Some(refused);
    if let Err(persistence) = save(dir, record) {
        // Keep the original bridge refusal and expose the failed journal
        // write; durable admission history is not proven.
        error.details.get_or_insert_with(Map::new).insert(
            "cycle_refusal_persistence_error".into(),
            json!(crate::opus::redact::provider_text(&persistence.to_string())),
        );
        error.next_action.push_str(" The cycle refusal could not be saved; inspect cycle_refusal_persistence_error before retrying.");
    }
    CycleError::Dispatch {
        cycle_id: record.cycle_id.clone(),
        state: record.state,
        phase,
        command,
        error: Box::new(error),
    }
}

/// Only these existing jobs::start branches prove refusal before reservation.
/// Other submission errors may follow publication and cannot claim admission.
fn admission_refusal_code(code: &str) -> bool {
    matches!(
        code,
        "phase_source_epoch_mismatch" | "cache_budget_exceeded"
    )
}

/// The last error a dispatch the bridge refused leaves on the cycle.
fn refusal(phase: Phase, error: &BridgeError) -> ErrorRef {
    let retry_after = error
        .details
        .as_ref()
        .and_then(|details| details.get("retry_after"));
    ErrorRef {
        action: format!("dispatch {phase}"),
        code: error.code.clone(),
        message: crate::opus::redact::provider_text(&error.message),
        at: now(),
        retry_after: retry_after_text(retry_after),
    }
}

/// Read the job through the bridge's own validated retrieval and move the
/// cycle when the job is terminal.
fn refresh(dir: &Path, record: &mut CycleRecord, phase: Phase) -> Result<()> {
    let slot = match phase {
        Phase::Understanding => &record.understanding,
        Phase::Execution => &record.execution,
    };
    let mut job_ref = slot.clone().expect("checked record");
    let job = jobs::get(Path::new(&record.bridge_state), &job_ref.job_id).map_err(|error| {
        CycleError::Bridge {
            cycle_id: record.cycle_id.clone(),
            state: record.state,
            action: "status",
            error: Box::new(error),
        }
    })?;
    observe(&mut job_ref, &job)?;
    let event = match (job_ref.job_status.as_str(), phase) {
        ("completed", Phase::Understanding) => {
            let response = job["result"]["result"].as_str().unwrap_or_default();
            match extract_receipt(response) {
                Ok(receipt) => {
                    let bytes = pretty(&receipt)?;
                    write_private(&dir.join(RECEIPT_FILE), &bytes)?;
                    record.receipt = Some(receipt_ref(dir, record, &receipt, &bytes));
                    Some(Event::UnderstandingDelivered)
                }
                Err(problem) => {
                    job_ref.error_code = Some("understanding_receipt_unreadable".to_owned());
                    record.last_error = Some(ErrorRef {
                        action: "extract the understanding receipt".to_owned(),
                        code: "understanding_receipt_unreadable".to_owned(),
                        message: problem,
                        at: now(),
                        retry_after: None,
                    });
                    Some(Event::UnderstandingFailed)
                }
            }
        }
        ("completed", Phase::Execution) => Some(Event::ExecutionDelivered),
        ("failed" | "interrupted", Phase::Understanding) => Some(Event::UnderstandingFailed),
        ("failed" | "interrupted", Phase::Execution) => Some(Event::ExecutionFailed),
        _ => None,
    };
    match phase {
        Phase::Understanding => record.understanding = Some(job_ref),
        Phase::Execution => record.execution = Some(job_ref),
    }
    if let Some(event) = event {
        record.apply(event, "status")?;
    }
    Ok(())
}

/// Copy what one job record states into its reference. Nothing is inferred:
/// an absent fact stays absent.
fn observe(job_ref: &mut JobRef, job: &Value) -> Result<()> {
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let status = job["status"].as_str().unwrap_or("unknown").to_owned();
    let result = &job["result"];
    let details = &job["error"]["details"];
    job_ref.created_at = text(&job["created_at"]);
    job_ref.started_at = text(&job["started_at"]);
    job_ref.finished_at = text(&job["finished_at"]);
    if let Some(session) = text(&result["session_id"]).or_else(|| text(&details["session_id"])) {
        job_ref.session_id = Some(session);
    }
    if let Some(path) =
        text(&result["worktree"]["path"]).or_else(|| text(&details["retained_worktree"]))
    {
        job_ref.worktree = Some(path);
    }
    job_ref.diff_sha256 = text(&result["worktree"]["diff_sha256"]);
    job_ref.changed_files = result["worktree"]["changed_files"]
        .as_array()
        .map(|files| files.len() as u64);
    job_ref.self_check = match (status.as_str(), &result["self_check"]) {
        (_, Value::Object(report)) => report
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ("completed", _) => Some("none".to_owned()),
        _ => None,
    };
    job_ref.duration_ms = result["telemetry"]["duration_ms"].as_u64().or_else(|| {
        result["telemetry"]["duration_ms"]
            .as_f64()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| value.round() as u64)
    });
    job_ref.error_code = match status.as_str() {
        "failed" | "interrupted" => Some(match &job["error"] {
            Value::Object(error) => error
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            _ if status == "interrupted" => "job_interrupted".to_owned(),
            _ => "job_failed".to_owned(),
        }),
        _ => None,
    };
    job_ref.retry_after = retry_after_text(details.get("retry_after"));
    job_ref.model_invoked = job["invocation_evidence"]["capture_state"]
        .as_str()
        .map(|state| state != "absent_intent");
    job_ref.launch_observation = job["invocation_evidence"]
        .get("launch_observation")
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|_| contract("invocation_evidence_invalid: malformed bridge launch observation"))?
        .unwrap_or_default();
    job_ref.job_status = status;
    Ok(())
}

fn receipt_ref(dir: &Path, record: &CycleRecord, receipt: &Value, bytes: &[u8]) -> ReceiptRef {
    let digest = &record.prepared.as_ref().expect("checked record").sha256;
    let problem = match read_bound(dir, PREPARED_FILE, digest) {
        Ok(prepared) => brief::validate_understanding_for_compiled(
            receipt,
            &prepared["resolved_packet"],
            &prepared["compiled_brief"],
            0,
        )
        .err()
        .map(|error| error.to_string()),
        Err(error) => Some(error.to_string()),
    };
    ReceiptRef {
        file: RECEIPT_FILE.to_owned(),
        sha256: sha256_hex(bytes),
        status: receipt["status"].as_str().map(str::to_owned),
        valid: problem.is_none(),
        problem,
    }
}

/// The UnderstandingReceipt in a delivered understanding turn: the whole
/// response when it is one JSON object, or else the one fenced block (plain
/// or `json`) that is. Nothing is repaired or guessed; two different objects
/// are ambiguous.
pub fn extract_receipt(response: &str) -> std::result::Result<Value, String> {
    if let Ok(value @ Value::Object(_)) = serde_json::from_str::<Value>(response.trim()) {
        return Ok(value);
    }
    let mut found: Vec<Value> = Vec::new();
    let mut rest = response;
    while let Some(open) = rest.find("```") {
        let after = &rest[open + 3..];
        let Some(line_end) = after.find('\n') else {
            break;
        };
        let info = after[..line_end].trim();
        let body = &after[line_end + 1..];
        let Some(close) = body.find("```") else {
            break;
        };
        if (info.is_empty() || info.eq_ignore_ascii_case("json"))
            && let Ok(value @ Value::Object(_)) =
                serde_json::from_str::<Value>(body[..close].trim())
            && !found.contains(&value)
        {
            found.push(value);
        }
        rest = &body[close + 3..];
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(
            "the understanding response holds no JSON object: neither the whole response nor a fenced block"
                .to_owned(),
        ),
        count => Err(format!(
            "the understanding response holds {count} different JSON objects; the receipt is ambiguous"
        )),
    }
}

/// Why a work class cannot run on the prepared route: only an Opus Worker, on
/// a current model of the selected family, at the selected effort.
fn route_mismatch(selection: &routing::Selection, route: &brief::RouteIdentity) -> Option<String> {
    if selection.executor != routing::Executor::Opus {
        return Some(format!(
            "work class {} selects executor {}; a prepared cycle runs only an Opus Worker",
            selection.work_class.as_str(),
            selection.executor.as_str()
        ));
    }
    if !models::registry().accepts(routing::OPUS_FAMILY, &route.model) {
        return Some(format!(
            "route {} binds model {}, which is not a current {} model",
            route.route_id,
            route.model,
            routing::OPUS_FAMILY
        ));
    }
    let effort = selection.reasoning.as_deref().unwrap_or("none");
    if effort != route.reasoning {
        return Some(format!(
            "route {} runs at {}, but work class {} selects {effort}",
            route.route_id,
            route.reasoning,
            selection.work_class.as_str()
        ));
    }
    None
}

// ------------------------------------------------------------------ storage --

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn text_field(value: &Value, field: &str) -> String {
    value[field].as_str().unwrap_or_default().to_owned()
}

fn pretty(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| contract(format!("cannot encode JSON: {error}")))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn absolute(path: &Path) -> Result<String> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(io_error("resolve the current directory for", path))?
            .join(path)
    };
    Ok(path.display().to_string())
}

fn create_private_dir(dir: &Path) -> Result<()> {
    match fs::create_dir(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Err(contract(format!(
                "{} already exists; a cycle starts in a new directory",
                dir.display()
            )));
        }
        Err(error) => return Err(io_error("create", dir)(error)),
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(io_error("restrict", dir))
}

/// The per-cycle lock, held for the whole command.
fn lock(dir: &Path) -> Result<HeldLock> {
    let path = dir.join(LOCK_FILE);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => contract(format!("no cycle at {}", dir.display())),
            _ => io_error("open", &path)(error),
        })?;
    file.try_lock_exclusive().map_err(|_| {
        contract(format!(
            "cycle {} is busy: another scalens cycle command holds its lock; retry when it finishes",
            dir.display()
        ))
    })?;
    Ok(HeldLock::new(file))
}

/// The lock of a recorded cycle. A directory without a record is not locked,
/// so nothing is ever created in it.
fn lock_cycle(dir: &Path) -> Result<HeldLock> {
    match fs::symlink_metadata(dir.join(RECORD_FILE)) {
        Ok(metadata) if metadata.file_type().is_file() => lock(dir),
        Ok(_) => Err(contract(format!(
            "{} must be a regular file",
            dir.join(RECORD_FILE).display()
        ))),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(contract(format!(
            "no cycle at {}: it holds no {RECORD_FILE}. A `start` that stopped before recording one dispatched nothing",
            dir.display()
        ))),
        Err(error) => Err(io_error("inspect", &dir.join(RECORD_FILE))(error)),
    }
}

fn save(dir: &Path, record: &mut CycleRecord) -> Result<()> {
    record.updated_at = now();
    record.check()?;
    write_private(&dir.join(RECORD_FILE), &pretty(record)?)
}

/// Write `bytes` to a new temporary file beside `path` and rename it over
/// `path`. A crash before the rename leaves `path` exactly as it was.
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    write_private_with(path, bytes, |_| Ok(()))
}

fn write_private_with(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| contract(format!("{} has no parent directory", path.display())))?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = parent.join(format!(".{name}.{}.tmp", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(io_error("create", &temp))?;
    file.write_all(bytes).map_err(io_error("write", &temp))?;
    file.sync_all().map_err(io_error("sync", &temp))?;
    drop(file);
    before_rename(&temp)?;
    fs::rename(&temp, path).map_err(io_error("rename into place", path))?;
    File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(io_error("sync", parent))
}

fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(io_error("inspect", path))?;
    if !metadata.file_type().is_file() {
        return Err(contract(format!(
            "{} must be a regular file, not a symlink or directory",
            path.display()
        )));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(contract(format!(
            "{} exceeds {MAX_FILE_BYTES} bytes",
            path.display()
        )));
    }
    fs::read(path).map_err(io_error("read", path))
}

/// Read a file the record binds by digest. A changed file is refused, never
/// adopted: the cycle runs only what `start` or `accept` recorded.
fn read_bound(dir: &Path, name: &str, expected: &str) -> Result<Value> {
    let path = dir.join(name);
    let bytes = read_bounded(&path)?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(contract(format!(
            "{} changed after the cycle recorded it (sha256 {actual}, recorded {expected}); the cycle refuses a changed file. Start a new cycle",
            path.display()
        )));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| contract(format!("{} is not JSON: {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_only_uses_now_for_running_jobs_with_valid_start_and_no_end() {
        let job = |status, started, finished| {
            serde_json::from_value::<JobRef>(json!({
                "phase": "understanding", "request_key": "key", "job_id": "job",
                "dispatched_at": now(), "job_status": status,
                "started_at": started, "finished_at": finished,
            }))
            .unwrap()
        };
        let start = "2000-01-01T00:00:00Z";
        let running = job("running", Some(start), None::<&str>);
        assert!(duration(&running).unwrap().starts_with("running for "));
        assert_eq!(running.launch_observation, LaunchObservation::Unknown);
        for status in ["interrupted", "completed", "failed", "queued"] {
            let terminal = job(status, Some(start), None::<&str>);
            assert_eq!(duration(&terminal).as_deref(), Some("duration unknown"));
            assert!(!job_line(&terminal).contains("running for"));
            assert!(terminal.finished_at.is_none());
        }
        let completed = job("completed", Some(start), Some("2000-01-01T00:01:02Z"));
        assert_eq!(duration(&completed).as_deref(), Some("ran 1m02s"));
        assert_eq!(
            duration(&job("running", Some(start), Some("bad timestamp"))).as_deref(),
            Some("duration unknown")
        );
        assert_eq!(
            duration(&job("running", Some("bad timestamp"), None::<&str>)),
            None
        );
        assert_eq!(
            duration(&job("completed", Some(start), Some("1999-12-31T23:59:59Z"))).as_deref(),
            Some("duration unknown")
        );
        assert_eq!(
            duration(&job("running", Some("2099-01-01T00:00:00Z"), None::<&str>)).as_deref(),
            Some("duration unknown")
        );
    }

    const RECEIPT: &str = r#"{"status":"aligned","first_action":"read"}"#;

    fn blocked_record() -> CycleRecord {
        let at = now();
        CycleRecord {
            schema: SCHEMA.to_owned(),
            cycle_id: Uuid::new_v4().to_string(),
            state: State::Blocked,
            created_at: at.clone(),
            updated_at: at.clone(),
            bridge_state: "/bridge".to_owned(),
            learning_state: "/learning".to_owned(),
            source_cwd: "/source".to_owned(),
            packet: PacketRef {
                packet_id: "packet".to_owned(),
                task_family: "family".to_owned(),
                digest: "0".repeat(64),
            },
            work_class: "complex_code".to_owned(),
            route: RouteRecord {
                route_id: "route".to_owned(),
                provider: "anthropic".to_owned(),
                model: "model".to_owned(),
                reasoning: "xhigh".to_owned(),
                harness: "claude-code".to_owned(),
                harness_release: "1".to_owned(),
                agent_mode: "mode".to_owned(),
                selection: json!({}),
            },
            prepared: None,
            lint: None,
            blocked: Some(BlockRef {
                kind: BlockKind::RouteSelectionMismatch,
                reason: "fixture".to_owned(),
            }),
            understanding: None,
            receipt: None,
            sealed: None,
            execution: None,
            execution_attempts: Vec::new(),
            preflight_refusals: Vec::new(),
            rerouted_from: None,
            rerouted_to: None,
            reroute_intent: None,
            abandoned: None,
            capture: None,
            last_error: None,
            admission_refusals: Vec::new(),
            history: vec![Transition {
                from: None,
                to: State::Blocked,
                event: Event::Blocked,
                at,
            }],
        }
    }

    #[test]
    fn refused_dispatch_keeps_its_original_cause_when_the_cycle_cannot_be_saved() {
        let temporary = tempfile::tempdir().unwrap();
        let mut record = blocked_record();
        record.state = State::Prepared;
        record.history[0].event = Event::Prepared;
        record.history[0].to = State::Prepared;
        record.blocked = None;
        record.prepared = Some(PreparedRef {
            file: PREPARED_FILE.into(),
            sha256: "a".repeat(64),
            prepared_delegation_digest: "b".repeat(64),
            compiled_brief_digest: "c".repeat(64),
        });
        record.lint = Some(LintRef {
            file: LINT_FILE.into(),
            clean: true,
            findings: 0,
            fired_rules: Vec::new(),
            rules_version: 1,
            rules_digest: "d".repeat(64),
        });
        let original = BridgeError::new(
            "phase_source_epoch_mismatch",
            "Source changed before admission.",
            "Prepare again.",
        );
        let error = save_dispatch_refusal(
            &temporary.path().join("absent-cycle"),
            &mut record,
            Phase::Understanding,
            "resume",
            original.clone(),
        );
        match error {
            CycleError::Dispatch { error, .. } => {
                assert_eq!(error.code, original.code);
                assert_eq!(error.message, original.message);
                assert!(error.next_action.contains("could not be saved"));
                assert!(
                    error.details.unwrap()["cycle_refusal_persistence_error"]
                        .as_str()
                        .unwrap()
                        .contains("absent-cycle")
                );
            }
            other => panic!("original refusal lost: {other}"),
        }
        assert!(!temporary.path().join("absent-cycle").exists());
    }

    #[test]
    fn harness_change_without_invocation_points_to_fresh_preparation() {
        for invoked in [Some(false), Some(true), None] {
            let mut record = blocked_record();
            record.state = State::UnderstandingFailed;
            record.understanding = Some(
                serde_json::from_value(json!({
                    "phase": "understanding", "request_key": "key", "job_id": "job",
                    "dispatched_at": now(), "job_status": "failed",
                    "error_code": "harness_changed_since_prepare", "model_invoked": invoked
                }))
                .unwrap(),
            );
            let outcome = Outcome {
                dir: PathBuf::from("/cycle"),
                record,
            };
            let before = serde_json::to_value(&outcome.record).unwrap();
            let action = next_action(&outcome);
            assert_eq!(
                action.contains("fresh preparation"),
                invoked == Some(false),
                "{action}"
            );
            if invoked == Some(false) {
                assert!(action.contains("scalens cycle start"));
                assert!(!action.contains("redispatch"));
            }
            assert_eq!(serde_json::to_value(&outcome.record).unwrap(), before);
        }
    }

    /// The table, written out as the design states it. Every other pair of a
    /// state (or no state) and an event is refused.
    #[test]
    fn only_the_frozen_transitions_are_allowed() {
        use Event as E;
        use State as S;
        let allowed = [
            (None, E::Prepared, S::Prepared),
            (None, E::Blocked, S::Blocked),
            (
                Some(S::Prepared),
                E::UnderstandingDispatched,
                S::UnderstandingRunning,
            ),
            (
                Some(S::UnderstandingRunning),
                E::UnderstandingDelivered,
                S::UnderstandingReady,
            ),
            (
                Some(S::UnderstandingRunning),
                E::UnderstandingFailed,
                S::UnderstandingFailed,
            ),
            (Some(S::UnderstandingReady), E::Accepted, S::Sealed),
            (Some(S::UnderstandingReady), E::Rejected, S::Abandoned),
            (Some(S::Sealed), E::ExecutionDispatched, S::ExecutionRunning),
            (
                Some(S::ExecutionRunning),
                E::ExecutionDelivered,
                S::ExecutionReady,
            ),
            (
                Some(S::ExecutionRunning),
                E::ExecutionFailed,
                S::ExecutionFailed,
            ),
            (
                Some(S::ExecutionFailed),
                E::ExecutionContinued,
                S::ExecutionRunning,
            ),
            (
                Some(S::UnderstandingFailed),
                E::UnderstandingRedispatched,
                S::UnderstandingRunning,
            ),
            (
                Some(S::ExecutionFailed),
                E::ExecutionRedispatched,
                S::ExecutionRunning,
            ),
            (Some(S::UnderstandingFailed), E::Rerouted, S::Abandoned),
            (Some(S::ExecutionFailed), E::Rerouted, S::Abandoned),
            (Some(S::ExecutionReady), E::Captured, S::Captured),
            (Some(S::ExecutionFailed), E::Captured, S::Captured),
            (Some(S::UnderstandingFailed), E::Captured, S::Captured),
            (Some(S::Abandoned), E::Captured, S::Captured),
        ];
        let froms = std::iter::once(None).chain(State::ALL.into_iter().map(Some));
        for from in froms {
            for event in Event::ALL {
                let expected = allowed
                    .iter()
                    .find(|(state, allowed_event, _)| *state == from && *allowed_event == event)
                    .map(|(_, _, to)| *to);
                assert_eq!(State::after(from, event), expected, "{from:?} + {event:?}");
            }
        }
        // Nothing leaves a captured or blocked cycle, and nothing but Root's
        // acceptance reaches sealed.
        for event in Event::ALL {
            assert_eq!(State::after(Some(S::Captured), event), None);
            assert_eq!(State::after(Some(S::Blocked), event), None);
            if event != E::Accepted {
                for from in State::ALL {
                    assert_ne!(State::after(Some(from), event), Some(S::Sealed));
                }
            }
        }
    }

    /// A crash after the temporary file is written and before the rename
    /// leaves the previous record byte for byte, readable and valid; the
    /// stray temporary file is ignored by every later command.
    #[test]
    fn a_crash_between_the_temp_write_and_the_rename_keeps_the_old_record() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut record = blocked_record();
        save(dir.path(), &mut record).expect("first write");
        let before = fs::read(dir.path().join(RECORD_FILE)).expect("record bytes");

        let mut changed = record.clone();
        changed.state = State::Captured;
        changed.capture = Some(CaptureRef {
            phase: Phase::Execution,
            job_id: "job".to_owned(),
            experience_id: "row".to_owned(),
            adopted_existing: false,
            file: None,
            at: now(),
        });
        let crashed = write_private_with(
            &dir.path().join(RECORD_FILE),
            &pretty(&changed).expect("encode"),
            |temp| {
                assert!(temp.exists(), "the temporary file is written first");
                Err(contract("simulated crash before the rename"))
            },
        );
        assert!(crashed.is_err());
        assert_eq!(
            fs::read(dir.path().join(RECORD_FILE)).expect("record bytes"),
            before,
            "the crash changed the record"
        );
        let stray = fs::read_dir(dir.path())
            .expect("entries")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(stray, 1, "the interrupted write left its temporary file");
        assert_eq!(load(dir.path()).expect("old record").state, State::Blocked);
        let outcome = status(dir.path()).expect("status reads the old record");
        assert_eq!(outcome.record, record);
        assert_eq!(
            fs::read(dir.path().join(RECORD_FILE)).expect("record bytes"),
            before,
            "status of a blocked cycle wrote"
        );
    }

    #[test]
    fn a_record_whose_history_skips_the_table_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut record = blocked_record();
        save(dir.path(), &mut record).expect("write");
        let mut forged = record.clone();
        forged.state = State::Sealed;
        forged.history.push(Transition {
            from: Some(State::Blocked),
            to: State::Sealed,
            event: Event::Accepted,
            at: now(),
        });
        fs::write(
            dir.path().join(RECORD_FILE),
            serde_json::to_vec(&forged).expect("encode"),
        )
        .expect("forge");
        let error = load(dir.path()).expect_err("forged history");
        assert!(error.to_string().contains("transition table"), "{error}");
    }

    #[test]
    fn the_receipt_is_the_whole_response_or_exactly_one_fenced_object() {
        assert_eq!(
            extract_receipt(&format!("  {RECEIPT}\n")).expect("whole"),
            serde_json::from_str::<Value>(RECEIPT).unwrap()
        );
        let fenced = format!("Receipt below.\n```json\n{RECEIPT}\n```\nDone.");
        assert_eq!(
            extract_receipt(&fenced).expect("fenced"),
            serde_json::from_str::<Value>(RECEIPT).unwrap()
        );
        let repeated = format!("```\n{RECEIPT}\n```\nagain\n```json\n{RECEIPT}\n```");
        assert!(
            extract_receipt(&repeated).is_ok(),
            "an identical repeat is one receipt"
        );
        let two = format!("```json\n{RECEIPT}\n```\n```json\n{{\"status\":\"conflict\"}}\n```");
        assert!(extract_receipt(&two).unwrap_err().contains("ambiguous"));
        assert!(extract_receipt("I understood the task.").is_err());
        assert!(extract_receipt("```rust\nfn main() {}\n```").is_err());
    }

    /// A refused dispatch keeps the bridge's `details.retry_after` as it
    /// stands; a refusal without one records none.
    #[test]
    fn a_refused_dispatch_keeps_the_bridge_retry_time() {
        let cooldown = BridgeError::with_detail_values(
            "provider_cooldown_active",
            "The provider pause is active.",
            "Wait for the pause to end.",
            [("retry_after", json!("2099-01-01T00:00:00Z"))],
        );
        let recorded = refusal(Phase::Execution, &cooldown);
        assert_eq!(recorded.action, "dispatch execution");
        assert_eq!(recorded.code, "provider_cooldown_active");
        assert_eq!(
            recorded.retry_after.as_deref(),
            Some("2099-01-01T00:00:00Z")
        );
        let plain = BridgeError::new("phase_source_epoch_mismatch", "moved", "prepare again");
        assert_eq!(refusal(Phase::Understanding, &plain).retry_after, None);
    }

    /// Absent and null are no retry time; a string is kept as it stands; any
    /// other value stays present, so the gates refuse it instead of skipping.
    #[test]
    fn a_retry_time_that_is_not_rfc3339_stays_present_and_fails_closed() {
        let text = |value: Value| retry_after_text(Some(&value));
        assert_eq!(retry_after_text(None), None);
        assert_eq!(text(Value::Null), None);
        assert_eq!(text(json!("soon")).as_deref(), Some("soon"));
        assert_eq!(text(json!(30)).as_deref(), Some("30"));
        assert!(retry_time("2000-01-01T00:00:00Z").is_ok());
        assert!(!retry_ahead("2000-01-01T00:00:00Z"));
        assert!(retry_ahead("2099-01-01T00:00:00Z"));
        for invalid in ["soon", "30", "Wed, 21 Oct 2099 07:28:00 GMT"] {
            assert!(
                matches!(retry_time(invalid), Err(CycleError::Contract(_))),
                "{invalid}"
            );
            assert!(!retry_ahead(invalid), "{invalid}");
        }
    }
}

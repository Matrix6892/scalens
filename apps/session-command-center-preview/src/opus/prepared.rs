//! Explicit delegation phases bound to an accepted `PreparedDelegation`.
//!
//! Root prepares a delegation with the learning cycle and then dispatches it
//! through the real subscription bridge in explicit phases. Every phase carries
//! the same prepared identity, so the bridge can reject a changed packet,
//! route, snapshot or skill before any task text reaches the provider. A call
//! that omits both new inputs keeps the legacy wire contract and is recorded as
//! legacy, never as execution.

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::claude;
use super::error::BridgeError;
use super::harness_pin::{self, PinError};
use super::policy::{EffortInput, EffortLevel, ExecutionPolicy, WorkplaceSpec};
use super::profile::{StoredPreparedBinding, StoredSkillBinding};
use super::self_check::{Correction, SelfCheckSpec};
use crate::brief;
use crate::harness::Observation;
use crate::learning::PreparedDelegation;
use crate::models;

/// Phase names advertised by both MCP schemas.
pub const PHASES: &[&str] = &["understanding", "execution", "correction"];

/// The only provider and harness this bridge can execute. A prepared route that
/// names anything else is a different runtime and cannot borrow this identity.
pub const BRIDGE_PROVIDER: &str = "anthropic";
pub const BRIDGE_HARNESS: &str = "claude-code";

const MAX_BOUND_SKILLS: usize = 24;
const MAX_WRITABLE_PATHS: usize = 32;
const MAX_RELATIVE_PATH_CHARS: usize = 400;
const BINDING_FIELDS: &[&str] = &["source_epoch", "skills", "writable_paths"];
/// Optional `scalens.workplace.v1` and `scalens.self-check.v1` fields. Absent
/// keeps the historical behavior; a supplied value is parsed strictly and never
/// defaulted.
const OPTIONAL_BINDING_FIELDS: &[&str] = &[
    "execution_policy",
    "workplace",
    "self_check",
    "workspace_history",
];

/// One explicit delegation phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegationPhase {
    Understanding,
    Execution,
    Correction,
}

impl DelegationPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Understanding => "understanding",
            Self::Execution => "execution",
            Self::Correction => "correction",
        }
    }

    /// Phase-specific first prompt line. A resumed understanding turn stays an
    /// understanding turn and never becomes an unconditional revision header.
    pub fn header(self) -> &'static str {
        match self {
            Self::Understanding => {
                "UNDERSTANDING TURN: Return only an UnderstandingReceipt for the compiled brief below. Do not modify the worktree, implement, or claim acceptance."
            }
            Self::Execution => {
                "EXECUTION TURN: Implement the accepted compiled brief below inside the retained worktree. Root accepted the understanding for this exact binding."
            }
            Self::Correction => {
                "CORRECTION TURN: Correct the accepted execution using Root's narrow instructions below. The accepted brief, criteria and binding are unchanged."
            }
        }
    }

    /// Execution and correction may run only after Root accepted understanding.
    pub fn requires_accepted_understanding(self) -> bool {
        matches!(self, Self::Execution | Self::Correction)
    }
}

impl fmt::Display for DelegationPhase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for DelegationPhase {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "understanding" => Ok(Self::Understanding),
            "execution" => Ok(Self::Execution),
            "correction" => Ok(Self::Correction),
            _ => Err(BridgeError::new(
                "invalid_phase",
                format!("Unsupported delegation phase: {value}."),
                "Use understanding, execution, or correction, or omit both phase and prepared_delegation for a legacy call.",
            )),
        }
    }
}

/// A validated explicit phase bound to one accepted PreparedDelegation.
#[derive(Clone, Debug)]
pub struct PhaseRequest {
    pub phase: DelegationPhase,
    pub packet_id: String,
    pub route_id: String,
    pub provider: String,
    pub harness: String,
    pub model: String,
    pub reasoning: String,
    pub harness_release: String,
    /// SHA-256 of the prepared harness binary, from the digest-bound compiled
    /// invocation plan. None for a plan made before it carried the commit.
    pub harness_commit: Option<String>,
    /// Digest of the immutable prepared envelope: everything except the
    /// accepted understanding digest and the digest derived from it.
    pub envelope_digest: String,
    pub resolved_packet_digest: String,
    pub compiled_brief_digest: String,
    pub prepared_delegation_digest: String,
    pub accepted_understanding_receipt_digest: Option<String>,
    pub source_epoch: String,
    pub skills: Vec<StoredSkillBinding>,
    pub writable_paths: Vec<String>,
    pub brief_markdown: String,
    pub acceptance_oracles: Vec<String>,
    /// Root-approved engineering controls bound to this delegation. Empty for a
    /// historical envelope compiled before controls existed, and for a new
    /// preparation whose declared role is not an implementation.
    pub preparation_controls: Value,
    /// None for a historical packet. Bound by the envelope digest, so a
    /// resumed phase cannot change it.
    pub execution_policy: Option<ExecutionPolicy>,
    /// Declared mechanical workplace; present only with edit_only_v1.
    pub workplace: Option<WorkplaceSpec>,
    /// Root-frozen Cargo recipe the controller runs after output. None keeps
    /// the historical behavior.
    pub self_check: Option<SelfCheckSpec>,
    /// Explicit finite pilot, sealed in the original prepared envelope.
    pub workspace_history: Option<super::workspace_history::HistoryPolicy>,
}

/// Read the optional phase inputs from MCP arguments.
///
/// `None` means a legacy call: neither input was supplied.
pub fn parse(args: &Map<String, Value>) -> Result<Option<PhaseRequest>, BridgeError> {
    let phase = args.get("phase").filter(|value| !value.is_null());
    let prepared = args
        .get("prepared_delegation")
        .filter(|value| !value.is_null());
    match (phase, prepared) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(BridgeError::new(
            "prepared_delegation_required",
            "An explicit phase requires its PreparedDelegation.",
            "Send the exact prepared_delegation object Root prepared, or omit phase for a legacy call.",
        )),
        (None, Some(_)) => Err(BridgeError::new(
            "phase_required",
            "A prepared_delegation requires an explicit phase.",
            "Send phase=understanding, execution, or correction next to prepared_delegation.",
        )),
        (Some(phase), Some(prepared)) => {
            let phase = phase
                .as_str()
                .ok_or_else(|| {
                    BridgeError::new(
                        "invalid_phase",
                        "phase must be a string.",
                        "Use understanding, execution, or correction.",
                    )
                })?
                .parse::<DelegationPhase>()?;
            let prepared = PreparedDelegation::parse(prepared.clone()).map_err(|error| {
                BridgeError::new(
                    "prepared_delegation_invalid",
                    format!("PreparedDelegation failed validation: {error}"),
                    "Send the unmodified object produced by the learning cycle. The bridge never repairs a broken binding.",
                )
            })?;
            Ok(Some(PhaseRequest::build(phase, prepared.value())?))
        }
    }
}

/// Identity of a durable job request, persisted before the worker starts.
pub fn request_identity(delegation: &Value) -> Result<Value, BridgeError> {
    let Some(arguments) = delegation.as_object() else {
        return Err(BridgeError::new(
            "invalid_delegation",
            "The durable delegation must be an object.",
            "Send the same delegation object the direct tool accepts.",
        ));
    };
    Ok(match parse(arguments)? {
        Some(request) => json!({
            "phase": request.phase.as_str(),
            "packet_id": request.packet_id,
            "route_id": request.route_id,
            "model": request.model,
            "reasoning": request.reasoning,
            "prepared_delegation_digest": request.prepared_delegation_digest,
            "compiled_brief_digest": request.compiled_brief_digest,
            "accepted_understanding_receipt_digest": request.accepted_understanding_receipt_digest,
        }),
        None => json!({ "phase": "legacy", "prepared_delegation_digest": Value::Null }),
    })
}

/// Seal Root's reviewed understanding into the existing prepared envelope.
/// Selection, source, skills and compiled context are never regenerated here.
/// Repeating the same acceptance is idempotent; replacing it is a new packet.
pub fn accept_understanding(
    prepared: Value,
    receipt: &Value,
    prior_conflicts: u64,
) -> Result<Value, BridgeError> {
    PreparedDelegation::parse(prepared.clone())
        .map_err(|cause| invalid_binding(format!("invalid prepared input: {cause}")))?;
    let validation = brief::validate_understanding_for_compiled(
        receipt,
        &prepared["resolved_packet"],
        &prepared["compiled_brief"],
        prior_conflicts,
    )
    .map_err(|cause| invalid_binding(format!("invalid understanding: {cause}")))?;
    if validation["execute"] != true {
        return Err(BridgeError::new(
            "understanding_not_aligned",
            "The understanding does not permit execution.",
            "Resolve the recorded conflict within the packet's rebrief allowance.",
        ));
    }
    let accepted = &prepared["accepted_understanding_receipt_digest"];
    if !accepted.is_null() && accepted != &validation["receipt_digest"] {
        return Err(invalid_binding(
            "An already accepted understanding cannot be replaced in this envelope",
        ));
    }
    let before = envelope_digest(&prepared)?;
    let mut sealed = prepared;
    sealed["accepted_understanding_receipt_digest"] = validation["receipt_digest"].clone();
    sealed
        .as_object_mut()
        .expect("validated object")
        .remove("prepared_delegation_digest");
    sealed["prepared_delegation_digest"] = json!(
        brief::digest(&sealed)
            .map_err(|cause| invalid_binding(format!("cannot seal prepared input: {cause}")))?
    );
    if envelope_digest(&sealed)? != before {
        return Err(invalid_binding(
            "Understanding acceptance changed the prepared envelope",
        ));
    }
    PreparedDelegation::parse(sealed.clone())
        .map_err(|cause| invalid_binding(format!("invalid sealed input: {cause}")))?;
    Ok(sealed)
}

/// The compiled plan's harness commit, only when that plan names the same
/// release as the route identity the bridge checks.
fn invocation_harness_commit(compiled: &Value, route: &Value) -> Option<String> {
    let plan = &compiled["invocation_plan"];
    if plan["harness_release"].as_str()? != route["harness_release"].as_str()? {
        return None;
    }
    plan["harness_commit"].as_str().map(str::to_owned)
}

impl PhaseRequest {
    fn build(phase: DelegationPhase, prepared: &Value) -> Result<Self, BridgeError> {
        let packet = &prepared["resolved_packet"];
        let route = &prepared["route_identity"];
        let compiled = &prepared["compiled_brief"];
        let accepted = prepared["accepted_understanding_receipt_digest"]
            .as_str()
            .map(str::to_owned);
        if phase.requires_accepted_understanding() && accepted.is_none() {
            return Err(BridgeError::new(
                "understanding_acceptance_required",
                format!("{phase} requires an accepted understanding receipt digest."),
                "Run the understanding phase, then seal this prepared object and Root-reviewed receipt with scalens learning accept-understanding --prepared FILE --receipt FILE. Resume execution with the returned object.",
            ));
        }
        if !phase.requires_accepted_understanding() && accepted.is_some() {
            return Err(BridgeError::new(
                "understanding_already_accepted",
                "An understanding phase cannot carry an accepted understanding receipt digest.",
                "Use phase=execution for the accepted binding, or prepare an understanding delegation without an accepted digest.",
            ));
        }
        let provider = text(route, "provider")?;
        let harness = text(route, "harness")?;
        // A coincident release number never makes another provider or harness
        // this bridge.
        for (field, expected, actual) in [
            ("provider", BRIDGE_PROVIDER, provider.as_str()),
            ("harness", BRIDGE_HARNESS, harness.as_str()),
        ] {
            if expected != actual {
                return Err(binding_error(
                    "phase_route_not_supported",
                    format!("This bridge executes only {BRIDGE_PROVIDER} on {BRIDGE_HARNESS}."),
                    "Prepare the delegation on the staged Claude Code route, or dispatch it through the runtime that owns that route.",
                    field,
                    expected,
                    actual,
                ));
            }
        }
        let ExecutionBinding {
            source_epoch,
            skills,
            writable_paths,
            execution_policy,
            workplace,
            self_check,
        } = parse_execution_binding(packet)?;
        let workspace_history = packet["execution_binding"]
            .get("workspace_history")
            .map(|value| {
                super::workspace_history::HistoryPolicy::parse(
                    value,
                    &text(prepared, "prepared_at")?,
                )
            })
            .transpose()?;
        assert_compiled_skill_set(compiled, &skills)?;
        // The dispatch seam re-checks the control binding: the envelope this
        // bridge is about to send must carry exactly the controls its compiled
        // Brief declares, so a stripped or edited control never reaches a turn.
        let controls = prepared.get("preparation_controls");
        brief::assert_preparation_controls(compiled, controls).map_err(|cause| {
            BridgeError::new(
                "preparation_controls_unbound",
                format!("The prepared engineering controls do not match the compiled Brief: {cause}"),
                "Prepare the delegation again. The bridge never repairs, drops or rewrites a control binding.",
            )
        })?;
        Ok(Self {
            phase,
            packet_id: text(packet, "packet_id")?,
            route_id: text(route, "route_id")?,
            provider,
            harness,
            model: text(route, "model")?,
            reasoning: text(route, "reasoning")?,
            harness_release: text(route, "harness_release")?,
            harness_commit: invocation_harness_commit(compiled, route),
            envelope_digest: envelope_digest(prepared)?,
            resolved_packet_digest: text(prepared, "resolved_packet_digest")?,
            compiled_brief_digest: text(prepared, "compiled_brief_digest")?,
            prepared_delegation_digest: text(prepared, "prepared_delegation_digest")?,
            accepted_understanding_receipt_digest: accepted,
            source_epoch,
            skills,
            writable_paths,
            execution_policy,
            workplace,
            self_check,
            workspace_history,
            brief_markdown: text(compiled, "markdown")?,
            preparation_controls: controls.cloned().unwrap_or_else(|| json!([])),
            acceptance_oracles: packet["acceptance_oracles"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// The exact model a prepared turn runs on: always the one it was prepared
    /// for, so it never follows a newer family latest.  Naming no model, or
    /// the family of the prepared model, binds that exact ID; naming another
    /// exact ID is refused as [`Self::assert_model`] refuses it.
    pub fn bind_model(&self, requested: Option<&str>) -> Result<String, BridgeError> {
        match requested {
            Some(value)
                if !claude::requested_family(value)
                    .is_some_and(|family| models::registry().accepts(family, &self.model)) =>
            {
                self.assert_model(value)?;
            }
            _ => {}
        }
        Ok(self.model.clone())
    }

    /// The exact model the packet was prepared for.
    pub fn assert_model(&self, model: &str) -> Result<(), BridgeError> {
        if self.model == model {
            return Ok(());
        }
        Err(binding_error(
            "phase_model_mismatch",
            "The requested model is not the model this delegation was prepared for.",
            "Send the prepared route model or prepare a new delegation.",
            "model",
            &self.model,
            model,
        ))
    }

    /// Bind the resolved effort to the prepared route.
    ///
    /// Implicit escalation can never reach max here either: a route prepared at
    /// max still requires Root to request max explicitly.
    pub fn bind_effort(&self, requested: EffortInput) -> Result<EffortLevel, BridgeError> {
        let bound = self.reasoning.parse::<EffortLevel>().map_err(|_| {
            BridgeError::new(
                "phase_effort_unknown",
                format!(
                    "The prepared route reasoning {} is not a bridge effort level.",
                    self.reasoning
                ),
                "Prepare the delegation on a route whose reasoning is low, medium, high, xhigh, or max.",
            )
        })?;
        match Option::<EffortLevel>::from(requested) {
            None if bound == EffortLevel::Max => Err(BridgeError::new(
                "explicit_max_required",
                "A max route still requires an explicit max request.",
                "Send effort=max explicitly, or prepare the delegation at xhigh or lower.",
            )),
            None => Ok(bound),
            Some(level) if level == bound => Ok(bound),
            Some(level) => Err(binding_error(
                "phase_effort_mismatch",
                "The requested effort is not the effort this delegation was prepared for.",
                "Send the prepared effort or omit effort to inherit it.",
                "effort",
                bound.as_str(),
                level.as_str(),
            )),
        }
    }

    /// Compare the harness sealed at preparation with the one observed at
    /// this dispatch.
    ///
    /// A prepared delegation seals the release and digest observed when it
    /// was prepared.  An update in the middle of the cycle is refused with
    /// `harness_changed_since_prepare`, after the preflight observation and
    /// before any task or context text is sent, and Root prepares again
    /// against the installed release.  A controlled adapter observes nothing;
    /// its attested version is compared with the sealed release instead.
    pub fn assert_harness_unchanged(
        &self,
        attested: &str,
        observed: Option<&Observation>,
    ) -> Result<(), BridgeError> {
        let Some(observed) = observed else {
            return self.assert_harness_release(attested);
        };
        let sealed_sha256 = self
            .harness_commit
            .as_deref()
            .map(|commit| commit.strip_prefix("sha256:").unwrap_or(commit));
        if observed.release == self.harness_release
            && sealed_sha256.is_none_or(|sealed| sealed == observed.sha256)
        {
            return Ok(());
        }
        Err(BridgeError::with_detail_values(
            "harness_changed_since_prepare",
            format!(
                "Claude Code changed since this delegation was prepared: sealed {} ({}), observed {} (sha256:{}).",
                self.harness_release,
                self.harness_commit.as_deref().unwrap_or("no sealed digest"),
                observed.release,
                observed.sha256
            ),
            "Nothing was sent. Prepare the delegation again with `scalens learning prepare`, which seals the installed release; a delegation is never moved to another release silently.",
            [
                ("field", json!("harness_release")),
                ("sealed_release", json!(self.harness_release)),
                ("sealed_commit", json!(self.harness_commit)),
                ("observed_release", json!(observed.release)),
                ("observed_sha256", json!(observed.sha256)),
                ("harness_observed", observed.to_json()),
            ],
        ))
    }

    /// Compare the prepared harness release with the attested version of an
    /// adapter that observes no harness.
    fn assert_harness_release(&self, attested: &str) -> Result<(), BridgeError> {
        let expected = claude::parse_version(&self.harness_release).map_err(|_| {
            BridgeError::new(
                "phase_harness_release_unknown",
                format!(
                    "The prepared harness release {} has no comparable version.",
                    self.harness_release
                ),
                "Prepare the delegation on a route whose harness release carries the exact harness version.",
            )
        })?;
        let actual = claude::parse_version(attested)?;
        if expected == actual {
            return Ok(());
        }
        Err(binding_error(
            "harness_changed_since_prepare",
            "The local harness release is not the release this delegation was prepared for.",
            "Nothing was sent. Prepare the delegation again with `scalens learning prepare`, which seals the installed release.",
            "harness_release",
            &self.harness_release,
            attested,
        ))
    }

    /// The installed binary of the prepared harness release, found by its
    /// sealed commit under `versions_dir`, so an auto-updated default entry
    /// point does not refuse a delegation whose exact release is still here.
    ///
    /// None means no pin: the plan carries no commit or that release is not
    /// installed, and the release check after preflight decides as before. A
    /// present entry that is not the sealed binary is refused, never skipped.
    pub fn pinned_harness(&self, versions_dir: &Path) -> Result<Option<PathBuf>, BridgeError> {
        let Some(commit) = &self.harness_commit else {
            return Ok(None);
        };
        harness_pin::pinned_claude_binary(versions_dir, &self.harness_release, commit).map_err(
            |error| match error {
                PinError::HashMismatch { expected, actual, .. } => binding_error(
                    "phase_harness_pin_mismatch",
                    "The installed binary of the prepared harness release is not the sealed harness commit.",
                    "Reinstall that exact Claude Code release or prepare the delegation against the installed harness.",
                    "harness_commit",
                    &expected,
                    &actual,
                ),
                other => BridgeError::new(
                    "phase_harness_pin_invalid",
                    format!("The prepared harness release cannot be pinned: {other:?}."),
                    "Restore the version file of that release as a regular file, or prepare the delegation again.",
                ),
            },
        )
    }

    /// The primary source epoch is checked once, before the first snapshot.
    pub fn assert_source_epoch(&self, observed: &str) -> Result<(), BridgeError> {
        if self.source_epoch == observed {
            return Ok(());
        }
        Err(binding_error(
            "phase_source_epoch_mismatch",
            "The source checkout is not the source epoch this delegation was prepared for.",
            "Prepare the delegation against the current source epoch, or restore the prepared epoch before the first snapshot.",
            "source_epoch",
            &self.source_epoch,
            observed,
        ))
    }

    /// The task field of a bound phase is deterministic.
    ///
    /// It is exactly the packet id or the exact compiled Brief markdown. The
    /// phase already names the action, so free text next to a correctly hashed
    /// object cannot smuggle in another instruction. Bounded correction
    /// diagnostics belong in the context field as evidence.
    pub fn assert_task_binding(
        &self,
        task: &str,
        acceptance_criteria: &[String],
    ) -> Result<(), BridgeError> {
        let supplied = task.trim();
        if supplied != self.packet_id && supplied != self.brief_markdown.trim() {
            return Err(BridgeError::new(
                "phase_task_not_bound",
                "A bound phase accepts only its packet id or its exact compiled Brief markdown as the task.",
                format!(
                    "Send task={} exactly, and put bounded diagnostics in context. Free text cannot replace the frozen task.",
                    self.packet_id
                ),
            ));
        }
        if !acceptance_criteria.is_empty() && acceptance_criteria != self.acceptance_oracles {
            return Err(BridgeError::new(
                "phase_criteria_conflict",
                "Supplied acceptance criteria do not match the accepted packet oracles.",
                "Omit acceptance_criteria to inherit the accepted oracles. Free text cannot change accepted criteria.",
            ));
        }
        Ok(())
    }

    /// Resolve and verify every bound skill inside the frozen snapshot.
    ///
    /// Returns the absolute paths the worker must not edit.
    pub fn verify_skills(&self, snapshot_root: &Path) -> Result<Vec<String>, BridgeError> {
        let root = snapshot_root.canonicalize().map_err(|error| {
            BridgeError::new(
                "phase_snapshot_unreadable",
                format!(
                    "Cannot resolve the snapshot root {}: {error}",
                    snapshot_root.display()
                ),
                "Dispatch an explicit phase only into a readable bridge-owned worktree.",
            )
        })?;
        let mut protected = Vec::with_capacity(self.skills.len());
        for skill in &self.skills {
            let relative = safe_relative(&skill.relative_path)?;
            let candidate = root.join(&relative);
            let metadata = std::fs::symlink_metadata(&candidate).map_err(|error| {
                BridgeError::new(
                    "phase_skill_missing",
                    format!(
                        "Bound skill {} is unavailable: {error}",
                        skill.relative_path
                    ),
                    "Snapshot the source that actually carries every bound skill file.",
                )
            })?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(BridgeError::new(
                    "phase_skill_unsafe",
                    format!(
                        "Bound skill {} is a symlink or not a regular file.",
                        skill.relative_path
                    ),
                    "Bind plain files inside the snapshot. Symlinked skills are refused.",
                ));
            }
            let resolved = candidate.canonicalize().map_err(|error| {
                BridgeError::new(
                    "phase_skill_missing",
                    format!(
                        "Bound skill {} cannot be resolved: {error}",
                        skill.relative_path
                    ),
                    "Snapshot the source that actually carries every bound skill file.",
                )
            })?;
            if resolved != candidate || !resolved.starts_with(&root) {
                return Err(BridgeError::new(
                    "phase_skill_escapes_snapshot",
                    format!(
                        "Bound skill {} resolves outside the frozen snapshot.",
                        skill.relative_path
                    ),
                    "Bind only skill files inside the isolated worktree.",
                ));
            }
            let bytes = std::fs::read(&resolved).map_err(|error| {
                BridgeError::new(
                    "phase_skill_unreadable",
                    format!("Bound skill {} is unreadable: {error}", skill.relative_path),
                    "Restore the bound skill bytes inside the snapshot before dispatching.",
                )
            })?;
            let actual = hex::encode(Sha256::digest(&bytes));
            if actual != skill.sha256 {
                return Err(binding_error(
                    "phase_skill_bytes_changed",
                    format!(
                        "Bound skill {} no longer matches its digest.",
                        skill.relative_path
                    ),
                    "Restore the accepted skill bytes. The worker must not edit bound skills.",
                    "skill_sha256",
                    &skill.sha256,
                    &actual,
                ));
            }
            protected.push(resolved.to_string_lossy().into_owned());
        }
        Ok(protected)
    }

    /// Resolve the effective phase authority before dispatch. Existing symlink
    /// components and permission-pattern metacharacters cannot become grants.
    pub fn resolve_writable_paths(&self, snapshot_root: &Path) -> Result<Vec<String>, BridgeError> {
        if self.phase == DelegationPhase::Understanding {
            return Ok(Vec::new());
        }
        let root = snapshot_root.canonicalize().map_err(|error| {
            invalid_binding(format!(
                "cannot resolve snapshot for write authority: {error}"
            ))
        })?;
        if root
            .to_string_lossy()
            .chars()
            .any(|c| c.is_control() || "*?[]{}()\\!".contains(c))
        {
            return Err(invalid_binding(
                "snapshot path cannot be represented as a literal permission".to_owned(),
            ));
        }
        let mut paths = Vec::new();
        for value in &self.writable_paths {
            let relative = safe_relative(value)?;
            if value
                .chars()
                .any(|c| c.is_control() || "*?[]{}()\\!".contains(c))
                || value.split('/').any(|part| part.is_empty() || part == ".")
            {
                return Err(invalid_binding(format!(
                    "writable path is not a literal path: {value}"
                )));
            }
            let mut candidate = root.clone();
            for component in relative.components() {
                candidate.push(component);
                match std::fs::symlink_metadata(&candidate) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return Err(invalid_binding(format!(
                            "writable path has a symlink: {value}"
                        )));
                    }
                    Ok(_) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => {
                        return Err(invalid_binding(format!(
                            "cannot inspect writable path {value}: {error}"
                        )));
                    }
                }
            }
            reject_write_symlinks(&candidate)?;
            paths.push(candidate.to_string_lossy().into_owned());
        }
        Ok(paths)
    }

    /// Check the produced worktree changes against the frozen contract.
    ///
    /// Understanding may change nothing. Execution and correction may change
    /// only declared writable paths and never a bound skill. Containment is
    /// component-aware, so `src/opus-extra` is not inside `src/opus`.
    pub fn assert_allowed_changes(&self, changed_files: &[String]) -> Result<(), BridgeError> {
        if self.phase == DelegationPhase::Understanding {
            if changed_files.is_empty() {
                return Ok(());
            }
            return Err(BridgeError::with_detail_values(
                "understanding_wrote_to_worktree",
                "An understanding turn changed the isolated worktree.",
                "Reject this understanding and review the retained worktree diff. Understanding leaves the snapshot unchanged.",
                [
                    ("phase", json!(self.phase.as_str())),
                    ("rejected_paths", json!(changed_files)),
                ],
            ));
        }
        let allowed = self
            .writable_paths
            .iter()
            .map(|path| safe_relative(path))
            .collect::<Result<Vec<_>, _>>()?;
        let protected = self
            .skills
            .iter()
            .map(|skill| safe_relative(&skill.relative_path))
            .collect::<Result<Vec<_>, _>>()?;
        let mut rejected = Vec::new();
        for changed in changed_files {
            let Ok(path) = safe_relative(changed) else {
                rejected.push(changed.clone());
                continue;
            };
            let is_protected = protected
                .iter()
                .any(|skill| path.starts_with(skill) || skill.starts_with(&path));
            let is_allowed = allowed.iter().any(|root| path.starts_with(root));
            if is_protected || !is_allowed {
                rejected.push(changed.clone());
            }
        }
        if rejected.is_empty() {
            return Ok(());
        }
        Err(BridgeError::with_detail_values(
            "worktree_change_outside_contract",
            "The turn changed paths outside the frozen writable paths or touched a bound skill.",
            "Reject this attempt and review the retained worktree. Prepare a packet whose writable paths cover the intended change.",
            [
                ("phase", json!(self.phase.as_str())),
                ("rejected_paths", json!(rejected)),
                ("writable_paths", json!(self.writable_paths)),
                (
                    "protected_skills",
                    json!(
                        self.skills
                            .iter()
                            .map(|skill| skill.relative_path.clone())
                            .collect::<Vec<_>>()
                    ),
                ),
            ],
        ))
    }

    /// The identity persisted with the delegation event and the durable job.
    pub fn stored_binding(
        &self,
        source_epoch: &str,
        snapshot: Option<(&str, &str)>,
    ) -> StoredPreparedBinding {
        StoredPreparedBinding {
            packet_id: self.packet_id.clone(),
            route_id: self.route_id.clone(),
            provider: Some(self.provider.clone()),
            harness: Some(self.harness.clone()),
            envelope_digest: Some(self.envelope_digest.clone()),
            model: self.model.clone(),
            reasoning: self.reasoning.clone(),
            harness_release: self.harness_release.clone(),
            resolved_packet_digest: self.resolved_packet_digest.clone(),
            compiled_brief_digest: self.compiled_brief_digest.clone(),
            prepared_delegation_digest: self.prepared_delegation_digest.clone(),
            accepted_understanding_receipt_digest: self
                .accepted_understanding_receipt_digest
                .clone(),
            source_epoch: source_epoch.to_owned(),
            skills: self.skills.clone(),
            snapshot_baseline_commit: snapshot.map(|(baseline, _)| baseline.to_owned()),
            snapshot_path: snapshot.map(|(_, path)| path.to_owned()),
        }
    }

    /// Verify a resumed phase against the recorded immutable binding.
    ///
    /// The recorded original source epoch is compared, not the current primary
    /// checkout, which may legitimately have advanced. Worktree changes made by
    /// an accepted execution stay allowed so a correction can run. Acceptance
    /// seals the same prepared envelope: it never reselects or recompiles
    /// another scope under an old understanding.
    pub fn assert_resume(&self, recorded: &StoredPreparedBinding) -> Result<(), BridgeError> {
        let (Some(provider), Some(harness), Some(envelope)) = (
            recorded.provider.as_deref(),
            recorded.harness.as_deref(),
            recorded.envelope_digest.as_deref(),
        ) else {
            return Err(BridgeError::new(
                "session_binding_incomplete",
                "The recorded binding for this session predates full envelope binding.",
                "Start a new session and phase. A missing historical binding is never reconstructed after the fact.",
            ));
        };
        for (field, expected, actual) in [
            ("provider", provider, self.provider.as_str()),
            ("harness", harness, self.harness.as_str()),
            ("envelope_digest", envelope, self.envelope_digest.as_str()),
        ] {
            if expected != actual {
                return Err(binding_error(
                    "session_binding_mismatch",
                    format!("A resumed phase cannot change its recorded {field}."),
                    "Seal the same prepared object with Root's acceptance instead of preparing another scope, or start a new session.",
                    field,
                    expected,
                    actual,
                ));
            }
        }
        for (field, expected, actual) in [
            ("packet_id", &recorded.packet_id, &self.packet_id),
            (
                "resolved_packet_digest",
                &recorded.resolved_packet_digest,
                &self.resolved_packet_digest,
            ),
            (
                "compiled_brief_digest",
                &recorded.compiled_brief_digest,
                &self.compiled_brief_digest,
            ),
            ("route_id", &recorded.route_id, &self.route_id),
            ("model", &recorded.model, &self.model),
            ("effort", &recorded.reasoning, &self.reasoning),
            (
                "harness_release",
                &recorded.harness_release,
                &self.harness_release,
            ),
            ("source_epoch", &recorded.source_epoch, &self.source_epoch),
        ] {
            if expected != actual {
                return Err(binding_error(
                    "session_binding_mismatch",
                    format!("A resumed phase cannot change its recorded {field}."),
                    "Resume with the recorded binding or start a new session. Historical binding is never rewritten.",
                    field,
                    expected,
                    actual,
                ));
            }
        }
        if recorded.skills != self.skills {
            return Err(BridgeError::new(
                "session_binding_mismatch",
                "A resumed phase cannot change its recorded skill binding.",
                "Resume with the recorded skills or start a new session.",
            ));
        }
        match (
            &recorded.accepted_understanding_receipt_digest,
            &self.accepted_understanding_receipt_digest,
        ) {
            (Some(recorded_digest), Some(current)) if recorded_digest != current => {
                Err(binding_error(
                    "understanding_acceptance_changed",
                    "A resumed phase cannot change the accepted understanding receipt digest.",
                    "Resume with the accepted digest recorded for this session.",
                    "accepted_understanding_receipt_digest",
                    recorded_digest,
                    current,
                ))
            }
            (Some(_), None) => Err(BridgeError::new(
                "understanding_already_accepted",
                "This session already recorded an accepted understanding.",
                "Continue with phase=execution or phase=correction. A new understanding needs a new session.",
            )),
            _ => Ok(()),
        }
    }

    /// Verify the recorded snapshot identity of a retained worktree.
    pub fn assert_snapshot(
        &self,
        recorded: &StoredPreparedBinding,
        baseline_commit: &str,
        path: &str,
    ) -> Result<(), BridgeError> {
        if let Some(expected) = recorded.snapshot_baseline_commit.as_deref()
            && expected != baseline_commit
        {
            return Err(binding_error(
                "session_snapshot_mismatch",
                "The retained worktree is not the snapshot recorded for this binding.",
                "Resume the recorded worktree or start a new session and snapshot.",
                "snapshot_baseline_commit",
                expected,
                baseline_commit,
            ));
        }
        if let Some(expected) = recorded.snapshot_path.as_deref()
            && expected != path
        {
            return Err(binding_error(
                "session_snapshot_mismatch",
                "The retained worktree path is not the snapshot recorded for this binding.",
                "Resume the recorded worktree or start a new session and snapshot.",
                "snapshot_path",
                expected,
                path,
            ));
        }
        Ok(())
    }

    /// Prompt evidence describing the machine binding for this turn.
    pub fn prompt_binding(&self) -> String {
        let mut lines = vec![
            "PREPARED BINDING".to_owned(),
            format!("packet_id: {}", self.packet_id),
            format!("phase: {}", self.phase),
            format!("route: {} model {}", self.route_id, self.model),
            format!(
                "prepared_delegation_digest: {}",
                self.prepared_delegation_digest
            ),
        ];
        if let Some(digest) = &self.accepted_understanding_receipt_digest {
            lines.push(format!("accepted_understanding_receipt_digest: {digest}"));
        }
        if !self.skills.is_empty() {
            lines.push(format!(
                "read-only bound skills: {}",
                self.skills
                    .iter()
                    .map(|skill| skill.relative_path.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if self.phase == DelegationPhase::Understanding || self.writable_paths.is_empty() {
            lines.push("Destination: response only. No report files, source writes or shell tools are authorized in this phase.".to_owned());
            if self.phase == DelegationPhase::Understanding && !self.writable_paths.is_empty() {
                lines.push(format!(
                    "Execution write scope after Root acceptance: {}. Check this scope now; it grants no writes during understanding.",
                    self.writable_paths.join(", ")
                ));
            }
        } else {
            lines.push(format!(
                "writable paths: {}",
                self.writable_paths.join(", ")
            ));
            if self.execution_policy == Some(ExecutionPolicy::EditOnlyV1) {
                lines.push("Use Edit/Write only on those paths. edit_only_v1 offers no Bash, build or test tool; Root runs formatting, builds and tests. Never retry a denied write through another tool.".to_owned());
            } else {
                lines.push("Use Edit/Write only on those paths. Bash is source-read-only; build and test output uses the private TMPDIR scratch (CARGO_TARGET_DIR=$TMPDIR/target). Never retry a denied write through another tool.".to_owned());
            }
        }
        if let Some(policy) = self.execution_policy {
            lines.push(format!("execution policy: {policy}"));
        }
        if let Some(workplace) = &self.workplace {
            lines.extend(navigation_map(workplace));
        }
        if let Some(recipe) = &self.self_check {
            lines.push(format!(
                "Controller self-check after an execution or correction turn (Root-frozen; you cannot run it, and its result is evidence for Root, not acceptance): {}",
                recipe.describe()
            ));
        }
        lines.push(
            "The compiled brief above is the authoritative task. Narrow phase instructions cannot change accepted criteria.".to_owned(),
        );
        lines.join("\n")
    }
}

/// A short map of the bound workplace. It names what readiness checks
/// mechanically; it is never evidence that the worker understood the task.
fn navigation_map(workplace: &WorkplaceSpec) -> Vec<String> {
    fn listed(items: &[String]) -> String {
        if items.is_empty() {
            "none".to_owned()
        } else {
            items.join(", ")
        }
    }
    vec![
        "WORKPLACE MAP (checked mechanically before this turn; not evidence of understanding)"
            .to_owned(),
        format!("working directory: {}", workplace.working_directory),
        format!("required files: {}", listed(&workplace.required_files)),
        format!(
            "required tools (checked against the execution tool set): {}",
            listed(&workplace.required_tools)
        ),
        format!(
            "Cargo manifests resolved offline by the bridge: {}",
            listed(&workplace.cargo_manifests)
        ),
        format!(
            "Root-only paths, reads denied: {}",
            listed(&workplace.protected_read_paths)
        ),
        "Checks and tests: Root runs them. Report what you could not verify.".to_owned(),
    ]
}

fn reject_write_symlinks(path: &Path) -> Result<(), BridgeError> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(invalid_binding(format!(
                "cannot inspect write surface {}: {error}",
                path.display()
            )));
        }
    };
    if metadata.file_type().is_symlink() {
        return Err(invalid_binding(format!(
            "write surface contains a symlink: {}",
            path.display()
        )));
    }
    if metadata.is_dir() {
        for child in std::fs::read_dir(path)
            .map_err(|error| invalid_binding(format!("cannot enumerate write surface: {error}")))?
        {
            reject_write_symlinks(
                &child
                    .map_err(|error| invalid_binding(error.to_string()))?
                    .path(),
            )?;
        }
    }
    Ok(())
}

/// Result evidence for a bound turn, so later cohorts can be scoped.
pub fn evidence(phase: DelegationPhase, stored: &StoredPreparedBinding) -> Value {
    json!({
        "phase": phase.as_str(),
        "packet_id": stored.packet_id,
        "route_id": stored.route_id,
        "provider": stored.provider,
        "harness": stored.harness,
        "envelope_digest": stored.envelope_digest,
        "model": stored.model,
        "effort": stored.reasoning,
        "harness_release": stored.harness_release,
        "resolved_packet_digest": stored.resolved_packet_digest,
        "compiled_brief_digest": stored.compiled_brief_digest,
        "prepared_delegation_digest": stored.prepared_delegation_digest,
        "accepted_understanding_receipt_digest": stored.accepted_understanding_receipt_digest,
        "source_epoch": stored.source_epoch,
        "snapshot_baseline_commit": stored.snapshot_baseline_commit,
        "bound_skills": stored.skills.iter().map(|skill| json!({
            "relative_path": skill.relative_path,
            "sha256": skill.sha256,
        })).collect::<Vec<_>>(),
    })
}

/// Result evidence for a call that used neither new input.
pub fn legacy_evidence() -> Value {
    json!({
        "phase": "legacy",
        "prepared_delegation_digest": Value::Null,
        "note": "This call predates explicit phases. Its phase is unknown, not execution.",
    })
}

/// Digest of everything a host acceptance must not change.
///
/// Acceptance seals an existing prepared object by adding the accepted receipt
/// digest and recomputing the delegation digest derived from it. Every other
/// field, including the route manifest digest and the lesson selection request
/// scope, stays byte-identical across the phases of one delegation.
fn envelope_digest(prepared: &Value) -> Result<String, BridgeError> {
    let mut envelope = prepared
        .as_object()
        .cloned()
        .ok_or_else(|| invalid_binding("PreparedDelegation must be an object"))?;
    envelope.remove("accepted_understanding_receipt_digest");
    envelope.remove("prepared_delegation_digest");
    brief::digest(&Value::Object(envelope))
        .map_err(|error| invalid_binding(format!("cannot digest the prepared envelope: {error}")))
}

/// Cross-check the bound skill set against the compiled Brief.
///
/// The compiled stable prefix carries the ordered skill names and the compiled
/// `skill_digest` covers their exact bytes, so a separately hashed replacement
/// or subset cannot stand in for the compiled set.
fn assert_compiled_skill_set(
    compiled: &Value,
    skills: &[StoredSkillBinding],
) -> Result<(), BridgeError> {
    let stable = compiled["stable_prefix"]
        .as_str()
        .ok_or_else(|| invalid_binding("compiled Brief stable prefix is missing"))?;
    let stable: Value = serde_json::from_str(stable)
        .map_err(|error| invalid_binding(format!("compiled stable prefix is not JSON: {error}")))?;
    let names = stable["skills"]
        .as_array()
        .ok_or_else(|| invalid_binding("compiled stable prefix has no skill list"))?
        .iter()
        .map(|name| {
            name.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid_binding("compiled skill name is invalid"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() != skills.len() {
        return Err(binding_error(
            "phase_skill_set_mismatch",
            "The bound skill set is not the compiled skill set.",
            "Bind every compiled skill in compiled order. A subset or replacement never satisfies the compiled Brief.",
            "skill_count",
            &names.len().to_string(),
            &skills.len().to_string(),
        ));
    }
    let mut documents = Vec::with_capacity(names.len());
    for (name, skill) in names.iter().zip(skills) {
        let relative = safe_relative(&skill.relative_path)?;
        let tail = relative
            .components()
            .rev()
            .take(2)
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        if tail != vec!["SKILL.md".to_owned(), name.clone()] {
            return Err(binding_error(
                "phase_skill_set_mismatch",
                "A bound skill path does not carry its compiled skill name.",
                "Bind each compiled skill as <name>/SKILL.md inside the snapshot, in compiled order.",
                "skill_name",
                name,
                &skill.relative_path,
            ));
        }
        documents.push(json!({ "name": name, "skill_md_sha256": skill.sha256 }));
    }
    let digest = brief::digest(&json!({
        "schema_version": 1,
        "skill_documents": documents,
    }))
    .map_err(|error| invalid_binding(format!("cannot digest the bound skill set: {error}")))?;
    let compiled_digest = compiled["skill_digest"]
        .as_str()
        .ok_or_else(|| invalid_binding("compiled Brief skill digest is missing"))?;
    if digest != compiled_digest {
        return Err(binding_error(
            "phase_skill_set_mismatch",
            "The bound skill digests do not reproduce the compiled skill digest.",
            "Bind the exact compiled skill bytes. A separately hashed skill never satisfies the compiled Brief.",
            "skill_digest",
            compiled_digest,
            &digest,
        ));
    }
    Ok(())
}

struct ExecutionBinding {
    source_epoch: String,
    skills: Vec<StoredSkillBinding>,
    writable_paths: Vec<String>,
    execution_policy: Option<ExecutionPolicy>,
    workplace: Option<WorkplaceSpec>,
    self_check: Option<SelfCheckSpec>,
}

fn parse_execution_binding(packet: &Value) -> Result<ExecutionBinding, BridgeError> {
    let binding = packet.get("execution_binding").ok_or_else(|| {
        BridgeError::new(
            "execution_binding_missing",
            "The resolved packet has no execution_binding.",
            "Prepare the packet with execution_binding containing source_epoch, skills, and writable_paths.",
        )
    })?;
    let binding = binding
        .as_object()
        .ok_or_else(|| invalid_binding("execution_binding must be an object"))?;
    for field in binding.keys() {
        if !BINDING_FIELDS.contains(&field.as_str())
            && !OPTIONAL_BINDING_FIELDS.contains(&field.as_str())
        {
            return Err(invalid_binding(format!(
                "execution_binding has an unsupported field: {field}"
            )));
        }
    }
    for field in BINDING_FIELDS {
        if !binding.contains_key(*field) {
            return Err(invalid_binding(format!(
                "execution_binding is missing {field}"
            )));
        }
    }
    let source_epoch = binding["source_epoch"]
        .as_str()
        .filter(|value| !value.trim().is_empty() && value.len() <= 200)
        .ok_or_else(|| invalid_binding("execution_binding.source_epoch is invalid"))?
        .to_owned();
    let entries = binding["skills"]
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= MAX_BOUND_SKILLS)
        .ok_or_else(|| invalid_binding("execution_binding.skills is invalid"))?;
    let mut skills = Vec::with_capacity(entries.len());
    for entry in entries {
        let entry = entry
            .as_object()
            .ok_or_else(|| invalid_binding("execution_binding.skills entries must be objects"))?;
        if entry.len() != 2 || !entry.contains_key("relative_path") || !entry.contains_key("sha256")
        {
            return Err(invalid_binding(
                "execution_binding.skills entries need exactly relative_path and sha256",
            ));
        }
        let relative_path = entry["relative_path"]
            .as_str()
            .ok_or_else(|| invalid_binding("execution_binding.skills relative_path is invalid"))?;
        safe_relative(relative_path)?;
        let sha256 = entry["sha256"]
            .as_str()
            .filter(|value| is_sha256(value))
            .ok_or_else(|| invalid_binding("execution_binding.skills sha256 is invalid"))?;
        skills.push(StoredSkillBinding {
            relative_path: relative_path.to_owned(),
            sha256: sha256.to_owned(),
        });
    }
    let writable = binding["writable_paths"]
        .as_array()
        .filter(|items| items.len() <= MAX_WRITABLE_PATHS)
        .ok_or_else(|| invalid_binding("execution_binding.writable_paths is invalid"))?;
    let mut writable_paths = Vec::with_capacity(writable.len());
    for entry in writable {
        let path = entry
            .as_str()
            .ok_or_else(|| invalid_binding("execution_binding.writable_paths must be strings"))?;
        safe_relative(path)?;
        writable_paths.push(path.to_owned());
    }
    // A supplied null, number or unknown name is refused, never read as absent.
    let execution_policy = binding
        .get("execution_policy")
        .map(|value| {
            value
                .as_str()
                .and_then(|policy| policy.parse::<ExecutionPolicy>().ok())
                .ok_or_else(|| {
                    invalid_binding("execution_binding.execution_policy must be edit_only_v1")
                })
        })
        .transpose()?;
    let workplace = binding
        .get("workplace")
        .map(|value| {
            if execution_policy != Some(ExecutionPolicy::EditOnlyV1) {
                return Err(invalid_binding(
                    "execution_binding.workplace requires execution_policy edit_only_v1",
                ));
            }
            let skill_paths = skills
                .iter()
                .map(|skill| skill.relative_path.clone())
                .collect::<Vec<_>>();
            WorkplaceSpec::parse(value, &writable_paths, &skill_paths)
                .map_err(|cause| invalid_binding(format!("execution_binding.workplace {cause}")))
        })
        .transpose()?;
    let protected_read_paths = workplace
        .as_ref()
        .map(|spec| spec.protected_read_paths.as_slice())
        .unwrap_or_default();
    let self_check = binding
        .get("self_check")
        .map(|value| {
            SelfCheckSpec::parse(value, protected_read_paths)
                .map_err(|cause| invalid_binding(format!("execution_binding.self_check {cause}")))
        })
        .transpose()?;
    if self_check
        .as_ref()
        .is_some_and(|spec| spec.correction == Correction::AutoOnce)
    {
        return Err(BridgeError::new(
            "self_check_auto_correction_not_implemented",
            "execution_binding.self_check requests correction auto_once, which this bridge does not implement yet.",
            "Prepare the packet with self_check.correction none; Root owns any correction turn. Nothing was sent to the model.",
        ));
    }
    Ok(ExecutionBinding {
        source_epoch,
        skills,
        writable_paths,
        execution_policy,
        workplace,
        self_check,
    })
}

fn safe_relative(value: &str) -> Result<PathBuf, BridgeError> {
    let candidate = Path::new(value);
    let usable = !value.trim().is_empty()
        && value.len() <= MAX_RELATIVE_PATH_CHARS
        && candidate.is_relative()
        && candidate
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    if usable {
        return Ok(candidate.to_path_buf());
    }
    Err(BridgeError::new(
        "phase_path_unsafe",
        format!("Bound path {value} is not a plain relative path inside the snapshot."),
        "Bind relative paths without traversal, absolute roots, or empty segments.",
    ))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn text(value: &Value, field: &str) -> Result<String, BridgeError> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid_binding(format!("PreparedDelegation is missing {field}")))
}

fn invalid_binding(message: impl Into<String>) -> BridgeError {
    BridgeError::new(
        "execution_binding_invalid",
        message,
        "Prepare the packet again with a complete execution_binding. The bridge never repairs a binding.",
    )
}

fn binding_error(
    code: &str,
    message: impl Into<String>,
    next_action: impl Into<String>,
    field: &str,
    expected: &str,
    actual: &str,
) -> BridgeError {
    BridgeError::with_detail_values(
        code,
        message,
        next_action,
        [
            ("field", Value::String(field.to_owned())),
            ("expected", Value::String(expected.to_owned())),
            ("actual", Value::String(actual.to_owned())),
        ],
    )
}

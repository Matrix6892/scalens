//! Pure route selection and fallback policy.
//!
//! Two policies live here and neither one launches a model, consumes
//! credentials, or authorizes automatic replay:
//!
//! * [`select`] chooses the quality-appropriate identity for a fresh unit of
//!   work.  It is the only place that decides which model family and
//!   reasoning effort a work class deserves, and it never trades quality for
//!   price.  The model it names is the latest of that family in the
//!   [`crate::models`] registry.
//! * [`decide`] evaluates an already-recorded failure and may propose one
//!   single-axis fallback inside a declared group.
//!
//! Both policies refuse a retired identity for a new attempt.  Historical
//! records keep parsing, but no retired identity is dispatchable again.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::models;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct RoutingError(String);

pub type Result<T> = std::result::Result<T, RoutingError>;

fn error(message: impl Into<String>) -> RoutingError {
    RoutingError(message.into())
}

// ---------------------------------------------------------------------------
// Selection policy
// ---------------------------------------------------------------------------
//
// Every identity below names a model family, never a version.  The exact ID a
// selection reports is the family latest in the [`crate::models`] registry,
// and a runner resolves the host's latest again at dispatch.

/// Root orchestrates and accepts on the latest of this family.
pub const ROOT_FAMILY: &str = models::ASTRA;
pub const ROOT_REASONING: &str = "high";
/// Substantive delegated work.
pub const OPUS_FAMILY: &str = models::OPUS;
/// The exact DeepSeek beta Flash, which expired on 2026-09-10 and never
/// qualified for production.  Historical receipts, ledger records and route
/// ids that name it stay readable and the DeepSeek history parser still names
/// it; the registry retires it, so any new dispatch naming it is refused.
pub const EXACT_BETA_ROUTE_ID: &str = "dsh-flash-beta-native";
pub const EXACT_BETA_MODEL: &str = "deepseek-v4.1-flash-expires-on-0910";
pub const OPUS_SUBSTANTIVE_REASONING: &str = "high";
/// Money, recovery and complex code.  This effort is never reduced for price.
pub const OPUS_CONSEQUENTIAL_REASONING: &str = "xhigh";
/// The qualified cheap default.  `max` is explicit and applies only to it and to
/// the explicitly requested Flash reviewers below.
pub const LUNA_ROUTE_ID: &str = "codex-luna-max";
pub const LUNA_FAMILY: &str = models::LUNA;
pub const CHEAP_REASONING: &str = "max";

/// Exactly the cheap identities a simple objectively checked packet may use,
/// as (route id, model family).  A cheap offer that does not match one of
/// these pairs is rejected by selection. Matching does not grant qualification
/// or dispatch authority.
pub const CHEAP_ROUTE_IDENTITIES: [(&str, &str); 2] =
    [(LUNA_ROUTE_ID, LUNA_FAMILY), ("codex-sol-low", models::SOL)];

pub fn checked_effort(route_id: &str) -> Option<&'static str> {
    match route_id {
        LUNA_ROUTE_ID => Some(CHEAP_REASONING),
        "codex-sol-low" => Some("low"),
        _ => None,
    }
}

/// The selectable non-default Luna reviewer, read-only, at `high`.
pub const REVIEW_LUNA_ROUTE_ID: &str = "codex-luna-6-review-high";
pub const REVIEW_LUNA_FAMILY: &str = models::LUNA;
pub const REVIEW_LUNA_REASONING: &str = "high";
/// The default read-only Luna reviewer at the cheap tier's `max` effort.
pub const REVIEW_LUNA_MAX_ROUTE_ID: &str = "codex-luna-review-max";
/// The two opencode-go Flash reviewers a caller may request explicitly.
pub const REVIEW_DEEPSEEK_ROUTE_ID: &str = "opencode-go-deepseek-flash-review-max";
pub const REVIEW_DEEPSEEK_FAMILY: &str = models::DEEPSEEK_FLASH;
pub const REVIEW_GLM_ROUTE_ID: &str = "opencode-go-glm-flash-review-max";
pub const REVIEW_GLM_FAMILY: &str = models::GLM_FLASH;
pub const REVIEW_FLASH_REASONING: &str = "max";
/// The explicitly requested Xiaomi reviewer on OpenCode Go.
pub const REVIEW_MIMO_ROUTE_ID: &str = "opencode-go-mimo-review-high";
pub const REVIEW_MIMO_FAMILY: &str = models::MIMO;
pub const REVIEW_MIMO_REASONING: &str = "high";
/// The public-input-only tertiary route.
pub const TERTIARY_FAMILY: &str = models::MUSE;
pub const TERTIARY_REASONING: &str = "xhigh";

/// The existing explicit reviewer identities as (route id, model family,
/// effort). The new default Luna max route is checked separately by
/// [`reviewer_identity`], so older catalog fixtures without it stay readable.
/// Every listed route binds a read-only capability profile.
pub const REVIEWER_ROUTE_IDENTITIES: [(&str, &str, &str); 5] = [
    ("codex-sol-review-high", models::SOL, "high"),
    (
        REVIEW_LUNA_ROUTE_ID,
        REVIEW_LUNA_FAMILY,
        REVIEW_LUNA_REASONING,
    ),
    (
        REVIEW_DEEPSEEK_ROUTE_ID,
        REVIEW_DEEPSEEK_FAMILY,
        REVIEW_FLASH_REASONING,
    ),
    (
        REVIEW_GLM_ROUTE_ID,
        REVIEW_GLM_FAMILY,
        REVIEW_FLASH_REASONING,
    ),
    (
        REVIEW_MIMO_ROUTE_ID,
        REVIEW_MIMO_FAMILY,
        REVIEW_MIMO_REASONING,
    ),
];

/// Explicit reviewer routes a manifest may omit; when present they are bound
/// like every other reviewer identity.
pub const OPTIONAL_REVIEWER_ROUTE_IDS: [&str; 2] = [REVIEW_MIMO_ROUTE_ID, "codex-sol-review-high"];

/// The (model family, effort) a reviewer route id is bound to, if it is one.
pub fn reviewer_identity(route_id: &str) -> Option<(&'static str, &'static str)> {
    if route_id == REVIEW_LUNA_MAX_ROUTE_ID {
        return Some((REVIEW_LUNA_FAMILY, CHEAP_REASONING));
    }
    REVIEWER_ROUTE_IDENTITIES
        .iter()
        .find(|(id, _, _)| *id == route_id)
        .map(|(_, family, reasoning)| (*family, *reasoning))
}

/// Identities that stay readable in historical records but are refused for
/// any new dispatch.  The rules are registry data, plus one historical guard:
/// the registry lists the exact Ox Alpha IDs, and any other identity naming
/// Ox Alpha stays refused as it was before the registry existed.
pub fn retired_model_identity(model: &str) -> Option<&'static str> {
    models::retirement(model).or_else(|| {
        model
            .contains(OX_ALPHA)
            .then_some("ox_alpha_family_is_retired")
    })
}

/// Historical: every identity containing this is retired Ox Alpha.
const OX_ALPHA: &str = "ox-alpha";

/// Whether an offered model names `family`: the family name itself or a
/// non-retired exact ID of that family.
fn offers_family(registry: &models::Registry, model: &str, family: &str) -> bool {
    registry.family(family).is_some() && (model == family || registry.accepts(family, model))
}

/// Fail closed for a new dispatch that names a retired identity.
pub fn assert_dispatchable_model(model: &str) -> Result<()> {
    match retired_model_identity(model) {
        Some(reason) => Err(error(format!(
            "model {model} is not dispatchable: {reason}"
        ))),
        None => Ok(()),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkClass {
    /// Planning, decomposition, integration and acceptance.
    Orchestration,
    /// Substantial delegated implementation or analysis.
    Substantive,
    /// Money, pricing, billing or trading consequences.
    Financial,
    /// Recovery from a failed, ambiguous or partially applied effect.
    Recovery,
    /// Complex code whose defects are expensive to detect.
    ComplexCode,
    /// Deterministic work a program performs without a model.
    Mechanical,
    /// Small work whose result is objectively checkable by the caller.
    SimpleChecked,
    /// A read-only second opinion whose findings Root verifies.  It never
    /// writes and never selects Opus by default.
    IndependentReview,
}

impl WorkClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Orchestration => "orchestration",
            Self::Substantive => "substantive",
            Self::Financial => "financial",
            Self::Recovery => "recovery",
            Self::ComplexCode => "complex_code",
            Self::Mechanical => "mechanical",
            Self::SimpleChecked => "simple_checked",
            Self::IndependentReview => "independent_review",
        }
    }

    /// Parse the exact class name.  There is no default and no catch-all.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "orchestration" => Ok(Self::Orchestration),
            "substantive" => Ok(Self::Substantive),
            "financial" => Ok(Self::Financial),
            "recovery" => Ok(Self::Recovery),
            "complex_code" => Ok(Self::ComplexCode),
            "mechanical" => Ok(Self::Mechanical),
            "simple_checked" => Ok(Self::SimpleChecked),
            "independent_review" => Ok(Self::IndependentReview),
            other => Err(error(format!("unsupported work class: {other}"))),
        }
    }

    /// Classes whose quality must never be lowered to reach a lower price.
    pub const fn is_consequential(self) -> bool {
        matches!(self, Self::Financial | Self::Recovery | Self::ComplexCode)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Executor {
    /// Root itself, on the acceptance identity.
    Root,
    /// Deterministic Rust in this repository, with no model call.
    RootRust,
    /// A delegated Opus Worker.
    Opus,
    /// A read-only Codex Luna Worker: the qualified cheap route or the default
    /// independent reviewer.
    Luna,
    /// Native Codex Sol, under the existing Codex runner's containment.
    Sol,
    /// A read-only Flash reviewer on OpenCode through opencode-go.
    OpencodeFlash,
}

impl Executor {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::RootRust => "root-rust",
            Self::Opus => "opus",
            Self::Luna => "luna",
            Self::Sol => "sol",
            Self::OpencodeFlash => "opencode-flash",
        }
    }
}

/// The quality level the selection must not fall below.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityFloor {
    Orchestration,
    Consequential,
    Substantive,
    Mechanical,
    SimpleChecked,
    /// Read-only findings that stay hypotheses until Root verifies them.
    ReadOnlyReview,
}

/// A cheap candidate produced by a provider-specific admission policy.
///
/// The selection policy never computes a price by itself.  It consumes an
/// already-explained offer and records why the offer was or was not used.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CheapRouteOffer {
    pub route_id: String,
    pub model: String,
    pub reasoning: String,
    pub preferred: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SelectionRequest {
    pub work_class: WorkClass,
    pub cheap_route: Option<CheapRouteOffer>,
    /// Peer review is added only for a stated, untested threat.
    pub stated_untested_threat: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RejectedCandidate {
    pub route_id: String,
    pub model: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Selection {
    pub work_class: WorkClass,
    pub executor: Executor,
    pub route_id: Option<String>,
    pub model: Option<String>,
    pub reasoning: Option<String>,
    pub quality_floor: QualityFloor,
    pub peer_review_required: bool,
    pub reason: &'static str,
    pub rejected: Vec<RejectedCandidate>,
}

/// Choose the identity for one fresh unit of work.
///
/// Inputs: a work class, an optional already-explained cheap offer and whether
/// the packet states an untested threat.  Output: one identity whose model is
/// the registry latest of its family, with a machine-readable reason.
/// Invariant: a consequential class always resolves to Opus at `xhigh`,
/// whatever the cheap offer says, and an independent review always resolves
/// to a read-only reviewer identity. An offer matches an
/// identity when it names the route, the effort and either the family or a
/// non-retired exact ID of it.  Error mode: an offer that is not one of
/// [`CHEAP_ROUTE_IDENTITIES`] at its exact checked effort (or, for a review, one of the reviewer
/// identities) is recorded as rejected and the class default is used instead;
/// an offer naming the retired exact beta is rejected as
/// `exact_beta_flash_is_retired`.
pub fn select(request: &SelectionRequest) -> Selection {
    let manifest: Value = serde_json::from_str(models::SHIPPED_MANIFEST).expect("shipped manifest");
    select_with_manifest(&manifest, request).expect("shipped selection policy")
}

/// Preview an on-disk policy without activation, dispatch or qualification.
/// A rebuilt runtime's cycle uses the same shipped policy via `select`.
pub fn select_with_manifest(manifest: &Value, request: &SelectionRequest) -> Result<Selection> {
    let explicit_offer = request.cheap_route.is_some();
    let registry =
        models::Registry::from_manifest(manifest).map_err(|cause| error(cause.to_string()))?;
    if request.work_class == WorkClass::SimpleChecked
        && request.cheap_route.is_none()
        && (manifest["workerRoutePolicy"]["cheapPrimaryRoute"].is_null()
            || manifest["workerRoutePolicy"]["cheapPrimaryRoute"]
                == manifest["workerRoutePolicy"]["opusSubstantiveRoute"])
    {
        let mut selection = select_legacy(
            &registry,
            &SelectionRequest {
                work_class: WorkClass::Substantive,
                cheap_route: None,
                stated_untested_threat: request.stated_untested_threat,
            },
        );
        selection.work_class = WorkClass::SimpleChecked;
        selection.quality_floor = QualityFloor::SimpleChecked;
        selection.reason = "checked_task_uses_substantive_primary";
        selection.model = Some(
            registry
                .family(models::OPUS)
                .ok_or_else(|| error("selected model family is unknown"))?
                .latest()
                .to_owned(),
        );
        return Ok(selection);
    }
    let mut request = request.clone();
    if request.cheap_route.is_none() {
        let field = match request.work_class {
            WorkClass::SimpleChecked => Some("cheapPrimaryRoute"),
            WorkClass::IndependentReview => Some("reviewDefaultRoute"),
            _ => None,
        };
        if let Some(route_id) =
            field.and_then(|field| manifest["workerRoutePolicy"][field].as_str())
        {
            let route = &manifest["routes"][route_id];
            let target = &manifest["modelTargets"][route["modelTargetId"]
                .as_str()
                .ok_or_else(|| error("policy route target is missing"))?];
            let family = target["family"]
                .as_str()
                .ok_or_else(|| error("policy family is missing"))?;
            request.cheap_route = Some(CheapRouteOffer {
                route_id: route_id.to_owned(),
                model: family.to_owned(),
                reasoning: target["reasoning"]
                    .as_str()
                    .ok_or_else(|| error("policy effort is missing"))?
                    .to_owned(),
                preferred: true,
                reason: "manifest_policy".to_owned(),
            });
        }
    }
    let mut selection = select_legacy(&registry, &request);
    if explicit_offer
        && !selection.rejected.is_empty()
        && matches!(
            request.work_class,
            WorkClass::SimpleChecked | WorkClass::IndependentReview
        )
    {
        // Re-evaluate only the configured default, never an executable retry.
        // Clearing the offer makes this at most one extra policy evaluation.
        let mut fallback = select_with_manifest(
            manifest,
            &SelectionRequest {
                cheap_route: None,
                ..request
            },
        )?;
        fallback.rejected.extend(selection.rejected);
        return Ok(fallback);
    }
    let family_name = if let Some(route_id) = selection.route_id.as_deref() {
        let target_id = manifest["routes"][route_id]["modelTargetId"]
            .as_str()
            .ok_or_else(|| error(format!("selected route {route_id} is missing")))?;
        Some(
            manifest["modelTargets"][target_id]["family"]
                .as_str()
                .ok_or_else(|| error("selected route family is missing"))?,
        )
    } else {
        match selection.executor {
            Executor::Root => Some(ROOT_FAMILY),
            Executor::Opus => Some(OPUS_FAMILY),
            _ => None,
        }
    };
    if let Some(family_name) = family_name {
        let family = registry
            .family(family_name)
            .ok_or_else(|| error("selected model family is unknown"))?;
        selection.model = Some(family.latest().to_owned());
    }
    Ok(selection)
}

/// Unknown author or laboratory never proves an independent review.
pub fn reviewer_independence(
    manifest: &Value,
    selection: &Selection,
    author: Option<&str>,
) -> Result<&'static str> {
    let Some(author) = author else {
        return Ok("unknown_author");
    };
    let registry =
        models::Registry::from_manifest(manifest).map_err(|cause| error(cause.to_string()))?;
    let author = registry
        .family(author)
        .ok_or_else(|| error("review author family is unknown"))?;
    let route_id = selection
        .route_id
        .as_deref()
        .ok_or_else(|| error("review route is missing"))?;
    let target = manifest["routes"][route_id]["modelTargetId"]
        .as_str()
        .ok_or_else(|| error("review target is missing"))?;
    let reviewer = manifest["modelTargets"][target]["family"]
        .as_str()
        .and_then(|name| registry.family(name))
        .ok_or_else(|| error("review family is unknown"))?;
    if author.name() == reviewer.name() {
        return Err(error("reviewer must differ from author family"));
    }
    match (author.laboratory(), reviewer.laboratory()) {
        (Some(a), Some(b)) if a == b => Err(error("reviewer must differ from author laboratory")),
        (Some(_), Some(_)) => Ok("different_family_and_laboratory"),
        _ => Ok("unknown_laboratory"),
    }
}

fn select_legacy(registry: &models::Registry, request: &SelectionRequest) -> Selection {
    let peer_review_required = request.stated_untested_threat;
    let mut rejected = Vec::new();
    if let Some(offer) = &request.cheap_route
        && !matches!(
            request.work_class,
            WorkClass::SimpleChecked | WorkClass::IndependentReview
        )
    {
        rejected.push(RejectedCandidate {
            route_id: offer.route_id.clone(),
            model: offer.model.clone(),
            reason: if request.work_class.is_consequential() {
                "financial_quality_is_never_lowered_for_price".to_owned()
            } else {
                "work_class_is_not_objectively_checkable".to_owned()
            },
        });
    }
    let (executor, route_id, model, reasoning, quality_floor, reason) = match request.work_class {
        WorkClass::Orchestration => (
            Executor::Root,
            None,
            Some(models::latest(ROOT_FAMILY)),
            Some(ROOT_REASONING),
            QualityFloor::Orchestration,
            "root_owns_orchestration_and_acceptance",
        ),
        WorkClass::Substantive => (
            Executor::Opus,
            None,
            Some(models::latest(OPUS_FAMILY)),
            Some(OPUS_SUBSTANTIVE_REASONING),
            QualityFloor::Substantive,
            "substantive_work_uses_opus_high",
        ),
        WorkClass::Financial | WorkClass::Recovery | WorkClass::ComplexCode => (
            Executor::Opus,
            None,
            Some(models::latest(OPUS_FAMILY)),
            Some(OPUS_CONSEQUENTIAL_REASONING),
            QualityFloor::Consequential,
            "money_recovery_and_complex_code_use_opus_xhigh",
        ),
        WorkClass::Mechanical => (
            Executor::RootRust,
            None,
            None,
            None,
            QualityFloor::Mechanical,
            "mechanical_work_runs_as_deterministic_rust",
        ),
        WorkClass::SimpleChecked => {
            record_cheap_offer(registry, request.cheap_route.as_ref(), &mut rejected);
            if let Some(offer) = request.cheap_route.as_ref()
                && offer.preferred
                && offer.route_id == "codex-sol-low"
                && offers_family(registry, &offer.model, models::SOL)
                && offer.reasoning == "low"
            {
                return Selection {
                    work_class: request.work_class,
                    executor: Executor::Sol,
                    route_id: Some(offer.route_id.clone()),
                    model: Some(models::latest(models::SOL).to_owned()),
                    reasoning: Some("low".to_owned()),
                    quality_floor: QualityFloor::SimpleChecked,
                    peer_review_required,
                    reason: "requested_bounded_sol_low_candidate",
                    rejected,
                };
            }
            (
                Executor::Luna,
                Some(LUNA_ROUTE_ID),
                Some(models::latest(LUNA_FAMILY)),
                Some(CHEAP_REASONING),
                QualityFloor::SimpleChecked,
                "qualified_luna_is_the_cheap_default",
            )
        }
        WorkClass::IndependentReview => {
            let reviewer = review_selection(registry, request.cheap_route.as_ref(), &mut rejected);
            (
                reviewer.0,
                Some(reviewer.1),
                Some(reviewer.2),
                Some(reviewer.3),
                QualityFloor::ReadOnlyReview,
                reviewer.4,
            )
        }
    };
    Selection {
        work_class: request.work_class,
        executor,
        route_id: route_id.map(str::to_owned),
        model: model.map(str::to_owned),
        reasoning: reasoning.map(str::to_owned),
        quality_floor,
        peer_review_required,
        reason,
        rejected,
    }
}

/// Record an exact cheap offer against this policy's own family registry.
/// A candidate suggestion does not grant qualification or dispatch authority.
fn record_cheap_offer(
    registry: &models::Registry,
    offer: Option<&CheapRouteOffer>,
    rejected: &mut Vec<RejectedCandidate>,
) {
    let Some(offer) = offer else {
        return;
    };
    let reason = if offer.route_id == EXACT_BETA_ROUTE_ID || offer.model == EXACT_BETA_MODEL {
        "exact_beta_flash_is_retired".to_owned()
    } else if !offer.preferred {
        offer.reason.clone()
    } else if CHEAP_ROUTE_IDENTITIES.iter().any(|(route_id, family)| {
        *route_id == offer.route_id && offers_family(registry, &offer.model, family)
    }) && checked_effort(&offer.route_id) == Some(offer.reasoning.as_str())
        && registry.retirement(&offer.model).is_none()
    {
        return;
    } else {
        "cheap_route_identity_is_not_exact".to_owned()
    };
    rejected.push(RejectedCandidate {
        route_id: offer.route_id.clone(),
        model: offer.model.clone(),
        reason,
    });
}

/// Resolve an exact reviewer offer, otherwise use Luna at `max`.
/// No branch here can name Opus or a writer.
fn review_selection(
    registry: &models::Registry,
    offer: Option<&CheapRouteOffer>,
    rejected: &mut Vec<RejectedCandidate>,
) -> (
    Executor,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    let luna = (
        Executor::Luna,
        REVIEW_LUNA_MAX_ROUTE_ID,
        models::latest(REVIEW_LUNA_FAMILY),
        CHEAP_REASONING,
        "read_only_luna_is_the_default_reviewer",
    );
    let Some(offer) = offer else {
        return luna;
    };
    if !offer.preferred {
        rejected.push(RejectedCandidate {
            route_id: offer.route_id.clone(),
            model: offer.model.clone(),
            reason: offer.reason.clone(),
        });
        return luna;
    }
    if offer.route_id == REVIEW_LUNA_MAX_ROUTE_ID
        && offers_family(registry, &offer.model, REVIEW_LUNA_FAMILY)
        && offer.reasoning == CHEAP_REASONING
    {
        return luna;
    }
    let Some(&(route_id, family, reasoning)) =
        REVIEWER_ROUTE_IDENTITIES
            .iter()
            .find(|(route_id, family, reasoning)| {
                *route_id == offer.route_id
                    && offers_family(registry, &offer.model, family)
                    && *reasoning == offer.reasoning
            })
    else {
        rejected.push(RejectedCandidate {
            route_id: offer.route_id.clone(),
            model: offer.model.clone(),
            reason: "reviewer_identity_is_not_exact".to_owned(),
        });
        return luna;
    };
    if route_id == REVIEW_LUNA_ROUTE_ID {
        return (
            Executor::Luna,
            route_id,
            models::latest(family),
            reasoning,
            "requested_exact_read_only_luna_reviewer",
        );
    }
    if family == models::SOL {
        return (
            Executor::Sol,
            route_id,
            models::latest(family),
            reasoning,
            "requested_read_only_sol_reviewer",
        );
    }
    (
        Executor::OpencodeFlash,
        route_id,
        models::latest(family),
        reasoning,
        if family == REVIEW_MIMO_FAMILY {
            "requested_exact_read_only_mimo_reviewer"
        } else {
            "requested_exact_read_only_flash_reviewer"
        },
    )
}

// ---------------------------------------------------------------------------
// Recorded-failure fallback policy
// ---------------------------------------------------------------------------

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| error(format!("{label} must be an object")))
}

fn exact(map: &Map<String, Value>, fields: &[&str], label: &str) -> Result<()> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = fields.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(error(format!("{label} has unknown or missing fields")));
    }
    Ok(())
}

fn text(value: &Value, label: &str) -> Result<String> {
    let Some(value) = value.as_str() else {
        return Err(error(format!(
            "{label} must be a normalized non-empty string"
        )));
    };
    if value.trim().is_empty() || value != value.trim() || value.chars().any(char::is_control) {
        return Err(error(format!(
            "{label} must be a normalized non-empty string"
        )));
    }
    Ok(value.to_owned())
}

fn digest(value: &Value, label: &str) -> Result<String> {
    let value = text(value, label)?;
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(error(format!("{label} must be a lowercase SHA-256 digest")));
    }
    Ok(value)
}

fn time(value: &Value, label: &str) -> Result<DateTime<Utc>> {
    let value = text(value, label)?;
    DateTime::parse_from_rfc3339(&value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|_| error(format!("{label} must be an ISO-8601 timestamp")))
}

struct Group<'a> {
    routes: &'a Map<String, Value>,
    route_ids: Vec<String>,
    /// Resolved model identity per route, used to refuse a retired family.
    models: BTreeMap<String, String>,
    axes: Vec<String>,
    preference: Vec<String>,
    threshold: u64,
    freshness: i64,
    canaries: Vec<String>,
}

fn group<'a>(manifest: &'a Value, group_id: &str) -> Result<Group<'a>> {
    if manifest.get("schemaVersion").and_then(Value::as_u64) != Some(2) {
        return Err(error("manifest schemaVersion must be 2"));
    }
    let group = manifest
        .get("fallbackGroups")
        .and_then(Value::as_object)
        .and_then(|groups| groups.get(group_id))
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("unknown fallback group or routes: {group_id}")))?;
    let routes = manifest
        .get("routes")
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("unknown fallback group or routes: {group_id}")))?;
    let targets = manifest
        .get("modelTargets")
        .and_then(Value::as_object)
        .ok_or_else(|| error("manifest modelTargets are missing"))?;
    exact(
        group,
        &[
            "routeIds",
            "axes",
            "axisPreference",
            "zeroDeliveryCircuitThreshold",
            "canaryFreshnessSeconds",
            "requiredCanaries",
        ],
        "fallback group",
    )?;
    let list = |field: &str, minimum: usize, label: &str| -> Result<Vec<String>> {
        let values = group[field]
            .as_array()
            .filter(|values| values.len() >= minimum)
            .ok_or_else(|| error(format!("{label} must be a unique list")))?;
        let values = values
            .iter()
            .map(|value| text(value, "fallback group value"))
            .collect::<Result<Vec<_>>>()?;
        if values.iter().collect::<BTreeSet<_>>().len() != values.len() {
            return Err(error(format!("{label} must be a unique list")));
        }
        Ok(values)
    };
    let route_ids = list("routeIds", 2, "fallback group routeIds")?;
    let axes = list("axes", 2, "fallback group axes")?;
    let preference = list("axisPreference", 1, "fallback group axisPreference")?;
    if preference.iter().collect::<BTreeSet<_>>() != axes.iter().collect::<BTreeSet<_>>() {
        return Err(error("fallback group axisPreference must order every axis"));
    }
    let threshold = group["zeroDeliveryCircuitThreshold"]
        .as_u64()
        .filter(|value| *value >= 2)
        .ok_or_else(|| error("zeroDeliveryCircuitThreshold must be at least 2"))?;
    let freshness = group["canaryFreshnessSeconds"]
        .as_i64()
        .filter(|value| *value > 0)
        .ok_or_else(|| error("canaryFreshnessSeconds must be positive"))?;
    let canaries = list("requiredCanaries", 1, "requiredCanaries")?;
    let mut coordinates = BTreeSet::new();
    let mut models = BTreeMap::new();
    for route_id in &route_ids {
        let route = routes
            .get(route_id)
            .and_then(Value::as_object)
            .ok_or_else(|| error(format!("fallback route is incomplete: {route_id}")))?;
        let fallback = route
            .get("fallback")
            .and_then(Value::as_object)
            .ok_or_else(|| error(format!("fallback route is incomplete: {route_id}")))?;
        exact(
            fallback,
            &["groupId", "axes"],
            &format!("route {route_id} fallback"),
        )?;
        if fallback["groupId"] != group_id {
            return Err(error(format!(
                "route {route_id} belongs to another fallback group"
            )));
        }
        let route_axes = fallback["axes"].as_object().ok_or_else(|| {
            error(format!(
                "route {route_id} does not bind every fallback axis"
            ))
        })?;
        if route_axes.keys().collect::<BTreeSet<_>>() != axes.iter().collect::<BTreeSet<_>>() {
            return Err(error(format!(
                "route {route_id} does not bind every fallback axis"
            )));
        }
        let values = axes
            .iter()
            .map(|axis| text(&route_axes[axis], &format!("route {route_id} axis {axis}")))
            .collect::<Result<Vec<_>>>()?;
        if !coordinates.insert(values) {
            return Err(error("fallback routes contain duplicate axis coordinates"));
        }
        if !matches!(
            route["status"].as_str(),
            Some("proven" | "declared_unproven")
        ) {
            return Err(error(format!("route {route_id} has an invalid status")));
        }
        let target_id = text(&route["modelTargetId"], &format!("route {route_id} target"))?;
        let model = targets
            .get(&target_id)
            .and_then(|target| target.get("model"))
            .and_then(Value::as_str)
            .ok_or_else(|| error(format!("route {route_id} has an unresolved model target")))?;
        models.insert(route_id.clone(), model.to_owned());
    }
    Ok(Group {
        routes,
        route_ids,
        models,
        axes,
        preference,
        threshold,
        freshness,
        canaries,
    })
}

fn axis_delta(left: &Value, right: &Value, axes: &[String]) -> Vec<String> {
    axes.iter()
        .filter(|axis| left[*axis] != right[*axis])
        .cloned()
        .collect()
}

fn route_health(
    value: &Value,
    group: &Group<'_>,
    now: DateTime<Utc>,
    label: &str,
) -> Result<(bool, &'static str)> {
    let health = object(value, label)?;
    exact(
        health,
        &["circuit", "consecutive_zero_delivery", "canaries"],
        label,
    )?;
    if !matches!(health["circuit"].as_str(), Some("closed" | "open")) {
        return Err(error(format!("{label}.circuit must be closed or open")));
    }
    let count = health["consecutive_zero_delivery"]
        .as_u64()
        .ok_or_else(|| {
            error(format!(
                "{label}.consecutive_zero_delivery must be non-negative"
            ))
        })?;
    let canaries = health["canaries"].as_object().ok_or_else(|| {
        error(format!(
            "{label}.canaries must cover requiredCanaries exactly"
        ))
    })?;
    if canaries.keys().collect::<BTreeSet<_>>() != group.canaries.iter().collect::<BTreeSet<_>>() {
        return Err(error(format!(
            "{label}.canaries must cover requiredCanaries exactly"
        )));
    }
    let mut fresh = true;
    for name in &group.canaries {
        let Some(observed) = canaries[name].as_str() else {
            fresh = false;
            continue;
        };
        let observed = time(
            &Value::String(observed.to_owned()),
            &format!("{label}.canaries.{name}"),
        )?;
        let age = (now - observed).num_seconds();
        if age < 0 {
            return Err(error(format!("{label}.canaries.{name} is in the future")));
        }
        fresh &= age <= group.freshness;
    }
    let blocked = health["circuit"] == "open" || count >= group.threshold;
    if blocked && !fresh {
        Ok((false, "circuit_open_without_fresh_canaries"))
    } else if blocked {
        Ok((true, "requalified_by_fresh_canaries"))
    } else {
        Ok((true, "healthy"))
    }
}

fn decision(
    request: &Value,
    action: &str,
    reason: &str,
    next_route_id: Option<&str>,
    changed_axis: Option<&str>,
    evaluations: Vec<Value>,
) -> Value {
    json!({
        "schema_version": 1,
        "decision": action,
        "reason": reason,
        "current_route_id": request["current_route_id"],
        "next_route_id": next_route_id,
        "changed_axis": changed_axis,
        "fresh_session_required": matches!(action, "fallback" | "rebrief"),
        "fresh_brief_required": matches!(action, "fallback" | "rebrief"),
        "selector_required": matches!(action, "fallback" | "rebrief"),
        "automatic_launch_authorized": false,
        "attempt_receipt_digest": request["failure"]["attempt_receipt_digest"],
        "ledger_record_digest": request["failure"]["ledger_record_digest"],
        "candidate_evaluations": evaluations,
    })
}

pub fn decide(manifest: &Value, request: &Value) -> Result<Value> {
    let request_map = object(request, "fallback request")?;
    exact(
        request_map,
        &[
            "schema_version",
            "group_id",
            "primary_route_id",
            "current_route_id",
            "attempted_route_ids",
            "remaining_attempts",
            "failure",
            "route_health",
            "now",
        ],
        "fallback request",
    )?;
    if request["schema_version"].as_u64() != Some(1) {
        return Err(error("fallback request schema_version is unsupported"));
    }
    let group_id = text(&request["group_id"], "group_id")?;
    let group = group(manifest, &group_id)?;
    let now = time(&request["now"], "now")?;
    let primary = text(&request["primary_route_id"], "primary_route_id")?;
    let current = text(&request["current_route_id"], "current_route_id")?;
    let attempted = request["attempted_route_ids"]
        .as_array()
        .filter(|values| !values.is_empty())
        .ok_or_else(|| error("attempted_route_ids must be a unique non-empty list"))?
        .iter()
        .map(|value| text(value, "attempted route id"))
        .collect::<Result<Vec<_>>>()?;
    if attempted.iter().collect::<BTreeSet<_>>().len() != attempted.len() {
        return Err(error("attempted_route_ids must be a unique non-empty list"));
    }
    if attempted
        .iter()
        .any(|route| !group.route_ids.contains(route))
    {
        return Err(error("attempted route is outside fallback group"));
    }
    if !group.route_ids.contains(&primary) || !group.route_ids.contains(&current) {
        return Err(error("primary/current route is outside fallback group"));
    }
    if attempted.first() != Some(&primary) || attempted.last() != Some(&current) {
        return Err(error(
            "attempted routes must start at primary and end at current",
        ));
    }
    if attempted.iter().any(|route_id| {
        group.routes[route_id]["status"] != "proven"
            || group.routes[route_id]
                .get("selectionEnabled")
                .and_then(Value::as_bool)
                == Some(false)
    }) {
        return Err(error(
            "attempted routes must have been proven before dispatch",
        ));
    }
    if let Some(route_id) = attempted
        .iter()
        .find(|route_id| retired_model_identity(&group.models[*route_id]).is_some())
    {
        return Err(error(format!(
            "attempted route {route_id} uses a retired model identity"
        )));
    }
    for pair in attempted.windows(2) {
        let delta = axis_delta(
            &group.routes[&pair[0]]["fallback"]["axes"],
            &group.routes[&pair[1]]["fallback"]["axes"],
            &group.axes,
        );
        if delta.len() != 1 {
            return Err(error("each recorded fallback must change exactly one axis"));
        }
    }
    let remaining = request["remaining_attempts"]
        .as_u64()
        .ok_or_else(|| error("remaining_attempts must be non-negative"))?;
    let failure = object(&request["failure"], "failure")?;
    exact(
        failure,
        &[
            "classification",
            "phase",
            "durable_output_bytes",
            "effect_state",
            "attempt_receipt_digest",
            "ledger_record_digest",
        ],
        "failure",
    )?;
    let classification = text(&failure["classification"], "failure.classification")?;
    if !matches!(
        failure["phase"].as_str(),
        Some("pre_effect" | "post_launch")
    ) {
        return Err(error("failure.phase is invalid"));
    }
    let output = failure["durable_output_bytes"]
        .as_u64()
        .ok_or_else(|| error("failure.durable_output_bytes must be non-negative"))?;
    if !matches!(
        failure["effect_state"].as_str(),
        Some("none_proven" | "unknown" | "present")
    ) {
        return Err(error("failure.effect_state is invalid"));
    }
    digest(
        &failure["attempt_receipt_digest"],
        "failure.attempt_receipt_digest",
    )?;
    digest(
        &failure["ledger_record_digest"],
        "failure.ledger_record_digest",
    )?;
    let health = object(&request["route_health"], "route_health")?;
    if health.keys().collect::<BTreeSet<_>>() != group.route_ids.iter().collect::<BTreeSet<_>>() {
        return Err(error("route_health must cover the fallback group exactly"));
    }
    let normalized_health = group
        .route_ids
        .iter()
        .map(|route_id| {
            Ok((
                route_id.clone(),
                route_health(
                    &health[route_id],
                    &group,
                    now,
                    &format!("route_health.{route_id}"),
                )?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;

    if failure["effect_state"] != "none_proven" {
        return Ok(decision(
            request,
            "stop",
            "unknown_or_present_effect_blocks_route_replay",
            None,
            None,
            vec![],
        ));
    }
    if matches!(
        classification.as_str(),
        "validator_rejection" | "missing_required_skill" | "invalid_machine_output"
    ) {
        return Ok(if remaining == 0 {
            decision(
                request,
                "stop",
                "rebrief_budget_exhausted",
                None,
                None,
                vec![],
            )
        } else {
            decision(
                request,
                "rebrief",
                "failure_requires_same_route_rebrief",
                Some(&current),
                None,
                vec![],
            )
        });
    }
    if classification == "incomplete_output" {
        return Ok(decision(
            request,
            "reslice_or_stop",
            "output_limit_is_not_route_fallback",
            None,
            None,
            vec![],
        ));
    }
    let fallback_eligible = matches!(
        classification.as_str(),
        "route_unavailable"
            | "authentication_unavailable"
            | "quota_unavailable"
            | "rate_limited"
            | "transport_no_delivery"
            | "zero_delivery"
    );
    if !fallback_eligible {
        return Ok(decision(
            request,
            "stop",
            "failure_class_is_not_fallback_eligible",
            None,
            None,
            vec![],
        ));
    }
    if output != 0 {
        return Ok(decision(
            request,
            "stop",
            "durable_output_blocks_route_replay",
            None,
            None,
            vec![],
        ));
    }
    if remaining == 0 {
        return Ok(decision(
            request,
            "stop",
            "fallback_attempt_budget_exhausted",
            None,
            None,
            vec![],
        ));
    }

    let current_axes = &group.routes[&current]["fallback"]["axes"];
    let preference = group
        .preference
        .iter()
        .enumerate()
        .map(|(index, axis)| (axis.as_str(), index))
        .collect::<BTreeMap<_, _>>();
    let mut evaluations = Vec::new();
    let mut neighbors = Vec::new();
    for (route_index, route_id) in group.route_ids.iter().enumerate() {
        if route_id == &current || attempted.contains(route_id) {
            continue;
        }
        let delta = axis_delta(
            current_axes,
            &group.routes[route_id]["fallback"]["axes"],
            &group.axes,
        );
        if delta.len() != 1 {
            evaluations.push(json!({
                "route_id": route_id,
                "changed_axis": Value::Null,
                "eligible": false,
                "reason": "would_change_multiple_axes",
            }));
            continue;
        }
        let axis = &delta[0];
        let candidate = &group.routes[route_id];
        let (eligible, reason) = if candidate["status"] != "proven" {
            (false, "route_not_proven")
        } else if candidate.get("selectionEnabled").and_then(Value::as_bool) == Some(false) {
            (false, "route_disabled")
        } else if retired_model_identity(&group.models[route_id]).is_some() {
            (false, "retired_model_identity")
        } else {
            normalized_health[route_id]
        };
        evaluations.push(json!({
            "route_id": route_id,
            "changed_axis": axis,
            "eligible": eligible,
            "reason": reason,
        }));
        if eligible {
            neighbors.push((
                preference[axis.as_str()],
                route_index,
                route_id.clone(),
                axis.clone(),
            ));
        }
    }
    neighbors.sort();
    let Some((_, _, next_route, changed_axis)) = neighbors.first() else {
        return Ok(decision(
            request,
            "stop",
            "no_proven_single_axis_fallback",
            None,
            None,
            evaluations,
        ));
    };
    Ok(decision(
        request,
        "fallback",
        "typed_zero_effect_failure_has_proven_single_axis_alternative",
        Some(next_route.as_str()),
        Some(changed_axis.as_str()),
        evaluations,
    ))
}

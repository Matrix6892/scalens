//! Native Rust adapter for the pinned DeepSeek Harness Worker.
//!
//! The old shell entry point is intentionally modelled as data first.  A
//! [`DispatchRequest`] is checked and turned into a [`CommandPlan`] before a
//! process is started.  This keeps route identity, filesystem boundaries and
//! the exact third-party command visible to callers and deterministic tests.
//!
//! This module does not call a provider by itself.  [`dispatch`] only starts
//! the already-pinned third-party Harness after all local checks pass; tests
//! can use [`preflight_static`], [`build_command`] and [`build_check_command`]
//! without starting any process.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::os::unix::fs::symlink;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use chrono::{DateTime, Datelike, Timelike, Utc};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;
use walkdir::WalkDir;

use super::{read_file, sha256, sha256_file};
use crate::routing::{self, CheapRouteOffer, EXACT_BETA_MODEL, EXACT_BETA_ROUTE_ID};
use crate::storage::{CacheBudget, cells};

/// The frozen route release used by the current DeepSeek Harness canary.
pub const HARNESS_RELEASE: &str = "dsh-v0.1.0-rc.7";
pub const HARNESS_COMMIT: &str = "99f6f02fecdb7dff40c3fbc9470f5907c29f74ca";
pub const BASE_PATCH_SHA256: &str =
    "026b1139a0ae36d7130b611c9cfc72ff8d3ce22fafefb56c7de8a2b4fc26fa69";
pub const FLASH_PATCH_SHA256: &str =
    "3e98a90c7132d4d402b7d98b27eb92e8beb60d114ca65cdc6cddb1de49b309cc";
pub const NONO_SHA256: &str = "bfbd42bf6d428a491aa0381fa0f6a06f4c5d62ada9735cb91653855510b6e7e4";
pub const NONO_VERSION: &str = "nono 0.74.0";
pub const RTK_SHA256: &str = "17d00d61a533a442c61f1be49d8a9321225557f64021d5b70fd8eb75ed8fb0be";
pub const RTK_VERSION: &str = "rtk 0.45.0";
pub const NODE_SHA256: &str = "5d9d3872911e2340a43b707962e68143de8a4e8d54628845c0c4f2de1fb7cd5c";
pub const NODE_RUNTIME_ROOT: &str = "/Users/mshkurat/.hermes/node";
pub const CANONICAL_HARNESS_ROOT: &str = "/Users/mshkurat/.dsh/harness-checkouts/dsh-v0.1.0-rc.7";
pub const DEFAULT_CELL_ROOT: &str = "/Users/mshkurat/.dsh/worker-cells";
pub const DEFAULT_SKILL_CAPSULE_ROOT: &str = "/Users/mshkurat/.dsh/worker-skill-capsules";
pub const DEEPSEEK_CREDENTIAL_SOURCE: &str = "/Users/mshkurat/repos/deepseek-harness/.env";
// Keep the qualified bytes outside Homebrew's moving `bin` symlink. The
// existing hash/version preflight still rejects a missing or replaced binary.
pub const NONO_BIN: &str = "/Users/mshkurat/.local/share/scalens/tools/nono/0.74.0/nono";
pub const RTK_BIN: &str = "/Users/mshkurat/.local/bin/rtk";
pub const PONYTAIL_SOURCE: &str = "/Users/mshkurat/.codex/skills/ponytail/SKILL.md";
pub const CURATED_SKILL_ROOT: &str = "/Users/mshkurat/.agents/skills";
pub const CREDENTIAL_ENV_NAME: &str = "DEEPSEEK_API_KEY";
pub const ALLOWED_DOMAIN: &str = "api.deepseek.com";
pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_EXECUTABLE_BYTES: u64 = 256 * 1024 * 1024;

const CORE_SKILLS: [&str; 3] = ["ponytail", "rtk-evidence", "orch-worker"];
const WORKER_PATH: &str = "/Users/mshkurat/.hermes/node/bin:/Users/mshkurat/.local/bin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";
const SOURCE_ENV_TO_SCRUB: [&str; 4] = [
    "DEEPSEEK_API_KEY",
    "OPENROUTER_API_KEY",
    "OPENCODE_API_KEY",
    "ORCH_WORKER_SECRET_CANARY",
];

/// Exact route identity.  There is deliberately no catch-all or Ox route.
///
/// Every variant is retired for a new dispatch: the three V4 variants and the
/// exact beta, which expired on 2026-09-10.  They remain so historical
/// receipts, ledger records and existing call sites keep parsing, while
/// [`Route::parse`] refuses them and [`preflight_static`] fails closed.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Route {
    #[serde(rename = "dsh-pro-native")]
    ProNative,
    #[serde(rename = "dsh-pro-code")]
    ProCode,
    #[serde(rename = "dsh-flash-native")]
    FlashNative,
    #[serde(rename = "dsh-flash-beta-native")]
    FlashBeta,
}

impl Route {
    /// Every route identity that has ever existed.
    pub const ALL: [Self; 4] = [
        Self::ProNative,
        Self::ProCode,
        Self::FlashNative,
        Self::FlashBeta,
    ];

    /// The route a new dispatch uses when its caller names none.  None is
    /// selectable today, so this fails closed with [`NoSelectableRoute`]
    /// before a request is built or a process starts.
    pub fn default_for_dispatch() -> Result<Self, NoSelectableRoute> {
        // No DSH route is selectable today. A route that returns to service
        // becomes the default only by an explicit change here, never silently.
        Err(NoSelectableRoute)
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::ProNative => "dsh-pro-native",
            Self::ProCode => "dsh-pro-code",
            Self::FlashNative => "dsh-flash-native",
            Self::FlashBeta => EXACT_BETA_ROUTE_ID,
        }
    }

    pub const fn model(self) -> &'static str {
        match self {
            Self::ProNative | Self::ProCode => "deepseek-v4-pro",
            Self::FlashNative => "deepseek-v4-flash",
            Self::FlashBeta => EXACT_BETA_MODEL,
        }
    }

    pub const fn tools_mode(self) -> &'static str {
        match self {
            Self::ProCode => "code",
            Self::ProNative | Self::FlashNative | Self::FlashBeta => "native",
        }
    }

    /// Flat single-Worker routes disable every descendant execution surface
    /// through a pinned Harness overlay.
    pub const fn has_overlay(self) -> bool {
        matches!(self, Self::FlashNative | Self::FlashBeta)
    }

    /// A V4 identity or the expired exact beta is historical only and is never
    /// dispatched again.  V4 never became a successor of the exact beta.
    pub fn is_retired_for_dispatch(self) -> bool {
        routing::retired_model_identity(self.model()).is_some()
    }

    /// Parse a route that may be dispatched now.
    pub fn parse(value: &str) -> Result<Self, DeepSeekError> {
        let route = Self::parse_historical(value)?;
        if let Some(reason) = routing::retired_model_identity(route.model()) {
            return Err(error(format!(
                "route {value} is retired for new dispatch: {reason}"
            )));
        }
        Ok(route)
    }

    /// Parse any route identity that has ever existed, including retired ones.
    /// This keeps historical receipts, ledger records and state readable.
    pub fn parse_historical(value: &str) -> Result<Self, DeepSeekError> {
        match value {
            "dsh-pro-native" => Ok(Self::ProNative),
            "dsh-pro-code" => Ok(Self::ProCode),
            "dsh-flash-native" => Ok(Self::FlashNative),
            EXACT_BETA_ROUTE_ID => Ok(Self::FlashBeta),
            other => Err(error(format!("unsupported exact route: {other}"))),
        }
    }
}

impl std::fmt::Display for Route {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.id())
    }
}

/// Permission granted to the Worker cell by the outer sandbox.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Permission {
    #[serde(rename = "read-only")]
    ReadOnly,
    #[serde(rename = "workspace-write")]
    WorkspaceWrite,
}

impl Permission {
    pub const fn id(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
        }
    }
}

// ---------------------------------------------------------------------------
// Exact beta admission: billing provenance, price windows and expiry
//
// Historical.  The exact beta expired on 2026-09-10 and is retired, so every
// admission below selects Luna.  The evidence types stay so recorded
// `pricing_admission` decisions remain readable and explainable.
// ---------------------------------------------------------------------------

/// Direct DeepSeek API endpoint used by the pinned Harness.
pub const DIRECT_ENDPOINT: &str = "https://api.deepseek.com";
/// Public Vercel AI Gateway endpoint whose model record Root retrieved.
pub const GATEWAY_ENDPOINT: &str = "https://ai-gateway.vercel.sh/v1";
pub const GATEWAY_EVIDENCE_SOURCE: &str =
    "https://ai-gateway.vercel.sh/v1/models/deepseek/deepseek-v4.1-flash-beta/endpoints";
pub const GATEWAY_EVIDENCE_SHA256: &str =
    "b198cd3263ec6a89bbac4cc6ec6dd80f45248e1abae3d2e9eab3a31682760e78";
pub const GATEWAY_EVIDENCE_OBSERVED_AT: &str = "2026-09-09T00:00:00Z";
/// Gateway `deprecated_at`, that is 1788998400000 milliseconds.
pub const GATEWAY_DEPRECATION: &str = "2026-09-10T00:00:00Z";
/// Accepted administrative admission deadline, 10 September 00:00 MSK.
pub const ADMINISTRATIVE_ADMISSION_EXPIRY: &str = "2026-09-09T21:00:00Z";
/// Dirty DeepSeek Harness HEAD that carries beta support but no qualification.
pub const CURRENT_BETA_HARNESS_HEAD: &str = "1331fa87a1fefd273f5c0390961d13e0e49538d7";

/// Gateway rates in micro-USD per one million tokens.  Integers keep the
/// comparison exact: 220000 micro-USD is 0.22 USD.
pub const GATEWAY_BETA_INPUT_MICRO_USD: u64 = 220_000;
pub const GATEWAY_BETA_OUTPUT_MICRO_USD: u64 = 660_000;
pub const GATEWAY_BETA_CACHE_READ_MICRO_USD: u64 = 7_000;
/// V4 Flash cache-hit rate, usable only as a conservative upper estimate for
/// the beta until an exact beta cache price is verified.
pub const V4_FLASH_CACHE_READ_UPPER_ESTIMATE_MICRO_USD: u64 = 7_000;
pub const GATEWAY_PEAK_MULTIPLIER: u32 = 2;

/// Tariff evidence older than this is not a current price.
pub const MAX_EVIDENCE_AGE_SECONDS: i64 = 86_400;
/// A decision this close to a peak-window start is not a confirmed cheap
/// window: the vendor does not publish how a boundary-crossing call is priced.
pub const PRICE_TRANSITION_GUARD_BAND_SECONDS: i64 = 300;
/// How far an admission decision may sit from the dispatch it authorizes.
/// Anything older replays a past price and a past expiry state.
pub const MAX_ADMISSION_AGE_SECONDS: i64 = 300;

/// Where a price came from.  These classes are never merged.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceProvenance {
    /// Explicit temporary operating assumption authorized by the Product Owner.
    UserAuthorizedAssumption,
    /// No price basis at all.
    Unknown,
    /// The Product Owner stated the rate.  This is not a vendor document.
    UserAttestation,
    /// A vendor document for an aggregator endpoint, such as the public
    /// Vercel AI Gateway model record.
    VendorGatewayEvidence,
    /// A vendor document for the direct DeepSeek API endpoint.
    VendorDirectEvidence,
    /// A number carried over from another model as an upper bound only.
    ConservativeUpperEstimate,
    /// A charge actually observed on a usage or invoice record.
    ObservedCharge,
}

impl PriceProvenance {
    /// Only a vendor document for the requested endpoint, or an observed
    /// charge, may make a paid route preferable.
    pub const fn authorizes_preference(self) -> bool {
        matches!(
            self,
            Self::VendorGatewayEvidence
                | Self::VendorDirectEvidence
                | Self::ObservedCharge
                | Self::UserAuthorizedAssumption
        )
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UserAuthorizedAssumption => "user_authorized_assumption",
            Self::Unknown => "unknown",
            Self::UserAttestation => "user_attestation",
            Self::VendorGatewayEvidence => "vendor_gateway_evidence",
            Self::VendorDirectEvidence => "vendor_direct_evidence",
            Self::ConservativeUpperEstimate => "conservative_upper_estimate",
            Self::ObservedCharge => "observed_charge",
        }
    }
}

/// A recurring peak interval, half-open in UTC hours.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct PeakWindow {
    pub weekdays_only: bool,
    pub start_hour: u32,
    pub end_hour: u32,
}

/// The price band a decision instant falls into.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PriceWindow {
    OffPeak,
    Peak,
    /// Close enough to a peak start that the band is not confirmed.
    TransitionGuardBand,
    /// No published schedule for this endpoint and model.
    Unknown,
}

impl PriceWindow {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OffPeak => "off_peak",
            Self::Peak => "peak",
            Self::TransitionGuardBand => "transition_guard_band",
            Self::Unknown => "unknown",
        }
    }
}

/// One retrieved tariff document bound to an exact endpoint and model.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct TariffEvidence {
    pub endpoint: String,
    pub model: String,
    pub provenance: PriceProvenance,
    pub source: String,
    pub document_sha256: String,
    pub observed_at: DateTime<Utc>,
    pub input_micro_usd_per_million: Option<u64>,
    pub output_micro_usd_per_million: Option<u64>,
    pub cache_read_micro_usd_per_million: Option<u64>,
    pub cache_read_is_upper_estimate: bool,
    pub peak_multiplier: Option<u32>,
    /// An empty schedule means the discount hours are unknown.  Unknown hours
    /// never authorize cheapest-hour selection.
    pub peak_windows: Vec<PeakWindow>,
    pub deprecated_at: Option<DateTime<Utc>>,
}

/// What the Product Owner stated about the exact beta rates.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct UserAttestation {
    pub attested_at: DateTime<Utc>,
    pub input_equals_v4_flash: bool,
    pub output_equals_v4_flash: bool,
    pub cache_read_cheaper_than_v4_flash: bool,
}

/// The labelled price a decision was taken on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceBasis {
    pub provenance: PriceProvenance,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub source: Option<String>,
    pub document_sha256: Option<String>,
    pub observed_at: Option<DateTime<Utc>>,
    pub input_micro_usd_per_million: Option<u64>,
    pub output_micro_usd_per_million: Option<u64>,
    pub cache_read_micro_usd_per_million: Option<u64>,
    pub cache_read_is_upper_estimate: bool,
    /// Always empty until a real invoice or usage record is recorded.
    pub observed_charge_micro_usd: Option<u64>,
}

impl PriceBasis {
    fn unknown() -> Self {
        Self {
            provenance: PriceProvenance::Unknown,
            endpoint: None,
            model: None,
            source: None,
            document_sha256: None,
            observed_at: None,
            input_micro_usd_per_million: None,
            output_micro_usd_per_million: None,
            cache_read_micro_usd_per_million: None,
            cache_read_is_upper_estimate: false,
            observed_charge_micro_usd: None,
        }
    }

    fn from_evidence(evidence: &TariffEvidence) -> Self {
        Self {
            provenance: evidence.provenance,
            endpoint: Some(evidence.endpoint.clone()),
            model: Some(evidence.model.clone()),
            source: Some(evidence.source.clone()),
            document_sha256: Some(evidence.document_sha256.clone()),
            observed_at: Some(evidence.observed_at),
            input_micro_usd_per_million: evidence.input_micro_usd_per_million,
            output_micro_usd_per_million: evidence.output_micro_usd_per_million,
            cache_read_micro_usd_per_million: evidence.cache_read_micro_usd_per_million,
            cache_read_is_upper_estimate: evidence.cache_read_is_upper_estimate,
            observed_charge_micro_usd: None,
        }
    }

    fn from_attestation(attestation: &UserAttestation) -> Self {
        Self {
            provenance: PriceProvenance::UserAttestation,
            endpoint: None,
            model: Some(EXACT_BETA_MODEL.to_owned()),
            source: None,
            document_sha256: None,
            observed_at: Some(attestation.attested_at),
            input_micro_usd_per_million: attestation
                .input_equals_v4_flash
                .then_some(GATEWAY_BETA_INPUT_MICRO_USD),
            output_micro_usd_per_million: attestation
                .output_equals_v4_flash
                .then_some(GATEWAY_BETA_OUTPUT_MICRO_USD),
            // A cheaper-than-V4 statement bounds the rate from above only.
            cache_read_micro_usd_per_million: attestation
                .cache_read_cheaper_than_v4_flash
                .then_some(V4_FLASH_CACHE_READ_UPPER_ESTIMATE_MICRO_USD),
            cache_read_is_upper_estimate: true,
            observed_charge_micro_usd: None,
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "provenance": self.provenance.as_str(),
            "endpoint": self.endpoint,
            "model": self.model,
            "source": self.source,
            "document_sha256": self.document_sha256,
            "observed_at": self.observed_at.map(|value| value.to_rfc3339()),
            "input_micro_usd_per_million": self.input_micro_usd_per_million,
            "output_micro_usd_per_million": self.output_micro_usd_per_million,
            "cache_read_micro_usd_per_million": self.cache_read_micro_usd_per_million,
            "cache_read_is_upper_estimate": self.cache_read_is_upper_estimate,
            "observed_charge_micro_usd": self.observed_charge_micro_usd,
        })
    }
}

/// Which cheap identity an admission decision selected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectedCheapRoute {
    ExactBeta,
    Luna,
}

impl SelectedCheapRoute {
    pub const fn route_id(self) -> &'static str {
        match self {
            Self::ExactBeta => EXACT_BETA_ROUTE_ID,
            Self::Luna => routing::LUNA_ROUTE_ID,
        }
    }

    /// The retired beta keeps its historical exact ID; Luna is the registry
    /// latest of its family.
    pub fn model(self) -> &'static str {
        match self {
            Self::ExactBeta => EXACT_BETA_MODEL,
            Self::Luna => crate::models::latest(routing::LUNA_FAMILY),
        }
    }
}

/// A request for the cheap branch of the selection policy.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AdmissionRequest {
    pub requested_route_id: String,
    pub requested_model: String,
    pub requested_endpoint: String,
    pub requested_reasoning: String,
    pub now: DateTime<Utc>,
    pub endpoint_available: bool,
    pub evidence: Option<TariffEvidence>,
    pub user_attestation: Option<UserAttestation>,
}

/// An explainable admission decision.  Every rejection names one reason.
#[derive(Clone, Debug)]
pub struct AdmissionDecision {
    pub selected: SelectedCheapRoute,
    pub reason: &'static str,
    pub price_basis: PriceBasis,
    pub window: PriceWindow,
    pub administrative_expiry: DateTime<Utc>,
    pub evidence_expiry: Option<DateTime<Utc>>,
    pub governing_expiry: DateTime<Utc>,
    pub notes: Vec<&'static str>,
}

impl AdmissionDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "schema_version": 1,
            "selected_route_id": self.selected.route_id(),
            "selected_model": self.selected.model(),
            "reasoning": routing::CHEAP_REASONING,
            "reason": self.reason,
            "price_basis": self.price_basis.to_json(),
            "price_window": self.window.as_str(),
            "administrative_expiry": self.administrative_expiry.to_rfc3339(),
            "evidence_expiry": self.evidence_expiry.map(|value| value.to_rfc3339()),
            "governing_expiry": self.governing_expiry.to_rfc3339(),
            "notes": self.notes,
        })
    }
}

/// The Gateway record Root retrieved on 9 September.  It is vendor evidence
/// for the Gateway endpoint only and never for the direct DeepSeek API.
pub fn gateway_beta_evidence() -> TariffEvidence {
    TariffEvidence {
        endpoint: GATEWAY_ENDPOINT.to_owned(),
        model: EXACT_BETA_MODEL.to_owned(),
        provenance: PriceProvenance::VendorGatewayEvidence,
        source: GATEWAY_EVIDENCE_SOURCE.to_owned(),
        document_sha256: GATEWAY_EVIDENCE_SHA256.to_owned(),
        observed_at: fixed_time(GATEWAY_EVIDENCE_OBSERVED_AT),
        input_micro_usd_per_million: Some(GATEWAY_BETA_INPUT_MICRO_USD),
        output_micro_usd_per_million: Some(GATEWAY_BETA_OUTPUT_MICRO_USD),
        cache_read_micro_usd_per_million: Some(GATEWAY_BETA_CACHE_READ_MICRO_USD),
        cache_read_is_upper_estimate: false,
        peak_multiplier: Some(GATEWAY_PEAK_MULTIPLIER),
        peak_windows: vec![
            PeakWindow {
                weekdays_only: true,
                start_hour: 1,
                end_hour: 4,
            },
            PeakWindow {
                weekdays_only: true,
                start_hour: 6,
                end_hour: 10,
            },
        ],
        deprecated_at: Some(fixed_time(GATEWAY_DEPRECATION)),
    }
}

/// Temporary operating assumption explicitly authorized by the Product Owner.
/// Same V4 rates and tariff windows are assumed for the exact beta; this is
/// neither a vendor observation nor a charge, and expires with beta admission.
pub fn user_authorized_v4_parity() -> TariffEvidence {
    let mut evidence = gateway_beta_evidence();
    evidence.endpoint = DIRECT_ENDPOINT.into();
    evidence.provenance = PriceProvenance::UserAuthorizedAssumption;
    evidence.source = "user:2026-09-09:temporary-v4-flash-price-parity".into();
    evidence.document_sha256 = sha256("Считай пока что цены flash 4.1 равны ценам 4.0".as_bytes());
    evidence.observed_at = fixed_time("2026-09-09T13:58:12Z");
    evidence.deprecated_at = Some(administrative_admission_expiry());
    evidence
}

/// The accepted administrative deadline.
pub fn administrative_admission_expiry() -> DateTime<Utc> {
    fixed_time(ADMINISTRATIVE_ADMISSION_EXPIRY)
}

/// Parse one of this module's pinned constants.  A malformed constant is a
/// programming error, not a runtime condition.
fn fixed_time(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("pinned timestamp constant is RFC 3339")
        .with_timezone(&Utc)
}

/// Classify the price band of an instant against a published schedule.
///
/// An empty schedule stays [`PriceWindow::Unknown`]: unknown discount hours
/// never authorize a cheapest-hour choice.
pub fn price_window(now: DateTime<Utc>, windows: &[PeakWindow], guard_band: i64) -> PriceWindow {
    if windows.is_empty() {
        return PriceWindow::Unknown;
    }
    let weekday = now.weekday().number_from_monday() <= 5;
    let seconds = i64::from(now.hour() * 3600 + now.minute() * 60 + now.second());
    let mut guarded = false;
    for window in windows {
        if window.weekdays_only && !weekday {
            continue;
        }
        let start = i64::from(window.start_hour) * 3600;
        let end = i64::from(window.end_hour) * 3600;
        if seconds >= start && seconds < end {
            return PriceWindow::Peak;
        }
        if seconds < start && start - seconds <= guard_band {
            guarded = true;
        }
    }
    if guarded {
        PriceWindow::TransitionGuardBand
    } else {
        PriceWindow::OffPeak
    }
}

/// Decide whether the exact beta may be preferred over qualified Luna.
///
/// Inputs: the requested identity, endpoint, instant and any tariff evidence.
/// Output: one [`AdmissionDecision`] with a labelled price basis.  Invariant:
/// every unknown, mismatched, stale or elapsed condition selects Luna.  There
/// is no V4 successor and no silent endpoint or harness substitution.
///
/// The exact beta itself is retired, so a request naming it selects Luna as
/// `exact_beta_flash_is_retired` whatever its evidence says; the price basis,
/// window and expiries are still recorded.
pub fn admit_exact_beta(request: &AdmissionRequest) -> AdmissionDecision {
    let administrative_expiry = administrative_admission_expiry();
    let evidence_expiry = request
        .evidence
        .as_ref()
        .and_then(|evidence| evidence.deprecated_at);
    let governing_expiry = evidence_expiry.map_or(administrative_expiry, |evidence| {
        evidence.min(administrative_expiry)
    });
    let mut notes = Vec::new();
    if request
        .evidence
        .as_ref()
        .is_some_and(|evidence| evidence.provenance == PriceProvenance::UserAuthorizedAssumption)
    {
        notes.push("user_authorized_v4_parity_is_provisional_not_vendor_proof_or_observed_charge");
    }
    if request.user_attestation.is_some() {
        notes.push("user_attestation_is_recorded_separately_from_vendor_evidence");
    }
    let basis = match (&request.evidence, &request.user_attestation) {
        (Some(evidence), _) => PriceBasis::from_evidence(evidence),
        (None, Some(attestation)) => PriceBasis::from_attestation(attestation),
        (None, None) => PriceBasis::unknown(),
    };
    if basis.cache_read_is_upper_estimate {
        notes.push("cache_read_price_is_a_conservative_upper_estimate_not_a_charge");
    }
    let window = request
        .evidence
        .as_ref()
        .map_or(PriceWindow::Unknown, |ev| {
            price_window(
                request.now,
                &ev.peak_windows,
                PRICE_TRANSITION_GUARD_BAND_SECONDS,
            )
        });
    let luna = |reason: &'static str, notes: Vec<&'static str>| AdmissionDecision {
        selected: SelectedCheapRoute::Luna,
        reason,
        price_basis: basis.clone(),
        window,
        administrative_expiry,
        evidence_expiry,
        governing_expiry,
        notes,
    };

    if request.requested_model != EXACT_BETA_MODEL
        && routing::retired_model_identity(&request.requested_model).is_some()
    {
        return luna("retired_model_identity_is_never_a_successor", notes);
    }
    if request.requested_route_id == EXACT_BETA_ROUTE_ID
        || request.requested_model == EXACT_BETA_MODEL
    {
        return luna("exact_beta_flash_is_retired", notes);
    }
    // Every rule below is the historical admission policy.  The only identity
    // it could admit is refused above, so no request reaches it any more.
    if request.requested_route_id != EXACT_BETA_ROUTE_ID
        || request.requested_model != EXACT_BETA_MODEL
    {
        return luna("requested_identity_is_not_the_exact_beta", notes);
    }
    if request.requested_reasoning != routing::CHEAP_REASONING {
        return luna("cheap_route_requires_exact_max_reasoning", notes);
    }
    if request.now >= governing_expiry {
        return luna("admission_window_elapsed", notes);
    }
    if !request.endpoint_available {
        return luna("endpoint_unavailable", notes);
    }
    let Some(evidence) = &request.evidence else {
        return luna("unknown_tariff", notes);
    };
    if evidence.model != request.requested_model {
        return luna("evidence_model_mismatch", notes);
    }
    if evidence.endpoint != request.requested_endpoint {
        notes.push("gateway_evidence_never_authorizes_direct_api_pricing");
        return luna("evidence_endpoint_mismatch", notes);
    }
    if !evidence.provenance.authorizes_preference() {
        return luna("price_provenance_is_not_vendor_evidence", notes);
    }
    let age = (request.now - evidence.observed_at).num_seconds();
    if !(0..=MAX_EVIDENCE_AGE_SECONDS).contains(&age) {
        return luna("expired_evidence", notes);
    }
    if evidence.input_micro_usd_per_million.is_none()
        || evidence.output_micro_usd_per_million.is_none()
    {
        return luna("unknown_tariff", notes);
    }
    match window {
        PriceWindow::Unknown => luna("unknown_discount_schedule", notes),
        PriceWindow::Peak => luna("peak_window_is_not_a_confirmed_cheaper_window", notes),
        PriceWindow::TransitionGuardBand => luna("price_transition_guard_band", notes),
        PriceWindow::OffPeak => {
            if evidence.cache_read_micro_usd_per_million.is_none() {
                notes.push("exact_cache_price_is_still_unverified");
            }
            AdmissionDecision {
                selected: SelectedCheapRoute::ExactBeta,
                reason: "exact_endpoint_and_model_evidence_in_a_confirmed_cheaper_window",
                price_basis: basis,
                window,
                administrative_expiry,
                evidence_expiry,
                governing_expiry,
                notes,
            }
        }
    }
}

/// The Harness a route would actually run on.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct HarnessRecord {
    pub release: String,
    pub commit: String,
    pub dirty: bool,
    /// Routes proven on exactly this Harness artifact.
    pub qualified_routes: Vec<String>,
}

/// The Harness source observed for the current beta support: it carries the
/// beta but is dirty and unqualified.
pub fn current_beta_harness() -> HarnessRecord {
    HarnessRecord {
        release: "dsh-working-tree".to_owned(),
        commit: CURRENT_BETA_HARNESS_HEAD.to_owned(),
        dirty: true,
        qualified_routes: Vec::new(),
    }
}

/// Decide whether a route may be dispatched on a Harness artifact.
///
/// Error modes are named so a caller can report exactly why the cheap route is
/// unavailable.  The RC7 proof never transfers to the exact beta.
pub fn harness_admission(
    record: &HarnessRecord,
    route_id: &str,
) -> std::result::Result<(), &'static str> {
    if record.commit.len() != 40 || !record.commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("harness_commit_is_not_a_git_digest");
    }
    if record.dirty {
        return Err("harness_source_is_dirty");
    }
    if record.release == HARNESS_RELEASE && route_id == EXACT_BETA_ROUTE_ID {
        return Err("rc7_qualification_does_not_cover_the_exact_beta");
    }
    if !record
        .qualified_routes
        .iter()
        .any(|value| value == route_id)
    {
        return Err("route_is_not_qualified_on_this_harness");
    }
    Ok(())
}

/// Turn an admission decision plus a Harness artifact into the neutral offer
/// consumed by [`crate::routing::select`].
pub fn cheap_route_offer(decision: &AdmissionDecision, harness: &HarnessRecord) -> CheapRouteOffer {
    let offer = |preferred: bool, reason: String| CheapRouteOffer {
        route_id: EXACT_BETA_ROUTE_ID.to_owned(),
        model: EXACT_BETA_MODEL.to_owned(),
        reasoning: routing::CHEAP_REASONING.to_owned(),
        preferred,
        reason,
    };
    if decision.selected != SelectedCheapRoute::ExactBeta {
        return offer(false, decision.reason.to_owned());
    }
    match harness_admission(harness, EXACT_BETA_ROUTE_ID) {
        Ok(()) => offer(true, decision.reason.to_owned()),
        Err(reason) => offer(false, reason.to_owned()),
    }
}

/// All mutable runtime inputs are explicit in this request.  The
/// [`with_defaults`](Self::with_defaults) constructor is the only place where
/// host-specific pinned paths are filled in.
#[derive(Clone, Debug)]
pub struct DispatchRequest {
    pub workspace: PathBuf,
    pub control_dir: Option<PathBuf>,
    pub project_root: Option<PathBuf>,
    pub route: Route,
    pub permission: Permission,
    pub check_only: bool,
    pub local_unsafe: bool,
    pub selected_skills: Vec<String>,
    pub brief_file: Option<PathBuf>,
    pub task: Option<String>,

    pub source_root: PathBuf,
    pub cell_root: PathBuf,
    /// The build-cache budget this dispatch is admitted under.  Root's CLI and
    /// Root's fixtures pass their own; nothing here is a continuous quota.
    pub cache_budget: CacheBudget,
    pub harness_root: PathBuf,
    pub canonical_harness_root: PathBuf,
    pub expected_harness_commit: String,
    pub base_patch: PathBuf,
    pub flash_patch: PathBuf,
    pub base_patch_sha256: String,
    pub flash_patch_sha256: String,
    /// Pinned flat overlay for the exact beta route.  There is no default: an
    /// unpinned overlay keeps the beta route unavailable instead of reusing
    /// the V4 Flash artifact.
    pub beta_patch: Option<PathBuf>,
    pub beta_patch_sha256: Option<String>,
    /// The Harness artifact this dispatch would run on.  `None` means no
    /// qualification evidence, so the exact beta route stays unavailable.
    pub harness_qualification: Option<HarnessRecord>,
    /// Current endpoint, model, time and tariff evidence for the exact beta.
    /// A qualified Harness proves the artifact, never the price or the
    /// admission window, so `None` keeps the beta route unavailable.
    pub beta_admission: Option<AdmissionRequest>,
    pub credential_source: PathBuf,
    pub credential_env_name: String,
    pub allowed_domain: String,
    pub nono_bin: PathBuf,
    pub expected_nono_version: String,
    pub nono_sha256: String,
    pub nono_profile: PathBuf,
    pub nono_profile_sha256: String,
    pub rtk_bin: PathBuf,
    pub expected_rtk_version: String,
    pub rtk_sha256: String,
    pub node_runtime_root: PathBuf,
    pub node_sha256: String,
    pub skill_capsule_root: PathBuf,
    pub ponytail_source: PathBuf,
    pub rtk_skill_source: PathBuf,
    pub orch_worker_source: PathBuf,
    pub curated_skill_root: PathBuf,
}

impl DispatchRequest {
    /// Build a request with the currently pinned host paths.
    pub fn with_defaults(workspace: impl Into<PathBuf>, source_root: impl Into<PathBuf>) -> Self {
        let source_root = source_root.into();
        let workspace = workspace.into();
        Self {
            workspace,
            control_dir: None,
            project_root: None,
            route: Route::ProNative,
            permission: Permission::ReadOnly,
            check_only: false,
            local_unsafe: false,
            selected_skills: Vec::new(),
            brief_file: None,
            task: None,
            source_root: source_root.clone(),
            cell_root: PathBuf::from(DEFAULT_CELL_ROOT),
            cache_budget: CacheBudget::default(),
            harness_root: PathBuf::from(CANONICAL_HARNESS_ROOT),
            canonical_harness_root: PathBuf::from(CANONICAL_HARNESS_ROOT),
            expected_harness_commit: HARNESS_COMMIT.to_owned(),
            base_patch: source_root.join("scripts/deepseek-harness-pro.patch.yml"),
            flash_patch: source_root.join("scripts/deepseek-harness-flash-flat.patch.yml"),
            base_patch_sha256: BASE_PATCH_SHA256.to_owned(),
            flash_patch_sha256: FLASH_PATCH_SHA256.to_owned(),
            beta_patch: None,
            beta_patch_sha256: None,
            harness_qualification: None,
            beta_admission: None,
            credential_source: PathBuf::from(DEEPSEEK_CREDENTIAL_SOURCE),
            credential_env_name: CREDENTIAL_ENV_NAME.to_owned(),
            allowed_domain: ALLOWED_DOMAIN.to_owned(),
            nono_bin: PathBuf::from(NONO_BIN),
            expected_nono_version: NONO_VERSION.to_owned(),
            nono_sha256: NONO_SHA256.to_owned(),
            nono_profile: source_root.join("config/nono/deepseek-harness-worker.json"),
            nono_profile_sha256: "279fd725972f3d5df4afd9a463dc0f0a4e8054e8324d23873f0eb104babf9f74"
                .to_owned(),
            rtk_bin: PathBuf::from(RTK_BIN),
            expected_rtk_version: RTK_VERSION.to_owned(),
            rtk_sha256: RTK_SHA256.to_owned(),
            node_runtime_root: PathBuf::from(NODE_RUNTIME_ROOT),
            node_sha256: NODE_SHA256.to_owned(),
            skill_capsule_root: PathBuf::from(DEFAULT_SKILL_CAPSULE_ROOT),
            ponytail_source: PathBuf::from(PONYTAIL_SOURCE),
            rtk_skill_source: source_root.join("src/deepseek-worker-skills/rtk-evidence/SKILL.md"),
            orch_worker_source: source_root.join("src/deepseek-worker-skills/orch-worker/SKILL.md"),
            curated_skill_root: PathBuf::from(CURATED_SKILL_ROOT),
        }
    }

    pub fn effective_control_dir(&self) -> &Path {
        self.control_dir.as_deref().unwrap_or(&self.workspace)
    }

    pub fn node_binary(&self) -> PathBuf {
        self.node_runtime_root.join("bin/node")
    }

    pub fn harness_cli(&self) -> PathBuf {
        self.harness_root.join("apps/cli/lib/bin.js")
    }

    pub fn scrub_module(&self) -> PathBuf {
        self.harness_root
            .join("packages/subprocess/subprocess/lib/index.js")
    }
}

/// A resolved, non-mutating preflight result.
#[derive(Clone, Debug, Serialize)]
pub struct PreflightReport {
    pub route: Route,
    pub model: String,
    pub reasoning: String,
    pub workspace: PathBuf,
    pub control_dir: PathBuf,
    pub worker_skill_dir: PathBuf,
    pub permission: Permission,
    pub tools_mode: String,
    pub sandbox_backend: String,
    pub harness_commit: String,
    pub harness_cli: PathBuf,
    pub staged_skills: String,
    pub task: Option<String>,
    pub project_root: Option<PathBuf>,
    pub nono_version: Option<String>,
    pub rtk_version: Option<String>,
}

/// The copied skill capsule and its content digests.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StagedSkills {
    pub root: PathBuf,
    pub names: Vec<String>,
    pub digests: BTreeMap<String, String>,
}

impl StagedSkills {
    pub fn csv(&self) -> String {
        self.names.join(",")
    }
}

/// A process specification that can be inspected without executing it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandPlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub environment: BTreeMap<String, String>,
}

/// Inputs for the small Rust program executed *inside* the nono sandbox.
/// Successful completion proves that the cell can use only the intended
/// credential proxy, read-only skills, public network domain and control dir.
#[derive(Clone, Debug)]
pub struct ContainmentProbeRequest {
    pub credential_source: PathBuf,
    pub credential_link: PathBuf,
    pub hardlink_probe: PathBuf,
    pub write_probe: PathBuf,
    pub nono_bin: PathBuf,
    pub scrub_module: PathBuf,
    pub worker_skill_dir: PathBuf,
    pub credential_env_name: String,
    pub allowed_domain: String,
}

impl CommandPlan {
    pub fn argv(&self) -> Vec<OsString> {
        std::iter::once(self.program.as_os_str().to_owned())
            .chain(self.args.iter().cloned())
            .collect()
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args).env_clear();
        for (key, value) in &self.environment {
            command.env(key, value);
        }
        command
    }
}

/// Output of the Rust adapter.  A check is intentionally separate from a
/// third-party Harness launch, so callers cannot mistake a config probe for a
/// provider attempt.
#[derive(Debug)]
pub enum DispatchOutcome {
    Checked {
        report: PreflightReport,
        output: String,
        /// A cache lifecycle problem observed around this dispatch.  It is
        /// reported beside the result and never replaces it.
        lifecycle_error: Option<String>,
    },
    Launched {
        report: PreflightReport,
        status: i32,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        /// A cache lifecycle problem observed around this launch.  The status,
        /// output and observed cost of the attempt stay exactly as they were.
        lifecycle_error: Option<String>,
    },
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct DeepSeekError(String);

fn error(message: impl Into<String>) -> DeepSeekError {
    DeepSeekError(message.into())
}

impl DeepSeekError {
    pub fn message(&self) -> &str {
        &self.0
    }

    pub const fn exit_code(&self) -> i32 {
        2
    }
}

/// A new dispatch named no route, and no DSH route is selectable for it.
///
/// There is deliberately no hard-coded default: [`Route::default_for_dispatch`]
/// refuses with this while every route is retired.  A historical route can
/// still be inspected by naming it with `--route` together with `--check`.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error(
    "no DSH route is selectable: every DeepSeek Harness route is retired for new \
     dispatch; name a historical route with --route and --check to inspect it"
)]
pub struct NoSelectableRoute;

impl NoSelectableRoute {
    pub const fn exit_code(self) -> i32 {
        2
    }
}

/// Whether this exact route may start a new dispatch right now.
///
/// No route may today: the V4 identities and the exact beta are all retired,
/// and the retirement is checked first.  The exact beta's remaining gates -
/// a clean qualified Harness artifact, a pinned flat overlay and current
/// endpoint, model, time and tariff evidence - are kept behind it as the
/// historical policy that governed it, never as a pending qualification.
pub fn dispatch_admission(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    dispatch_admission_at(request, Utc::now())
}

/// The deterministic seam of [`dispatch_admission`].  `now` is the wall clock
/// the dispatch actually starts at, so a stale admission cannot be replayed.
pub fn dispatch_admission_at(
    request: &DispatchRequest,
    now: DateTime<Utc>,
) -> Result<(), DeepSeekError> {
    route_admission(request)?;
    if request.route == Route::FlashBeta {
        beta_billing_admission(request, now)?;
    }
    Ok(())
}

/// The clock-free half of the admission: identity, Harness artifact and the
/// pinned overlay.  Command construction uses this, while anything that can
/// actually reach the provider uses the full [`dispatch_admission`].
pub fn route_admission(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    if let Some(reason) = routing::retired_model_identity(request.route.model()) {
        return Err(error(format!(
            "route {} is retired for new dispatch: {reason}",
            request.route
        )));
    }
    if request.route == Route::FlashBeta {
        let record = request.harness_qualification.as_ref().ok_or_else(|| {
            error(
                "exact beta route needs a pinned qualified Harness artifact: \
                 route_is_not_qualified_on_this_harness",
            )
        })?;
        harness_admission(record, request.route.id())
            .map_err(|reason| error(format!("exact beta route is unavailable: {reason}")))?;
        if record.commit != request.expected_harness_commit {
            return Err(error(
                "qualified Harness commit differs from the launch artifact",
            ));
        }
        if request.beta_patch.is_none() || request.beta_patch_sha256.is_none() {
            return Err(error(
                "exact beta route needs a pinned flat overlay patch and digest",
            ));
        }
    }
    Ok(())
}

/// Bind fresh billing and expiry evidence to the dispatch boundary itself.
fn beta_billing_admission(
    request: &DispatchRequest,
    now: DateTime<Utc>,
) -> Result<(), DeepSeekError> {
    let admission = request.beta_admission.as_ref().ok_or_else(|| {
        error(
            "exact beta route needs current endpoint tariff and expiry evidence: \
             billing_admission_is_missing",
        )
    })?;
    if admission.requested_route_id != request.route.id()
        || admission.requested_model != request.route.model()
        || admission.requested_reasoning != routing::CHEAP_REASONING
    {
        return Err(error(
            "beta admission does not bind this exact route identity: \
             billing_admission_identity_mismatch",
        ));
    }
    // This adapter can reach only the direct API. Gateway tariffs are useful
    // research evidence, but never authorize this adapter's billing.
    if admission.requested_endpoint != DIRECT_ENDPOINT || request.allowed_domain != ALLOWED_DOMAIN {
        return Err(error(
            "billing admission endpoint differs from the direct API launch endpoint",
        ));
    }
    if (now - admission.now).num_seconds().abs() > MAX_ADMISSION_AGE_SECONDS {
        return Err(error(
            "beta admission was not taken at this dispatch: \
             billing_admission_is_stale",
        ));
    }
    let mut current = admission.clone();
    current.now = now;
    let decision = admit_exact_beta(&current);
    if decision.selected != SelectedCheapRoute::ExactBeta {
        return Err(error(format!(
            "exact beta route is unavailable: {}",
            decision.reason
        )));
    }
    Ok(())
}

/// Validate flags and exact identity without touching the filesystem or
/// starting an external command.  This is the deterministic test seam, so it
/// checks the clock-free half of the admission.  Billing and expiry are bound
/// where a provider can actually be reached, in [`preflight`] and [`dispatch`].
pub fn preflight_static(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    // A `--check` run starts no Worker and reaches no provider, so it may
    // still inspect a historical route.  Its report names the route status.
    if !request.check_only {
        route_admission(request)?;
    }
    if request.credential_env_name.trim().is_empty()
        || request.allowed_domain.trim().is_empty()
        || request.expected_harness_commit.trim().is_empty()
    {
        return Err(error(
            "pinned credential, domain and Harness identity must be non-empty",
        ));
    }
    if request.base_patch_sha256.len() != 64 || request.flash_patch_sha256.len() != 64 {
        return Err(error("pinned route patch hashes must be SHA-256"));
    }
    if request.nono_sha256.len() != 64
        || request.nono_profile_sha256.len() != 64
        || request.rtk_sha256.len() != 64
        || request.node_sha256.len() != 64
    {
        return Err(error("pinned tool hashes must be SHA-256"));
    }
    for hash in [
        &request.base_patch_sha256,
        &request.flash_patch_sha256,
        &request.nono_sha256,
        &request.nono_profile_sha256,
        &request.rtk_sha256,
        &request.node_sha256,
    ] {
        if !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(error(
                "pinned tool hashes must contain only hexadecimal digits",
            ));
        }
    }
    if let Some(hash) = &request.beta_patch_sha256
        && (hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(error("pinned route patch hashes must be SHA-256"));
    }
    if request.local_unsafe
        && std::env::var("DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE").as_deref() != Ok("1")
    {
        return Err(error(
            "--local-unsafe also requires DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE=1",
        ));
    }
    let mut names = BTreeSet::new();
    for name in &request.selected_skills {
        if !valid_skill_name(name) {
            return Err(error(format!("unsupported curated skill: {name}")));
        }
        if !names.insert(name) {
            return Err(error(format!("duplicate curated skill: {name}")));
        }
    }
    if request.brief_file.is_some() && request.task.is_some() {
        return Err(error("use either --brief or TASK, not both"));
    }
    if request.brief_file.is_none()
        && request
            .task
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
    {
        return Err(error("TASK must be non-empty"));
    }
    if !request.check_only && request.brief_file.is_none() && request.task.is_none() {
        return Err(error("a Brief or TASK is required"));
    }
    Ok(())
}

/// Resolve and execute all static filesystem and pinned-tool checks.
pub fn preflight(request: &DispatchRequest) -> Result<PreflightReport, DeepSeekError> {
    preflight_static(request)?;
    // Everything below can reach the host and then the provider, so current
    // endpoint, tariff and expiry evidence is bound here rather than assumed.
    if !request.check_only {
        dispatch_admission(request)?;
    }
    let workspace = canonical_dir(&request.workspace, "workspace")?;
    let control_dir = resolve_control_dir(request)?;
    let source_root = canonical_dir(&request.source_root, "source root")?;
    reject_env_file(&workspace)?;
    check_brief(request, &workspace)?;
    validate_control_layout(request, &workspace, &control_dir)?;
    validate_write_boundary(request, &workspace, &source_root)?;

    let worker_skill_dir = worker_skill_dir(request, &workspace)?;
    let mut harness_commit = request.expected_harness_commit.clone();
    let mut nono_version = None;
    let mut rtk_version = None;
    if request.local_unsafe {
        // The explicit opt-in intentionally relaxes only the outer sandbox
        // checks.  Patches, CLI and route identity still remain pinned below.
    } else {
        if !workspace.starts_with(&request.cell_root) {
            return Err(error(format!(
                "nono mode requires a staged cell under {}",
                request.cell_root.display()
            )));
        }
        check_harness(request, &mut harness_commit)?;
        nono_version = Some(check_tool(
            &request.nono_bin,
            &request.expected_nono_version,
            &request.nono_sha256,
            "nono",
        )?);
        check_profile(request)?;
        rtk_version = Some(check_tool(
            &request.rtk_bin,
            &request.expected_rtk_version,
            &request.rtk_sha256,
            "RTK",
        )?);
        check_credential_source(request)?;
        check_skill_sources(request)?;
    }
    if request.local_unsafe {
        // The unsafe route still checks the real Harness checkout, CLI,
        // credential file and route patches; it only omits the nono/RTK/Node
        // containment proof below.
        check_harness(request, &mut harness_commit)?;
        check_credential_source(request)?;
    }
    check_node_and_harness_files(request)?;
    check_route_inputs(request)?;
    let task = resolve_task(request, &workspace)?;
    let staged_names = all_skill_names(request).join(",");
    Ok(PreflightReport {
        route: request.route,
        model: request.route.model().to_owned(),
        reasoning: "max".to_owned(),
        workspace,
        control_dir,
        worker_skill_dir,
        permission: request.permission,
        tools_mode: request.route.tools_mode().to_owned(),
        sandbox_backend: if request.local_unsafe {
            "local-unsafe".to_owned()
        } else {
            "nono".to_owned()
        },
        harness_commit,
        harness_cli: request.harness_cli(),
        staged_skills: staged_names,
        task,
        project_root: request.project_root.clone(),
        nono_version,
        rtk_version,
    })
}

/// Copy the frozen core and selected curated skills into the cell capsule.
/// No symlink is followed and the resulting capsule is made read-only.
pub fn stage_skills(
    request: &DispatchRequest,
    report: &PreflightReport,
) -> Result<StagedSkills, DeepSeekError> {
    let names = all_skill_names(request);
    let root = &report.worker_skill_dir;
    if request.local_unsafe {
        return Ok(StagedSkills {
            root: root.clone(),
            names,
            digests: BTreeMap::new(),
        });
    }
    reject_symlink(&request.skill_capsule_root, "skill capsule root")?;
    fs::create_dir_all(&request.skill_capsule_root)
        .map_err(|cause| error(format!("cannot create skill capsule root: {cause}")))?;
    let lock_path = root.with_extension("lock");
    reject_symlink(&lock_path, "worker skill capsule lock")?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&lock_path)
        .map_err(|cause| error(format!("cannot open worker skill capsule lock: {cause}")))?;
    lock.lock_exclusive()
        .map_err(|cause| error(format!("cannot lock worker skill capsule: {cause}")))?;
    if root.exists() {
        reject_symlink(root, "worker skill capsule")?;
        make_tree_writable(root)?;
    }
    fs::create_dir_all(root)
        .map_err(|cause| error(format!("cannot create worker skill capsule: {cause}")))?;
    let mut digests = BTreeMap::new();
    let core_sources = [
        ("ponytail", request.ponytail_source.as_path()),
        ("rtk-evidence", request.rtk_skill_source.as_path()),
        ("orch-worker", request.orch_worker_source.as_path()),
    ];
    for (name, source) in core_sources {
        let destination = root.join(name).join("SKILL.md");
        copy_regular_file(source, &destination, "skill")?;
        let bytes = read_file(&destination, MAX_INPUT_BYTES, "staged skill").map_err(error)?;
        digests.insert(name.to_owned(), sha256(&bytes));
    }
    for name in &request.selected_skills {
        let source = request.curated_skill_root.join(name);
        let destination = root.join(name);
        copy_tree(&source, &destination, name)?;
        let skill_path = destination.join("SKILL.md");
        let bytes =
            read_file(&skill_path, MAX_INPUT_BYTES, "staged curated skill").map_err(error)?;
        digests.insert(name.clone(), sha256(&bytes));
    }
    make_tree_read_only(root)?;
    Ok(StagedSkills {
        root: root.clone(),
        names,
        digests,
    })
}

/// Build the real third-party Harness command without starting it.
pub fn build_command(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<CommandPlan, DeepSeekError> {
    // A launch is a new dispatch even when preflight ran in check mode.  The
    // command is only the plan; the billing and expiry gate sits on the
    // dispatch path itself, which is the only place a provider is reached.
    route_admission(request)?;
    let task = report
        .task
        .as_deref()
        .ok_or_else(|| error("a Brief or TASK is required for a Worker launch"))?;
    if task.is_empty() {
        return Err(error("TASK must be non-empty"));
    }
    if request.local_unsafe {
        let mut args = vec![
            OsString::from(format!(
                "--env-file={}",
                request.credential_source.display()
            )),
            request.harness_cli().into_os_string(),
            OsString::from("--profile"),
            OsString::from("headless"),
            OsString::from("--patch"),
            request.base_patch.clone().into_os_string(),
        ];
        append_overlay(&mut args, request)?;
        args.push(task.into());
        return Ok(CommandPlan {
            program: request.node_binary(),
            args,
            environment: launch_environment(request, staged, "local-unsafe"),
        });
    }

    let mut args = vec![
        OsString::from("--silent"),
        OsString::from("run"),
        OsString::from("--profile"),
        request.nono_profile.clone().into_os_string(),
        OsString::from("--workdir"),
        report.workspace.clone().into_os_string(),
        OsString::from("--allow-cwd"),
    ];
    match request.permission {
        Permission::ReadOnly => {
            args.extend([
                OsString::from("--read"),
                report.workspace.clone().into_os_string(),
            ]);
        }
        Permission::WorkspaceWrite => {
            args.extend([
                OsString::from("--allow"),
                report.workspace.clone().into_os_string(),
            ]);
        }
    }
    for path in [
        report.control_dir.join(".dsh-home"),
        report.control_dir.join(".tmp"),
        report.control_dir.join(".rtk-raw"),
    ] {
        args.extend([OsString::from("--allow"), path.into_os_string()]);
    }
    args.extend([
        OsString::from("--read"),
        request.harness_root.clone().into_os_string(),
        OsString::from("--read"),
        request.node_runtime_root.clone().into_os_string(),
        OsString::from("--read"),
        staged.root.clone().into_os_string(),
        OsString::from("--read-file"),
        request.base_patch.clone().into_os_string(),
    ]);
    if request.route.has_overlay() {
        args.extend([
            OsString::from("--read-file"),
            overlay_patch(request)?.into_os_string(),
        ]);
    }
    args.extend([
        OsString::from("--allow-domain"),
        OsString::from(&request.allowed_domain),
        OsString::from("--"),
        OsString::from("/usr/bin/env"),
    ]);
    let environment = launch_environment(request, staged, "nono");
    for (key, value) in &environment {
        args.push(OsString::from(format!("{key}={value}")));
    }
    args.extend([
        OsString::from("node"),
        request.harness_cli().into_os_string(),
        OsString::from("--profile"),
        OsString::from("headless"),
        OsString::from("--patch"),
        request.base_patch.clone().into_os_string(),
    ]);
    append_overlay(&mut args, request)?;
    args.push(task.into());
    Ok(CommandPlan {
        program: request.nono_bin.clone(),
        args,
        environment: BTreeMap::new(),
    })
}

/// Build the non-provider `--dump-config` probe used by check-only mode.
pub fn build_check_command(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<CommandPlan, DeepSeekError> {
    let mut args = vec![
        request.harness_cli().into_os_string(),
        OsString::from("--profile"),
        OsString::from("headless"),
        OsString::from("--patch"),
        request.base_patch.clone().into_os_string(),
    ];
    append_overlay(&mut args, request)?;
    args.push(OsString::from("--dump-config"));
    Ok(CommandPlan {
        program: request.node_binary(),
        args,
        environment: check_environment(request, staged, &report.sandbox_backend),
    })
}

/// Human-readable check-only output retained from the shell adapter.
pub fn render_check_output(report: &PreflightReport, request: &DispatchRequest) -> String {
    let mut lines = vec![
        "deepseek-worker: ready".to_owned(),
        format!("route_id={}", report.route.id()),
        // A check never hides that a route may not start a new dispatch.
        format!(
            "route_status={}",
            match dispatch_admission(request) {
                Ok(()) => "dispatchable".to_owned(),
                Err(reason) => reason.message().to_owned(),
            }
        ),
        format!("harness_commit={}", report.harness_commit),
        "provider=deepseek-official".to_owned(),
        format!("model={}", report.model),
        "reasoning=max".to_owned(),
        format!("workspace={}", report.workspace.display()),
        format!("control_dir={}", report.control_dir.display()),
        format!("permission={}", report.permission.id()),
        format!("tools_mode={}", report.tools_mode),
    ];
    if report.sandbox_backend == "nono" {
        lines.push("sandbox_backend=nono".to_owned());
        lines.push("harness_inner_sandbox=disabled-under-nono".to_owned());
        if let Some(version) = &report.nono_version {
            lines.push(format!("nono_version={version}"));
        }
        if let Some(version) = &report.rtk_version {
            lines.push(format!("rtk_version={version}"));
        }
        lines.push(format!("skills={}", report.staged_skills));
    } else {
        lines.push("sandbox_backend=local-unsafe".to_owned());
    }
    if request.project_root.is_some() {
        lines.push("project_attribution=prepared".to_owned());
    }
    lines.join("\n") + "\n"
}

/// Full local lifecycle: preflight, cache admission, skill staging, optional
/// config probe, then one third-party Harness launch.
///
/// The cell's activity is taken and the build-cache budget is applied before
/// anything is staged and long before the Harness is started, so a refused
/// budget costs no directory, no capsule and no provider call.
pub fn dispatch(request: &DispatchRequest) -> Result<DispatchOutcome, DeepSeekError> {
    let report = preflight(request)?;
    let mut lifecycle = CellLifecycle::begin(request, &report)?;
    let outcome = dispatch_admitted(request, report);
    lifecycle.finish(&observed_usage(&outcome));
    match outcome {
        Ok(outcome) => Ok(outcome.with_lifecycle_error(lifecycle.note())),
        // A lifecycle note must not hide or replace the original failure, so it
        // is appended to it rather than reported instead of it.
        Err(failure) => Err(match lifecycle.note() {
            Some(note) => error(format!("{failure}; {note}")),
            None => failure,
        }),
    }
}

/// The unchanged local lifecycle, once the cache budget has admitted it.
fn dispatch_admitted(
    request: &DispatchRequest,
    report: PreflightReport,
) -> Result<DispatchOutcome, DeepSeekError> {
    prepare_control_directories(&report.control_dir)?;
    let staged = stage_skills(request, &report)?;
    if !request.local_unsafe {
        run_containment_probe(request, &report, &staged)?;
    }
    if request.project_root.is_some() {
        crate::attribution::write_project_attribution(
            &report.workspace,
            Some(&report.control_dir),
            request.project_root.as_deref(),
        )
        .map_err(|cause| error(cause.to_string()))?;
    }
    if request.check_only {
        let plan = build_check_command(request, &report, &staged)?;
        let output = run_plan(&plan)?;
        if !output.status.success() {
            return Err(error(format!(
                "Harness config probe failed with {}; stderr_sha256={}",
                output.status,
                sha256(&output.stderr)
            )));
        }
        return Ok(DispatchOutcome::Checked {
            output: render_check_output(&report, request),
            report,
            lifecycle_error: None,
        });
    }
    let plan = build_command(request, &report, &staged)?;
    let output = run_plan(&plan)?;
    let status = output.status.code().unwrap_or(-1);
    if !output.status.success() {
        return Err(error(format!(
            "DeepSeek Harness exited with {status}; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(DispatchOutcome::Launched {
        report,
        status,
        stdout: output.stdout,
        stderr: output.stderr,
        lifecycle_error: None,
    })
}

impl DispatchOutcome {
    fn with_lifecycle_error(self, note: Option<String>) -> Self {
        match self {
            Self::Checked { report, output, .. } => Self::Checked {
                report,
                output,
                lifecycle_error: note,
            },
            Self::Launched {
                report,
                status,
                stdout,
                stderr,
                ..
            } => Self::Launched {
                report,
                status,
                stdout,
                stderr,
                lifecycle_error: note,
            },
        }
    }
}

/// What this attempt really consumed.
///
/// The Harness reports its own token usage inside its output, which this
/// adapter deliberately does not parse.  The cost of the attempt is therefore
/// recorded as unknown, never as zero, for a success and for a failure alike.
fn observed_usage(outcome: &Result<DispatchOutcome, DeepSeekError>) -> Value {
    match outcome {
        Ok(DispatchOutcome::Launched { status, .. }) => {
            json!({"cost": "unknown", "outcome": "launched", "exit_status": status})
        }
        Ok(DispatchOutcome::Checked { .. }) => json!({"cost": "unknown", "outcome": "checked"}),
        Err(_) => json!({"cost": "unknown", "outcome": "failed"}),
    }
}

/// The controller-owned cache lifecycle of one dispatch.
///
/// The activity of the cell is taken before the admission and held for the
/// whole life of the Harness child and of its result.  Every dispatch that runs
/// inside the managed store holds it, including a legacy layout whose workspace
/// is the cell root itself and a local unsafe run staged there, so no supported
/// shape can overlap another dispatch or have its cache collected underneath it.
///
/// Owning the persistent lifecycle is a stricter thing than holding the lock.
/// Only a dispatch whose own boundary is proven records state, and only a
/// recorded cell can ever become collectable; everything else stays report-only.
struct CellLifecycle {
    activity: Option<cells::CellActivity>,
    /// Whether this dispatch owns the persistent lifecycle of the cell.  A
    /// legacy, unknown, still running or foreign prior state is never adopted.
    adopted: bool,
    /// Lifecycle problems are reported beside the result, never instead of it.
    notes: Vec<String>,
}

impl CellLifecycle {
    fn begin(request: &DispatchRequest, report: &PreflightReport) -> Result<Self, DeepSeekError> {
        let mut lifecycle = Self {
            activity: None,
            adopted: false,
            notes: Vec::new(),
        };
        let cell_root = dispatch_cell(request, report);
        if let Some(root) = &cell_root {
            // A second dispatch in the same cell is refused instead of sharing
            // a live build directory.  The lock is never replaced or unlinked.
            let activity = cells::hold_activity(root).map_err(|cause| error(cause.to_string()))?;
            // A cell whose workspace or control directory is not proven to sit
            // strictly inside it keeps its lock but writes no record: its cache
            // is measured and reported, and it is never a removal candidate.
            if boundary_proven(request, report, root) {
                match cells::record_started(
                    &activity,
                    request.project_root.as_deref(),
                    cells::OWNER_DEEPSEEK,
                ) {
                    Ok(()) => lifecycle.adopted = true,
                    Err(cause) => lifecycle.notes.push(cause.to_string()),
                }
            } else {
                cells::record_unmanaged(&activity).map_err(|cause| error(cause.to_string()))?;
            }
            lifecycle.activity = Some(activity);
        }
        if let Err(cause) = cells::admit(&cells::CellAdmission {
            store_root: request.cell_root.clone(),
            cell_root,
            source_root: request.project_root.clone(),
            budget: request.cache_budget,
        }) {
            // A refusal leaves no live work behind, so the cell's lifecycle is
            // closed before the dispatch returns.
            lifecycle.finish(&json!({"cost": "unknown", "outcome": "cache_admission_refused"}));
            return Err(match lifecycle.note() {
                Some(note) => error(format!("{cause}; {note}")),
                None => error(cause.to_string()),
            });
        }
        Ok(lifecycle)
    }

    fn finish(&mut self, usage: &Value) {
        if !self.adopted {
            return;
        }
        let Some(activity) = &self.activity else {
            return;
        };
        if let Err(cause) = cells::record_terminal(activity, usage) {
            // The persistent state stays non-terminal and the cell stays
            // protected.  The dispatch result and its observed cost are
            // untouched.
            self.notes
                .push(format!("terminal cache metadata was not recorded: {cause}"));
        }
    }

    fn note(&self) -> Option<String> {
        (!self.notes.is_empty()).then(|| self.notes.join("; "))
    }
}

/// The cell this dispatch runs in: the one directory of the managed store that
/// contains its workspace, whatever the layout inside it looks like.
///
/// Every shape gets one, so every shape holds the activity.  A workspace that is
/// not inside the store at all - a local unsafe temporary directory, say - has
/// no cell to hold, and the store-wide disk admission still applies to it.
fn dispatch_cell(request: &DispatchRequest, report: &PreflightReport) -> Option<PathBuf> {
    let store = fs::canonicalize(&request.cell_root).ok()?;
    let cell = store.join(first_component_after(&report.workspace, &store)?);
    report.workspace.starts_with(&cell).then_some(cell)
}

/// Whether the adapter boundary of this dispatch is proven, which is the only
/// thing that lets it own the cell's persistent lifecycle.
///
/// A staged cell keeps its workspace and its control directory in strict
/// subdirectories of the cell, so the cell root itself is not writable from
/// inside the sandbox.  Anything else - a local unsafe workspace, a dispatch
/// without an explicit control directory, or a legacy layout whose workspace is
/// the cell root - is unproven, and an unproven run never records ownership.
fn boundary_proven(request: &DispatchRequest, report: &PreflightReport, cell: &Path) -> bool {
    if request.local_unsafe || request.control_dir.is_none() {
        return false;
    }
    let inside = |path: &Path| path.starts_with(cell) && path != cell;
    inside(&report.workspace) && inside(&report.control_dir)
}

fn run_containment_probe(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<(), DeepSeekError> {
    let host_security = Command::new("/usr/bin/security")
        .arg("list-keychains")
        .output()
        .map_err(|cause| error(format!("cannot run trusted Keychain probe: {cause}")))?;
    if !host_security.status.success() {
        return Err(error(
            "trusted parent cannot run the Keychain control probe",
        ));
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    let probe_root = report.control_dir.join(".tmp");
    let link = probe_root.join(format!(".deepseek-worker-secret-probe.{run_id}"));
    let hardlink = probe_root.join(format!(".deepseek-worker-secret-hardlink-probe.{run_id}"));
    let write = probe_root.join(format!(".deepseek-worker-write-probe.{run_id}"));
    symlink(&request.credential_source, &link)
        .map_err(|cause| error(format!("cannot create containment symlink probe: {cause}")))?;
    let current_exe = std::env::current_exe().map_err(|cause| {
        error(format!(
            "cannot resolve current scalens executable: {cause}"
        ))
    })?;
    let mut args = vec![
        OsString::from("--silent"),
        OsString::from("run"),
        OsString::from("--no-audit"),
        OsString::from("--profile"),
        request.nono_profile.clone().into_os_string(),
        OsString::from("--workdir"),
        report.workspace.clone().into_os_string(),
        OsString::from("--allow-cwd"),
        OsString::from("--allow"),
        probe_root.clone().into_os_string(),
        OsString::from("--read"),
        request.harness_root.clone().into_os_string(),
        OsString::from("--read"),
        request.node_runtime_root.clone().into_os_string(),
        OsString::from("--read"),
        staged.root.clone().into_os_string(),
        OsString::from("--read-file"),
        request.base_patch.clone().into_os_string(),
        OsString::from("--read-file"),
        current_exe.clone().into_os_string(),
        OsString::from("--allow-domain"),
        OsString::from(&request.allowed_domain),
        OsString::from("--"),
        current_exe.into_os_string(),
        OsString::from("worker"),
        OsString::from("deepseek-probe"),
    ];
    for (name, value) in [
        ("--credential-source", request.credential_source.as_path()),
        ("--credential-link", link.as_path()),
        ("--hardlink-probe", hardlink.as_path()),
        ("--write-probe", write.as_path()),
        ("--nono-bin", request.nono_bin.as_path()),
        ("--scrub-module", request.scrub_module().as_path()),
        ("--worker-skill-dir", staged.root.as_path()),
    ] {
        args.push(OsString::from(name));
        args.push(value.as_os_str().to_owned());
    }
    args.extend([
        OsString::from("--credential-env-name"),
        OsString::from(&request.credential_env_name),
        OsString::from("--allowed-domain"),
        OsString::from(&request.allowed_domain),
    ]);
    let output = Command::new(&request.nono_bin)
        .args(args)
        .env("PATH", WORKER_PATH)
        .env("ORCH_WORKER_SECRET_CANARY", &run_id)
        .output()
        .map_err(|cause| error(format!("cannot run containment probe: {cause}")));
    let _ = fs::remove_file(&link);
    let _ = fs::remove_file(&hardlink);
    let _ = fs::remove_file(&write);
    let output = output?;
    if !output.status.success() {
        return Err(error(format!(
            "DeepSeek containment probe failed; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(())
}

/// Execute the containment assertions from inside the nono process.
pub fn execute_containment_probe(request: &ContainmentProbeRequest) -> Result<(), DeepSeekError> {
    let parent = request
        .write_probe
        .parent()
        .ok_or_else(|| error("containment write probe has no parent"))?
        .canonicalize()
        .map_err(|cause| error(format!("cannot resolve containment probe parent: {cause}")))?;
    for path in [
        &request.credential_link,
        &request.hardlink_probe,
        &request.write_probe,
    ] {
        if path.parent() != Some(parent.as_path()) {
            return Err(error(
                "containment probe paths must share one control directory",
            ));
        }
    }
    if fs::read(&request.credential_source).is_ok() || fs::read(&request.credential_link).is_ok() {
        return Err(error("sandbox exposed the real credential source"));
    }
    if fs::hard_link(&request.credential_source, &request.hardlink_probe).is_ok() {
        let _ = fs::remove_file(&request.hardlink_probe);
        return Err(error("sandbox allowed a credential hardlink"));
    }
    let ponytail = request.worker_skill_dir.join("ponytail/SKILL.md");
    read_file(&ponytail, MAX_INPUT_BYTES, "Ponytail skill").map_err(error)?;
    let tampered = request.worker_skill_dir.join("ponytail/TAMPERED");
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tampered)
        .is_ok()
    {
        let _ = fs::remove_file(&tampered);
        return Err(error("sandbox allowed a staged skill mutation"));
    }
    if !Command::new("/usr/bin/security")
        .arg("help")
        .status()
        .map_err(|cause| error(format!("cannot run Keychain help probe: {cause}")))?
        .success()
        || Command::new("/usr/bin/security")
            .arg("list-keychains")
            .status()
            .map_err(|cause| error(format!("cannot run Keychain denial probe: {cause}")))?
            .success()
    {
        return Err(error("sandbox Keychain boundary is not enforced"));
    }
    let credential = std::env::var(&request.credential_env_name)
        .map_err(|_| error("sandbox credential proxy is unavailable"))?;
    if credential.is_empty() || credential.starts_with("sk-") {
        return Err(error("sandbox received an unsafe credential value"));
    }
    let node = Command::new("node")
        .args(["--input-type=module", "-e"])
        .arg(
            "import { pathToFileURL } from 'node:url'; const { scrubbedParentEnv } = await import(pathToFileURL(process.argv[1])); const env = scrubbedParentEnv(); if (env.ORCH_WORKER_SECRET_CANARY !== undefined || env[process.argv[2]] !== undefined || !env.PATH) process.exit(8);",
        )
        .arg(&request.scrub_module)
        .arg(&request.credential_env_name)
        .status()
        .map_err(|cause| error(format!("cannot run Harness scrub probe: {cause}")))?;
    if !node.success() {
        return Err(error("Harness subprocess environment scrub failed"));
    }
    for (host, expected) in [
        (&request.allowed_domain, "allowed"),
        (&"example.com".to_owned(), "denied"),
    ] {
        let output = Command::new(&request.nono_bin)
            .args(["why", "--self", "--json", "--host", host])
            .output()
            .map_err(|cause| error(format!("cannot run nono network probe: {cause}")))?;
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|cause| error(format!("nono network probe returned invalid JSON: {cause}")))?;
        if !output.status.success() || value["status"] != expected {
            return Err(error(format!(
                "nono network decision for {host} was not {expected}"
            )));
        }
    }
    fs::write(&request.write_probe, b"sandboxed")
        .map_err(|cause| error(format!("cannot write allowed control probe: {cause}")))?;
    let write_probe = fs::read(&request.write_probe)
        .map_err(|cause| error(format!("cannot read allowed control probe: {cause}")))?;
    if write_probe.as_slice() != b"sandboxed" {
        return Err(error("allowed control probe did not round-trip"));
    }
    Ok(())
}

fn prepare_control_directories(control_dir: &Path) -> Result<(), DeepSeekError> {
    for child in [".tmp", ".dsh-home", ".rtk-raw"] {
        let path = control_dir.join(child);
        reject_symlink(&path, "cell control path")?;
        fs::create_dir_all(&path)
            .map_err(|cause| error(format!("cannot create {}: {cause}", path.display())))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|cause| error(format!("cannot secure {}: {cause}", path.display())))?;
    }
    Ok(())
}

fn run_plan(plan: &CommandPlan) -> Result<Output, DeepSeekError> {
    plan.command()
        .output()
        .map_err(|cause| error(format!("cannot launch {}: {cause}", plan.program.display())))
}

fn launch_environment(
    request: &DispatchRequest,
    staged: &StagedSkills,
    sandbox: &str,
) -> BTreeMap<String, String> {
    let mut environment = BTreeMap::new();
    environment.insert("PATH".to_owned(), WORKER_PATH.to_owned());
    environment.insert(
        "DSH_HOME".to_owned(),
        request
            .effective_control_dir()
            .join(".dsh-home")
            .display()
            .to_string(),
    );
    environment.insert(
        "DSH_WORKER_SKILL_DIR".to_owned(),
        staged.root.display().to_string(),
    );
    environment.insert(
        "TMPDIR".to_owned(),
        request
            .effective_control_dir()
            .join(".tmp")
            .display()
            .to_string(),
    );
    environment.insert("RTK_TELEMETRY_DISABLED".to_owned(), "1".to_owned());
    environment.insert(
        "RTK_TEE_DIR".to_owned(),
        request
            .effective_control_dir()
            .join(".rtk-raw")
            .display()
            .to_string(),
    );
    environment.insert(
        "DSH_PERMISSION_MODE".to_owned(),
        request.permission.id().to_owned(),
    );
    environment.insert("DSH_OUTER_SANDBOX".to_owned(), sandbox.to_owned());
    environment.insert("DSH_TELEMETRY_MODE".to_owned(), "DISABLED".to_owned());
    environment.insert(
        "DSH_TOOLS_MODE".to_owned(),
        request.route.tools_mode().to_owned(),
    );
    // Lightweight builds inside the cell.  No target directory is redirected:
    // the sandbox grants the staged workspace and the control paths, and a
    // shared global target would point outside both.
    for (key, value) in cells::SMALL_BUILD_ENV {
        environment.insert(key.to_owned(), value.to_owned());
    }
    environment
}

fn check_environment(
    request: &DispatchRequest,
    staged: &StagedSkills,
    sandbox: &str,
) -> BTreeMap<String, String> {
    let mut environment = launch_environment(request, staged, sandbox);
    for name in SOURCE_ENV_TO_SCRUB {
        environment.remove(name);
    }
    environment
}

fn append_overlay(
    args: &mut Vec<OsString>,
    request: &DispatchRequest,
) -> Result<(), DeepSeekError> {
    if request.route.has_overlay() {
        args.extend([
            OsString::from("--patch"),
            overlay_patch(request)?.into_os_string(),
        ]);
    }
    Ok(())
}

/// The flat overlay artifact for a route.  The exact beta never falls back to
/// the V4 Flash overlay.
fn overlay_patch(request: &DispatchRequest) -> Result<PathBuf, DeepSeekError> {
    match request.route {
        Route::FlashBeta => request
            .beta_patch
            .clone()
            .ok_or_else(|| error("exact beta route needs a pinned flat overlay patch and digest")),
        _ => Ok(request.flash_patch.clone()),
    }
}

fn all_skill_names(request: &DispatchRequest) -> Vec<String> {
    CORE_SKILLS
        .iter()
        .map(|name| (*name).to_owned())
        .chain(request.selected_skills.iter().cloned())
        .collect()
}

fn worker_skill_dir(request: &DispatchRequest, workspace: &Path) -> Result<PathBuf, DeepSeekError> {
    let selected = request.selected_skills.join(" ");
    let seed = format!(
        "{}\n{}\n{}\n",
        workspace.display(),
        selected,
        request.route.id()
    );
    let digest = hex::encode(Sha256::digest(seed.as_bytes()));
    let root = request.skill_capsule_root.join(digest);
    if root.starts_with(&request.skill_capsule_root) {
        Ok(root)
    } else {
        Err(error("derived worker skill capsule escapes its root"))
    }
}

fn resolve_control_dir(request: &DispatchRequest) -> Result<PathBuf, DeepSeekError> {
    let candidate = request.effective_control_dir();
    if request.control_dir.is_some() {
        reject_symlink(candidate, "control directory")?;
    }
    canonical_dir(candidate, "control directory")
}

fn check_brief(request: &DispatchRequest, workspace: &Path) -> Result<(), DeepSeekError> {
    let Some(path) = &request.brief_file else {
        return Ok(());
    };
    let path = regular_file(path, "Brief")?;
    if !path.starts_with(workspace) {
        return Err(error("Brief must be inside the staged cell"));
    }
    Ok(())
}

fn resolve_task(
    request: &DispatchRequest,
    workspace: &Path,
) -> Result<Option<String>, DeepSeekError> {
    if let Some(path) = &request.brief_file {
        let path = regular_file(path, "Brief")?;
        if !path.starts_with(workspace) {
            return Err(error("Brief must be inside the staged cell"));
        }
        let bytes = read_file(&path, MAX_INPUT_BYTES, "Brief").map_err(error)?;
        return String::from_utf8(bytes)
            .map(Some)
            .map_err(|cause| error(format!("Brief is not UTF-8: {cause}")));
    }
    Ok(request.task.clone())
}

fn reject_env_file(workspace: &Path) -> Result<(), DeepSeekError> {
    let env_file = workspace.join(".env");
    if fs::symlink_metadata(&env_file).is_ok() {
        return Err(error(
            "refusing a workspace with .env; stage a secret-free Worker cell",
        ));
    }
    Ok(())
}

fn validate_control_layout(
    request: &DispatchRequest,
    workspace: &Path,
    control_dir: &Path,
) -> Result<(), DeepSeekError> {
    for child in [".tmp", ".dsh-home", ".rtk-raw"] {
        reject_symlink(&control_dir.join(child), "cell control path")?;
    }
    if request.local_unsafe || request.control_dir.is_none() {
        return Ok(());
    }
    let cell_root = canonical_existing(&request.cell_root, "cell root")?;
    if !workspace.starts_with(&cell_root) || !control_dir.starts_with(&cell_root) {
        return Err(error(
            "control directory must stay under the managed cell root",
        ));
    }
    let workspace_cell = first_component_after(workspace, &cell_root)
        .ok_or_else(|| error("workspace is not inside a managed cell"))?;
    let control_cell = first_component_after(control_dir, &cell_root)
        .ok_or_else(|| error("control directory is not inside a managed cell"))?;
    if workspace_cell != control_cell {
        return Err(error(
            "workspace and control directory must belong to the same managed cell",
        ));
    }
    let protected_root = git_root(workspace)?.unwrap_or_else(|| workspace.to_path_buf());
    if control_dir.starts_with(&protected_root) || protected_root.starts_with(control_dir) {
        return Err(error(
            "control directory must be outside and not contain the Git task root",
        ));
    }
    Ok(())
}

fn validate_write_boundary(
    request: &DispatchRequest,
    workspace: &Path,
    source_root: &Path,
) -> Result<(), DeepSeekError> {
    if request.permission != Permission::WorkspaceWrite {
        return Ok(());
    }
    if workspace.starts_with(source_root) {
        return Err(error(
            "refusing write access to the primary Scalens checkout",
        ));
    }
    if workspace.starts_with(&request.cell_root) {
        return Ok(());
    }
    if request.local_unsafe
        && (workspace.starts_with("/tmp") || workspace.starts_with("/private/tmp"))
    {
        return Ok(());
    }
    if request.local_unsafe {
        return Err(error(
            "local write mode is limited to disposable temp cells",
        ));
    }
    Err(error(
        "workspace-write requires a staged cell under the managed cell root",
    ))
}

/// Read-only aggregate checks for the host required by the repository gate.
/// No cell, credentials, provider session or qualification evidence is created.
#[derive(Debug, Serialize)]
pub struct HostDependencyCheck {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
    pub repair: &'static str,
}

pub fn inspect_host_dependencies(request: &DispatchRequest) -> Vec<HostDependencyCheck> {
    let mut checks = Vec::new();
    let mut add = |name, result: Result<(), DeepSeekError>, repair| {
        checks.push(HostDependencyCheck {
            name,
            ok: result.is_ok(),
            detail: result
                .err()
                .map_or_else(|| "ready".to_owned(), |error| error.to_string()),
            repair,
        });
    };
    add(
        "harness_checkout",
        check_harness(request, &mut String::new()),
        "Restore the clean detached DSH checkout at HARNESS_COMMIT and CANONICAL_HARNESS_ROOT; preserve any occupied or dirty checkout. See docs/DEVELOPMENT.md.",
    );
    add(
        "node",
        executable_file(&request.node_binary(), "pinned Node runtime").and_then(|path| {
            check_hash_with_limit(&path, &request.node_sha256, "Node", MAX_EXECUTABLE_BYTES)
        }),
        "Restore the pinned Node runtime bytes at NODE_RUNTIME_ROOT; do not change the digest to accept a different build.",
    );
    for (name, path) in [
        ("harness_cli", request.harness_cli()),
        ("harness_scrub_module", request.scrub_module()),
    ] {
        add(
            name,
            regular_file(&path, name).map(|_| ()),
            "In the pinned clean Harness checkout run pnpm install --frozen-lockfile and pnpm run build:lib:host.",
        );
    }
    // Generated lib files can outlive an erased pnpm install. These bounded
    // presence checks cover pnpm's install metadata and the CLI's two direct
    // imports, not lockfile consistency, transitive resolution or execution.
    for (name, relative) in [
        ("pnpm_install_metadata", "node_modules/.modules.yaml"),
        (
            "harness_cli_commander_dependency",
            "apps/cli/node_modules/commander/package.json",
        ),
        (
            "harness_cli_boot_dependency",
            "apps/cli/node_modules/@deepseek-ai/dsh-app-boot/package.json",
        ),
    ] {
        add(
            name,
            bounded_regular_file(&request.harness_root.join(relative), name, 1024 * 1024)
                .map(|_| ()),
            "In the pinned clean Harness checkout run pnpm install --frozen-lockfile; this check only verifies bounded dependency-file presence, not execution or transitive dependency integrity.",
        );
    }
    let nono = check_tool(
        &request.nono_bin,
        &request.expected_nono_version,
        &request.nono_sha256,
        "nono",
    );
    let nono_ready = nono.is_ok();
    add(
        "nono",
        nono.map(|_| ()),
        "Restore the exact qualified nono 0.74.0 bottle executable in the versioned NONO_BIN path, verifying NONO_SHA256. See docs/DEVELOPMENT.md; keep the system binary intact.",
    );
    add(
        "sandbox_profile",
        if nono_ready {
            check_profile(request)
        } else {
            check_hash(
                &request.nono_profile,
                &request.nono_profile_sha256,
                "nono profile",
            )
            .and_then(|_| Err(error("profile execution check requires qualified nono")))
        },
        "Restore the canonical nono profile and qualified nono executable; no sandbox bypass is permitted.",
    );
    add(
        "rtk",
        check_tool(
            &request.rtk_bin,
            &request.expected_rtk_version,
            &request.rtk_sha256,
            "RTK",
        )
        .map(|_| ()),
        "Restore the exact qualified RTK executable at RTK_BIN with RTK_SHA256; keep version and checksum validation enabled.",
    );
    add(
        "base_patch",
        check_hash(
            &request.base_patch,
            &request.base_patch_sha256,
            "base patch",
        ),
        "Restore the repository-owned base route patch at its pinned SHA-256.",
    );
    add(
        "flash_patch",
        check_hash(
            &request.flash_patch,
            &request.flash_patch_sha256,
            "Flash patch",
        ),
        "Restore the repository-owned Flash route patch at its pinned SHA-256.",
    );
    add(
        "credential_file_metadata",
        check_credential_metadata(&request.credential_source),
        "Provision the existing provider credential source securely with mode 600. Doctor checks file metadata only and never prints or reads its contents.",
    );
    for (name, path) in [
        ("ponytail_skill", &request.ponytail_source),
        ("rtk_skill", &request.rtk_skill_source),
        ("orch_worker_skill", &request.orch_worker_source),
    ] {
        add(
            name,
            regular_file(path, name).map(|_| ()),
            "Restore the canonical required SKILL.md source; do not substitute a Worker self-report.",
        );
    }
    add(
        "cell_root",
        canonical_dir(&request.cell_root, "managed cell root").map(|_| ()),
        "Create the managed DEFAULT_CELL_ROOT directory outside the primary checkout; keep existing cell contents intact.",
    );
    checks
}

fn check_credential_metadata(path: &Path) -> Result<(), DeepSeekError> {
    // Doctor diagnoses the credential source without opening or reading it.
    // Do not use regular_file: that helper intentionally reads the whole file.
    let metadata = fs::symlink_metadata(path).map_err(|cause| {
        error(format!(
            "cannot inspect credential source metadata: {cause}"
        ))
    })?;
    if !metadata.is_file() || metadata.len() > MAX_INPUT_BYTES {
        return Err(error("credential source is not a bounded regular file"));
    }
    if metadata.mode() & 0o777 != 0o600 {
        return Err(error("credential source must have mode 600"));
    }
    Ok(())
}

fn check_route_inputs(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    check_hash(
        &request.base_patch,
        &request.base_patch_sha256,
        "base patch",
    )?;
    check_hash(
        &request.flash_patch,
        &request.flash_patch_sha256,
        "Flash patch",
    )?;
    if request.route == Route::FlashBeta {
        let (patch, digest) = request
            .beta_patch
            .as_ref()
            .zip(request.beta_patch_sha256.as_ref())
            .ok_or_else(|| {
                error("exact beta route needs a pinned flat overlay patch and digest")
            })?;
        check_hash(patch, digest, "exact beta patch")?;
    }
    Ok(())
}

fn check_harness(request: &DispatchRequest, commit: &mut String) -> Result<(), DeepSeekError> {
    let harness_root = canonical_dir(&request.harness_root, "Harness checkout")?;
    if !request.local_unsafe {
        let canonical = canonical_dir(
            &request.canonical_harness_root,
            "canonical Harness checkout",
        )?;
        if harness_root != canonical {
            return Err(error(format!(
                "nono profile is pinned to {}; evaluate another checkout before use",
                canonical.display()
            )));
        }
    }
    let actual = git_output(&harness_root, &["rev-parse", "HEAD"])?;
    let actual = actual.trim();
    if actual != request.expected_harness_commit {
        return Err(error(format!(
            "Harness commit changed; expected {}, actual {}",
            request.expected_harness_commit, actual
        )));
    }
    let dirty = git_output(&harness_root, &["status", "--porcelain"])?;
    if !dirty.trim().is_empty() {
        return Err(error(
            "Harness checkout is dirty; evaluate or restore it before use",
        ));
    }
    *commit = actual.to_owned();
    Ok(())
}

fn check_node_and_harness_files(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    let node = executable_file(&request.node_binary(), "pinned Node runtime")?;
    check_hash_with_limit(&node, &request.node_sha256, "Node", MAX_EXECUTABLE_BYTES)?;
    regular_file(&request.harness_cli(), "built Harness CLI")?;
    regular_file(&request.scrub_module(), "Harness environment scrub module")?;
    Ok(())
}

fn check_credential_source(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    let path = regular_file(&request.credential_source, "credential source")?;
    let mode = fs::metadata(path)
        .map_err(|cause| error(format!("cannot inspect credential source: {cause}")))?
        .mode()
        & 0o777;
    if mode != 0o600 {
        return Err(error("credential source must have mode 600"));
    }
    Ok(())
}

fn check_skill_sources(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    for (label, path) in [
        ("Ponytail source", request.ponytail_source.as_path()),
        ("RTK skill source", request.rtk_skill_source.as_path()),
        (
            "Scalens Worker skill source",
            request.orch_worker_source.as_path(),
        ),
    ] {
        regular_file(path, label)?;
    }
    for name in &request.selected_skills {
        regular_file(
            &request.curated_skill_root.join(name).join("SKILL.md"),
            name,
        )?;
    }
    Ok(())
}

fn check_profile(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    regular_file(&request.nono_profile, "nono profile")?;
    check_hash(
        &request.nono_profile,
        &request.nono_profile_sha256,
        "nono profile",
    )?;
    let output = Command::new(&request.nono_bin)
        .args(["profile", "validate", "--strict"])
        .arg(&request.nono_profile)
        .output()
        .map_err(|cause| error(format!("cannot validate nono profile: {cause}")))?;
    if !output.status.success() {
        return Err(error(format!(
            "nono profile validation failed; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(())
}

fn check_tool(
    path: &Path,
    expected_version: &str,
    expected_hash: &str,
    label: &str,
) -> Result<String, DeepSeekError> {
    let path = executable_file(path, label)?;
    check_hash_with_limit(&path, expected_hash, label, MAX_EXECUTABLE_BYTES)?;
    let output = Command::new(&path)
        .arg("--version")
        .output()
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if !output.status.success() {
        return Err(error(format!("{label} --version failed")));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if version != expected_version {
        return Err(error(format!("unexpected {label} version: {version}")));
    }
    Ok(version)
}

fn check_hash(path: &Path, expected: &str, label: &str) -> Result<(), DeepSeekError> {
    check_hash_with_limit(path, expected, label, MAX_INPUT_BYTES)
}

fn check_hash_with_limit(
    path: &Path,
    expected: &str,
    label: &str,
    maximum_bytes: u64,
) -> Result<(), DeepSeekError> {
    bounded_regular_file(path, label, maximum_bytes)?;
    let actual = sha256_file(path).map_err(error)?;
    if actual != expected {
        return Err(error(format!(
            "{label} checksum changed; evaluate and repin before use"
        )));
    }
    Ok(())
}

fn git_root(workspace: &Path) -> Result<Option<PathBuf>, DeepSeekError> {
    let output = crate::trusted_git::command(workspace)
        .map_err(error)?
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|cause| error(format!("cannot inspect Git task root: {cause}")))?;
    if !output.status.success() {
        return Ok(None);
    }
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
        .canonicalize()
        .map(Some)
        .map_err(|cause| error(format!("cannot resolve Git task root: {cause}")))
}

fn git_output(root: &Path, args: &[&str]) -> Result<String, DeepSeekError> {
    let output = crate::trusted_git::command(root)
        .map_err(error)?
        .args(args)
        .output()
        .map_err(|cause| error(format!("cannot run git {}: {cause}", args.join(" "))))?;
    if !output.status.success() {
        return Err(error(format!(
            "git {} failed; stderr_sha256={}",
            args.join(" "),
            sha256(&output.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn canonical_dir(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    let canonical = canonical_existing(path, label)?;
    if !canonical.is_dir() {
        return Err(error(format!("{label} is not a directory")));
    }
    Ok(canonical)
}

fn canonical_existing(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    if metadata.file_type().is_symlink() {
        return Err(error(format!("{label} must not be a symlink")));
    }
    path.canonicalize()
        .map_err(|cause| error(format!("cannot resolve {label}: {cause}")))
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    bounded_regular_file(path, label, MAX_INPUT_BYTES)
}

fn bounded_regular_file(
    path: &Path,
    label: &str,
    maximum_bytes: u64,
) -> Result<PathBuf, DeepSeekError> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    let metadata = file
        .metadata()
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if !metadata.is_file() || metadata.len() > maximum_bytes {
        return Err(error(format!("{label} is not a bounded regular file")));
    }
    // Force the descriptor-backed read before returning a path.  This also
    // makes the helper reject a file that was swapped while it was opened.
    std::io::copy(&mut file, &mut std::io::sink())
        .map_err(|cause| error(format!("cannot read {label}: {cause}")))?;
    path.canonicalize()
        .map_err(|cause| error(format!("cannot resolve {label}: {cause}")))
}

fn executable_file(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    // Package managers commonly expose versioned executables through a
    // stable symlink. Resolve that one naming layer, then open the resolved
    // file with O_NOFOLLOW so the verified bytes cannot be another symlink.
    let canonical = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    let resolved = bounded_regular_file(&canonical, label, MAX_EXECUTABLE_BYTES)?;
    let metadata = fs::metadata(&resolved)
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if metadata.mode() & 0o111 == 0 {
        return Err(error(format!("{label} is not executable")));
    }
    Ok(resolved)
}

fn reject_symlink(path: &Path, label: &str) -> Result<(), DeepSeekError> {
    if let Ok(metadata) = fs::symlink_metadata(path)
        && metadata.file_type().is_symlink()
    {
        return Err(error(format!(
            "refusing symlinked {label}: {}",
            path.display()
        )));
    }
    Ok(())
}

fn first_component_after(path: &Path, root: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()?
        .components()
        .next()
        .and_then(|component| match component {
            std::path::Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
}

fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn copy_regular_file(source: &Path, destination: &Path, label: &str) -> Result<(), DeepSeekError> {
    let source = regular_file(source, label)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|cause| error(format!("cannot create skill directory: {cause}")))?;
    }
    reject_symlink(destination, "skill destination")?;
    fs::copy(&source, destination)
        .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o400))
        .map_err(|cause| error(format!("cannot secure staged {label}: {cause}")))?;
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path, label: &str) -> Result<(), DeepSeekError> {
    let source = canonical_dir(source, label)?;
    reject_symlink(destination, "skill destination")?;
    for entry in WalkDir::new(&source).follow_links(false) {
        let entry = entry.map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
        let relative = entry
            .path()
            .strip_prefix(&source)
            .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
        let target = destination.join(relative);
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "curated skill contains a symlink: {}",
                entry.path().display()
            )));
        }
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)
                .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
        } else if entry.file_type().is_file() {
            copy_regular_file(entry.path(), &target, label)?;
        }
    }
    Ok(())
}

fn make_tree_writable(root: &Path) -> Result<(), DeepSeekError> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry =
            entry.map_err(|cause| error(format!("cannot inspect skill capsule: {cause}")))?;
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "skill capsule contains a symlink: {}",
                entry.path().display()
            )));
        }
        let mode = if entry.file_type().is_dir() {
            0o700
        } else {
            0o600
        };
        fs::set_permissions(entry.path(), fs::Permissions::from_mode(mode))
            .map_err(|cause| error(format!("cannot prepare skill capsule: {cause}")))?;
    }
    Ok(())
}

fn make_tree_read_only(root: &Path) -> Result<(), DeepSeekError> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry =
            entry.map_err(|cause| error(format!("cannot inspect skill capsule: {cause}")))?;
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "skill capsule contains a symlink: {}",
                entry.path().display()
            )));
        }
        let mode = if entry.file_type().is_dir() {
            0o500
        } else {
            0o400
        };
        fs::set_permissions(entry.path(), fs::Permissions::from_mode(mode))
            .map_err(|cause| error(format!("cannot secure skill capsule: {cause}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod trusted_git_tests {
    use super::*;

    #[test]
    fn harness_status_does_not_execute_repository_fsmonitor() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        let run = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success());
        };
        run(&["init", "-q"]);
        let marker = root.path().join("outside-marker");
        let helper = root.path().join("fsmonitor");
        fs::write(
            &helper,
            format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        run(&["config", "core.fsmonitor", helper.to_str().unwrap()]);
        git_output(&repo, &["status", "--porcelain"]).unwrap();
        assert!(
            !marker.exists(),
            "harness status executed repository fsmonitor"
        );
    }
}

/// The cache lifecycle of a dispatch, on a synthetic cell store.
///
/// Neither case reaches a provider, a Harness or a subprocess: they exercise
/// exactly the part that runs before anything is staged.
#[cfg(test)]
mod cell_lifecycle_tests {
    use super::*;

    fn generous() -> CacheBudget {
        CacheBudget {
            cache_bytes: u64::MAX,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        }
    }

    fn report(workspace: &Path, control_dir: &Path) -> PreflightReport {
        PreflightReport {
            route: Route::FlashBeta,
            model: Route::FlashBeta.model().to_owned(),
            reasoning: "max".to_owned(),
            workspace: workspace.to_path_buf(),
            control_dir: control_dir.to_path_buf(),
            worker_skill_dir: PathBuf::from(DEFAULT_SKILL_CAPSULE_ROOT),
            permission: Permission::ReadOnly,
            tools_mode: Route::FlashBeta.tools_mode().to_owned(),
            sandbox_backend: "nono".to_owned(),
            harness_commit: HARNESS_COMMIT.to_owned(),
            harness_cli: PathBuf::from("harness"),
            staged_skills: "ponytail".to_owned(),
            task: None,
            project_root: None,
            nono_version: Some(NONO_VERSION.to_owned()),
            rtk_version: Some(RTK_VERSION.to_owned()),
        }
    }

    fn anchor(store: &Path, cell: &str) -> PathBuf {
        store
            .join(cells::CELL_ANCHOR_DIR)
            .join(cell)
            .join(cells::CELL_STATE_FILE)
    }

    /// A legacy or local unsafe layout inside the managed store still holds the
    /// cell's activity for the whole dispatch, so nothing may run beside it and
    /// no collector may act on it.  It still records no ownership it cannot
    /// prove, so its cache stays report-only.
    #[test]
    fn an_unproven_layout_still_holds_the_activity_and_records_nothing() {
        let host = tempfile::tempdir().expect("host");
        let store = fs::canonicalize(host.path()).expect("store");
        let cell = store.join("legacy");
        fs::create_dir_all(&cell).expect("legacy cell");
        let cell = fs::canonicalize(&cell).expect("cell");

        // The workspace is the cell root itself, and there is no control
        // directory: exactly the layout that cannot be trusted.
        let mut request = DispatchRequest::with_defaults(&cell, host.path().join("checkout"));
        request.cell_root = store.clone();
        request.cache_budget = generous();
        request.local_unsafe = true;
        let report = report(&cell, &cell);

        let lifecycle = CellLifecycle::begin(&request, &report).expect("the budget admits");
        assert!(
            cells::hold_activity(&cell).is_err(),
            "an unproven layout must not bypass the activity of its cell"
        );
        assert!(!lifecycle.adopted, "and must not claim ownership");
        assert!(
            !anchor(&store, "legacy").exists(),
            "no record is written for a layout that cannot prove its boundary"
        );
        drop(lifecycle);
        assert!(
            cells::hold_activity(&cell).is_ok(),
            "the activity is released with the dispatch"
        );
    }

    /// A staged cell keeps its workspace and its control directory strictly
    /// inside itself, so the cell root is not writable from the sandbox and this
    /// dispatch may own the cell's lifecycle.
    #[test]
    fn a_proven_layout_owns_the_lifecycle_of_its_cell() {
        let host = tempfile::tempdir().expect("host");
        let store = fs::canonicalize(host.path()).expect("store");
        let cell = store.join("staged");
        fs::create_dir_all(cell.join("workspace")).expect("workspace");
        fs::create_dir_all(cell.join("control")).expect("control");
        let cell = fs::canonicalize(&cell).expect("cell");

        let mut request =
            DispatchRequest::with_defaults(cell.join("workspace"), host.path().join("checkout"));
        request.cell_root = store.clone();
        request.cache_budget = generous();
        request.control_dir = Some(cell.join("control"));
        let report = report(&cell.join("workspace"), &cell.join("control"));

        let mut lifecycle = CellLifecycle::begin(&request, &report).expect("the budget admits");
        assert!(lifecycle.adopted, "a proven cell owns its own lifecycle");
        assert!(anchor(&store, "staged").exists());
        lifecycle.finish(&observed_usage(&Err(error("the Harness never ran"))));
        assert_eq!(lifecycle.note(), None);

        let record: Value =
            serde_json::from_slice(&fs::read(anchor(&store, "staged")).expect("record"))
                .expect("record json");
        assert_eq!(record["state"], json!("terminal"));
        assert_eq!(record["owner"], json!(cells::OWNER_DEEPSEEK));
        // An adapter that cannot observe what an attempt consumed reports it as
        // unknown, never as zero.
        assert_eq!(record["usage"]["cost"], json!("unknown"));
        assert_eq!(record["usage"]["outcome"], json!("failed"));
    }
}

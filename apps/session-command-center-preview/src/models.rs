//! The one model registry.
//!
//! Which model families exist, the newest exact ID of each, how a host
//! resolves "latest" for a family, and which exact IDs are retired is data:
//! `modelFamilies` in the shipped route manifest, embedded here at build time.
//! A model release changes that data, usually through
//! `scalens models sync --apply`, and never code, tests or documentation.
//!
//! Code asks this module.  [`registry`] is the shipped registry; a caller that
//! holds another manifest, such as the validator or a test fixture, parses that
//! manifest's own registry with [`Registry::from_manifest`].
//!
//! A family is one of four resolver kinds:
//!
//! * `claude_alias`: Claude Code resolves the family alias (`opus`, `fable`) to
//!   its latest model at launch, and the bridge records the exact ID it
//!   observed.
//! * `codex_catalog`: the attested CLI's `codex debug models` catalog; the
//!   listed, non-upgraded slug of the family with the highest priority (the
//!   smallest `priority` value) is the latest.
//! * `opencode_catalog`: `opencode models` lists `provider/model` lines; the
//!   registry `latest` is used only while it is listed.
//! * `registry`: no host resolution; the registry `latest` is the answer.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};
use thiserror::Error;

/// The shipped route manifest.  Its `modelFamilies` object is the registry.
pub const SHIPPED_MANIFEST: &str =
    include_str!("../../../plugins/scalens/assets/capability-profiles.json");

/// Substantive delegated work through the Claude Code bridge.
pub const OPUS: &str = "opus";
/// The explicitly selected alternative through the Claude Code bridge.
pub const FABLE: &str = "fable";
/// Root, host-selected in Codex.
pub const ASTRA: &str = "astra";
/// The Codex Luna Worker and default independent reviewer.
pub const LUNA: &str = "luna";
/// Bounded checked tasks and review through native Codex.
pub const SOL: &str = "sol";
/// The opencode-go DeepSeek Flash reviewer.
pub const DEEPSEEK_FLASH: &str = "deepseek-flash";
/// The opencode-go GLM Flash reviewer.
pub const GLM_FLASH: &str = "glm-flash";
/// The Xiaomi reviewer on OpenCode Go.
pub const MIMO: &str = "mimo";
/// The public-input-only tertiary route.
pub const MUSE: &str = "muse";

/// Every family the code selects, dispatches or validates by name.  A
/// manifest registry must declare each of them.
pub const CODE_FAMILIES: [&str; 8] = [
    OPUS,
    FABLE,
    ASTRA,
    LUNA,
    DEEPSEEK_FLASH,
    GLM_FLASH,
    MIMO,
    MUSE,
];

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ModelError {
    #[error("model registry is invalid: {0}")]
    Invalid(String),
    #[error("unknown model family: {0}")]
    UnknownFamily(String),
    /// A host could not name the latest exact ID of a family.  Nothing may be
    /// launched on a guess.
    #[error(
        "model_unresolved: family {family}: {reason}; listed candidates: [{}]",
        .candidates.join(", ")
    )]
    Unresolved {
        family: String,
        reason: String,
        candidates: Vec<String>,
    },
}

fn invalid(message: impl Into<String>) -> ModelError {
    ModelError::Invalid(message.into())
}

/// How a host resolves the latest exact ID of a family.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Resolver {
    /// Claude Code resolves `alias` at launch.
    ClaudeAlias { alias: String },
    /// `codex debug models`.
    CodexCatalog,
    /// `opencode models`, filtered to the family provider.
    OpencodeCatalog,
    /// No host resolution.
    Registry,
}

impl Resolver {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ClaudeAlias { .. } => "claude_alias",
            Self::CodexCatalog => "codex_catalog",
            Self::OpencodeCatalog => "opencode_catalog",
            Self::Registry => "registry",
        }
    }
}

/// One model family of the registry.
#[derive(Clone, Debug)]
pub struct Family {
    name: String,
    effort_tier: String,
    provider: String,
    laboratory: Option<String>,
    latest: String,
    id_pattern: Regex,
    resolver: Resolver,
    retired: BTreeMap<String, String>,
    retired_prefixes: BTreeMap<String, String>,
}

impl PartialEq for Family {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.effort_tier == other.effort_tier
            && self.provider == other.provider
            && self.laboratory == other.laboratory
            && self.latest == other.latest
            && self.id_pattern.as_str() == other.id_pattern.as_str()
            && self.resolver == other.resolver
            && self.retired == other.retired
            && self.retired_prefixes == other.retired_prefixes
    }
}

impl Eq for Family {}

impl Family {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The manifest tier that limits this family's reasoning effort.
    pub fn effort_tier_name(&self) -> &str {
        &self.effort_tier
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// Model manufacturer, distinct from a gateway/billing provider.
    /// Historical manifests may omit it; omission never proves independence.
    pub fn laboratory(&self) -> Option<&str> {
        self.laboratory.as_deref()
    }

    /// The newest exact ID the registry knows for this family.
    pub fn latest(&self) -> &str {
        &self.latest
    }

    /// The anchored pattern every exact ID of this family matches.
    pub fn id_pattern(&self) -> &str {
        self.id_pattern.as_str()
    }

    pub const fn resolver(&self) -> &Resolver {
        &self.resolver
    }

    /// Whether `id` has the shape of an exact ID of this family.  A retired ID
    /// may still have that shape; see [`Family::retirement`].
    pub fn matches(&self, id: &str) -> bool {
        self.id_pattern.is_match(id)
    }

    /// Why this family retired `id`, if it did.
    pub fn retirement(&self, id: &str) -> Option<&str> {
        self.retired.get(id).map(String::as_str).or_else(|| {
            self.retired_prefixes
                .iter()
                .find(|(prefix, _)| id.starts_with(prefix.as_str()))
                .map(|(_, reason)| reason.as_str())
        })
    }

    /// Whether `id` is a dispatchable exact ID of this family.
    pub fn accepts(&self, id: &str) -> bool {
        self.matches(id) && self.retirement(id).is_none()
    }

    /// The latest exact ID in a `codex debug models` catalog.
    ///
    /// Only an entry with `visibility: list`, a null `upgrade`, an integer
    /// `priority` and a slug this family accepts is a candidate.  The candidate
    /// with the highest priority wins; Codex lists its picker by ascending
    /// `priority`, so that is the smallest value.  A tie, or no candidate at
    /// all, is refused with the family slugs the catalog did list.
    pub fn resolve_codex_catalog(&self, catalog: &Value) -> Result<String, ModelError> {
        let unresolved = |reason: &str, candidates: Vec<String>| ModelError::Unresolved {
            family: self.name.clone(),
            reason: reason.to_owned(),
            candidates,
        };
        if self.resolver != Resolver::CodexCatalog {
            return Err(unresolved(
                "the family does not resolve through the Codex catalog",
                Vec::new(),
            ));
        }
        let entries = catalog
            .as_array()
            .or_else(|| catalog.get("models").and_then(Value::as_array))
            .ok_or_else(|| unresolved("the Codex catalog is not a model list", Vec::new()))?;
        let mut listed = Vec::new();
        let mut best: Option<(i64, String)> = None;
        let mut tied = false;
        for entry in entries {
            let Some(slug) = entry.get("slug").and_then(Value::as_str) else {
                continue;
            };
            if !self.matches(slug) {
                continue;
            }
            listed.push(slug.to_owned());
            let eligible = entry.get("visibility").and_then(Value::as_str) == Some("list")
                && entry.get("upgrade") == Some(&Value::Null)
                && self.retirement(slug).is_none();
            let Some(priority) = entry.get("priority").and_then(Value::as_i64) else {
                continue;
            };
            if !eligible {
                continue;
            }
            match &best {
                Some((top, _)) if priority > *top => {}
                Some((top, _)) if priority == *top => tied = true,
                _ => {
                    best = Some((priority, slug.to_owned()));
                    tied = false;
                }
            }
        }
        listed.sort();
        match best {
            Some(_) if tied => Err(unresolved(
                "two listed slugs share the highest priority",
                listed,
            )),
            Some((_, slug)) => {
                let version = |id: &str| -> Option<Vec<u64>> {
                    id.strip_prefix("gpt-")?
                        .split('-')
                        .next()?
                        .split('.')
                        .map(str::parse::<u64>)
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .ok()
                };
                if let (Some(observed), Some(expected)) = (version(&slug), version(&self.latest))
                    && observed < expected
                {
                    return Err(unresolved(
                        "catalog would downgrade the registry latest; refresh native metadata",
                        listed,
                    ));
                }
                Ok(slug)
            }
            None => Err(unresolved(
                "no listed slug without an upgrade matches the family",
                listed,
            )),
        }
    }

    /// The registry latest when an `opencode models` listing offers it.
    ///
    /// A listing line is `provider/model`.  When the latest is not listed for
    /// the family provider, the call is refused with the family models that
    /// are listed, so Root can move the registry instead of guessing.
    pub fn resolve_opencode_catalog(&self, listing: &str) -> Result<String, ModelError> {
        let unresolved = |reason: String, candidates: Vec<String>| ModelError::Unresolved {
            family: self.name.clone(),
            reason,
            candidates,
        };
        if self.resolver != Resolver::OpencodeCatalog {
            return Err(unresolved(
                "the family does not resolve through the OpenCode catalog".to_owned(),
                Vec::new(),
            ));
        }
        let mut listed = false;
        let mut candidates = Vec::new();
        for line in listing.lines().map(str::trim) {
            if line.is_empty() || line.chars().any(char::is_whitespace) {
                continue;
            }
            let Some((provider, model)) = line.split_once('/') else {
                continue;
            };
            if provider != self.provider {
                continue;
            }
            if model == self.latest {
                listed = true;
            }
            if self.matches(model) {
                candidates.push(line.to_owned());
            }
        }
        if listed {
            return Ok(self.latest.clone());
        }
        candidates.sort();
        candidates.dedup();
        Err(unresolved(
            format!(
                "registry latest {}/{} is not listed",
                self.provider, self.latest
            ),
            candidates,
        ))
    }
}

/// A newer (or other) exact ID of a family than the registry names.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Drift {
    pub family: String,
    pub registry_latest: String,
    pub observed: String,
}

impl Drift {
    pub fn to_json(&self) -> Value {
        json!({
            "family": self.family,
            "registry_latest": self.registry_latest,
            "observed": self.observed,
        })
    }
}

/// A manifest-defined set of efforts and its normal choice for a model tier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffortTier {
    allowed: Vec<String>,
    default: String,
    max_requires_explicit_user_request: bool,
}

impl EffortTier {
    /// Effort levels this tier permits, in manifest order.
    pub fn allowed(&self) -> &[String] {
        &self.allowed
    }

    /// The tier's effort when no narrower choice is requested.
    pub fn default(&self) -> &str {
        &self.default
    }

    /// Whether a route may never select max implicitly for this tier.
    pub fn max_requires_explicit_user_request(&self) -> bool {
        self.max_requires_explicit_user_request
    }
}

/// The parsed model families and effort tiers of one manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registry {
    families: BTreeMap<String, Family>,
    effort_tiers: BTreeMap<String, EffortTier>,
}

const FAMILY_FIELDS: [&str; 9] = [
    "provider",
    "laboratory",
    "effortTier",
    "latest",
    "idPattern",
    "resolver",
    "alias",
    "retired",
    "retiredPrefixes",
];

fn normalized<'a>(
    object: &'a Map<String, Value>,
    field: &str,
    owner: &str,
) -> Result<&'a str, ModelError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| {
            !value.is_empty() && *value == value.trim() && !value.chars().any(char::is_control)
        })
        .ok_or_else(|| {
            invalid(format!(
                "{owner}.{field} must be a normalized non-empty string"
            ))
        })
}

fn rules(value: Option<&Value>, owner: &str) -> Result<BTreeMap<String, String>, ModelError> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or_else(|| invalid(format!("{owner} must map an identity to a reason")))?;
    object
        .iter()
        .map(|(key, reason)| {
            let reason = reason
                .as_str()
                .filter(|reason| {
                    !reason.is_empty()
                        && reason.bytes().all(|byte| {
                            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                        })
                })
                .ok_or_else(|| invalid(format!("{owner}.{key} must be a snake_case reason")))?;
            if key.is_empty() || key != key.trim() {
                return Err(invalid(format!("{owner} has an empty identity")));
            }
            Ok((key.clone(), reason.to_owned()))
        })
        .collect()
}

fn parse_effort_tiers(value: &Value) -> Result<BTreeMap<String, EffortTier>, ModelError> {
    let tiers = value
        .as_object()
        .filter(|tiers| !tiers.is_empty())
        .ok_or_else(|| invalid("effortTiers must be a non-empty object"))?;
    let mut parsed = BTreeMap::new();
    for (name, value) in tiers {
        let owner = format!("effortTiers.{name}");
        let tier = value
            .as_object()
            .ok_or_else(|| invalid(format!("{owner} must be an object")))?;
        let allowed = tier
            .get("allowed")
            .and_then(Value::as_array)
            .filter(|levels| !levels.is_empty())
            .ok_or_else(|| invalid(format!("{owner}.allowed must be a non-empty list")))?;
        let mut seen = BTreeSet::new();
        let mut levels = Vec::with_capacity(allowed.len());
        for level in allowed {
            let level = level
                .as_str()
                .filter(|level| ["low", "medium", "high", "xhigh", "max"].contains(level))
                .ok_or_else(|| invalid(format!("{owner}.allowed has an unknown effort")))?;
            if !seen.insert(level) {
                return Err(invalid(format!("{owner}.allowed repeats {level}")));
            }
            levels.push(level.to_owned());
        }
        let default = normalized(tier, "default", &owner)?;
        if !seen.contains(default) {
            return Err(invalid(format!(
                "{owner}.default {default} is outside its allowed list"
            )));
        }
        let max_requires_explicit_user_request = match tier.get("maxRequiresExplicitUserRequest") {
            Some(value) => value.as_bool().ok_or_else(|| {
                invalid(format!(
                    "{owner}.maxRequiresExplicitUserRequest must be a boolean"
                ))
            })?,
            None => false,
        };
        parsed.insert(
            name.clone(),
            EffortTier {
                allowed: levels,
                default: default.to_owned(),
                max_requires_explicit_user_request,
            },
        );
    }
    Ok(parsed)
}

impl Registry {
    /// Parse and check model families, effort tiers, and route effort bindings.
    ///
    /// Error modes: a missing or empty registry; an unknown or missing field;
    /// an unanchored or invalid `idPattern`; a `latest` its own pattern does
    /// not match, that is retired, or that another family's pattern also
    /// matches; a `claude_alias` family without an alias or another resolver
    /// with one; a missing or unknown effort tier; a default outside its
    /// allowed efforts; or a route with an effort its family tier forbids.
    pub fn from_manifest(manifest: &Value) -> Result<Self, ModelError> {
        // Older full-catalog fixtures borrow the shipped family registry but
        // omit its top-level policy. Their family tier names still resolve to
        // the shipped tiers; a supplied policy is always checked as supplied.
        let effort_tiers = if let Some(value) = manifest.get("effortTiers") {
            parse_effort_tiers(value)?
        } else {
            registry().effort_tiers.clone()
        };
        let object = manifest
            .get("modelFamilies")
            .and_then(Value::as_object)
            .filter(|families| !families.is_empty())
            .ok_or_else(|| invalid("modelFamilies must be a non-empty object"))?;
        let mut families = BTreeMap::new();
        for (name, value) in object {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            {
                return Err(invalid(format!(
                    "family name {name:?} must be lowercase kebab-case"
                )));
            }
            let owner = format!("modelFamilies.{name}");
            let entry = value
                .as_object()
                .ok_or_else(|| invalid(format!("{owner} must be an object")))?;
            if let Some(unknown) = entry
                .keys()
                .find(|key| !FAMILY_FIELDS.contains(&key.as_str()))
            {
                return Err(invalid(format!("{owner} has unknown field {unknown}")));
            }
            let effort_tier = normalized(entry, "effortTier", &owner)?;
            if !effort_tiers.contains_key(effort_tier) {
                return Err(invalid(format!(
                    "{owner}.effortTier {effort_tier} is unknown"
                )));
            }
            let source = normalized(entry, "idPattern", &owner)?;
            if !source.starts_with('^') || !source.ends_with('$') {
                return Err(invalid(format!(
                    "{owner}.idPattern must be anchored with ^ and $"
                )));
            }
            let id_pattern = Regex::new(source)
                .map_err(|cause| invalid(format!("{owner}.idPattern is invalid: {cause}")))?;
            let alias = entry.get("alias");
            let resolver = match normalized(entry, "resolver", &owner)? {
                "claude_alias" => {
                    let alias = normalized(entry, "alias", &owner)?;
                    if !alias
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
                    {
                        return Err(invalid(format!("{owner}.alias must be a lowercase word")));
                    }
                    Resolver::ClaudeAlias {
                        alias: alias.to_owned(),
                    }
                }
                other => {
                    if alias.is_some() {
                        return Err(invalid(format!(
                            "{owner}.alias belongs to claude_alias only"
                        )));
                    }
                    match other {
                        "codex_catalog" => Resolver::CodexCatalog,
                        "opencode_catalog" => Resolver::OpencodeCatalog,
                        "registry" => Resolver::Registry,
                        _ => return Err(invalid(format!("{owner}.resolver {other} is unknown"))),
                    }
                }
            };
            let family = Family {
                name: name.clone(),
                effort_tier: effort_tier.to_owned(),
                provider: normalized(entry, "provider", &owner)?.to_owned(),
                laboratory: entry
                    .get("laboratory")
                    .map(|_| normalized(entry, "laboratory", &owner).map(str::to_owned))
                    .transpose()?,
                latest: normalized(entry, "latest", &owner)?.to_owned(),
                id_pattern,
                resolver,
                retired: rules(entry.get("retired"), &format!("{owner}.retired"))?,
                retired_prefixes: rules(
                    entry.get("retiredPrefixes"),
                    &format!("{owner}.retiredPrefixes"),
                )?,
            };
            if !family.matches(&family.latest) {
                return Err(invalid(format!(
                    "{owner}.latest {} does not match its idPattern",
                    family.latest
                )));
            }
            families.insert(name.clone(), family);
        }
        let registry = Self {
            families,
            effort_tiers,
        };
        for family in registry.families.values() {
            if let Some(reason) = registry.retirement(&family.latest) {
                return Err(invalid(format!(
                    "modelFamilies.{}.latest {} is retired: {reason}",
                    family.name, family.latest
                )));
            }
            if registry.family_of(&family.latest) != Some(family.name.as_str()) {
                return Err(invalid(format!(
                    "modelFamilies.{}.latest {} matches more than one family",
                    family.name, family.latest
                )));
            }
        }
        if let (Some(routes), Some(targets)) = (
            manifest.get("routes").and_then(Value::as_object),
            manifest.get("modelTargets").and_then(Value::as_object),
        ) {
            for (route_id, route) in routes {
                let Some(target_id) = route.get("modelTargetId").and_then(Value::as_str) else {
                    continue;
                };
                let Some(target) = targets.get(target_id) else {
                    continue;
                };
                let (Some(family), Some(reasoning)) = (
                    target.get("family").and_then(Value::as_str),
                    target.get("reasoning").and_then(Value::as_str),
                ) else {
                    continue;
                };
                let Some(tier) = registry.effort_tier(family) else {
                    continue;
                };
                if !tier.allowed.iter().any(|level| level == reasoning) {
                    return Err(invalid(format!(
                        "route {route_id} reasoning {reasoning} is outside family {family} tier {}",
                        registry.families[family].effort_tier
                    )));
                }
                if tier.max_requires_explicit_user_request && reasoning == "max" {
                    return Err(invalid(format!(
                        "route {route_id} cannot use max for family {family} tier {}",
                        registry.families[family].effort_tier
                    )));
                }
            }
        }
        Ok(registry)
    }

    /// The registry of `manifest` when it declares one, otherwise the shipped
    /// registry.  Route loaders use this so a fixture manifest without
    /// `modelFamilies` keeps the shipped families.
    pub fn for_manifest(manifest: &Value) -> Result<Self, ModelError> {
        if manifest.get("modelFamilies").is_some() {
            Self::from_manifest(manifest)
        } else {
            Ok(registry().clone())
        }
    }

    pub fn families(&self) -> impl Iterator<Item = &Family> {
        self.families.values()
    }

    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.get(name)
    }

    /// The effort policy for a family, or `None` for an unknown family.
    pub fn effort_tier(&self, family: &str) -> Option<&EffortTier> {
        self.effort_tiers
            .get(self.family(family)?.effort_tier_name())
    }

    fn require(&self, name: &str) -> Result<&Family, ModelError> {
        self.family(name)
            .ok_or_else(|| ModelError::UnknownFamily(name.to_owned()))
    }

    pub fn latest(&self, family: &str) -> Option<&str> {
        self.family(family).map(Family::latest)
    }

    /// The Claude Code alias of a `claude_alias` family.
    pub fn alias(&self, family: &str) -> Option<&str> {
        match self.family(family)?.resolver() {
            Resolver::ClaudeAlias { alias } => Some(alias),
            _ => None,
        }
    }

    /// The one family whose pattern `id` matches.  An ID no family matches, or
    /// one that two families would claim, belongs to no family.
    pub fn family_of(&self, id: &str) -> Option<&str> {
        let mut matching = self.families.values().filter(|family| family.matches(id));
        let family = matching.next()?;
        matching.next().is_none().then_some(family.name.as_str())
    }

    /// Why `id` is retired, whichever family retired it.
    pub fn retirement(&self, id: &str) -> Option<&str> {
        self.families
            .values()
            .find_map(|family| family.retirement(id))
    }

    /// Whether `id` is a dispatchable exact ID of `family`.
    pub fn accepts(&self, family: &str, id: &str) -> bool {
        self.family_of(id) == Some(family) && self.retirement(id).is_none()
    }

    /// The drift of an observed exact ID from the registry latest of its
    /// family.  None when they agree or when `family` is unknown.
    pub fn drift(&self, family: &str, observed: &str) -> Option<Drift> {
        let latest = self.latest(family)?;
        (latest != observed && self.accepts(family, observed)).then(|| Drift {
            family: family.to_owned(),
            registry_latest: latest.to_owned(),
            observed: observed.to_owned(),
        })
    }

    pub fn resolve_codex_catalog(
        &self,
        family: &str,
        catalog: &Value,
    ) -> Result<String, ModelError> {
        let resolved = self.require(family)?.resolve_codex_catalog(catalog)?;
        match self.retirement(&resolved) {
            None => Ok(resolved),
            Some(reason) => Err(ModelError::Unresolved {
                family: family.to_owned(),
                reason: format!("the catalog latest {resolved} is retired: {reason}"),
                candidates: vec![resolved],
            }),
        }
    }

    pub fn resolve_opencode_catalog(
        &self,
        family: &str,
        listing: &str,
    ) -> Result<String, ModelError> {
        self.require(family)?.resolve_opencode_catalog(listing)
    }

    /// The `modelFamilies.<family>.latest` changes that would move this
    /// registry to `resolved`, as JSON Patch replace operations.  Unknown
    /// families and unchanged values produce no operation.
    pub fn sync_patch(&self, resolved: &BTreeMap<String, String>) -> Vec<Value> {
        resolved
            .iter()
            .filter_map(|(family, id)| {
                let current = self.latest(family)?;
                (current != id).then(|| {
                    json!({
                        "op": "replace",
                        "path": format!("/modelFamilies/{family}/latest"),
                        "value": id,
                        "previous": current,
                    })
                })
            })
            .collect()
    }
}

/// What the free host catalogs answered for a status report.  `Err` names why
/// a catalog was not read: not installed, not the pinned bytes, or failing.
#[derive(Clone, Debug)]
pub struct HostCatalogs<'a> {
    pub codex: Result<&'a Value, String>,
    pub opencode: Result<&'a str, String>,
}

/// The newest exact ID observed for a family, and where it was observed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    pub model: String,
    pub at: String,
    pub source: String,
}

/// How a host answered for one family.
enum HostAnswer {
    Resolved(String),
    Unresolved(String),
    Unavailable(String),
    NotApplicable(&'static str),
}

impl Registry {
    fn host_answer(&self, family: &Family, catalogs: &HostCatalogs<'_>) -> HostAnswer {
        let answer = |resolved: Result<String, ModelError>| match resolved {
            Ok(id) => HostAnswer::Resolved(id),
            Err(cause) => HostAnswer::Unresolved(cause.to_string()),
        };
        match family.resolver() {
            Resolver::CodexCatalog => match &catalogs.codex {
                Ok(catalog) => answer(self.resolve_codex_catalog(family.name(), catalog)),
                Err(reason) => HostAnswer::Unavailable(reason.clone()),
            },
            Resolver::OpencodeCatalog => match &catalogs.opencode {
                Ok(listing) => answer(self.resolve_opencode_catalog(family.name(), listing)),
                Err(reason) => HostAnswer::Unavailable(reason.clone()),
            },
            Resolver::ClaudeAlias { .. } => {
                HostAnswer::NotApplicable("Claude Code resolves the alias at launch; see observed")
            }
            Resolver::Registry => HostAnswer::NotApplicable("registry only; no host resolution"),
        }
    }

    /// The read-only `scalens models status` report.
    ///
    /// Per family: the registry latest, the host-resolved latest where a free
    /// catalog exists, the newest observed exact ID and every drift between
    /// them.  Building it calls no provider and spends no token.
    pub fn status_report(
        &self,
        catalogs: &HostCatalogs<'_>,
        observed: &BTreeMap<String, Observation>,
    ) -> Value {
        let mut overall = "current";
        let families = self
            .families()
            .map(|family| {
                let latest = family.latest();
                let mut drift = Vec::new();
                let (host_status, host_latest, detail) = match self.host_answer(family, catalogs) {
                    HostAnswer::Resolved(id) => {
                        if let Some(found) = self.drift(family.name(), &id) {
                            let mut value = found.to_json();
                            value["source"] = json!("host_catalog");
                            drift.push(value);
                        }
                        ("resolved", Some(id), String::new())
                    }
                    HostAnswer::Unresolved(reason) => ("unresolved", None, reason),
                    HostAnswer::Unavailable(reason) => ("unavailable", None, reason),
                    HostAnswer::NotApplicable(reason) => {
                        ("not_applicable", None, reason.to_owned())
                    }
                };
                let seen = observed.get(family.name());
                if let Some(seen) = seen
                    && let Some(found) = self.drift(family.name(), &seen.model)
                {
                    let mut value = found.to_json();
                    value["source"] = json!(seen.source);
                    drift.push(value);
                }
                let status = if !drift.is_empty() {
                    "drift"
                } else if host_status == "unresolved" {
                    "unresolved"
                } else {
                    "current"
                };
                if status == "drift" || (status == "unresolved" && overall == "current") {
                    overall = status;
                }
                json!({
                    "family": family.name(),
                    "provider": family.provider(),
                    "resolver": family.resolver().as_str(),
                    "registry_latest": latest,
                    "host": {"status": host_status, "latest": host_latest, "detail": detail},
                    "observed": seen.map(|seen| json!({
                        "model": seen.model,
                        "at": seen.at,
                        "source": seen.source,
                    })),
                    "drift": drift,
                    "status": status,
                })
            })
            .collect::<Vec<_>>();
        json!({
            "schema_version": 1,
            "command": "models.status",
            "status": overall,
            "provider_calls": 0,
            "families": families,
        })
    }

    /// The exact ID `scalens models sync` would make each family's latest: the
    /// host catalog's answer where one exists, otherwise the newest ID Claude
    /// Code resolved from the family alias.  A family with neither is absent.
    pub fn sync_targets(
        &self,
        catalogs: &HostCatalogs<'_>,
        observed: &BTreeMap<String, Observation>,
    ) -> BTreeMap<String, String> {
        self.families()
            .filter_map(|family| {
                let resolved = match (self.host_answer(family, catalogs), family.resolver()) {
                    (HostAnswer::Resolved(id), _) => Some(id),
                    (_, Resolver::ClaudeAlias { .. }) => observed
                        .get(family.name())
                        .map(|seen| seen.model.clone())
                        .filter(|id| self.accepts(family.name(), id)),
                    _ => None,
                }?;
                Some((family.name().to_owned(), resolved))
            })
            .collect()
    }
}

/// The shipped registry.  The shipped manifest is compiled in and checked by
/// this module's tests, so a failure here is a build defect, not input.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let manifest: Value =
            serde_json::from_str(SHIPPED_MANIFEST).expect("the shipped route manifest is JSON");
        Registry::from_manifest(&manifest).expect("the shipped model registry is valid")
    })
}

/// The newest exact ID of a code family in the shipped registry.
///
/// `family` is one of the [`CODE_FAMILIES`] constants, which the shipped
/// registry is tested to declare.
pub fn latest(family: &str) -> &'static str {
    registry()
        .latest(family)
        .unwrap_or_else(|| panic!("the shipped registry declares no family {family}"))
}

/// The shipped family an exact ID belongs to.
pub fn family_of(id: &str) -> Option<&'static str> {
    registry().family_of(id)
}

/// Why the shipped registry retired an exact ID.
pub fn retirement(id: &str) -> Option<&'static str> {
    registry().retirement(id)
}

/// The Claude Code alias of a shipped `claude_alias` family.
pub fn alias(family: &str) -> Option<&'static str> {
    registry().alias(family)
}

/// The drift of an observed exact ID from the shipped latest of its family.
pub fn drift(family: &str, observed: &str) -> Option<Drift> {
    registry().drift(family, observed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Value {
        serde_json::from_str(SHIPPED_MANIFEST).expect("shipped manifest")
    }

    #[test]
    fn the_shipped_registry_declares_every_code_family_once() {
        for family in CODE_FAMILIES {
            let latest = latest(family);
            assert_eq!(family_of(latest), Some(family), "{family}");
            assert_eq!(retirement(latest), None, "{family}");
        }
        assert_eq!(alias(OPUS), Some("opus"));
        assert_eq!(alias(FABLE), Some("fable"));
        assert_eq!(alias(LUNA), None);
    }

    #[test]
    fn historical_ids_stay_retired_as_data() {
        for (id, reason) in [
            ("claude-opus-5", "opus_5_is_replaced_by_opus_5_5"),
            (
                "deepseek-v4.1-flash-expires-on-0910",
                "exact_beta_flash_expired_2026_09_10",
            ),
            ("deepseek-v4-flash", "deepseek_v4_generation_is_retired"),
            ("deepseek-v4-pro", "deepseek_v4_generation_is_retired"),
            ("stealth/ox-alpha", "ox_alpha_family_is_retired"),
            ("ox-alpha-free", "ox_alpha_family_is_retired"),
        ] {
            assert_eq!(retirement(id), Some(reason), "{id}");
        }
        // A retired ID keeps its family shape; the family refuses it.
        assert_eq!(family_of("claude-opus-5"), Some(OPUS));
        assert!(!registry().accepts(OPUS, "claude-opus-5"));
    }

    #[test]
    fn a_family_admits_newer_ids_and_refuses_other_families() {
        let registry = registry();
        let opus = latest(OPUS);
        assert!(registry.accepts(OPUS, opus));
        assert!(registry.accepts(OPUS, "claude-opus-9-9"));
        assert!(!registry.accepts(OPUS, latest(FABLE)));
        assert!(!registry.accepts(OPUS, "claude-sonnet-5"));
        assert_eq!(family_of("opus"), None, "an alias is not an exact ID");
        assert_eq!(family_of("gpt-7.2-luna"), Some(LUNA));
        assert_eq!(drift(OPUS, opus), None);
        // Only an accepted member of the family can drift.
        assert_eq!(drift(OPUS, "opus"), None);
        assert_eq!(drift(OPUS, latest(FABLE)), None);
        assert_eq!(drift(OPUS, "claude-opus-5"), None);
        assert_eq!(
            drift(OPUS, "claude-opus-9-9"),
            Some(Drift {
                family: OPUS.to_owned(),
                registry_latest: opus.to_owned(),
                observed: "claude-opus-9-9".to_owned(),
            })
        );
    }

    #[test]
    fn an_invalid_registry_is_refused() {
        let base = shipped();
        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut manifest = base.clone();
            edit(&mut manifest);
            Registry::from_manifest(&manifest).expect_err("refused")
        };
        mutate(&|manifest| manifest["modelFamilies"] = json!({}));
        mutate(&|manifest| manifest["modelFamilies"][OPUS]["idPattern"] = json!("claude-opus-.*"));
        mutate(&|manifest| manifest["modelFamilies"][OPUS]["latest"] = json!("gpt-6-luna"));
        mutate(&|manifest| manifest["modelFamilies"][OPUS]["latest"] = json!("claude-opus-5"));
        mutate(&|manifest| manifest["modelFamilies"][OPUS]["resolver"] = json!("codex_catalog"));
        mutate(&|manifest| manifest["modelFamilies"][LUNA]["alias"] = json!("luna"));
        mutate(&|manifest| manifest["modelFamilies"][LUNA]["pinned"] = json!(true));
        mutate(&|manifest| manifest["modelFamilies"]["neon"]["latest"] = json!(latest(SOL)));
        mutate(&|manifest| {
            let neon = &mut manifest["modelFamilies"]["neon"];
            neon["retired"] = json!({ (latest("neon")): "retired in fixture" });
        });
        mutate(&|manifest| {
            manifest["modelFamilies"]["luna-too"] = manifest["modelFamilies"][LUNA].clone();
        });
    }

    fn catalog() -> Value {
        json!([
            {"slug": latest(ASTRA), "display_name": "Astra", "priority": 1, "visibility": "list", "upgrade": null},
            {"slug": latest(SOL), "display_name": "Sol", "priority": 1, "visibility": "list", "upgrade": null},
            {"slug": "gpt-6.1-luna", "display_name": "next", "priority": 2, "visibility": "list",
             "upgrade": {"model": "gpt-7-luna", "migration_markdown": "", "retirement_at": "2026-12-01"}},
            {"slug": "gpt-6-luna", "display_name": "GPT-6 Luna", "priority": 3, "visibility": "list", "upgrade": null},
            {"slug": "gpt-6.2-luna", "display_name": "hidden", "priority": 0, "visibility": "hide", "upgrade": null},
            {"slug": "gpt-5.6-luna", "display_name": "GPT-5.6 Luna", "priority": 6, "visibility": "list", "upgrade": null},
        ])
    }

    #[test]
    fn the_codex_catalog_names_the_highest_priority_listed_slug() {
        let registry = registry();
        assert_eq!(
            registry.resolve_codex_catalog(LUNA, &catalog()).unwrap(),
            "gpt-6-luna"
        );
        assert_eq!(
            registry
                .resolve_codex_catalog(LUNA, &json!({"models": catalog()}))
                .unwrap(),
            "gpt-6-luna"
        );
        assert_eq!(
            registry.resolve_codex_catalog(ASTRA, &catalog()).unwrap(),
            latest(ASTRA)
        );
        assert_eq!(
            registry.resolve_codex_catalog(SOL, &catalog()).unwrap(),
            latest(SOL)
        );
        let refused = registry
            .resolve_codex_catalog(LUNA, &json!([{"slug": "gpt-6-luna", "priority": 1, "visibility": "hide", "upgrade": null}]))
            .unwrap_err();
        assert!(
            refused
                .to_string()
                .starts_with("model_unresolved: family luna"),
            "{refused}"
        );
        assert!(registry.resolve_codex_catalog(OPUS, &catalog()).is_err());
        assert!(
            registry
                .resolve_codex_catalog(LUNA, &json!("text"))
                .is_err()
        );
    }

    #[test]
    fn the_opencode_catalog_uses_the_registry_latest_only_while_listed() {
        let registry = registry();
        let family = registry.family(GLM_FLASH).unwrap();
        let listing = format!(
            "opencode/other\n{}/{}\n{}/glm-9.9-flash\n",
            family.provider(),
            family.latest(),
            family.provider()
        );
        assert_eq!(
            registry
                .resolve_opencode_catalog(GLM_FLASH, &listing)
                .unwrap(),
            family.latest()
        );
        let unlisted = format!("{}/glm-9.9-flash\nopencode/other\n", family.provider());
        match registry.resolve_opencode_catalog(GLM_FLASH, &unlisted) {
            Err(ModelError::Unresolved { candidates, .. }) => {
                assert_eq!(
                    candidates,
                    vec![format!("{}/glm-9.9-flash", family.provider())]
                );
            }
            other => panic!("unlisted latest was not refused: {other:?}"),
        }
    }

    #[test]
    fn sync_patches_only_changed_latest_values() {
        let registry = registry();
        let resolved = BTreeMap::from([
            (LUNA.to_owned(), "gpt-9-luna".to_owned()),
            (OPUS.to_owned(), latest(OPUS).to_owned()),
            ("unknown".to_owned(), "x".to_owned()),
        ]);
        assert_eq!(
            registry.sync_patch(&resolved),
            vec![json!({
                "op": "replace",
                "path": "/modelFamilies/luna/latest",
                "value": "gpt-9-luna",
                "previous": latest(LUNA),
            })]
        );
    }
}

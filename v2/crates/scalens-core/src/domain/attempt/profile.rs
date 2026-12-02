use super::{AttemptOutcome, AttemptRecord, Event, FinishEvidence, GateReceipt, finish_record};
use crate::domain::{
    ledger::{FplintScope, RawEvent},
    output_contract::{CompiledOutputContract, OutputContract, QualificationVerdict, UniqueJson},
    types::{AttemptId, ContractDigest, Millis, ProfileDigest},
};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{collections::BTreeSet, path::{Component, Path}};

const OUTPUT_FAILURE: &str = "FC-4";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawTaskProfile {
    coordinator: String,
    eligible_failure_classes: Vec<String>,
    output_contract_path: String,
    output_contract_sha256: ContractDigest,
    project: String,
    task_class: String,
    version: u32,
}

#[derive(Debug, Serialize)]
pub struct TaskProfile(RawTaskProfile);

impl<'de> Deserialize<'de> for TaskProfile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let UniqueJson(doc) = UniqueJson::deserialize(deserializer)?;
        if !doc.is_object() {
            return Err(de::Error::custom("task profile must be a JSON object"));
        }
        let raw: RawTaskProfile = serde_json::from_value(doc).map_err(de::Error::custom)?;
        Self::try_from(raw).map_err(de::Error::custom)
    }
}

fn valid_text(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(char::is_control)
}

impl TryFrom<RawTaskProfile> for TaskProfile {
    type Error = String;

    fn try_from(raw: RawTaskProfile) -> Result<Self, String> {
        if raw.version != 1 {
            return Err("task profile version must be 1".into());
        }
        for (name, text) in [
            ("project", &raw.project),
            ("task_class", &raw.task_class),
            ("coordinator", &raw.coordinator),
        ] {
            if !valid_text(text) || text.len() > 128 {
                return Err(format!("profile {name} must be non-blank, at most 128 bytes, and free of control characters"));
            }
        }
        let contract_path = Path::new(&raw.output_contract_path);
        if !valid_text(&raw.output_contract_path)
            || contract_path.is_absolute()
            || contract_path
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            return Err("profile output_contract_path must be a relative path without '..'".into());
        }
        let mut seen = BTreeSet::new();
        for class in &raw.eligible_failure_classes {
            if !valid_text(class) || !seen.insert(class.as_str()) {
                return Err("invalid or duplicate profile eligible_failure_classes entry".into());
            }
        }
        if !seen.contains(OUTPUT_FAILURE) {
            return Err(format!("profile eligible_failure_classes must include {OUTPUT_FAILURE}"));
        }
        Ok(Self(raw))
    }
}

/// A validated task profile bound to its canonical SHA-256 digest.
///
/// ```compile_fail
/// use scalens_core::domain::{attempt::profile::{CompiledTaskProfile, TaskProfile}, types::ProfileDigest};
/// fn forge(profile: TaskProfile, sha256: ProfileDigest) -> CompiledTaskProfile {
///     CompiledTaskProfile { profile, sha256 }
/// }
/// ```
#[derive(Debug)]
pub struct CompiledTaskProfile {
    profile: TaskProfile,
    sha256: ProfileDigest,
}

impl CompiledTaskProfile {
    pub fn digest(&self) -> &ProfileDigest {
        &self.sha256
    }

    pub fn project(&self) -> &str {
        &self.profile.0.project
    }

    pub fn task_class(&self) -> &str {
        &self.profile.0.task_class
    }

    pub fn output_contract_path(&self) -> &Path {
        Path::new(&self.profile.0.output_contract_path)
    }

    pub fn check_contract(&self, contract: &CompiledOutputContract) -> Result<(), String> {
        if contract.digest() != self.profile.0.output_contract_sha256.as_str() {
            return Err("output contract SHA-256 mismatches task profile".into());
        }
        Ok(())
    }
}

pub fn parse_profile(bytes: &[u8]) -> Result<CompiledTaskProfile, String> {
    let profile: TaskProfile = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
    let canonical = serde_json::to_vec(&profile).map_err(|err| err.to_string())?;
    Ok(CompiledTaskProfile { profile, sha256: ProfileDigest::hash(&canonical) })
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskRecipe {
    coordinator: String,
    eligible_failure_classes: Vec<String>,
    output_contract: OutputContract,
    project: String,
    task_class: String,
    version: u32,
}

pub fn parse_recipe(bytes: &[u8]) -> Result<(CompiledTaskProfile, CompiledOutputContract, Vec<u8>), String> {
    let UniqueJson(doc) = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
    if !doc.is_object() { return Err("task recipe must be a JSON object".into()); }
    let recipe: TaskRecipe = serde_json::from_value(doc).map_err(|err| err.to_string())?;
    let canonical = serde_json::to_vec(&recipe).map_err(|err| err.to_string())?;
    let contract = recipe.output_contract.compile()?;
    let profile = TaskProfile::try_from(RawTaskProfile {
        coordinator: recipe.coordinator, eligible_failure_classes: recipe.eligible_failure_classes,
        project: recipe.project, task_class: recipe.task_class, version: recipe.version,
        output_contract_path: "recipe.json".into(), output_contract_sha256: contract.digest().parse()?,
    })?;
    Ok((CompiledTaskProfile { profile, sha256: ProfileDigest::hash(&canonical) }, contract, canonical))
}

pub fn utc_rfc3339(unix_ms: Millis) -> Result<String, String> {
    format_utc(i64::try_from(unix_ms.0 / 1000).map_err(|err| err.to_string())?)
}

pub(in crate::domain) fn format_utc(seconds: i64) -> Result<String, String> {
    // Count civil days from March 1 of year 0, with leap day at the end of each year.
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 { march_month + 3 } else { march_month - 9 };
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    if !(0..=9999).contains(&year) {
        return Err("timestamp exceeds RFC 3339 four-digit year range".into());
    }
    let clock = seconds.rem_euclid(86_400);
    let (hour, minute, second) = (clock / 3600, clock / 60 % 60, clock % 60);
    Ok(format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FplintScopes {
    module_fplint: FplintScope,
    changed_fplint: FplintScope,
    full_crate_fplint: FplintScope,
}

impl FplintScopes {
    pub fn apply(self, event: &mut RawEvent) -> Result<(), String> {
        let clean = self.full_crate_fplint.passed();
        if event.fplint_clean.is_some() && event.fplint_clean != clean {
            return Err("--fplint-clean must match full_crate_fplint.status".into());
        }
        event.fplint_clean = clean;
        event.fplint_policy_version = Some(2);
        event.module_fplint = Some(self.module_fplint);
        event.changed_fplint = Some(self.changed_fplint);
        event.full_crate_fplint = Some(self.full_crate_fplint);
        Ok(())
    }
}

#[derive(Default)]
pub struct CloseTelemetry {
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub campaign_id: Option<String>,
    pub wave_id: Option<String>,
    pub incident_id: Option<String>,
    pub fplint_clean: Option<bool>,
    pub fplint_scopes: Option<FplintScopes>,
}

pub struct CloseChecked {
    pub requested_outcome: AttemptOutcome,
    pub receipt: Option<GateReceipt>,
    pub finished_unix_ms: Millis,
    pub telemetry: CloseTelemetry,
}

fn is_checked_outcome(outcome: AttemptOutcome) -> bool {
    matches!(outcome, AttemptOutcome::Verified | AttemptOutcome::FalsifiedHonest)
}

impl AttemptRecord {
    pub fn check_unchecked_outcome(&self, outcome: AttemptOutcome) -> Result<(), String> {
        if self.profile_sha256.is_some() && is_checked_outcome(outcome) {
            return Err("profile-bound attempt requires attempt close-checked for this outcome".into());
        }
        Ok(())
    }
}

pub fn close_checked(
    record: AttemptRecord,
    profile: &CompiledTaskProfile,
    contract: &CompiledOutputContract,
    verdict: &QualificationVerdict,
    input: CloseChecked,
) -> Result<(AttemptRecord, Event), String> {
    if record.profile_sha256.as_ref() != Some(profile.digest()) {
        return Err("attempt profile SHA-256 missing or mismatched".into());
    }
    if record.project != profile.project() || record.task_class.as_deref() != Some(profile.task_class()) {
        return Err("attempt project or task class mismatches task profile".into());
    }
    profile.check_contract(contract)?;
    if verdict.contract_sha256() != contract.digest() {
        return Err("qualification verdict SHA-256 mismatches output contract".into());
    }
    if !is_checked_outcome(input.requested_outcome) {
        return Err("close-checked outcome must be verified or falsified_honest".into());
    }
    for (name, value) in [
        ("campaign_id", &input.telemetry.campaign_id),
        ("wave_id", &input.telemetry.wave_id),
    ] {
        if let Some(text) = value
            && (!valid_text(text) || text.len() > 128)
        {
            return Err(format!("invalid {name}"));
        }
    }
    if let Some(id) = &input.telemetry.incident_id {
        id.parse::<AttemptId>().map_err(|_| "invalid incident_id".to_owned())?;
    }
    let evidence = FinishEvidence::new(input.requested_outcome, input.receipt)?;
    let evidence = if verdict.passed() {
        evidence
    } else {
        FinishEvidence::Failed(evidence.binding().1.cloned())
    };
    let event = checked_event(
        &record, &profile.profile.0, evidence.binding().0, input.finished_unix_ms, input.telemetry,
    )?;
    finish_record(record, event, input.finished_unix_ms, evidence)
}

fn checked_event(
    record: &AttemptRecord,
    profile: &RawTaskProfile,
    outcome: AttemptOutcome,
    finished_unix_ms: Millis,
    telemetry: CloseTelemetry,
) -> Result<Event, String> {
    let passed = is_checked_outcome(outcome);
    let mut event = RawEvent {
        project: record.project.clone(),
        model: record.model.clone(),
        effort: record.effort.clone(),
        coordinator: Some(profile.coordinator.clone()),
        role: record.role.clone(),
        failure_class: (!passed).then(|| OUTPUT_FAILURE.into()),
        verified_bugs: telemetry.verified_bugs,
        paranoia_cut: telemetry.paranoia_cut,
        steps: None,
        wall_secs: None,
        outcome: outcome.as_str().to_owned().try_into()?,
        attempt_id: Some(record.attempt_id.to_string()),
        task_class: record.task_class.clone(),
        rework_count: None,
        pending_questions: None,
        fplint_clean: telemetry.fplint_clean,
        end_to_end_verified: Some(passed),
        multiplier: None,
        ts: Some(utc_rfc3339(finished_unix_ms)?),
        campaign_id: telemetry.campaign_id,
        wave_id: telemetry.wave_id,
        incident_id: telemetry.incident_id,
        protocol_version: Some("v3".into()),
        sop_sha256: None,
        block_reason: None,
        activated_gates: Some(vec![format!("gate:qualify-output:{}", &profile.output_contract_sha256[..12])]),
        eligible_failure_classes: Some(profile.eligible_failure_classes.clone()),
        fplint_policy_version: None,
        module_fplint: None,
        changed_fplint: None,
        full_crate_fplint: None,
    };
    if let Some(scopes) = telemetry.fplint_scopes { scopes.apply(&mut event)?; }
    event.try_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_rfc3339_formats_gregorian_dates_and_truncates_subseconds() {
        for (unix_ms, expected) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_400_000, "2000-02-29T00:00:00Z"),
            (1_677_628_800_000, "2023-03-01T00:00:00Z"),
            (1_709_164_800_000, "2024-02-29T00:00:00Z"),
            (1_796_249_999_999, "2026-12-02T22:19:59Z"),
            (4_107_542_400_000, "2100-03-01T00:00:00Z"),
            (253_402_300_799_999, "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(utc_rfc3339(Millis(unix_ms)).unwrap(), expected);
        }
        assert!(utc_rfc3339(Millis(253_402_300_800_000)).is_err());
        assert!(utc_rfc3339(Millis(u64::MAX)).is_err());
    }
}

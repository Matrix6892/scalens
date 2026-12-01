use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { Author, Reviewer, Orchestrator, Watchdog, Autofix }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FplintStatus { Pass, Fail, Error, NotRun, NotApplicable }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FplintScope {
    pub status: FplintStatus,
    pub exit_code: Option<i32>,
    pub findings_count: Option<u32>,
    pub findings_by_rule: Option<BTreeMap<String, u32>>,
    pub receipt_ref: Option<String>,
    pub log_sha256: Option<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub project: String,
    pub model: String,
    pub effort: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub coordinator: Option<String>,
    pub role: Role,
    pub failure_class: Option<String>,
    pub verified_bugs: Option<u32>,
    pub paranoia_cut: Option<u32>,
    pub steps: Option<u32>,
    pub wall_secs: Option<f64>,
    pub outcome: String,
    #[serde(default)] pub attempt_id: Option<String>,
    #[serde(default)] pub task_class: Option<String>,
    #[serde(default)] pub rework_count: Option<u8>,
    #[serde(default)] pub pending_questions: Option<u32>,
    #[serde(default)] pub fplint_clean: Option<bool>,
    #[serde(default)] pub end_to_end_verified: Option<bool>,
    #[serde(default)] pub multiplier: Option<f64>,
    #[serde(default)] pub ts: Option<String>,
    #[serde(default)] pub campaign_id: Option<String>,
    #[serde(default)] pub wave_id: Option<String>,
    #[serde(default)] pub incident_id: Option<String>,
    #[serde(default)] pub protocol_version: Option<String>,
    #[serde(default)] pub sop_sha256: Option<String>,
    #[serde(default)] pub block_reason: Option<String>,
    #[serde(default)] pub activated_gates: Option<Vec<String>>,
    #[serde(default)] pub eligible_failure_classes: Option<Vec<String>>,
    #[serde(default)] pub fplint_policy_version: Option<u8>,
    #[serde(default)] pub module_fplint: Option<FplintScope>,
    #[serde(default)] pub changed_fplint: Option<FplintScope>,
    #[serde(default)] pub full_crate_fplint: Option<FplintScope>,
}

fn non_empty(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn validate_scope(name: &str, s: &FplintScope) -> Result<(), String> {
    use FplintStatus::*;
    let has_receipt = non_empty(&s.receipt_ref)
        && s.log_sha256.as_deref().is_some_and(super::receipt::valid_digest);
    let ok = match s.status {
        Pass => s.exit_code == Some(0) && s.findings_count == Some(0)
            && s.findings_by_rule.as_ref().is_some_and(BTreeMap::is_empty) && has_receipt,
        Fail => s.exit_code == Some(1) && has_receipt && match (s.findings_count, &s.findings_by_rule) {
            (None, None) => true,
            (Some(n), Some(map)) => map.values().copied().try_fold(0u32, u32::checked_add) == Some(n),
            _ => false,
        },
        Error => s.findings_count.is_none() && s.findings_by_rule.is_none() && non_empty(&s.reason),
        NotRun | NotApplicable => s.exit_code.is_none() && s.findings_count.is_none()
            && s.findings_by_rule.is_none() && s.receipt_ref.is_none()
            && s.log_sha256.is_none() && non_empty(&s.reason),
    };
    if !ok {
        return Err(format!("invalid {name} fplint scope for status {:?}", s.status));
    }
    Ok(())
}

fn validate_fplint(e: &Event) -> Result<(), String> {
    let scopes = (&e.module_fplint, &e.changed_fplint, &e.full_crate_fplint);
    match e.fplint_policy_version {
        None if scopes != (&None, &None, &None) => Err("fplint scopes require fplint_policy_version=2".into()),
        None => Ok(()),
        Some(2) => {
            let (Some(m), Some(c), Some(f)) = scopes else {
                return Err("fplint_policy_version=2 requires module_fplint, changed_fplint, and full_crate_fplint".into());
            };
            validate_scope("module_fplint", m)?;
            validate_scope("changed_fplint", c)?;
            validate_scope("full_crate_fplint", f)?;
            let expected = match f.status {
                FplintStatus::Pass => Some(true),
                FplintStatus::Fail => Some(false),
                FplintStatus::Error | FplintStatus::NotRun | FplintStatus::NotApplicable => None,
            };
            if e.fplint_clean != expected {
                return Err("fplint_clean must match full_crate_fplint.status".into());
            }
            Ok(())
        }
        Some(_) => Err("unsupported fplint_policy_version".into()),
    }
}

impl Event {
    pub fn validate(&self) -> Result<(), String> {
        if [&self.project, &self.model, &self.effort, &self.outcome]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err("empty project, model, effort or outcome".into());
        }
        if self.wall_secs.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err("invalid wall_secs".into());
        }
        if self.multiplier.is_some_and(|v| !super::receipt::non_negative(v)) {
            return Err("invalid multiplier".into());
        }
        validate_fplint(self)
    }
}

pub fn compress(events: &[Event]) -> Value {
    json!({"recommendations":recommendations(events)})
}

pub(super) fn recommendations<'a>(events: impl IntoIterator<Item = &'a Event>) -> Vec<Value> {
    let mut groups: BTreeMap<&str, Vec<&Event>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for e in events {
        let key = e.incident_id.as_deref().or(e.attempt_id.as_deref());
        if let Some(class) = e.failure_class.as_deref()
            && key.is_none_or(|id| seen.insert((class, e.project.as_str(), id)))
        {
            groups.entry(class).or_default().push(e);
        }
    }
    let mut recommendations = Vec::new();
    for (class, rows) in groups {
        let projects: BTreeSet<_> = rows.iter().map(|e| &e.project).collect();
        if projects.len() < 2 && rows.len() < 3 {
            continue;
        }
        let recommendation = if rows.iter().all(|e| e.outcome == "retired" || e.outcome == "stale") { "retire_stale" }
        else if class.eq_ignore_ascii_case("FC-9") || class.to_ascii_lowercase().contains("agents") { "update_agents_override" }
        else if class.contains("fplint") || class.contains("rust") { "promote_to_fplint" }
        else if class.contains("brief") || class.contains("scope") { "promote_to_brief_lint" }
        else { "compress_principle" };
        recommendations.push(json!({"failure_class":class,"incidents":rows.len(),"projects":projects,"recommendation":recommendation}));
    }
    recommendations
}

pub(super) fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    sorted_median(&values)
}

pub(super) fn sorted_median(values: &[f64]) -> Option<f64> {
    let hi = values.len() / 2;
    let lo = values.len().checked_sub(1)? / 2;
    Some(values.get(lo)? / 2. + values.get(hi)? / 2.)
}

pub(super) fn qa(rows: &[&Event]) -> (Option<f64>, usize) {
    let (mut bugs, mut cuts, mut samples) = (0.0, 0.0, 0usize);
    let mut partial = false;
    for e in rows {
        match (e.verified_bugs, e.paranoia_cut) {
            (Some(b), Some(c)) => {
                bugs += f64::from(b);
                cuts += f64::from(c);
                samples += 1;
            }
            (None, None) => {}
            _ if matches!(e.role, Role::Reviewer | Role::Watchdog) => partial = true,
            _ => {}
        }
    }
    let precision = if !partial && samples > 0 && bugs + cuts > 0.0 {
        Some(bugs / (bugs + cuts))
    } else {
        None
    };
    (precision, samples)
}

fn summary(rows: &[&Event], model: &str, effort: &str) -> Value {
    let (precision, samples) = qa(rows);
    let mut failures = BTreeMap::new();
    for e in rows {
        *failures.entry(e.failure_class.as_deref().unwrap_or("unknown")).or_insert(0usize) += 1;
    }
    let steps = rows.iter().filter_map(|e| e.steps.map(f64::from)).collect();
    let seconds = rows.iter().filter_map(|e| e.wall_secs).collect();
    json!({"model":model,"effort":effort,"precision":precision,"precision_samples":samples,"median_steps":median(steps),"median_wall_secs":median(seconds),"failure_classes":failures,"events":rows.len()})
}

pub(super) fn routes<'a>(events: impl IntoIterator<Item = &'a Event>) -> BTreeMap<(&'a str, &'a str), Vec<&'a Event>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for e in events {
        groups.entry((e.model.as_str(), e.effort.as_str())).or_default().push(e);
    }
    groups
}

pub fn panel(events: &[Event]) -> Value {
    let rows: Vec<_> = routes(events)
        .into_iter()
        .map(|((model, effort), events)| summary(&events, model, effort))
        .collect();
    json!({"panel":rows})
}

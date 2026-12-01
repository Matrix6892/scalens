use super::{Layer, Rule, Status, exact, general, model_match};
use crate::domain::ledger::{self, Event};
use serde::Serialize;
use std::collections::BTreeSet;

struct AuditStats {
    before: Option<f64>,
    after: Option<f64>,
    collateral: bool,
    incidents: u32,
    repeat_rate: Option<f64>,
}

type DedupKey<'a> = (Option<(&'a str, &'a str)>, usize);

fn audit_stats(rule: &Rule, events: &[Event]) -> AuditStats {
    let (mut before, mut after, mut collateral) = (Vec::new(), Vec::new(), false);
    let mut eligible: BTreeSet<DedupKey<'_>> = BTreeSet::new();
    let mut incidents: BTreeSet<DedupKey<'_>> = BTreeSet::new();
    for (idx, e) in events.iter().enumerate().filter(|(_, e)| {
        model_match(rule.model.as_deref(), Some(&e.model))
            && exact(rule.effort.as_deref(), Some(&e.effort))
            && exact(rule.coordinator.as_deref(), e.coordinator.as_deref())
            && general(rule.task_class.as_deref(), e.task_class.as_deref())
    }) {
        let activated = e.activated_gates.as_ref().is_some_and(|ids| ids.contains(&rule.id));
        let later = e.ts.as_ref().zip(rule.created_at.as_ref()).is_some_and(|(ts, c)| ts >= c);
        if activated || later {
            after.extend(e.wall_secs.map(f64::from));
            collateral |= e.failure_class.as_ref().is_some_and(|fc| {
                fc == "FC-26" || rule.collateral_fcs.contains(fc)
                    || (activated && Some(fc) != rule.added_fc.as_ref())
            });
        } else {
            before.extend(e.wall_secs.map(f64::from));
        }
        if let Some(fc) = &rule.added_fc
            && e.eligible_failure_classes.as_ref().is_none_or(|c| c.contains(fc))
        {
            let akey = e.attempt_id.as_deref().map_or((None, idx), |id| (Some((e.project.as_str(), id)), 0));
            eligible.insert(akey);
            if e.failure_class.as_ref() == Some(fc) {
                let ikey = e.incident_id.as_deref().or(e.attempt_id.as_deref())
                    .map_or((None, idx), |id| (Some((e.project.as_str(), id)), 0));
                incidents.insert(ikey);
            }
        }
    }
    let inc = u32::try_from(incidents.len()).unwrap_or(u32::MAX);
    let repeat_rate = u32::try_from(eligible.len())
        .ok()
        .filter(|&d| d > 0)
        .map(|d| 10.0 * f64::from(inc) / f64::from(d));
    AuditStats { before: ledger::median(before), after: ledger::median(after), collateral, incidents: inc, repeat_rate }
}

#[derive(Serialize)]
pub struct AuditReport {
    audited_rules: usize,
    results: Vec<AuditResult>,
}

#[derive(Serialize)]
struct AuditResult {
    rule_id: String,
    verdict: &'static str,
    incidents: u32,
    repeat_fc_rate_per_10_runs: Option<f64>,
    before_median_wall_secs: Option<f64>,
    after_median_wall_secs: Option<f64>,
    collateral_failure: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    canary_holdout: Option<CanaryHoldout>,
}

#[derive(Serialize)]
struct CanaryHoldout {
    probes: u8,
    disable_rule: String,
    retire_if_passed: u8,
    canary_cmd: Option<String>,
}

fn audit_rule(rule: &Rule, events: &[Event], new_release: Option<(&str, &str)>) -> AuditResult {
    let AuditStats {
        before,
        after,
        collateral,
        incidents,
        repeat_rate,
    } = audit_stats(rule, events);
    let latency = before
        .zip(after)
        .is_some_and(|(b, a)| b > 0.0 && a > b * 1.10);
    let new_version = new_release.is_some_and(|(model, release)| {
        rule.layer == Layer::L3
            && rule
                .model
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case(model))
            && rule.release.as_deref() != Some(release)
    });
    let verdict = if latency || collateral {
        "ROLLBACK_RULE"
    } else if new_version {
        "CANARY_RETIREMENT_DUE"
    } else if incidents >= 2 && repeat_rate.is_some_and(|r| r >= 1.5) {
        "CRYSTALLIZE_TO_TOOL"
    } else {
        "KEEP_ACTIVE"
    };
    AuditResult {
        rule_id: rule.id.clone(), verdict, incidents, repeat_fc_rate_per_10_runs: repeat_rate,
        before_median_wall_secs: before, after_median_wall_secs: after, collateral_failure: collateral,
        canary_holdout: (verdict == "CANARY_RETIREMENT_DUE").then_some(CanaryHoldout {
            probes: 3, disable_rule: rule.id.clone(), retire_if_passed: 3, canary_cmd: rule.canary_cmd.clone(),
        }),
    }
}

pub fn audit(rules: &[Rule], events: &[Event], release: Option<(&str, &str)>) -> AuditReport {
    let results: Vec<_> = rules
        .iter()
        .filter(|r| r.status == Status::Active)
        .map(|r| audit_rule(r, events, release))
        .collect();
    AuditReport { audited_rules: results.len(), results }
}

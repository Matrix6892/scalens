use crate::{at, set_field};
use crate::{
    digest, fixtures,
    oracles::{fraction, median},
};
use proptest::test_runner::TestCaseError;
use proptest::{collection, prelude::*, test_runner::TestCaseResult};
use scalens_core::domain::{
    ledger::Event,
    rules::{self, Rule, Scope},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn one_rule() -> Result<Rule, TestCaseError> {
    serde_json::from_value(fixtures::rule("r", "review evidence")).map_err(super::test_error)
}

#[allow(
    clippy::too_many_lines,
    reason = "the selector and token expectations use one declarative fixture matrix"
)]
pub fn compile_case(budget: usize, words: usize) -> TestCaseResult {
    let mut ruleset = vec![fixtures::rule("valid", "check")];
    ruleset.push(fixtures::rule("big", &"word ".repeat(words)));
    for (id, key, bad) in [
        ("retired", "status", "retired"),
        ("canary", "status", "canary_due"),
        ("rollback", "status", "rollback"),
        ("model", "model", "other"),
        ("coordinator", "coordinator", "other"),
        ("effort", "effort", "other"),
        ("release", "release", "other"),
        ("domain", "domain", "other"),
        ("task_class", "task_class", "other"),
    ] {
        let mut rule = fixtures::rule(id, "failure sentinel");
        set_field(&mut rule, key, json!(bad));
        ruleset.push(rule);
    }
    let ruleset: Vec<Rule> = serde_json::from_value(json!(ruleset)).map_err(super::test_error)?;
    let scope = Scope {
        model: Some("vendor/sol".into()),
        release: Some("old".into()),
        coordinator: Some("root".into()),
        effort: Some("high".into()),
        task_class: Some("qa".into()),
        domain: Some("synthetic".into()),
    };
    let compiled = rules::compile(&[], &ruleset, &scope, "base", budget);
    let expected_hash = digest(compiled.compiled_markdown.as_bytes());
    let actual = serde_json::to_value(compiled).map_err(super::test_error)?;
    let available = budget.min(250);
    let weight = (5 * words).div_ceil(4);
    let mut expected = Vec::new();
    let mut used = 0;
    if weight <= available {
        expected.push("big");
        used += weight;
    }
    if available - used >= 2 {
        expected.push("valid");
        used += 2;
    }
    prop_assert_eq!(
        at(&actual, "/included_rules"),
        &json!(expected),
        "selector or budget"
    );
    prop_assert!(
        !at(&actual, "/compiled_markdown")
            .as_str()
            .unwrap_or("")
            .contains("failure sentinel")
    );
    prop_assert_eq!(at(&actual, "/l2_l3_tokens"), &json!(used));
    prop_assert!(used <= available);
    prop_assert_eq!(at(&actual, "/brief_sha256"), &json!(expected_hash));
    Ok(())
}

#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent generator dimensions include all combinations"
)]
pub struct Sample {
    pub wall: u16,
    after: bool,
    project: u8,
    attempt: Option<u8>,
    incident: Option<u8>,
    class: u8,
    eligibility: Option<bool>,
    matched: bool,
}

pub fn strategy() -> impl Strategy<Value = Vec<Sample>> {
    collection::vec(
        (
            1..180u16,
            any::<bool>(),
            0..2u8,
            proptest::option::of(0..5u8),
            proptest::option::of(0..3u8),
            0..7u8,
            proptest::option::of(any::<bool>()),
            any::<bool>(),
        ),
        0..33,
    )
    .prop_map(|rows| {
        rows.into_iter()
            .map(
                |(wall, after, project, attempt, incident, class, eligibility, matched)| Sample {
                    wall,
                    after,
                    project,
                    attempt,
                    incident,
                    class,
                    eligibility,
                    matched,
                },
            )
            .collect()
    })
}

impl Sample {
    fn wire(&self, k: f64) -> Value {
        let mut e = fixtures::event();
        set_field(&mut e, "wall_secs", json!(f64::from(self.wall) * k));
        set_field(
            &mut e,
            "model",
            json!(if self.matched { "vendor/sol" } else { "other" }),
        );
        set_field(&mut e, "project", json!(format!("p{}", self.project)));
        set_field(
            &mut e,
            "attempt_id",
            json!(self.attempt.map(|id| format!("k{id}"))),
        );
        set_field(
            &mut e,
            "incident_id",
            json!(self.incident.map(|i| format!("k{i}"))),
        );
        set_field(
            &mut e,
            "ts",
            json!(if self.after { "2026-03" } else { "2026-01" }),
        );
        set_field(
            &mut e,
            "eligible_failure_classes",
            json!(
                self.eligibility
                    .map(|listed| [if listed { "FC-9" } else { "FC-17" }])
            ),
        );
        set_field(
            &mut e,
            "failure_class",
            match self.class {
                0 | 1 => json!("FC-9"),
                2 => json!("FC-26"),
                _ => Value::Null,
            },
        );
        e
    }
}

pub fn events(rows: &[Sample], k: f64) -> Result<Vec<Event>, TestCaseError> {
    rows.iter()
        .map(|r| serde_json::from_value(r.wire(k)).map_err(super::test_error))
        .collect()
}

pub fn audit(rows: &[Event], new_release: bool) -> Result<Value, TestCaseError> {
    serde_json::to_value(rules::audit(
        &[one_rule()?],
        rows,
        new_release.then_some(("sol", "new")),
    ))
    .map_err(super::test_error)
}

fn incident_counts(rows: &[Sample]) -> (usize, usize, usize) {
    let explicit = rows
        .iter()
        .filter(|r| r.matched && r.eligibility == Some(true));
    let attempt_count = explicit
        .clone()
        .filter_map(|r| Some((r.project, r.attempt?)))
        .collect::<BTreeSet<_>>()
        .len();
    let eligible_incidents = explicit
        .filter(|r| r.class <= 1)
        .filter_map(|r| {
            let attempt = r.attempt?;
            Some((r.project, r.incident.is_some(), r.incident.unwrap_or(attempt)))
        })
        .collect::<BTreeSet<_>>()
        .len();
    let historical = rows
        .iter()
        .filter(|r| r.matched && r.class <= 1 && r.eligibility != Some(false));
    let recorded = historical
        .clone()
        .filter_map(|r| Some((r.project, r.incident.is_some(), r.incident.or(r.attempt)?)));
    let incidents = recorded.collect::<BTreeSet<_>>().len()
        + historical
            .filter(|r| r.incident.is_none() && r.attempt.is_none())
            .count();
    (incidents, eligible_incidents, attempt_count)
}

pub fn check(rows: Vec<Sample>, new_release: bool) -> TestCaseResult {
    let (incidents, eligible_incidents, attempt_count) = incident_counts(&rows);
    let median_for = |after| {
        let mut cohort: Vec<_> = rows
            .iter()
            .filter(|r| r.matched && r.after == after)
            .map(|r| f64::from(r.wall))
            .collect();
        cohort.sort_unstable_by(f64::total_cmp);
        median(&cohort)
    };
    let (before, after) = (median_for(false), median_for(true));
    let collateral = rows.iter().any(|r| r.matched && r.after && r.class == 2);
    let slower = before.zip(after).is_some_and(|(b, a)| 10.0 * a > 11.0 * b);
    let verdict = if slower || collateral {
        "ROLLBACK_RULE"
    } else if new_release {
        "CANARY_RETIREMENT_DUE"
    } else if eligible_incidents >= 2 && 20 * eligible_incidents >= 3 * attempt_count {
        "CRYSTALLIZE_TO_TOOL"
    } else {
        "KEEP_ACTIVE"
    };
    let result = audit(&events(&rows, 1.0)?, new_release)?;
    let row = at(&result, "/results/0");
    prop_assert_eq!(at(row, "/verdict"), &json!(verdict));
    prop_assert_eq!(at(row, "/incidents"), &json!(incidents));
    prop_assert_eq!(at(row, "/before_median_wall_secs"), &json!(before));
    prop_assert_eq!(at(row, "/after_median_wall_secs"), &json!(after));
    let actual_rate = at(row, "/repeat_fc_rate_per_10_runs").as_f64();
    let rate = fraction(10 * eligible_incidents, attempt_count);
    let same = match actual_rate.zip(rate) {
        Some((a, b)) => (a - b).abs() < 1e-12,
        None => actual_rate.is_none() && rate.is_none(),
    };
    prop_assert!(same, "rate {:?} vs {:?}", actual_rate, rate);
    Ok(())
}

#[cfg(test)]
pub fn latency_control() -> bool {
    let sample = |wall, after| Sample {
        wall,
        after,
        project: 0,
        attempt: Some(0),
        incident: None,
        class: 3,
        eligibility: Some(true),
        matched: true,
    };
    events(&[sample(100, false), sample(111, true)], 1.0)
        .and_then(|rows| audit(&rows, true))
        .is_ok_and(|result| at(&result, "/results/0/verdict") == "ROLLBACK_RULE")
}

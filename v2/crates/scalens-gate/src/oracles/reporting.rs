use crate::{at, set_field};
use crate::{
    fixtures,
    oracles::{fraction, median},
};
use proptest::test_runner::TestCaseError;
use proptest::{collection, prelude::*, test_runner::TestCaseResult};
use scalens_core::domain::{ledger::Event, report};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent generator dimensions include all combinations"
)]
pub struct Row {
    pub wall: u16,
    verified: bool,
    second_pair: bool,
    legacy: bool,
    layout: u8,
    pub attempt: u8,
    pub incident: u8,
}

pub fn strategy() -> impl Strategy<Value = Vec<Row>> {
    collection::vec(
        (
            1..400u16,
            any::<bool>(),
            any::<bool>(),
            any::<bool>(),
            0..=7u8,
            0..8u8,
            0..4u8,
        ),
        1..64,
    )
    .prop_map(|rows| {
        rows.into_iter()
            .map(
                |(wall, verified, second_pair, legacy, layout, attempt, incident)| Row {
                    wall,
                    verified,
                    second_pair,
                    legacy,
                    layout,
                    attempt,
                    incident,
                },
            )
            .collect()
    })
}

impl Row {
    fn wire(&self) -> Value {
        let mut wire = fixtures::event();
        set_field(&mut wire, "wall_secs", json!(self.wall));
        set_field(
            &mut wire,
            "outcome",
            json!(if self.verified { "verified" } else { "blocked" }),
        );
        set_field(
            &mut wire,
            "coordinator",
            json!(if self.second_pair { "beta" } else { "alpha" }),
        );
        set_field(&mut wire, "attempt_id", json!(format!("a{}", self.attempt)));
        set_field(
            &mut wire,
            "incident_id",
            json!(format!("i{}", self.incident)),
        );
        set_field(&mut wire, "eligible_failure_classes", json!(["FC-9"]));
        if !self.verified {
            set_field(&mut wire, "failure_class", json!("FC-9"));
        }
        if self.layout != 7 {
            set_field(&mut wire, "verified_bugs", json!(self.layout % 3));
            if self.layout != 6 {
                set_field(&mut wire, "paranoia_cut", json!(self.layout / 3));
            }
        } else {
            set_field(&mut wire, "role", json!("reviewer"));
            set_field(&mut wire, "paranoia_cut", json!(1));
        }
        let clean = self.layout.is_multiple_of(2);
        set_field(&mut wire, "fplint_clean", json!(clean));
        if !self.legacy {
            set_field(&mut wire, "fplint_policy_version", json!(2));
            set_field(&mut wire, "module_fplint", fixtures::fplint(false));
            set_field(&mut wire, "changed_fplint", fixtures::fplint(true));
            set_field(&mut wire, "full_crate_fplint", fixtures::fplint(clean));
        }
        wire
    }
}

pub fn events(rows: &[Row]) -> Result<Vec<Event>, TestCaseError> {
    rows.iter()
        .map(|row| serde_json::from_value(row.wire()).map_err(super::test_error))
        .collect()
}

pub fn report(events: &[Event]) -> Result<Value, TestCaseError> {
    serde_json::to_value(report::synthesize(events, None)).map_err(super::test_error)
}

fn route(rows: &[&Row]) -> Value {
    let mut walls: Vec<_> = rows.iter().map(|r| r.wall).collect();
    walls.sort_unstable();
    let verified = rows.iter().filter(|r| r.verified).count();
    let bugs: usize = rows
        .iter()
        .filter(|r| r.layout < 6)
        .map(|r| usize::from(r.layout % 3))
        .sum();
    let cuts: usize = rows
        .iter()
        .filter(|r| r.layout < 6)
        .map(|r| usize::from(r.layout / 3))
        .sum();
    json!({
        "model":"sol", "effort":"high", "runs":rows.len(),
        "verified_rate":fraction(verified, rows.len()), "median_wall_secs":median(&walls),
        "qa_precision":if rows.iter().any(|r| r.layout == 7) {None} else {fraction(bugs, bugs + cuts)},
        "blocked_or_crashed":rows.len() - verified,
    })
}

fn clean(rows: &[&Row]) -> Option<f64> {
    fraction(
        rows.iter().filter(|r| r.layout.is_multiple_of(2)).count(),
        rows.len(),
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "the independent per-report metric expectations share one generated sample"
)]
pub fn check(rows: Vec<Row>) -> TestCaseResult {
    let actual = report(&events(&rows)?)?;
    let total: Vec<_> = rows.iter().collect();
    let expected = route(&total);
    let model = at(&actual, "/model_matrix/0");
    for (field, value) in expected
        .as_object()
        .ok_or_else(|| super::test_error("invalid reference route"))?
    {
        prop_assert_eq!(
            model.get(field).unwrap_or(&Value::Null),
            value,
            "field {}",
            field
        );
    }
    let mut walls: Vec<_> = rows.iter().map(|r| r.wall).collect();
    walls.sort_unstable();
    let rank = (95 * walls.len()).div_ceil(100);
    prop_assert_eq!(
        at(model, "/p95_wall_secs"),
        &json!(walls.get(rank.saturating_sub(1)).copied().map(f64::from))
    );
    let (legacy, typed): (Vec<_>, Vec<_>) = total.iter().copied().partition(|r| r.legacy);
    prop_assert_eq!(
        at(model, "/fplint_clean_rate"),
        &json!(clean(if typed.is_empty() { &legacy } else { &typed }))
    );
    if !typed.is_empty() {
        prop_assert_eq!(at(model, "/legacy_fplint_clean"), &json!(clean(&legacy)));
        prop_assert_eq!(
            at(model, "/fplint_scope_counts"),
            &json!({"module":typed.len(),"changed":typed.len(),"full":typed.len()})
        );
    }
    let pairs: Vec<_> = [(false, "alpha"), (true, "beta")]
        .into_iter()
        .filter_map(|(side, label)| {
            let rows: Vec<_> = total
                .iter()
                .copied()
                .filter(|r| r.second_pair == side)
                .collect();
            (!rows.is_empty()).then(|| {
                let mut row = route(&rows);
                set_field(&mut row, "coordinator", json!(label));
                row
            })
        })
        .collect();
    prop_assert_eq!(at(&actual, "/pair_matrix"), &json!(pairs));
    let attempts = rows
        .iter()
        .map(|r| r.attempt)
        .collect::<BTreeSet<_>>()
        .len();
    let incidents = rows
        .iter()
        .filter(|r| !r.verified)
        .map(|r| r.incident)
        .collect::<BTreeSet<_>>()
        .len();
    prop_assert_eq!(
        at(&actual, "/repeat_rates"),
        &json!([{
            "campaign_id":"default","protocol_version":"unversioned","failure_class":"FC-9",
            "eligible_attempts":attempts,"incidents":incidents,
            "repeat_fc_rate_per_10_runs":fraction(10 * incidents, attempts),
        }])
    );
    Ok(())
}

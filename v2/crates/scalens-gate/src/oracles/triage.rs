use crate::at;
use crate::fixtures::HASH;
use proptest::test_runner::TestCaseError;
use proptest::{collection, prelude::*, test_runner::TestCaseResult};
use scalens_core::domain::triage::{self, Finding};
use serde_json::{Value, json};
use std::cmp::Reverse;

#[derive(Clone, Debug)]
pub struct Row {
    severity: u8,
    value: u8,
    evidence: u8,
    impact: bool,
    proof: bool,
    root: Option<u8>,
    fixture: Option<(u8, u8)>,
}

pub fn strategy() -> impl Strategy<Value = Vec<Row>> {
    collection::vec(
        (
            0..5u8,
            0..=10u8,
            0..4u8,
            any::<bool>(),
            any::<bool>(),
            proptest::option::of(0..5u8),
            proptest::option::of((0..3u8, 0..4u8)),
        ),
        0..32,
    )
    .prop_map(|rows| {
        rows.into_iter()
            .map(
                |(severity, value, evidence, impact, proof, root, fixture)| Row {
                    severity,
                    value,
                    evidence,
                    impact,
                    proof,
                    root,
                    fixture,
                },
            )
            .collect()
    })
}

pub fn wire(id: usize, row: &Row) -> Value {
    json!({
        "id":format!("r{id:02}"), "severity":format!("P{}", row.severity),
        "counterexample":match row.evidence {0 => None, 1 => Some("fixture"), 2 => Some("measured 12 rows"), _ => None},
        "evidence":(row.evidence == 3).then_some("measured 15 rows"),
        "decision_changed":row.impact, "value_score":f64::from(row.value) / 10.0,
        "root_cause":row.root.map(|r|format!("root-{r}")),
        "criterion_id":row.fixture.map(|(k,_)|format!("criterion-{k}")),
        "fixture_hash":row.fixture.map(|(_,v)|if id.is_multiple_of(2) {format!("fixture-{v}")} else {format!("FIXTURE-{v}")}),
        "proof_receipt_sha256":row.proof.then_some(HASH),
    })
}

pub fn actual(rows: impl IntoIterator<Item = Value>, cap: usize) -> Result<Value, TestCaseError> {
    let findings = rows
        .into_iter()
        .map(serde_json::from_value::<Finding>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(super::test_error)?;
    let result = triage::triage(findings, cap).map_err(super::test_error)?;
    serde_json::to_value(result).map_err(super::test_error)
}

pub fn kept_ids(result: &Value) -> Vec<&Value> {
    at(result, "/kept")
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| at(v, "/id"))
        .collect()
}

#[allow(
    clippy::too_many_lines,
    reason = "one independent ordered reference fold with exact output comparisons"
)]
pub fn check(rows: Vec<Row>, cap: usize) -> TestCaseResult {
    let result = actual(rows.iter().enumerate().map(|(i, r)| wire(i, r)), cap)?;
    let mut order: Vec<_> = rows.iter().enumerate().collect();
    order.sort_by_key(|&(i, r)| (r.severity, Reverse(r.proof), Reverse(r.value), i));
    let (mut kept, mut merged, mut cuts) =
        (Vec::<(usize, &Row, bool)>::new(), Vec::new(), Vec::new());
    let name = |i| format!("r{i:02}");
    for (i, r) in order {
        if r.evidence < 2 || !r.impact {
            let reason = if r.evidence < 2 {
                "missing_counterexample"
            } else {
                "no_decision_impact"
            };
            cuts.push(json!({"id":name(i),"decision":"PARANOIA_CUT","reason":reason}));
            continue;
        }
        let find = |same: fn(&Row, &Row) -> bool| kept.iter().position(|&(_, row, _)| same(row, r));
        let root = find(|a, b| a.root.is_some() && a.root == b.root);
        let duplicate = root.or_else(|| find(|a, b| a.fixture.is_some() && a.fixture == b.fixture));
        if let Some((id, _, proof)) = duplicate.and_then(|i| kept.get_mut(i)) {
            *proof |= r.proof;
            merged.push(json!({"id":name(i),"merged_into":name(*id)}));
        } else if r.severity != 0
            && r.value < 8
            && kept
                .iter()
                .filter(|&&(_, row, _)| row.severity != 0)
                .count()
                >= cap
        {
            cuts.push(json!({"id":name(i),"reason":"discretionary_cap"}));
        } else {
            kept.push((i, r, r.proof));
        }
    }
    let expected: Vec<_> = kept.iter().map(|&(i, _, _)| json!(name(i))).collect();
    prop_assert_eq!(kept_ids(&result), expected.iter().collect::<Vec<_>>());
    prop_assert_eq!(at(&result, "/merged"), &json!(merged));
    prop_assert_eq!(at(&result, "/cut"), &json!(cuts));
    let verified = kept.iter().filter(|&&(_, _, proof)| proof).count();
    prop_assert_eq!(at(&result, "/verified_regressions"), &json!(verified));
    for (entry, (_, _, proof)) in at(&result, "/kept")
        .as_array()
        .into_iter()
        .flatten()
        .zip(kept)
    {
        prop_assert_eq!(
            at(entry, "/proof_receipt_sha256"),
            &json!(proof.then_some(HASH))
        );
    }
    Ok(())
}

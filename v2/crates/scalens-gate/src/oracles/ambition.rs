use crate::fixtures::{self, HASH, OTHER};
use crate::{at, set_field};
use proptest::{collection, prelude::*, test_runner::TestCaseResult};
use scalens_core::domain::{
    ambition::{self, State},
    receipt::{GateReceipt, VerifiedGateReceipt},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const STAGES: [&str; 5] = ["Baseline", "R1_10x", "R2_100x", "R3_1000x", "Closed"];
const THRESHOLDS: [u16; 4] = [1000, 100, 10, 1];

pub fn strategy() -> impl Strategy<Value = Vec<(u8, u16)>> {
    collection::vec(
        (
            0..7u8,
            prop_oneof![
                Just(0),
                Just(1),
                Just(10),
                Just(100),
                Just(1000),
                0..2000u16
            ],
        ),
        1..25,
    )
}

pub fn snapshot(state: &State) -> Value {
    json!(state)
}

pub fn observed(state: State, row: Value) -> Result<ambition::Transition, String> {
    ambition::advance(
        state,
        serde_json::from_value(row).map_err(|e| e.to_string())?,
    )
}

pub fn verified(input: &str, measured: u16) -> Result<VerifiedGateReceipt, String> {
    let mut row = fixtures::receipt("a", &json!(HASH));
    set_field(&mut row, "input_sha256", json!(input));
    set_field(&mut row, "observed", json!(f64::from(measured)));
    let sealed = fixtures::seal(row);
    let receipt: GateReceipt = serde_json::from_value(sealed).map_err(|e| e.to_string())?;
    receipt.verify_floor()
}

#[allow(
    clippy::too_many_lines,
    reason = "the independent transition table and state comparisons are kept together"
)]
#[allow(
    clippy::cognitive_complexity,
    reason = "explicit duplicate, drift, threshold, and closed-stage branches in the oracle"
)]
pub fn check(actions: Vec<(u8, u16)>) -> TestCaseResult {
    let mut state = State::default();
    let (mut stage, mut input) = (0, None);
    let mut seen = BTreeSet::<(&str, u16)>::new();
    for (kind, measured) in actions {
        let next_input = if matches!(kind, 1 | 4) { OTHER } else { HASH };
        let before = snapshot(&state);
        let receipt = matches!(kind, 3..=5);
        let effective = if kind == 5 { 1 } else { measured };
        let result = if receipt {
            ambition::advance_receipt(
                state.clone(),
                verified(next_input, effective).map_err(super::test_error)?,
            )
        } else {
            let mut row = fixtures::observation(next_input, f64::from(effective));
            if kind == 2 {
                set_field(&mut row, "unit", json!("seconds"));
            }
            if kind == 6 {
                set_field(&mut row, "baseline", json!(2000.0));
            }
            observed(state.clone(), row)
        };
        let drift = input.is_some_and(|current| current != next_input);
        let reference_edit = matches!(kind, 2 | 6);
        if receipt && seen.contains(&(next_input, effective)) {
            let transition = result.map_err(TestCaseError::fail)?;
            prop_assert_eq!(transition.decision, "HOLD_DUPLICATE");
            prop_assert_eq!(snapshot(&transition.state), before);
            continue;
        }
        if (receipt && drift) || (reference_edit && input == Some(HASH)) {
            prop_assert!(result.is_err(), "reference or receipt input changed");
            continue;
        }
        // Reference edits are exercised against an already frozen input. Starting
        // an unrelated experiment with different units is outside this generator.
        if reference_edit {
            continue;
        }
        let decision = if drift {
            stage = 0;
            "HOLD"
        } else if stage == 4 {
            "CLOSE"
        } else if effective
            <= *THRESHOLDS
                .get(stage)
                .ok_or_else(|| TestCaseError::fail("invalid reference stage"))?
        {
            stage += 1;
            if stage == 4 { "CLOSE" } else { "ESCALATE" }
        } else {
            "HOLD"
        };
        input = Some(next_input);
        if receipt {
            seen.insert((next_input, effective));
        }
        let transition = result.map_err(TestCaseError::fail)?;
        let after = snapshot(&transition.state);
        prop_assert_eq!(transition.decision, decision);
        prop_assert_eq!(at(&after, "/stage"), &json!(STAGES.get(stage)));
        prop_assert_eq!(at(&after, "/input_sha256"), &json!(next_input));
        prop_assert_eq!(
            at(&after, "/reference"),
            &json!({"baseline_bits":1000.0_f64.to_bits(),"unit":"ms","direction":"lower"})
        );
        prop_assert_eq!(
            at(&after, "/seen_receipts").as_array().map(Vec::len),
            Some(seen.len())
        );
        state = transition.state;
    }
    Ok(())
}

#[cfg(test)]
pub fn anchors() -> Result<State, String> {
    Ok(ambition::advance_receipt(State::default(), verified(HASH, 1)?)?.state)
}

#[cfg(test)]
pub fn duplicate_control() -> bool {
    anchors().is_ok_and(|state| {
        verified(HASH, 1)
            .and_then(|receipt| ambition::advance_receipt(state.clone(), receipt))
            .is_ok_and(|next| next.decision == "HOLD_DUPLICATE" && next.state == state)
    })
}

#[cfg(test)]
pub fn drift_control() -> bool {
    anchors().is_ok_and(|state| {
        verified(OTHER, 1)
            .is_ok_and(|receipt| ambition::advance_receipt(state.clone(), receipt).is_err())
            && observed(state, fixtures::observation(OTHER, 1.0)).is_ok_and(|next| {
                next.decision == "HOLD" && at(&snapshot(&next.state), "/stage") == "Baseline"
            })
    })
}

#[cfg(test)]
pub fn threshold_control() -> bool {
    anchors().is_ok_and(|state| {
        observed(state, fixtures::observation(HASH, 101.0)).is_ok_and(|next| {
            next.decision == "HOLD" && at(&snapshot(&next.state), "/stage") == "R1_10x"
        })
    })
}

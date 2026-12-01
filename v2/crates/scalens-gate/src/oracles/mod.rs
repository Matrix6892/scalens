pub mod ambition;
pub mod reporting;
pub mod rule;
pub mod triage;

use crate::{Checks, Context};
use proptest::{
    strategy::Strategy,
    test_runner::{Config, RngAlgorithm, TestError, TestRng, TestRunner},
};
use serde_json::json;

pub fn property<S: Strategy>(
    checks: &mut Checks,
    name: &str,
    context: &Context,
    strategy: S,
    test: impl Fn(S::Value) -> proptest::test_runner::TestCaseResult,
) {
    let (seed, cases) = (context.seed, context.cases);
    let config = Config {
        cases,
        failure_persistence: None,
        max_shrink_iters: u32::MAX,
        ..Config::default()
    };
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let mut runner =
        TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes));
    let result = runner.run(&strategy, test);
    checks.check(result.is_ok(), name, || match result {
        Err(TestError::Fail(reason, value)) => json!({
            "seed":seed, "cases":cases, "reproducer":format!("--seed {seed} --cases {cases}"),
            "reason":reason.to_string(),"minimal_input":format!("{value:?}"),
        }),
        Err(TestError::Abort(reason)) => {
            json!({"seed":seed,"cases":cases,"abort":reason.to_string()})
        }
        Ok(()) => serde_json::Value::Null,
    });
}

pub fn test_error(error: impl std::fmt::Display) -> proptest::test_runner::TestCaseError {
    proptest::test_runner::TestCaseError::fail(error.to_string())
}

pub fn median(sorted: &[f64]) -> Option<f64> {
    let high = sorted.len() / 2;
    let middle = *sorted.get(high)?;
    if sorted.len().is_multiple_of(2) {
        Some(f64::midpoint(*sorted.get(high.checked_sub(1)?)?, middle))
    } else {
        Some(middle)
    }
}

pub fn fraction(n: usize, d: usize) -> Option<f64> {
    let (n, d) = (u32::try_from(n).ok()?, u32::try_from(d).ok()?);
    (d != 0).then(|| f64::from(n) / f64::from(d))
}

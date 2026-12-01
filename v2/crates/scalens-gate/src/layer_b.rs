use crate::{
    Checks, Context,
    oracles::{self, ambition, reporting, rule, triage},
};
use proptest::{prelude::*, string::string_regex};
use scalens_core::domain::scope;
use serde_json::json;
use std::path::Path;

#[allow(
    clippy::too_many_lines,
    reason = "declarative registration of the six independent property groups"
)]
pub fn run(context: &Context) -> crate::Result<Checks> {
    let mut checks = Checks::default();
    let cases = context.cases;
    for (walls, expected) in reporting::MEDIAN_BOUNDARIES {
        let result = reporting::median_boundary(walls, expected);
        checks.check(result.is_ok(), "report.differential", || {
            json!({"wall_secs":walls,"expected_median":expected,"reason":result.err().map(|e| e.to_string())})
        });
    }
    let boundary_failures = checks.failures.len();
    oracles::property(
        &mut checks,
        "report.differential",
        context,
        reporting::strategy(),
        reporting::check,
    );
    oracles::property(
        &mut checks,
        "rules.compile",
        context,
        (0..=500usize, 1..300usize),
        |(budget, words)| rule::compile_case(budget, words),
    );
    oracles::property(
        &mut checks,
        "rules.audit",
        context,
        (rule::strategy(), any::<bool>()),
        |(rows, release)| rule::check(rows, release),
    );
    oracles::property(
        &mut checks,
        "triage.differential",
        context,
        (triage::strategy(), 0..6usize),
        |(rows, cap)| triage::check(rows, cap),
    );
    oracles::property(
        &mut checks,
        "ambition.transitions",
        context,
        ambition::strategy(),
        ambition::check,
    );
    let path = || string_regex("[a-z*?]{1,5}(/[a-z*?]{1,5}){0,3}").map_err(Box::new);
    oracles::property(
        &mut checks,
        "scope.symmetry_reflexivity",
        context,
        (path()?, path()?),
        |(a, b)| {
            let (a, b) = (Path::new(&a), Path::new(&b));
            prop_assert_eq!(scope::overlaps(a, b), scope::overlaps(b, a));
            prop_assert!(scope::overlaps(a, a) && scope::overlaps(b, b));
            Ok(())
        },
    );
    let boundaries = reporting::MEDIAN_BOUNDARIES.len();
    let properties = checks.checks - boundaries;
    let failed_properties = checks.failures.len() - boundary_failures;
    checks.details = json!({"cases_per_invariant":cases,"properties":properties,
        "median_boundaries":boundaries,
        "passing_generated_cases":u64::from(cases) * u64::try_from(properties - failed_properties).unwrap_or(0)});
    Ok(checks)
}

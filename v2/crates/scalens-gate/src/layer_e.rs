use crate::{
    Checks, Context, Result, fixtures,
    oracles::{self, reporting, rule, triage},
};
use crate::{at, set_field};
use proptest::{
    prelude::*,
    test_runner::{TestCaseError, TestCaseResult},
};
use scalens_core::domain::{
    ambition::State,
    attempt::AttemptRecord,
    ledger::{Event, FplintScope},
    packet::WorkPacket,
    receipt::GateReceipt,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

fn permutation<T>(rows: &mut [T], seed: u64) {
    let mut rng = crate::simulation::Scheduler(seed);
    for end in (1..rows.len()).rev() {
        if let Ok(index) = usize::try_from(rng.next(u64::try_from(end).unwrap_or(0) + 1)) {
            rows.swap(end, index);
        }
    }
}

fn jsonl(rows: &[Event]) -> std::result::Result<Vec<Event>, TestCaseError> {
    let bytes = rows
        .iter()
        .map(serde_json::to_string)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(oracles::test_error)?
        .join("\n");
    bytes
        .lines()
        .map(|line| serde_json::from_str(line).map_err(oracles::test_error))
        .collect()
}

fn roundtrip<T: DeserializeOwned + Serialize>(input: &Value) -> TestCaseResult {
    let round = |wire: &str| {
        serde_json::from_str::<T>(wire)
            .and_then(|value| serde_json::to_string(&value))
            .map_err(|e| TestCaseError::fail(e.to_string()))
    };
    let one = round(&input.to_string())?;
    let two = round(&one)?;
    prop_assert_eq!(one, two);
    Ok(())
}

fn canonical(input: (u16, bool)) -> TestCaseResult {
    let (measurement, pass) = input;
    let mut receipt = fixtures::receipt("a", &json!(fixtures::HASH));
    set_field(
        &mut receipt,
        "observed",
        json!(f64::from(measurement) / 10.0),
    );
    set_field(&mut receipt, "quality_floor_passed", json!(pass));
    set_field(&mut receipt, "exit_code", json!(u8::from(!pass)));
    let receipt = fixtures::seal(receipt);
    let mut event = fixtures::event();
    set_field(&mut event, "wall_secs", at(&receipt, "/observed").clone());
    if pass {
        set_field(&mut event, "fplint_policy_version", json!(2));
        for key in ["module_fplint", "changed_fplint", "full_crate_fplint"] {
            set_field(&mut event, key, fixtures::fplint(true));
        }
        set_field(&mut event, "fplint_clean", json!(true));
    }
    let mut attempt = fixtures::attempt();
    set_field(&mut attempt, "status", json!("completed"));
    set_field(&mut attempt, "outcome", json!("verified"));
    set_field(&mut attempt, "finished_unix_ms", json!(1000));
    set_field(&mut attempt, "wall_secs", at(&receipt, "/observed").clone());
    set_field(
        &mut attempt,
        "receipt_sha256",
        at(&receipt, "/receipt_sha256").clone(),
    );
    let state = crate::oracles::ambition::observed(
        State::default(),
        fixtures::observation(fixtures::HASH, f64::from(measurement)),
    )
    .map_err(|e| TestCaseError::fail(e.to_string()))?
    .state;
    roundtrip::<WorkPacket>(&fixtures::packet("a"))?;
    roundtrip::<GateReceipt>(&receipt)?;
    roundtrip::<Event>(&event)?;
    roundtrip::<FplintScope>(&fixtures::fplint(pass))?;
    roundtrip::<AttemptRecord>(&attempt)?;
    roundtrip::<State>(
        &serde_json::to_value(state).map_err(|e| TestCaseError::fail(e.to_string()))?,
    )
}

fn scaling(rows: Vec<reporting::Row>, audit_rows: Vec<rule::Sample>, scale: u16) -> TestCaseResult {
    let k = f64::from(scale) / 16.0;
    let base = reporting::events(&rows)?;
    let scaled = base
        .iter()
        .map(|e| {
            let mut row = serde_json::to_value(e).map_err(oracles::test_error)?;
            let wall = at(&row, "/wall_secs")
                .as_f64()
                .ok_or_else(|| oracles::test_error("missing wall time"))?;
            set_field(&mut row, "wall_secs", json!(wall * k));
            serde_json::from_value::<Event>(row).map_err(oracles::test_error)
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (base, scaled) = (reporting::report(&base)?, reporting::report(&scaled)?);
    for field in ["median_wall_secs", "p95_wall_secs"] {
        let original = at(&base, "/model_matrix/0")
            .get(field)
            .unwrap_or(&Value::Null)
            .as_f64()
            .ok_or_else(|| oracles::test_error("missing original time"))?;
        let changed = at(&scaled, "/model_matrix/0")
            .get(field)
            .unwrap_or(&Value::Null)
            .as_f64()
            .ok_or_else(|| oracles::test_error("missing scaled time"))?;
        let expected = original * k;
        prop_assert!((changed - expected).abs() <= expected.abs() * 1e-12);
    }
    let original = rule::audit(&rule::events(&audit_rows, 1.0)?, true)?;
    let scaled = rule::audit(&rule::events(&audit_rows, k)?, true)?;
    prop_assert_eq!(
        at(&scaled, "/results/0/verdict"),
        at(&original, "/results/0/verdict")
    );
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "the relations and case denominators are declared together"
)]
pub fn run(context: &Context) -> Result<Checks> {
    let mut checks = Checks::default();
    let (seed, cases) = (context.seed, context.cases);
    oracles::property(
        &mut checks,
        "report.permutation",
        context,
        (reporting::strategy(), any::<u64>()),
        |(rows, order)| {
            let mut rows = jsonl(&reporting::events(&rows)?)?;
            let expected = reporting::report(&rows)?;
            permutation(&mut rows, order);
            prop_assert_eq!(reporting::report(&jsonl(&rows)?)?, expected);
            Ok(())
        },
    );
    oracles::property(
        &mut checks,
        "audit.permutation",
        context,
        (rule::strategy(), any::<u64>()),
        |(rows, order)| {
            let mut rows = jsonl(&rule::events(&rows, 1.0)?)?;
            let expected = rule::audit(&rows, true)?;
            permutation(&mut rows, order);
            prop_assert_eq!(rule::audit(&jsonl(&rows)?, true)?, expected);
            Ok(())
        },
    );
    oracles::property(
        &mut checks,
        "latency.scaling",
        context,
        (reporting::scalable_strategy(), rule::strategy(), 1..250u16),
        |(rows, audit, k)| scaling(rows, audit, k),
    );
    oracles::property(
        &mut checks,
        "triage.permutation",
        context,
        (triage::strategy(), 0..6usize, any::<u64>()),
        |(rows, cap, order)| {
            let mut rows: Vec<_> = rows
                .iter()
                .enumerate()
                .map(|(i, r)| triage::wire(i, r))
                .collect();
            let expected = triage::actual(rows.clone(), cap)?;
            permutation(&mut rows, order);
            let actual = triage::actual(rows, cap)?;
            prop_assert_eq!(triage::kept_ids(&actual), triage::kept_ids(&expected));
            prop_assert_eq!(
                at(&actual, "/verified_regressions"),
                at(&expected, "/verified_regressions")
            );
            Ok(())
        },
    );
    oracles::property(
        &mut checks,
        "canonical_json.roundtrip",
        context,
        (0..1000u16, any::<bool>()),
        canonical,
    );
    let generated_passed = checks.checks - checks.failures.len();
    let mut rng = crate::simulation::Scheduler(seed);
    let mut cuts = [0, 1, 2];
    permutation(&mut cuts, rng.next(u64::MAX));
    for cut in cuts {
        let incident = format!("case-{}", rng.next(10000));
        let result = crate::simulation::replay::replay(context, cut, &incident);
        checks.check(result.is_ok(), "crash_replay.equivalence", || {
            json!({"seed":seed,"cut":cut,"incident":incident,"error":result.err().map(|e|e.to_string())})
        });
    }
    checks.details = json!({"cases_per_invariant":cases,"properties":5,
        "passing_generated_cases":u64::from(cases) * u64::try_from(generated_passed)?, "crash_cut_comparisons":cuts.len()});
    Ok(checks)
}

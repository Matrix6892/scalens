mod manifests;
mod rustdoc;
use crate::{Checks, fixtures};
use crate::{at, set_field};
use fixtures::{HASH, OTHER};
pub use rustdoc::run;
use scalens_core::domain::{
    ambition::State,
    attempt::AttemptRecord,
    inbox::{Coordinator, Incident},
    ledger::{Event, FplintScope},
    packet::WorkPacket,
    pin::Manifest,
    receipt::GateReceipt,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn probe<T: DeserializeOwned>(c: &mut Checks, name: &str, candidate: &str, valid: bool) {
    let actual = serde_json::from_str::<T>(candidate);
    c.check(actual.is_ok() == valid, name, || {
        json!({"input":candidate,"expected_valid":valid,"decoder_error":actual.err().map(|e|e.to_string())})
    });
}

fn matrix<T: DeserializeOwned>(
    c: &mut Checks,
    name: &str,
    base: Value,
    cases: &[(&str, &str, Value)],
) {
    probe::<T>(c, &format!("{name}.control"), &base.to_string(), true);
    for (id, path, changed) in cases {
        let mut row = base.clone();
        if let Some(field) = row.pointer_mut(path) {
            *field = changed.clone();
        } else {
            set_field(&mut row, path.trim_start_matches('/'), changed.clone());
        }
        probe::<T>(c, &format!("{name}.{id}"), &row.to_string(), false);
    }
}

fn packets(c: &mut Checks) {
    matrix::<WorkPacket>(
        c,
        "packet",
        fixtures::packet("a"),
        &[
            ("version", "/version", json!(2)),
            ("identity", "/attempt_id", json!(".")),
            ("digest", "/input_sha256", json!("a")),
            ("unknown", "/unexpected", Value::Null),
            ("budget", "/budget/max_minutes", json!(0)),
            ("steps", "/budget/max_steps", json!(0)),
            ("words", "/budget/max_words", json!(0)),
            ("rework", "/budget/max_rework", json!(3)),
            ("paths", "/writable_paths/0", json!("../src")),
            ("absolute", "/writable_paths/0", json!("/src")),
            ("glob", "/writable_paths/0", json!("src/[ab]")),
            ("reviewer", "/route/role", json!("reviewer")),
            ("author", "/writable_paths", json!([])),
            ("criteria_empty", "/criteria", json!([])),
            ("criteria", "/criteria/0/ceiling", json!(1100)),
            ("criterion_floor", "/criteria/0/floor", json!(0)),
            ("criterion_unit", "/criteria/0/unit", json!(" ")),
        ],
    );
    let mut duplicate = fixtures::packet("a");
    let criterion = at(&duplicate, "/criteria/0").clone();
    if let Some(criteria) = duplicate
        .pointer_mut("/criteria")
        .and_then(Value::as_array_mut)
    {
        criteria.push(criterion);
    }
    probe::<WorkPacket>(
        c,
        "packet.criterion_duplicate",
        &duplicate.to_string(),
        false,
    );
}

fn receipts(c: &mut Checks) {
    let payload = fixtures::receipt("a", &json!(HASH));
    let sealed = fixtures::seal(payload.clone());
    matrix::<GateReceipt>(
        c,
        "receipt",
        sealed.clone(),
        &[
            ("digest", "/receipt_sha256", json!(OTHER)),
            (
                "digest_case",
                "/receipt_sha256",
                json!(
                    at(&sealed, "/receipt_sha256")
                        .as_str()
                        .unwrap_or_default()
                        .to_uppercase()
                ),
            ),
            ("payload_edit", "/wall_ms", json!(26)),
            ("unknown", "/unknown", json!(false)),
        ],
    );
    for (key, bogus) in [
        ("version", json!(2)),
        ("kind", json!("unknown")),
        ("baseline", json!(0)),
        ("observed", json!(-1)),
        ("tool_sha256", json!("invalid")),
        ("exit_code", json!(1)),
    ] {
        let mut row = payload.clone();
        set_field(&mut row, key, bogus);
        probe::<GateReceipt>(
            c,
            &format!("receipt.{key}"),
            &fixtures::seal(row).to_string(),
            false,
        );
    }
    receipt_labels(c, &payload);
    let mut failed = payload;
    set_field(&mut failed, "quality_floor_passed", json!(false));
    set_field(&mut failed, "exit_code", json!(1));
    let wire = fixtures::seal(failed);
    let read = serde_json::from_str::<GateReceipt>(&wire.to_string());
    c.check(
        read.is_ok_and(|receipt| receipt.verify_floor().is_err()),
        "receipt.floor",
        || wire,
    );
}

fn receipt_labels(c: &mut Checks, payload: &Value) {
    for key in ["criterion_id", "unit", "tool"] {
        for (case, label) in [("empty", ""), ("whitespace", " \t")] {
            let mut row = payload.clone();
            set_field(&mut row, key, json!(label));
            probe::<GateReceipt>(
                c,
                &format!("receipt.{key}.{case}"),
                &fixtures::seal(row).to_string(),
                false,
            );
        }
    }
}

fn telemetry(c: &mut Checks) {
    matrix::<FplintScope>(
        c,
        "fplint",
        fixtures::fplint(false),
        &[
            ("count", "/findings_count", json!(2)),
            (
                "overflow",
                "/findings_by_rule",
                json!({"P3":u32::MAX,"P4":1}),
            ),
            ("digest", "/log_sha256", json!("bad")),
            ("ref", "/receipt_ref", json!(" ")),
            ("exit", "/exit_code", json!(0)),
            ("status", "/status", json!("NOT_RUN")),
            ("unknown", "/unknown", json!(false)),
        ],
    );
    matrix::<Event>(
        c,
        "event",
        fixtures::event(),
        &[
            ("unknown", "/unknown", json!(false)),
            ("version", "/fplint_policy_version", json!(3)),
            ("missing_scopes", "/fplint_policy_version", json!(2)),
            ("missing_policy", "/module_fplint", fixtures::fplint(true)),
            ("negative", "/wall_secs", json!(-0.1)),
            ("outcome", "/outcome", json!(" ")),
            ("project", "/project", json!(" ")),
            ("digest", "/sop_sha256", json!("a")),
        ],
    );
    let mut event = fixtures::event();
    set_field(&mut event, "fplint_policy_version", json!(2));
    for key in ["module_fplint", "changed_fplint", "full_crate_fplint"] {
        set_field(&mut event, key, fixtures::fplint(false));
    }
    set_field(&mut event, "fplint_clean", json!(false));
    matrix::<Event>(
        c,
        "event.v2",
        event,
        &[
            ("conflicting_legacy", "/fplint_clean", json!(true)),
            ("missing_scope", "/full_crate_fplint", Value::Null),
        ],
    );
}

fn attempts(c: &mut Checks) {
    matrix::<AttemptRecord>(
        c,
        "attempt",
        fixtures::attempt(),
        &[
            ("version", "/version", json!(2)),
            ("status", "/status", json!("completed")),
            ("open_finish", "/finished_unix_ms", json!(12)),
            ("open_outcome", "/outcome", json!("verified")),
            ("open_digest", "/receipt_sha256", json!(HASH)),
            ("digest", "/packet_sha256", json!("bad")),
            ("unknown", "/unknown", Value::Null),
        ],
    );
    let mut done = fixtures::attempt();
    set_field(&mut done, "status", json!("completed"));
    set_field(&mut done, "outcome", json!("verified"));
    set_field(&mut done, "finished_unix_ms", json!(25));
    set_field(&mut done, "wall_secs", json!(0.015));
    matrix::<AttemptRecord>(
        c,
        "attempt.legacy",
        done,
        &[
            ("mismatch", "/status", json!("quarantined")),
            ("outcome", "/outcome", json!("ambiguous")),
            ("negative", "/wall_secs", json!(-1.0)),
            ("receipt", "/receipt_sha256", json!("bad")),
        ],
    );
}

fn ambition(c: &mut Checks) {
    matrix::<State>(
        c,
        "ambition.baseline",
        json!({"stage":"Baseline"}),
        &[
            ("stage", "/stage", json!("R1_10x")),
            ("partial", "/input_sha256", json!(HASH)),
            ("packet", "/packet_sha256", json!(HASH)),
            ("unknown", "/unknown", Value::Null),
        ],
    );
    matrix::<State>(
        c,
        "ambition.frozen",
        json!({
            "stage":"R1_10x","input_sha256":HASH,
            "reference":{"baseline_bits":1.0_f64.to_bits(),"unit":"ms","direction":"lower"},
            "seen_receipts":[],
        }),
        &[
            ("input", "/input_sha256", Value::Null),
            (
                "baseline",
                "/reference/baseline_bits",
                json!(f64::NAN.to_bits()),
            ),
            ("unit", "/reference/unit", json!(" ")),
            ("receipts", "/seen_receipts", json!(["bad"])),
            ("duplicate_receipts", "/seen_receipts", json!([HASH, HASH])),
            ("packet_without_receipts", "/packet_sha256", json!(HASH)),
        ],
    );
}

fn manifests(c: &mut Checks) {
    let header = [
        ("version", "/version", json!(2)),
        ("unknown", "/unknown", Value::Null),
    ];
    manifests::tool_and_rule(c, &header);
    let pins = json!({"version":1,"tools":{"checker":{"path":"/bin/true","sha256":HASH}}});
    matrix::<Manifest>(c, "pins", pins.clone(), &header);
    matrix::<Manifest>(
        c,
        "pins.tool",
        pins,
        &[
            ("empty", "/tools", json!({})),
            ("relative", "/tools/checker/path", json!("../true")),
            ("digest", "/tools/checker/sha256", json!("bad")),
        ],
    );
    let coordinator = json!({"version":1,"thread_id":"thread-1","environment_id":null});
    matrix::<Coordinator>(c, "coordinator", coordinator.clone(), &header);
    matrix::<Coordinator>(
        c,
        "coordinator.route",
        coordinator,
        &[
            ("thread", "/thread_id", json!("x..y")),
            ("environment", "/environment_id", json!(" ")),
        ],
    );
    let mut event = fixtures::event();
    set_field(&mut event, "incident_id", json!("incident-1"));
    matrix::<Incident>(
        c,
        "incident",
        json!({"event":event,"novel":false,"record_ledger":true}),
        &[
            ("version", "/version", json!(2)),
            ("id", "/event/incident_id", json!("..")),
            ("unknown", "/unknown", Value::Null),
        ],
    );
}

pub fn contracts() -> Checks {
    let mut checks = Checks::default();
    packets(&mut checks);
    receipts(&mut checks);
    telemetry(&mut checks);
    attempts(&mut checks);
    ambition(&mut checks);
    manifests(&mut checks);
    for bad in ["1e309", "-1e309", "NaN", "Infinity"] {
        let mut wire = fixtures::event().to_string();
        wire.pop();
        wire.push_str(&format!(",\"wall_secs\":{bad}}}"));
        probe::<Event>(&mut checks, "event.non_finite", &wire, false);
    }
    checks
}

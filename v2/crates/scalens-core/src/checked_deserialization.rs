use crate::domain::{
    ambition::State,
    attempt::AttemptRecord,
    compiler::ToolManifest,
    inbox::{Coordinator, Incident},
    ledger::{Event, FplintScope},
    packet::WorkPacket,
    pin::Manifest,
    receipt::{self, GateReceipt, UnsealedGateReceipt},
    rules::RuleManifest,
    types::{AttemptId, InputDigest, NonEmpty, NonNegativeFinite, OutcomeClass, PositiveFinite},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn invalid<T: DeserializeOwned>(value: Value, edits: &[(&str, Value)]) {
    assert!(serde_json::from_str::<T>(&value.to_string()).is_ok(), "{value}");
    for (path, bad) in edits {
        let mut changed = value.clone();
        if let Some(field) = changed.pointer_mut(path) {
            *field = bad.clone();
        } else {
            let key = path.strip_prefix('/').expect("top-level field");
            changed[key] = bad.clone();
        }
        assert!(serde_json::from_str::<T>(&changed.to_string()).is_err(), "{path}: {changed}");
    }
}

fn event() -> Value {
    json!({"project":"p","model":"sol","effort":"high","role":"author","outcome":"verified_accept_clean"})
}

fn fail_scope() -> Value {
    json!({"status":"FAIL","exit_code":1,"receipt_ref":"r#/1","log_sha256":HASH,
        "findings_count":2,"findings_by_rule":{"P3":2}})
}

#[test]
fn primitive_boundaries() {
    for id in ["", ".", "..", "a/b", "é", &"a".repeat(129)] {
        assert!(id.parse::<AttemptId>().is_err(), "{id}");
    }
    let upper = HASH.to_ascii_uppercase().parse::<InputDigest>().unwrap();
    assert_eq!(upper.as_str(), HASH);
    assert!(serde_json::from_str::<InputDigest>(r#""a""#).is_err());
    assert!(serde_json::from_str::<NonEmpty>(r#""  ""#).is_err());
    assert_eq!(serde_json::from_str::<NonEmpty>(r#""  hi  ""#).unwrap().as_str(), "hi");
    assert!(PositiveFinite::try_from(0.).is_err());
    assert!(PositiveFinite::try_from(f64::INFINITY).is_err());
    assert!(NonNegativeFinite::try_from(f64::NAN).is_err());
}

#[test]
fn work_packet_checks_budget_paths_and_criteria() {
    invalid::<WorkPacket>(
        json!({
            "version":1,"attempt_id":"a","route":{"model":"sol","effort":"high","role":"author"},
            "consumer_outcome":"Measure CLI overhead","input_sha256":HASH,"writable_paths":["src"],
            "budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
            "criteria":[{"id":"time","metric":"latency","unit":"ms","direction":"lower",
                "floor":1000,"ceiling":10,"gate_tool":"checker"}],
        }),
        &[
            ("/version", json!(2)),
            ("/attempt_id", json!("..")),
            ("/input_sha256", json!("bad")),
            ("/route/role", json!("reviewer")),
            ("/budget/max_minutes", json!(0)),
            ("/writable_paths/0", json!("../src")),
            ("/criteria/0/floor", json!(0.0)),
            ("/criteria/0/ceiling", json!(1100)),
            ("/extra", json!(true)),
        ],
    );
}

fn seal_fixture(mut payload: Value) -> Value {
    payload["receipt_sha256"] = json!(receipt::sha256(&serde_json::to_vec(&payload).unwrap()));
    payload
}

#[test]
fn gate_receipt_checks_signed_payload_and_invariants() {
    let payload = json!({"version":1,"kind":"gate_run","attempt_id":"a","packet_sha256":HASH,
        "criterion_id":"time","input_sha256":HASH,"tool":"checker","tool_sha256":HASH,
        "argv":[],"exit_code":0,"wall_ms":25,"stdout_sha256":HASH,"stderr_sha256":HASH,
        "baseline":1000.0,"observed":25.0,"unit":"ms","direction":"lower","quality_floor_passed":true});
    invalid::<GateReceipt>(
        seal_fixture(payload.clone()),
        &[("/receipt_sha256", json!(HASH)), ("/wall_ms", json!(26)), ("/extra", json!("ignored"))],
    );
    for (key, value) in [
        ("version", json!(2)),
        ("kind", json!("other")),
        ("exit_code", json!(1)),
        ("baseline", json!(0)),
        ("observed", json!(-1)),
        ("tool_sha256", json!("bad")),
    ] {
        let mut bad = payload.clone();
        bad[key] = value;
        assert!(serde_json::from_str::<GateReceipt>(&seal_fixture(bad).to_string()).is_err(), "{key}");
    }
    for key in ["criterion_id", "unit", "tool"] {
        let mut empty = payload.clone();
        empty[key] = json!(" \t");
        assert!(serde_json::from_value::<UnsealedGateReceipt>(empty.clone()).unwrap().seal().is_err());
        assert!(serde_json::from_value::<GateReceipt>(seal_fixture(empty)).is_err());
    }
    let mut failed = payload;
    failed["quality_floor_passed"] = json!(false);
    failed["observed"] = json!(-1.0);
    let read = serde_json::from_str::<GateReceipt>(&seal_fixture(failed).to_string()).unwrap();
    assert!(read.verify_floor().is_err());
}

#[test]
fn fplint_checks_status_requirements_and_count_overflow() {
    invalid::<FplintScope>(
        fail_scope(),
        &[
            ("/findings_count", json!(1)),
            ("/findings_by_rule", json!({"P3":u32::MAX,"P2":3})),
            ("/receipt_ref", json!(" ")),
            ("/exit_code", json!(0)),
            ("/status", json!("NOT_RUN")),
            ("/extra", json!(false)),
        ],
    );
    let uncounted = format!(r#"{{"status":"FAIL","exit_code":1,"receipt_ref":"r","log_sha256":"{HASH}"}}"#);
    assert!(serde_json::from_str::<FplintScope>(&uncounted).is_ok());
}

#[test]
fn event_checks_policy_without_a_second_validation_step() {
    let extended = event();
    let read: Event = serde_json::from_str(&extended.to_string()).unwrap();
    assert_eq!(read.outcome.class(), OutcomeClass::Verified);
    assert_eq!(read.outcome.as_str(), "verified_accept_clean");
    invalid::<Event>(
        event(),
        &[
            ("/project", json!(" ")),
            ("/outcome", json!(" ")),
            ("/wall_secs", json!(-0.1)),
            ("/multiplier", json!(-1)),
            ("/module_fplint", fail_scope()),
            ("/fplint_policy_version", json!(2)),
            ("/extra", json!("ignored")),
        ],
    );
    let mut typed = event();
    typed["fplint_policy_version"] = json!(2);
    for scope in ["module_fplint", "changed_fplint", "full_crate_fplint"] {
        typed[scope] = fail_scope();
    }
    typed["fplint_clean"] = json!(false);
    invalid::<Event>(typed, &[("/fplint_clean", json!(true)), ("/full_crate_fplint", Value::Null)]);
}

#[test]
fn attempt_record_checks_phase_and_loads_legacy_terminal_records() {
    let mut record = json!({
        "version":1,"attempt_id":"a","project":"p","packet_sha256":HASH,"input_sha256":HASH,
        "model":"sol","effort":"high","role":"author","status":"started","started_unix_ms":10,
        "rework_count":0,"pending_questions":0,
    });
    invalid::<AttemptRecord>(
        record.clone(),
        &[
            ("/status", json!("completed")),
            ("/finished_unix_ms", json!(12)),
            ("/outcome", json!("verified")),
            ("/packet_sha256", json!("bad")),
            ("/attempt_id", json!(".")),
            ("/version", json!(2)),
            ("/extra", json!(false)),
        ],
    );
    record["status"] = json!("completed");
    record["outcome"] = json!("verified");
    record["finished_unix_ms"] = json!(25);
    record["wall_secs"] = json!(0.015);
    invalid::<AttemptRecord>(record, &[("/status", json!("quarantined")), ("/wall_secs", json!(-1))]);
}

#[test]
fn ambition_state_checks_frozen_reference() {
    invalid::<State>(
        json!({"stage":"Baseline","input_sha256":null,"reference":null}),
        &[
            ("/stage", json!("R1_10x")),
            ("/input_sha256", json!(HASH)),
            ("/packet_sha256", json!(HASH)),
            ("/extra", json!(true)),
        ],
    );
    invalid::<State>(
        json!({
            "stage":"R1_10x","input_sha256":HASH,
            "reference":{"baseline_bits": 1.0_f64.to_bits(),"unit":"ms","direction":"lower"},
        }),
        &[
            ("/input_sha256", Value::Null),
            ("/reference/baseline_bits", json!(f64::NAN.to_bits())),
            ("/reference/unit", json!("")),
            ("/seen_receipts", json!(["bad"])),
            ("/seen_receipts", json!([HASH,HASH.to_ascii_uppercase()])),
            ("/packet_sha256", json!(HASH)),
        ],
    );
}

#[test]
fn registry_manifest_entries_are_unique_and_nonempty() {
    let tool = json!({"id":"checker","binary":"check","primitives":[],"domains":[],"invoke_hint":""});
    invalid::<ToolManifest>(
        json!({"version":1,"tools":[tool]}),
        &[
            ("/tools/0/id", json!("")),
            ("/tools/0/binary", json!(" ")),
            ("/tools", json!([tool,tool])),
        ],
    );
    let rule = json!({"id":"check","layer":"L0","text":"Run checker.","status":"active"});
    invalid::<RuleManifest>(
        json!({"version":1,"rules":[rule]}),
        &[
            ("/rules/0/id", json!(" ")),
            ("/rules/0/text", json!("")),
            ("/rules", json!([rule,rule])),
        ],
    );
}

#[test]
fn manifest_versions_and_unknown_fields_are_checked() {
    let invalid_header = [("/version", json!(2)), ("/other", json!(true))];
    invalid::<ToolManifest>(json!({"version":1,"tools":[]}), &invalid_header);
    invalid::<RuleManifest>(json!({"version":1,"rules":[]}), &invalid_header);
    let pins = json!({"version":1,"tools":{"checker":{"path":"/bin/true","sha256":HASH}}});
    invalid::<Manifest>(pins.clone(), &invalid_header);
    invalid::<Manifest>(
        pins,
        &[
            ("/tools", json!({})),
            ("/tools/checker/path", json!("../bin/true")),
            ("/tools/checker/sha256", json!("missing")),
        ],
    );
    invalid::<Coordinator>(json!({"version":1,"thread_id":"t","environment_id":null}), &invalid_header);
    invalid::<Coordinator>(json!({"version":1,"thread_id":"t"}), &[("/thread_id", json!("x..y"))]);
    let mut row = event();
    row["incident_id"] = json!("test");
    invalid::<Incident>(
        json!({"event":row,"novel":false,"record_ledger":true}),
        &[("/version", json!(2)), ("/event/incident_id", json!("..")), ("/extra", json!(false))],
    );
}

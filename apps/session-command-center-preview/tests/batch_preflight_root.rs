use serde_json::{Value, json};
use session_command_center_preview::worker::preflight::evaluate;
fn input() -> Value {
    json!({"schema_version":1,"credential":"valid","capability":"supported","quote_usd_micros":50000,"remaining_usd_micros":50000,"active_jobs":0,"max_parallel":25,"same_config":true,"check_age_seconds":60,"max_age_seconds":60})
}
#[test]
fn allows_exact_budget_and_freshness_boundary() {
    assert_eq!(
        evaluate(&input()).unwrap(),
        json!({"decision":"admit","reasons":[]})
    );
    let mut v = input();
    v["quote_usd_micros"] = json!(u64::MAX);
    v["remaining_usd_micros"] = json!(u64::MAX);
    v["active_jobs"] = json!(24);
    assert_eq!(evaluate(&v).unwrap()["decision"], "admit");
}
#[test]
fn capacity_only_waits_but_any_invalid_condition_blocks() {
    let mut v = input();
    v["active_jobs"] = json!(25);
    assert_eq!(
        evaluate(&v).unwrap(),
        json!({"decision":"wait","reasons":["capacity_full"]})
    );
    v["credential"] = json!("invalid");
    v["capability"] = json!("unknown");
    v["same_config"] = json!(false);
    v["remaining_usd_micros"] = json!(49999);
    assert_eq!(
        evaluate(&v).unwrap(),
        json!({"decision":"block","reasons":["budget_exceeded","capability_unknown","capacity_full","credential_invalid","stale_preflight"]})
    );
}
#[test]
fn independently_varied_refusal_reasons() {
    for (field, value, reason) in [
        ("credential", json!("unknown"), "credential_unknown"),
        ("credential", json!("invalid"), "credential_invalid"),
        ("capability", json!("unsupported"), "capability_unsupported"),
        ("capability", json!("unknown"), "capability_unknown"),
        ("same_config", json!(false), "stale_preflight"),
        ("check_age_seconds", json!(61), "stale_preflight"),
        ("quote_usd_micros", json!(50001), "budget_exceeded"),
    ] {
        let mut v = input();
        v[field] = value;
        assert_eq!(
            evaluate(&v).unwrap(),
            json!({"decision":"block","reasons":[reason]}),
            "{field}"
        );
    }
    let mut v = input();
    v["same_config"] = json!(false);
    v["check_age_seconds"] = json!(u64::MAX);
    assert_eq!(evaluate(&v).unwrap()["reasons"], json!(["stale_preflight"]));
}
#[test]
fn rejects_malformed_instead_of_coercing_or_defaulting() {
    for field in input().as_object().unwrap().keys() {
        let mut v = input();
        v.as_object_mut().unwrap().remove(field);
        assert!(evaluate(&v).is_err(), "missing {field}");
    }
    for field in [
        "schema_version",
        "quote_usd_micros",
        "remaining_usd_micros",
        "active_jobs",
        "max_parallel",
        "check_age_seconds",
        "max_age_seconds",
    ] {
        for wrong in [json!(-1), json!(1.0), json!("1"), Value::Null, json!(true)] {
            let mut v = input();
            v[field] = wrong;
            assert!(evaluate(&v).is_err(), "{field}: {v}");
        }
    }
    for (field, wrong) in [
        ("schema_version", json!(2)),
        ("max_parallel", json!(0)),
        ("max_parallel", json!(36)),
        ("max_age_seconds", json!(0)),
        ("same_config", json!("true")),
        ("credential", json!("VALID")),
        ("capability", json!("valid")),
        ("extra", json!(1)),
    ] {
        let mut v = input();
        v[field] = wrong;
        assert!(evaluate(&v).is_err(), "{v}");
    }
    for v in [Value::Null, json!([]), json!(true)] {
        assert!(evaluate(&v).is_err());
    }
}
#[test]
fn boundary_capacity_and_zero_cost() {
    let mut v = input();
    v["max_parallel"] = json!(1);
    v["quote_usd_micros"] = json!(0);
    v["remaining_usd_micros"] = json!(0);
    assert_eq!(evaluate(&v).unwrap()["decision"], "admit");
    v["active_jobs"] = json!(u64::MAX);
    assert_eq!(evaluate(&v).unwrap()["decision"], "wait");
}

#[test]
fn cli_consumer_distinguishes_admit_wait_block_and_invalid_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("request.json");
    for (value, code, decision) in [
        (input(), 0, Some("admit")),
        (
            {
                let mut v = input();
                v["active_jobs"] = json!(25);
                v
            },
            3,
            Some("wait"),
        ),
        (
            {
                let mut v = input();
                v["credential"] = json!("invalid");
                v
            },
            3,
            Some("block"),
        ),
        // Existing Scalens CLI uses exit 2 for invalid input; preserve that convention.
        (json!({}), 2, None),
    ] {
        std::fs::write(&file, serde_json::to_vec(&value).unwrap()).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["worker", "preflight-evaluate", "--request"])
            .arg(&file)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if let Some(d) = decision {
            let got: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(got["decision"], d);
        } else {
            assert!(out.stdout.is_empty());
            assert!(!out.stderr.is_empty());
        }
    }
}

use crate::{
    Context, fixtures, layer_a,
    oracles::{ambition, rule, triage},
    simulation::Sandbox,
};
use scalens_core::domain::admit::{self, DataClass, Request};
use serde_json::json;
use std::{env, path::PathBuf};

fn attempt(s: &Sandbox, invariant: &str) -> crate::Result<bool> {
    let started = s.start("a", 0)?;
    s.finish("a", false, 2)?;
    let receipt = s.receipt("a", &started)?;
    let done = s.finish("a", true, 0)?;
    if invariant == "attempt.verified_digest" {
        return Ok(
            done["receipt_sha256"] == receipt["receipt_sha256"] && done["status"] == "completed"
        );
    }
    let output = s
        .state_command(
            "attempt",
            "finish",
            &[
                "--attempt-id",
                "a",
                "--outcome",
                "verified",
                "--receipt",
                "receipt",
            ],
        )
        .output()?;
    let durable = s.state("attempt", "status", &["--attempt-id", "a"], 0)?;
    Ok(output.status.code() == Some(2) && durable == done && s.ledger()?.len() == 1)
}

fn inbox(s: &Sandbox) -> crate::Result<bool> {
    s.emit("same", "alpha", 0)?;
    let name = "state/inbox/pending/same.json";
    let before = (s.read(name)?, s.ledger()?);
    let output = s
        .state_command(
            "inbox",
            "emit",
            &crate::simulation::emit_args("same", "beta"),
        )
        .output()?;
    Ok(output.status.code() == Some(2) && before == (s.read(name)?, s.ledger()?))
}

fn disk(s: &Sandbox) -> crate::Result<bool> {
    s.write("local-file", b"sentinel")?;
    std::os::unix::fs::symlink("local-file", s.path().join("alias"))?;
    let output = s
        .command(&[
            "report",
            "synthesize",
            "--state-dir",
            "state",
            "--out",
            "alias",
        ])
        .output()?;
    Ok(output.status.code() == Some(2) && s.read("local-file")?.as_deref() == Some(b"sentinel"))
}

fn admit(probe: &str) -> bool {
    let (model, class, fc) = if probe == "admit.privacy" {
        ("synthetic-free", DataClass::Private, "FC-28")
    } else {
        ("terra", DataClass::Public, "FC-31")
    };
    let report = admit::preflight(&Request {
        model: model.into(),
        effort: Some("high".into()),
        role: None,
        data_class: class,
        active_slots: 0,
        slot_cap: None,
        free_qa_headroom: 3,
        depth: 1,
    })
    .report();
    let report = serde_json::to_value(report).expect("serializable admission");
    report["admitted"] == false
        && report["checks"]
            .as_array()
            .expect("admission checks")
            .iter()
            .any(|check| check["failure_class"] == fc)
}

fn run(probe: &str) -> crate::Result<bool> {
    let response = match probe {
        "packet.budget" | "packet.paths" | "packet.criteria" | "receipt.digest"
        | "receipt.exit_code" | "receipt.floor" => {
            let report = layer_a::contracts();
            !report.failures.iter().any(|f| f["invariant"] == probe)
        }
        "attempt.verified_digest" | "attempt.terminal" | "inbox.conflict" | "disk.symlink" => {
            let context = Context {
                seed: crate::DEFAULT_SEED,
                cases: 1,
                bin: env::var_os("SCALENS_GATE_MUTATION_BIN")
                    .ok_or("missing mutation CLI")?
                    .into(),
                repo: PathBuf::new(),
                scratch: Some(tempfile::tempdir_in(env::current_dir()?)?),
            };
            let s = Sandbox::new(&context)?;
            return match probe {
                "inbox.conflict" => inbox(&s),
                "disk.symlink" => disk(&s),
                _ => attempt(&s, probe),
            };
        }
        "ambition.duplicate" => ambition::duplicate_control(),
        "ambition.drift" => ambition::drift_control(),
        "ambition.threshold" => ambition::threshold_control(),
        "rules.tokens" => rule::compile_case(500, 240).is_ok(),
        "rules.selector" => rule::compile_case(250, 1).is_ok(),
        "rules.latency" => rule::latency_control(),
        "admit.privacy" | "admit.effort" => admit(probe),
        "triage.placeholder" => {
            let report = triage::actual(
                [json!({"id":"r","severity":"P1","counterexample":"fixture",
                "decision_changed":true,"proof_receipt_sha256":fixtures::HASH})],
                5,
            )
            .map_err(|e| e.to_string())?;
            report["cut"][0]["decision"] == "PARANOIA_CUT" && report["verified_regressions"] == 0
        }
        _ => return Err(format!("unknown mutation oracle {probe}").into()),
    };
    Ok(response)
}

#[test]
fn mutation_oracle() {
    let Ok(probe) = env::var("SCALENS_GATE_MUTATION_PROBE") else {
        return;
    };
    match run(&probe) {
        Ok(true) => println!("scalens-gate oracle {probe}: pass"),
        Ok(false) => {
            println!("scalens-gate oracle {probe}: falsified");
            panic!("target invariant failed");
        }
        Err(error) => panic!("oracle setup error: {error}"),
    }
}

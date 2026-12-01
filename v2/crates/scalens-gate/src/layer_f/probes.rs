use crate::{
    Context, fixtures, layer_a,
    oracles::{ambition, reporting, rule, triage},
    set_field,
    simulation::{Sandbox, emit_args},
};
use scalens_core::domain::admit::{self, DataClass, Request};
use serde_json::json;
use std::{env, fs, os::unix::fs::PermissionsExt, path::PathBuf};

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
    let durable = s.read_json("state/attempts/a.json")?;
    Ok(output.status.code() == Some(2)
        && String::from_utf8_lossy(&output.stderr).contains("attempt already terminal")
        && durable == done
        && s.read("state/attempts/.finish.json.pending")?.is_none()
        && s.ledger()?.len() == 1)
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

fn inbox_ledger_first(s: &Sandbox) -> crate::Result<bool> {
    let args = emit_args("same", "alpha");
    let mut seed = args.to_vec();
    seed.pop(); // --record-ledger belongs to inbox emit, not memory record.
    seed.extend(["--failure-class", "FC-9"]);
    s.state("memory", "record", &seed, 0)?;
    let ledger = s.read("state/events.jsonl")?;
    let output = s.state_command("inbox", "emit", &args).output()?;
    Ok(output.status.code() == Some(2)
        && String::from_utf8_lossy(&output.stderr).contains("conflicts with existing ledger event")
        && !s.path().join("state/inbox/pending").try_exists()?
        && s.read("state/events.jsonl")? == ledger)
}

fn memory_inbox_conflict(s: &Sandbox) -> crate::Result<bool> {
    s.emit("same", "alpha", 0)?;
    const LEDGER: &str = "state/events.jsonl";
    const PENDING: &str = "state/inbox/pending/same.json";
    let before = (s.read(LEDGER)?, s.read(PENDING)?);
    let args = emit_args("same", "alpha");
    let mut conflicting = args.to_vec();
    conflicting.pop();
    conflicting.extend(["--failure-class", "FC-9"]);
    let output = s.state_command("memory", "record", &conflicting).output()?;
    if output.status.code() != Some(2)
        || !String::from_utf8_lossy(&output.stderr).contains("conflicts with existing inbox incident")
        || (s.read(LEDGER)?, s.read(PENDING)?) != before
    {
        return Ok(false);
    }
    s.emit("other", "alpha", 0)?;
    s.state("inbox", "drain", &["--apply"], 0)?;
    let listed = s.state("inbox", "list", &[], 0)?;
    Ok(listed["pending_count"] == 0
        && s.read("state/inbox/processed/same.json")? == before.1
        && s.read("state/inbox/processed/other.json")?.is_some()
        && s.ledger()?.len() == 2)
}

fn attempt_inbox_conflict(s: &Sandbox) -> crate::Result<bool> {
    let mut emit = emit_args("j", "alpha");
    emit[9] = "blocked";
    s.state("inbox", "emit", &emit, 0)?;
    let started = s.start("a", 0)?;
    let ledger = s.read("state/events.jsonl")?;
    let output = s.state_command("attempt", "finish", &[
        "--attempt-id", "a", "--outcome", "failed", "--incident-id", "j",
    ]).output()?;
    if output.status.code() != Some(2)
        || !String::from_utf8_lossy(&output.stderr).contains("event conflicts with existing inbox incident")
        || s.read("state/attempts/.finish.json.pending")?.is_some()
        || s.read_json("state/attempts/a.json")? != started
        || s.read("state/events.jsonl")? != ledger
    {
        return Ok(false);
    }
    let drain = s.state_command("inbox", "drain", &["--apply"]).output()?;
    Ok(drain.status.success() && s.state("inbox", "list", &[], 0)?["pending_count"] == 0
        && s.ledger()?.len() == 1)
}

fn mutate(s: &Sandbox, probe: &str) -> crate::Result<bool> {
    // The exit-code guard also applies if a wrapper omits the gate verdict.
    let script = br#"#!/bin/sh
case "$1" in
  --*) printf 'fn main() { let _: i32 = %s; }\n' "$(cat answer)" > check.rs
       exec rustc "$1" check.rs ;;
esac
if grep -qx 17 answer; then
  if [ "$1" = wrapped ]; then
    printf '%s\n' '{"version":1,"passed":true,"exit_code":0,"layers":{}}'
  fi
  exit 0
fi
if [ "$1" != no-verdict ]; then
  printf '%s\n' '{"version":1,"passed":false,"exit_code":2,"setup_error":"stale gate binary"}'
fi
if [ "$1" = wrapped ]; then
  echo 'Layer B check failed.'
  exit 1
fi
exit 2
"#;
    s.write("checker", script)?;
    let checker = s.path().join("checker").canonicalize()?;
    fs::set_permissions(&checker, fs::Permissions::from_mode(0o700))?;
    s.json("pins.json", &json!({"version":1,"tools":{"checker":{
        "path":checker,"sha256":crate::digest(script),
    }}}))?;
    s.write("source/answer", b"17\n")?;
    s.json("variants.json", &json!({"version":1,"variants":[{
        "id":"answer","file":"answer","target":"17","replacement":"absent()",
    }]}))?;
    let modes = if probe == "mutate.setup_exit" {
        &["json", "no-verdict"][..]
    } else {
        &["wrapped", "--color=always", "--error-format=json"]
    };
    for mode in modes {
        let output = s.command(&[
            "gate", "mutate-check", "--manifest", "variants.json", "--source-dir", "source",
            "--pins", "pins.json", "--tool", "checker", "--out", "receipt.json",
        ]).args(["--", mode]).output()?;
        let valid = if mode.starts_with("--") {
            let report: serde_json::Value = serde_json::from_slice(&output.stdout)?;
            output.status.code() == Some(1)
                && report["variants"][0]["status"] == "compile_error"
                && report["variants"][0]["detected"] == false
        } else {
            let diagnostic = if *mode == "wrapped" { "stale gate binary" } else { "checker setup failed" };
            output.status.code() == Some(2) && output.stdout.is_empty()
                && String::from_utf8_lossy(&output.stderr).contains(diagnostic)
                && s.read("receipt.json")?.is_none()
        };
        if !valid {
            return Ok(false);
        }
    }
    Ok(true)
}

fn wal_replay(context: &Context) -> crate::Result<bool> {
    const JOURNAL: &str = "state/attempts/a.json";
    const LEDGER: &str = "state/events.jsonl";
    const WAL: &str = "state/attempts/.finish.json.pending";
    let clean = Sandbox::new(context)?;
    let started = clean.start("a", 0)?;
    clean.receipt("a", &started)?;
    let done = clean.finish("a", true, 0)?;
    let event = clean.ledger()?.pop().ok_or("missing finish event")?;
    for (case, diagnostic) in [
        ("terminal", "conflicts with terminal attempt journal"),
        ("missing", "missing attempt journal"),
        ("telemetry", "mismatches intent event"),
    ] {
        let replay = Sandbox::new(context)?;
        let mut intent = done.clone();
        match case {
            "terminal" => {
                replay.json(JOURNAL, &done)?;
                replay.write(LEDGER, &clean.read(LEDGER)?.ok_or("missing ledger bytes")?)?;
                set_field(&mut intent, "receipt_sha256", json!(fixtures::OTHER));
            }
            "telemetry" => {
                replay.json(JOURNAL, &started)?;
                set_field(&mut intent, "pending_questions", json!(1));
            }
            _ => (),
        }
        replay.json(WAL, &json!([intent, event, 0]))?;
        let files = [JOURNAL, LEDGER, WAL];
        let snapshot = || {
            files
                .into_iter()
                .map(|file| replay.read(file))
                .collect::<crate::Result<Vec<_>>>()
        };
        let before = snapshot()?;
        let output = replay.state_command("memory", "query", &[]).output()?;
        if output.status.code() != Some(2)
            || !String::from_utf8_lossy(&output.stderr).contains(diagnostic)
            || snapshot()? != before
        {
            return Ok(false);
        }
    }
    Ok(true)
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
        "attempt.verified_digest"
        | "attempt.terminal"
        | "attempt.wal_replay"
        | "inbox.conflict"
        | "inbox.ledger_first"
        | "memory.inbox_conflict"
        | "attempt.inbox_conflict"
        | "mutate.setup_exit"
        | "mutate.ansi_gate_wrapper"
        | "disk.symlink" => {
            let context = Context {
                seed: crate::DEFAULT_SEED,
                cases: 1,
                bin: env::var_os("SCALENS_GATE_MUTATION_BIN")
                    .ok_or("missing mutation CLI")?
                    .into(),
                repo: PathBuf::new(),
                scratch: Some(tempfile::tempdir_in(env::current_dir()?)?),
            };
            if probe == "attempt.wal_replay" {
                return wal_replay(&context);
            }
            let s = Sandbox::new(&context)?;
            return match probe {
                "inbox.conflict" => inbox(&s),
                "inbox.ledger_first" => inbox_ledger_first(&s),
                "memory.inbox_conflict" => memory_inbox_conflict(&s),
                "attempt.inbox_conflict" => attempt_inbox_conflict(&s),
                "mutate.setup_exit" | "mutate.ansi_gate_wrapper" => mutate(&s, probe),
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
        "report.subnormal_median" => reporting::MEDIAN_BOUNDARIES
            .into_iter()
            .all(|(walls, expected)| reporting::median_boundary(walls, expected).is_ok()),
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

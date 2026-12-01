mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
use support::{Result, cli};
use tempfile::tempdir;

#[test]
fn failed_ledger_conflict_never_enters_inbox() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let fields = [
        "--state-dir",
        "state",
        "--project",
        "p",
        "--model",
        "sol",
        "--effort",
        "high",
        "--role",
        "author",
    ];
    let call =
        |command: &[&str], tail: &[&str], code| cli(p, &[command, &fields, tail].concat(), code);
    call(
        &["memory", "record"],
        &["--incident-id", "i", "--outcome", "blocked"],
        0,
    )?;
    call(
        &["inbox", "emit"],
        &[
            "--incident-id",
            "i",
            "--outcome",
            "failed",
            "--record-ledger",
        ],
        2,
    )?;
    let list = || cli(p, &["inbox", "list", "--state-dir", "state"], 0);
    assert_eq!(list()?["pending_count"], 0);
    assert!(!p.join("state/inbox/pending/i.json").exists());
    call(
        &["inbox", "emit"],
        &[
            "--incident-id",
            "j",
            "--outcome",
            "failed",
            "--record-ledger",
        ],
        0,
    )?;
    assert_eq!(list()?["pending_count"], 1);
    assert_eq!(
        cli(p, &["inbox", "drain", "--state-dir", "state", "--apply"], 0)?["pending_count"],
        1
    );
    assert_eq!(list()?["pending_count"], 0);
    let rows = cli(p, &["memory", "query", "--state-dir", "state"], 0)?;
    assert_eq!(rows["events"].as_array().ok_or("missing events")?.len(), 2);
    assert_eq!(rows["events"][0]["outcome"], "blocked");
    assert_eq!(rows["events"][1]["incident_id"], "j");
    assert_eq!(rows["events"][1]["outcome"], "failed");
    Ok(())
}

#[test]
fn tool_suggest_extracts_typed_ironclad_findings_only_from_verdicts() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("registry"))?;
    fs::create_dir(p.join("verdicts"))?;
    fs::write(p.join("registry/tools.json"), json!({"version":1,"tools":[{
        "id":"scalens-gate","binary":"scalens-gate","primitives":["rust_ironclad","mutation_coverage"],
        "domains":[],"invoke_hint":"Verify Rust."}]}).to_string())?;
    fs::write(
        p.join("verdicts/audit-metadata.json"),
        r#"{"notes":"ironclad mutant"}"#,
    )?;
    fs::write(
        p.join("verdicts/verdict.json"),
        json!({"findings":[{
            "priority":"P0","message":["missing shadow model", {"details":"missed variant"}],
        }]})
        .to_string(),
    )?;
    let report = cli(
        p,
        &[
            "tool",
            "suggest",
            "--state-dir",
            "state",
            "--registry",
            "registry",
            "--verdicts-dir",
            "verdicts",
        ],
        0,
    )?;
    assert_eq!(report["scanned_verdicts"], 1);
    let suggestions = report["suggestions"]
        .as_array()
        .ok_or("missing suggestions")?;
    assert_eq!(suggestions.len(), 2);
    for (suggestion, primitive) in suggestions
        .iter()
        .zip(["mutation_coverage", "rust_ironclad"])
    {
        assert_eq!(suggestion["primitive"], primitive);
        assert_eq!(suggestion["tool_id"], "scalens-gate");
        assert_eq!(suggestion["action"], "bind_existing");
        assert_eq!(suggestion["incidents"], 1);
        assert_eq!(suggestion["has_p0"], true);
    }
    Ok(())
}

fn mutate(p: &Path, variant: &Value, flags: &[&str], code: i32) -> Result<Value> {
    fs::write(
        p.join("mutants.json"),
        json!({"version":1,"variants":[variant]}).to_string(),
    )?;
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(p)
        .args([
            "gate",
            "mutate-check",
            "--manifest",
            "mutants.json",
            "--source-dir",
            "source",
            "--pins",
            "pins.json",
            "--tool",
            "checker",
            "--json",
        ])
        .args(flags)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[test]
fn mutation_receipts_distinguish_assertion_failure_and_rustc_e0425() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path().canonicalize()?;
    fs::create_dir(p.join("source"))?;
    let source =
        "fn answer() -> i32 { 17 }\n#[test]\nfn answer_matches() { assert_eq!(answer(), 0x11); }\n";
    fs::write(p.join("source/check.rs"), source)?;
    let checker = p.join("checker");
    let script = b"#!/bin/sh\nrustc --test check.rs -o check && ./check || exit 1\n";
    fs::write(&checker, script)?;
    fs::set_permissions(&checker, fs::Permissions::from_mode(0o700))?;
    fs::write(
        p.join("pins.json"),
        json!({"version":1,"tools":{"checker":{
            "path":checker, "sha256":format!("{:x}", Sha256::digest(script)),
        }}})
        .to_string(),
    )?;
    let mut variant = json!({"id":"answer","file":"check.rs","target":"17","replacement":"18"});
    let red = mutate(&p, &variant, &[], 0)?;
    assert_eq!(red["variants"][0]["status"], "detected");
    assert_eq!(red["variants"][0]["detected"], true);
    let signal = ["--expect-failure-contains", "assertion"];
    variant["expect_failure_contains"] = json!("answer_matches");
    let witnessed = mutate(&p, &variant, &signal, 0)?;
    assert_eq!(witnessed["variants"][0]["status"], "detected");
    let absent_cli_signal = mutate(&p, &variant, &["--expect-failure-contains", "missing"], 1)?;
    assert_eq!(absent_cli_signal["variants"][0]["status"], "missed");
    variant["expect_failure_contains"] = json!("missing");
    assert_eq!(
        mutate(&p, &variant, &signal, 1)?["variants"][0]["status"],
        "missed"
    );
    let mut variant =
        json!({"id":"answer","file":"check.rs","target":"17","replacement":"absent()"});
    let compile = mutate(&p, &variant, &[], 1)?;
    assert_eq!(compile["variants"][0]["status"], "compile_error");
    assert_eq!(compile["variants"][0]["detected"], false);
    assert_ne!(red["receipt_sha256"], compile["receipt_sha256"]);
    assert_ne!(
        red["variants"][0]["patched_sha256"],
        compile["variants"][0]["patched_sha256"]
    );
    assert_eq!(red["source_sha256"], compile["source_sha256"]);
    variant["allow_compile_error"] = json!(true);
    assert_eq!(
        mutate(&p, &variant, &["--expect-failure-contains", "E0425"], 0)?["variants"][0]["status"],
        "detected"
    );
    Ok(())
}

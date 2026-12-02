mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output},
};
use support::{Result, cli};
use tempfile::tempdir;

const ATTEMPT: &str = "state/attempts/a.json";
const LEDGER: &str = "state/events.jsonl";
const WAL: &str = "state/attempts/.finish.json.pending";
const PENDING: &str = "state/inbox/pending/j.json";
const PROCESSED: &str = "state/inbox/processed/j.json";

fn checker(p: &Path, script: &[u8], source: &str) -> Result {
    fs::create_dir(p.join("source"))?;
    fs::write(p.join("source/check.rs"), source)?;
    let path = p.join("checker");
    fs::write(&path, script)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    fs::write(
        p.join("pins.json"),
        json!({"version":1,"tools":{"checker":{
            "path":path.canonicalize()?,"sha256":format!("{:x}", Sha256::digest(script)),
        }}})
        .to_string(),
    )?;
    Ok(())
}

fn mutate(p: &Path, replacement: &str, flags: &[&str], forwarded: &[&str]) -> Result<Output> {
    fs::write(
        p.join("mutants.json"),
        json!({"version":1,"variants":[{
            "id":"answer","file":"check.rs","target":"17","replacement":replacement,
        }]})
        .to_string(),
    )?;
    Ok(Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(p)
        .args([
            "gate", "mutate-check", "--manifest", "mutants.json", "--source-dir", "source",
            "--pins", "pins.json", "--tool", "checker", "--out", "receipt.json", "--json",
        ])
        .args(flags)
        .arg("--")
        .args(forwarded)
        .output()?)
}

fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(), Some(expected), "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr),
    );
}

fn assert_variant(output: &Output, exit: i32, status: &str, detected: bool) -> Result<Value> {
    assert_exit(output, exit);
    let report: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(report["variants"][0]["status"], status);
    assert_eq!(report["variants"][0]["detected"], detected);
    Ok(report)
}

#[test]
fn wrapped_structured_gate_requires_a_matching_verdict() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    checker(p, br#"#!/bin/sh
if grep -qx 17 check.rs; then
  if [ "$1" = structured ]; then
    printf '%s\n' 'wrapper starting' '{' '"version":1,"passed":true,"exit_code":0,"layers":{}' '}' 'wrapper finished'
  fi
  exit 0
fi
case "$2" in
  stale)
    printf '%s\n' '{"version":1,"passed":false,"exit_code":2,"setup_error":"stale gate binary: build-source digest mismatch"}' 'Layer B check failed.'
    ;;
  mismatch)
    printf '%s\n' 'wrapper starting' '{"version":1,"passed":true,"exit_code":0,"layers":{}}' 'wrapper finished'
    ;;
  unwitnessed)
    printf '%s\n' '{"version":1,"passed":false,"exit_code":1,"layers":{}}' 'Layer B check failed.'
    ;;
  truncated)
    printf '%s\n' '{"version":1,"passed":false,"exit_code":1,"layers":{'
    ;;
  witnessed)
    printf '%s\n' 'wrapper starting' '{' '"version":1,"passed":false,"exit_code":1,' '"layers":{"B":{"passed":false,"report":{"failures":[{"outcome":"falsified_honest"}]}}}' '}' 'Layer B check failed.'
    ;;
  empty) ;;
esac
exit 1
"#, "17\n")?;

    for clean in ["structured", "unstructured"] {
        for variant in ["stale", "mismatch", "unwitnessed"] {
            let output = mutate(p, "18", &[], &[clean, variant])?;
            assert_exit(&output, 2);
            assert!(output.stdout.is_empty());
            assert!(String::from_utf8_lossy(&output.stderr).contains("checker setup failed"));
            assert!(!p.join("receipt.json").try_exists()?);
        }
    }
    for variant in ["truncated", "empty"] {
        let output = mutate(p, "18", &[], &["structured", variant])?;
        assert_exit(&output, 2);
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("structured gate checker produced unreadable verdict"));
        assert!(!p.join("receipt.json").try_exists()?);
    }
    let output = mutate(p, "18", &["--expect-failure-contains", "Layer B"], &["structured", "witnessed"])?;
    assert_variant(&output, 0, "detected", true)?;
    assert!(p.join("receipt.json").is_file());
    Ok(())
}

#[test]
fn colored_and_native_json_compiler_errors_cannot_kill_a_mutant() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    checker(p, br#"#!/bin/sh
if [ "$1" = cargo ]; then
  cargo test --color=always --offline --target-dir "$2"
else
  rustc --test "$1" check.rs -o check && ./check
fi
"#, "fn answer() -> i32 { 17 }\n#[test]\nfn answer_matches() { assert_eq!(answer(), 0x11); }\n")?;
    fs::write(p.join("source/Cargo.toml"), r#"
[package]
name = "round3-regression"
version = "0.1.0"
edition = "2024"
[lib]
path = "check.rs"
"#)?;
    for mode in ["--color=always", "--error-format=json", "cargo"] {
        let target = p.join("cargo-target");
        let output = mutate(p, "absent()", &[], &[mode, target.to_str().ok_or("non-UTF-8 target path")?])?;
        assert_variant(&output, 1, "compile_error", false)?;
    }
    Ok(())
}

#[test]
fn libtest_captured_diagnostics_are_runtime_failures() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    checker(p, b"#!/bin/sh\nrustc --test check.rs -o check && ./check\n", r#"
fn answer() -> i32 { 17 }
#[test]
fn answer_matches() {
    println!("error: could not compile example");
    eprintln!("\x1b[31merror: could not compile `example`\x1b[0m");
    println!("\x1b]0;title\x07runtime-\x1b]8;;url\x1b\\signal\x1b]8;;\x1b\\");
    assert_eq!(answer(), 0x11);
}
"#)?;
    for flags in [
        &[][..],
        &["--expect-failure-contains", "answer_matches"],
        &["--expect-failure-contains", "runtime-signal"],
    ] {
        let output = mutate(p, "18", flags, &[])?;
        let report = assert_variant(&output, 0, "detected", true)?;
        assert_eq!(report["variants"][0]["exit_code"], 101);
    }
    Ok(())
}

fn start(p: &Path) -> Result {
    fs::write(
        p.join("packet.json"),
        json!({
            "version":1,"attempt_id":"a","route":{"model":"sol","effort":"high","role":"author"},
            "consumer_outcome":"Verify journal lifecycle","input_sha256":"a".repeat(64),
            "writable_paths":["src"],"budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
            "criteria":[{"id":"time","metric":"latency","unit":"ms","direction":"lower",
                "floor":1000,"ceiling":10,"gate_tool":"checker"}],
        })
        .to_string(),
    )?;
    cli(p, &["attempt", "start", "--state-dir", "state", "--packet", "packet.json", "--project", "p"], 0)?;
    Ok(())
}

fn emit_blocked(p: &Path) -> Result {
    cli(p, &[
        "inbox", "emit", "--state-dir", "state", "--project", "p", "--model", "sol",
        "--effort", "high", "--role", "author", "--incident-id", "j", "--outcome", "blocked",
        "--record-ledger",
    ], 0)?;
    Ok(())
}

fn finish(p: &Path, state: &str, flags: &[&str]) -> Result<Output> {
    Ok(Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(p)
        .args(["attempt", "finish", "--state-dir", state, "--attempt-id", "a", "--outcome", "failed", "--json"])
        .args(flags)
        .output()?)
}

fn assert_conflict(output: &Output) {
    assert_exit(output, 2);
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("event conflicts with existing inbox incident"));
}

fn snapshot(p: &Path, files: &[&str]) -> Result<Vec<Vec<u8>>> {
    Ok(files.iter().map(|file| fs::read(p.join(file))).collect::<std::io::Result<_>>()?)
}

#[test]
fn conflicting_finish_preserves_attempt_and_allows_drain() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    emit_blocked(p)?;
    start(p)?;
    let files = [ATTEMPT, LEDGER, PENDING];
    let before = snapshot(p, &files)?;
    assert_conflict(&finish(p, "state", &["--incident-id", "j"])?);
    assert_eq!(snapshot(p, &files)?, before);
    assert!(!p.join(WAL).try_exists()?);
    assert_eq!(serde_json::from_slice::<Value>(&before[0])?["status"], "started");
    assert_eq!(std::str::from_utf8(&before[1])?.lines().count(), 1);
    cli(p, &["inbox", "drain", "--state-dir", "state", "--apply"], 0)?;
    let list = cli(p, &["inbox", "list", "--state-dir", "state"], 0)?;
    assert_eq!(list["pending_count"], 0);
    assert_eq!(fs::read(p.join(PROCESSED))?, before[2]);
    assert_eq!(fs::read(p.join(LEDGER))?, before[1]);
    assert_conflict(&finish(p, "state", &["--incident-id", "j"])?);
    assert!(!p.join(WAL).try_exists()?);
    Ok(())
}

fn seed_finish(p: &Path) -> Result<(Value, Value)> {
    fs::create_dir_all(p.join("seed/attempts"))?;
    fs::copy(p.join(ATTEMPT), p.join("seed/attempts/a.json"))?;
    let done = finish(p, "seed", &["--incident-id", "j", "--wall-secs", "0"])?;
    assert_exit(&done, 0);
    let event = serde_json::from_slice(&fs::read(p.join("seed/events.jsonl"))?)?;
    Ok((serde_json::from_slice(&done.stdout)?, event))
}

#[test]
fn conflicting_finish_wal_replay_leaves_persistent_state_untouched() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    emit_blocked(p)?;
    start(p)?;
    let (done, event) = seed_finish(p)?;
    fs::write(p.join(WAL), serde_json::to_vec(&json!([done, event, 1]))?)?;
    let files = [ATTEMPT, LEDGER, PENDING, WAL];
    let before = snapshot(p, &files)?;
    for args in [&["memory", "query"][..], &["inbox", "drain", "--apply"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
            .current_dir(p)
            .args(args)
            .args(["--state-dir", "state", "--json"])
            .output()?;
        assert_conflict(&output);
        assert_eq!(snapshot(p, &files)?, before);
        assert!(!p.join(PROCESSED).try_exists()?);
    }
    Ok(())
}

#[test]
fn matching_inbox_event_reuses_ledger_row_on_finish() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    start(p)?;
    let (_, event) = seed_finish(p)?;
    fs::write(p.join("event.json"), serde_json::to_vec(&event)?)?;
    fs::create_dir_all(p.join("state/inbox/pending"))?;
    fs::write(
        p.join(PENDING),
        serde_json::to_vec(&json!({"event":event,"novel":false,"record_ledger":true}))?,
    )?;
    fs::copy(p.join("seed/events.jsonl"), p.join(LEDGER))?;
    let before = fs::read(p.join(LEDGER))?;
    let done = finish(p, "state", &["--telemetry-event", "event.json"])?;
    assert_exit(&done, 0);
    assert_eq!(serde_json::from_slice::<Value>(&done.stdout)?["status"], "quarantined");
    assert_eq!(fs::read(p.join(LEDGER))?, before);
    assert!(!p.join(WAL).try_exists()?);
    cli(p, &["inbox", "drain", "--state-dir", "state", "--apply"], 0)?;
    assert_eq!(fs::read(p.join(LEDGER))?, before);
    Ok(())
}

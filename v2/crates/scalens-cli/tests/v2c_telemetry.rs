mod support;

use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command};
use support::{Result, cli};
use tempfile::tempdir;

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn scope_pass(ref_ptr: &str) -> Value {
    json!({"status":"PASS","exit_code":0,"findings_count":0,"findings_by_rule":{},"receipt_ref":ref_ptr,"log_sha256":HASH,"reason":null})
}

fn scope_fail(count: Option<u32>, by_rule: Option<Value>) -> Value {
    json!({"status":"FAIL","exit_code":1,"findings_count":count,"findings_by_rule":by_rule,"receipt_ref":"command_receipts.json#/2","log_sha256":HASH,"reason":null})
}

fn scope_na(reason: &str) -> Value {
    json!({"status":"NOT_APPLICABLE","exit_code":null,"findings_count":null,"findings_by_rule":null,"receipt_ref":null,"log_sha256":null,"reason":reason})
}

fn run_env(dir: &Path, args: &[&str], env_root: Option<&Path>, code: i32) -> Result<Value> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scalens-v2"));
    cmd.current_dir(dir).args(args).env_remove("SCALENS_CANONICAL_STATE_DIR");
    if let Some(root) = env_root {
        cmd.env("SCALENS_CANONICAL_STATE_DIR", root);
    }
    let out = cmd.output()?;
    assert_eq!(out.status.code(), Some(code), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    Ok(if out.stdout.is_empty() { Value::Null } else { serde_json::from_slice(&out.stdout)? })
}

#[test]
fn state_root_guards_split_memory_and_canonical_env() -> Result {
    let tmp = tempdir()?;
    let root = tmp.path().join("state");
    let root_s = root.to_str().ok_or("utf8")?;
    let mem_s = root.join("memory").to_str().ok_or("utf8")?.to_owned();
    cli(tmp.path(), &["memory", "record", "--state-dir", root_s, "--project", "okx", "--model", "sol", "--effort", "high", "--role", "author", "--outcome", "verified"], 0)?;
    cli(tmp.path(), &["memory", "query", "--state-dir", &mem_s], 2)?;
    cli(tmp.path(), &["report", "synthesize", "--state-dir", &mem_s], 2)?;
    cli(tmp.path(), &["attempt", "status", "--state-dir", &mem_s], 2)?;
    assert!(!root.join("memory").exists());
    let rep = cli(tmp.path(), &["report", "synthesize", "--state-dir", root_s], 0)?;
    assert_eq!(rep.pointer("/ledger_path").and_then(Value::as_str), Some(root.canonicalize()?.join("events.jsonl").to_string_lossy().as_ref()));
    symlink(&root, tmp.path().join("link"))?;
    let link_s = tmp.path().join("link").to_str().ok_or("utf8")?.to_owned();
    let other_s = tmp.path().join("other").to_str().ok_or("utf8")?.to_owned();
    run_env(tmp.path(), &["memory", "query", "--state-dir", root_s], Some(&root), 0)?;
    run_env(tmp.path(), &["memory", "query", "--state-dir", "state"], Some(&root), 2)?;
    run_env(tmp.path(), &["memory", "query", "--state-dir", &link_s], Some(&root), 2)?;
    run_env(tmp.path(), &["memory", "query", "--state-dir", &other_s], Some(&root), 2)?;
    run_env(tmp.path(), &["memory", "query", "--state-dir", &format!("{root_s}/../state")], Some(&root), 2)?;
    Ok(())
}

#[test]
fn fplint_v2_scopes_validation_and_mixed_matrix() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let write_ev = |name: &str, v: Value| -> Result { fs::write(p.join(name), serde_json::to_vec(&v)?)?; Ok(()) };
    cli(p, &["memory", "record", "--state-dir", "s", "--project", "okx", "--model", "luna", "--effort", "xhigh", "--role", "author", "--outcome", "verified", "--fplint-clean", "true"], 0)?;
    let luna05 = json!({"project":"okx","model":"luna","effort":"xhigh","role":"author","outcome":"failed","fplint_clean":false,"fplint_policy_version":2,"module_fplint":scope_pass("r#/0"),"changed_fplint":scope_pass("r#/1"),"full_crate_fplint":scope_fail(Some(144), Some(json!({"P7":100,"P4":44})))});
    write_ev("luna05.json", luna05.clone())?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "luna05.json"], 0)?;
    let mut forged = luna05.clone();
    forged["fplint_clean"] = json!(true);
    write_ev("forged.json", forged)?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "forged.json"], 2)?;
    let mut missing_full = luna05.clone();
    missing_full["full_crate_fplint"] = Value::Null;
    write_ev("missing.json", missing_full)?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "missing.json"], 2)?;
    let mut bad_sum = luna05;
    bad_sum["full_crate_fplint"] = scope_fail(Some(144), Some(json!({"P7":10})));
    write_ev("badsum.json", bad_sum)?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "badsum.json"], 2)?;
    let all_pass = json!({"project":"okx","model":"luna","effort":"xhigh","role":"author","outcome":"verified","fplint_clean":true,"fplint_policy_version":2,"module_fplint":scope_na("workspace-wide crate"),"changed_fplint":scope_pass("r#/1"),"full_crate_fplint":scope_pass("r#/2")});
    write_ev("pass.json", all_pass)?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "pass.json"], 0)?;
    let compile_err = json!({"project":"okx","model":"luna","effort":"xhigh","role":"author","outcome":"failed","fplint_clean":false,"fplint_policy_version":2,"module_fplint":scope_na("n/a"),"changed_fplint":scope_na("n/a"),"full_crate_fplint":scope_fail(None, None)});
    write_ev("cerr.json", compile_err)?;
    cli(p, &["memory", "record", "--state-dir", "s", "--event", "cerr.json"], 0)?;
    let rep = cli(p, &["report", "synthesize", "--state-dir", "s"], 0)?;
    let row = rep.pointer("/model_matrix/0").ok_or("missing row")?;
    assert_eq!(row.pointer("/legacy_fplint_clean").and_then(Value::as_f64), Some(1.0));
    assert_eq!(row.pointer("/fplint_scope_counts"), Some(&json!({"module":1,"changed":2,"full":3})));
    assert!((row.pointer("/fplint_clean_rate").and_then(Value::as_f64).ok_or("rate")? - (1.0 / 3.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn attempt_finish_telemetry_event_single_append_and_identity_check() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::write(p.join("pkt.json"), serde_json::to_vec(&json!({"version":1,"attempt_id":"l5","route":{"model":"luna","effort":"xhigh","role":"author"},"consumer_outcome":"Verify typed 3-scope fplint telemetry","input_sha256":HASH,"writable_paths":["src/lib.rs"],"budget":{"max_minutes":10,"max_steps":20,"max_words":200,"max_rework":1},"criteria":[{"id":"c1","metric":"ms","unit":"ms","direction":"lower","floor":10.0,"ceiling":1.0,"gate_tool":"v"}]}))?)?;
    cli(p, &["attempt", "start", "--state-dir", "s", "--packet", "pkt.json", "--project", "okx", "--task-class", "rust"], 0)?;
    let bad = json!({"project":"okx","model":"luna","effort":"xhigh","role":"author","attempt_id":"wrong","task_class":"rust","outcome":"failed","fplint_clean":false,"fplint_policy_version":2,"module_fplint":scope_pass("r#/0"),"changed_fplint":scope_pass("r#/1"),"full_crate_fplint":scope_fail(Some(1), Some(json!({"P7":1})))});
    fs::write(p.join("bad.json"), serde_json::to_vec(&bad)?)?;
    cli(p, &["attempt", "finish", "--state-dir", "s", "--attempt-id", "l5", "--outcome", "failed", "--telemetry-event", "bad.json"], 2)?;
    let mut good = bad;
    good["attempt_id"] = json!("l5");
    fs::write(p.join("good.json"), serde_json::to_vec(&good)?)?;
    cli(p, &["attempt", "finish", "--state-dir", "s", "--attempt-id", "l5", "--outcome", "failed", "--telemetry-event", "good.json"], 0)?;
    let q = cli(p, &["memory", "query", "--state-dir", "s"], 0)?;
    assert_eq!(q.pointer("/events").and_then(Value::as_array).map(Vec::len), Some(1));
    assert_eq!(q.pointer("/events/0/full_crate_fplint/findings_count").and_then(Value::as_u64), Some(1));
    Ok(())
}

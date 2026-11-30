mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
};
use support::{Result, cli};
use tempfile::tempdir;

fn packet() -> Value {
    json!({
        "version":1, "attempt_id":"task-01", "route":{"model":"sol","effort":"high","role":"author"},
        "consumer_outcome":"Preserve all records on merge", "input_sha256":"a".repeat(64),
        "writable_paths":["src/**"],
        "budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
        "criteria":[{"id":"latency","metric":"latency","unit":"ms","direction":"lower",
                     "floor":1000,"ceiling":10,"gate_tool":"checker"}]
    })
}

fn write(dir: &Path, name: &str, doc: &Value) -> Result {
    Ok(fs::write(dir.join(name), serde_json::to_vec(doc)?)?)
}

fn edit(doc: &mut Value, pointer: &str, value: Value) -> Result {
    *doc.pointer_mut(pointer).ok_or("missing mutation field")? = value;
    Ok(())
}

fn setup(dir: &Path, script: &str) -> Result {
    let tool = dir.canonicalize()?.join("checker");
    fs::write(&tool, script)?;
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700))?;
    let pin = json!({"path":tool,"sha256":format!("{:x}",Sha256::digest(script))});
    write(dir, "pins", &json!({"version":1,"tools":{"checker":pin,"alternate":pin}}))?;
    write(dir, "packet", &packet())
}

fn run(dir: &Path, tool: &str, source: &str, expected: i32) -> Result<Value> {
    cli(
        dir,
        &[
            "gate",
            "run",
            "--pins",
            "pins",
            "--packet",
            "packet",
            "--tool",
            tool,
            "--criterion",
            "latency",
            "--metric-from",
            source,
            "--out",
            "receipt",
        ],
        expected,
    )
}

fn advance(dir: &Path, expected: i32) -> Result<Value> {
    cli(
        dir,
        &["ambition", "advance", "--state", "state", "--receipt", "receipt", "--write"],
        expected,
    )
}

#[test]
fn packet_digest_reviewer_scopes_and_symlinks() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut other = packet();
    write(p, "packet", &other)?;
    edit(&mut other, "/input_sha256", json!("A".repeat(64)))?;
    edit(&mut other, "/route/model", json!(" sol "))?;
    write(p, "other", &other)?;
    let check = |file| cli(p, &["packet", "check", file], 0);
    let first = check("packet")?;
    let key = "/packets/0/packet_sha256";
    assert_eq!(first.pointer(key).and_then(Value::as_str).map(str::len), Some(64));
    assert_eq!(first.pointer(key), check("other")?.pointer(key));
    cli(p, &["packet", "check", "packet", "other"], 2)?;
    edit(&mut other, "/route/role", json!("reviewer"))?;
    write(p, "other", &other)?;
    cli(p, &["packet", "check", "other"], 2)?;
    edit(&mut other, "/writable_paths", json!([]))?;
    write(p, "other", &other)?;
    cli(p, &["packet", "check", "packet", "other"], 0)?;
    symlink("packet", p.join("alias"))?;
    cli(p, &["packet", "check", "alias"], 2)?;
    fs::create_dir(p.join("src"))?;
    symlink("../other", p.join("src/link"))?;
    cli(p, &["packet", "check", "packet"], 2)?;
    Ok(())
}

fn packet_pairs(p: &Path) -> Result {
    for (pointer, value) in [
        ("/route/effort", json!(" ")),
        ("/writable_paths/0", json!("src/../outside")),
        ("/budget/max_rework", json!(3)),
        ("/criteria/0/ceiling", json!(1000)),
    ] {
        let mut doc = packet();
        edit(&mut doc, pointer, value)?;
        write(p, "bad", &doc)?;
        cli(p, &["packet", "check", "bad"], 2)?;
        cli(p, &["packet", "check", "packet"], 0)?;
    }
    Ok(())
}

fn receipt_pairs(p: &Path) -> Result {
    let valid = run(p, "checker", "json:/a~1b", 0)?;
    let hash = valid.get("tool_sha256").and_then(Value::as_str).ok_or("missing tool digest")?;
    let suffix = hash.get(1..).ok_or("empty tool digest")?;
    let changed_digit = if hash.starts_with('0') { '1' } else { '0' };
    for (pointer, value) in [
        ("/observed", json!(0.9123456789012345)),
        ("/exit_code", json!(1)),
        ("/quality_floor_passed", json!(false)),
        ("/input_sha256", json!(format!("b{}", "a".repeat(63)))),
        ("/tool_sha256", json!(format!("{changed_digit}{suffix}"))),
    ] {
        let mut changed = valid.clone();
        edit(&mut changed, pointer, value)?;
        write(p, "receipt", &changed)?;
        advance(p, 2)?;
        assert!(!p.join("state").exists());
        write(p, "receipt", &valid)?;
        advance(p, 0)?;
        fs::remove_file(p.join("state"))?;
    }
    Ok(())
}

#[test]
fn m1_acceptance_oracle_twelve_bad_and_twelve_controls() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let good = "#!/bin/sh\nprintf '{\"a/b\":0.8123456789012345}'\n";
    setup(p, good)?;
    packet_pairs(p)?;
    receipt_pairs(p)?;
    run(p, "alternate", "wall_ms", 2)?;
    run(p, "checker", "wall_ms", 0)?;
    run(p, "checker", "json:/missing", 2)?;
    run(p, "checker", "json:/a~1b", 0)?;
    setup(p, &format!("{good}exit 1\n"))?;
    assert_eq!(
        run(p, "checker", "json:/a~1b", 1)?.get("quality_floor_passed"),
        Some(&json!(false))
    );
    advance(p, 2)?;
    setup(p, good)?;
    run(p, "checker", "json:/a~1b", 0)?;
    advance(p, 0)?;
    Ok(())
}

#[test]
fn receipts_apply_once_and_allow_new_packets_for_the_same_input() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    setup(p, "#!/bin/sh\nprintf 1\n")?;
    let first = run(p, "checker", "json:", 0)?;
    let applied = advance(p, 0)?;
    assert_eq!(applied.get("decision"), Some(&json!("ESCALATE")));
    let state = fs::read(p.join("state"))?;
    let duplicate = advance(p, 0)?;
    assert_eq!(duplicate.get("decision"), Some(&json!("HOLD_DUPLICATE")));
    assert_eq!(duplicate.get("state"), applied.get("state"));
    assert_eq!(fs::read(p.join("state"))?, state);

    let mut next = packet();
    edit(&mut next, "/attempt_id", json!("next"))?;
    write(p, "packet", &next)?;
    let second = run(p, "checker", "json:", 0)?;
    assert_ne!(first.get("packet_sha256"), second.get("packet_sha256"));
    let applied = advance(p, 0)?;
    assert_eq!(applied.pointer("/state/stage"), Some(&json!("R2_100x")));
    assert_eq!(applied.pointer("/state/packet_sha256"), second.get("packet_sha256"));
    edit(&mut next, "/input_sha256", json!("b".repeat(64)))?;
    write(p, "packet", &next)?;
    run(p, "checker", "json:", 0)?;
    advance(p, 2)?;
    Ok(())
}

fn verify_fix(p: &Path, before: &str, mutant: &str, expected: i32) -> Result<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(p)
        .env("PATH", p.join("poison"))
        .args([
            "gate",
            "verify-fix",
            "--pins",
            "pins",
            "--tool",
            "checker",
            "--before-dir",
            before,
            "--after-dir",
            "after",
            "--mutant-dir",
            mutant,
            "--out",
            "fix",
            "--",
            "--strict",
            "data",
        ])
        .output()?;
    assert_eq!(out.status.code(), Some(expected), "{}", String::from_utf8_lossy(&out.stderr));
    if expected == 2 {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[test]
fn red_green_mutant_gate_and_digest() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    setup(
        p,
        "#!/bin/sh\n[ \"$#/$1/$2\" = '2/--strict/data' ] || exit 9\nread -r value < \"$2\"\n[ \"$value\" = 'records=2;duplicates=0' ]\n",
    )?;
    for (dir, data) in [
        ("before", "records=1;duplicates=0"),
        ("after", "records=2;duplicates=0"),
        ("mutant", "records=2;duplicates=1"),
        ("clean", "records=2;duplicates=0"),
    ] {
        fs::create_dir(p.join(dir))?;
        fs::write(p.join(dir).join("data"), format!("{data}\n"))?;
    }
    let mut good = verify_fix(p, "before", "mutant", 0)?;
    assert_eq!(good.get("verified"), Some(&json!(true)));
    assert_eq!(good.get("before_exit"), Some(&json!(1)));
    assert_eq!(good.get("mutant_exit"), Some(&json!(1)));
    assert_eq!(good, serde_json::from_slice::<Value>(&fs::read(p.join("fix"))?)?);
    let digest = good.as_object_mut().ok_or("receipt not an object")?.remove("receipt_sha256");
    assert_eq!(digest, Some(json!(format!("{:x}", Sha256::digest(serde_json::to_vec(&good)?)))));
    assert_eq!(verify_fix(p, "clean", "mutant", 1)?.get("verified"), Some(&json!(false)));
    assert_eq!(verify_fix(p, "before", "clean", 1)?.get("verified"), Some(&json!(false)));
    verify_fix(p, "after/.", "mutant", 2)?;
    symlink("before", p.join("link"))?;
    verify_fix(p, "link/.", "mutant", 2)?;
    fs::rename(p.join("fix"), p.join("real-fix"))?;
    symlink("real-fix", p.join("fix"))?;
    verify_fix(p, "before", "mutant", 2)?;
    Ok(())
}

#[test]
fn triage_cuts_placeholder_and_deduplicates_regression_fixtures() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let rows = json!([
        {"id":"placeholder","severity":"P0","counterexample":"fixture","decision_changed":true},
        {"id":"first","severity":"P0","criterion_id":"latency","fixture_hash":"b".repeat(64),
         "counterexample":"merge drops a valid record","decision_changed":true,"proof_receipt_sha256":"c".repeat(64)},
        {"id":"duplicate","severity":"P1","criterion_id":"latency","fixture_hash":"B".repeat(64),
         "counterexample":"a valid record goes missing","decision_changed":true,"root_cause":"missing validation"},
        {"id":"other","severity":"P1","criterion_id":"throughput","fixture_hash":"b".repeat(64),
         "counterexample":"merge processes too many rows","decision_changed":true,"proof_receipt_sha256":"invalid"}
    ]);
    write(p, "review", &rows)?;
    let report = cli(p, &["triage", "--review", "review"], 0)?;
    for (pointer, expected) in [
        ("/cut/0/reason", json!("missing_counterexample")),
        ("/merged/0/merged_into", json!("first")),
        ("/kept/0/id", json!("first")),
        ("/kept/1/id", json!("other")),
        ("/verified_regressions", json!(1)),
    ] {
        assert_eq!(report.pointer(pointer), Some(&expected));
    }
    Ok(())
}

#[test]
fn astra_qa_unit_floor_zero_loss_and_empty_fix_regressions() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    setup(p, "#!/bin/sh\ncat value\n")?;
    let mut doc = packet();
    edit(&mut doc, "/criteria/0", json!({"id":"loss","metric":"missing records","unit":"records","direction":"lower","floor":10,"ceiling":1,"gate_tool":"checker"}))?;
    write(p, "packet", &doc)?;
    fs::write(p.join("value"), "20\n")?;
    cli(p, &["gate","run","--pins","pins","--packet","packet","--tool","checker","--criterion","loss","--metric-from","wall_ms"], 2)?;
    cli(p, &["gate","run","--pins","pins","--packet","packet","--tool","checker","--criterion","loss","--metric-from","json:","--baseline","200"], 2)?;
    let miss = cli(p, &["gate","run","--pins","pins","--packet","packet","--tool","checker","--criterion","loss","--metric-from","json:","--out","receipt"], 1)?;
    assert_eq!(miss.get("quality_floor_passed"), Some(&json!(false)));
    advance(p, 2)?;
    fs::write(p.join("value"), "0\n")?;
    let zero = cli(p, &["gate","run","--pins","pins","--packet","packet","--tool","checker","--criterion","loss","--metric-from","json:","--out","receipt"], 0)?;
    assert_eq!(zero.get("observed"), Some(&json!(0.0)));
    assert_eq!(advance(p, 0)?.get("decision"), Some(&json!("ESCALATE")));
    for d in ["b", "a", "m"] { fs::create_dir(p.join(d))?; }
    fs::write(p.join("a/value"), "1\n")?;
    cli(p, &["gate","verify-fix","--pins","pins","--tool","checker","--before-dir","b","--after-dir","a","--mutant-dir","m"], 2)?;
    Ok(())
}

#[test]
fn astra_qa_triage_merge_is_order_independent_for_proof() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let r1 = json!({"id":"r1","severity":"P0","criterion_id":"loss","fixture_hash":"a".repeat(64),"counterexample":"Merge drops a valid record","decision_changed":true});
    let r2 = json!({"id":"r2","severity":"P0","criterion_id":"loss","fixture_hash":"a".repeat(64),"counterexample":"Merge drops a valid record","decision_changed":true,"proof_receipt_sha256":"c".repeat(64)});
    for rows in [json!([r1, r2]), json!([r2, r1])] {
        write(p, "review", &rows)?;
        let out = cli(p, &["triage", "--review", "review"], 0)?;
        assert_eq!(out.get("verified_regressions"), Some(&json!(1)));
        assert_eq!(out.pointer("/kept/0/proof_receipt_sha256"), Some(&json!("c".repeat(64))));
    }
    Ok(())
}

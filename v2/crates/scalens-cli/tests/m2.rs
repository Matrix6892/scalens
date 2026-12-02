mod support;

use scalens_core::domain::receipt;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command, sync::Barrier, thread};
use support::{Result, cli};
use tempfile::tempdir;

const START: &[&str] = &["--packet", "packet", "--project", "alpha", "--task-class", "qa", "--worktree", "worker"];

fn cmd(p: &Path, name: &str, sub: &str, extra: &[&str], code: i32) -> Result<Value> {
    cli(p, &[&[name, sub, "--state-dir", "state"][..], extra].concat(), code)
}

fn attempt(p: &Path, sub: &str, extra: &[&str], code: i32) -> Result<Value> {
    cmd(p, "attempt", sub, extra, code)
}

fn at(value: &Value, pointer: &str) -> Value {
    value.pointer(pointer).cloned().unwrap_or_default()
}

fn write(p: &Path, file: &str, doc: &Value) -> Result {
    Ok(fs::write(p.join(file), serde_json::to_vec(doc)?)?)
}

fn packet(p: &Path) -> Result {
    write(p, "packet", &json!({
        "version":1,"attempt_id":"a","route":{"model":"sol","effort":"high","role":"reviewer"},
        "consumer_outcome":"Review the journal lifecycle","input_sha256":"a".repeat(64),
        "writable_paths":[],"budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
        "criteria":[{"id":"time","metric":"latency","unit":"ms","direction":"lower",
            "floor":1000,"ceiling":10,"gate_tool":"checker"}]
    }))
}

fn gate(started: &Value, passed: bool) -> Value {
    let digest = "a".repeat(64);
    json!({"version":1,"kind":"gate_run","attempt_id":"a","packet_sha256":started["packet_sha256"],
        "criterion_id":"time","input_sha256":digest,"tool":"checker","tool_sha256":digest,
        "argv":[],"exit_code":if passed {0} else {1},"wall_ms":25,"stdout_sha256":digest,
        "stderr_sha256":digest,"baseline":1000.0,"observed":if passed {25.0} else {1200.0},"unit":"ms","direction":"lower",
        "quality_floor_passed":passed})
}

// Build the pre-refactor sorted-key payload independently of GateReceipt.
fn seal_gate_fixture(mut payload: Value) -> Result<Value> {
    let digest = receipt::sha256(&serde_json::to_vec(&payload)?);
    payload["receipt_sha256"] = json!(digest);
    Ok(payload)
}

fn finish(p: &Path, outcome: &str, code: i32) -> Result<Value> {
    attempt(p, "finish", &["--attempt-id","a","--outcome",outcome,"--receipt","receipt",
        "--rework-count","3","--pending-questions","2","--fplint-clean","false","--end-to-end-verified","true"], code)
}

#[test]
fn lifecycle_and_bound_receipts() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    packet(p)?;
    let started = attempt(p, "start", START, 0)?;
    attempt(p, "start", START, 2)?;
    attempt(p, "finish", &["--attempt-id", "a", "--outcome", "verified"], 2)?;
    assert_eq!(attempt(p, "status", &["--attempt-id", "a"], 0)?, started);
    let recovered = attempt(p, "recover", &["--attempt-id", "a"], 0)?;
    assert_eq!(at(&recovered, "/status"), "ambiguous");
    assert_eq!(at(&recovered, "/outcome"), "pending_reconciliation");
    assert_eq!(at(&recovered, "/auto_redispatch"), false);
    assert_eq!(at(&recovered, "/worktree"), "worker");
    assert_eq!(recovered, attempt(p, "recover", &["--attempt-id", "a"], 0)?);
    attempt(p, "start", START, 2)?;
    for (field, bad) in [("attempt_id",json!("other")),("packet_sha256",json!("b".repeat(64)))] {
        let mut wrong = gate(&started, true);
        wrong.as_object_mut().ok_or("expected gate object")?.insert(field.into(), bad);
        write(p,"receipt",&seal_gate_fixture(wrong)?)?;
        finish(p,"verified",2)?;
    }
    write(p, "receipt", &seal_gate_fixture(gate(&started, false))?)?;
    finish(p, "verified", 2)?;
    let sealed = seal_gate_fixture(gate(&started, true))?;
    write(p, "receipt", &sealed)?;
    let done = finish(p, "verified", 0)?;
    assert_eq!(at(&done, "/status"), "completed");
    assert_eq!(at(&done, "/receipt_sha256"), at(&sealed, "/receipt_sha256"));
    let elapsed = at(&done, "/finished_unix_ms").as_u64().ok_or("missing time")?
        .saturating_sub(at(&started, "/started_unix_ms").as_u64().ok_or("missing start")?);
    assert_eq!(at(&done, "/wall_secs"), std::time::Duration::from_millis(elapsed).as_secs_f64());
    finish(p, "verified", 2)?;
    attempt(p, "recover", &["--attempt-id", "a"], 2)?;
    assert_eq!(at(&attempt(p, "status", &[], 0)?, "/attempts"), json!([done]));
    let events = cmd(p, "memory", "query", &[], 0)?;
    assert_eq!(
        (at(&events,"/events/0/rework_count"),at(&events,"/events/0/pending_questions"),
         at(&events,"/events/0/attempt_id"),at(&events,"/events/0/fplint_clean"),
         at(&events,"/events/0/end_to_end_verified"),at(&events,"/events").as_array().map(Vec::len)),
        (json!(3), json!(2), json!("a"), json!(false), json!(true), Some(1)),
    );
    Ok(())
}

#[test]
fn concurrent_launch_has_one_winner() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    packet(p)?;
    let barrier = Barrier::new(4);
    let mut codes = thread::scope(|scope| {
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(|| {
            barrier.wait();
            Command::new(env!("CARGO_BIN_EXE_scalens-v2")).current_dir(p)
                .args(["attempt", "start", "--state-dir", "state"]).args(START)
                .output().ok().and_then(|out| out.status.code())
        })).collect();
        workers.into_iter().map(|worker| worker.join().ok().flatten()).collect::<Vec<_>>()
    });
    codes.sort_unstable();
    assert_eq!(codes, [Some(0), Some(2), Some(2), Some(2)]);
    assert_eq!(fs::read_dir(p.join("state/attempts"))?.count(), 1);
    assert_eq!(at(&attempt(p, "status", &[], 0)?, "/attempts/0/status"), "started");
    Ok(())
}

#[test]
fn interrupted_finish_replays_once() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    packet(p)?;
    let started = attempt(p, "start", START, 0)?;
    write(p, "receipt", &seal_gate_fixture(gate(&started, false))?)?;
    let done = finish(p, "blocked", 0)?;
    assert_eq!(at(&done, "/status"), "quarantined");
    let ledger = p.join("state/events.jsonl");
    let event: Value = serde_json::from_slice(&fs::read(&ledger)?)?;
    for (append_happened, journal_written) in [(false, false), (true, false), (true, true)] {
        if !append_happened {
            fs::remove_file(&ledger)?;
        }
        write(p, "state/attempts/a.json", if journal_written { &done } else { &started })?;
        write(p, "state/attempts/.finish.json.pending", &json!([done, event, 0]))?;
        assert_eq!(at(&cmd(p, "memory", "query", &[], 0)?, "/events"), json!([event]));
        assert_eq!(attempt(p,"status",&["--attempt-id","a"],0)?,done);
        assert!(!p.join("state/attempts/.finish.json.pending").exists());
    }
    fs::rename(p.join("state/attempts/a.json"), p.join("saved"))?;
    symlink("../../saved", p.join("state/attempts/a.json"))?;
    attempt(p, "status", &[], 2)?;
    Ok(())
}

#[test]
fn invalid_finish_intents_leave_all_persistent_state_untouched() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let journal = "state/attempts/a.json";
    let intent = "state/attempts/.finish.json.pending";
    packet(p)?;
    let started = attempt(p, "start", START, 0)?;
    let blocked = attempt(
        p, "finish", &["--attempt-id", "a", "--outcome", "blocked", "--wall-secs", "4"], 0,
    )?;
    let ledger = p.join("state/events.jsonl");
    let original = fs::read(&ledger)?;
    let event: Value = serde_json::from_slice(&original)?;
    let mut rework = blocked.clone();
    rework["status"] = json!("completed");
    rework["outcome"] = json!("rework");
    let mut rework_event = event.clone();
    rework_event["outcome"] = json!("rework");
    let mut bad_wall = event.clone();
    bad_wall["wall_secs"] = json!(5);
    let mut bad_questions = blocked.clone();
    bad_questions["pending_questions"] = json!(1);
    let mut bad_start = blocked.clone();
    bad_start["started_unix_ms"] = json!(0);
    for (prior, terminal, row) in [
        (Some(&blocked), &rework, &rework_event),
        (Some(&started), &blocked, &bad_wall),
        (Some(&started), &bad_questions, &event),
        (Some(&started), &bad_start, &event),
        (None, &blocked, &event),
    ] {
        if let Some(prior) = prior {
            write(p, journal, prior)?;
        } else {
            fs::remove_file(p.join(journal))?;
        }
        let pending = json!([terminal, row, 1]);
        write(p, intent, &pending)?;
        cmd(p, "memory", "query", &[], 2)?;
        assert_eq!(fs::read(&ledger)?, original);
        assert_eq!(fs::read(p.join(intent))?, serde_json::to_vec(&pending)?);
        assert_eq!(
            fs::read(p.join(journal)).ok(),
            prior.map(serde_json::to_vec).transpose()?
        );
    }
    Ok(())
}

#[test]
fn empirical_reports_include_legacy_rows_and_unique_incidents() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let record = |args: &[&str]| cmd(p,"memory","record",&[
        &["--model","sol","--effort","high","--role","reviewer","--task-class","qa","--failure-class","FC-9","--eligible-failure-classes","FC-9"][..],
        args].concat(),0);
    record(&["--project","alpha","--attempt-id","a","--outcome","verified","--wall-secs","1",
        "--verified-bugs","2","--paranoia-cut","1","--pending-questions","2","--multiplier","2",
        "--fplint-clean","true","--end-to-end-verified","true"])?;
    record(&["--project","alpha","--attempt-id","a","--outcome","falsified_honest","--wall-secs","2"])?;
    assert_eq!(at(&cmd(p,"memory","compress",&[],0)?, "/recommendations"),json!([]));
    record(&["--project","beta","--attempt-id","a","--outcome","blocked","--wall-secs","3",
        "--verified-bugs","1","--paranoia-cut","0","--fplint-clean","false","--end-to-end-verified","false"])?;
    cmd(p,"memory","record",&["--project","beta","--model","sol","--effort","high","--role","author",
        "--task-class","unverified","--outcome","failed","--wall-secs","4"],0)?;
    use std::io::Write;
    let mut ledger = fs::OpenOptions::new().append(true).open(p.join("state/events.jsonl"))?;
    for wall in 5..=20 {
        writeln!(ledger,"{}",json!({"project":"beta","model":"sol","effort":"high","role":"reviewer",
            "outcome":"rework","wall_secs":wall}))?;
    }
    let report = cmd(p,"report","synthesize",&[],0)?;
    assert_eq!(at(&report, "/summary"),json!({"total_events":20,"projects":["alpha","beta"],"models":["sol"],
        "honest_falsified":1,"verified":1,"blocked_or_crashed":1}));
    assert_eq!(at(&report, "/model_matrix/0"),json!({"model":"sol","effort":"high","runs":20,"verified_rate":0.05,
        "honest_falsified":1,"blocked_or_crashed":1,"median_wall_secs":10.5,"p95_wall_secs":19.0,
        "qa_precision":0.75,"qa_samples":2,"pending_questions_total":2,"fplint_clean_rate":0.5,"end_to_end_verified_rate":0.5}));
    assert_eq!(at(&report, "/task_class_routing/0/recommended"),json!({"model":"sol","effort":"high","sample_size":3}));
    assert_eq!(at(&report, "/task_class_routing/1/recommended"), Value::Null);
    assert_eq!(at(&report, "/failure_promotions/0/recommendation"),"update_agents_override");
    assert_eq!(at(&report, "/failure_promotions/0/incidents"),2);
    let filtered = cmd(p, "report", "synthesize", &["--project", "alpha"], 0)?;
    assert_eq!(at(&filtered, "/summary/total_events"), 2);
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2")).current_dir(p)
        .args(["report","synthesize","--state-dir","state","--format","md","--out","report.md"]).output()?;
    assert!(out.status.success());
    let md = fs::read_to_string(p.join("report.md"))?;
    assert!(md.contains("| sol | high | 20 | 0.05 | 1 | 1 | 10.5 | 19.0 | 0.75 | 2 | 2 | 0.5 | 0.5 |"));
    assert!(md.contains("| FC-9 | 2 | alpha, beta | update_agents_override |"));
    symlink("report.md",p.join("alias"))?;
    cmd(p,"report","synthesize",&["--out","alias"],2)?;
    cmd(p,"report","synthesize",&["--out","state/events.jsonl"],2)?;
    assert_eq!(at(&cmd(p,"memory","query",&[],0)?,"/events").as_array().map(Vec::len),Some(20));
    cmd(p,"memory","record",&["--project","a","--model","sol","--effort","high","--role","author","--outcome","failed","--fplint-clean","maybe"],2)?;
    Ok(())
}

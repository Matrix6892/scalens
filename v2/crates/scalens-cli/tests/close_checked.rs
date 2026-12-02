mod support;

use scalens_core::domain::{output_contract::parse_contract, receipt::sha256};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
use support::{Result, cli};

const CONTRACT: &str = r#"{"version":1,"pointer":"/items","min_items":1}"#;
const PROFILE: &str = "profiles/profile.json";
const CONTRACT_FILE: &str = "profiles/contract.json";
const LEDGER: &str = "state/events.jsonl";
const INTENT: &str = "state/attempts/.finish.json.pending";
const JOURNAL: &str = "state/attempts/a.json";
const GOOD_OUTPUT: &str = r#"{"items":[1]}"#;

fn write(p: &Path, file: &str, doc: &Value) -> Result {
    Ok(fs::write(p.join(file), serde_json::to_vec(doc)?)?)
}

fn attempt(p: &Path, sub: &str, extra: &[&str], code: i32) -> Result<Value> {
    cli(p, &[&["attempt", sub, "--state-dir", "state"][..], extra].concat(), code)
}

fn profile(p: &Path) -> Result<Value> {
    fs::create_dir(p.join("profiles"))?;
    fs::write(p.join(CONTRACT_FILE), CONTRACT)?;
    let doc = json!({
        "version":1, "project":"alpha", "task_class":"qa", "coordinator":"root",
        "output_contract_path":"contract.json", "output_contract_sha256":parse_contract(CONTRACT.as_bytes())?.digest(),
        "eligible_failure_classes":["FC-4"]
    });
    write(p, PROFILE, &doc)?;
    Ok(doc)
}

fn packet(p: &Path, id: &str) -> Result {
    write(p, "packet", &json!({
        "version":1,"attempt_id":id,"route":{"model":"worker","effort":"high","role":"reviewer"},
        "consumer_outcome":"Check output","input_sha256":"a".repeat(64),
        "writable_paths":[],"budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
        "criteria":[{"id":"time","metric":"latency","unit":"ms","direction":"lower",
            "floor":1000,"ceiling":10,"gate_tool":"checker"}]
    }))
}

fn start(p: &Path, id: &str, bound: bool) -> Result<Value> {
    packet(p, id)?;
    let mut args = vec!["--packet", "packet", "--project", "alpha"];
    if bound {
        args.extend(["--profile", PROFILE]);
    }
    attempt(p, "start", &args, 0)
}

fn receipt(p: &Path, file: &str, record: &Value, passes: bool, output: &[u8]) -> Result {
    let digest = "a".repeat(64);
    let mut doc = json!({
        "version":1,"kind":"gate_run","attempt_id":record["attempt_id"],
        "packet_sha256":record["packet_sha256"],"input_sha256":record["input_sha256"],
        "output_sha256":sha256(output),
        "criterion_id":"time","tool":"checker","tool_sha256":digest,"argv":[],
        "exit_code":i32::from(!passes),"wall_ms":25,"stdout_sha256":digest,"stderr_sha256":digest,
        "baseline":1000.0,"observed":if passes {25.0} else {1200.0},
        "unit":"ms","direction":"lower","quality_floor_passed":passes
    });
    doc["receipt_sha256"] = json!(sha256(&serde_json::to_vec(&doc)?));
    write(p, file, &doc)
}

fn close(p: &Path, id: &str, profile: &str, extra: &[&str], code: i32) -> Result<Value> {
    attempt(p, "close-checked", &[
        &["--attempt-id", id, "--profile", profile, "--output", "output"][..],
        extra,
    ].concat(), code)
}

#[test]
fn checked_close_records_an_eligible_incident_and_success_for_coverage() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let task = profile(p)?;
    let profile_hash = sha256(&serde_json::to_vec(&task)?);
    let gate = format!(
        "gate:qualify-output:{}",
        &parse_contract(CONTRACT.as_bytes())?.digest()[..12]
    );
    let mut rows = Vec::new();
    for (id, sample, code, outcome, status) in [
        ("a", "", 1, "failed", "quarantined"),
        ("b", GOOD_OUTPUT, 0, "verified", "completed"),
    ] {
        let open = start(p, id, true)?;
        assert_eq!(open["profile_sha256"], profile_hash);
        assert_eq!(open["task_class"], "qa");
        // Formatting is excluded from the canonical profile digest.
        fs::write(p.join(PROFILE), serde_json::to_vec_pretty(&task)?)?;
        receipt(p, "receipt", &open, true, sample.as_bytes())?;
        fs::write(p.join("output"), sample)?;
        let done = close(p, id, PROFILE, &[
            "--receipt", "receipt", "--verified-bugs", "2", "--paranoia-cut", "3",
            "--campaign-id", "campaign", "--wave-id", "wave", "--incident-id", id,
        ], code)?;
        let passed = code == 0;
        let terminal = &done["attempt"];
        let event = &done["event"];
        let verdict = &done["qualification"];
        let failure = if passed { Value::Null } else { json!("FC-4") };
        assert_eq!(terminal["status"], status);
        assert_eq!(terminal["profile_sha256"], profile_hash);
        assert_eq!(verdict["passed"], passed);
        assert_eq!(verdict["failure_class"], failure);
        for row in [terminal, event] {
            assert_eq!(row["outcome"], outcome);
            assert_eq!(row["end_to_end_verified"], passed);
            assert_eq!(row["failure_class"], failure);
            assert_eq!(row["verified_bugs"], 2);
            assert_eq!(row["paranoia_cut"], 3);
        }
        assert_eq!(event["coordinator"], "root");
        assert_eq!(event["attempt_id"], id);
        assert_eq!(event["task_class"], "qa");
        assert_eq!(event["protocol_version"], "v3");
        assert_eq!(event["activated_gates"], json!([gate]));
        assert_eq!(event["eligible_failure_classes"], json!(["FC-4"]));
        assert_eq!(event["campaign_id"], "campaign");
        assert_eq!(event["wave_id"], "wave");
        assert_eq!(event["incident_id"], id);
        assert_eq!(event["wall_secs"], terminal["wall_secs"]);
        assert!(event["wall_secs"].is_number());
        assert!(event["ts"].as_str().is_some_and(|ts| ts.len() == 20 && ts.ends_with('Z')));
        assert_eq!(&attempt(p, "status", &["--attempt-id", id], 0)?, terminal);
        rows.push(event.clone());
    }
    let saved = fs::read_to_string(p.join(LEDGER))?;
    assert_eq!(saved.lines().map(serde_json::from_str).collect::<serde_json::Result<Vec<Value>>>()?, rows);
    let report = cli(p, &["report", "coverage", "--state-dir", "state"], 0)?;
    assert_eq!(report["rows"], 2);
    assert_eq!(report["fields"]["complete_attribution"], 2);
    assert_eq!(report["eligible_by_fc"], json!([{
        "failure_class":"FC-4","incidents_total":1,"eligible_attempts":2,
        "eligible_incidents":1,"repeat_fc_rate_per_10_runs":5.0
    }]));
    assert_eq!(report["unknown_by_fc"], json!([]));
    Ok(())
}

#[test]
fn raw_finish_refuses_acceptance_on_bound_attempts_but_allows_operational_failures() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    profile(p)?;
    for (id, outcome) in [("a", "blocked"), ("b", "crashed")] {
        let open = start(p, id, true)?;
        receipt(p, "receipt", &open, true, GOOD_OUTPUT.as_bytes())?;
        for rejected in ["verified", "falsified_honest"] {
            attempt(p, "finish", &["--attempt-id", id, "--outcome", rejected, "--receipt", "receipt"], 2)?;
            assert_eq!(attempt(p, "status", &["--attempt-id", id], 0)?, open);
        }
        let done = attempt(p, "finish", &["--attempt-id", id, "--outcome", outcome], 0)?;
        assert_eq!(done["status"], "quarantined");
        assert_eq!(done["outcome"], outcome);
        assert_eq!(done["profile_sha256"], open["profile_sha256"]);
    }
    Ok(())
}

#[test]
fn start_validates_strict_profiles_and_declared_identity_before_writes() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let task = profile(p)?;
    packet(p, "a")?;
    for extra in [
        vec!["--project", "beta"],
        vec!["--project", "alpha", "--task-class", "other"],
    ] {
        attempt(p, "start", &[&["--packet", "packet", "--profile", PROFILE][..], &extra].concat(), 2)?;
        assert!(!p.join("state").exists());
    }
    let duplicate = format!(r#"{{"project":"alpha",{}"#, &serde_json::to_string(&task)?[1..]);
    for invalid in [
        duplicate,
        "[]".to_owned(),
        r#"{"version":1}"#.to_owned(),
        format!(r#"{{"unknown":true,{}"#, &serde_json::to_string(&task)?[1..]),
    ] {
        fs::write(p.join(PROFILE), invalid)?;
        attempt(p, "start", &["--packet", "packet", "--profile", PROFILE, "--project", "alpha"], 2)?;
        assert!(!p.join("state").exists());
    }
    for (key, value) in [
        ("version", json!(2)),
        ("coordinator", json!("é".repeat(65))),
        ("project", json!(" ")),
        ("task_class", json!("qa\t")),
        ("output_contract_path", json!("x/../contract.json")),
        ("output_contract_path", json!(p.join(CONTRACT_FILE).to_string_lossy().into_owned())),
        ("output_contract_sha256", json!("b".repeat(64))),
        ("eligible_failure_classes", json!([])),
        ("eligible_failure_classes", json!(["FC-1"])),
        ("eligible_failure_classes", json!(["FC-4", "FC-4"])),
        ("eligible_failure_classes", json!(["FC-4", "\n"])),
    ] {
        let mut invalid = task.clone();
        invalid[key] = value;
        write(p, PROFILE, &invalid)?;
        attempt(p, "start", &["--packet", "packet", "--profile", PROFILE, "--project", "alpha"], 2)?;
        assert!(!p.join("state").exists());
    }
    Ok(())
}

#[test]
fn bad_close_inputs_and_retries_leave_the_journal_and_ledger_intact() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let mut swapped = profile(p)?;
    swapped["coordinator"] = json!("other");
    write(p, "profiles/swapped.json", &swapped)?;
    let open = start(p, "a", true)?;
    let legacy = start(p, "legacy", false)?;
    assert!(legacy.get("profile_sha256").is_none());
    let original = fs::read(p.join(JOURNAL))?;
    receipt(p, "receipt", &open, true, b"")?;
    receipt(p, "other_receipt", &legacy, true, b"")?;
    receipt(p, "failed_receipt", &open, false, b"")?;
    receipt(p, "good_receipt", &open, true, GOOD_OUTPUT.as_bytes())?;
    fs::write(p.join("output"), "")?;
    for (id, task, extra) in [
        ("legacy", PROFILE, vec!["--receipt", "other_receipt"]),
        ("a", "profiles/swapped.json", vec!["--receipt", "receipt"]),
        ("a", PROFILE, vec!["--receipt", "other_receipt"]),
        ("a", PROFILE, vec!["--receipt", "missing"]),
        ("a", PROFILE, vec!["--receipt", "failed_receipt"]),
        ("a", PROFILE, vec!["--receipt", "good_receipt"]),
        ("a", PROFILE, vec![]),
        ("a", PROFILE, vec!["--outcome", "blocked"]),
        ("a", PROFILE, vec!["--verified-bugs", "-1"]),
        ("a", PROFILE, vec!["--receipt", "receipt", "--campaign-id", ""]),
        ("a", PROFILE, vec!["--receipt", "receipt", "--wave-id", "  "]),
        ("a", PROFILE, vec!["--receipt", "receipt", "--incident-id", ""]),
        ("a", PROFILE, vec!["--receipt", "receipt", "--incident-id", "../x"]),
    ] {
        close(p, id, task, &extra, 2)?;
        assert_eq!(fs::read(p.join(JOURNAL))?, original);
        assert!(!p.join(LEDGER).exists());
        assert!(!p.join(INTENT).exists());
    }
    fs::write(p.join(CONTRACT_FILE), CONTRACT.replace("items\":1", "items\":0"))?;
    close(p, "a", PROFILE, &["--receipt", "receipt"], 2)?;
    assert_eq!(fs::read(p.join(JOURNAL))?, original);
    assert!(!p.join(LEDGER).exists());
    assert!(!p.join(INTENT).exists());
    fs::write(p.join(CONTRACT_FILE), CONTRACT)?;
    fs::write(p.join("output"), GOOD_OUTPUT)?;
    receipt(p, "receipt", &open, true, GOOD_OUTPUT.as_bytes())?;
    cli(p, &["inbox", "emit", "--state-dir", "state", "--project", "alpha", "--model", "worker",
        "--effort", "high", "--role", "reviewer", "--outcome", "failed", "--incident-id", "taken"], 0)?;
    close(p, "a", PROFILE, &["--receipt", "receipt", "--incident-id", "taken"], 2)?;
    assert_eq!(fs::read(p.join(JOURNAL))?, original);
    assert!(!p.join(LEDGER).exists());
    assert!(!p.join(INTENT).exists());
    assert!(Command::new("mkfifo").arg(p.join("state/attempts/fifo.json")).status()?.success());
    close(p, "fifo", PROFILE, &["--receipt", "receipt"], 2)?;
    fs::remove_file(p.join("state/attempts/fifo.json"))?;
    fs::write(p.join(LEDGER), b"")?;
    fs::set_permissions(p.join("state"), fs::Permissions::from_mode(0o555))?;
    let ro = Command::new(env!("CARGO_BIN_EXE_scalens-v2")).current_dir(p)
        .args(["attempt", "close-checked", "--state-dir", "state", "--attempt-id", "a",
            "--profile", PROFILE, "--output", "output", "--receipt", "receipt"]).output()?;
    fs::set_permissions(p.join("state"), fs::Permissions::from_mode(0o755))?;
    assert_eq!(ro.status.code(), Some(2));
    assert!(ro.stdout.is_empty());
    assert_eq!(fs::read(p.join(JOURNAL))?, original);
    assert_eq!(fs::read(p.join(LEDGER))?, b"");
    assert!(!p.join(INTENT).exists());
    fs::remove_file(p.join(LEDGER))?;
    if Path::new("/dev/full").exists() {
        let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        let st = Command::new(env!("CARGO_BIN_EXE_scalens-v2")).current_dir(p)
            .args(["attempt", "close-checked", "--state-dir", "state", "--attempt-id", "a",
                "--profile", PROFILE, "--output", "output", "--receipt", "receipt"])
            .stdout(full).status()?;
        assert_eq!(st.code(), Some(2));
        assert_eq!(attempt(p, "status", &["--attempt-id", "a"], 0)?["status"], "completed");
        assert!(!p.join(INTENT).exists());
    } else {
        close(p, "a", PROFILE, &["--receipt", "receipt"], 0)?;
    }
    let finished = fs::read(p.join(JOURNAL))?;
    let ledger = fs::read(p.join(LEDGER))?;
    close(p, "a", PROFILE, &["--receipt", "receipt"], 2)?;
    assert_eq!(fs::read(p.join(JOURNAL))?, finished);
    assert_eq!(fs::read(p.join(LEDGER))?, ledger);
    assert!(!p.join(INTENT).exists());
    Ok(())
}

#[test]
fn honest_falsification_resolves_the_contract_from_the_profile_directory() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    profile(p)?;
    let cwd = p.join("other");
    fs::create_dir(&cwd)?;
    fs::write(cwd.join("contract.json"), "invalid")?;
    packet(&cwd, "a")?;
    fs::write(cwd.join("output"), GOOD_OUTPUT)?;
    let profile_path = p.join(PROFILE);
    let path = profile_path.to_str().ok_or("expected UTF-8 profile path")?;
    attempt(&cwd, "start", &["--packet", "packet", "--project", "alpha", "--task-class", "qa", "--profile", path], 0)?;
    let done = close(&cwd, "a", path, &["--outcome", "falsified_honest"], 0)?;
    assert_eq!(done["event"]["outcome"], "falsified_honest");
    assert_eq!(done["event"]["end_to_end_verified"], true);
    assert_eq!(done["attempt"]["receipt_sha256"], Value::Null);
    Ok(())
}

#[test]
fn crash_after_append_replays_once_and_rejects_altered_profile_binding() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    profile(p)?;
    let open = start(p, "a", true)?;
    let journal = fs::read(p.join(JOURNAL))?;
    receipt(p, "receipt", &open, true, GOOD_OUTPUT.as_bytes())?;
    fs::write(p.join("output"), GOOD_OUTPUT)?;
    let done = close(p, "a", PROFILE, &["--receipt", "receipt"], 0)?;
    let ledger = fs::read(p.join(LEDGER))?;
    fs::write(p.join(JOURNAL), &journal)?;
    let valid = json!([done["attempt"], done["event"], 0]);
    for (field, bad_val) in [("profile_sha256", json!("b".repeat(64))), ("receipt_sha256", Value::Null)] {
        let mut altered = valid.clone();
        altered[0][field] = bad_val;
        write(p, INTENT, &altered)?;
        close(p, "a", PROFILE, &["--receipt", "receipt"], 2)?;
        attempt(p, "status", &["--attempt-id", "a"], 2)?;
        assert_eq!(fs::read(p.join(INTENT))?, serde_json::to_vec(&altered)?);
        assert_eq!(fs::read(p.join(JOURNAL))?, journal);
        assert_eq!(fs::read(p.join(LEDGER))?, ledger);
    }
    write(p, INTENT, &valid)?;
    for _ in 0..2 {
        assert_eq!(attempt(p, "status", &["--attempt-id", "a"], 0)?, done["attempt"]);
        assert_eq!(fs::read(p.join(LEDGER))?, ledger);
        assert!(!p.join(INTENT).exists());
    }
    Ok(())
}

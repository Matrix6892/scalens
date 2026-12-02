mod support;

use scalens_core::domain::receipt::sha256;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};
use support::{Result, command, json_output, run};

const START: &[&str] = &["attempt", "start", "--recipe", "recipe", "--packet", "packet"];
const CLOSE: &[&str] = &[
    "attempt", "close-checked", "--attempt-id", "a", "--output", "output",
    "--outcome", "falsified_honest", "--emit-inbox",
];
const ROW: &[&str] = &[
    "--project", "demo", "--model", "worker", "--role", "reviewer",
    "--effort", "high", "--outcome", "failed",
];
const WAL: &str = "attempts/.finish.json.pending";
const JOURNAL: &str = "attempts/a.json";
const LEDGER: &str = "events.jsonl";

fn isolated(dir: &Path) -> Command {
    let mut cmd = command(dir);
    cmd.env("HOME", dir).env_remove("XDG_STATE_HOME").env_remove("SCALENS_CANONICAL_STATE_DIR");
    cmd
}

fn invoke(dir: &Path, args: &[&str], code: i32) -> Result<Value> {
    json_output(run(isolated(dir).args(args).arg("--json"), args, code)?, code)
}

fn write(dir: &Path, file: &str, document: &Value) -> Result {
    Ok(fs::write(dir.join(file), serde_json::to_vec(document)?)?)
}

fn fixture(dir: &Path) -> Result {
    write(dir, "recipe", &json!({
        "version":1,"project":"demo","task_class":"qa","coordinator":"root",
        "eligible_failure_classes":["FC-4"],
        "output_contract":{"version":1,"pointer":"/items","min_items":1}
    }))?;
    write(dir, "packet", &json!({
        "version":1,"attempt_id":"a","route":{"model":"worker","effort":"high","role":"reviewer"},
        "consumer_outcome":"Check output","input_sha256":"a".repeat(64),"writable_paths":[],
        "budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
        "criteria":[{"id":"shape","metric":"latency","unit":"ms","direction":"lower",
            "floor":1000,"ceiling":10,"gate_tool":"checker"}]
    }))?;
    write(dir, "output", &json!({"items":[1]}))
}

fn scopes(dir: &Path) -> Result {
    let pass = json!({"status":"PASS","exit_code":0,"findings_count":0,"findings_by_rule":{},
        "receipt_ref":"module.log","log_sha256":"a".repeat(64)});
    let fail = json!({"status":"FAIL","exit_code":1,"findings_count":144,"findings_by_rule":{"P5":144},
        "receipt_ref":"full.log","log_sha256":"b".repeat(64)});
    write(dir, "scopes", &json!({"module_fplint":pass,"changed_fplint":pass,"full_crate_fplint":fail}))
}

fn check_scopes(event: &Value) {
    assert_eq!(event["fplint_policy_version"], 2);
    assert_eq!(event["module_fplint"]["status"], "PASS");
    assert_eq!(event["full_crate_fplint"]["findings_count"], 144);
    assert_eq!(event["fplint_clean"], false);
}

#[test]
fn recipe_runs_in_two_calls_and_projects_one_ledger_event() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    fixture(dir)?;
    scopes(dir)?;

    let open = invoke(dir, START, 0)?;
    assert_eq!(open["project"], "demo");
    assert_eq!(open["task_class"], "qa");
    let state = dir.join(".local/state/scalens-v2");
    let digest = open["profile_sha256"].as_str().ok_or("missing recipe digest")?;
    let snapshot = state.join(format!("attempts/.recipes/{digest}.json"));
    assert_eq!(sha256(&fs::read(snapshot)?), digest);
    fs::remove_file(dir.join("recipe"))?;

    let reply = invoke(dir, &[CLOSE, &["--fplint-scopes", "scopes"]].concat(), 0)?;
    let expected_id = format!("attempt-{}", sha256(b"demo\0a"));
    assert_eq!(reply["event"]["outcome"], "falsified_honest");
    assert_eq!(reply["inbox"], json!({"incident_id":expected_id,"should_notify":false,
        "notify_thread":null,"suggested_ping":null}));
    check_scopes(&reply["event"]);
    let listed = invoke(dir, &["inbox", "list"], 0)?;
    assert_eq!(listed["incidents"][0]["event"], reply["event"]);
    invoke(dir, &["inbox", "drain", "--apply"], 0)?;
    let ledger = fs::read_to_string(state.join(LEDGER))?;
    assert_eq!(ledger.lines().count(), 1);
    assert_eq!(serde_json::from_str::<Value>(&ledger)?, reply["event"]);
    Ok(())
}

#[test]
fn checked_projection_validates_recipe_and_replays_after_an_interrupted_commit() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    fixture(dir)?;
    scopes(dir)?;
    invoke(dir, &[START, &["--profile", "recipe"]].concat(), 2)?;
    invoke(dir, &[START, &["--project", "other"]].concat(), 2)?;
    invoke(dir, &[START, &["--task-class", "other"]].concat(), 2)?;
    let original = fs::read_to_string(dir.join("recipe"))?;
    for prefix in [r#""version":1,"#, r#""unknown":1,"#] {
        fs::write(dir.join("recipe"), format!("{{{prefix}{}", &original[1..]))?;
        invoke(dir, START, 2)?;
    }
    fs::write(dir.join("recipe"), original)?;
    let open = invoke(dir, START, 0)?;
    let state = dir.join(".local/state/scalens-v2");
    let digest = open["profile_sha256"].as_str().ok_or("missing recipe digest")?;
    let snapshot = state.join(format!("attempts/.recipes/{digest}.json"));
    let bytes = fs::read(&snapshot)?;
    fs::write(&snapshot, [bytes.as_slice(), b"\n"].concat())?;
    invoke(dir, CLOSE, 2)?;
    let mut tampered: Value = serde_json::from_slice(&bytes)?;
    tampered["coordinator"] = json!("other");
    fs::write(&snapshot, serde_json::to_vec(&tampered)?)?;
    invoke(dir, CLOSE, 2)?;
    fs::write(snapshot, bytes)?;
    let args = &[CLOSE, &["--fplint-scopes", "scopes", "--fplint-clean", "true"]].concat();
    invoke(dir, args, 2)?;
    let journal = fs::read(state.join(JOURNAL))?;
    let incident = state.join("inbox/pending/explicit.json");
    let args = &[CLOSE, &["--incident-id", "explicit"]].concat();
    let (closed_attempt, closed_event) = if Path::new("/dev/full").exists() {
        let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        assert_eq!(isolated(dir).args(args).stdout(full).status()?.code(), Some(2));
        assert!(incident.is_file() && !state.join(WAL).exists() && state.join(LEDGER).is_file());
        let status = invoke(dir, &["attempt", "status", "--attempt-id", "a"], 0)?;
        let event: Value = serde_json::from_str(fs::read_to_string(state.join(LEDGER))?.trim())?;
        (status, event)
    } else {
        let closed = invoke(dir, args, 0)?;
        (closed["attempt"].clone(), closed["event"].clone())
    };
    let ledger = fs::read(state.join(LEDGER))?;
    fs::remove_file(&incident)?;
    fs::write(state.join(JOURNAL), journal)?;
    write(&state, WAL, &json!([closed_attempt, closed_event, 0, true]))?;
    assert_eq!(invoke(dir, &["inbox", "drain", "--apply"], 0)?["pending_count"], 1);
    assert_eq!(fs::read(state.join(LEDGER))?, ledger);
    assert!(state.join("inbox/processed/explicit.json").is_file());
    assert!(!state.join(WAL).exists());
    Ok(())
}

#[test]
fn state_precedence_preserves_guards_and_registry_override() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let xdg = dir.join("xdg");
    let canonical = dir.join("canonical");
    let args = &["memory", "record", "--json"];
    let mut cmd = isolated(dir);
    run(cmd.env("XDG_STATE_HOME", &xdg).args(args).args(ROW), args, 0)?;
    assert!(xdg.join("scalens-v2/events.jsonl").is_file());
    let mut cmd = isolated(dir);
    run(cmd.env("XDG_STATE_HOME", &xdg).env("SCALENS_CANONICAL_STATE_DIR", &canonical)
        .args(args).args(ROW), args, 0)?;
    assert!(canonical.join(LEDGER).is_file());
    let args = &["memory", "query", "--state-dir"];
    let mut cmd = isolated(dir);
    let out = run(cmd.env("SCALENS_CANONICAL_STATE_DIR", &canonical).args(args).arg(&xdg), args, 2)?;
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not match SCALENS_CANONICAL_STATE_DIR"));
    let report = &["report", "coverage", "--json"];
    let mut cmd = isolated(dir);
    let out = run(cmd.env("XDG_STATE_HOME", "relative").args(report), report, 0)?;
    assert_eq!(serde_json::from_slice::<Value>(&out.stdout)?["ledger_path"],
        json!(dir.join(".local/state/scalens-v2/events.jsonl")));
    for invalid in ["canonical/memory", "other/../canonical", "linked"] {
        if invalid == "linked" { std::os::unix::fs::symlink(&canonical, dir.join(invalid))?; }
        invoke(dir, &["memory", "query", "--state-dir", invalid], 2)?;
    }
    let state = dir.join(".local/state/scalens-v2");
    fs::create_dir_all(state.join("registry"))?;
    fs::write(state.join("registry/tools.json"), "bad default registry")?;
    invoke(dir, &["brief", "compile", "--model", "worker"], 2)?;
    invoke(dir, &["brief", "compile", "--model", "worker", "--registry", "explicit"], 0)?;
    Ok(())
}

#[test]
fn help_is_local_to_the_parser_command() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let args = &["attempt", "close-checked", "--help"];
    let out = run(isolated(dir).args(args), args, 0)?;
    let help = String::from_utf8(out.stdout)?;
    assert!((6..=10).contains(&help.lines().count()));
    for text in ["--emit-inbox", "--receipt", "--fplint-scopes", "Example:", "1 FC-4 quarantine"] {
        assert!(help.contains(text));
    }
    assert!(!help.contains("brief lint") && !help.contains("--recipe"));
    for args in [&["--help"], &["-h"]] {
        let out = run(isolated(dir).args(args), args, 0)?;
        let overview = String::from_utf8(out.stdout)?;
        assert!(overview.contains("brief lint") && overview.contains("attempt close-checked"));
    }
    Ok(())
}

#[test]
fn raw_telemetry_uses_now_and_retries_with_the_original_timestamp() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    scopes(dir)?;
    let memory = ["memory", "record"];
    let raw = invoke(dir, &[&memory[..], ROW].concat(), 0)?;
    assert_eq!(raw["recorded"]["ts"], Value::Null);
    assert_eq!(raw["recorded"]["protocol_version"], Value::Null);
    let args = &[&["inbox", "emit", "--incident-id", "stable", "--record-ledger", "--ts", "now"][..],
        ROW, &["--fplint-scopes", "scopes"]].concat();
    invoke(dir, args, 0)?;
    let first = invoke(dir, &["inbox", "list"], 0)?["incidents"][0]["event"].clone();
    check_scopes(&first);
    thread::sleep(Duration::from_millis(1100));
    invoke(dir, args, 0)?;
    let second = invoke(dir, &["inbox", "list"], 0)?["incidents"][0]["event"].clone();
    assert_eq!(first, second);
    let explicit = args.iter().map(|&arg| if arg == "now" { "2026-11-30T00:00:00Z" } else { arg }).collect::<Vec<_>>();
    invoke(dir, &explicit, 2)?;
    let recorded = invoke(dir, &[&memory[..], ROW, &["--incident-id", "two", "--ts", "now", "--fplint-scopes", "scopes"]].concat(), 0)?;
    check_scopes(&recorded["recorded"]);
    let ts = recorded["recorded"]["ts"].as_str().ok_or("missing now timestamp")?;
    assert!(ts.ends_with('Z') && ts > first["ts"].as_str().ok_or("missing original timestamp")?);
    thread::sleep(Duration::from_millis(1100));
    let retried = invoke(dir, &[&memory[..], ROW, &["--incident-id", "two", "--ts", "now", "--fplint-scopes", "scopes"]].concat(), 0)?;
    assert_eq!(retried["recorded"], recorded["recorded"]);
    invoke(dir, &[&memory[..], ROW, &["--incident-id", "two", "--ts", "2026-11-30T00:00:00Z", "--fplint-scopes", "scopes"]].concat(), 2)?;
    for base in [&memory[..], &["inbox", "emit"][..]] {
        invoke(dir, &[base, ROW, &["--fplint-scopes", "scopes", "--fplint-clean", "true"]].concat(), 2)?;
    }
    write(dir, "arr_scopes", &json!([{}, {}, {}]))?;
    invoke(dir, &[&memory[..], ROW, &["--fplint-scopes", "arr_scopes"]].concat(), 2)?;
    let ledger = fs::read_to_string(dir.join(".local/state/scalens-v2").join(LEDGER))?;
    assert_eq!(ledger.lines().count(), 3);
    Ok(())
}

#[test]
fn admission_blocks_private_deepseek_and_applies_utc_window_boundaries() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let blocked = support::cli(dir, &["admit", "--model", "deepseek-v4.1-flash", "--data-class", "private"], 1)?;
    assert_eq!(blocked["block_reason"], "BLOCKED_PRIVACY");
    assert!(blocked["checks"].as_array().ok_or("missing checks")?.iter().any(|c| c["failure_class"] == "FC-28"));
    let mut policy = json!({"version":1,"default_codex_provider":"configured-provider","off_peak_fleet_provider":"fleet-provider",
        "peak_swap_model":"peak-worker","off_peak_fleet_model":"fleet","off_peak_slot_cap":3,"peak_utc_windows_mon_fri":[
            {"start_hour":8,"end_hour":24},{"start_hour":0,"end_hour":2}
        ]});
    write(dir, "policy", &policy)?;
    let base = &["admit", "--model", "fleet", "--slot-cap", "5", "--active-slots", "3", "--fleet-policy", "policy"];
    for (at, peak, next) in [
        ("2026-11-30T07:59:59Z", false, "2026-11-30T08:00:00Z"),
        ("2026-11-30T08:00:00Z", true, "2026-12-01T02:00:00Z"),
        ("2026-12-04T23:59:59Z", true, "2026-12-05T00:00:00Z"),
        ("2026-12-05T00:00:00Z", false, "2026-12-07T00:00:00Z"),
        ("2026-12-06T23:59:59Z", false, "2026-12-07T00:00:00Z"),
        ("2026-12-06T19:00:00.25-05:00", true, "2026-12-07T02:00:00Z"),
    ] {
        let reply = invoke(dir, &[&base[..], &["--utc-ts", at]].concat(), i32::from(!peak))?;
        assert_eq!(reply["routing_window"], json!({
            "window":if peak {"peak"} else {"off_peak"},
            "recommended_model":if peak {"peak-worker"} else {"fleet"},
            "recommended_provider":if peak {"configured-provider"} else {"fleet-provider"},
            "effective_slot_cap":if peak {5} else {3}, "next_boundary_utc":next
        }));
        if !peak { assert_eq!(reply["block_reason"], "RATE_LIMITED"); }
    }
    let qualified = invoke(dir, &["admit", "--model", "provider/fleet", "--slot-cap", "5", "--active-slots", "3",
        "--fleet-policy", "policy", "--utc-ts", "2026-11-30T07:59:59Z"], 1)?;
    assert_eq!(qualified["block_reason"], "RATE_LIMITED");
    invoke(dir, &[&base[..], &["--utc-ts", "2026-11-31T08:00:00Z"]].concat(), 2)?;
    write(dir, "arr_policy", &json!([1,"configured-provider",null,"peak-worker","fleet",3,[[1,4]]]))?;
    invoke(dir, &["admit", "--model", "fleet", "--fleet-policy", "arr_policy", "--utc-ts", "2026-11-30T07:59:59Z"], 2)?;
    policy["peak_utc_windows_mon_fri"][1]["end_hour"] = json!(9);
    write(dir, "policy", &policy)?;
    invoke(dir, base, 2)?;
    Ok(())
}

#[test]
fn qa_regressions_fifo_report_unattributed_promotions_and_id_separation() -> Result {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    assert!(Command::new("mkfifo").arg(dir.join("out.fifo")).status()?.success());
    invoke(dir, &["report", "coverage", "--out", "out.fifo"], 2)?;
    let state = dir.join(".local/state/scalens-v2");
    fs::create_dir_all(&state)?;
    let unattr = [
        json!({"project":"p1","model":"m","effort":"high","role":"reviewer","outcome":"failed","failure_class":"FC-9"}),
        json!({"project":"p2","model":"m","effort":"high","role":"reviewer","outcome":"failed","failure_class":"FC-9"}),
    ];
    fs::write(state.join(LEDGER), format!("{}\n{}\n", unattr[0], unattr[1]))?;
    assert_eq!(invoke(dir, &["report", "synthesize"], 0)?["failure_promotions"], json!([]));
    let distinct = [
        json!({"project":"p1","model":"m","effort":"high","role":"reviewer","outcome":"failed","attempt_id":"a","incident_id":"x","failure_class":"FC-9","eligible_failure_classes":["FC-9"]}),
        json!({"project":"p1","model":"m","effort":"high","role":"reviewer","outcome":"failed","attempt_id":"x","failure_class":"FC-9","eligible_failure_classes":["FC-9"]}),
    ];
    fs::write(state.join(LEDGER), format!("{}\n{}\n", distinct[0], distinct[1]))?;
    let cov = invoke(dir, &["report", "coverage"], 0)?;
    assert_eq!(cov["eligible_by_fc"][0]["eligible_incidents"], 2);
    assert_eq!(cov["eligible_by_fc"][0]["repeat_fc_rate_per_10_runs"], 10.0);
    let syn = invoke(dir, &["report", "synthesize"], 0)?;
    assert_eq!(syn["repeat_rates"][0]["incidents"], 2);
    assert_eq!(syn["repeat_rates"][0]["repeat_fc_rate_per_10_runs"], 10.0);
    Ok(())
}

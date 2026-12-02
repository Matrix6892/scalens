mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::{PermissionsExt, symlink}, path::Path};
use support::{Result, cli};
use tempfile::tempdir;

fn write(p: &Path, file: &str, value: Value) -> Result {
    fs::write(p.join(file), serde_json::to_vec(&value)?)?;
    Ok(())
}

fn rule(id: &str, layer: &str, text: &str) -> Value {
    json!({"id":id, "layer":layer, "text":text, "status":"active"})
}

fn registry(p: &Path, tools: Value, rules: Value) -> Result {
    fs::create_dir_all(p.join("s/registry"))?;
    write(p, "s/registry/tools.json", json!({"version":1,"tools":tools}))?;
    write(p, "s/registry/rules.json", json!({"version":1,"rules":rules}))
}

fn event(model: &str, outcome: &str) -> Value {
    json!({"project":"p","model":model,"effort":"high","role":"author","outcome":outcome})
}

fn record(p: &Path, row: Value) -> Result {
    write(p, "event.json", row)?;
    cli(p, &["memory","record","--state-dir","s","--event","event.json"], 0)?;
    Ok(())
}

#[test]
fn report_pairs_preserve_legacy_rows_and_finish_telemetry() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    record(p, event("sol", "verified"))?;
    assert!(!fs::read_to_string(p.join("s/events.jsonl"))?.contains("coordinator"));
    let report = ["report","synthesize","--state-dir","s"];
    let legacy = cli(p, &report, 0)?;
    assert_eq!(legacy["pair_matrix"][0]["coordinator"], "unattributed");
    let markdown = |file| -> Result<String> {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
            .current_dir(p).args(report).args(["--format","md","--out",file]).output()?;
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        Ok(fs::read_to_string(p.join(file))?)
    };
    assert!(!markdown("legacy.md")?.contains("Pair matrix"));
    cli(p, &["memory","record","--state-dir","s","--project","p","--model","sol","--effort","high",
        "--role","reviewer","--outcome","verified","--coordinator","neon","--wall-secs","12",
        "--verified-bugs","3","--paranoia-cut","1"], 0)?;
    write(p, "packet.json", json!({"version":1,"attempt_id":"a","route":{"model":"sol","effort":"high","role":"author"},
        "consumer_outcome":"Produce a verified telemetry row", "input_sha256":"0".repeat(64), "writable_paths":["src/lib.rs"],
        "budget":{"max_minutes":10,"max_steps":20,"max_words":200,"max_rework":1},
        "criteria":[{"id":"c1","metric":"ms","unit":"ms","direction":"lower","floor":10.0,"ceiling":1.0,"gate_tool":"v"}]}))?;
    cli(p, &["attempt","start","--state-dir","s","--packet","packet.json","--project","p"], 0)?;
    cli(p, &["attempt","finish","--state-dir","s","--attempt-id","a","--outcome","blocked",
        "--coordinator","neon","--wall-secs","8"], 0)?;
    let q = cli(p, &["memory","query","--state-dir","s","--coordinator","neon"], 0)?;
    assert_eq!(q["events"].as_array().map(Vec::len), Some(2));
    let r = cli(p, &report, 0)?;
    assert_eq!(r["pair_matrix"][0], json!({"coordinator":"neon","model":"sol","effort":"high","runs":2,
        "verified_rate":0.5,"median_wall_secs":10.0,"qa_precision":0.75,"blocked_or_crashed":1}));
    assert!(markdown("pair.md")?.contains("Pair matrix (Coordinator → Worker)"));
    Ok(())
}

#[test]
fn tool_suggest_counts_failures_and_ignores_clean_verdict_metadata() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    registry(p, json!([
        {"id":"confirm","binary":"sh","primitives":["confirm_filter"],"domains":["trading"],"invoke_hint":"Check completed bars."},
        {"id":"digest","binary":"/missing-scalens-v3-bin","primitives":["hash_provenance"],"domains":[],"pin_tool":"digest","invoke_hint":"Check input digest."}
    ]), json!([]))?;
    fs::create_dir_all(p.join("verdicts/deep"))?;
    let markers = "unconfirmed sha256 option NAV fplint TOML line count ENOSPC";
    write(p, "verdicts/clean-audit.json", json!({"p0_bugs":[],"findings":[],"defects":[],"p1_notes":[],
        "verdict_scope":markers,"evidence":markers}))?;
    let mut clean = event("sol", "verified");
    clean["task_class"] = json!(markers);
    record(p, clean)?;
    let args = ["tool","suggest","--state-dir","s","--verdicts-dir","verdicts"];
    write(p, "verdicts/audit.json", json!({"p0_bugs":["optional field missing"]}))?;
    assert_eq!(cli(p, &args, 0)?, json!({"scanned_events":1,"scanned_verdicts":2,"suggestions":[]}));
    write(p, "verdicts/audit.json", json!({"p0_bugs":["put payoff"]}))?;
    assert_eq!(cli(p, &args, 0)?["suggestions"][0]["primitive"], "option_math");
    write(p, "verdicts/audit.json", json!({"p0_bugs":["UNCONFIRMED partial bar", "BSM estimate"],
        "p1_notes":["sha256 mismatch","NAV unit drift","NAV fee sensitivity"]}))?;
    let same_source = cli(p, &args, 0)?;
    assert_eq!(same_source["suggestions"].as_array().map(Vec::len), Some(3));
    write(p, "verdicts/deep/VERDICT.JSON", json!({"findings":[{"message":"settlement currency"}]}))?;
    let mut failed = event("sol", "rework");
    failed["block_reason"] = json!("digest mismatch");
    record(p, failed)?;
    symlink("audit.json", p.join("verdicts/symlink-verdict.json"))?;
    let result = cli(p, &args, 0)?;
    assert_eq!(result["scanned_verdicts"], 3);
    assert_eq!(result["scanned_events"], 2);
    let s = result["suggestions"].as_array().ok_or("missing suggestions")?;
    assert_eq!(s.len(), 4);
    assert_eq!(s[0]["primitive"], "confirm_filter");
    assert_eq!(s[0]["action"], "bind_existing");
    assert_eq!(s[0]["binary_present"], true);
    assert_eq!(s[1]["primitive"], "fee_currency_nav");
    assert_eq!(s[1]["action"], "toolsmith_proposal");
    assert_eq!(s[1]["sources"].as_array().map(Vec::len), Some(2));
    assert_eq!(s[2]["primitive"], "hash_provenance");
    assert_eq!(s[2]["incidents"], 2);
    assert_eq!(s[2]["binary_present"], false);
    assert_eq!(s[3]["primitive"], "option_math");
    assert_eq!(s[3]["has_p0"], true);
    assert_eq!(s[3]["contract"]["requires_sha256_pin"], true);
    Ok(())
}

#[test]
fn brief_compile_has_strict_selectors_deterministic_hash_and_hard_budget() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut retired = rule("retired","L0","retired text");
    retired["status"] = json!("retired");
    registry(p, json!([
        {"id":"quant","binary":"quant","primitives":[],"domains":["trading"],"invoke_hint":"Check totals."},
        {"id":"fp","binary":"fplint","primitives":[],"domains":["RUST"],"invoke_hint":"Check invariants."}
    ]), json!([
        retired, rule("safety","L0",&"s".repeat(1200)),
        {"id":"c-rust","layer":"L2","domain":"rust","task_class":"impl","status":"active","text":"Check files."},
        rule("a-fit","L2",&"a".repeat(896)),
        rule("b-over","L2",&"x".repeat(1200)),
        {"id":"d-trade","layer":"L2","domain":"trading","status":"active","text":"Use settlement currency."},
        {"id":"terra","layer":"L3","model":"terra","status":"active","text":"Terra-only marker."},
        {"id":"pair","layer":"L3","model":"sol","coordinator":"neon","release":"v3","effort":"high","task_class":"impl","domain":"rust","status":"active","text":"Validate digest."}
    ]))?;
    fs::write(p.join("base.md"), "Run within 3 probes. Assert the expected result.")?;
    let args = ["brief","compile","--state-dir","s","--model","SOL","--domain","rust","--task-class","impl","--base-brief","base.md"];
    let scoped = ["--coordinator","NEON","--release","V3","--effort","high"];
    let full = [&args[..], &scoped].concat();
    let out = cli(p, &[&full[..], &["--max-tokens","999","--out","brief.md"]].concat(), 0)?;
    assert_eq!(out["max_tokens"], 250);
    assert_eq!(out["l2_l3_tokens"], 231);
    assert_eq!(out["included_tools"], json!(["fp"]));
    assert_eq!(out["included_rules"], json!(["safety","a-fit","c-rust","pair"]));
    assert_eq!(out["omitted_over_budget"], json!(["b-over"]));
    assert_eq!(out["budget_warning"], "OVER_TOKEN_BUDGET_CRYSTALLIZE_TO_TOOL");
    assert_eq!(out["brief_sha256"], cli(p, &full, 0)?["brief_sha256"]);
    let md = fs::read(p.join("brief.md"))?;
    assert_eq!(out["brief_sha256"], format!("{:x}", Sha256::digest(&md)));
    assert_eq!(out["compiled_markdown"].as_str().map(str::as_bytes), Some(md.as_slice()));
    for selectors in [&scoped[..0], &scoped[..4], &scoped[2..], &scoped[..2], &["--coordinator","other","--release","v3","--effort","high"]] {
        let no_pair = cli(p, &[&args[..], selectors].concat(), 0)?;
        assert_eq!(no_pair["included_rules"], json!(["safety","a-fit","c-rust"]));
    }
    let low = cli(p, &[&full[..], &["--max-tokens","5"]].concat(), 0)?;
    assert_eq!(low["included_rules"], json!(["safety","c-rust"]));
    assert_eq!(low["omitted_over_budget"], json!(["a-fit","b-over","pair"]));
    Ok(())
}

#[test]
fn compile_lint_and_path_failures_leave_output_untouched() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("s"))?;
    fs::write(p.join("base.md"), "Exploit is a lint fixture.")?;
    let args = ["brief","compile","--model","astra","--base-brief","base.md"];
    let blocked = cli(p, &[&args[..], &["--out","should-not-exist.md"]].concat(), 1)?;
    assert!(blocked["lint_findings"].as_array().ok_or("missing lint")?.iter()
        .any(|d| d["rule"] == "codex-neutral-qa-phrasing"));
    assert!(!p.join("should-not-exist.md").exists());
    cli(p, &[&args[..], &["--kind","codex-cell"]].concat(), 1)?;
    fs::write(p.join("base.md"), "Assert the invariant using a deterministic fixture.")?;
    cli(p, &args, 0)?;
    cli(p, &[&args[..], &["--kind","t3-delegate"]].concat(), 1)?;
    cli(p, &[&args[..], &["--state-dir","s","--out","s/no.md"]].concat(), 2)?;
    symlink("base.md", p.join("link.md"))?;
    cli(p, &[&args[..], &["--out","link.md"]].concat(), 2)?;
    symlink("s", p.join("redirect"))?;
    cli(p, &[&args[..], &["--out","redirect/no.md"]].concat(), 2)?;
    cli(p, &[&args[..], &["--out","s/../no.md"]].concat(), 2)?;
    cli(p, &[&args[..], &["--registry","redirect"]].concat(), 2)?;
    symlink("../base.md", p.join("s/tools.json"))?;
    cli(p, &[&args[..], &["--registry","s"]].concat(), 2)?;
    Ok(())
}

#[test]
fn audit_prioritizes_rollback_and_canary_over_repeat_rate() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    registry(p, json!([]), json!([
        {"id":"slow","layer":"L3","model":"speed","release":"v1","status":"active","text":"a","created_at":"2026-02-01"},
        {"id":"collateral","layer":"L2","model":"other","status":"active","text":"a","created_at":"2026-02-01"},
        {"id":"repeat","layer":"L2","model":"sol","effort":"high","status":"active","text":"b","added_fc":"FC-9"},
        {"id":"canary","layer":"L3","model":"sol","release":"v2","status":"active","text":"c","added_fc":"FC-9","canary_cmd":"check"},
        rule("keep","L0","d")
    ]))?;
    for (model, outcome, date, wall, fc) in [
        ("speed","verified","2026-01-01",100,None), ("speed","verified","2026-02-01",111,None),
        ("other","failed","2026-02-02",10,Some("FC-26")), ("sol","failed","2026-01-01",1,Some("FC-9")),
        ("sol","rework","2026-01-02",1,Some("FC-9")), ("sol","verified","2026-01-03",1,None)
    ] {
        record(p, json!({"project":"p","model":model,"effort":"high","role":"author","outcome":outcome,
            "ts":date,"wall_secs":wall,"failure_class":fc,"attempt_id":date,
            "eligible_failure_classes":fc.is_none().then_some(["FC-17"])}))?;
    }
    let args = ["rule","audit","--state-dir","s","--new-release","SOL:v3"];
    let legacy = cli(p, &args, 0)?;
    assert_eq!(legacy["results"][2], json!({"rule_id":"repeat","verdict":"KEEP_ACTIVE","incidents":2,
        "repeat_fc_rate_per_10_runs":null,"before_median_wall_secs":1.0,"after_median_wall_secs":null,"collateral_failure":false}));
    for date in ["2026-01-01", "2026-01-02"] {
        record(p, json!({"project":"p","model":"sol","effort":"high","role":"author","outcome":"failed",
            "ts":date,"wall_secs":1,"failure_class":"FC-9","attempt_id":date,"eligible_failure_classes":["FC-9"]}))?;
    }
    let audit = cli(p, &args, 0)?;
    let rows = audit["results"].as_array().ok_or("missing audits")?;
    assert_eq!(rows.iter().map(|r| r["verdict"].as_str()).collect::<Vec<_>>(),
        ["ROLLBACK_RULE","ROLLBACK_RULE","CRYSTALLIZE_TO_TOOL","CANARY_RETIREMENT_DUE","KEEP_ACTIVE"].map(Some));
    assert_eq!(rows[0]["before_median_wall_secs"], 100.0);
    assert_eq!(rows[0]["after_median_wall_secs"], 111.0);
    assert_eq!(rows[1]["collateral_failure"], true);
    assert_eq!(rows[2]["repeat_fc_rate_per_10_runs"], 10.0);
    assert_eq!(rows[3]["canary_holdout"], json!({"probes":3,"disable_rule":"canary","retire_if_passed":3,"canary_cmd":"check"}));
    Ok(())
}

#[test]
fn admit_checks_policy_pins_and_scratch() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let binary = p.canonicalize()?.join("tool");
    fs::write(&binary, b"fixture")?;
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755))?;
    write(p, "bad.json", json!({"version":1,"tools":{"fixture":{"path":binary,"sha256":"0".repeat(64)}}}))?;
    write(p, "good.json", json!({"version":1,"tools":{"fixture":{"path":binary,"sha256":format!("{:x}",Sha256::digest(b"fixture"))}}}))?;
    let cases: &[(&[&str], &str, Option<&str>)] = &[
        (&["step-5-preview"],"BLOCKED_UNAVAILABLE",Some("FC-17")),
        (&["muse-spark","--data-class","private"],"BLOCKED_PRIVACY",Some("FC-28")),
        (&["big-pickle","--data-class","public","--role","author","--free-qa-headroom","1"],"BLOCKED_QUOTA",Some("FC-30")),
        (&["sol","--active-slots","6"],"RATE_LIMITED",Some("FC-21")),
        (&["terra","--effort","high"],"BOUNDARY_VIOLATION",Some("FC-31")),
        (&["sol","--depth","2"],"BOUNDARY_VIOLATION",None),
        (&["sol","--pins","bad.json","--tools","fixture"],"BLOCKED_ENVIRONMENT",Some("FC-14")),
        (&["sol","--scratch-dir","missing"],"BLOCKED_ENVIRONMENT",Some("FC-25"))
    ];
    for (flags, reason, fc) in cases {
        let got = cli(p, &[&["admit","--model"][..], flags].concat(), 1)?;
        assert_eq!(got["admitted"], false);
        assert_eq!(got["block_reason"], *reason);
        assert!(got["checks"].as_array().ok_or("missing checks")?.iter()
            .any(|check| check["ok"] == false && check["failure_class"].as_str() == *fc));
    }
    let ok = cli(p, &["admit","--model","terra","--effort","max","--depth","1","--pins","good.json",
        "--tools","fixture","--scratch-dir","."], 0)?;
    assert_eq!(ok["admitted"], true);
    assert_eq!(ok["block_reason"], Value::Null);
    Ok(())
}

#[test]
fn inbox_is_idempotent_and_aggregates_distinct_incidents() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    registry(p, json!([{"id":"fp","binary":"sh","primitives":["rust_fp_lint"],"domains":[],
        "invoke_hint":"Run the lint."}]), json!([]))?;
    cli(p, &["inbox","register","--state-dir","s","--thread-id","thr","--environment-id","env"], 0)?;
    let common = ["inbox","emit","--state-dir","s","--project","p","--model","sol","--effort","high",
        "--role","author","--coordinator","neon"];
    let emit = |args: &[&str], code| cli(p, &[&common[..],args].concat(), code);
    let clean = emit(&["--outcome","verified","--incident-id","clean"], 0)?;
    assert_eq!(clean["should_notify"], false);
    let first_args = ["--outcome","rework","--incident-id","one","--failure-class","FC-9","--summary","clippy\n\tfailed","--record-ledger"];
    let first = emit(&first_args, 0)?;
    assert_eq!(first["recorded_ledger"], true);
    assert_eq!(first["should_notify"], false);
    assert_eq!(emit(&first_args, 0)?, first);
    let repeat = emit(&["--outcome","rework","--incident-id","two","--failure-class","FC-9"], 0)?;
    assert_eq!(repeat["should_notify"], true);
    assert_eq!(repeat["notify_thread"], "thr");
    assert_eq!(repeat["notify_environment"], "env");
    let novel = emit(&["--outcome","verified","--incident-id","novel","--novel"], 0)?;
    assert_eq!(novel["should_notify"], true);
    let fc8 = emit(&["--outcome","rework","--incident-id","filter","--failure-class","FC-8"], 0)?;
    assert_eq!(fc8["should_notify"], true);
    emit(&["--outcome","verified","--incident-id","../invalid"], 2)?;
    let list = ["inbox","list","--state-dir","s"];
    let queued = cli(p, &list, 0)?;
    assert_eq!(queued["pending_count"], 5);
    assert_eq!(queued["incidents"][3]["summary"], "clippy failed");
    let drain = ["inbox","drain","--state-dir","s"];
    let preview = cli(p, &drain, 0)?;
    assert_eq!(preview["drained"], false);
    assert_eq!(preview["tool_suggestions"][0]["primitive"], "rust_fp_lint");
    assert_eq!(preview["tool_suggestions"][0]["incidents"], 1);
    assert_eq!(preview["by_pair"][0]["incidents"], 5);
    assert_eq!(preview["by_failure_class"][1], json!({"failure_class":"FC-9","incidents":2}));
    assert_eq!(cli(p, &list, 0)?, queued);
    let drained = cli(p, &[&drain[..], &["--apply"]].concat(), 0)?;
    assert_eq!(drained["drained"], true);
    assert!(p.join("s/inbox/processed/one.json").is_file());
    emit(&first_args, 0)?;
    assert_eq!(cli(p, &list, 0)?["pending_count"], 0);
    assert_eq!(fs::read_to_string(p.join("s/events.jsonl"))?.lines().count(), 1);
    symlink("../processed/one.json",p.join("s/inbox/pending/link.json"))?;
    cli(p, &list, 2)?;
    cli(p, &[&drain[..], &["--apply"]].concat(), 2)?;
    Ok(())
}

#[test]
fn astra_qa_regressions_qa1_through_qa6() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    // QA-1: incomplete pin args must fail closed; QA-2: Terra requires explicit --effort max.
    cli(p, &["admit","--model","sol","--tools","nonexistent"], 2)?;
    assert_eq!(cli(p, &["admit","--model","sol","--pins","missing.json"], 1)?["block_reason"], "BLOCKED_ENVIRONMENT");
    assert_eq!(cli(p, &["admit","--model","gpt-6.1-terra"], 1)?["block_reason"], "BOUNDARY_VIOLATION");
    // QA-3: L2 rule with model selector must not leak to another model.
    registry(p, json!([]), json!([
        {"id":"l2-terra","layer":"L2","model":"terra","status":"active","text":"Terra only"},
        {"id":"dedup","layer":"L3","model":"sol","status":"active","added_fc":"FC-9","text":"Dedup"},
        {"id":"pair","layer":"L3","coordinator":"neon","model":"sol","status":"active","created_at":"2026-12-01","text":"Pair"}
    ]))?;
    let comp = cli(p, &["brief","compile","--model","sol","--registry","s/registry"], 0)?;
    assert!(!comp["compiled_markdown"].as_str().ok_or("md")?.contains("Terra only"));
    // QA-4: duplicate (attempt_id, incident_id) stays 1 incident; QA-5: other coordinator ignores collateral.
    for (coord, att, inc, fc, ts) in [
        ("neon","a1","i1","FC-9","2026-11-30"),
        ("neon","a1","i1","FC-9","2026-11-30"),
        ("astra","a2","i2","FC-26","2026-12-02"),
    ] {
        let mut row = event("sol", "rework");
        row["coordinator"] = json!(coord);
        row["attempt_id"] = json!(att);
        row["incident_id"] = json!(inc);
        row["failure_class"] = json!(fc);
        row["ts"] = json!(ts);
        record(p, row)?;
    }
    let audit = cli(p, &["rule","audit","--state-dir","s"], 0)?;
    let rows = audit["results"].as_array().ok_or("audit rows")?;
    assert_eq!((rows[1]["incidents"].as_u64(), rows[1]["verdict"].as_str()), (Some(1), Some("KEEP_ACTIVE")));
    assert_eq!((rows[2]["collateral_failure"].as_bool(), rows[2]["verdict"].as_str()), (Some(false), Some("KEEP_ACTIVE")));
    // QA-6: cross-project incident_id collision fails closed instead of swallowing B; colon thread IDs allowed.
    cli(p, &["inbox","register","--state-dir","s","--thread-id","mcp:1234-abcd"], 0)?;
    cli(p, &["inbox","emit","--state-dir","s","--project","A","--model","sol","--effort","high","--role","author","--outcome","verified","--incident-id","run-1","--record-ledger"], 0)?;
    cli(p, &["inbox","emit","--state-dir","s","--project","B","--model","sol","--effort","high","--role","author","--outcome","blocked","--incident-id","run-1","--record-ledger"], 2)?;
    Ok(())
}

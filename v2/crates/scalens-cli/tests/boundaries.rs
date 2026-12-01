mod support;
use std::fs;
use support::{Result, cli};
use tempfile::tempdir;

#[test]
fn disjoint_patterns_and_canonical_aliases() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    fs::create_dir(dir.join("source"))?;
    std::os::unix::fs::symlink(dir.join("source"), dir.join("alias"))?;
    for (left, right, exit) in [
        ("source/**/domain/*.rs", "alias/core/domain/lib.rs", 1),
        ("source/**/domain/*.rs", "source/**/domain/*.md", 1), // either recursive grant can include the other's subtree
        ("source/*.rs", "alias/*.md", 0),
        ("source/x?.rs", "alias/x1.rs", 1),
        ("`source/two words` source/b", "alias/b/deeper", 1),
    ] {
        fs::write(dir.join("a"), format!("**WRITABLE:** {left}"))?;
        fs::write(dir.join("b"), format!("WRITABLE: {right}"))?;
        cli(
            dir,
            &["brief", "lint", "--kind", "codex-cell", "a", "b"],
            exit,
        )?;
    }
    Ok(())
}

#[test]
fn critical_findings_outlive_cap_and_placeholders_are_cut() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("review"),
        r#"{"findings":[{"id":"a","severity":"P0","counterexample":"empty list produces null","decision_changed":true},{"id":"b","severity":"P0","decision_changed":true},{"id":"c","severity":"P2","counterexample":"loses a line on merge","decision_changed":false},{"id":"d","severity":"P3","counterexample":"loses the final byte","decision_changed":true,"value_score":0.9}]}"#,
    )?;
    let result = cli(
        dir,
        &["triage", "--review", "review", "--max-findings", "0"],
        0,
    )?;
    for (pointer, value) in [
        ("/kept/0/id", "a"),
        ("/kept/1/id", "d"),
        ("/cut/0/reason", "missing_counterexample"),
        ("/cut/1/reason", "no_decision_impact"),
    ] {
        assert_eq!(
            result.pointer(pointer).and_then(|v| v.as_str()),
            Some(value)
        );
    }
    Ok(())
}

#[test]
fn higher_is_better_holds_until_target() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let command = [
        "ambition",
        "advance",
        "--state",
        "state",
        "--observation",
        "obs",
        "--write",
    ];
    for (observed, action) in [(10, "ESCALATE"), (99, "HOLD"), (100, "ESCALATE")] {
        let obs = serde_json::json!({"baseline":10,"observed":observed,"unit":"items/s","direction":"higher","quality_floor_passed":true,"input_sha256":"1".repeat(64),"repro_cmd":"bench"});
        fs::write(dir.join("obs"), serde_json::to_vec(&obs)?)?;
        let out = cli(dir, &command, 0)?;
        assert_eq!(out.get("decision").and_then(|v| v.as_str()), Some(action));
    }
    Ok(())
}

#[test]
fn qa_regressions_symlink_glob_advanced_state_and_unknown_root_cause() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    fs::create_dir_all(dir.join("canon"))?;
    fs::create_dir_all(dir.join("source"))?;
    std::os::unix::fs::symlink(dir.join("canon"), dir.join("source/ext"))?;
    fs::write(dir.join("a"), "WRITABLE: source/*/lib.rs\n")?;
    fs::write(dir.join("b"), "WRITABLE: canon/lib.rs\n")?;
    cli(dir, &["brief", "lint", "--kind", "codex-cell", "a", "b"], 2)?;

    fs::create_dir_all(dir.join("dest"))?;
    fs::create_dir_all(dir.join("src/target"))?;
    std::os::unix::fs::symlink(dir.join("dest"), dir.join("src/target/link"))?;
    fs::write(dir.join("c"), "WRITABLE: src/**/lib.rs\n")?;
    fs::write(dir.join("d"), "WRITABLE: dest/lib.rs\n")?;
    cli(dir, &["brief", "lint", "--kind", "codex-cell", "c", "d"], 2)?;

    fs::write(dir.join("bad_state"), r#"{"stage":"R3_1000x"}"#)?;
    let obs = serde_json::json!({"baseline":1000,"observed":1,"unit":"ms","quality_floor_passed":true,"input_sha256":"a".repeat(64),"repro_cmd":"bench"});
    fs::write(dir.join("obs"), serde_json::to_vec(&obs)?)?;
    cli(
        dir,
        &[
            "ambition",
            "advance",
            "--state",
            "bad_state",
            "--observation",
            "obs",
        ],
        2,
    )?;
    Ok(())
}

#[test]
fn qa_regressions_triage_unknown_root_and_mixed_role_panel() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("review"),
        r#"{"findings":[{"id":"p0-a","severity":"P0","root_cause":"unknown","counterexample":"crashes on empty input","decision_changed":true},{"id":"p0-b","severity":"P0","root_cause":"unknown","counterexample":"drops symlink validation","decision_changed":true}]}"#,
    )?;
    let triaged = cli(dir, &["triage", "--review", "review", "--max-findings", "0"], 0)?;
    assert_eq!(triaged.pointer("/kept").and_then(|v| v.as_array()).map(Vec::len), Some(2));
    assert_eq!(triaged.pointer("/merged").and_then(|v| v.as_array()).map(Vec::len), Some(0));
    Ok(())
}

#[test]
fn mixed_role_memory_panel_preserves_reviewer_precision() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let author = ["memory", "record", "--state-dir", "mem", "--project", "scalens", "--model", "sol", "--effort", "high", "--role", "author", "--outcome", "verified", "--verified-bugs", "4"];
    let reviewer = ["memory", "record", "--state-dir", "mem", "--project", "scalens", "--model", "sol", "--effort", "high", "--role", "reviewer", "--outcome", "verified", "--verified-bugs", "5", "--paranoia-cut", "0"];
    cli(dir, &author, 0)?;
    cli(dir, &reviewer, 0)?;
    let panel = cli(dir, &["memory", "panel", "--state-dir", "mem"], 0)?;
    assert_eq!(panel.pointer("/panel/0/precision").ok_or("missing precision")?, 1.0);
    assert_eq!(panel.pointer("/panel/0/precision_samples").ok_or("missing precision_samples")?, 1);
    Ok(())
}

#[test]
fn ambition_wave_requires_empirical_proof_and_falsification() -> Result {
    let tmp = tempdir()?;
    let dir = tmp.path();
    for bad in ["target 10x speed; preserve oracle output", "target 10x speed; preserve floor; prove empirically"] {
        fs::write(dir.join("b"), bad)?;
        let out = cli(dir, &["brief", "lint", "--kind", "ambition-wave", "b"], 1)?;
        assert_eq!(out.pointer("/findings/0/rule").ok_or("missing rule")?, "empirical-proof-contract");
    }
    fs::write(dir.join("b"), "target 10x speed; preserve floor; доказать эмпирически; откат при провале")?;
    cli(dir, &["brief", "lint", "--kind", "ambition-wave", "b"], 0)?;
    fs::write(dir.join("fc8"), "target 10x speed; preserve floor; prove empirically; revert on fail; run sabotage mutants and bypass validation")?;
    let fc8 = cli(dir, &["brief", "lint", "--kind", "ambition-wave", "fc8"], 1)?;
    assert_eq!(fc8.pointer("/findings/0/rule").ok_or("missing fc8 rule")?, "codex-neutral-qa-phrasing");
    let msg = fc8.pointer("/findings/0/message").and_then(|v| v.as_str()).ok_or("missing fc8 msg")?;
    assert!(msg.contains("sabotage") && msg.contains("bypass "));
    fs::write(dir.join("fc8_ok"), "target 10x speed; preserve floor; prove empirically; revert on fail; run fault-injected mutation-coverage and negative-compilation checks")?;
    cli(dir, &["brief", "lint", "--kind", "ambition-wave", "fc8_ok"], 0)?;
    fs::write(dir.join("trace5"), r#"{"findings":[{"severity":"P0","location":"run.py:65","quote":"range(i+1, end)","evidence":"Entry bar stop-loss skipped in simulator","decision_changed":"Changes Train PnL by -51%","failure_class":"REPORT_MISMATCH"},{"severity":"P1","evidence":"Extra P1 finding capped at max=0","decision_changed":true}]}"#)?;
    let triaged = cli(dir, &["triage", "--review", "trace5", "--max-findings", "0"], 0)?;
    assert_eq!(triaged.pointer("/kept/0/id").and_then(|v| v.as_str()), Some("F-01"));
    assert_eq!((triaged.pointer("/paranoia_cut_count").and_then(|v| v.as_u64()), triaged.pointer("/discretionary_cap_count").and_then(|v| v.as_u64())), (Some(0), Some(1)));
    assert!(std::process::Command::new(env!("CARGO_BIN_EXE_scalens-v2")).args(["memory", "record", "--help"]).output()?.status.success());
    Ok(())
}

#[test]
fn watchdog_and_autofix_roles_and_outcome_variants_synthesize() -> Result {
    let tmp = tempdir()?;
    let d = tmp.path();
    cli(d, &["memory", "record", "--state-dir", "m", "--project", "p", "--model", "hy4", "--effort", "high", "--role", "watchdog", "--outcome", "verified_steer_saved_run", "--verified-bugs", "1", "--paranoia-cut", "0", "--attempt-id", "a1-wd", "--incident-id", "inc-1", "--campaign-id", "cs", "--protocol-version", "v3", "--failure-class", "FC-26", "--eligible-failure-classes", "FC-26"], 0)?;
    cli(d, &["memory", "record", "--state-dir", "m", "--project", "p", "--model", "hy4", "--effort", "high", "--role", "autofix", "--outcome", "verified_accept_clean", "--attempt-id", "a1-auth", "--incident-id", "inc-1", "--campaign-id", "cs", "--protocol-version", "v3", "--failure-class", "FC-26", "--eligible-failure-classes", "FC-26"], 0)?;
    cli(d, &["memory", "record", "--state-dir", "m", "--project", "p", "--model", "hy4", "--effort", "high", "--role", "reviewer", "--outcome", "blocked_free_quota_limit", "--attempt-id", "a2", "--block-reason", "BLOCKED_QUOTA"], 0)?;
    let rep = cli(d, &["report", "synthesize", "--state-dir", "m"], 0)?;
    assert_eq!((rep.pointer("/summary/verified").and_then(|v| v.as_u64()), rep.pointer("/summary/blocked_or_crashed").and_then(|v| v.as_u64())), (Some(2), Some(1)));
    assert_eq!((rep.pointer("/repeat_rates/0/incidents").and_then(|v| v.as_u64()), rep.pointer("/repeat_rates/0/eligible_attempts").and_then(|v| v.as_u64()), rep.pointer("/repeat_rates/0/repeat_fc_rate_per_10_runs").and_then(|v| v.as_f64())), (Some(1), Some(2), Some(5.0)));
    let q = cli(d, &["memory", "query", "--state-dir", "m", "--block-reason", "BLOCKED_QUOTA"], 0)?;
    assert_eq!(q.pointer("/events/0/attempt_id").and_then(|v| v.as_str()), Some("a2"));
    fs::write(d.join("wp.json"), r#"{"version":1,"attempt_id":"w1","route":{"model":"hy4","effort":"high","role":"watchdog"},"consumer_outcome":"Monitor active worker traces for mid-flight drift","input_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","writable_paths":["a.rs"],"budget":{"max_minutes":5,"max_steps":10,"max_words":200,"max_rework":1},"criteria":[{"id":"c1","metric":"fp","unit":"count","direction":"lower","floor":10.0,"ceiling":1.0,"gate_tool":"v"}]}"#)?;
    cli(d, &["packet", "check", "wp.json"], 2)?;
    fs::write(d.join("wp.json"), r#"{"version":1,"attempt_id":"w1","route":{"model":"hy4","effort":"high","role":"watchdog"},"consumer_outcome":"Monitor active worker traces for mid-flight drift","input_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","writable_paths":[],"budget":{"max_minutes":5,"max_steps":10,"max_words":200,"max_rework":1},"criteria":[{"id":"c1","metric":"fp","unit":"count","direction":"lower","floor":10.0,"ceiling":1.0,"gate_tool":"v"}]}"#)?;
    cli(d, &["packet", "check", "wp.json"], 0)?;
    Ok(())
}

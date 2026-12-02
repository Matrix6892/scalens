mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, os::unix::fs::symlink, path::Path, process::Command};
use support::{Result, cli};

const COVERAGE: &[&str] = &["report", "coverage", "--state-dir", "state"];

fn ledger(dir: &Path, rows: &[Value]) -> Result {
    fs::create_dir(dir.join("state"))?;
    let mut file = fs::File::create(dir.join("state/events.jsonl"))?;
    for row in rows {
        let mut event = json!({
            "project": "alpha", "model": "worker", "effort": "high",
            "role": "author", "outcome": "verified"
        });
        event
            .as_object_mut()
            .ok_or("expected base object")?
            .extend(row.as_object().ok_or("expected event object")?.clone());
        writeln!(file, "{event}")?;
    }
    Ok(())
}

fn report(dir: &Path, extra: &[&str], expected: i32) -> Result<std::process::Output> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(dir)
        .args(COVERAGE)
        .args(extra)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out)
}

#[test]
fn empty_and_missing_ledgers_report_zero_rows() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let missing = cli(p, COVERAGE, 0)?;
    assert!(!p.join("state").exists());
    ledger(p, &[])?;
    assert_eq!(cli(p, COVERAGE, 0)?, missing);
    assert_eq!(missing["rows"], 0);
    assert_eq!(
        missing["ledger_path"],
        json!(p.canonicalize()?.join("state/events.jsonl"))
    );
    for key in ["eligible_by_fc", "unknown_by_fc", "fc_families"] {
        assert_eq!(missing[key], json!([]));
    }
    Ok(())
}

#[test]
fn field_coverage_requires_populated_values_and_counts_blocked_outcomes() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(
        p,
        &[
            json!({
                "outcome": "blocked_policy", "ts": "2026-12-01", "coordinator": "root", "attempt_id": "a",
                "activated_gates": [" ", "test"], "eligible_failure_classes": ["FC-1", ""],
                "incident_id": "incident", "task_class": "qa", "block_reason": "policy", "wall_secs": 0
            }),
            json!({
                "outcome": "blocked", "ts": " ", "coordinator": "\t", "attempt_id": " ",
                "activated_gates": [], "eligible_failure_classes": [], "incident_id": " ",
                "task_class": "", "block_reason": "\n", "failure_class": " ", "wall_secs": null
            }),
            json!({
                "outcome": "blockedness", "ts": "now", "coordinator": "root", "attempt_id": "b",
                "activated_gates": ["test"], "eligible_failure_classes": [" ", "\t"], "block_reason": "note"
            }),
            json!({
                "ts": "now", "coordinator": "root", "attempt_id": "c",
                "activated_gates": [" "], "eligible_failure_classes": ["FC-1"]
            }),
            json!({
                "ts": null, "coordinator": "root", "attempt_id": "d",
                "activated_gates": ["test"], "eligible_failure_classes": ["FC-1"]
            }),
            json!({
                "ts": "now", "coordinator": null, "attempt_id": "e",
                "activated_gates": ["test"], "eligible_failure_classes": ["FC-1"]
            }),
            json!({
                "ts": "now", "coordinator": "root", "attempt_id": " ",
                "activated_gates": ["test"], "eligible_failure_classes": ["FC-1"], "failure_class": "FC-1"
            }),
        ],
    )?;
    let got = cli(p, COVERAGE, 0)?;
    assert_eq!(got["rows"], 7);
    assert_eq!(
        got["fields"],
        json!({
            "ts": 5, "coordinator": 5, "attempt_id": 5, "incident_id": 1, "task_class": 1,
            "activated_gates": 5, "eligible_failure_classes": 5, "block_reason": 2, "failure_class": 1,
            "wall_secs": 1, "complete_attribution": 1
        })
    );
    assert_eq!(
        got["blocked"],
        json!({
            "total_blocked_outcomes": 2, "with_block_reason": 1, "missing_block_reason": 1
        })
    );
    assert_eq!(
        got["eligible_by_fc"],
        json!([{
            "failure_class": "FC-1", "incidents_total": 1, "eligible_attempts": 4,
            "eligible_incidents": 0, "repeat_fc_rate_per_10_runs": 0.0
        }])
    );
    Ok(())
}

#[test]
fn explicit_attempts_and_unknown_incidents_have_separate_project_scoped_counts() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(
        p,
        &[
            json!({"attempt_id": "run-1", "failure_class": "FC-2", "eligible_failure_classes": ["FC-2", "FC-2", "FC-9"]}),
            json!({"attempt_id": "run-1", "failure_class": "FC-2", "eligible_failure_classes": ["FC-2"]}),
            json!({"project": "beta", "attempt_id": "run-1", "failure_class": "FC-2", "eligible_failure_classes": ["FC-2"]}),
            json!({"attempt_id":"run-1", "failure_class": "FC-2", "eligible_failure_classes": []}),
            json!({"attempt_id":"run-1", "failure_class": "FC-3", "eligible_failure_classes": ["FC-2"]}),
            json!({"incident_id":"x", "failure_class": "FC-3", "eligible_failure_classes": ["FC-3"]}),
            json!({"incident_id":"x", "failure_class": "FC-3"}),
            json!({"incident_id":" \t", "failure_class": "FC-3"}),
            json!({"failure_class": "FC-3"}),
        ],
    )?;
    let got = cli(p, COVERAGE, 0)?;
    assert_eq!(
        got["eligible_by_fc"],
        json!([
            {"failure_class": "FC-2", "incidents_total": 2, "eligible_attempts": 2, "eligible_incidents": 2, "repeat_fc_rate_per_10_runs": 10.0},
            {"failure_class": "FC-3", "incidents_total": 4, "eligible_attempts": 0, "eligible_incidents": 0, "repeat_fc_rate_per_10_runs": null},
            {"failure_class": "FC-9", "incidents_total": 0, "eligible_attempts": 1, "eligible_incidents": 0, "repeat_fc_rate_per_10_runs": 0.0},
        ])
    );
    assert_eq!(
        got["unknown_by_fc"],
        json!([
            {"failure_class": "FC-2", "rows_missing_eligibility": 1, "unattributed_incidents": 0},
            {"failure_class": "FC-3", "rows_missing_eligibility": 5, "unattributed_incidents": 4},
        ])
    );
    let beta = cli(p, &[COVERAGE, &["--project", "beta"]].concat(), 0)?;
    assert_eq!(beta["rows"], 1);
    assert_eq!(beta["eligible_by_fc"][0]["eligible_attempts"], 1);
    assert_eq!(beta["unknown_by_fc"], json!([]));
    Ok(())
}

#[test]
fn synthesize_matches_coverage_and_keeps_campaign_protocol_strata() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(p, &[
        json!({"attempt_id":"1","incident_id":"hit","failure_class":"FC-9","eligible_failure_classes":["FC-9"]}),
        json!({"project":"beta","attempt_id":"1","eligible_failure_classes":["FC-9"]}),
        json!({"incident_id":"unattributed","failure_class":"FC-9","eligible_failure_classes":["FC-9"]}),
        json!({"campaign_id":"pilot","protocol_version":"v1","attempt_id":"1","eligible_failure_classes":["FC-9"]}),
        json!({"campaign_id":"pilot","protocol_version":"v2","attempt_id":"1","incident_id":"hit","failure_class":"FC-9","eligible_failure_classes":["FC-9"]}),
    ])?;
    let rates = cli(p, &["report", "synthesize", "--state-dir", "state"], 0)?;
    assert_eq!(rates["repeat_rates"], json!([
        {"campaign_id":"default","protocol_version":"unversioned","failure_class":"FC-9","incidents":1,"eligible_attempts":2,"repeat_fc_rate_per_10_runs":5.0},
        {"campaign_id":"pilot","protocol_version":"v1","failure_class":"FC-9","incidents":0,"eligible_attempts":1,"repeat_fc_rate_per_10_runs":0.0},
        {"campaign_id":"pilot","protocol_version":"v2","failure_class":"FC-9","incidents":1,"eligible_attempts":1,"repeat_fc_rate_per_10_runs":10.0},
    ]));
    assert_eq!(cli(p, COVERAGE, 0)?["eligible_by_fc"][0]["repeat_fc_rate_per_10_runs"], 5.0);
    Ok(())
}

#[test]
fn family_counts_union_the_two_known_fc4_labels_and_preserve_raw_pairs() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(
        p,
        &[
            json!({
                "model": "opencode-go/deepseek-v4.1-flash", "attempt_id": "a", "incident_id": "same",
                "failure_class": "FC-4", "eligible_failure_classes": ["FC-4-silent-clean"]
            }),
            json!({
                "model": "opencode-go/deepseek-v4.1-flash", "role": "reviewer", "attempt_id": "a",
                "incident_id": "same", "failure_class": "FC-4-silent-clean", "eligible_failure_classes": ["FC-4"]
            }),
            json!({"model": "deepseek-v4.1-flash", "attempt_id": "b", "failure_class": "FC-4-other"}),
            json!({"model": "deepseek-v4.1-flash", "attempt_id": "c", "eligible_failure_classes": ["FC-4", "FC-4-silent-clean"]}),
        ],
    )?;
    let got = cli(p, COVERAGE, 0)?;
    assert_eq!(
        got["fc_families"],
        json!([
            {
                "family": "FC-4", "raw_labels": ["FC-4", "FC-4-silent-clean"], "incidents_total": 1,
                "eligible_attempts": 2, "eligible_incidents": 1, "repeat_fc_rate_per_10_runs": 5.0, "unattributed_incidents": 0
            },
            {
                "family": "FC-4-other", "raw_labels": ["FC-4-other"], "incidents_total": 1,
                "eligible_attempts": 0, "eligible_incidents": 0, "repeat_fc_rate_per_10_runs": null, "unattributed_incidents": 1
            },
        ])
    );
    for (index, label) in ["FC-4", "FC-4-other", "FC-4-silent-clean"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(got["eligible_by_fc"][index]["failure_class"], label);
        assert_eq!(got["eligible_by_fc"][index]["eligible_incidents"], 0);
        assert_eq!(got["unknown_by_fc"][index]["failure_class"], label);
    }
    assert_eq!(
        got["route_fragmentation"],
        json!({
            "raw_model_role_pairs": 3, "raw_model_effort_routes": 2,
            "raw_model_fc_pairs": 4, "provider_qualified_models": 1
        })
    );
    Ok(())
}

#[test]
fn markdown_and_report_destinations_use_existing_guards() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(p, &[json!({"failure_class": "FC|unknown"})])?;
    let markdown = report(p, &["--format", "md"], 0)?.stdout;
    let text = std::str::from_utf8(&markdown)?;
    assert!(text.contains("# Scalens telemetry coverage\n\nRows: 1"));
    assert!(text.contains("| FC\\|unknown | 1 | 0 | 0 | — |"));
    let out = report(p, &["--format", "md", "--out", "coverage.md"], 0)?;
    assert!(out.stdout.is_empty());
    assert_eq!(fs::read(p.join("coverage.md"))?, markdown);
    symlink("coverage.md", p.join("alias"))?;
    for (args, error) in [
        (
            ["--out", "state/new.json"],
            "refusing to write report inside --state-dir",
        ),
        (["--out", "alias"], "refusing symlink"),
        (["--format", "csv"], "expected --format json or md"),
    ] {
        let out = report(p, &args, 2)?;
        assert!(std::str::from_utf8(&out.stderr)?.contains(error));
        assert!(out.stdout.is_empty());
    }
    assert!(!p.join("state/new.json").exists());
    assert_eq!(fs::read(p.join("coverage.md"))?, markdown);
    Ok(())
}

#[test]
fn synthesize_keeps_empty_ledger_json_bytes() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(p)
        .args(["report", "synthesize", "--state-dir", "state", "--json"])
        .output()?;
    assert_eq!(out.status.code(), Some(0));
    let path = serde_json::to_string(&p.canonicalize()?.join("state/events.jsonl"))?;
    let expected = format!(
        concat!(
            "{{\"failure_promotions\":[],\"has_attributed_pairs\":false,\"ledger_path\":{},",
            "\"model_matrix\":[],\"pair_matrix\":[],\"repeat_rates\":[],",
            "\"summary\":{{\"blocked_or_crashed\":0,\"honest_falsified\":0,\"models\":[],\"projects\":[],",
            "\"total_events\":0,\"verified\":0}},\"task_class_routing\":[]}}\n"
        ),
        path
    );
    assert_eq!(out.stdout, expected.as_bytes());
    Ok(())
}

#[test]
fn synthesize_keeps_empty_ledger_markdown_bytes() -> Result {
    let tmp = tempfile::tempdir()?;
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(tmp.path())
        .args([
            "report",
            "synthesize",
            "--state-dir",
            "state",
            "--format",
            "md",
        ])
        .output()?;
    assert_eq!(out.status.code(), Some(0));
    // Golden SHA-256 from report synthesize at 0448289.
    assert_eq!(
        format!("{:x}", Sha256::digest(&out.stdout)),
        "d7a8f1d3e7084782a49fe9d13bf2fd5ffb6e693837cf476cbfd48bb24f156418"
    );
    Ok(())
}

#[test]
fn coverage_rejects_symlink_ledger_and_preserves_its_target() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("state"))?;
    fs::write(p.join("outside.jsonl"), b"")?;
    symlink("../outside.jsonl", p.join("state/events.jsonl"))?;
    let out = report(p, &[], 2)?;
    assert!(std::str::from_utf8(&out.stderr)?.contains("refusing symlink"));
    assert!(out.stdout.is_empty());
    assert!(fs::read(p.join("outside.jsonl"))?.is_empty());
    Ok(())
}

#[test]
fn mixed_eligibility_rows_partition_incidents_cleanly_w1_01() -> Result {
    let tmp = tempfile::tempdir()?;
    let p = tmp.path();
    ledger(
        p,
        &[
            json!({"outcome": "failed", "attempt_id": "att-1", "incident_id": "inc-1", "failure_class": "FC-7", "eligible_failure_classes": ["FC-7"]}),
            json!({"outcome": "failed", "attempt_id": "att-1", "incident_id": "inc-1", "failure_class": "FC-7", "eligible_failure_classes": []}),
        ],
    )?;
    let v = cli(p, COVERAGE, 0)?;
    assert_eq!(v["fc_families"][0]["incidents_total"], 1);
    assert_eq!(v["fc_families"][0]["eligible_incidents"], 1);
    assert_eq!(v["fc_families"][0]["unattributed_incidents"], 0);
    assert_eq!(v["unknown_by_fc"][0]["rows_missing_eligibility"], 1);
    assert_eq!(v["unknown_by_fc"][0]["unattributed_incidents"], 0);
    Ok(())
}

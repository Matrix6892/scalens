//! Command-line contracts for Root-verified review records and their scorecard.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn run(state: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning"])
        .args(args)
        .arg("--state-root")
        .arg(state)
        .output()
        .expect("run scalens")
}

fn record(state: &Path, input: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "review-record", "--file"])
        .arg(input)
        .arg("--state-root")
        .arg(state)
        .output()
        .expect("record review")
}

fn fixture(id: &str) -> Value {
    json!({
        "schema": "scalens-review-v1",
        "review_id": id,
        "date": "2026-09-24",
        "subject": "test diff",
        "ground_truth": "root_verified",
        "truth_findings": ["F1", "F2"],
        "reviewers": [{
            "family": "luna", "model": "gpt-6-luna", "effort": "max",
            "harness": "codex-cli", "minutes": 9.0,
            "cost_note": null,
            "findings": [
                {"id": "L1", "matches": "F1", "verdict": "confirmed"},
                {"id": "L2", "matches": null, "verdict": "false"},
                {"id": "L3", "matches": null, "verdict": "plausible"}
            ]
        }]
    })
}

fn write(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn error_contains(output: &Output, field: &str) {
    assert!(
        !output.status.success(),
        "unexpected success: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(field), "missing {field} in: {stderr}");
}

type InvalidCase = (&'static str, Box<dyn Fn(&mut Value)>);

#[test]
fn record_replay_and_conflict_keep_first_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let input = dir.path().join("input.json");
    write(&input, &fixture("p4-t3code-v3"));
    let original = fs::read(&input).unwrap();
    let first = record(&state, &input);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("stored"));
    let saved = state.join("reviews/p4-t3code-v3.json");
    assert_eq!(fs::read(&saved).unwrap(), original);

    let replay = record(&state, &input);
    assert!(replay.status.success());
    assert!(String::from_utf8_lossy(&replay.stdout).contains("unchanged"));

    let mut changed = fixture("p4-t3code-v3");
    changed["subject"] = json!("changed diff");
    write(&input, &changed);
    let conflict = record(&state, &input);
    error_contains(&conflict, "review_id");
    assert_eq!(conflict.status.code(), Some(1));
    assert_eq!(fs::read(&saved).unwrap(), original);
}

#[test]
fn validation_names_each_invalid_field() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let input = dir.path().join("input.json");
    let mut cases: Vec<InvalidCase> = vec![
        ("schema", Box::new(|v| v["schema"] = json!("bad"))),
        ("schema", Box::new(|v| v["schema"] = json!(1))),
        ("review_id", Box::new(|v| v["review_id"] = json!("Bad/id"))),
        ("review_id", Box::new(|v| v["review_id"] = json!("Bad"))),
        ("review_id", Box::new(|v| v["review_id"] = json!("aA"))),
        (
            "review_id",
            Box::new(|v| v["review_id"] = json!("x".repeat(81))),
        ),
        ("date", Box::new(|v| v["date"] = json!("2026-02-30"))),
        ("date", Box::new(|v| v["date"] = json!(" 026-09-24"))),
        ("date", Box::new(|v| v["date"] = json!("+026-09-24"))),
        ("date", Box::new(|v| v["date"] = json!("2026-9-04"))),
        (
            "subject",
            Box::new(|v| v["subject"] = json!("x".repeat(201))),
        ),
        (
            "ground_truth",
            Box::new(|v| v["ground_truth"] = json!("unverified")),
        ),
        (
            "truth_findings",
            Box::new(|v| v["truth_findings"] = json!(["F1", "F1"])),
        ),
        (
            "truth_findings",
            Box::new(|v| v["truth_findings"] = json!(["F1", ""])),
        ),
        ("reviewers", Box::new(|v| v["reviewers"] = json!([]))),
        (
            "family",
            Box::new(|v| v["reviewers"][0]["family"] = json!("not-a-family")),
        ),
        (
            "model",
            Box::new(|v| v["reviewers"][0]["model"] = json!(" ")),
        ),
        (
            "effort",
            Box::new(|v| v["reviewers"][0]["effort"] = json!("extreme")),
        ),
        (
            "harness",
            Box::new(|v| v["reviewers"][0]["harness"] = json!("other")),
        ),
        (
            "minutes",
            Box::new(|v| v["reviewers"][0]["minutes"] = json!(-1.0)),
        ),
        (
            "minutes",
            Box::new(|v| v["reviewers"][0]["minutes"] = json!("nine")),
        ),
        (
            "cost_note",
            Box::new(|v| v["reviewers"][0]["cost_note"] = json!("x".repeat(201))),
        ),
        (
            "findings.id",
            Box::new(|v| v["reviewers"][0]["findings"][0]["id"] = json!("")),
        ),
        (
            "findings[0].id",
            Box::new(|v| v["reviewers"][0]["findings"][0]["id"] = json!(3)),
        ),
        (
            "findings.matches",
            Box::new(|v| v["reviewers"][0]["findings"][0]["matches"] = Value::Null),
        ),
        (
            "findings.matches",
            Box::new(|v| v["reviewers"][0]["findings"][0]["matches"] = json!("F9")),
        ),
        (
            "findings.matches",
            Box::new(|v| v["reviewers"][0]["findings"][1]["matches"] = json!("F1")),
        ),
        (
            "findings.matches",
            Box::new(|v| v["reviewers"][0]["findings"][2]["matches"] = json!("F1")),
        ),
        (
            "findings.verdict",
            Box::new(|v| v["reviewers"][0]["findings"][0]["verdict"] = json!("maybe")),
        ),
        (
            "findings.matches",
            Box::new(|v| {
                v["reviewers"][0]["findings"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":"L4","matches":"F1","verdict":"confirmed"}))
            }),
        ),
        (
            "reviewers",
            Box::new(|v| {
                let copy = v["reviewers"][0].clone();
                v["reviewers"].as_array_mut().unwrap().push(copy);
            }),
        ),
        ("unexpected", Box::new(|v| v["unexpected"] = json!(true))),
        (
            "unexpected",
            Box::new(|v| v["reviewers"][0]["unexpected"] = json!(true)),
        ),
        (
            "unexpected",
            Box::new(|v| v["reviewers"][0]["findings"][0]["unexpected"] = json!(true)),
        ),
        (
            "minutes",
            Box::new(|v| {
                v["reviewers"][0].as_object_mut().unwrap().remove("minutes");
            }),
        ),
        (
            "matches",
            Box::new(|v| {
                v["reviewers"][0]["findings"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("matches");
            }),
        ),
    ];
    for (field, mutate) in cases.drain(..) {
        let mut value = fixture("case");
        mutate(&mut value);
        write(&input, &value);
        let output = record(&state, &input);
        error_contains(&output, field);
        assert_eq!(output.status.code(), Some(2), "invalid {field}");
    }
    assert!(!state.exists(), "invalid input must not create state");
}

#[test]
fn aggregate_two_reviews_and_empty_state() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let empty = run(&state, &["review-panel", "--format", "json"]);
    assert!(empty.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&empty.stdout).unwrap()["reviews"],
        0
    );

    let input = dir.path().join("input.json");
    write(&input, &fixture("one"));
    assert!(record(&state, &input).status.success());
    let mut second = fixture("two");
    second["truth_findings"] = json!(["F1"]);
    second["reviewers"][0]["minutes"] = json!(3.0);
    second["reviewers"][0]["findings"] = json!([]);
    second["reviewers"].as_array_mut().unwrap().push(json!({
        "family": "mimo", "model": "mimo-v2.6-pro", "effort": "high",
        "harness": "opencode-cli", "minutes": null, "cost_note": null,
        "findings": [{"id": "S1", "matches": null, "verdict": "plausible"}]
    }));
    write(&input, &second);
    assert!(record(&state, &input).status.success());

    let output = run(&state, &["review-panel", "--format", "json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let panel: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(panel["reviews"], 2);
    assert_eq!(panel["rows"][0]["family"], "luna");
    assert_eq!(panel["rows"][0]["reviews"], 2);
    assert_eq!(panel["rows"][0]["confirmed"], 1);
    assert_eq!(panel["rows"][0]["false"], 1);
    assert_eq!(panel["rows"][0]["plausible"], 1);
    assert_eq!(panel["rows"][0]["missed"], 2);
    assert_eq!(panel["rows"][0]["recall"], json!(1.0 / 3.0));
    assert_eq!(panel["rows"][0]["precision"], json!(0.5));
    assert_eq!(panel["rows"][0]["median_minutes"], json!(6.0));
    assert_eq!(panel["rows"][1]["family"], "mimo");
    assert_eq!(panel["rows"][1]["recall"], json!(0.0));
    assert_eq!(panel["rows"][1]["precision"], Value::Null);
    assert_eq!(panel["rows"][1]["median_minutes"], Value::Null);
    let markdown = run(&state, &["review-panel"]);
    let text = String::from_utf8(markdown.stdout).unwrap();
    assert!(text.contains("never changes routing"));
    assert!(text.contains("n/a"));

    let no_truth_state = dir.path().join("no-truth");
    let mut no_truth = fixture("none");
    no_truth["truth_findings"] = json!([]);
    no_truth["reviewers"][0]["findings"] = json!([]);
    write(&input, &no_truth);
    assert!(record(&no_truth_state, &input).status.success());
    let output = run(&no_truth_state, &["review-panel", "--format", "json"]);
    let panel: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(panel["rows"][0]["recall"], Value::Null);
    assert_eq!(panel["rows"][0]["precision"], Value::Null);
}

#[test]
fn malformed_stored_file_fails_with_path() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let reviews = state.join("reviews");
    fs::create_dir_all(&reviews).unwrap();
    let bad = reviews.join("broken.json");
    for bytes in [b"{broken".as_slice(), b"{}".as_slice()] {
        fs::write(&bad, bytes).unwrap();
        for format in ["json", "md"] {
            let output = run(&state, &["review-panel", "--format", format]);
            error_contains(&output, "broken.json");
            assert_eq!(output.status.code(), Some(1));
        }
    }
}

#[test]
fn median_uses_middle_value_and_rows_keep_effort() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let input = dir.path().join("input.json");
    for (index, minutes) in [1.0, 2.0, 100.0].into_iter().enumerate() {
        let mut review = fixture(&format!("median-{index}"));
        review["reviewers"][0]["minutes"] = json!(minutes);
        if index == 0 {
            let mut high = review["reviewers"][0].clone();
            high["effort"] = json!("high");
            high["minutes"] = json!(4.0);
            review["reviewers"].as_array_mut().unwrap().push(high);
        }
        write(&input, &review);
        let output = record(&state, &input);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let output = run(&state, &["review-panel", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let panel: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows = panel["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["family"], "luna");
    assert_eq!(rows[0]["effort"], "high");
    assert_eq!(rows[0]["reviews"], 1);
    assert_eq!(rows[0]["median_minutes"], json!(4.0));
    assert_eq!(rows[1]["family"], "luna");
    assert_eq!(rows[1]["effort"], "max");
    assert_eq!(rows[1]["reviews"], 3);
    assert_eq!(rows[1]["median_minutes"], json!(2.0));
}

#[test]
fn valid_cost_note_harnesses_and_efforts_are_stored() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let input = dir.path().join("input.json");
    let mut review = fixture("0valid._-record");
    let reviewers: Vec<Value> = ["low", "medium", "xhigh", "unknown"]
        .into_iter()
        .enumerate()
        .map(|(index, effort)| {
            let mut reviewer = review["reviewers"][0].clone();
            reviewer["family"] = json!("opus");
            reviewer["model"] = json!("unknown");
            reviewer["effort"] = json!(effort);
            reviewer["harness"] = json!(if index % 2 == 0 {
                "claude-code"
            } else {
                "unknown"
            });
            reviewer["cost_note"] = json!("subscription usage observed");
            reviewer
        })
        .collect();
    review["reviewers"] = json!(reviewers);
    write(&input, &review);
    let output = record(&state, &input);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(state.join("reviews/0valid._-record.json")).unwrap(),
        fs::read(&input).unwrap(),
    );
}

#[test]
fn review_input_errors_keep_exit_two() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let missing_input = dir.path().join("missing.json");
    let output = record(&state, &missing_input);
    error_contains(&output, "missing.json");
    assert_eq!(output.status.code(), Some(2));
    for args in [
        &["review-record", "--bad", "flag"][..],
        &["review-panel", "--format", "invalid"][..],
        &["review-panel", "--bad", "flag"][..],
    ] {
        assert_eq!(run(&state, args).status.code(), Some(2));
    }
    assert!(!state.exists());
}

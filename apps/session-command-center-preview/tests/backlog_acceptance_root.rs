//! Root-owned variants, unavailable in the implementation Workers' copies.
use serde_json::{Value, json};
use session_command_center_preview::learning::{CaptureSource, Judgment, LearningCycle};
use std::{fs, process::Command};

#[test]
fn equal_requested_identity_does_not_make_two_refusals_one_correctable_source() {
    let root = tempfile::tempdir().unwrap();
    let canonical = root.path().canonicalize().unwrap();
    let cycle = LearningCycle::new(canonical.join("learning"));
    let judgment = Judgment {
        verdict: "failed".into(),
        cause: "environment".into(),
        project: "scalens".into(),
        task_family: "root-refusal-holdout".into(),
        ..Judgment::default()
    };
    let mut first = None::<String>;
    for millis in [0, 3] {
        let path = canonical.join(format!("receipt-{millis}.json"));
        fs::write(&path, serde_json::to_vec(&json!({
            "schema_version":1,"status":"failed","runner_wall_ms":millis,
            "dispatch":{"model_requested":"sol","reasoning_effort":"high","worker_process_launched":false}
        })).unwrap()).unwrap();
        let source = CaptureSource::OpenCodeReceipt(path);
        if let Some(prior) = &first {
            let mut foreign = judgment.clone();
            foreign.prior = Some(prior.clone());
            assert!(cycle.capture_experience(&source, &foreign).is_err());
        }
        let captured = cycle.capture_experience(&source, &judgment).unwrap();
        assert_eq!(
            captured["record"]["direction"]["executor"]["model_observed"],
            "unknown"
        );
        assert!(captured["record"]["cost"]["reported_usd"].is_null());
        first.get_or_insert_with(|| captured["experience_id"].as_str().unwrap().to_owned());
    }
    let card = cycle
        .routing_card(&session_command_center_preview::learning::CardRequest {
            project: Some("scalens".into()),
            task_family: Some("root-refusal-holdout".into()),
            work_class: None,
            max_bytes: 1500,
        })
        .unwrap();
    assert!(card.contains("2 of 2 stored rows"), "{card}");
}

#[test]
fn mixed_rollouts_preserve_known_zero_and_unknown_dimensions_separately() {
    let root = tempfile::tempdir().unwrap();
    let day = root.path().join("2026/09/25");
    fs::create_dir_all(&day).unwrap();
    for (name, usage) in [
        (
            "known",
            json!({"input_tokens":5,"cached_input_tokens":0,"output_tokens":0,"reasoning_output_tokens":0}),
        ),
        (
            "partial",
            json!({"cached_input_tokens":0,"output_tokens":0,"reasoning_output_tokens":0}),
        ),
    ] {
        let event = json!({"timestamp":"2026-09-25T10:30:00Z","type":"event_msg",
            "payload":{"type":"token_count","info":{"last_token_usage":usage}}});
        fs::write(
            day.join(format!("rollout-{name}.jsonl")),
            format!("{event}\n"),
        )
        .unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args([
            "cost",
            "codex",
            "--codex-sessions",
            root.path().to_str().unwrap(),
            "--from",
            "2026-09-25T10:00:00Z",
            "--to",
            "2026-09-25T11:00:00Z",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["token_count"]["input_tokens"].is_null());
    assert_eq!(report["token_count"]["cached_input_tokens"], 0);
    assert_eq!(report["token_count"]["output_tokens"], 0);
    assert!(report["task_attributable_token_count"].is_null());
}

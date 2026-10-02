//! No-provider producer -> capture -> next-brief refusal regressions.
use serde_json::{Value, json};
use session_command_center_preview::{
    learning::{CaptureSource, Judgment, LearningCycle},
    models,
    worker::opencode::{self, OpenCodeError, RecoveryRequest},
};
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::Path, time::Duration};

fn request(root: &Path) -> RecoveryRequest {
    RecoveryRequest {
        opencode_binary: root.join("provider-must-not-exist"),
        database: root.join("absent.db"),
        session_id: "s04-test".into(),
        prompt: "No provider call".into(),
        receipt: root.join("success.json"),
        failure_receipt: Some(root.join("failed.json")),
        timeout: Duration::from_secs(1),
        route: vec![
            ("family".into(), models::MIMO.into()),
            ("variant".into(), "high".into()),
        ],
        harness_state: root.join("harness-state"),
    }
}

#[test]
fn occupied_and_uninspectable_receipts_refuse_before_database_reads() {
    for failure_path in [false, true] {
        for kind in ["file", "symlink", "directory", "uninspectable"] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().canonicalize().unwrap();
            let mut req = request(&root);
            let path = if failure_path {
                req.failure_receipt.as_mut().unwrap()
            } else {
                &mut req.receipt
            };
            match kind {
                "file" => fs::write(&*path, b"keep-original").unwrap(),
                "symlink" => {
                    std::os::unix::fs::symlink(root.join("absent-target"), &*path).unwrap()
                }
                "directory" => fs::create_dir(&*path).unwrap(),
                _ => {
                    let parent = root.join("file-parent");
                    fs::write(&parent, b"keep-parent").unwrap();
                    *path = parent.join("receipt.json");
                }
            }
            let guarded = path.clone();
            let cause = opencode::recover(&req).unwrap_err().to_string();
            assert!(
                cause.contains(if kind == "uninspectable" {
                    "cannot inspect receipt path"
                } else {
                    "receipt path already exists"
                }),
                "{cause}"
            );
            assert!(!cause.contains("database"), "{cause}");
            match kind {
                "file" => assert_eq!(fs::read(&guarded).unwrap(), b"keep-original"),
                "symlink" => {
                    assert_eq!(fs::read_link(&guarded).unwrap(), root.join("absent-target"))
                }
                "directory" => assert!(guarded.is_dir()),
                _ => assert_eq!(fs::read(root.join("file-parent")).unwrap(), b"keep-parent"),
            }
            assert!(!req.harness_state.exists());
        }
    }
}

#[test]
fn failed_persistence_keeps_the_original_typed_cause() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let mut req = request(&root);
    req.failure_receipt = Some(std::path::PathBuf::new());
    let cause = opencode::recover(&req).unwrap_err();
    assert!(cause.to_string().contains("database does not exist"));
    assert!(cause.to_string().contains("failure receipt lost"));
    match cause {
        OpenCodeError::FailureReceiptLost { cause, .. } => {
            assert!(matches!(*cause, OpenCodeError::Failed(_)))
        }
        other => panic!("lost original cause: {other}"),
    }
    assert!(!req.receipt.exists());
    assert!(!req.harness_state.exists());
}

#[test]
fn early_refusal_is_private_and_reaches_next_brief_without_invented_identity() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let req = request(&root);
    let cause = opencode::recover(&req).unwrap_err();
    assert!(matches!(cause, OpenCodeError::Failed(_)));
    let path = req.failure_receipt.as_ref().unwrap();
    let receipt: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(receipt["error"], cause.to_string());
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert_eq!(receipt["harness_observed"], Value::Null);
    assert_eq!(receipt["launch"], Value::Null);
    assert!(receipt["runner_wall_ms"].as_u64().is_some());
    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!req.receipt.exists());
    assert!(!req.harness_state.exists());

    let cycle = LearningCycle::new(root.join("learning"));
    let captured = cycle
        .capture_experience(
            &CaptureSource::OpenCodeReceipt(path.clone()),
            &Judgment {
                verdict: "failed".into(),
                cause: "environment".into(),
                task_family: "opencode-next-task".into(),
                project: "scalens".into(),
                ..Judgment::default()
            },
        )
        .unwrap();
    let record = &captured["record"];
    let executor = &record["direction"]["executor"];
    assert_eq!(executor["model_requested"], models::MIMO);
    assert_eq!(executor["effort_requested"], "high");
    for axis in [
        "model_observed",
        "effort_observed",
        "provider",
        "harness_version",
    ] {
        assert_eq!(executor[axis], "unknown", "{axis}");
    }
    assert_eq!(record["cost"]["wall_ms"], receipt["runner_wall_ms"]);
    assert_eq!(record["cost"]["reported_usd"], Value::Null);
    assert_eq!(record["cost"]["estimated_usd"], Value::Null);
    assert!(
        record["evidence_refs"]
            .as_array()
            .unwrap()
            .contains(&json!("worker-process:not-launched"))
    );
    let source = captured["experience_id"].as_str().unwrap();
    let card = json!({"card_id":"card-opencode-db-refusal","card_version":1,"project":"scalens","task_family":"opencode-next-task",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Before an OpenCode recovery",
        "instruction":"Если база отсутствует, то укажи существующую базу до вызова.","failure_prevented":"Repeat of missing database",
        "evidence_ids":[source],"evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: One refusal is observed","tags":["advisory-capsule","opencode-failure"]});
    let prepared = cycle.prepare_experience(&json!({"schema_version":1,"target":{"project":"scalens","task_family":"opencode-next-task","direction":null},"byte_budget":2048}),
        &json!({"schema_version":2,"candidates":[card],"required_cards":[{"card_id":"card-opencode-db-refusal","card_version":1}]})).unwrap();
    assert!(
        prepared["brief_text"]
            .as_str()
            .unwrap()
            .contains("база отсутствует")
    );
    assert_eq!(prepared["policy_effect"], "none");
    assert_eq!(
        prepared["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!([source])
    );
}

#[test]
fn capture_ignores_invalid_time_and_unattested_failed_identity() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    for (index, time) in [Value::Null, json!("42"), json!(-1), json!(1.5)]
        .into_iter()
        .enumerate()
    {
        let path = root.join(format!("failed-{index}.json"));
        fs::write(&path, serde_json::to_vec(&json!({"schema_version":1,"status":"failed","runner_wall_ms":time,
            "dispatch":{"model_requested":models::MIMO,"reasoning_effort":"high","worker_process_launched":false,"model_id":"fabricated","provider_id":"fabricated","cost":42}})).unwrap()).unwrap();
        let captured = LearningCycle::new(root.join(format!("learning-{index}")))
            .capture_experience(
                &CaptureSource::OpenCodeReceipt(path),
                &Judgment {
                    verdict: "failed".into(),
                    cause: "environment".into(),
                    task_family: "opencode-refusal".into(),
                    project: "scalens".into(),
                    ..Judgment::default()
                },
            )
            .unwrap();
        assert_eq!(captured["record"]["cost"]["wall_ms"], Value::Null);
        assert_eq!(
            captured["record"]["direction"]["executor"]["model_observed"],
            "unknown"
        );
        assert!(
            !captured["record"]["evidence_refs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value
                    .as_str()
                    .is_some_and(|value| value.starts_with("telemetry:")))
        );
    }
}

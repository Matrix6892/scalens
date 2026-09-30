//! Regressions retained from Root acceptance outside the response-only Workers.
use serde_json::{Value, json};
use session_command_center_preview::{
    learning::{CaptureSource, Judgment, LearningCycle},
    worker::luna::{self, DispatchRequest, LunaRoute},
};
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::Path, time::Duration};

fn request(root: &Path) -> DispatchRequest {
    let manifest: Value = serde_json::from_str(include_str!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .unwrap();
    DispatchRequest {
        packet: root.join("absent-packet.json"),
        context: root.join("absent-context"),
        skills: vec![],
        gate_bundle: root.join("absent-gate"),
        prompt: root.join("absent-prompt"),
        output_schema: root.join("absent-schema"),
        parent_packet_digest: "a".repeat(64),
        receipt: root.join("receipt.json"),
        route: LunaRoute::from_manifest(&manifest, "codex-sol-high").unwrap(),
        timeout: Duration::from_secs(1),
        sessions_root: root.join("sessions"),
        codex_binary: root.join("provider-must-not-exist"),
        harness_state: root.join("harness-state"),
    }
}

#[test]
fn occupied_path_and_dangling_symlink_refuse_before_request_validation() {
    for symlink in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let req = request(&root);
        if symlink {
            std::os::unix::fs::symlink(root.join("never-create"), &req.receipt).unwrap();
        } else {
            fs::write(&req.receipt, b"keep-original").unwrap();
        }
        let err = luna::dispatch(&req).unwrap_err();
        assert!(
            err.to_string().contains("receipt path already exists"),
            "{err}"
        );
        if symlink {
            assert_eq!(
                fs::read_link(&req.receipt).unwrap(),
                root.join("never-create")
            );
            assert!(!root.join("never-create").exists());
        } else {
            assert_eq!(fs::read(&req.receipt).unwrap(), b"keep-original");
        }
        assert!(!req.harness_state.exists());
    }
}

#[test]
fn error_cause_survives_when_failure_receipt_cannot_be_saved() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let mut req = request(&root);
    req.receipt = std::path::PathBuf::new();
    let err = luna::dispatch(&req).unwrap_err().to_string();
    assert!(
        err.contains("at least one frozen skill is required"),
        "{err}"
    );
    assert!(err.contains("failure receipt lost"), "{err}");
}

#[test]
fn pre_input_failure_is_private_and_reaches_next_brief_advice() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let req = request(&root);
    let err = luna::dispatch(&req).unwrap_err().to_string();
    assert_eq!(err, "at least one frozen skill is required");
    let receipt: Value = serde_json::from_slice(&fs::read(&req.receipt).unwrap()).unwrap();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["bindings"], Value::Null);
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert_eq!(receipt["evidence"]["terminal_usage"], Value::Null);
    assert!(receipt["runner_wall_ms"].as_u64().is_some());
    assert_eq!(
        fs::metadata(&req.receipt).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let cycle = LearningCycle::new(root.join("learning"));
    let captured = cycle
        .capture_experience(
            &CaptureSource::LunaReceipt(req.receipt.clone()),
            &Judgment {
                verdict: "failed".into(),
                cause: "brief".into(),
                task_family: "root-next-task".into(),
                project: "scalens".into(),
                ..Judgment::default()
            },
        )
        .unwrap();
    let record = &captured["record"];
    assert_eq!(record["cost"]["wall_ms"], receipt["runner_wall_ms"]);
    assert_eq!(record["cost"]["reported_usd"], Value::Null);
    assert_eq!(record["cost"]["estimated_usd"], Value::Null);
    assert_eq!(record["direction"]["executor"]["model_observed"], "unknown");
    assert!(
        record["evidence_refs"]
            .as_array()
            .unwrap()
            .contains(&json!("worker-process:not-launched"))
    );
    let source = record["experience_id"].as_str().unwrap();
    let card = json!({"card_id":"card-hidden-source","card_version":1,"project":"scalens","task_family":"root-next-task",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Before a new response-only packet",
        "instruction":"Если packet не имеет frozen skill, то исправь его до вызова.","failure_prevented":"Repeat of missing skill",
        "evidence_ids":[source],"evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: Only this failure is observed",
        "tags":["advisory-capsule","readonly-failure"]});
    let prepared = cycle.prepare_experience(&json!({"schema_version":1,"target":{"project":"scalens","task_family":"root-next-task","direction":null},"byte_budget":2048}),
        &json!({"schema_version":2,"candidates":[card],"required_cards":[{"card_id":"card-hidden-source","card_version":1}]})).unwrap();
    assert!(
        prepared["brief_text"]
            .as_str()
            .unwrap()
            .contains("frozen skill")
    );
    assert_eq!(prepared["policy_effect"], "none");
    assert_eq!(
        prepared["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!([source])
    );
}

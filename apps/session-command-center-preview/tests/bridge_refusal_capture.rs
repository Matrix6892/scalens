//! Capture producer-validated admission refusals without provider calls.
use serde_json::{Value, json};
use session_command_center_preview::{
    brief,
    learning::{CaptureSource, Judgment, LearningCycle},
    models,
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

const ATTEMPT: &str = "a1111111-2222-4333-8444-555555555555";
const OTHER: &str = "b1111111-2222-4333-8444-555555555555";
const AT: &str = "2026-10-02T12:00:00Z";

fn receipt(attempt: &str) -> Value {
    json!({
        "schema_version":1,"contract":"scalens.bridge-admission-refusal.v1",
        "attempt_id":attempt,"recorded_at":AT,"stage":"job_source_admission",
        "request_sha256":"a".repeat(64),"request_key_sha256":"b".repeat(64),
        "requested":{"model_requested":null,"model_selected":models::latest(models::OPUS),
            "effort_requested":null,"harness_requested":"claude-code"},
        "refusal":{"code":"phase_source_epoch_mismatch","message":"The source changed before admission.",
            "retry_after":"2026-10-02T12:01:00Z"},
        "task_provider_call_attempted":false
    })
}

fn write_receipt(dir: &Path, value: &Value) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let file = dir.join(format!("{}.json", value["attempt_id"].as_str().unwrap()));
    fs::write(&file, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    file
}

fn judgment() -> Judgment {
    Judgment {
        verdict: "failed".into(),
        cause: "source".into(),
        task_family: "bridge-admission".into(),
        project: "scalens".into(),
        ..Judgment::default()
    }
}

fn source(path: &Path) -> CaptureSource {
    CaptureSource::BridgeAdmissionRefusal(path.to_path_buf())
}

#[test]
fn capture_correction_and_required_next_advice_keep_attempt_identity_and_unknowns() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let value = receipt(ATTEMPT);
    let file = write_receipt(&root.join("receipts"), &value);
    let original = fs::read(&file).unwrap();
    let learning = LearningCycle::new(root.join("learning"));
    let captured = learning
        .capture_experience(&source(&file), &judgment())
        .unwrap();
    let id = format!("capture-bridge-refusal-{ATTEMPT}");
    assert_eq!(captured["experience_id"], id);
    assert_eq!(
        captured["source_ref"],
        format!("source:bridge-refusal:{ATTEMPT}")
    );
    let event = &captured["record"];
    assert_eq!(event["task_contract_digest"], value["request_sha256"]);
    assert_eq!(event["brief_digest"], brief::digest(&value).unwrap());
    let executor = &event["direction"]["executor"];
    assert_eq!(executor["model_requested"], models::latest(models::OPUS));
    assert_eq!(executor["harness"], "claude-code");
    for axis in [
        "role",
        "manufacturer",
        "provider",
        "model_observed",
        "effort_requested",
        "effort_observed",
        "harness_version",
    ] {
        assert_eq!(executor[axis], "unknown", "{axis}");
    }
    for cost in ["reported_usd", "estimated_usd", "wall_ms", "root_review_ms"] {
        assert_eq!(event["cost"][cost], Value::Null, "{cost}");
    }
    let refs = event["evidence_refs"].as_array().unwrap();
    let binding = refs
        .iter()
        .filter_map(Value::as_str)
        .find(|s| s.starts_with("bridge-refusal:"))
        .unwrap();
    for fact in [
        "stage=job_source_admission",
        "code=phase_source_epoch_mismatch",
        "task_provider_call_attempted=false",
        AT,
    ] {
        assert!(binding.contains(fact), "{binding}");
    }
    assert!(binding.contains(&format!("request_sha256={}", "a".repeat(64))));
    assert!(refs.contains(&json!(
        "refusal-reason:The source changed before admission."
    )));
    assert!(refs.contains(&json!("refusal-retry-after:2026-10-02T12:01:00Z")));
    assert!(
        !refs
            .iter()
            .filter_map(Value::as_str)
            .any(|s| s.starts_with("telemetry:")
                || s.starts_with("bridge-invocation:")
                || s.starts_with("worker-process:"))
    );
    assert!(
        learning
            .capture_experience(&source(&file), &judgment())
            .is_err()
    );
    let mut correction = judgment();
    correction.prior = Some(id.clone());
    correction.verdict = "abandoned".into();
    correction.lessons = vec!["Prepare from the current source before resubmitting.".into()];
    let corrected = learning
        .capture_experience(&source(&file), &correction)
        .unwrap();
    let corrected_id = format!("{id}-r2");
    assert_eq!(corrected["experience_id"], corrected_id);
    assert_eq!(
        corrected["record"]["task_contract_digest"],
        event["task_contract_digest"]
    );
    assert_eq!(corrected["record"]["brief_digest"], event["brief_digest"]);
    let advice = json!({"card_id":"card-bridge-source-refusal","card_version":1,"project":"scalens","task_family":"bridge-admission",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Before source admission",
        "instruction":"Если исходники изменились, то подготовь новый пакет до вызова.","failure_prevented":"Repeated stale-source admission",
        "evidence_ids":[corrected_id],"evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: One corrected refusal is observed",
        "tags":["advisory-capsule","bridge-admission"]});
    let prepared = learning.prepare_experience(
        &json!({"schema_version":1,"target":{"project":"scalens","task_family":"bridge-admission","direction":null},"byte_budget":2048}),
        &json!({"schema_version":2,"candidates":[advice],"required_cards":[{"card_id":"card-bridge-source-refusal","card_version":1}]})).unwrap();
    assert!(
        prepared["brief_text"]
            .as_str()
            .unwrap()
            .contains("исходники изменились")
    );
    assert_eq!(prepared["policy_effect"], "none");
    assert_eq!(
        prepared["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!([corrected_id])
    );
    assert_eq!(fs::read(&file).unwrap(), original);
    assert!(!root.join("jobs").exists());
}

#[test]
fn same_request_attempts_are_separate_and_foreign_prior_cannot_correct_them() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let first = write_receipt(&root.join("receipts"), &receipt(ATTEMPT));
    let second = write_receipt(&root.join("receipts"), &receipt(OTHER));
    let learning = LearningCycle::new(root.join("learning"));
    let one = learning
        .capture_experience(&source(&first), &judgment())
        .unwrap();
    let two = learning
        .capture_experience(&source(&second), &judgment())
        .unwrap();
    assert_ne!(one["source_ref"], two["source_ref"]);
    assert_ne!(one["experience_id"], two["experience_id"]);
    assert_eq!(
        one["record"]["task_contract_digest"],
        two["record"]["task_contract_digest"]
    );
    let mut foreign = judgment();
    foreign.prior = one["experience_id"].as_str().map(str::to_owned);
    assert!(
        learning
            .capture_experience(&source(&second), &foreign)
            .is_err()
    );
    let copied = write_receipt(&root.join("copied"), &receipt(ATTEMPT));
    // Different whitespace and path still refer to the same attempt and digest.
    fs::write(&copied, serde_json::to_vec(&receipt(ATTEMPT)).unwrap()).unwrap();
    assert!(
        learning
            .capture_experience(&source(&copied), &judgment())
            .is_err()
    );
    let correction = learning
        .capture_experience(&source(&copied), &foreign)
        .unwrap();
    assert_eq!(
        correction["experience_id"],
        format!("capture-bridge-refusal-{ATTEMPT}-r2")
    );
    assert_eq!(
        correction["record"]["brief_digest"],
        one["record"]["brief_digest"]
    );
}

#[test]
fn every_producer_stage_and_explicit_requested_axes_remain_observable() {
    for stage in [
        "job_source_admission",
        "job_cache_admission",
        "execution_source_epoch",
        "provider_cooldown",
        "harness_pin",
        "subscription_preflight",
        "quota_preflight",
        "harness_binding",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let mut value = receipt(ATTEMPT);
        value["stage"] = json!(stage);
        value["requested"]["model_requested"] = json!("opus");
        value["requested"]["effort_requested"] = json!("xhigh");
        value["refusal"]["retry_after"] = Value::Null;
        let file = write_receipt(&root.join("receipts"), &value);
        let captured = LearningCycle::new(root.join("learning"))
            .capture_experience(&source(&file), &judgment())
            .unwrap();
        assert_eq!(
            captured["record"]["direction"]["executor"]["model_requested"],
            "opus"
        );
        assert_eq!(
            captured["record"]["direction"]["executor"]["effort_requested"],
            "xhigh"
        );
        assert!(
            captured["record"]["evidence_refs"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .any(|s| s.contains(&format!("stage={stage};")))
        );
    }
}

#[test]
fn invalid_receipts_refuse_before_creating_sqlite_state() {
    for fault in [
        "schema",
        "contract",
        "extra",
        "nested-extra",
        "stage",
        "call",
        "uuid",
        "hash",
        "key-hash",
        "time",
        "retry",
        "model",
        "effort",
        "harness",
        "message",
        "name",
        "permissions",
        "symlink",
        "parent-symlink",
        "oversize",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let mut value = receipt(ATTEMPT);
        match fault {
            "schema" => value["schema_version"] = json!(2),
            "contract" => value["contract"] = json!("foreign"),
            "extra" => value["observed_model"] = json!("opus"),
            "nested-extra" => value["requested"]["observed_model"] = json!("opus"),
            "stage" => value["stage"] = json!("after_task"),
            "call" => value["task_provider_call_attempted"] = json!(true),
            "uuid" => value["attempt_id"] = json!(ATTEMPT.to_uppercase()),
            "hash" => value["request_sha256"] = json!("A".repeat(64)),
            "key-hash" => value["request_key_sha256"] = json!("short"),
            "time" => value["recorded_at"] = json!("unknown"),
            "retry" => value["refusal"]["retry_after"] = json!("tomorrow"),
            "model" => value["requested"]["model_selected"] = json!(""),
            "effort" => value["requested"]["effort_requested"] = json!("invented"),
            "harness" => value["requested"]["harness_requested"] = json!("foreign"),
            "message" => value["refusal"]["message"] = json!("x".repeat(2001)),
            _ => {}
        }
        let mut file = write_receipt(&root.join("receipts"), &value);
        match fault {
            "name" => {
                let wrong = file.with_file_name(format!("{OTHER}.json"));
                fs::rename(&file, &wrong).unwrap();
                file = wrong;
            }
            "permissions" => fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap(),
            "symlink" => {
                let original = file.with_extension("original");
                fs::rename(&file, &original).unwrap();
                std::os::unix::fs::symlink(&original, &file).unwrap();
            }
            "parent-symlink" => {
                let link = root.join("linked");
                std::os::unix::fs::symlink(root.join("receipts"), &link).unwrap();
                file = link.join(file.file_name().unwrap());
            }
            "oversize" => fs::write(&file, vec![b' '; 16 * 1024 + 1]).unwrap(),
            _ => {}
        }
        let learning = root.join("learning");
        let error = LearningCycle::new(learning.clone())
            .capture_experience(&source(&file), &judgment())
            .unwrap_err();
        assert!(
            error.to_string().contains("admission_refusal_invalid"),
            "{fault}: {error}"
        );
        assert!(!learning.exists(), "{fault} created experience state");
    }
}

#[test]
fn cli_refusal_source_is_exclusive_and_auxiliary_flags_keep_their_owners() {
    for extra in [
        vec!["--job", ATTEMPT],
        vec!["--luna-receipt", "unused.json"],
        vec!["--opencode-receipt", "unused.json"],
        vec!["--cycle-refusal", "unused", "--refusal-index", "1"],
        vec!["--cycle-blocked", "unused"],
        vec!["--bridge-state", "unused"],
        vec!["--refusal-index", "1"],
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let file = write_receipt(&root.join("receipts"), &receipt(ATTEMPT));
        let learning = root.join("learning");
        let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["learning", "capture", "--bridge-refusal"])
            .arg(file)
            .args(extra)
            .args([
                "--verdict",
                "failed",
                "--cause",
                "source",
                "--task-family",
                "bridge-admission",
                "--state-root",
            ])
            .arg(&learning)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("exactly one")
                || stderr.contains("only to --job")
                || stderr.contains("supplied together"),
            "{stderr}"
        );
        assert!(!learning.exists());
    }
}

#[test]
fn cli_captures_one_private_refusal_without_modifying_it_or_creating_jobs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let file = write_receipt(&root.join("receipts"), &receipt(ATTEMPT));
    let before = fs::read(&file).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "capture", "--bridge-refusal"])
        .arg(&file)
        .args([
            "--verdict",
            "failed",
            "--cause",
            "source",
            "--task-family",
            "bridge-admission",
            "--state-root",
        ])
        .arg(root.join("learning"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let captured: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        captured["source_ref"],
        format!("source:bridge-refusal:{ATTEMPT}")
    );
    assert_eq!(captured["policy_effect"], "none");
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(!root.join("jobs").exists());
}

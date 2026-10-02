//! Capture pre-job cycle refusals without provider calls or real state.
use serde_json::{Value, json};
use session_command_center_preview::{
    cycle,
    learning::{CaptureSource, CardRequest, Judgment, LearningCycle},
    models,
};
use std::{fs, path::Path, process::Command};

const CYCLE_ID: &str = "11111111-2222-4333-8444-555555555555";
const AT: &str = "2026-10-02T12:00:00Z";

fn record() -> Value {
    json!({
        "schema":cycle::SCHEMA,"cycle_id":CYCLE_ID,"state":"prepared","created_at":AT,"updated_at":AT,
        "bridge_state":"/unused-bridge","learning_state":"/unused-learning","source_cwd":"/unused-source",
        "packet":{"packet_id":"cycle-refusal-fixture","task_family":"cycle-refusal","digest":"a".repeat(64)},
        "work_class":"complex_code",
        "route":{"route_id":"frozen-opus-route","provider":"anthropic","model":models::latest(models::OPUS),
            "reasoning":"xhigh","harness":"claude-code","harness_release":"fixture-release","agent_mode":"worktree","selection":{}},
        "prepared":{"file":"prepared.json","sha256":"b".repeat(64),"prepared_delegation_digest":"c".repeat(64),"compiled_brief_digest":"d".repeat(64)},
        "lint":{"file":"lint.json","clean":true,"findings":0,"fired_rules":[],"rules_version":1,"rules_digest":"e".repeat(64)},
        "blocked":null,"understanding":null,"receipt":null,"sealed":null,"execution":null,
        "abandoned":null,"capture":null,"last_error":null,
        "history":[{"from":null,"to":"prepared","event":"prepared","at":AT}],
        "admission_refusals":[{"action":"dispatch understanding","code":"phase_source_epoch_mismatch",
            "message":"The source changed before admission.","at":AT},
            {"action":"dispatch understanding","code":"cache_budget_exceeded",
            "message":"The eligible build cache exceeds the budget.","at":AT}]
    })
}

fn write_record(dir: &Path, value: &Value) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join(cycle::RECORD_FILE),
        serde_json::to_vec(value).unwrap(),
    )
    .unwrap();
}

fn judgment() -> Judgment {
    Judgment {
        verdict: "failed".into(),
        cause: "source".into(),
        task_family: "cycle-refusal".into(),
        project: "scalens".into(),
        ..Judgment::default()
    }
}

fn source(dir: &Path, ordinal: u64) -> CaptureSource {
    CaptureSource::CycleAdmissionRefusal {
        cycle_dir: dir.to_path_buf(),
        ordinal,
    }
}

#[test]
fn old_records_load_with_no_admission_events() {
    let temp = tempfile::tempdir().unwrap();
    let mut value = record();
    value.as_object_mut().unwrap().remove("admission_refusals");
    write_record(temp.path(), &value);
    assert!(
        cycle::load(temp.path())
            .unwrap()
            .admission_refusals
            .is_empty()
    );
}

#[test]
fn refusal_capture_keeps_unknowns_and_reaches_required_next_advice() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let dir = root.join("cycle");
    write_record(&dir, &record());
    let learning = LearningCycle::new(root.join("learning"));
    let captured = learning
        .capture_experience(&source(&dir, 1), &judgment())
        .unwrap();
    let event = &captured["record"];
    assert_eq!(
        captured["experience_id"],
        format!("capture-cycle-refusal-{CYCLE_ID}-1")
    );
    assert_eq!(
        captured["source_ref"],
        format!("source:cycle-refusal:{CYCLE_ID}:1")
    );
    let executor = &event["direction"]["executor"];
    assert_eq!(executor["model_requested"], models::latest(models::OPUS));
    assert_eq!(executor["effort_requested"], "xhigh");
    for axis in [
        "manufacturer",
        "provider",
        "model_observed",
        "effort_observed",
        "harness_version",
    ] {
        assert_eq!(executor[axis], "unknown", "{axis}");
    }
    for cost in ["reported_usd", "estimated_usd", "wall_ms"] {
        assert_eq!(event["cost"][cost], Value::Null, "{cost}");
    }
    let refs = event["evidence_refs"].as_array().unwrap();
    assert!(refs.iter().any(|value| {
        value
            .as_str()
            .is_some_and(|text| text.contains("phase_source_epoch_mismatch"))
    }));
    assert!(!refs.iter().any(|value| {
        value.as_str().is_some_and(|text| {
            text.starts_with("telemetry:") || text.starts_with("worker-process:")
        })
    }));
    let id = captured["experience_id"].as_str().unwrap();
    let advice = json!({"card_id":"card-cycle-source-refusal","card_version":1,"project":"scalens","task_family":"cycle-refusal",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Before prepared admission",
        "instruction":"Если исходники изменились, то подготовь новый пакет до вызова.","failure_prevented":"Repeated stale-source admission",
        "evidence_ids":[id],"evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: One source refusal is observed","tags":["advisory-capsule","cycle-refusal"]});
    let prepared = learning.prepare_experience(&json!({"schema_version":1,"target":{"project":"scalens","task_family":"cycle-refusal","direction":null},"byte_budget":2048}),
        &json!({"schema_version":2,"candidates":[advice],"required_cards":[{"card_id":"card-cycle-source-refusal","card_version":1}]})).unwrap();
    assert!(
        prepared["brief_text"]
            .as_str()
            .unwrap()
            .contains("исходники изменились")
    );
    assert_eq!(prepared["policy_effect"], "none");
    assert_eq!(
        prepared["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!([id])
    );

    let second = learning
        .capture_experience(&source(&dir, 2), &judgment())
        .unwrap();
    assert_ne!(captured["experience_id"], second["experience_id"]);
    let mut correction = judgment();
    correction.prior = Some(id.to_owned());
    let corrected = learning
        .capture_experience(&source(&dir, 1), &correction)
        .unwrap();
    assert_eq!(corrected["experience_id"], format!("{id}-r2"));
    let card = learning
        .routing_card(&CardRequest {
            project: None,
            task_family: None,
            work_class: None,
            max_bytes: 1500,
        })
        .unwrap();
    assert!(card.contains("opus n=2 "), "{card}");
}

#[test]
fn invalid_cycle_refusal_reads_never_create_the_experience_store() {
    for fault in [
        "zero",
        "absent",
        "wrong-action",
        "unaccepted-execution",
        "wrong-code",
        "wrong-schema",
        "bad-time",
        "symlink",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let dir = root.join("cycle");
        let mut value = record();
        match fault {
            "wrong-action" => value["admission_refusals"][0]["action"] = json!("read job"),
            "unaccepted-execution" => {
                value["admission_refusals"][0]["action"] = json!("dispatch execution")
            }
            "wrong-code" => value["admission_refusals"][0]["code"] = json!("internal_error"),
            "wrong-schema" => value["schema"] = json!("foreign-cycle"),
            "bad-time" => value["admission_refusals"][0]["at"] = json!("unknown"),
            _ => {}
        }
        write_record(&dir, &value);
        if fault == "symlink" {
            let file = dir.join(cycle::RECORD_FILE);
            let target = dir.join("original.json");
            fs::rename(&file, &target).unwrap();
            std::os::unix::fs::symlink(&target, &file).unwrap();
        }
        let learning_root = root.join("learning");
        let ordinal = match fault {
            "zero" => 0,
            "absent" => 3,
            _ => 1,
        };
        let failure = LearningCycle::new(learning_root.clone())
            .capture_experience(&source(&dir, ordinal), &judgment())
            .unwrap_err();
        assert!(!failure.to_string().is_empty());
        assert!(!learning_root.exists(), "{fault} created experience state");
    }
}

#[test]
fn cli_source_exclusivity_and_positive_index_fail_before_state_writes() {
    for extra in [
        vec!["--refusal-index", "0"],
        vec!["--refusal-index", "-1"],
        vec!["--refusal-index", "text"],
        vec![],
        vec!["--refusal-index", "1", "--job", CYCLE_ID],
        vec!["--refusal-index", "1", "--luna-receipt", "unused.json"],
        vec!["--refusal-index", "1", "--opencode-receipt", "unused.json"],
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let learning = root.join("learning");
        let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["learning", "capture", "--cycle-refusal"])
            .arg(root.join("absent-cycle"))
            .args(extra)
            .args([
                "--verdict",
                "failed",
                "--cause",
                "source",
                "--task-family",
                "cycle-refusal",
                "--state-root",
            ])
            .arg(&learning)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("positive integer")
                || stderr.contains("supplied together")
                || stderr.contains("exactly one"),
            "{stderr}"
        );
        assert!(!learning.exists());
    }
}

#[test]
fn cli_reads_one_saved_refusal_without_dispatching() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let dir = root.join("cycle");
    write_record(&dir, &record());
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "capture", "--cycle-refusal"])
        .arg(&dir)
        .args([
            "--refusal-index",
            "1",
            "--verdict",
            "failed",
            "--cause",
            "source",
            "--task-family",
            "cycle-refusal",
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
        format!("source:cycle-refusal:{CYCLE_ID}:1")
    );
    assert_eq!(captured["policy_effect"], "none");
    assert!(!root.join("jobs").exists());
}

fn blocked_record(kind: &str) -> Value {
    let mut value = record();
    value["state"] = json!("blocked");
    value["history"] = json!([{"from":null,"to":"blocked","event":"blocked","at":AT}]);
    value["blocked"] = json!({"kind":kind,"reason":"saved fixture block"});
    value["prepared"] = Value::Null;
    value["lint"] = Value::Null;
    value["admission_refusals"] = json!([]);
    value
}

fn blocked_source(dir: &Path) -> CaptureSource {
    CaptureSource::CycleBlocked {
        cycle_dir: dir.to_path_buf(),
    }
}

#[test]
fn all_saved_block_kinds_capture_requested_axes_without_execution_claims() {
    for kind in [
        "route_selection_mismatch",
        "preparation_blocked",
        "brief_lint_findings",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let dir = root.join("cycle");
        write_record(&dir, &blocked_record(kind));
        let before = fs::read(dir.join(cycle::RECORD_FILE)).unwrap();
        let learning = LearningCycle::new(root.join("learning"));
        let captured = learning
            .capture_experience(&blocked_source(&dir), &judgment())
            .unwrap();
        assert_eq!(
            captured["source_ref"],
            format!("source:cycle-blocked:{CYCLE_ID}")
        );
        let id = format!("capture-cycle-blocked-{CYCLE_ID}");
        assert_eq!(captured["experience_id"], id);
        let event = &captured["record"];
        let executor = &event["direction"]["executor"];
        assert_eq!(executor["model_requested"], models::latest(models::OPUS));
        assert_eq!(executor["effort_requested"], "xhigh");
        assert_eq!(executor["harness"], "claude-code");
        for axis in [
            "manufacturer",
            "provider",
            "model_observed",
            "effort_observed",
            "harness_version",
        ] {
            assert_eq!(executor[axis], "unknown", "{kind}: {axis}");
        }
        for cost in ["reported_usd", "estimated_usd", "wall_ms"] {
            assert_eq!(event["cost"][cost], Value::Null, "{kind}: {cost}");
        }
        let refs = event["evidence_refs"].as_array().unwrap();
        assert!(refs.contains(&json!(format!("cycle-block:kind={kind}"))));
        assert!(!refs.iter().any(|value| value.as_str().is_some_and(|text| {
            text.starts_with("telemetry:")
                || text.starts_with("worker-process:")
                || text.starts_with("source:bridge-job:")
        })));
        assert!(
            learning
                .capture_experience(&blocked_source(&dir), &judgment())
                .is_err()
        );
        let mut correction = judgment();
        correction.prior = Some(id.clone());
        let corrected = learning
            .capture_experience(&blocked_source(&dir), &correction)
            .unwrap();
        assert_eq!(corrected["experience_id"], format!("{id}-r2"));
        assert_eq!(
            corrected["record"]["task_contract_digest"],
            event["task_contract_digest"]
        );
        assert_eq!(fs::read(dir.join(cycle::RECORD_FILE)).unwrap(), before);
        assert!(!root.join("jobs").exists());
        assert!(!root.join("unused-bridge").exists());
    }
}

#[test]
fn invalid_blocked_sources_are_refused_before_the_experience_store_exists() {
    for fault in [
        "prepared-state",
        "missing-block",
        "wrong-schema",
        "unknown-kind",
        "symlink",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let dir = root.join("cycle");
        let mut value = blocked_record("preparation_blocked");
        match fault {
            "prepared-state" => {
                let block = value["blocked"].clone();
                value = record();
                value["blocked"] = block;
            }
            "missing-block" => value["blocked"] = Value::Null,
            "wrong-schema" => value["schema"] = json!("foreign-cycle"),
            "unknown-kind" => value["blocked"]["kind"] = json!("unknown"),
            _ => {}
        }
        write_record(&dir, &value);
        if fault == "symlink" {
            let file = dir.join(cycle::RECORD_FILE);
            let target = dir.join("original.json");
            fs::rename(&file, &target).unwrap();
            std::os::unix::fs::symlink(&target, &file).unwrap();
        }
        let learning_root = root.join("learning");
        let error = LearningCycle::new(learning_root.clone())
            .capture_experience(&blocked_source(&dir), &judgment())
            .unwrap_err();
        assert!(!error.to_string().is_empty());
        assert!(!learning_root.exists(), "{fault} created experience state");
    }
}

#[test]
fn blocked_capture_digest_binds_packet_route_and_block_but_not_mutable_metadata() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let mut digests = Vec::new();
    for variant in ["original", "metadata", "packet", "route", "block"] {
        let dir = root.join(variant);
        let mut value = blocked_record("preparation_blocked");
        match variant {
            "metadata" => value["updated_at"] = json!("2026-10-02T12:01:00Z"),
            "packet" => value["packet"]["digest"] = json!("f".repeat(64)),
            "route" => value["route"]["reasoning"] = json!("high"),
            "block" => value["blocked"]["reason"] = json!("another saved block"),
            _ => {}
        }
        write_record(&dir, &value);
        let captured = LearningCycle::new(root.join(format!("learning-{variant}")))
            .capture_experience(&blocked_source(&dir), &judgment())
            .unwrap();
        digests.push(captured["record"]["task_contract_digest"].clone());
    }
    assert!(digests[0].is_string());
    assert_eq!(digests[0], digests[1]);
    for changed in &digests[2..] {
        assert_ne!(&digests[0], changed);
    }
}

#[test]
fn cli_blocked_source_is_exclusive_and_accepts_no_refusal_index() {
    for extra in [
        vec!["--job", CYCLE_ID],
        vec!["--luna-receipt", "unused.json"],
        vec!["--opencode-receipt", "unused.json"],
        vec!["--cycle-refusal", "unused-cycle", "--refusal-index", "1"],
        vec!["--refusal-index", "1"],
    ] {
        let temp = tempfile::tempdir().unwrap();
        let learning = temp.path().join("learning");
        let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["learning", "capture", "--cycle-blocked", "absent-cycle"])
            .args(extra)
            .args([
                "--verdict",
                "failed",
                "--cause",
                "source",
                "--task-family",
                "cycle-blocked",
                "--state-root",
            ])
            .arg(&learning)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("exactly one") || stderr.contains("supplied together"),
            "{stderr}"
        );
        assert!(!learning.exists());
    }
}

#[test]
fn cli_reads_one_saved_block_without_dispatch_or_cycle_mutation() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let dir = root.join("cycle");
    write_record(&dir, &blocked_record("preparation_blocked"));
    let before = fs::read(dir.join(cycle::RECORD_FILE)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "capture", "--cycle-blocked"])
        .arg(&dir)
        .args([
            "--verdict",
            "failed",
            "--cause",
            "source",
            "--task-family",
            "cycle-blocked",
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
        format!("source:cycle-blocked:{CYCLE_ID}")
    );
    assert_eq!(captured["policy_effect"], "none");
    assert_eq!(fs::read(dir.join(cycle::RECORD_FILE)).unwrap(), before);
    assert!(!root.join("jobs").exists());
}

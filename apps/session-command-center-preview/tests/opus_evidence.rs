//! Read-only launch diagnostics come from one identity-validated immutable
//! outcome; no model provider participates in these fixtures.
use std::fs;
use std::path::Path;

use serde_json::{Map, json};
use session_command_center_preview::opus::evidence::{self, TaskEvidence};
use uuid::Uuid;

fn snapshot(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn absent_intent_and_intent_only_keep_launch_unknown() {
    let state = tempfile::tempdir().unwrap();
    let id = Uuid::new_v4();
    let absent = evidence::inspect(state.path(), &id.to_string()).unwrap();
    assert_eq!(absent["capture_state"], "absent_intent");
    assert_eq!(absent["launch_observation"], "unknown");
    assert!(!state.path().join("invocations").exists());
    let intent = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
    let before = snapshot(Path::new(intent.handle()["directory"].as_str().unwrap()));
    let observed = evidence::inspect(state.path(), &id.to_string()).unwrap();
    assert_eq!(observed, intent.handle());
    assert_eq!(observed["capture_state"], "unknown");
    assert_eq!(observed["launch_observation"], "unknown");
    assert_eq!(
        snapshot(Path::new(observed["directory"].as_str().unwrap())),
        before
    );
}

#[test]
fn returned_and_reopened_handles_use_the_same_generated_outcome() {
    let state = tempfile::tempdir().unwrap();
    let id = Uuid::new_v4();
    let invocation = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
    invocation.publish_outcome(None).unwrap();
    let handle = invocation.handle();
    let directory = Path::new(handle["directory"].as_str().unwrap());
    let before = snapshot(directory);
    assert_eq!(handle["capture_state"], "recorded");
    assert_eq!(handle["launch_observation"], "not_observed");
    assert_eq!(
        evidence::inspect(state.path(), &id.to_string()).unwrap(),
        handle
    );
    assert!(invocation.publish_outcome(None).is_err());
    assert_eq!(snapshot(directory), before);
}

#[test]
fn launch_diagnostics_preserve_failed_parsing_and_old_missing_fields() {
    for (process, expected) in [
        (Some(json!({"launch": "launched"})), "launched"),
        (Some(json!({"launch": "launch_failed"})), "launch_failed"),
        (Some(json!({"launch": "not_launched"})), "not_launched"),
        (Some(json!({"launch": "not_observed"})), "not_observed"),
        (Some(json!({})), "unknown"),
        (None, "unknown"),
    ] {
        let state = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4();
        let invocation = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
        let handle = invocation.handle();
        let directory = Path::new(handle["directory"].as_str().unwrap());
        let mut outcome = json!({"schema_version": 1, "contract": evidence::CONTRACT,
            "invocation_id": id.to_string(), "parsed_delivery": false,
            "first_failure": {"code": "claude_result_unreadable", "message": "private raw payload"}});
        if let Some(process) = process {
            outcome["process"] = process;
        }
        fs::write(
            directory.join("outcome.json"),
            serde_json::to_vec(&outcome).unwrap(),
        )
        .unwrap();
        let before = snapshot(directory);
        let observed = evidence::inspect(state.path(), &id.to_string()).unwrap();
        assert_eq!(observed["capture_state"], "recorded");
        assert_eq!(observed["launch_observation"], expected);
        assert!(!observed.to_string().contains("private raw payload"));
        assert_eq!(snapshot(directory), before);
    }
}

#[test]
fn malformed_or_foreign_outcomes_refuse_unchanged() {
    for malformed in [
        json!({"process": null}),
        json!({"process": []}),
        json!({"process": {"launch": null}}),
        json!({"process": {"launch": 1}}),
        json!({"process": {"launch": "unknown"}}),
        json!({"process": {"launch": "spawned"}}),
        json!({"invocation_id": Uuid::new_v4().to_string()}),
        json!({"schema_version": 2}),
    ] {
        let state = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4();
        let invocation = TaskEvidence::create(state.path(), id, Map::new()).unwrap();
        let handle = invocation.handle();
        let directory = Path::new(handle["directory"].as_str().unwrap());
        let mut outcome = json!({"schema_version": 1, "contract": evidence::CONTRACT,
            "invocation_id": id.to_string(), "process": {"launch": "launched"}});
        for (key, value) in malformed.as_object().unwrap() {
            outcome[key] = value.clone();
        }
        fs::write(
            directory.join("outcome.json"),
            serde_json::to_vec(&outcome).unwrap(),
        )
        .unwrap();
        let before = snapshot(directory);
        let error = evidence::inspect(state.path(), &id.to_string()).expect_err("invalid evidence");
        assert_eq!(error.code, "invocation_evidence_invalid");
        assert_eq!(snapshot(directory), before);
    }
}

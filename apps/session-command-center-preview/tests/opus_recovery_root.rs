use serde_json::{Value, json};
use session_command_center_preview::opus::jobs;
use sha2::{Digest, Sha256};
use std::fs;

const ID: &str = "a1111111-1111-4111-8111-111111111111";

#[test]
fn root_unreadable_existing_index_is_preserved_instead_of_new_admission() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    fs::create_dir_all(state.join("jobs")).unwrap();
    let key = "root-unreadable-index";
    let index = state.join("jobs").join(format!(
        "key-{}.json",
        hex::encode(Sha256::digest(key.as_bytes()))
    ));
    let missing_target = temp.path().join("missing-index-evidence.json");
    std::os::unix::fs::symlink(&missing_target, &index).unwrap();
    let args = json!({"task":"must refuse before dispatch","cwd":temp.path()});
    assert!(
        jobs::start(&state, key, args).is_err(),
        "an unreadable existing index is not absence"
    );
    assert_eq!(fs::read_link(&index).unwrap(), missing_target);
    assert!(!missing_target.exists());
}

#[test]
fn root_claim_is_durable_before_effect_and_lost_response_cannot_repeat_it() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path();
    fs::create_dir(state.join("jobs")).unwrap();
    let path = state.join("jobs").join(format!("{ID}.json"));
    fs::write(
        &path,
        serde_json::to_vec(&json!({
            "schema":1,"job_id":ID,"status":"queued","arguments":{"task":"root fixture"}
        }))
        .unwrap(),
    )
    .unwrap();
    let mut calls = 0;
    jobs::run_with_executor(state, ID, |args| {
        assert_eq!(args["task"], "root fixture");
        let stored: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(stored["status"], "running", "claim must precede effect");
        calls += 1;
        Ok(json!({"result":"delivered but never accepted"}))
    })
    .unwrap();
    let delivered = fs::read(&path).unwrap();
    jobs::run_with_executor(state, ID, |_| {
        calls += 1;
        panic!("lost caller response cannot re-invoke provider")
    })
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(fs::read(&path).unwrap(), delivered);
    let result = jobs::get(state, ID).unwrap();
    assert_eq!(result["status"], "completed");
    assert!(result.get("accepted").is_none());
}

#[test]
fn root_lost_worker_remains_unknown_and_does_not_reexecute() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path();
    fs::create_dir(state.join("jobs")).unwrap();
    let path = state.join("jobs").join(format!("{ID}.json"));
    fs::write(
        &path,
        serde_json::to_vec(&json!({
            "schema":1,"job_id":ID,"status":"running","arguments":{"task":"root fixture"}
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(jobs::get(state, ID).unwrap()["status"], "interrupted");
    jobs::run_with_executor(state, ID, |_| panic!("unknown effect cannot retry")).unwrap();
    assert_eq!(jobs::get(state, ID).unwrap()["status"], "interrupted");
}

#[test]
fn root_ready_index_with_missing_record_cannot_recreate_executed_work() {
    let temp = tempfile::tempdir().unwrap();
    let state = &temp.path().join("state");
    let key = "root-missing-published-job";
    let args = json!({"task":"do not execute","cwd":temp.path()});
    let initial = jobs::start(state, key, args.clone()).unwrap();
    let id = initial["job_id"].as_str().unwrap();
    let index = state.join("jobs").join(format!(
        "key-{}.json",
        hex::encode(Sha256::digest(key.as_bytes()))
    ));
    let record = state.join("jobs").join(format!("{id}.json"));
    fs::remove_file(&record).unwrap();
    let before = fs::read(&index).unwrap();
    assert!(jobs::start(state, key, args).is_err());
    assert_eq!(fs::read(&index).unwrap(), before);
    assert!(!record.exists());
}

#[test]
fn root_reserved_recovery_retains_the_original_admission_and_timestamp() {
    // This process is the Rust test harness, so start's detached self-spawn
    // rejects the product CLI flags and never reaches a provider.
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let args = json!({"task":"root reserve fixture","cwd":temp.path()});
    let key = "root-reserved-recovery";
    let original = jobs::start(&state, key, args.clone()).unwrap();
    let id = original["job_id"].as_str().unwrap();
    let path = state.join("jobs").join(format!("{id}.json"));
    let record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let index = state.join("jobs").join(format!(
        "key-{}.json",
        hex::encode(Sha256::digest(key.as_bytes()))
    ));
    let mut intent: Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    assert_eq!(intent["cache_admission"], record["cache_admission"]);
    assert!(intent["cache_admission"].is_object());
    assert_eq!(intent["created_at"], record["created_at"]);
    intent["submission_state"] = json!("reserved");
    fs::write(&index, serde_json::to_vec(&intent).unwrap()).unwrap();
    fs::remove_file(&path).unwrap();
    let recovered = jobs::start(&state, key, args).unwrap();
    assert_eq!(recovered["job_id"], id);
    let rebuilt: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(rebuilt["cache_admission"], record["cache_admission"]);
    assert_eq!(rebuilt["created_at"], record["created_at"]);
}

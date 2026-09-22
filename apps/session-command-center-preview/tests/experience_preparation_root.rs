//! Root-owned acceptance examples frozen before the candidate implementation.
use serde_json::{Value, json};
use session_command_center_preview::learning::LearningCycle;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn fixture() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}
fn event(id: &str, project: &str) -> Value {
    let actor = json!({"role":"implement","manufacturer":"test","provider":"test",
        "model_requested":"test","model_observed":"unknown","effort_requested":"high",
        "effort_observed":"unknown","harness":"test","harness_version":"1"});
    json!({"schema_version":1,"experience_id":id,"recorded_at":"2026-09-20T16:00:00Z",
        "project":project,"task_family":"runtime-preflight","task_contract_digest":"a".repeat(64),
        "brief_digest":"b".repeat(64),"direction":{"setters":[actor.clone()],"executor":actor,"reviewers":[]},
        "prior_experience_id":null,"intervention":"Fixture","prediction":null,
        "outcome":{"status":"failed","cause":"environment","summary":"Missing source access"},
        "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":null,"root_review_ms":null},
        "evidence_refs":["test:fixture"],"tags":["fixture"]})
}
fn card() -> Value {
    json!({"card_id":"card-access","card_version":1,"project":"scalens","task_family":"backlog-execution",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,
        "when":"Новое задание","instruction":"Если доступ закрыт, то передай текст источника.",
        "failure_prevented":"Повтор отказа доступа","evidence_ids":["incident-access"],
        "evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: другой исполнитель",
        "tags":["advisory-capsule","fixture"]})
}
fn request() -> Value {
    json!({"schema_version":1,"target":{"project":"scalens","task_family":"backlog-execution","direction":null},"byte_budget":2048})
}
fn catalog() -> Value {
    json!({"schema_version":1,"candidates":[card()]})
}

#[test]
fn stored_operational_failure_becomes_task_advice_without_caller_history() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    let result = cycle.prepare_experience(&request(), &catalog()).unwrap();
    assert_eq!(result["capsule"]["selected"], json!([card()]));
    assert!(
        result["brief_text"]
            .as_str()
            .unwrap()
            .contains("Если доступ закрыт")
    );
    assert_eq!(
        result["capsule"]["history_basis"]["non_accepted_experience_ids"],
        json!(["incident-access"])
    );
    assert_eq!(result["policy_effect"], "none");
    assert_eq!(
        result["request_digest"],
        session_command_center_preview::brief::digest(&request()).unwrap()
    );
    assert_eq!(
        result["preparation_kind"],
        "advisory_experience_preparation"
    );
    assert_eq!(
        result,
        cycle.prepare_experience(&request(), &catalog()).unwrap()
    );
    // A real different budget must change the request binding.
    let mut req = request();
    req["byte_budget"] = json!(4096);
    assert_ne!(
        result["request_digest"],
        cycle.prepare_experience(&req, &catalog()).unwrap()["request_digest"]
    );
}

#[test]
fn cli_consumer_reads_database_and_renders_same_preparation() {
    use std::process::Command;
    let dir = fixture();
    let state = dir.path().join("state");
    let cycle = LearningCycle::new(&state);
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    let req = dir.path().join("request.json");
    let cat = dir.path().join("catalog.json");
    fs::write(&req, serde_json::to_vec(&request()).unwrap()).unwrap();
    fs::write(&cat, serde_json::to_vec(&catalog()).unwrap()).unwrap();
    let invoke = |format: &str| {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["learning", "experience-prepare", "--request"])
            .arg(&req)
            .arg("--catalog")
            .arg(&cat)
            .arg("--state-root")
            .arg(&state)
            .args(["--format", format])
            .output()
            .unwrap()
    };
    let json_output = invoke("json");
    assert!(json_output.status.success());
    let actual: Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(
        actual,
        cycle.prepare_experience(&request(), &catalog()).unwrap()
    );
    let text_output = invoke("text");
    assert!(text_output.status.success());
    assert_eq!(
        String::from_utf8(text_output.stdout).unwrap(),
        format!("{}\n", actual["brief_text"].as_str().unwrap())
    );
    assert!(!invoke("brief").status.success());
}
#[test]
fn missing_state_produces_visible_omission_without_creating_it() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let result = LearningCycle::new(&root)
        .prepare_experience(&request(), &catalog())
        .unwrap();
    assert!(!root.exists());
    assert_eq!(result["capsule"]["selected"], json!([]));
    assert_eq!(
        result["capsule"]["omitted"][0]["reason"],
        "evidence_not_in_history"
    );
}
#[test]
fn existing_empty_directory_stays_empty() {
    let dir = fixture();
    LearningCycle::new(dir.path())
        .prepare_experience(&request(), &catalog())
        .unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
#[test]
fn foreign_project_cannot_supply_evidence_and_store_is_not_mutated() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    cycle
        .record_experience(&event("incident-access", "foreign"))
        .unwrap();
    let db = dir.path().join("experience.sqlite3");
    fs::set_permissions(&db, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read(&db).unwrap();
    let result = cycle.prepare_experience(&request(), &catalog()).unwrap();
    assert_eq!(result["capsule"]["selected"], json!([]));
    assert_eq!(result["capsule"]["history_basis"]["record_count"], 0);
    assert_eq!(before, fs::read(&db).unwrap());
    assert_eq!(
        fs::metadata(&db).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert!(!dir.path().join("delegation-lessons.json").exists());
}
#[test]
fn closed_contract_and_malformed_irrelevant_card_refuse_before_store_creation() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let cycle = LearningCycle::new(&root);
    let mut bad = request();
    bad["surprise"] = json!(true);
    assert!(cycle.prepare_experience(&bad, &catalog()).is_err());
    let mut bad = catalog();
    bad["candidates"][0]["project"] = json!("foreign");
    bad["candidates"][0]["instruction"] = json!(7);
    assert!(cycle.prepare_experience(&request(), &bad).is_err());
    assert!(!root.exists());
}
#[test]
fn too_many_sources_is_an_error_not_silent_truncation() {
    let dir = fixture();
    let mut cards = Vec::new();
    for i in 0..17 {
        let mut c = card();
        c["card_id"] = json!(format!("card-source-{i}"));
        c["evidence_ids"] = json!((0..6).map(|j| format!("src-{i}-{j}")).collect::<Vec<_>>());
        cards.push(c);
    }
    let result = LearningCycle::new(dir.path().join("absent"))
        .prepare_experience(&request(), &json!({"schema_version":1,"candidates":cards}));
    assert!(result.is_err());
    assert!(!dir.path().join("absent").exists());
}
#[test]
fn future_schema_preserves_bytes_and_permissions() {
    let dir = fixture();
    let path = dir.path().join("experience.sqlite3");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA user_version=99;").unwrap();
    drop(conn);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(
        LearningCycle::new(dir.path())
            .prepare_experience(&request(), &catalog())
            .is_err()
    );
    assert_eq!(before, fs::read(&path).unwrap());
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

fn required_catalog() -> Value {
    json!({"schema_version":2,"candidates":[card()],
        "required_cards":[{"card_id":"card-access","card_version":1}]})
}

#[test]
fn required_rule_reaches_real_cli_and_keeps_v1_unchanged() {
    let dir = fixture();
    let state = dir.path().join("state");
    let cycle = LearningCycle::new(&state);
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    let legacy = cycle.prepare_experience(&request(), &catalog()).unwrap();
    let result = cycle
        .prepare_experience(&request(), &required_catalog())
        .unwrap();
    assert_eq!(result["capsule"], legacy["capsule"]);
    assert_eq!(result["brief_text"], legacy["brief_text"]);
    assert_eq!(
        result["preparation_kind"],
        "required_experience_preparation"
    );
    assert_eq!(
        result["required_cards"],
        required_catalog()["required_cards"]
    );
    assert_eq!(result["policy_effect"], "none");
    assert!(legacy.get("required_cards").is_none());
    let req = dir.path().join("request.json");
    let cat = dir.path().join("catalog.json");
    fs::write(&req, serde_json::to_vec(&request()).unwrap()).unwrap();
    fs::write(&cat, serde_json::to_vec(&required_catalog()).unwrap()).unwrap();
    let invoke = |format: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["learning", "experience-prepare", "--request"])
            .arg(&req)
            .arg("--catalog")
            .arg(&cat)
            .arg("--state-root")
            .arg(&state)
            .args(["--format", format])
            .output()
            .unwrap()
    };
    let output = invoke("json");
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        result
    );
    let mut short = request();
    short["byte_budget"] = json!(256);
    fs::write(&req, serde_json::to_vec(&short).unwrap()).unwrap();
    for format in ["json", "text"] {
        let refused = invoke(format);
        assert_eq!(refused.status.code(), Some(2));
        assert!(refused.stdout.is_empty());
        let error = String::from_utf8(refused.stderr).unwrap();
        assert!(
            error.contains("card-access") && error.contains("exceeds_byte_budget"),
            "{error}"
        );
    }
}

#[test]
fn required_missing_source_is_refusal_without_store_creation() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let error = LearningCycle::new(&root)
        .prepare_experience(&request(), &required_catalog())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("card-access") && error.contains("evidence_not_in_history"),
        "{error}"
    );
    assert!(!root.exists());
}

#[test]
fn required_does_not_bypass_project_or_family_scope() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    for (field, reason) in [
        ("project", "project_mismatch"),
        ("task_family", "task_family_mismatch"),
    ] {
        let mut req = request();
        req["target"][field] = json!("another");
        let error = cycle
            .prepare_experience(&req, &required_catalog())
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn required_version_cannot_silently_upgrade() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    let mut cat = required_catalog();
    let mut newer = card();
    newer["card_version"] = json!(2);
    cat["candidates"].as_array_mut().unwrap().push(newer);
    let error = cycle
        .prepare_experience(&request(), &cat)
        .unwrap_err()
        .to_string();
    assert!(error.contains("superseded_by_higher_version"), "{error}");
    cat["required_cards"][0]["card_version"] = json!(2);
    assert!(cycle.prepare_experience(&request(), &cat).is_ok());
}

#[test]
fn required_is_explicit_delivery_not_priority_or_truncation() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    cycle
        .record_experience(&event("incident-access", "scalens"))
        .unwrap();
    let mut cat = required_catalog();
    let mut first = card();
    first["card_id"] = json!("card-aaa");
    cat["candidates"].as_array_mut().unwrap().push(first);
    let mut req = request();
    let single_bytes = session_command_center_preview::brief::canonical_json(&card())
        .unwrap()
        .len();
    req["byte_budget"] = json!(single_bytes);
    let error = cycle
        .prepare_experience(&req, &cat)
        .unwrap_err()
        .to_string();
    assert!(error.contains("exceeds_remaining_budget"), "{error}");
    assert!(cycle.prepare_experience(&request(), &cat).is_ok());
}

#[test]
fn malformed_required_contract_never_opens_store() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let cycle = LearningCycle::new(&root);
    let mut bad = Vec::new();
    for value in [
        json!(null),
        json!([]),
        json!([{}]),
        json!([{"card_id":"card-access","card_version":1,"extra":true}]),
        json!([{"card_id":"card-access","card_version":0}]),
        json!([{"card_id":"card-access","card_version":1.0}]),
        json!([{"card_id":"card-unknown","card_version":1}]),
        json!([{"card_id":"card-access","card_version":2}]),
        json!([{"card_id":"card-access","card_version":1},{"card_id":"card-access","card_version":1}]),
    ] {
        let mut cat = required_catalog();
        cat["required_cards"] = value;
        bad.push(cat);
    }
    let mut missing = required_catalog();
    missing.as_object_mut().unwrap().remove("required_cards");
    bad.push(missing);
    let mut old = required_catalog();
    old["schema_version"] = json!(1);
    bad.push(old);
    for cat in bad {
        assert!(cycle.prepare_experience(&request(), &cat).is_err(), "{cat}");
        assert!(!root.exists());
    }
}

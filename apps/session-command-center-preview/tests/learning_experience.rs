use serde_json::{Value, json};
use session_command_center_preview::learning::{LearningCycle, LearningError};
use std::fs;

fn actor(model: &str, role: &str, effort: &str) -> Value {
    json!({"role":role,"manufacturer":"test-vendor","provider":"test-provider",
        "model_requested":model,"model_observed":model,
        "effort_requested":effort,"effort_observed":effort,
        "harness":"test-harness","harness_version":"1"})
}

fn observation(id: &str) -> Value {
    json!({"schema_version":1,"experience_id":id,"recorded_at":"2026-09-20T15:00:00Z",
        "project":"scalens","task_family":"experience-storage",
        "task_contract_digest":"a".repeat(64),"brief_digest":"b".repeat(64),
        "direction":{"setters":[actor("astra","set_brief","high")],
          "executor":actor("flash","implement","max"),"reviewers":[actor("astra","accept","high")]},
        "prior_experience_id":null,
        "intervention":"Include discriminating examples before implementation",
        "prediction":"Fewer misunderstandings; magnitude unknown",
        "outcome":{"status":"failed","cause":"brief","summary":"Missing contract example"},
        "cost":{"reported_usd":null,"estimated_usd":0.002,"wall_ms":1200,"root_review_ms":null},
        "evidence_refs":["pilot:source"],"tags":["reverse-brief"]})
}

fn fixture() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

#[test]
fn records_failed_experience_and_reads_it_after_reopening() {
    let dir = fixture();
    let record = observation("exp-first");
    let receipt = LearningCycle::new(dir.path())
        .record_experience(&record)
        .unwrap();
    assert_eq!(receipt["inserted"], true);
    let result = LearningCycle::new(dir.path())
        .query_experiences(&json!({
            "project":"scalens","task_family":"experience-storage","direction":null,"limit":20
        }))
        .unwrap();
    assert_eq!(result["records"].as_array().unwrap().len(), 1);
    assert_eq!(result["records"][0], record);
    assert_eq!(result["policy_effect"], "none");
    assert!(!dir.path().join("delegation-events.jsonl").exists());
    assert!(!dir.path().join("delegation-lessons.json").exists());
}

#[test]
fn offline_private_database_copy_restores_history_without_changing_source() {
    use fs2::FileExt;
    use rusqlite::{Connection, OpenFlags};
    use session_command_center_preview::brief::{canonical_json, digest};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let source = fixture();
    let restored = fixture();
    let cycle = LearningCycle::new(source.path());
    let mut failed = observation("exp-01-failed");
    failed["direction"] = chain();
    failed["direction"]["executor"]["model_observed"] = json!("unknown");
    let mut retry = failed.clone();
    retry["experience_id"] = json!("exp-02-retry");
    retry["prior_experience_id"] = failed["experience_id"].clone();
    retry["outcome"]["status"] = json!("accepted");
    let mut foreign = observation("exp-03-foreign");
    foreign["project"] = json!("other");
    let events = [failed, retry, foreign];
    let receipts: Vec<_> = events
        .iter()
        .map(|event| cycle.record_experience(event).unwrap())
        .collect();
    let expected = cycle.query_experiences(&query(Value::Null, 20)).unwrap();
    assert_eq!(expected["records"], json!([events[0], events[1]]));
    // LearningCycle methods close their SQLite connections before returning.
    drop(cycle);

    // Coordinate with the real learning owner, without creating a second lock.
    let source_lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(source.path().join(".delegation-learning.lock"))
        .unwrap();
    source_lock.try_lock_exclusive().unwrap();
    let source_path = source.path().join("experience.sqlite3");
    let restored_path = restored.path().join("experience.sqlite3");
    let metadata = fs::symlink_metadata(&source_path).unwrap();
    assert!(metadata.file_type().is_file());
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    assert_eq!(
        fs::metadata(source.path()).unwrap().permissions().mode() & 0o777,
        0o700
    );
    for suffix in ["-journal", "-wal", "-shm"] {
        assert!(
            !source
                .path()
                .join(format!("experience.sqlite3{suffix}"))
                .exists()
        );
    }
    assert_eq!(fs::read_dir(restored.path()).unwrap().count(), 0);
    fs::set_permissions(restored.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let before = fs::read(&source_path).unwrap();
    fs::copy(&source_path, &restored_path).unwrap();
    fs::File::open(&restored_path).unwrap().sync_all().unwrap();
    fs::File::open(restored.path()).unwrap().sync_all().unwrap();
    assert_eq!(fs::read(&restored_path).unwrap(), before);
    let metadata = fs::symlink_metadata(&restored_path).unwrap();
    assert!(metadata.file_type().is_file());
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);

    // Compare stored canonical bytes and digests, not just decoded JSON values.
    let db = Connection::open_with_flags(&restored_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    for (event, receipt) in events.iter().zip(&receipts) {
        let stored: (String, String, String, String) = db
            .query_row(
                "SELECT payload, record_digest, direction_digest, project FROM experiences WHERE experience_id = ?1",
                [event["experience_id"].as_str().unwrap()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(stored.0, canonical_json(event).unwrap());
        assert_eq!(stored.1, digest(event).unwrap());
        assert_eq!(stored.2, digest(&event["direction"]).unwrap());
        assert_eq!(stored.3, event["project"].as_str().unwrap());
        assert_eq!(stored.1, receipt["record_digest"].as_str().unwrap());
        assert_eq!(stored.2, receipt["direction_digest"].as_str().unwrap());
    }
    drop(db);

    let recovered = LearningCycle::new(restored.path());
    assert_eq!(
        recovered
            .query_experiences(&query(Value::Null, 20))
            .unwrap(),
        expected
    );
    assert_eq!(
        recovered
            .query_experiences(&query(events[0]["direction"].clone(), 20))
            .unwrap()["records"],
        json!([events[0], events[1]])
    );
    let mut foreign_query = query(Value::Null, 20);
    foreign_query["project"] = json!("other");
    assert_eq!(
        recovered.query_experiences(&foreign_query).unwrap()["records"],
        json!([events[2]])
    );
    for (event, receipt) in events.iter().zip(&receipts) {
        let replay = recovered.record_experience(event).unwrap();
        assert_eq!(replay["inserted"], false);
        assert_eq!(replay["record_digest"], receipt["record_digest"]);
        assert_eq!(replay["direction_digest"], receipt["direction_digest"]);
    }
    let mut conflict = events[0].clone();
    conflict["cost"]["reported_usd"] = json!(0.01);
    assert!(matches!(
        recovered.record_experience(&conflict),
        Err(LearningError::Contract(_))
    ));
    assert_eq!(
        recovered
            .query_experiences(&query(Value::Null, 20))
            .unwrap(),
        expected
    );
    assert_eq!(fs::read(&source_path).unwrap(), before);
    assert_eq!(fs::read(&restored_path).unwrap(), before);
    for root in [source.path(), restored.path()] {
        for suffix in ["-journal", "-wal", "-shm"] {
            assert!(!root.join(format!("experience.sqlite3{suffix}")).exists());
        }
    }
    FileExt::unlock(&source_lock).unwrap();
}

#[test]
fn refusing_future_schema_preserves_file_bytes_and_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture();
    let path = dir.path().join("experience.sqlite3");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA user_version=99;").unwrap();
    drop(conn);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read(&path).unwrap();
    let cycle = LearningCycle::new(dir.path());
    assert!(cycle.record_experience(&observation("exp-future")).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

fn query(direction: Value, limit: u64) -> Value {
    json!({"project":"scalens","task_family":"experience-storage","direction":direction,"limit":limit})
}

#[test]
fn replay_is_idempotent_but_changed_record_cannot_replace_history() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    let mut event = observation("exp-replay");
    let first = cycle.record_experience(&event).unwrap();
    let replay = cycle.record_experience(&event).unwrap();
    assert_eq!(replay["inserted"], false);
    assert_eq!(replay["record_digest"], first["record_digest"]);
    event["outcome"]["status"] = json!("accepted");
    assert!(cycle.record_experience(&event).is_err());
    let rows = cycle.query_experiences(&query(Value::Null, 20)).unwrap();
    assert_eq!(rows["records"][0]["outcome"]["status"], "failed");
}

#[test]
fn exact_direction_keeps_efforts_roles_reviewers_and_ordered_joint_authorship_distinct() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    let base = observation("exp-base");
    cycle.record_experience(&base).unwrap();
    let mut variants = Vec::new();
    for (pointer, value) in [
        ("/direction/setters/0/model_observed", "opus"),
        ("/direction/executor/effort_requested", "high"),
        ("/direction/executor/effort_observed", "unknown"),
        ("/direction/executor/role", "critique"),
        ("/direction/reviewers/0/model_observed", "opus"),
        ("/direction/executor/harness_version", "2"),
    ] {
        let mut v = base.clone();
        *v.pointer_mut(pointer).unwrap() = json!(value);
        variants.push(v);
    }
    let mut joint = base.clone();
    joint["direction"]["setters"] = json!([
        actor("opus", "set_brief", "high"),
        actor("astra", "edit_brief", "high")
    ]);
    variants.push(joint.clone());
    joint["direction"]["setters"]
        .as_array_mut()
        .unwrap()
        .reverse();
    variants.push(joint);
    let mut reviewed = base.clone();
    reviewed["direction"]["reviewers"] = json!([
        actor("opus", "critique", "high"),
        actor("astra", "accept", "high")
    ]);
    variants.push(reviewed.clone());
    reviewed["direction"]["reviewers"]
        .as_array_mut()
        .unwrap()
        .reverse();
    variants.push(reviewed);
    for (i, mut event) in variants.into_iter().enumerate() {
        event["experience_id"] = json!(format!("exp-var-{i}"));
        cycle.record_experience(&event).unwrap();
        let exact = cycle
            .query_experiences(&query(event["direction"].clone(), 20))
            .unwrap();
        assert_eq!(exact["records"].as_array().unwrap(), &vec![event]);
    }
    let exact = cycle
        .query_experiences(&query(base["direction"].clone(), 20))
        .unwrap();
    assert_eq!(exact["records"].as_array().unwrap(), &vec![base]);
    let history = cycle.query_experiences(&query(Value::Null, 20)).unwrap();
    assert_eq!(history["records"].as_array().unwrap().len(), 11);
    assert_eq!(
        history["match_basis"],
        "relevant_history_not_comparable_evidence"
    );
}

#[test]
fn retry_retains_failure_unknown_costs_and_requires_same_project_predecessor() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    let failed = observation("exp-01");
    cycle.record_experience(&failed).unwrap();
    let mut retry = observation("exp-02");
    retry["prior_experience_id"] = json!("exp-01");
    retry["outcome"]["status"] = json!("accepted");
    cycle.record_experience(&retry).unwrap();
    let rows = cycle.query_experiences(&query(Value::Null, 20)).unwrap();
    assert_eq!(rows["records"], json!([failed, retry]));
    assert!(rows["records"][0]["cost"]["reported_usd"].is_null());
    retry["experience_id"] = json!("exp-03");
    retry["project"] = json!("foreign");
    assert!(cycle.record_experience(&retry).is_err());
    retry["project"] = json!("scalens");
    retry["prior_experience_id"] = json!("missing");
    assert!(cycle.record_experience(&retry).is_err());
    retry["prior_experience_id"] = retry["experience_id"].clone();
    assert!(cycle.record_experience(&retry).is_err());
    assert_eq!(
        cycle.query_experiences(&query(Value::Null, 20)).unwrap()["records"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn invalid_records_and_queries_have_no_database_side_effect() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let cycle = LearningCycle::new(&root);
    for (pointer, value) in [
        ("/schema_version", json!(99)),
        ("/brief_digest", json!("not-sha")),
        ("/recorded_at", json!("not-date")),
        ("/cost/reported_usd", json!(-0.1)),
        ("/cost/wall_ms", json!(1.5)),
        ("/direction/setters", json!([])),
        ("/direction/executor/model_observed", json!("bad\u{0}value")),
        ("/evidence_refs", json!([])),
    ] {
        let mut invalid = observation("exp-invalid");
        *invalid.pointer_mut(pointer).unwrap() = value;
        assert!(cycle.record_experience(&invalid).is_err(), "{pointer}");
    }
    for pointer in ["", "/direction", "/direction/executor", "/cost", "/outcome"] {
        let mut invalid = observation("exp-invalid");
        invalid
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("surprise".into(), json!(true));
        assert!(cycle.record_experience(&invalid).is_err(), "{pointer}");
    }
    for limit in [0, 101] {
        assert!(cycle.query_experiences(&query(Value::Null, limit)).is_err());
    }
    let mut invalid = query(Value::Null, 20);
    invalid["unknown"] = json!(true);
    assert!(cycle.query_experiences(&invalid).is_err());
    assert!(!root.exists());
}

#[test]
fn bounded_query_marks_truncation_and_never_exposes_another_project() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    assert_eq!(
        cycle.query_experiences(&query(Value::Null, 20)).unwrap()["records"],
        json!([])
    );
    assert!(!dir.path().join("experience.sqlite3").exists());
    for id in ["exp-c", "exp-a", "exp-b"] {
        cycle.record_experience(&observation(id)).unwrap();
    }
    let mut other = observation("exp-foreign");
    other["project"] = json!("other");
    cycle.record_experience(&other).unwrap();
    let rows = cycle.query_experiences(&query(Value::Null, 2)).unwrap();
    assert_eq!(rows["truncated"], true);
    assert_eq!(rows["records"][0]["experience_id"], "exp-a");
    assert_eq!(rows["records"][1]["experience_id"], "exp-b");
    assert_eq!(
        cycle.query_experiences(&query(Value::Null, 3)).unwrap()["truncated"],
        false
    );
}

#[test]
fn corrupt_or_foreign_database_and_symlink_companions_are_preserved_and_rejected() {
    use std::os::unix::fs::symlink;
    for corrupt in [true, false] {
        let dir = fixture();
        let path = dir.path().join("experience.sqlite3");
        if corrupt {
            fs::write(&path, b"not a database").unwrap();
        } else {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE foreign_data(value TEXT);")
                .unwrap();
        }
        let before = fs::read(&path).unwrap();
        let cycle = LearningCycle::new(dir.path());
        assert!(cycle.record_experience(&observation("exp-test")).is_err());
        assert!(cycle.query_experiences(&query(Value::Null, 20)).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let dir = fixture();
        let cycle = LearningCycle::new(dir.path());
        if !suffix.is_empty() {
            cycle
                .record_experience(&observation("exp-existing"))
                .unwrap();
        }
        let target = dir.path().join("retained");
        fs::write(&target, b"retain this").unwrap();
        symlink(
            &target,
            dir.path().join(format!("experience.sqlite3{suffix}")),
        )
        .unwrap();
        assert!(cycle.record_experience(&observation("exp-new")).is_err());
        assert!(cycle.query_experiences(&query(Value::Null, 20)).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"retain this");
    }
}

#[test]
fn cli_rejects_extra_flags_before_recording_then_roundtrips() {
    use std::process::Command;
    let dir = fixture();
    let root = dir.path().join("state");
    let event_path = dir.path().join("event.json");
    fs::write(
        &event_path,
        serde_json::to_vec(&observation("exp-cli")).unwrap(),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-record", "--state-root"])
        .arg(&root)
        .arg("--event")
        .arg(&event_path)
        .args(["--surprise", "true"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!root.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-record", "--state-root"])
        .arg(&root)
        .arg("--event")
        .arg(&event_path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(receipt["inserted"], true);
    let query_path = dir.path().join("query.json");
    fs::write(
        &query_path,
        serde_json::to_vec(&query(Value::Null, 20)).unwrap(),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-query", "--state-root"])
        .arg(&root)
        .arg("--query")
        .arg(query_path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let rows: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows["records"][0]["experience_id"], "exp-cli");
}

/// An actor whose observed identity is recorded separately from the request.
fn observed(model: &str, role: &str, requested: &str, observed: &str) -> Value {
    json!({"role":role,"manufacturer":"test-vendor","provider":"test-provider",
        "model_requested":model,"model_observed":model,
        "effort_requested":requested,"effort_observed":observed,
        "harness":"test-harness","harness_version":"1"})
}

/// Opus set the brief at requested high and actually ran xhigh, Astra edited it,
/// Flash implemented at requested max with an unobserved effort.
fn chain() -> Value {
    json!({"setters":[observed("opus","set_brief","high","xhigh"),
            observed("astra","edit_brief","high","high")],
        "executor":observed("flash","implement","max","unknown"),
        "reviewers":[observed("astra","accept","high","high")]})
}

fn chain_card(scope: &str) -> Value {
    let exact = scope == "exact_direction";
    json!({"card_id":if exact {"card-chain"} else {"card-chain-hypothesis"},"card_version":1,
        "project":"scalens","task_family":"experience-storage","scope":scope,
        "direction_source_experience_id":if exact {json!("exp-chain")} else {Value::Null},
        "when":"Та же цепочка постановки","instruction":"Если цепочка та же, то передай пример.",
        "failure_prevented":"Пропущенный пример","evidence_ids":["exp-chain"],
        "evidence_strength":"observed_single_trial","uncertainty":"гипотеза: одна попытка",
        "tags":["advisory-capsule","direction"]})
}

fn chain_request(direction: Value) -> Value {
    json!({"schema_version":1,"byte_budget":4096,
        "target":{"project":"scalens","task_family":"experience-storage","direction":direction}})
}

/// A declared exact card follows the whole ordered chain. Reordering or dropping
/// a setter, copying the requested effort into the observed one, or changing the
/// worker's role or effort is a different direction: the advisory catalog
/// reports the omission, and the declared delivery refuses to hand back a brief.
/// A selector that compares only the executor, sorts setters or ignores the
/// observed effort selects the card and fails here.
#[test]
fn required_exact_card_follows_ordered_setters_worker_role_and_observed_effort() {
    let dir = fixture();
    let cycle = LearningCycle::new(dir.path());
    let mut source = observation("exp-chain");
    source["direction"] = chain();
    cycle.record_experience(&source).unwrap();
    let candidates = json!([
        chain_card("exact_direction"),
        chain_card("transferable_hypothesis")
    ]);
    let advisory = json!({"schema_version":1,"candidates":candidates});
    let required = json!({"schema_version":2,"candidates":candidates,
        "required_cards":[{"card_id":"card-chain","card_version":1}]});

    let exact = cycle
        .prepare_experience(&chain_request(chain()), &required)
        .unwrap();
    assert_eq!(exact["preparation_kind"], "required_experience_preparation");
    assert_eq!(exact["policy_effect"], "none");
    assert_eq!(
        exact["capsule"]["selected"][0],
        chain_card("exact_direction")
    );
    assert!(
        exact["brief_text"]
            .as_str()
            .unwrap()
            .contains("card-chain v1 (exact_direction")
    );

    let mut variants = Vec::new();
    let mut reordered = chain();
    reordered["setters"].as_array_mut().unwrap().reverse();
    variants.push(("reordered setters", reordered));
    let mut dropped = chain();
    dropped["setters"].as_array_mut().unwrap().truncate(1);
    variants.push(("dropped editing setter", dropped));
    let mut copied = chain();
    copied["setters"][0]["effort_observed"] = json!("high");
    variants.push(("requested effort copied into observed", copied));
    let mut role = chain();
    role["executor"]["role"] = json!("critique");
    variants.push(("worker role", role));
    let mut effort = chain();
    effort["executor"]["effort_requested"] = json!("xhigh");
    variants.push(("worker effort", effort));

    for (label, direction) in variants {
        let request = chain_request(direction);
        let listed = cycle.prepare_experience(&request, &advisory).unwrap();
        assert_eq!(
            listed["capsule"]["selected"],
            json!([chain_card("transferable_hypothesis")]),
            "{label}: only the hypothesis may transfer"
        );
        assert_eq!(
            listed["capsule"]["omitted"][0]["card_id"], "card-chain",
            "{label}"
        );
        assert_eq!(
            listed["capsule"]["omitted"][0]["reason"], "direction_mismatch_exact_scope",
            "{label}"
        );
        match cycle.prepare_experience(&request, &required) {
            Err(LearningError::Contract(message)) => assert!(
                message.contains("card-chain")
                    && message.contains("direction_mismatch_exact_scope"),
                "{label}: {message}"
            ),
            other => panic!("{label}: a declared exact card was not refused: {other:?}"),
        }
    }

    // The real CLI consumer refuses the reordered chain the same way.
    let mut reordered = chain();
    reordered["setters"].as_array_mut().unwrap().reverse();
    let request_path = dir.path().join("request.json");
    let catalog_path = dir.path().join("catalog.json");
    fs::write(
        &request_path,
        serde_json::to_vec(&chain_request(reordered)).unwrap(),
    )
    .unwrap();
    fs::write(&catalog_path, serde_json::to_vec(&required).unwrap()).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-prepare", "--request"])
        .arg(&request_path)
        .arg("--catalog")
        .arg(&catalog_path)
        .arg("--state-root")
        .arg(dir.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("direction_mismatch_exact_scope"));
}

/// A later review of the same attempt cannot rewrite it under the same ID: a
/// changed measured cost, an added review time or an unknown identity filled in
/// with the requested value is a conflict, and the measured record survives
/// reopening exactly as it was first stored. A store that merges metadata into
/// an existing row, or compares only identity and outcome, fails here.
#[test]
fn same_id_revision_cannot_rewrite_measured_cost_or_fill_unknown_identity() {
    let dir = fixture();
    let mut attempt = observation("exp-measured");
    attempt["direction"]["executor"]["model_observed"] = json!("unknown");
    attempt["direction"]["executor"]["effort_observed"] = json!("unknown");
    let first = LearningCycle::new(dir.path())
        .record_experience(&attempt)
        .unwrap();
    let replay = LearningCycle::new(dir.path())
        .record_experience(&attempt)
        .unwrap();
    assert_eq!(replay["inserted"], false);
    assert_eq!(replay["record_digest"], first["record_digest"]);

    for (pointer, value) in [
        ("/cost/wall_ms", json!(1500)),
        ("/cost/root_review_ms", json!(300)),
        ("/cost/reported_usd", json!(0.0)),
        ("/direction/executor/effort_observed", json!("max")),
        ("/direction/executor/model_observed", json!("flash")),
    ] {
        let mut revision = attempt.clone();
        *revision.pointer_mut(pointer).unwrap() = value;
        assert!(
            matches!(
                LearningCycle::new(dir.path()).record_experience(&revision),
                Err(LearningError::Contract(_))
            ),
            "{pointer} rewrote an immutable observation"
        );
    }

    let rows = LearningCycle::new(dir.path())
        .query_experiences(&query(Value::Null, 20))
        .unwrap();
    assert_eq!(rows["records"], json!([attempt]));
    assert!(rows["records"][0]["cost"]["reported_usd"].is_null());
    assert!(rows["records"][0]["cost"]["root_review_ms"].is_null());
    assert_eq!(
        rows["records"][0]["direction"]["executor"]["effort_observed"],
        "unknown"
    );
}

/// The experience store keeps its own closed outcome vocabulary. The job's
/// delivery status, the settlement status and the feedback verdict are not
/// experience statuses, so none of them can be copied in as a result; an
/// unattributed cause stays `unknown`.
#[test]
fn experience_outcome_refuses_delivery_settlement_and_feedback_vocabulary() {
    let dir = fixture();
    let root = dir.path().join("absent");
    let cycle = LearningCycle::new(&root);
    for status in ["completed", "delivered", "accepted_first_pass", "rejected"] {
        let mut foreign = observation("exp-vocabulary");
        foreign["outcome"]["status"] = json!(status);
        assert!(
            matches!(
                cycle.record_experience(&foreign),
                Err(LearningError::Contract(_))
            ),
            "{status} was accepted as an experience status"
        );
    }
    assert!(!root.exists(), "a refused status created the store");
    let mut unattributed = observation("exp-vocabulary");
    unattributed["outcome"]["cause"] = json!("unknown");
    assert_eq!(
        cycle.record_experience(&unattributed).unwrap()["inserted"],
        true
    );
}

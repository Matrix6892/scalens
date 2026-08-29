use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome, PreparedDelegation};
use tempfile::TempDir;

const NOW: &str = "2026-08-23T12:00:00Z";
const ACTIVATED_AT: &str = "2026-08-23T11:00:00Z";
const EXPIRES_AT: &str = "2026-09-23T00:00:00Z";
const ROUTE: &str = "dsh-pro-native";

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn manifest() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/deepseek-harness-orchestrator/assets/capability-profiles.json"
    ))
    .expect("manifest fixture")
}

fn packet(packet_id: &str, task_family: &str) -> Value {
    json!({
        "schema_version": 1,
        "packet_id": packet_id,
        "task_family": task_family,
        "outcome": "Return one bounded tested artifact.",
        "deliverables": ["One artifact"],
        "non_goals": ["No remote effects"],
        "constraints": ["Use the frozen route"],
        "acceptance_oracles": ["The fixture check passes"],
        "context_plan": {
            "must_know": ["fixture contract"],
            "may_discover": ["fixture source"],
            "excluded": ["credentials"],
            "relevant_failures": ["unbound lesson prose"],
        },
        "authority": {
            "acceptance_owner": "GPT-5.6 Sol",
            "worker_may_decide": ["fixture implementation details"],
        },
        "stop_conditions": ["Route identity becomes unknown"],
    })
}

fn request(project: &str, task_family: &str) -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": project,
        "policy_namespace": "fixture-policy-v1",
        "task_family": task_family,
        "provider": "deepseek-official",
        "model": "deepseek-v4-pro",
        "harness": "deepseek-harness",
        "profile": "orchestration-full",
        "reasoning": "max",
        "harness_release": "dsh-v0.1.0-rc.7",
        "agent_mode": "dsh-headless-native",
        "brief_version": "orch-brief-v2",
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": "implementation",
        "runtime_host_route_id": ROUTE,
    })
}

fn observation(index: u8, project: &str) -> Value {
    let request = request(project, "flow-family");
    json!({
        "schema_version": 2,
        "ts": format!("2026-08-23T10:0{index}:00Z"),
        "deployment_namespace": request["deployment_namespace"],
        "owner_namespace": request["owner_namespace"],
        "project_namespace": request["project_namespace"],
        "policy_namespace": request["policy_namespace"],
        "task_family": request["task_family"],
        "provider": request["provider"],
        "model": request["model"],
        "harness": request["harness"],
        "profile": request["profile"],
        "reasoning": request["reasoning"],
        "harness_release": request["harness_release"],
        "agent_mode": request["agent_mode"],
        "brief_version": request["brief_version"],
        "understanding_policy": request["understanding_policy"],
        "toolchain_epoch": request["toolchain_epoch"],
        "context_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "skill_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": format!("{value:064x}", value = index + 1),
            "final_receipt_digest": format!("{value:064x}", value = index + 11),
            "packet_digest": format!("{value:064x}", value = index + 21),
            "task_role": request["task_role"],
            "logical_parent_packet_id": format!("evidence-packet-{index}"),
            "runtime_host_route_id": request["runtime_host_route_id"],
        },
        "outcome": "rejected",
        "gate_covered": false,
        "critic_covered": false,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    })
}

fn lesson(version: &str) -> Value {
    json!({
        "version": version,
        "cause": "Selected lesson prose was not bound to its attempt.",
        "falsifier": "Two comparable attempts preserve the selection digest.",
        "holdout": "Bind the selected lesson receipt into the attempt.",
        "expiry": "Review after two comparable attempts.",
        "rollback": "Remove the lesson if binding adds more cost than value.",
    })
}

fn activation_scope(event: &Value) -> Value {
    json!({
        "deployment_namespace": event["deployment_namespace"],
        "owner_namespace": event["owner_namespace"],
        "project_namespace": event["project_namespace"],
        "policy_namespace": event["policy_namespace"],
        "provider": event["provider"],
        "model": event["model"],
        "harness": event["harness"],
        "reasoning": event["reasoning"],
        "harness_release": event["harness_release"],
        "agent_mode": event["agent_mode"],
        "brief_version": event["brief_version"],
        "understanding_policy": event["understanding_policy"],
    })
}

fn staged_skills(base: &Path) -> PathBuf {
    let root = base.join("staged-skills");
    for name in ["ponytail", "orch-worker"] {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create skill fixture");
        fs::write(
            directory.join("SKILL.md"),
            format!("# {name}\n\nfixture contract\n"),
        )
        .expect("write skill fixture");
    }
    root
}

fn seed(cycle: &LearningCycle, project: &str, lesson_count: usize) {
    let events = [observation(1, project), observation(2, project)];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record evidence")["record_digest"]
                .as_str()
                .expect("record digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    for index in 0..lesson_count {
        cycle
            .activate(
                &json!({
                    "schema_version": 1,
                    "lesson_id": format!("capacity-lesson-{}", index + 1),
                    "lesson": lesson(&format!("v{}", index + 1)),
                    "scope": activation_scope(&events[0]),
                    "evidence_record_digests": digests,
                    "expires_at": EXPIRES_AT,
                    "decision_reason": "Sol accepted two comparable fixture observations.",
                    "activated_by": "sol",
                }),
                Some(ACTIVATED_AT),
            )
            .expect("activate lesson");
    }
}

fn prepare(cycle: &LearningCycle, base: &Path) -> PreparedDelegation {
    let outcome = cycle
        .prepare(
            &packet("flow-packet-1", "flow-family"),
            &request("project-a", "flow-family"),
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(base),
            Some("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"),
            Some(NOW),
        )
        .expect("prepare delegation");
    match outcome {
        PrepareOutcome::Ready(prepared) => prepared,
        PrepareOutcome::Blocked(_) => panic!("unexpected block"),
    }
}

fn attempt(prepared: &Value, status: &str) -> Value {
    let compiled = &prepared["compiled_brief"];
    let route = &prepared["route_identity"];
    json!({
        "schema_version": 1,
        "packet_id": prepared["resolved_packet"]["packet_id"],
        "status": status,
        "invocation_plan": {
            "route_id": route["route_id"],
            "harness": route["harness"],
            "harness_release": route["harness_release"],
            "model": route["model"],
            "reasoning": route["reasoning"],
            "agent_mode": route["agent_mode"],
            "brief_version": compiled["brief_version"],
            "context_digest": compiled["context_digest"],
            "skill_digest": compiled["skill_digest"],
            "understanding_policy": compiled["understanding_policy"]["policy"],
            "understanding_receipt_digest": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "lesson_selection_digest": prepared["lesson_selection_receipt"]["selection_digest"],
        },
        "actors": [{
            "actor_id": "fixture-worker",
            "session_id": "fixture-session",
            "role": "implementation",
            "model": route["model"],
            "agent_mode": route["agent_mode"],
            "required_skills": ["ponytail", "orch-worker"],
            "skills_invoked": ["ponytail", "orch-worker"],
            "skill_evidence": "durable_session_log",
        }],
        "checks": [{
            "name": "fixture gate",
            "status": if status == "rejected" { "fail" } else { "pass" },
            "evidence": "fixture evidence",
        }],
        "usage": {
            "input_tokens": 10,
            "output_tokens": 5,
            "cache_read_tokens": 0,
            "wall_s": 1.5,
        },
        "result": "fixture result",
    })
}

fn settled_event(prepared: &Value, attempt: &Value) -> Value {
    let request = &prepared["lesson_selection_receipt"]["request"];
    json!({
        "schema_version": 2,
        "ts": "2026-08-23T12:05:00Z",
        "deployment_namespace": request["deployment_namespace"],
        "owner_namespace": request["owner_namespace"],
        "project_namespace": request["project_namespace"],
        "policy_namespace": request["policy_namespace"],
        "task_family": request["task_family"],
        "provider": request["provider"],
        "model": request["model"],
        "harness": request["harness"],
        "profile": request["profile"],
        "reasoning": request["reasoning"],
        "harness_release": request["harness_release"],
        "agent_mode": request["agent_mode"],
        "brief_version": request["brief_version"],
        "understanding_policy": request["understanding_policy"],
        "toolchain_epoch": request["toolchain_epoch"],
        "context_digest": prepared["compiled_brief"]["context_digest"],
        "skill_digest": prepared["compiled_brief"]["skill_digest"],
        "attempt_receipt_digest": session_command_center_preview::brief::digest(attempt).expect("attempt digest"),
        "prepared_delegation_digest": prepared["prepared_delegation_digest"],
        "lesson_selection_digest": prepared["lesson_selection_receipt"]["selection_digest"],
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
            "final_receipt_digest": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "packet_digest": prepared["resolved_packet_digest"],
            "task_role": request["task_role"],
            "logical_parent_packet_id": "settled-packet-1",
            "runtime_host_route_id": request["runtime_host_route_id"],
        },
        "outcome": attempt["status"],
        "gate_covered": true,
        "gate_name": "fixture gate",
        "critic_covered": true,
        "critic_name": "fixture critic",
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    })
}

#[test]
fn four_applicable_lessons_block_before_brief_or_attempt() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 4);
    let outcome = cycle
        .prepare(
            &packet("flow-packet-1", "flow-family"),
            &request("project-a", "flow-family"),
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(temporary.path()),
            None,
            Some(NOW),
        )
        .expect("blocked preparation receipt");
    let PrepareOutcome::Blocked(blocked) = outcome else {
        panic!("expected block");
    };
    assert_eq!(blocked["reason"], "lesson_capacity_conflict");
    assert_eq!(
        blocked["lesson_selection_receipt"]["applicable"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert!(blocked.get("compiled_brief").is_none());
    assert!(blocked.get("attempt_receipt").is_none());
}

#[test]
fn projects_and_harness_releases_never_share_lessons() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    assert_eq!(
        cycle
            .select(&request("project-a", "flow-family"), Some(NOW))
            .expect("same project")["selected"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cycle
            .select(&request("project-b", "flow-family"), Some(NOW))
            .expect("other project")["selected"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let mut other_release = request("project-a", "flow-family");
    other_release["harness_release"] = Value::String("dsh-vNEXT".to_owned());
    assert_eq!(
        cycle
            .select(&other_release, Some(NOW))
            .expect("other release")["selected"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn prepare_binds_skill_bytes_and_settle_is_idempotent() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    let prepared = prepare(&cycle, temporary.path());
    let attempt = attempt(prepared.value(), "accepted_first_pass");
    let event = settled_event(prepared.value(), &attempt);
    let first = cycle
        .settle(&prepared, &attempt, &event)
        .expect("first settlement");
    let second = cycle
        .settle(&prepared, &attempt, &event)
        .expect("idempotent settlement");
    assert_eq!(first["idempotent"], false);
    assert_eq!(second["idempotent"], true);
    assert_eq!(first["record_digest"], second["record_digest"]);
    assert_eq!(
        first["lesson_application"]["selected"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let mut tampered = event;
    tampered["lesson_selection_digest"] = Value::String(
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".to_owned(),
    );
    assert!(cycle.settle(&prepared, &attempt, &tampered).is_err());
}

#[test]
fn evaluate_is_read_only_and_never_promotes_policy() {
    let temporary = temporary();
    let root = temporary.path().join("state");
    let cycle = LearningCycle::new(&root);
    seed(&cycle, "project-a", 1);
    let before = fs::read(root.join("delegation-lessons.json")).expect("registry");
    let report = cycle
        .evaluate_lessons(&request("project-a", "flow-family"), Some(NOW))
        .expect("report");
    let after = fs::read(root.join("delegation-lessons.json")).expect("registry");
    assert_eq!(before, after);
    assert_eq!(report["mechanism"]["mutates_registry"], false);
    assert_eq!(report["mechanism"]["promotion_owner"], "sol");
    assert_eq!(report["lessons"].as_array().unwrap().len(), 1);
}

#[test]
fn missing_or_corrupt_ledger_blocks_preparation() {
    let temporary = temporary();
    let state = temporary.path().join("state");
    fs::create_dir_all(&state).expect("state root");
    let cycle = LearningCycle::new(&state);
    let invoke = || {
        cycle.prepare(
            &packet("flow-packet-1", "flow-family"),
            &request("project-a", "flow-family"),
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(temporary.path()),
            None,
            Some(NOW),
        )
    };
    assert!(invoke().is_err());
    fs::write(state.join("delegation-events.jsonl"), b"not-json\n").expect("corrupt ledger");
    assert!(invoke().is_err());
}

#[test]
fn packet_route_or_selection_mutation_invalidates_prepared_receipt() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    let prepared = prepare(&cycle, temporary.path()).into_value();
    for path in [
        "resolved_packet",
        "route_identity",
        "lesson_selection_receipt",
    ] {
        let mut changed = prepared.clone();
        match path {
            "resolved_packet" => changed[path]["outcome"] = Value::String("tampered".to_owned()),
            "route_identity" => changed[path]["model"] = Value::String("foreign-model".to_owned()),
            _ => {
                changed[path]["selection_digest"] = Value::String(
                    "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_owned(),
                )
            }
        }
        assert!(PreparedDelegation::parse(changed).is_err(), "{path}");
    }
}

#[test]
fn legacy_event_cannot_hide_a_malformed_lesson_application() {
    let root = temporary();
    let cycle = LearningCycle::new(root.path());
    let mut event = observation(1, "legacy-project");
    event["schema_version"] = Value::from(1);
    let object = event.as_object_mut().expect("event object");
    for field in [
        "reasoning",
        "harness_release",
        "agent_mode",
        "brief_version",
        "understanding_policy",
        "context_digest",
        "skill_digest",
        "understanding",
    ] {
        object.remove(field);
    }
    object.insert(
        "lesson_application".to_owned(),
        json!({"selection_digest": "not-a-digest", "selected": []}),
    );
    fs::write(
        root.path().join("delegation-events.jsonl"),
        format!("{}\n", serde_json::to_string(&event).expect("event JSON")),
    )
    .expect("write legacy ledger");

    assert!(
        cycle
            .select(
                &request("legacy-project", "flow-family"),
                Some("2026-08-23T12:00:00Z")
            )
            .is_err()
    );
}

#[test]
fn confidence_is_namespaced_and_requires_full_coverage() {
    let mut records = Vec::new();
    for index in 1..=5 {
        let mut event = observation(index, "project-a");
        event["outcome"] = Value::String("accepted_first_pass".to_owned());
        event["gate_covered"] = Value::Bool(true);
        event["gate_name"] = Value::String("fixture gate".to_owned());
        event["critic_covered"] = Value::Bool(true);
        event["critic_name"] = Value::String("fixture critic".to_owned());
        records.push(event);
    }
    let mut other_project = observation(6, "project-b");
    other_project["ts"] = Value::String("2026-08-23T10:06:00Z".to_owned());
    records.push(other_project);
    let now = chrono::DateTime::parse_from_rfc3339(NOW)
        .expect("fixture time")
        .with_timezone(&chrono::Utc);
    let report = session_command_center_preview::learning::score_records(
        &records,
        now,
        Some("fixture-epoch-1"),
        21,
    )
    .expect("confidence report");
    assert_eq!(report["families"].as_array().unwrap().len(), 2);
    let project_a = report["families"]
        .as_array()
        .unwrap()
        .iter()
        .find(|family| family["evidence_namespace"]["project_namespace"] == "project-a")
        .expect("project a family");
    assert_eq!(project_a["state"], "reliable");
    assert_eq!(project_a["attempts"], 5);
    let project_b = report["families"]
        .as_array()
        .unwrap()
        .iter()
        .find(|family| family["evidence_namespace"]["project_namespace"] == "project-b")
        .expect("project b family");
    assert_eq!(project_b["state"], "unproven");
    assert_eq!(project_b["routing_recommendation"]["action"], "no_change");
    assert_eq!(report["mechanism"]["routing_owner"], "sol");
}

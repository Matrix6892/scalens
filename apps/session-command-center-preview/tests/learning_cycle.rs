use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
#[path = "fixtures/decision_frame.rs"]
mod decision_frame;
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome, PreparedDelegation};
use session_command_center_preview::models::{self, latest};
use tempfile::TempDir;

const NOW: &str = "2026-08-23T12:00:00Z";
const ACTIVATED_AT: &str = "2026-08-23T11:00:00Z";
const EXPIRES_AT: &str = "2026-09-23T00:00:00Z";
const ROUTE: &str = "claude-code-opus-high";

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn manifest() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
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
        "provider": "anthropic",
        "model": latest(models::OPUS),
        "harness": "claude-code",
        "profile": "scalens-worker",
        "reasoning": "high",
        "harness_release": "2.1.280",
        "agent_mode": "claude-subscription-isolated",
        "brief_version": "orch-brief-v2",
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": "implementation",
        "runtime_host_route_id": ROUTE,
    })
}

/// The Claude Code release and digest observed when the delegation is
/// prepared: the release the selection request names.
fn observed() -> Seal {
    Seal {
        family: "claude-code".to_owned(),
        release: request("project-a", "flow-family")["harness_release"]
            .as_str()
            .expect("request release")
            .to_owned(),
        sha256: "e".repeat(64),
    }
}

/// The same selection request, plus the input identity of the packet being
/// prepared right now. Coverage is only credible against this.
fn request_for_input(project: &str, task_family: &str, context_digest: &str) -> Value {
    let mut request = request(project, task_family);
    request["source_epoch"] = json!("source-snapshot-1");
    request
        .as_object_mut()
        .expect("request object")
        .insert("context_digest".to_owned(), json!(context_digest));
    request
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
            None,
            Some(NOW),
            &observed(),
        )
        .expect("prepare delegation");
    match outcome {
        PrepareOutcome::Ready(prepared) => seal_fixture(prepared),
        PrepareOutcome::Blocked(_) => panic!("unexpected block"),
    }
}

#[test]
fn new_preparations_refuse_digest_only_understanding_acceptance() {
    let root = temporary();
    let cycle = LearningCycle::new(root.path().join("state"));
    seed(&cycle, "project-a", 0);
    let error = cycle
        .prepare(
            &packet("flow-packet-1", "flow-family"),
            &request("project-a", "flow-family"),
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(root.path()),
            Some(&"a".repeat(64)),
            Some(NOW),
            &observed(),
        )
        .expect_err("a hash alone proves neither reviewed understanding nor decision framing");
    assert!(
        error
            .to_string()
            .contains("digest-only understanding acceptance")
    );
    assert!(error.to_string().contains("actual Root-reviewed receipt"));
}

fn seal_fixture(prepared: PreparedDelegation) -> PreparedDelegation {
    let receipt = decision_frame::with_frame(json!({
        "status": "aligned",
        "restated_outcome": "The bounded fixture artifact preserves the frozen route.",
        "deliverables": ["One bounded artifact"],
        "non_goals": ["No changed authority"],
        "constraints": ["Use the frozen route"],
        "assumptions": [], "conflicts": [],
        "verification_plan": ["deliverables[0] -> acceptance_oracles[0]: the fixture artifact retains the declared binding"],
        "first_action": "Inspect the supplied fixture contract",
    }));
    PreparedDelegation::parse(
        session_command_center_preview::opus::prepared::accept_understanding(
            prepared.into_value(),
            &receipt,
            0,
        )
        .expect("seal reviewed fixture receipt"),
    )
    .expect("sealed preparation")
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
            "understanding_receipt_digest": prepared["accepted_understanding_receipt_digest"],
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
            "final_receipt_digest": prepared["accepted_understanding_receipt_digest"],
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

/// A recorded attempt that can serve as coverage evidence: it has a named gate,
/// a deterministic counter-probe and an accepted UnderstandingReceipt.
fn covered_observation(index: u8, project: &str) -> Value {
    let mut event = observation(index, project);
    event["source_epoch"] = json!("source-snapshot-1");
    event["outcome"] = Value::String("accepted_first_pass".to_owned());
    event["gate_covered"] = Value::Bool(true);
    event["gate_name"] = Value::String("scalens coverage gate".to_owned());
    event["critic_covered"] = Value::Bool(true);
    event["critic_name"] = Value::String("scalens critic".to_owned());
    event["security_lesson"] = json!({
        "invariant": "The worker cannot write outside the bridge-owned worktree.",
        "counter_probe": "A write to the primary checkout is denied by the sandbox.",
    });
    event
}

fn digest_of(value: &Value) -> String {
    session_command_center_preview::brief::digest(value).expect("digest")
}

/// The relevant source/context snapshot and epoch the fixture observations ran
/// on. Coverage only counts for a request that names this same input.
const COVERED_INPUT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const COVERED_EPOCH: &str = "source-snapshot-1";
const GATE_ORACLE: &str = "scalens coverage gate";
const PROBE_ORACLE: &str = "A write to the primary checkout is denied by the sandbox.";

/// The oracle each coverage kind is enforced by in the fixture ledger.
fn oracle_for(kind: &str, evidence_digest: &str) -> String {
    match kind {
        "enforced_environment" => PROBE_ORACLE.to_owned(),
        "understood_instruction" => evidence_digest.to_owned(),
        _ => GATE_ORACLE.to_owned(),
    }
}

fn coverage(kind: &str, version: &str, scope: &Value, evidence_digest: &str) -> Value {
    json!({
        "kind": kind,
        "lesson_version": version,
        "scope_digest": digest_of(scope),
        // The input snapshot the coverage was proven against.
        "input_digest": COVERED_INPUT,
        "source_epoch": COVERED_EPOCH,
        "oracle": oracle_for(kind, evidence_digest),
        "evidence_digest": evidence_digest,
    })
}

/// Seed five applicable lessons and let the caller choose each one's coverage.
fn seed_covered(
    cycle: &LearningCycle,
    project: &str,
    count: usize,
    mut coverage_for: impl FnMut(usize, &Value, &str, &str) -> Option<Value>,
) -> Value {
    let events = [
        covered_observation(1, project),
        covered_observation(2, project),
    ];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record evidence")["record_digest"]
                .as_str()
                .expect("record digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let scope = activation_scope(&events[0]);
    for index in 0..count {
        let version = format!("v{}", index + 1);
        let mut activation = json!({
            "schema_version": 1,
            "lesson_id": format!("coverage-lesson-{}", index + 1),
            "lesson": lesson(&version),
            "scope": scope,
            "evidence_record_digests": digests,
            "expires_at": EXPIRES_AT,
            "decision_reason": "Sol accepted two comparable fixture observations.",
            "activated_by": "sol",
        });
        if let Some(coverage) = coverage_for(index, &scope, &version, &digests[0]) {
            activation
                .as_object_mut()
                .expect("activation object")
                .insert("coverage".to_owned(), coverage);
        }
        cycle
            .activate(&activation, Some(ACTIVATED_AT))
            .expect("activate lesson");
    }
    scope
}

#[test]
fn five_applicable_lessons_are_all_covered_without_an_unbounded_prompt() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    // The accepted final UnderstandingReceipt digest of the first observation.
    let accepted_receipt = format!("{value:064x}", value = 12);
    // Three lessons are machine-checked, two travel as instruction text.
    seed_covered(
        &cycle,
        "project-a",
        5,
        |index, scope, version, evidence| match index {
            0 | 1 => Some(coverage("test", version, scope, evidence)),
            2 => Some(coverage("enforced_environment", version, scope, evidence)),
            3 => Some(coverage(
                "understood_instruction",
                version,
                scope,
                &accepted_receipt,
            )),
            _ => None,
        },
    );
    let receipt = cycle
        .select(
            &request_for_input("project-a", "flow-family", COVERED_INPUT),
            Some(NOW),
        )
        .expect("selection");

    assert_eq!(receipt["status"], "ready");
    assert_eq!(receipt["applicable"].as_array().unwrap().len(), 5);
    // Every applicable lesson is classified: nothing is silently dropped.
    let coverage_list = receipt["coverage"].as_array().unwrap();
    assert_eq!(coverage_list.len(), 5);
    let machine = coverage_list
        .iter()
        .filter(|item| item["state"] == "machine_covered")
        .count();
    assert_eq!(machine, 3);
    assert_eq!(receipt["selected"].as_array().unwrap().len(), 2);
    assert_eq!(receipt["candidate_lessons"].as_array().unwrap().len(), 2);
    // The instruction lesson whose accepted understanding is in the ledger is
    // still injected, but it is recorded as verified instruction coverage.
    let instruction_verified = coverage_list
        .iter()
        .filter(|item| item["state"] == "instruction_required" && item["evidence_verified"] == true)
        .count();
    assert_eq!(instruction_verified, 1);
    let budget = &receipt["context_budget"];
    assert!(budget["used_bytes"].as_u64().unwrap() > 0);
    assert!(budget["used_bytes"].as_u64().unwrap() <= budget["limit_bytes"].as_u64().unwrap());
    assert_eq!(budget["instruction_lessons"], 2);
}

#[test]
fn coverage_without_matching_ledger_evidence_never_counts() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let absent = "0000000000000000000000000000000000000000000000000000000000000099";
    // Five lessons claim machine coverage, but each claim is unprovable.
    seed_covered(&cycle, "project-a", 5, |index, scope, version, evidence| {
        match index {
            // The named record is not in the ledger at all.
            0 => Some(coverage("test", version, scope, absent)),
            // A real record, but the claim is about an unaccepted understanding.
            1 => Some(coverage("understood_instruction", version, scope, evidence)),
            // Real evidence, but proven against a different input snapshot.
            2 => {
                let mut value = coverage("test", version, scope, evidence);
                value["input_digest"] = Value::String("b".repeat(64));
                Some(value)
            }
            _ => None,
        }
    });
    let receipt = cycle
        .select(
            &request_for_input("project-a", "flow-family", COVERED_INPUT),
            Some(NOW),
        )
        .expect("selection");

    assert_eq!(receipt["status"], "blocked");
    assert_eq!(receipt["blocking"]["reason"], "lesson_capacity_conflict");
    assert_eq!(receipt["blocking"]["instruction_count"], 5);
    assert_eq!(receipt["candidate_lessons"].as_array().unwrap().len(), 0);
    assert_eq!(receipt["context_budget"]["used_bytes"], 0);
    let coverage_list = receipt["coverage"].as_array().unwrap();
    assert!(
        coverage_list
            .iter()
            .all(|item| item["state"] == "instruction_required")
    );
    // Each refusal names the check that produced it.
    let reasons = coverage_list
        .iter()
        .map(|item| item["reason"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        reasons,
        vec![
            "not_declared",
            "not_declared",
            "stale_input",
            "evidence_missing",
            "evidence_missing",
        ]
    );
}

#[test]
fn coverage_proven_on_an_earlier_input_never_covers_the_current_one() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    // Five lessons, three of them machine-checked against the recorded input.
    seed_covered(
        &cycle,
        "project-a",
        5,
        |index, scope, version, evidence| match index {
            0 | 1 => Some(coverage("test", version, scope, evidence)),
            2 => Some(coverage("enforced_environment", version, scope, evidence)),
            _ => None,
        },
    );
    let machine_covered = |receipt: &Value| {
        receipt["coverage"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["state"] == "machine_covered")
            .count()
    };
    // The reasons of the three lessons that declared coverage, in whatever
    // order the receipt sorts them.
    let declared = |receipt: &Value| {
        receipt["coverage"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["declared_kind"] != "none")
            .map(|item| item["reason"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };

    // Positive control: on the input the gates actually ran on, they hold.
    let current = cycle
        .select(
            &request_for_input("project-a", "flow-family", COVERED_INPUT),
            Some(NOW),
        )
        .expect("selection");
    assert_eq!(current["status"], "ready");
    assert_eq!(machine_covered(&current), 3);

    // A new source snapshot: the same historical passing gates prove nothing
    // about it, so every lesson must travel as instruction text and the
    // capacity conflict blocks preparation instead of silently dropping four.
    let moved = cycle
        .select(
            &request_for_input("project-a", "flow-family", &"c".repeat(64)),
            Some(NOW),
        )
        .expect("selection");
    assert_eq!(machine_covered(&moved), 0);
    assert_eq!(moved["status"], "blocked");
    assert_eq!(moved["blocking"]["reason"], "lesson_capacity_conflict");
    assert_eq!(moved["blocking"]["instruction_count"], 5);
    assert_eq!(declared(&moved), vec!["stale_input"; 3]);

    // A new toolchain epoch on the same source snapshot is equally uncovered.
    let mut newer_epoch = request_for_input("project-a", "flow-family", COVERED_INPUT);
    newer_epoch["toolchain_epoch"] = Value::String("fixture-epoch-2".to_owned());
    let newer_epoch = cycle.select(&newer_epoch, Some(NOW)).expect("selection");
    assert_eq!(machine_covered(&newer_epoch), 0);
    assert_eq!(declared(&newer_epoch), vec!["evidence_missing"; 3]);

    // A request that names no current input at all cannot verify anything.
    let unbound = cycle
        .select(&request("project-a", "flow-family"), Some(NOW))
        .expect("selection");
    assert_eq!(machine_covered(&unbound), 0);
    assert_eq!(declared(&unbound), vec!["unbound_input"; 3]);
    assert_eq!(unbound["status"], "blocked");
}

#[test]
fn coverage_must_name_the_oracle_that_actually_enforces_it() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    // Two lessons point at real, current records but name the wrong enforcer.
    seed_covered(&cycle, "project-a", 2, |index, scope, version, evidence| {
        let kind = if index == 0 {
            "test"
        } else {
            "enforced_environment"
        };
        let mut value = coverage(kind, version, scope, evidence);
        value["oracle"] = Value::String("a gate that never ran".to_owned());
        Some(value)
    });
    let receipt = cycle
        .select(
            &request_for_input("project-a", "flow-family", COVERED_INPUT),
            Some(NOW),
        )
        .expect("selection");

    let coverage_list = receipt["coverage"].as_array().unwrap();
    assert!(
        coverage_list
            .iter()
            .all(|item| item["reason"] == "oracle_mismatch"
                && item["evidence_verified"] == false
                && item["state"] == "instruction_required"),
        "{coverage_list:?}"
    );
    // The lessons are still honoured, as instruction text.
    assert_eq!(receipt["status"], "ready");
    assert_eq!(receipt["selected"].as_array().unwrap().len(), 2);
}

#[test]
fn coverage_cannot_be_copied_from_another_lesson_or_scope() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let events = [
        covered_observation(1, "project-a"),
        covered_observation(2, "project-a"),
    ];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record")["record_digest"]
                .as_str()
                .expect("digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let scope = activation_scope(&events[0]);
    let mut foreign_scope = scope.clone();
    foreign_scope["project_namespace"] = Value::String("project-b".to_owned());

    for (label, coverage) in [
        ("wrong version", coverage("test", "v9", &scope, &digests[0])),
        (
            "wrong scope",
            coverage("test", "v1", &foreign_scope, &digests[0]),
        ),
        (
            "unknown kind",
            coverage("worker_says_so", "v1", &scope, &digests[0]),
        ),
    ] {
        let activation = json!({
            "schema_version": 1,
            "lesson_id": "bound-lesson",
            "lesson": lesson("v1"),
            "scope": scope,
            "evidence_record_digests": digests,
            "expires_at": EXPIRES_AT,
            "decision_reason": "Sol accepted two comparable fixture observations.",
            "activated_by": "sol",
            "coverage": coverage,
        });
        assert!(
            cycle.activate(&activation, Some(ACTIVATED_AT)).is_err(),
            "{label}"
        );
    }
}

#[test]
fn a_single_oversized_lesson_blocks_on_the_context_budget() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let events = [
        covered_observation(1, "project-a"),
        covered_observation(2, "project-a"),
    ];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record")["record_digest"]
                .as_str()
                .expect("digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let mut long_lesson = lesson("v1");
    for field in ["cause", "falsifier", "holdout"] {
        long_lesson[field] = Value::String("x".repeat(1_800));
    }
    cycle
        .activate(
            &json!({
                "schema_version": 1,
                "lesson_id": "oversized-lesson",
                "lesson": long_lesson,
                "scope": activation_scope(&events[0]),
                "evidence_record_digests": digests,
                "expires_at": EXPIRES_AT,
                "decision_reason": "Sol accepted two comparable fixture observations.",
                "activated_by": "sol",
            }),
            Some(ACTIVATED_AT),
        )
        .expect("activate lesson");

    let receipt = cycle
        .select(&request("project-a", "flow-family"), Some(NOW))
        .expect("selection");
    // One lesson is inside the count limit but outside the byte budget.
    assert_eq!(receipt["blocking"]["instruction_count"], 1);
    assert_eq!(
        receipt["blocking"]["reason"],
        "lesson_context_budget_conflict"
    );
    assert!(
        receipt["blocking"]["required_bytes"].as_u64().unwrap()
            > receipt["blocking"]["budget_bytes"].as_u64().unwrap()
    );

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
            &observed(),
        )
        .expect("blocked preparation receipt");
    let PrepareOutcome::Blocked(blocked) = outcome else {
        panic!("expected a typed preparation block");
    };
    assert_eq!(blocked["reason"], "lesson_context_budget_conflict");
    assert!(blocked.get("compiled_brief").is_none());
}

#[test]
fn money_stays_classified_and_unknown_totals_stay_unknown() {
    let mut records = Vec::new();
    for index in 1..=3 {
        let mut event = covered_observation(index, "project-a");
        // Only one attempt carries a local list-price estimate, and no attempt
        // observed an API charge on this subscription route.
        if index == 1 {
            event["cost"] = json!({
                "input_tokens": 100,
                "output_tokens": 20,
                "rejected_output_tokens": 7,
                "correction_turns": 1,
                "wall_s": 12.5,
                "sol_review_s": 30.0,
                "list_price_estimate_usd": 4.25,
                "preflight_account_utilization_percent": 41.0,
            });
        }
        if index == 2 {
            // The older name means the same preflight reading.
            event["cost"] = json!({"subscription_quota_percent": 38.0});
        }
        records.push(event);
    }
    let now = chrono::DateTime::parse_from_rfc3339(NOW)
        .expect("fixture time")
        .with_timezone(&chrono::Utc);
    let report = session_command_center_preview::learning::score_records(&records, now, None, 21)
        .expect("confidence report");
    let money = &report["families"][0]["money"];

    // Unknown money stays unknown instead of becoming a zero charge.
    assert!(money["observed_api_charge_usd"]["total"].is_null());
    assert_eq!(money["observed_api_charge_usd"]["records_with_value"], 0);
    // The estimate is reported separately, with its evidence coverage.
    assert_eq!(money["list_price_estimate_usd"]["total"], 4.25);
    assert_eq!(money["list_price_estimate_usd"]["records_with_value"], 1);
    assert_eq!(money["list_price_estimate_usd"]["records_without_value"], 2);
    assert!(money["unclassified_legacy_provider_cost_usd"]["total"].is_null());
    // The account utilization readings are preflight observations of the whole
    // account. They are counted, never added up into a cost for this family.
    let utilization = &money["preflight_account_utilization_percent"];
    assert_eq!(utilization["records_with_value"], 1);
    assert!(utilization["total"].is_null());
    assert_eq!(utilization["total_state"], "percentages_are_never_summed");
    assert_eq!(utilization["maximum_observed_percent"], 41.0);
    assert_eq!(
        money["subscription_quota_percent"]["maximum_observed_percent"],
        38.0
    );
    assert!(money["subscription_quota_percent"]["total"].is_null());

    // An estimate never leaks into the mixed non-money totals.
    let totals = &report["families"][0]["cost_totals"];
    assert!(totals.get("list_price_estimate_usd").is_none());
    assert!(totals.get("observed_api_charge_usd").is_none());
    assert!(
        totals
            .get("preflight_account_utilization_percent")
            .is_none(),
        "an account reading is not a cost total"
    );
    assert!(totals.get("subscription_quota_percent").is_none());
    // Rejected output and correction turns are preserved as real cost.
    assert_eq!(totals["rejected_output_tokens"], 7);
    assert_eq!(totals["correction_turns"], 1);
    assert_eq!(totals["sol_review_s"], 30.0);
}

#[test]
fn ambiguous_and_impossible_money_is_refused() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let mut mixed = covered_observation(1, "project-a");
    mixed["cost"] = json!({"provider_cost_usd": 1.0, "observed_api_charge_usd": 1.0});
    assert!(
        cycle.record(&mixed).is_err(),
        "an unclassified legacy amount cannot stand next to a classified one"
    );

    let mut impossible = covered_observation(2, "project-a");
    impossible["cost"] = json!({"preflight_account_utilization_percent": 140.0});
    assert!(cycle.record(&impossible).is_err());

    let mut legacy_impossible = covered_observation(2, "project-a");
    legacy_impossible["cost"] = json!({"subscription_quota_percent": 140.0});
    assert!(cycle.record(&legacy_impossible).is_err());

    // The same reading under both names invites adding one to the other.
    let mut doubled = covered_observation(2, "project-a");
    doubled["cost"] = json!({
        "preflight_account_utilization_percent": 41.0,
        "subscription_quota_percent": 41.0,
    });
    assert!(
        cycle.record(&doubled).is_err(),
        "one preflight reading is recorded once, under one name"
    );

    let mut negative = covered_observation(3, "project-a");
    negative["cost"] = json!({"observed_api_charge_usd": -1.0});
    assert!(cycle.record(&negative).is_err());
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
            &observed(),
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

/// The manifest moved the Opus routes to Claude Code 2.1.280, but evidence
/// recorded on 2.1.266 stays readable and keeps its own lesson scope.
#[test]
fn historical_claude_code_2_1_266_observations_stay_readable() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    let mut historical = observation(3, "project-a");
    historical["harness_release"] = json!("2.1.266");
    cycle
        .record(&historical)
        .expect("a 2.1.266 observation still records");
    let mut historical_request = request("project-a", "flow-family");
    historical_request["harness_release"] = json!("2.1.266");
    let receipt = cycle
        .select(&historical_request, Some(NOW))
        .expect("a 2.1.266 selection request still parses");
    assert_eq!(receipt["selected"].as_array().unwrap().len(), 0);
}

#[test]
fn the_prepared_object_carries_an_input_identity_it_cannot_fake() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    let mut packet = packet("flow-packet-1", "flow-family");
    packet["execution_binding"] =
        json!({"source_epoch":"source-snapshot-1", "skills":[], "writable_paths":["src/lib.rs"]});
    let context = session_command_center_preview::brief::packet_context_digest(&packet)
        .expect("packet context digest");
    let prepare_with = |request: &Value| {
        cycle.prepare(
            &packet,
            request,
            &manifest(),
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(temporary.path()),
            None,
            Some(NOW),
            &observed(),
        )
    };

    // The prepared object carries the input coverage was decided against.
    let outcome = prepare_with(&request_for_input("project-a", "flow-family", &context))
        .expect("prepare with the current input");
    let prepared = match outcome {
        PrepareOutcome::Ready(prepared) => prepared,
        PrepareOutcome::Blocked(_) => panic!("unexpected block"),
    };
    let receipt = &prepared.value()["lesson_selection_receipt"];
    assert_eq!(receipt["request"]["source_epoch"], "source-snapshot-1");
    let derived = prepare_with(&request("project-a", "flow-family")).unwrap();
    assert_eq!(
        derived.value()["lesson_selection_receipt"]["request"]["source_epoch"],
        "source-snapshot-1"
    );
    let mut wrong_source = request_for_input("project-a", "flow-family", &context);
    wrong_source["source_epoch"] = json!("another-snapshot");
    assert!(
        prepare_with(&wrong_source)
            .unwrap_err()
            .to_string()
            .contains("source_epoch")
    );
    assert_eq!(receipt["request"]["context_digest"], json!(context));
    assert_eq!(
        prepared.value()["compiled_brief"]["context_digest"],
        json!(context)
    );

    // A request that claims some other input is refused, so old evidence can
    // never be pointed at a packet it was not proven on.
    let error = prepare_with(&request_for_input(
        "project-a",
        "flow-family",
        &"d".repeat(64),
    ))
    .expect_err("a borrowed input identity is refused");
    assert!(error.to_string().contains("context_digest"), "{error}");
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
            &observed(),
        )
    };
    assert!(invoke().is_err());
    fs::write(state.join("delegation-events.jsonl"), b"not-json\n").expect("corrupt ledger");
    assert!(invoke().is_err());
}

#[test]
fn missing_coverage_name_refuses_without_writing_and_corrected_event_replays() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path());
    cycle.record(&observation(1, "coverage-recovery")).unwrap();
    for (flag, name) in [
        ("gate_covered", "gate_name"),
        ("critic_covered", "critic_name"),
    ] {
        let ledger = temporary.path().join("delegation-events.jsonl");
        let before = fs::read(&ledger).unwrap();
        let mut event = observation(2, "coverage-recovery");
        event[flag] = json!(true);
        event.as_object_mut().unwrap().remove(name);
        let error = cycle
            .record(&event)
            .expect_err("missing coverage name must refuse");
        assert!(error.to_string().contains(name), "{error}");
        assert_eq!(fs::read(&ledger).unwrap(), before);

        event[name] = json!("Root coverage consumer");
        let recorded = cycle.record(&event).expect("corrected event");
        assert_eq!(recorded["appended"], true);
        let after = fs::read(&ledger).unwrap();
        let replay = cycle.record(&event).expect("exact replay");
        assert_eq!(replay["appended"], false);
        assert_eq!(fs::read(&ledger).unwrap(), after);
    }
}

#[test]
fn every_required_event_field_can_be_missing_without_panicking_or_writing() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path());
    let v2 = observation(1, "missing-field-recovery");
    cycle.record(&v2).unwrap();
    let ledger = temporary.path().join("delegation-events.jsonl");
    let before = fs::read(&ledger).unwrap();
    let mut v1 = v2.clone();
    v1["schema_version"] = json!(1);
    for field in [
        "reasoning",
        "harness_release",
        "agent_mode",
        "brief_version",
        "context_digest",
        "skill_digest",
        "understanding_policy",
        "understanding",
    ] {
        v1.as_object_mut().unwrap().remove(field);
    }
    for valid in [v1, v2] {
        for field in valid.as_object().unwrap().keys() {
            let mut incomplete = valid.clone();
            incomplete.as_object_mut().unwrap().remove(field);
            assert!(cycle.record(&incomplete).is_err(), "missing {field}");
            assert_eq!(fs::read(&ledger).unwrap(), before, "missing {field}");
        }
    }
}

#[test]
fn settlement_uses_frozen_assigned_skills_instead_of_actor_role_or_a_global_pair() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path());
    seed(&cycle, "project-a", 0);
    let mut selection = request("project-a", "flow-family");
    selection["task_role"] = json!("review");
    let PrepareOutcome::Ready(prose) = cycle
        .prepare(
            &packet("prose-packet", "flow-family"),
            &selection,
            &manifest(),
            ROUTE,
            &["orch-worker".to_owned()],
            &json!({}),
            &staged_skills(temporary.path()),
            None,
            Some(NOW),
            &observed(),
        )
        .unwrap()
    else {
        panic!("prose preparation blocked");
    };
    let prose = seal_fixture(prose);
    let mut prose_attempt = attempt(prose.value(), "accepted_after_rework");
    prose_attempt["actors"][0]["role"] = json!("review");
    prose_attempt["actors"][0]["required_skills"] = json!(["orch-worker"]);
    prose_attempt["actors"][0]["skills_invoked"] = json!(["orch-worker"]);
    let event = settled_event(prose.value(), &prose_attempt);
    let first = cycle.settle(&prose, &prose_attempt, &event).unwrap();
    assert_eq!(first["settled"], true);
    assert_eq!(
        cycle.settle(&prose, &prose_attempt, &event).unwrap()["idempotent"],
        true
    );

    let implementation = prepare(&cycle, temporary.path());
    let mut forged_role = attempt(implementation.value(), "accepted_first_pass");
    forged_role["actors"][0]["role"] = json!("review");
    forged_role["actors"][0]["required_skills"] = json!(["orch-worker"]);
    forged_role["actors"][0]["skills_invoked"] = json!(["orch-worker"]);
    assert!(
        cycle
            .settle(
                &implementation,
                &forged_role,
                &settled_event(implementation.value(), &forged_role)
            )
            .is_err()
    );
    forged_role["actors"][0]["required_skills"] = json!(["ponytail", "orch-worker"]);
    assert!(
        cycle
            .settle(
                &implementation,
                &forged_role,
                &settled_event(implementation.value(), &forged_role)
            )
            .is_err()
    );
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
fn a_prepared_delegation_written_before_coverage_still_validates() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    seed(&cycle, "project-a", 1);
    let current = prepare(&cycle, temporary.path()).into_value();
    assert_eq!(current["lesson_selection_receipt"]["schema_version"], 3);

    // Rebuild the same object in the shape the previous binary persisted: a
    // schema-2 receipt with no coverage list and no context budget.
    let mut legacy = current.clone();
    let receipt = &mut legacy["lesson_selection_receipt"];
    let receipt_object = receipt.as_object_mut().expect("receipt object");
    receipt_object.insert("schema_version".to_owned(), Value::from(2));
    receipt_object.remove("coverage");
    receipt_object.remove("context_budget");
    receipt_object.remove("selection_digest");
    receipt_object.insert(
        "blocking".to_owned(),
        current["lesson_selection_receipt"]["blocking"].clone(),
    );
    let selection_digest = digest_of(receipt);
    receipt["selection_digest"] = Value::String(selection_digest);
    let unsigned = {
        let mut value = legacy.clone();
        value
            .as_object_mut()
            .expect("prepared object")
            .remove("prepared_delegation_digest");
        value
    };
    legacy["prepared_delegation_digest"] = Value::String(digest_of(&unsigned));

    PreparedDelegation::parse(legacy).expect("a pre-coverage PreparedDelegation stays valid");
}

/// Opus 5 is fully replaced by Opus 5.5 without new route IDs. Observations
/// naming Opus 5 stay recordable history, while no new preparation can bind
/// Opus 5: neither a manifest that still routes it nor a request naming it.
/// A current preparation binds the latest Opus.
#[test]
fn opus_5_history_stays_valid_after_the_route_moves_to_opus_5_5() {
    let temporary = temporary();
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let mut previous = manifest();
    for target in ["anthropic-opus-5-high", "anthropic-opus-5-xhigh"] {
        assert_eq!(
            previous["modelTargets"][target]["model"],
            json!("claude-opus-5-5")
        );
        previous["modelTargets"][target]["model"] = json!("claude-opus-5");
    }
    let mut opus_5 = request("project-a", "flow-family");
    opus_5["model"] = json!("claude-opus-5");
    for index in 1..=2 {
        let mut event = observation(index, "project-a");
        event["model"] = json!("claude-opus-5");
        cycle
            .record(&event)
            .expect("an Opus 5 observation is recorded");
    }
    let prepare_on = |manifest: &Value, request: &Value| {
        cycle.prepare(
            &packet("flow-packet-1", "flow-family"),
            request,
            manifest,
            ROUTE,
            &["ponytail".to_owned(), "orch-worker".to_owned()],
            &json!({}),
            &staged_skills(temporary.path()),
            None,
            Some(NOW),
            &observed(),
        )
    };

    let error = prepare_on(&previous, &opus_5).expect_err("a manifest routing Opus 5");
    assert!(
        error.to_string().contains("opus_5_is_replaced_by_opus_5_5"),
        "{error}"
    );

    let error = prepare_on(&manifest(), &opus_5).expect_err("Opus 5 is no longer routed");
    assert!(error.to_string().contains("frozen route identity"));
    let current = prepare(&cycle, temporary.path()).into_value();
    assert_eq!(
        current["route_identity"]["model"],
        json!(latest(models::OPUS))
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

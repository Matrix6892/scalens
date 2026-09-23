//! Automatic preparation controls bound to every new implementation Brief.
//!
//! These tests never call a provider. They exercise the two consumers of the
//! control binding: the learning parser that decodes a PreparedDelegation and
//! the bridge seam that dispatches one. Tampering is always resealed with real
//! digests first, so a rejection has to come from the cross-check rather than
//! from an obviously broken envelope.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use session_command_center_preview::brief;
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, PrepareOutcome};
use session_command_center_preview::opus::prepared;

const ROUTE: &str = "claude-code-opus-5-xhigh";
const NOW: &str = "2026-09-09T10:00:00Z";
const ACTIVATED_AT: &str = "2026-09-08T11:00:00Z";
const EXPIRES_AT: &str = "2026-10-09T00:00:00Z";
const PACKET_ID: &str = "scalens-f-fixture";
const SKILL_NAMES: [&str; 2] = ["ponytail", "orch-worker"];
const SOURCE_EPOCH: &str =
    "sha256:c2a7eb5a9654a097b07e9cbaf4c45d2fe93f1ecec184f5e4eae1e19728bc8ac2";
const WRITABLE_PATH: &str = "apps/session-command-center-preview/src/opus";
/// A project-specific money lesson. It must stay inside its own scope.
const FINANCE_LESSON_CAUSE: &str =
    "The endpoint tariff fixture assumed a discounted price that this project never had.";

#[test]
fn implementation_preparation_binds_the_four_controls_with_an_empty_registry() {
    let root = temporary();
    let prepared = prepare(root.path(), selection_request(), None);
    let controls = prepared["preparation_controls"]
        .as_array()
        .expect("bound controls");

    assert_eq!(
        controls
            .iter()
            .map(|control| control["id"].as_str().expect("control id"))
            .collect::<Vec<_>>(),
        brief::PREPARATION_CONTROL_IDS,
        "an implementation Brief must bind every declared control"
    );
    for control in controls {
        for field in ["id", "version", "instruction", "evidence"] {
            assert!(
                control[field].as_str().is_some_and(|text| !text.is_empty()),
                "control field {field} must be a non-empty string"
            );
        }
    }

    // The registry is empty, so no lesson text exists. The controls are still
    // there, which is the point: preparation does not depend on a lesson.
    assert_eq!(
        prepared["lesson_selection_receipt"]["candidate_lessons"],
        json!([])
    );

    let compiled = &prepared["compiled_brief"];
    let markdown = compiled["markdown"].as_str().expect("markdown");
    assert!(markdown.contains("## Preparation controls"));
    for control in controls {
        let instruction = control["instruction"].as_str().expect("instruction");
        assert!(
            markdown.contains(instruction),
            "control {} is missing from the compiled Brief markdown",
            control["id"]
        );
    }

    let marker = &stable_prefix(compiled)["preparation_controls"];
    assert_eq!(marker["scope"], json!("implementation"));
    assert_eq!(
        marker["set_version"],
        json!(brief::PREPARATION_CONTROL_SET_VERSION)
    );
    assert_eq!(
        marker["digest"],
        json!(brief::digest(&prepared["preparation_controls"]).expect("controls digest")),
        "the compiled Brief must bind the exact control bytes"
    );

    // The dispatch seam sees the same four controls.
    let request = phase_request(prepared);
    assert_eq!(
        request
            .preparation_controls
            .as_array()
            .expect("dispatch controls")
            .len(),
        4
    );
}

#[test]
fn tampered_controls_are_refused_by_both_consumers_after_resealing() {
    let root = temporary();
    let prepared = prepare(root.path(), selection_request(), None);

    let mut edited = prepared.clone();
    edited["preparation_controls"][3]["instruction"] =
        json!("Read whatever source the diagnostic names.");
    assert_refused(reseal(edited), "an edited control instruction");

    let mut downgraded = prepared.clone();
    downgraded["preparation_controls"][0]["version"] = json!("v0");
    assert_refused(reseal(downgraded), "a rewritten control version");

    let mut dropped = prepared.clone();
    let remaining = dropped["preparation_controls"]
        .as_array()
        .expect("controls")
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>();
    dropped["preparation_controls"] = json!(remaining);
    assert_refused(reseal(dropped), "a missing mandatory control");

    let mut deleted = prepared.clone();
    deleted
        .as_object_mut()
        .expect("prepared object")
        .remove("preparation_controls");
    assert_refused(
        reseal(deleted),
        "deleting the controls from a new-format envelope",
    );

    // A control cannot be silenced by removing it from the prompt either.
    let mut hidden = prepared;
    let markdown = hidden["compiled_brief"]["markdown"]
        .as_str()
        .expect("markdown")
        .replace(brief::PREPARATION_CONTROL_IDS[3], "removed-control");
    let instruction = hidden["preparation_controls"][3]["instruction"]
        .as_str()
        .expect("instruction")
        .to_owned();
    hidden["compiled_brief"]["markdown"] = json!(markdown.replace(&instruction, "see elsewhere"));
    hidden["compiled_brief_digest"] =
        json!(brief::digest(&hidden["compiled_brief"]).expect("compiled digest"));
    assert_refused(reseal(hidden), "a control missing from the Brief markdown");
}

#[test]
fn historical_envelope_without_controls_stays_valid() {
    let root = temporary();
    let historical = as_historical(prepare(root.path(), selection_request(), None));

    prepared::parse(&arguments("understanding", historical.clone()))
        .expect("a historical envelope must stay dispatchable");
    assert!(
        historical.get("preparation_controls").is_none(),
        "the historical fixture must carry no control field"
    );

    // A historical compiled Brief binds no controls, so an envelope cannot
    // claim any either.
    let mut claimed = historical;
    claimed["preparation_controls"] = brief::preparation_controls(Some("implementation"));
    assert_refused(reseal(claimed), "controls without a compiled binding");
}

#[test]
fn a_declared_role_that_is_not_implementation_records_why_controls_are_empty() {
    let root = temporary();
    let mut research = selection_request();
    research["task_role"] = json!("research");
    let prepared = prepare(root.path(), research, None);
    assert_eq!(prepared["preparation_controls"], json!([]));
    let compiled = &prepared["compiled_brief"];
    assert_eq!(
        stable_prefix(compiled)["preparation_controls"]["scope"],
        json!("non_implementation")
    );
    assert!(
        compiled["markdown"]
            .as_str()
            .expect("markdown")
            .contains("- none (control scope: non_implementation)"),
        "an empty control list must state its own reason"
    );
    prepared::parse(&arguments("understanding", prepared)).expect("empty controls stay bindable");
}

#[test]
fn a_request_without_a_declared_role_stays_unclassified() {
    let root = temporary();
    let mut unclassified = selection_request();
    unclassified
        .as_object_mut()
        .expect("request object")
        .remove("task_role");
    let prepared = prepare(root.path(), unclassified, None);
    assert_eq!(prepared["preparation_controls"], json!([]));
    assert_eq!(
        stable_prefix(&prepared["compiled_brief"])["preparation_controls"]["scope"],
        json!("unclassified_task_role"),
        "a missing role is recorded as unclassified, never as an implementation"
    );
}

#[test]
fn controls_instruct_named_context_requests_and_independent_checks() {
    let controls = brief::preparation_controls(Some("implementation"));
    let text = |id: &str| {
        controls
            .as_array()
            .expect("controls")
            .iter()
            .find(|control| control["id"] == json!(id))
            .map(|control| {
                format!(
                    "{} {}",
                    control["instruction"].as_str().expect("instruction"),
                    control["evidence"].as_str().expect("evidence")
                )
            })
            .unwrap_or_else(|| panic!("missing control {id}"))
    };

    let protected = text("protected-oracle");
    assert!(protected.contains("Context Request"));
    assert!(protected.contains("needs_context"));
    assert!(protected.contains("never open that path or retry a denied one with another tool"));
    assert!(protected.contains("is not a source grant"));

    assert!(text("independent-oracle").contains("discriminating check"));
    assert!(text("boundary-contract").contains("producer"));
    assert!(text("boundary-contract").contains("consumer"));

    let failures = text("failure-paths");
    assert!(failures.contains("before and after the external call"));
    assert!(failures.contains("unknown"));

    // Engineering controls, not model claims: no model identity and no scored
    // comparison may appear in the mandatory set.
    for control in controls.as_array().expect("controls") {
        let text = format!("{} {}", control["instruction"], control["evidence"]);
        for forbidden in ["claude", "opus", "gpt", "better than", "score"] {
            assert!(
                !text.to_lowercase().contains(forbidden),
                "control {} must not carry a model claim: {forbidden}",
                control["id"]
            );
        }
    }
}

#[test]
fn a_scoped_project_lesson_never_becomes_a_universal_control() {
    let root = temporary();
    let cycle = seeded_cycle(root.path());
    activate_finance_lesson(&cycle);

    let owning = prepare_with(&cycle, root.path(), selection_request(), None);
    let mut other_project = selection_request();
    other_project["project_namespace"] = json!("project-unrelated");
    let unrelated = prepare_with(&cycle, root.path(), other_project, None);

    let lessons =
        |prepared: &Value| prepared["lesson_selection_receipt"]["candidate_lessons"].clone();
    assert!(
        lessons(&owning)
            .as_array()
            .expect("lessons")
            .iter()
            .any(|lesson| lesson["cause"] == json!(FINANCE_LESSON_CAUSE)),
        "the lesson must reach its own scope"
    );
    assert_eq!(
        lessons(&unrelated),
        json!([]),
        "a project lesson must not reach another project"
    );

    // The mandatory control set is identical in both scopes, and the money
    // lesson is nowhere inside it.
    assert_eq!(
        owning["preparation_controls"],
        unrelated["preparation_controls"]
    );
    assert_eq!(
        owning["preparation_controls"],
        brief::preparation_controls(Some("implementation"))
    );
    assert!(
        !unrelated["compiled_brief"]["markdown"]
            .as_str()
            .expect("markdown")
            .contains(FINANCE_LESSON_CAUSE),
        "a scoped lesson must not leak into another project's Brief"
    );
}

#[test]
fn the_understanding_gate_states_its_literals_and_index_base() {
    let root = temporary();
    let prepared = prepare(root.path(), selection_request(), None);
    let markdown = prepared["compiled_brief"]["markdown"]
        .as_str()
        .expect("markdown")
        .to_owned();
    assert!(markdown.contains("status must be exactly aligned, needs_context or conflict."));
    assert!(markdown.contains("All indices are zero-based"));
    assert!(markdown.contains("deliverables[0]"));
    assert!(markdown.contains("acceptance_oracles[0]"));
}

/// Both consumers must refuse the same tampered envelope.
fn assert_refused(prepared: Value, what: &str) {
    assert!(
        session_command_center_preview::learning::PreparedDelegation::parse(prepared.clone())
            .is_err(),
        "the learning parser accepted {what}"
    );
    let error = prepared::parse(&arguments("understanding", prepared))
        .err()
        .unwrap_or_else(|| panic!("the dispatch seam accepted {what}"));
    assert!(
        [
            "preparation_controls_unbound",
            "prepared_delegation_invalid"
        ]
        .contains(&error.code.as_str()),
        "unexpected refusal code {} for {what}",
        error.code
    );
}

fn stable_prefix(compiled: &Value) -> Value {
    serde_json::from_str(compiled["stable_prefix"].as_str().expect("stable prefix"))
        .expect("stable prefix json")
}

fn phase_request(prepared: Value) -> prepared::PhaseRequest {
    prepared::parse(&arguments("understanding", prepared))
        .expect("bound phase")
        .expect("explicit phase")
}

fn arguments(phase: &str, prepared: Value) -> Map<String, Value> {
    let mut args = Map::new();
    args.insert("task".into(), json!(PACKET_ID));
    args.insert("phase".into(), json!(phase));
    args.insert("prepared_delegation".into(), prepared);
    args
}

/// Reseal an edited envelope the way a host would, so a rejection has to come
/// from the control cross-check and not from a stale digest.
fn reseal(mut prepared: Value) -> Value {
    prepared["resolved_packet_digest"] =
        json!(brief::digest(&prepared["resolved_packet"]).expect("packet digest"));
    let mut unsigned = prepared.as_object().expect("prepared object").clone();
    unsigned.remove("prepared_delegation_digest");
    prepared["prepared_delegation_digest"] =
        json!(brief::digest(&Value::Object(unsigned)).expect("delegation digest"));
    prepared
}

/// The same envelope as it would have been produced before controls existed:
/// no marker in the compiled stable prefix and no field in the envelope.
fn as_historical(mut prepared: Value) -> Value {
    let mut stable = stable_prefix(&prepared["compiled_brief"]);
    stable
        .as_object_mut()
        .expect("stable prefix object")
        .remove("preparation_controls");
    let text = brief::canonical_json(&stable).expect("stable prefix text");
    prepared["compiled_brief"]["stable_prefix_digest"] =
        json!(brief::sha256_bytes(text.as_bytes()));
    prepared["compiled_brief"]["stable_prefix"] = json!(text);
    prepared["compiled_brief_digest"] =
        json!(brief::digest(&prepared["compiled_brief"]).expect("compiled digest"));
    prepared
        .as_object_mut()
        .expect("prepared object")
        .remove("preparation_controls");
    reseal(prepared)
}

fn temporary() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn seeded_cycle(base: &Path) -> LearningCycle {
    let cycle = LearningCycle::new(base.join("learning-state"));
    if !base.join("learning-state").join("registry.json").exists() {
        cycle.record(&ledger_event(0)).expect("seed ledger");
    }
    cycle
}

fn prepare(base: &Path, request: Value, accepted: Option<&str>) -> Value {
    let cycle = seeded_cycle(base);
    prepare_with(&cycle, base, request, accepted)
}

fn prepare_with(
    cycle: &LearningCycle,
    base: &Path,
    request: Value,
    accepted: Option<&str>,
) -> Value {
    let outcome = cycle
        .prepare(
            &packet(),
            &request,
            &manifest(),
            ROUTE,
            &SKILL_NAMES.map(str::to_owned),
            &json!({}),
            &staged_skills(base),
            accepted,
            Some(NOW),
            &observed(&request),
        )
        .expect("prepare delegation");
    match outcome {
        PrepareOutcome::Ready(prepared) => prepared.into_value(),
        PrepareOutcome::Blocked(_) => panic!("unexpected preparation block"),
    }
}

fn activate_finance_lesson(cycle: &LearningCycle) {
    let events = [ledger_event(1), ledger_event(2)];
    let digests = events
        .iter()
        .map(|event| {
            cycle.record(event).expect("record evidence")["record_digest"]
                .as_str()
                .expect("record digest")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let request = selection_request();
    cycle
        .activate(
            &json!({
                "schema_version": 1,
                "lesson_id": "finance-tariff-lesson",
                "lesson": {
                    "version": "v1",
                    "cause": FINANCE_LESSON_CAUSE,
                    "falsifier": "Two comparable attempts price the endpoint from the recorded tariff.",
                    "holdout": "Read the tariff from the recorded invoice instead of the fixture.",
                    "expiry": "Review after two comparable attempts.",
                    "rollback": "Remove the lesson if the tariff becomes a contract field.",
                },
                "scope": {
                    "deployment_namespace": request["deployment_namespace"],
                    "owner_namespace": request["owner_namespace"],
                    "project_namespace": request["project_namespace"],
                    "policy_namespace": request["policy_namespace"],
                    "provider": request["provider"],
                    "model": request["model"],
                    "harness": request["harness"],
                    "reasoning": request["reasoning"],
                    "harness_release": request["harness_release"],
                    "agent_mode": request["agent_mode"],
                    "brief_version": request["brief_version"],
                    "understanding_policy": request["understanding_policy"],
                },
                "evidence_record_digests": digests,
                "expires_at": EXPIRES_AT,
                "decision_reason": "Root accepted two comparable observations in this project.",
                "activated_by": "sol",
            }),
            Some(ACTIVATED_AT),
        )
        .expect("activate lesson");
}

fn staged_skills(base: &Path) -> PathBuf {
    let root = base.join("staged-skills");
    for name in SKILL_NAMES {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create skill fixture");
        fs::write(directory.join("SKILL.md"), skill_bytes(name)).expect("write skill fixture");
    }
    root
}

fn skill_bytes(name: &str) -> String {
    format!("# {name}\n\nfixture contract\n")
}

fn compiled_skills() -> Value {
    json!(
        SKILL_NAMES
            .iter()
            .map(|name| json!({
                "relative_path": format!(".claude/skills/{name}/SKILL.md"),
                "sha256": brief::sha256_bytes(skill_bytes(name).as_bytes()),
            }))
            .collect::<Vec<_>>()
    )
}

fn packet() -> Value {
    json!({
        "schema_version": 1,
        "packet_id": PACKET_ID,
        "task_family": "automatic-failure-improvement",
        "outcome": "Prepare every implementation Brief against known engineering failures.",
        "deliverables": ["One bound control set"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Rust only"],
        "acceptance_oracles": ["The compiled Brief carries the declared controls"],
        "context_plan": {
            "must_know": ["preparation seam"],
            "may_discover": ["directly referenced contracts"],
            "excluded": ["credentials"],
            "relevant_failures": ["unbound components"],
        },
        "authority": {
            "acceptance_owner": "GPT-6 Astra/high",
            "worker_may_decide": ["local implementation details"],
        },
        "stop_conditions": ["Missing binding fails closed"],
        "execution_binding": {
            "source_epoch": SOURCE_EPOCH,
            "skills": compiled_skills(),
            "writable_paths": [WRITABLE_PATH],
        },
    })
}

fn selection_request() -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": "project-f",
        "policy_namespace": "fixture-policy-v1",
        "task_family": "automatic-failure-improvement",
        "provider": "anthropic",
        "model": "claude-opus-5-5",
        "harness": "claude-code",
        "profile": "opus-bridge-worker",
        "reasoning": "xhigh",
        "harness_release": "2.1.220",
        "agent_mode": "claude-code-worktree",
        "brief_version": brief::BRIEF_VERSION,
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": brief::IMPLEMENTATION_TASK_ROLE,
        "runtime_host_route_id": ROUTE,
    })
}

/// One adjudicated attempt. Two lesson evidence handles must name two distinct
/// attempts, so the receipt and parent identities vary per index.
fn ledger_event(index: u8) -> Value {
    let request = selection_request();
    json!({
        "schema_version": 2,
        "ts": format!("2026-09-08T10:0{index}:00Z"),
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
        "context_digest": "1111111111111111111111111111111111111111111111111111111111111111",
        "skill_digest": "2222222222222222222222222222222222222222222222222222222222222222",
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": format!("{value:064x}", value = index + 40),
            "final_receipt_digest": format!("{value:064x}", value = index + 50),
            "packet_digest": format!("{value:064x}", value = index + 60),
            "task_role": request["task_role"],
            "logical_parent_packet_id": format!("fixture-parent-{index}"),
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

/// The Claude Code release and digest observed when the delegation is
/// prepared: the release the selection request names.
fn observed(request: &Value) -> Seal {
    Seal {
        family: request["harness"]
            .as_str()
            .expect("request harness")
            .to_owned(),
        release: request["harness_release"]
            .as_str()
            .expect("request release")
            .to_owned(),
        sha256: "1f0f6a4dbb2f4c5a9e0c58a2d1b47c3e5a6f7089badc0ffee1234567890abcde".to_owned(),
    }
}

fn manifest() -> Value {
    json!({
        "schemaVersion": 2,
        "agentModes": {
            "claude-code-worktree": {
                "harnessFamily": "claude-code",
                "nativePreset": "stream-json-isolated-worktree",
                "status": "proven",
            },
        },
        "modelTargets": {
            "anthropic-claude-opus-5-xhigh": {
                "provider": "anthropic",
                "model": "claude-opus-5-5",
                "reasoning": "xhigh",
            },
        },
        "capabilityProfiles": {
            "opus-bridge-worker": {
                "requiredSkills": ["ponytail", "orch-worker"],
                "inputPolicy": "standard",
            },
        },
        "routes": {
            ROUTE: {
                "harnessFamily": "claude-code",
                "agentModeId": "claude-code-worktree",
                "modelTargetId": "anthropic-claude-opus-5-xhigh",
                "capabilityProfileId": "opus-bridge-worker",
                "status": "proven",
                "selectionEnabled": true,
            },
        },
    })
}

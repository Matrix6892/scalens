//! Root-owned public acceptance examples, frozen before candidate delivery.
use serde_json::{Value, json};
use session_command_center_preview::{
    brief::canonical_json,
    learning::{LearningError, compile_experience_capsule, render_capsule_text},
};

fn direction() -> Value {
    let actor = json!({"role":"implement","manufacturer":"test","provider":"test",
        "model_requested":"fixture","model_observed":"unknown","effort_requested":"high",
        "effort_observed":"unknown","harness":"fixture","harness_version":"1"});
    json!({"setters":[actor.clone()],"executor":actor,"reviewers":[]})
}

fn history() -> Value {
    json!({"schema_version":1,"truncated":false,"policy_effect":"none",
        "match_basis":"relevant_history_not_comparable_evidence","records":[{
        "schema_version":1,"experience_id":"root-fixture","recorded_at":"2026-09-20T16:00:00Z",
        "project":"other-project","task_family":"other-family","task_contract_digest":"a".repeat(64),
        "brief_digest":"b".repeat(64),"direction":direction(),"prior_experience_id":null,
        "intervention":"Fixture only","prediction":null,
        "outcome":{"status":"failed","cause":"brief","summary":"Fixture failure"},
        "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":null,"root_review_ms":null},
        "evidence_refs":["test:fixture"],"tags":["fixture"]}]})
}

fn card(id: &str) -> Value {
    json!({"card_id":id,"card_version":1,"project":"other-project","task_family":"other-family",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,
        "when":"Новая задача","instruction":"Если цена неизвестна, то сохрани null.",
        "failure_prevented":"Неизвестное стало нулём","evidence_ids":["root-fixture"],
        "evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: другой исполнитель",
        "tags":["advisory-capsule","fixture"]})
}

fn request(cards: Vec<Value>, budget: usize) -> Value {
    json!({"schema_version":1,"target":{"project":"other-project","task_family":"other-family",
        "direction":null},"byte_budget":budget,"candidates":cards})
}

#[test]
fn generic_projects_failed_evidence_and_unknown_identity_survive_to_consumer() {
    let h = history();
    let c = card("card-abc");
    let q = request(vec![c.clone()], 2048);
    let result = compile_experience_capsule(&h, &q).unwrap();
    assert_eq!(result["selected"], json!([c]));
    assert_eq!(
        result["history_basis"]["non_accepted_experience_ids"],
        json!(["root-fixture"])
    );
    assert_eq!(result["policy_effect"], "none");
    let rendered = render_capsule_text(&result).unwrap();
    assert!(rendered.contains("Если цена неизвестна, то сохрани null."));
    assert!(rendered.contains("root-fixture"));
    assert_eq!(h, history());
    assert_eq!(q, request(vec![card("card-abc")], 2048));
}

#[test]
fn unknown_pair_keeps_single_trial_strength_and_transfer_uncertainty() {
    let mut h = history();
    for actor in ["setters/0", "executor"] {
        for field in [
            "manufacturer",
            "provider",
            "model_requested",
            "model_observed",
            "harness",
            "harness_version",
        ] {
            *h.pointer_mut(&format!("/records/0/direction/{actor}/{field}"))
                .unwrap() = json!("unknown");
        }
    }
    let mut second = h["records"][0].clone();
    second["experience_id"] = json!("root-fixture-second");
    h["records"].as_array_mut().unwrap().push(second);
    let mut c = card("card-unknown-pair");
    c["evidence_ids"] = json!(["root-fixture", "root-fixture-second"]);
    c["evidence_strength"] = json!("observed_single_trial");
    let q = request(vec![c.clone()], 4096);
    let original_history = h.clone();
    let original_request = q.clone();
    let capsule = compile_experience_capsule(&h, &q).unwrap();
    assert_eq!(
        canonical_json(&capsule["selected"]).unwrap(),
        canonical_json(&json!([c.clone()])).unwrap()
    );
    assert_eq!(
        capsule["selected"][0]["evidence_strength"],
        "observed_single_trial"
    );
    assert_eq!(capsule["selected"][0]["uncertainty"], c["uncertainty"]);
    assert_eq!(
        capsule["match_basis"],
        "relevant_history_not_comparable_evidence"
    );
    assert_eq!(capsule["policy_effect"], "none");
    let rendered = render_capsule_text(&capsule).unwrap();
    assert!(rendered.contains("evidence_strength=observed_single_trial"));
    assert!(!rendered.contains("observed_repeated"));
    assert!(rendered.contains(c["uncertainty"].as_str().unwrap()));
    assert_eq!(h, original_history);
    assert_eq!(q, original_request);

    c["uncertainty"] = json!("другой исполнитель");
    match compile_experience_capsule(&h, &request(vec![c], 4096)) {
        Err(LearningError::Contract(message)) => {
            assert!(message.contains("card-unknown-pair") && message.contains("uncertainty"));
        }
        result => panic!("expected named uncertainty refusal, got {result:?}"),
    }
}

#[test]
fn role_transfer_remains_advisory_while_exact_direction_is_omitted() {
    let h = history();
    let mut transfer = card("card-role-transfer");
    transfer["uncertainty"] = json!("гипотеза: исполнитель стал проверяющим");
    let mut exact = transfer.clone();
    exact["card_id"] = json!("card-role-exact");
    exact["scope"] = json!("exact_direction");
    exact["direction_source_experience_id"] = json!("root-fixture");
    let mut target = direction();
    let mut reviewer = h["records"][0]["direction"]["executor"].clone();
    reviewer["role"] = json!("review");
    target["reviewers"] = json!([reviewer]);
    target["executor"]["model_requested"] = json!("another-fixture");
    let mut q = request(vec![exact, transfer.clone()], 4096);
    q["target"]["direction"] = target;
    let capsule = compile_experience_capsule(&h, &q).unwrap();
    assert_eq!(capsule["selected"], json!([transfer]));
    assert_eq!(capsule["omitted"].as_array().unwrap().len(), 1);
    assert_eq!(capsule["omitted"][0]["card_id"], "card-role-exact");
    assert_eq!(
        capsule["omitted"][0]["reason"],
        "direction_mismatch_exact_scope"
    );
    let rendered = render_capsule_text(&capsule).unwrap();
    assert!(rendered.contains("(направление из: none)"));
    assert!(rendered.contains("гипотеза: исполнитель стал проверяющим"));
    assert!(rendered.contains("match_basis=relevant_history_not_comparable_evidence"));
    assert!(rendered.contains("policy_effect=none"));
}

#[test]
fn exact_scope_precedes_transfer_and_requires_ordered_setters_and_reviewers() {
    let mut chain = direction();
    let mut setter = chain["setters"][0].clone();
    setter["role"] = json!("edit_brief");
    setter["model_requested"] = json!("second-setter");
    chain["setters"].as_array_mut().unwrap().push(setter);
    let mut first_reviewer = chain["executor"].clone();
    first_reviewer["role"] = json!("review");
    let mut second_reviewer = first_reviewer.clone();
    second_reviewer["model_requested"] = json!("second-reviewer");
    chain["reviewers"] = json!([first_reviewer, second_reviewer]);
    let mut h = history();
    h["records"][0]["direction"] = chain.clone();
    let transfer = card("card-aaa");
    let mut exact = card("card-zzz");
    exact["scope"] = json!("exact_direction");
    exact["direction_source_experience_id"] = json!("root-fixture");
    let mut q = request(vec![transfer.clone(), exact.clone()], 4096);
    q["target"]["direction"] = chain.clone();
    assert_eq!(
        compile_experience_capsule(&h, &q).unwrap()["selected"],
        json!([exact.clone(), transfer.clone()])
    );
    let mut reversed_setters = chain.clone();
    reversed_setters["setters"]
        .as_array_mut()
        .unwrap()
        .reverse();
    let mut reversed_reviewers = chain;
    reversed_reviewers["reviewers"]
        .as_array_mut()
        .unwrap()
        .reverse();
    for target in [Value::Null, reversed_setters, reversed_reviewers] {
        q["target"]["direction"] = target;
        let capsule = compile_experience_capsule(&h, &q).unwrap();
        assert_eq!(capsule["selected"], json!([transfer.clone()]));
        assert_eq!(capsule["omitted"].as_array().unwrap().len(), 1);
        assert_eq!(capsule["omitted"][0]["card_id"], "card-zzz");
        assert_eq!(
            capsule["omitted"][0]["reason"],
            "direction_mismatch_exact_scope"
        );
    }
    exact["direction_source_experience_id"] = json!("outside-evidence");
    match compile_experience_capsule(&h, &request(vec![exact], 4096)) {
        Err(LearningError::Contract(message)) => {
            assert!(
                message.contains("card-zzz") && message.contains("direction_source_experience_id")
            );
        }
        result => panic!("expected named source refusal, got {result:?}"),
    }
}

#[test]
fn multiple_mismatches_have_one_order_independent_omission_per_card() {
    let mut candidates = vec![card("card-triple-b"), card("card-triple-a")];
    for c in &mut candidates {
        c["project"] = json!("foreign-project");
        c["task_family"] = json!("foreign-family");
        c["evidence_ids"] = json!(["missing-source"]);
    }
    let forward =
        compile_experience_capsule(&history(), &request(candidates.clone(), 256)).unwrap();
    candidates.reverse();
    let reverse = compile_experience_capsule(&history(), &request(candidates, 256)).unwrap();
    assert_eq!(
        canonical_json(&forward).unwrap(),
        canonical_json(&reverse).unwrap()
    );
    assert_eq!(forward["selected"], json!([]));
    assert_eq!(forward["bytes_used"], 0);
    let omitted = forward["omitted"].as_array().unwrap();
    assert_eq!(omitted.len(), 2);
    assert_eq!(omitted[0]["card_id"], "card-triple-a");
    assert_eq!(omitted[1]["card_id"], "card-triple-b");
    for omission in omitted {
        assert_eq!(omission["reason"], "project_mismatch");
    }
}

#[test]
fn utf8_budget_skips_whole_middle_card_and_keeps_later_small_card() {
    let a = card("card-aaa");
    let mut b = card("card-bbb");
    b["when"] = json!("я".repeat(65));
    let c = card("card-ccc");
    let budget = canonical_json(&a).unwrap().len() + canonical_json(&c).unwrap().len();
    let result =
        compile_experience_capsule(&history(), &request(vec![b, c.clone(), a.clone()], budget))
            .unwrap();
    assert_eq!(result["selected"], json!([a, c]));
    assert_eq!(result["bytes_used"], budget);
    assert_eq!(result["omitted"][0]["reason"], "exceeds_remaining_budget");
}

#[test]
fn evidence_from_another_project_cannot_support_the_card() {
    let mut h = history();
    h["records"][0]["project"] = json!("foreign");
    let result = compile_experience_capsule(&h, &request(vec![card("card-abc")], 2048)).unwrap();
    assert_eq!(result["selected"], json!([]));
    assert_eq!(result["omitted"][0]["reason"], "evidence_not_in_history");
}

#[test]
fn version_duplicates_are_order_independent_and_never_silently_lost() {
    let old = card("card-abc");
    let mut new = old.clone();
    new["card_version"] = json!(2);
    let mut candidates = vec![new.clone(), old.clone(), new, old];
    let first = compile_experience_capsule(&history(), &request(candidates.clone(), 2048)).unwrap();
    candidates.reverse();
    let reversed = compile_experience_capsule(&history(), &request(candidates, 2048)).unwrap();
    assert_eq!(
        canonical_json(&first).unwrap(),
        canonical_json(&reversed).unwrap()
    );
    assert_eq!(first["selected"].as_array().unwrap().len(), 1);
    assert_eq!(first["omitted"].as_array().unwrap().len(), 3);
    assert_eq!(first["selected"][0]["card_version"], 2);
    let mut conflict = card("card-abc");
    conflict["when"] = json!("Иное условие");
    assert!(
        compile_experience_capsule(&history(), &request(vec![card("card-abc"), conflict], 2048))
            .is_err()
    );
}

#[test]
fn changed_effort_is_not_exact_and_malformed_or_truncated_history_is_refused() {
    let mut c = card("card-abc");
    c["scope"] = json!("exact_direction");
    c["direction_source_experience_id"] = json!("root-fixture");
    let mut q = request(vec![c], 2048);
    q["target"]["direction"] = direction();
    assert_eq!(
        compile_experience_capsule(&history(), &q).unwrap()["selected"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    q["target"]["direction"]["executor"]["effort_requested"] = json!("max");
    assert_eq!(
        compile_experience_capsule(&history(), &q).unwrap()["omitted"][0]["reason"],
        "direction_mismatch_exact_scope"
    );
    let mut h = history();
    h["truncated"] = json!(true);
    assert!(compile_experience_capsule(&h, &q).is_err());
    h = history();
    h["records"][0]["direction"] = json!({});
    assert!(compile_experience_capsule(&h, &q).is_err());
}

#[test]
fn renderer_cannot_hide_a_changed_policy_marker() {
    let mut capsule =
        compile_experience_capsule(&history(), &request(vec![card("card-abc")], 2048)).unwrap();
    capsule["policy_effect"] = json!("routing_changed");
    assert!(render_capsule_text(&capsule).is_err());
}

#[test]
fn cli_renders_reviewed_advice_without_creating_learning_state() {
    let scratch =
        tempfile::tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
            .unwrap();
    let history_file = scratch.path().join("history.json");
    let request_file = scratch.path().join("request.json");
    let state = scratch.path().join("untouched-state");
    std::fs::write(&history_file, canonical_json(&history()).unwrap()).unwrap();
    std::fs::write(
        &request_file,
        canonical_json(&request(vec![card("card-abc")], 2048)).unwrap(),
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-capsule", "--history"])
        .arg(&history_file)
        .arg("--request")
        .arg(&request_file)
        .args(["--format", "text", "--state-root"])
        .arg(&state)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Если цена неизвестна, то сохрани null."));
    assert!(text.contains("root-fixture"));
    assert!(!state.exists());
}

#[test]
fn renderer_requires_target_direction_and_closed_target_shape() {
    let capsule =
        compile_experience_capsule(&history(), &request(vec![card("card-abc")], 2048)).unwrap();
    for target in [
        json!({"project":"other-project","task_family":"other-family"}),
        json!({"project":"other-project","task_family":"other-family","direction":false}),
        json!({"project":"other-project","task_family":"other-family","direction":null,"extra":1}),
    ] {
        let mut malformed = capsule.clone();
        malformed["target"] = target;
        assert!(
            render_capsule_text(&malformed).is_err(),
            "malformed target rendered: {}",
            malformed["target"]
        );
    }
}

#[test]
fn closed_contract_refuses_malformed_requests_even_when_card_would_be_omitted() {
    let base = request(vec![card("card-abc")], 2048);
    for (pointer, value) in [
        ("/schema_version", json!(2)),
        ("/byte_budget", json!(255)),
        ("/byte_budget", json!(65537)),
        ("/byte_budget", json!(256.5)),
        ("/candidates", json!([])),
        ("/target/direction", json!({})),
        ("/candidates/0/card_version", json!(0)),
        ("/candidates/0/card_id", json!("bad/id")),
        ("/candidates/0/scope", json!("automatic")),
        ("/candidates/0/instruction", json!("я".repeat(131))),
        (
            "/candidates/0/evidence_ids",
            json!(["root-fixture", "root-fixture"]),
        ),
        ("/candidates/0/tags", json!(["no-advice-tag", "fixture"])),
        ("/candidates/0/uncertainty", json!("proven universally")),
        (
            "/candidates/0/direction_source_experience_id",
            json!("root-fixture"),
        ),
    ] {
        let mut bad = base.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert!(
            compile_experience_capsule(&history(), &bad).is_err(),
            "accepted invalid {pointer}"
        );
    }
    let mut hidden = base.clone();
    hidden["candidates"][0]["project"] = json!("ineligible");
    hidden["candidates"][0]["surprise"] = json!(1);
    assert!(compile_experience_capsule(&history(), &hidden).is_err());
    let mut duplicate_history = history();
    duplicate_history["records"]
        .as_array_mut()
        .unwrap()
        .push(history()["records"][0].clone());
    assert!(compile_experience_capsule(&duplicate_history, &base).is_err());
    assert!(compile_experience_capsule(&history(), &request(vec![card("card-abc")], 256)).unwrap()["selected"].as_array().unwrap().is_empty());
}

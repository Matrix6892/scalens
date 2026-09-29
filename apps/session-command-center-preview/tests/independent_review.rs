//! F5: current worker identities as bounded read-only reviewers.
//!
//! The selector, the shipped manifest and the preparation path must agree:
//! `independent_review` names only a read-only reviewer, a caller may ask for
//! one of the two exact opencode-go Flash reviewers, and a packet that asks any
//! reviewer route to write is refused before a model could be called.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use session_command_center_preview::brief::{self, BriefError};
use session_command_center_preview::harness::Seal;
use session_command_center_preview::learning::{LearningCycle, LearningError};
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::opus::harness_pin::pinned_claude_binary;
use session_command_center_preview::profiles;
use session_command_center_preview::routing::{
    self, CheapRouteOffer, Executor, QualityFloor, SelectionRequest, WorkClass,
};
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
/// The Flash reviewers as (route id, current exact model of its family).
fn flash_reviewers() -> [(&'static str, &'static str); 2] {
    [
        (
            routing::REVIEW_DEEPSEEK_ROUTE_ID,
            latest(routing::REVIEW_DEEPSEEK_FAMILY),
        ),
        (
            routing::REVIEW_GLM_ROUTE_ID,
            latest(routing::REVIEW_GLM_FAMILY),
        ),
    ]
}

fn shipped_manifest() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .expect("shipped manifest is JSON")
}

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn review(offer: Option<CheapRouteOffer>) -> routing::Selection {
    routing::select(&SelectionRequest {
        work_class: WorkClass::IndependentReview,
        cheap_route: offer,
        stated_untested_threat: false,
    })
}

fn offer(route_id: &str, model: &str, reasoning: &str) -> CheapRouteOffer {
    CheapRouteOffer {
        route_id: route_id.to_owned(),
        model: model.to_owned(),
        reasoning: reasoning.to_owned(),
        preferred: true,
        reason: "reviewer_requested_by_caller".to_owned(),
    }
}

/// Offers that are close to, but not exactly, a reviewer identity, plus the
/// identities of every writer and non-review route.
fn wrong_offers() -> Vec<CheapRouteOffer> {
    vec![
        offer(
            routing::REVIEW_DEEPSEEK_ROUTE_ID,
            latest(routing::REVIEW_DEEPSEEK_FAMILY),
            "high",
        ),
        offer(
            routing::REVIEW_GLM_ROUTE_ID,
            latest(routing::REVIEW_GLM_FAMILY),
            "xhigh",
        ),
        offer(
            routing::REVIEW_GLM_ROUTE_ID,
            latest(routing::REVIEW_DEEPSEEK_FAMILY),
            "max",
        ),
        offer(
            routing::REVIEW_GLM_ROUTE_ID,
            routing::REVIEW_DEEPSEEK_FAMILY,
            "max",
        ),
        offer(
            routing::REVIEW_DEEPSEEK_ROUTE_ID,
            "opencode-go/deepseek-v4.1-flash",
            "max",
        ),
        offer("opencode-go-kimi-review-max", "kimi-k3-flash", "max"),
        offer(
            routing::EXACT_BETA_ROUTE_ID,
            routing::EXACT_BETA_MODEL,
            routing::CHEAP_REASONING,
        ),
        offer(
            routing::LUNA_ROUTE_ID,
            latest(routing::LUNA_FAMILY),
            routing::CHEAP_REASONING,
        ),
        offer(
            "codex-luna-isolated-write",
            latest(routing::LUNA_FAMILY),
            "max",
        ),
        offer(
            "claude-code-opus-high",
            latest(routing::OPUS_FAMILY),
            "high",
        ),
        offer(
            "claude-code-opus-xhigh",
            latest(routing::OPUS_FAMILY),
            "xhigh",
        ),
    ]
}

fn packet(writable_paths: Option<Value>) -> Value {
    let mut packet = json!({
        "schema_version": 1,
        "packet_id": "f5-review-packet",
        "task_family": "independent-review",
        "outcome": "Return review findings as hypotheses for Root.",
        "deliverables": ["One findings list"],
        "non_goals": ["No edits"],
        "constraints": ["Read-only review"],
        "acceptance_oracles": ["Root verifies every finding"],
        "context_plan": {
            "must_know": ["the reviewed diff"],
            "may_discover": ["neighbouring tests"],
            "excluded": ["credentials"],
            "relevant_failures": ["invented findings"],
        },
        "authority": {
            "acceptance_owner": "Root",
            "worker_may_decide": ["finding order"],
        },
        "stop_conditions": ["The reviewed source is unavailable"],
    });
    if let Some(paths) = writable_paths {
        packet["execution_binding"] = json!({
            "source_epoch": "source-snapshot-1",
            "skills": [],
            "writable_paths": paths,
        });
    }
    packet
}

fn staged_skills(base: &Path) -> PathBuf {
    let root = base.join("staged-skills");
    for name in ["ponytail", "orch-worker"] {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create skill fixture");
        fs::write(directory.join("SKILL.md"), format!("# {name}\n")).expect("write skill");
    }
    root
}

/// What a dispatch observed for the harness family `route_id` binds.  The
/// release is one no manifest names: identities take the observed release.
fn observed(manifest: &Value, route_id: &str) -> Seal {
    Seal {
        family: brief::route_harness_family(manifest, route_id).unwrap_or_default(),
        release: "7.7.7".to_owned(),
        sha256: "f".repeat(64),
    }
}

fn compile(
    manifest: &Value,
    route_id: &str,
    packet: &Value,
    skills_root: &Path,
) -> brief::Result<Value> {
    compile_observed(
        manifest,
        route_id,
        packet,
        skills_root,
        &observed(manifest, route_id),
    )
}

fn compile_observed(
    manifest: &Value,
    route_id: &str,
    packet: &Value,
    skills_root: &Path,
    observed: &Seal,
) -> brief::Result<Value> {
    brief::compile_brief(
        packet,
        manifest,
        route_id,
        &["orch-worker".to_owned()],
        &json!({}),
        skills_root,
        observed,
    )
}

fn assert_read_only_refusal(error: &BriefError, route_id: &str) {
    match error {
        BriefError::ReadOnlyRoute {
            route_id: refused,
            capability_profile,
        } => {
            assert_eq!(refused, route_id);
            assert_eq!(capability_profile, "read-only-worker");
        }
        other => panic!("{route_id}: expected a read-only refusal, got {other}"),
    }
}

// ---------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------

#[test]
fn independent_review_parses_and_defaults_to_read_only_luna_at_max() {
    let class = WorkClass::parse("independent_review").expect("exact class name");
    assert_eq!(class, WorkClass::IndependentReview);
    assert_eq!(class.as_str(), "independent_review");
    assert!(!class.is_consequential());
    assert!(WorkClass::parse("review").is_err());

    let selection = review(None);
    assert_eq!(selection.executor, Executor::Luna);
    assert_eq!(
        selection.route_id.as_deref(),
        Some(routing::REVIEW_LUNA_MAX_ROUTE_ID)
    );
    assert_eq!(
        selection.model.as_deref(),
        Some(latest(routing::REVIEW_LUNA_FAMILY))
    );
    assert_eq!(selection.reasoning.as_deref(), Some("max"));
    assert_eq!(selection.quality_floor, QualityFloor::ReadOnlyReview);
    assert_eq!(selection.reason, "read_only_luna_is_the_default_reviewer");
    assert!(selection.rejected.is_empty());
    assert!(!selection.peer_review_required);

    // The output keeps the existing machine-readable shape.
    let rendered = serde_json::to_value(&selection).expect("selection JSON");
    assert_eq!(rendered["work_class"], "independent_review");
    assert_eq!(rendered["executor"], "luna");
    assert_eq!(rendered["quality_floor"], "read_only_review");
}

#[test]
fn an_explicit_exact_flash_offer_selects_that_reviewer_at_max() {
    for (route_id, model) in flash_reviewers() {
        let selection = review(Some(offer(route_id, model, "max")));
        assert_eq!(selection.executor, Executor::OpencodeFlash, "{route_id}");
        assert_eq!(selection.route_id.as_deref(), Some(route_id));
        assert_eq!(selection.model.as_deref(), Some(model));
        assert_eq!(selection.reasoning.as_deref(), Some("max"));
        assert_eq!(selection.quality_floor, QualityFloor::ReadOnlyReview);
        assert_eq!(selection.reason, "requested_exact_read_only_flash_reviewer");
        assert!(selection.rejected.is_empty(), "{route_id}");
    }

    // The high reviewer remains selectable on an exact offer.
    let luna = review(Some(offer(
        routing::REVIEW_LUNA_ROUTE_ID,
        latest(routing::REVIEW_LUNA_FAMILY),
        routing::REVIEW_LUNA_REASONING,
    )));
    assert_eq!(luna.executor, Executor::Luna);
    assert_eq!(luna.reason, "requested_exact_read_only_luna_reviewer");
    assert!(luna.rejected.is_empty());
}

#[test]
fn a_wrong_or_unknown_reviewer_offer_is_rejected_and_falls_back_to_luna() {
    for wrong in wrong_offers() {
        let selection = review(Some(wrong.clone()));
        assert_eq!(selection.executor, Executor::Luna, "{wrong:?}");
        assert_eq!(
            selection.route_id.as_deref(),
            Some(routing::REVIEW_LUNA_MAX_ROUTE_ID)
        );
        assert_eq!(
            selection.model.as_deref(),
            Some(latest(routing::REVIEW_LUNA_FAMILY))
        );
        assert_eq!(selection.rejected.len(), 1, "{wrong:?}");
        assert_eq!(selection.rejected[0].route_id, wrong.route_id);
        assert_eq!(selection.rejected[0].model, wrong.model);
        assert_eq!(
            selection.rejected[0].reason,
            "reviewer_identity_is_not_exact"
        );
    }

    // An offer its own producer did not prefer is recorded with its reason.
    let mut declined = offer(
        routing::REVIEW_DEEPSEEK_ROUTE_ID,
        latest(routing::REVIEW_DEEPSEEK_FAMILY),
        "max",
    );
    declined.preferred = false;
    declined.reason = "caller_withdrew_the_request".to_owned();
    let selection = review(Some(declined));
    assert_eq!(selection.executor, Executor::Luna);
    assert_eq!(selection.rejected[0].reason, "caller_withdrew_the_request");
}

#[test]
fn a_reviewer_offer_never_reaches_another_work_class() {
    let deepseek = offer(
        routing::REVIEW_DEEPSEEK_ROUTE_ID,
        latest(routing::REVIEW_DEEPSEEK_FAMILY),
        "max",
    );
    let cheap = routing::select(&SelectionRequest {
        work_class: WorkClass::SimpleChecked,
        cheap_route: Some(deepseek.clone()),
        stated_untested_threat: false,
    });
    assert_eq!(cheap.executor, Executor::Luna);
    assert_eq!(cheap.model.as_deref(), Some(latest(routing::LUNA_FAMILY)));
    assert_eq!(
        cheap.rejected[0].reason,
        "cheap_route_identity_is_not_exact"
    );

    let substantive = routing::select(&SelectionRequest {
        work_class: WorkClass::Substantive,
        cheap_route: Some(deepseek),
        stated_untested_threat: false,
    });
    assert_eq!(substantive.executor, Executor::Opus);
    assert_eq!(
        substantive.rejected[0].reason,
        "work_class_is_not_objectively_checkable"
    );
}

#[test]
fn independent_review_never_resolves_to_a_writer_or_opus() {
    let manifest = shipped_manifest();
    let mut offers = vec![None];
    offers.extend(
        routing::REVIEWER_ROUTE_IDENTITIES
            .iter()
            .map(|(route_id, family, reasoning)| Some(offer(route_id, family, reasoning))),
    );
    offers.extend(wrong_offers().into_iter().map(Some));
    for candidate in offers {
        let selection = review(candidate.clone());
        assert!(
            matches!(
                selection.executor,
                Executor::Luna | Executor::Sol | Executor::OpencodeFlash
            ),
            "{candidate:?} selected {:?}",
            selection.executor
        );
        let model = selection.model.as_deref().expect("reviewer model");
        assert_ne!(models::family_of(model), Some(routing::OPUS_FAMILY));
        assert!(!model.starts_with("claude-"), "{candidate:?}");

        // The named route is read-only in the shipped manifest and binds the
        // family of the model the selector reported.
        let route_id = selection.route_id.as_deref().expect("reviewer route");
        let route = &manifest["routes"][route_id];
        let profile = &manifest["capabilityProfiles"]
            [route["capabilityProfileId"].as_str().expect("profile id")];
        assert_eq!(route["capabilityProfileId"], "read-only-worker");
        assert_eq!(profile["permissions"], "read-only");
        assert!(profile.get("writableSurfaces").is_none());
        assert_eq!(profile["primaryCheckoutWrites"], false);
        let target = &manifest["modelTargets"][route["modelTargetId"].as_str().expect("target id")];
        assert_eq!(target["family"].as_str(), models::family_of(model));
        assert_eq!(target["reasoning"], selection.reasoning.as_deref().unwrap());
    }
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[test]
fn the_shipped_manifest_binds_every_reviewer_read_only_without_claiming_qualification() {
    let manifest = shipped_manifest();
    profiles::validate_document(&manifest).expect("shipped manifest validates");
    let ledger = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/worker-trust-ledger.md"),
    )
    .expect("worker trust ledger");
    for (route_id, family, _) in routing::REVIEWER_ROUTE_IDENTITIES {
        let route = &manifest["routes"][route_id];
        assert_eq!(
            route["selectionEnabled"],
            family != models::SOL,
            "{route_id}"
        );
        assert_eq!(route["status"], "declared_unproven", "{route_id}");
        assert!(route.get("qualificationEvidence").is_none(), "{route_id}");
        if family == models::SOL {
            // A user observation declares the response-only candidate; it must
            // not borrow another reviewer's historical run as qualification.
            assert!(route["observationEvidence"]["source"].as_str().is_some());
            assert!(route["observationEvidence"].get("ledger").is_none());
            continue;
        }
        assert_eq!(
            route["observationEvidence"]["ledger"],
            "docs/worker-trust-ledger.md"
        );
        // Each reviewer cites a row that really exists in the ledger.
        let task = route["observationEvidence"]["ledgerTask"]
            .as_str()
            .unwrap_or_else(|| panic!("{route_id} names no ledger task"));
        assert!(
            ledger.contains(&format!("| {task} |")),
            "{route_id}: {task}"
        );
    }
    let opencode = &manifest["harnesses"]["opencode-cli-2.0.14"];
    assert_eq!(opencode["release"], "2.0.14");
    assert_eq!(opencode["connector"], "scalens worker opencode");
    // Reviewer routes bind a harness family; the release entry above is
    // evidence of an observed run, never a pin.
    assert_eq!(
        manifest["routes"][routing::REVIEW_LUNA_ROUTE_ID]["harnessFamily"],
        "codex-cli"
    );
    for (route_id, _) in flash_reviewers() {
        assert_eq!(
            manifest["routes"][route_id]["harnessFamily"], "opencode-cli",
            "{route_id}"
        );
    }
    // A reviewer route is never named by a production slot.
    for slot in manifest["workerRoutePolicy"]
        .as_object()
        .expect("policy")
        .values()
    {
        assert!(
            routing::reviewer_identity(slot.as_str().unwrap_or_default()).is_none(),
            "{slot}"
        );
    }
}

#[test]
fn the_validator_refuses_a_reviewer_that_could_write_or_drift() {
    let luna = routing::REVIEW_LUNA_ROUTE_ID;

    // Even a proven reviewer may not borrow a write profile.
    let mut writer = shipped_manifest();
    writer["routes"][luna]["status"] = json!("proven");
    writer["routes"][luna]["capabilityProfileId"] = json!("isolated-write-worker");
    let error = profiles::validate_document(&writer).expect_err("write profile");
    assert!(
        error.to_string().contains("read-only capability profile"),
        "{error}"
    );

    // Unproven and write-capable is not an observed reviewer either.
    let mut unproven_writer = shipped_manifest();
    unproven_writer["routes"][routing::REVIEW_GLM_ROUTE_ID]["capabilityProfileId"] =
        json!("cell-worker");
    let error = profiles::validate_document(&unproven_writer).expect_err("unproven writer");
    assert!(
        error
            .to_string()
            .contains("selectable without qualification"),
        "{error}"
    );

    // Selectable before qualification needs cited observation evidence.
    let mut uncited = shipped_manifest();
    uncited["routes"][routing::REVIEW_DEEPSEEK_ROUTE_ID]
        .as_object_mut()
        .expect("route")
        .remove("observationEvidence");
    let error = profiles::validate_document(&uncited).expect_err("uncited");
    assert!(
        error
            .to_string()
            .contains("selectable without qualification"),
        "{error}"
    );

    // The selector names these routes, so the manifest must bind them exactly.
    let mut missing = shipped_manifest();
    missing["routes"]
        .as_object_mut()
        .expect("routes")
        .remove(routing::REVIEW_GLM_ROUTE_ID);
    let error = profiles::validate_document(&missing).expect_err("missing reviewer");
    assert!(error.to_string().contains("is missing"), "{error}");

    let mut drifted = shipped_manifest();
    drifted["modelTargets"]["opencode-go-deepseek-flash-max"]["reasoning"] = json!("high");
    let error = profiles::validate_document(&drifted).expect_err("drifted identity");
    assert!(error.to_string().contains("exact identity"), "{error}");

    // The allowance is only for the exact reviewer ids: any other unproven
    // route stays unselectable.
    let mut renamed = shipped_manifest();
    let route = renamed["routes"][luna].clone();
    renamed["routes"]["codex-luna-6-review-xhigh"] = route;
    let error = profiles::validate_document(&renamed).expect_err("renamed reviewer");
    assert!(
        error
            .to_string()
            .contains("selectable without qualification"),
        "{error}"
    );
}

// ---------------------------------------------------------------------------
// Write refusal before any model call
// ---------------------------------------------------------------------------

#[test]
fn a_write_packet_on_each_reviewer_route_is_refused_by_brief_compilation() {
    let temporary = temporary();
    let skills = staged_skills(temporary.path());
    let manifest = shipped_manifest();
    let writes = packet(Some(json!(["src/lib.rs"])));
    let malformed = packet(Some(json!("src")));
    for (route_id, _, _) in routing::REVIEWER_ROUTE_IDENTITIES {
        for candidate in [&writes, &malformed] {
            let error = compile(&manifest, route_id, candidate, &skills)
                .expect_err("reviewer write refused");
            assert_read_only_refusal(&error, route_id);
        }
        // Without a write grant the refusal is not a write refusal: the route
        // may be previewed, but is not yet preparable.
        for read_only in [packet(None), packet(Some(json!([])))] {
            let error = compile(&manifest, route_id, &read_only, &skills)
                .expect_err("unproven reviewer is not preparable");
            assert!(
                !matches!(error, BriefError::ReadOnlyRoute { .. }),
                "{route_id}: {error}"
            );
            assert!(error.to_string().contains("is not proven"), "{error}");
        }
    }

    // The rule follows the capability profile: the proven read-only Luna route
    // compiles a read-only packet and refuses the same packet with writes.
    compile(&manifest, routing::LUNA_ROUTE_ID, &packet(None), &skills)
        .expect("read-only packet on the proven Luna route");
    let error = compile(&manifest, routing::LUNA_ROUTE_ID, &writes, &skills)
        .expect_err("write on read-only Luna");
    assert_read_only_refusal(&error, routing::LUNA_ROUTE_ID);

    // A writer keeps its write grant.
    compile(&manifest, "claude-code-opus-high", &writes, &skills)
        .expect("the Opus writer still accepts writable paths");
}

#[test]
fn a_write_packet_on_each_reviewer_route_is_refused_by_learning_prepare() {
    let temporary = temporary();
    let skills = staged_skills(temporary.path());
    // No ledger exists: the refusal must not depend on lesson state.
    let cycle = LearningCycle::new(temporary.path().join("state"));
    let manifest = shipped_manifest();
    let writes = packet(Some(json!(["src/lib.rs"])));
    for (route_id, family, reasoning) in routing::REVIEWER_ROUTE_IDENTITIES {
        let model = latest(family);
        let request = json!({
            "schema_version": 1,
            "deployment_namespace": "fixture-deployment",
            "owner_namespace": "fixture-owner",
            "project_namespace": "project-a",
            "policy_namespace": "fixture-policy-v1",
            "task_family": "independent-review",
            "model": model,
            "reasoning": reasoning,
            "profile": "read-only-worker",
            "runtime_host_route_id": route_id,
        });
        let error = cycle
            .prepare(
                &writes,
                &request,
                &manifest,
                route_id,
                &["orch-worker".to_owned()],
                &json!({}),
                &skills,
                None,
                Some("2026-09-23T00:00:00Z"),
                &observed(&manifest, route_id),
            )
            .expect_err("reviewer write refused");
        match error {
            LearningError::Brief(error) => assert_read_only_refusal(&error, route_id),
            other => panic!("{route_id}: expected a typed brief refusal, got {other}"),
        }
    }
    assert!(!temporary.path().join("state").exists());
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn route_select(dir: &Path, name: &str, request: Value) -> std::process::Output {
    let path = dir.join(name);
    fs::write(&path, serde_json::to_vec(&request).expect("request JSON")).expect("write request");
    Command::new(SCALENS)
        .args(["route", "select", "--request"])
        .arg(&path)
        .output()
        .expect("run scalens")
}

fn selection_of(output: &std::process::Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("selection JSON");
    value["selection"].clone()
}

#[test]
fn the_cli_selects_independent_review_and_checks_the_reviewer_exactly() {
    let temporary = temporary();
    let dir = temporary.path();

    let default = selection_of(&route_select(
        dir,
        "default.json",
        json!({"work_class": "independent_review"}),
    ));
    assert_eq!(default["executor"], "luna");
    assert_eq!(default["route_id"], routing::REVIEW_LUNA_MAX_ROUTE_ID);
    assert_eq!(default["model"], latest(routing::REVIEW_LUNA_FAMILY));
    assert_eq!(default["reasoning"], "max");
    assert_eq!(default["reason"], "read_only_luna_is_the_default_reviewer");

    for (route_id, model) in flash_reviewers() {
        let chosen = selection_of(&route_select(
            dir,
            "flash.json",
            json!({
                "work_class": "independent_review",
                "reviewer": {"route_id": route_id, "model": model, "reasoning": "max"},
            }),
        ));
        assert_eq!(chosen["executor"], "opencode_flash");
        assert_eq!(chosen["route_id"], route_id);
        assert_eq!(chosen["model"], model);
        assert_eq!(chosen["reasoning"], "max");
        assert_eq!(chosen["rejected"], json!([]));
    }

    let wrong = selection_of(&route_select(
        dir,
        "wrong.json",
        json!({
            "work_class": "independent_review",
            "reviewer": {
                "route_id": routing::REVIEW_GLM_ROUTE_ID,
                "model": latest(routing::REVIEW_GLM_FAMILY),
                "reasoning": "xhigh",
            },
        }),
    ));
    assert_eq!(wrong["route_id"], routing::REVIEW_LUNA_MAX_ROUTE_ID);
    assert_eq!(
        wrong["rejected"][0]["reason"],
        "reviewer_identity_is_not_exact"
    );

    // One explicit cheap offer per request, and no free-form reviewer fields.
    let doubled = route_select(
        dir,
        "doubled.json",
        json!({
            "work_class": "independent_review",
            "pricing_assumption": "v4-parity",
            "reviewer": {
                "route_id": routing::REVIEW_GLM_ROUTE_ID,
                "model": latest(routing::REVIEW_GLM_FAMILY),
                "reasoning": "max",
            },
        }),
    );
    assert!(!doubled.status.success());
    assert!(String::from_utf8_lossy(&doubled.stderr).contains("one explicit cheap offer"));
    let widened = route_select(
        dir,
        "widened.json",
        json!({
            "work_class": "independent_review",
            "reviewer": {
                "route_id": routing::REVIEW_GLM_ROUTE_ID,
                "model": latest(routing::REVIEW_GLM_FAMILY),
                "reasoning": "max",
                "writable_paths": ["src"],
            },
        }),
    );
    assert!(!widened.status.success());
}

// ---------------------------------------------------------------------------
// History stays readable
// ---------------------------------------------------------------------------

#[test]
fn historical_luna_and_claude_code_records_stay_readable() {
    let manifest = shipped_manifest();

    // gpt-5.6-luna is not retired and stays readable; since the 2026-09-23 live
    // run the cheap route is qualified on gpt-6-luna, binds the Luna family
    // and prepares on its latest.
    assert!(routing::retired_model_identity("gpt-5.6-luna").is_none());
    assert!(routing::assert_dispatchable_model("gpt-5.6-luna").is_ok());
    assert_eq!(models::family_of("gpt-5.6-luna"), Some(models::LUNA));
    assert!(routing::CHEAP_ROUTE_IDENTITIES.contains(&(routing::LUNA_ROUTE_ID, models::LUNA)));
    let luna = brief::route_identity(
        &manifest,
        routing::LUNA_ROUTE_ID,
        &observed(&manifest, routing::LUNA_ROUTE_ID),
    )
    .expect("Luna route");
    assert_eq!(luna.model, latest(models::LUNA));
    assert_eq!(
        manifest["modelTargets"]["openai-luna-max"]["model"],
        "gpt-6-luna"
    );
    assert_eq!(
        manifest["modelTargets"]["openai-luna-max"]["family"],
        models::LUNA
    );

    // Claude Code 2.1.266 and 2.1.280 keep their entries as evidence for
    // historical packets.  Routes bind the family, and a new preparation
    // binds the release and digest observed when it is prepared; here that
    // observation is the recorded 2.1.280 binary.
    let old = &manifest["harnesses"]["claude-code-2.1.266"];
    assert_eq!(old["release"], "2.1.266");
    assert_eq!(
        old["commit"],
        "sha256:553d1b9e9e7068b275c0a783c7e139ff6503096f286e674c8c919379fb0eca62"
    );
    let current = &manifest["harnesses"]["claude-code-2.1.280"];
    assert_eq!(current["release"], "2.1.280");
    assert_eq!(
        current["commit"],
        "sha256:387a5c5dcdbb815085edf0baf79591f9d8894efe922bceaf3d75b1b08055229d"
    );
    assert_eq!(
        manifest["agentModes"]["claude-subscription-isolated"]["harnessFamily"],
        "claude-code"
    );
    let installed = Seal {
        family: "claude-code".to_owned(),
        release: current["release"].as_str().expect("release").to_owned(),
        sha256: current["commit"]
            .as_str()
            .and_then(|commit| commit.strip_prefix("sha256:"))
            .expect("commit")
            .to_owned(),
    };
    for route_id in ["claude-code-opus-high", "claude-code-opus-xhigh"] {
        let identity = brief::route_identity(&manifest, route_id, &installed).expect("Opus route");
        assert_eq!(identity.harness_release, installed.release);
        assert_eq!(identity.model, latest(routing::OPUS_FAMILY));
    }

    // The sealed pin (F3b) accepts both recorded commits; an absent release
    // file is no pin, never a substitute binary.
    let empty = temporary();
    for (release, harness) in [("2.1.266", old), ("2.1.280", current)] {
        let commit = harness["commit"].as_str().expect("commit");
        assert_eq!(
            pinned_claude_binary(empty.path(), release, commit),
            Ok(None),
            "{release}"
        );
    }

    // A compiled Opus Brief carries the observed release and commit the pin
    // looks up.
    let skills = staged_skills(empty.path());
    let compiled = compile_observed(
        &manifest,
        "claude-code-opus-xhigh",
        &packet(Some(json!(["src/lib.rs"]))),
        &skills,
        &installed,
    )
    .expect("Opus Brief");
    assert_eq!(
        compiled["invocation_plan"]["harness_release"],
        json!(installed.release)
    );
    assert_eq!(
        compiled["invocation_plan"]["harness_commit"],
        current["commit"]
    );
}

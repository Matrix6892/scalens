//! The exact beta Flash expired on 2026-09-10 and is retired.
//!
//! `simple_checked` defaults to qualified Luna, no DSH route is
//! selectable, `worker deepseek` has no default route and no `--code` mode,
//! and every historical record that names the beta or `dsh-pro-code` stays
//! readable.  Nothing here reaches a provider or starts a Worker.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::worker::deepseek::{
    AdmissionRequest, DIRECT_ENDPOINT, NoSelectableRoute, Route, SelectedCheapRoute,
    admit_exact_beta, cheap_route_offer, current_beta_harness, user_authorized_v4_parity,
};
use session_command_center_preview::{profiles, routing};
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
const RETIRED_REASON: &str = "exact_beta_flash_expired_2026_09_10";
const REJECTED_REASON: &str = "exact_beta_flash_is_retired";

fn shipped_manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/scalens/assets/capability-profiles.json")
}

fn shipped_manifest() -> Value {
    serde_json::from_slice(&fs::read(shipped_manifest_path()).expect("shipped manifest"))
        .expect("shipped manifest is JSON")
}

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("target fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn scalens(args: &[&str]) -> Output {
    Command::new(SCALENS).args(args).output().expect("scalens")
}

fn select(offer: Option<routing::CheapRouteOffer>) -> routing::Selection {
    routing::select(&routing::SelectionRequest {
        work_class: routing::WorkClass::SimpleChecked,
        cheap_route: offer,
        stated_untested_threat: false,
    })
}

/// The admission `route select --request` builds for `pricing_assumption:
/// "v4-parity"`, taken inside what used to be a confirmed cheap window.
fn parity_admission() -> AdmissionRequest {
    AdmissionRequest {
        requested_route_id: routing::EXACT_BETA_ROUTE_ID.to_owned(),
        requested_model: routing::EXACT_BETA_MODEL.to_owned(),
        requested_endpoint: DIRECT_ENDPOINT.to_owned(),
        requested_reasoning: routing::CHEAP_REASONING.to_owned(),
        now: "2026-09-09T14:00:00Z".parse().expect("instant"),
        endpoint_available: true,
        evidence: Some(user_authorized_v4_parity()),
        user_attestation: None,
    }
}

// ---------------------------------------------------------------------------
// The retired identity
// ---------------------------------------------------------------------------

#[test]
fn the_expired_exact_beta_is_refused_by_exact_match_only() {
    assert_eq!(
        routing::EXACT_BETA_MODEL,
        "deepseek-v4.1-flash-expires-on-0910"
    );
    assert_eq!(
        routing::retired_model_identity(routing::EXACT_BETA_MODEL),
        Some(RETIRED_REASON)
    );
    let error = routing::assert_dispatchable_model(routing::EXACT_BETA_MODEL)
        .expect_err("the expired beta is not dispatchable");
    assert!(error.to_string().contains(RETIRED_REASON), "{error}");

    // The read-only reviewer identity is a different, current model, and the
    // successor Opus stays dispatchable.
    for current in [
        latest(routing::REVIEW_DEEPSEEK_FAMILY),
        "deepseek-v4.1-flash",
        "claude-opus-5-5",
    ] {
        assert_eq!(routing::retired_model_identity(current), None, "{current}");
        routing::assert_dispatchable_model(current).expect(current);
    }
    // Only the exact string is caught.
    for near in [
        "deepseek-v4.1-flash-expires-on-0910-preview",
        "deepseek-v4.1-flash-expires",
        "DEEPSEEK-V4.1-FLASH-EXPIRES-ON-0910",
    ] {
        assert_eq!(routing::retired_model_identity(near), None, "{near}");
    }
}

// ---------------------------------------------------------------------------
// simple_checked defaults to qualified Luna; explicit candidates stay separate
// ---------------------------------------------------------------------------

#[test]
fn cheap_identities_are_exact_and_luna_remains_the_qualified_default() {
    assert_eq!(
        routing::CHEAP_ROUTE_IDENTITIES,
        [
            (routing::LUNA_ROUTE_ID, routing::LUNA_FAMILY),
            ("codex-sol-low", models::SOL)
        ]
    );
    assert_eq!(routing::LUNA_ROUTE_ID, "codex-luna-max");
    assert_eq!(routing::LUNA_FAMILY, models::LUNA);
    assert_eq!(routing::checked_effort(routing::LUNA_ROUTE_ID), Some("max"));
    assert_eq!(routing::checked_effort("codex-sol-low"), Some("low"));
    let manifest: Value = serde_json::from_str(models::SHIPPED_MANIFEST).unwrap();
    assert_eq!(
        manifest["workerRoutePolicy"]["cheapPrimaryRoute"],
        routing::LUNA_ROUTE_ID
    );
    assert_eq!(
        manifest["routes"]["codex-sol-low"]["selectionEnabled"],
        false
    );
}

#[test]
fn simple_checked_without_an_offer_selects_qualified_luna() {
    let selection = select(None);
    assert_eq!(selection.executor, routing::Executor::Luna);
    assert_eq!(selection.route_id.as_deref(), Some(routing::LUNA_ROUTE_ID));
    assert_eq!(
        selection.model.as_deref(),
        Some(latest(routing::LUNA_FAMILY))
    );
    assert_eq!(
        selection.reasoning.as_deref(),
        Some(routing::CHEAP_REASONING)
    );
    assert_eq!(selection.reason, "qualified_luna_is_the_cheap_default");
    assert!(selection.rejected.is_empty());
}

#[test]
fn simple_checked_records_a_dsh_offer_as_rejected_and_selects_luna() {
    // The pricing admission itself now selects Luna, naming the retirement.
    let decision = admit_exact_beta(&parity_admission());
    assert_eq!(decision.selected, SelectedCheapRoute::Luna);
    assert_eq!(decision.reason, REJECTED_REASON);

    let offer = cheap_route_offer(&decision, &current_beta_harness());
    let mut forged = offer.clone();
    forged.preferred = true;
    forged.reason = "exact_endpoint_and_model_evidence_in_a_confirmed_cheaper_window".to_owned();
    for offer in [offer, forged] {
        let selection = select(Some(offer));
        assert_eq!(selection.executor, routing::Executor::Luna);
        assert_eq!(selection.route_id.as_deref(), Some(routing::LUNA_ROUTE_ID));
        assert_eq!(
            selection.model.as_deref(),
            Some(latest(routing::LUNA_FAMILY))
        );
        assert_eq!(selection.reason, "qualified_luna_is_the_cheap_default");
        assert_eq!(selection.rejected.len(), 1);
        let rejected = &selection.rejected[0];
        assert_eq!(rejected.route_id, routing::EXACT_BETA_ROUTE_ID);
        assert_eq!(rejected.model, routing::EXACT_BETA_MODEL);
        assert_eq!(rejected.reason, REJECTED_REASON);
    }
}

#[test]
fn route_select_preserves_selection_fields_and_rejects_a_dsh_pricing_offer() {
    let host = temporary();
    let admission = serde_json::to_value(parity_admission()).expect("admission json");
    let requests = [
        ("none", json!({"work_class": "simple_checked"})),
        (
            "parity",
            json!({"work_class": "simple_checked", "pricing_assumption": "v4-parity"}),
        ),
        (
            "admission",
            json!({"work_class": "simple_checked", "admission": admission}),
        ),
    ];
    for (label, request) in requests {
        let path = host.path().join(format!("{label}.json"));
        fs::write(&path, serde_json::to_vec(&request).expect("request")).expect("request file");
        let output = scalens(&["route", "select", "--request", path.to_str().expect("path")]);
        assert!(
            output.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let value: Value = serde_json::from_slice(&output.stdout).expect("selection json");
        let keys = |value: &Value| {
            let mut keys = value
                .as_object()
                .expect("object")
                .keys()
                .cloned()
                .collect::<Vec<_>>();
            keys.sort();
            keys
        };
        assert_eq!(
            keys(&value),
            [
                "dispatch_authorized",
                "independence",
                "pricing_admission",
                "route_status",
                "selection"
            ],
            "{label}"
        );
        assert_eq!(value["dispatch_authorized"], false, "{label}");
        let selection = &value["selection"];
        assert_eq!(
            keys(selection),
            [
                "executor",
                "model",
                "peer_review_required",
                "quality_floor",
                "reason",
                "reasoning",
                "rejected",
                "route_id",
                "work_class",
            ],
            "{label}"
        );
        assert_eq!(selection["executor"], "luna", "{label}");
        assert_eq!(selection["route_id"], routing::LUNA_ROUTE_ID, "{label}");
        assert_eq!(selection["model"], latest(routing::LUNA_FAMILY), "{label}");
        assert_eq!(selection["reasoning"], routing::CHEAP_REASONING, "{label}");
        if label == "none" {
            assert_eq!(selection["rejected"], json!([]));
            assert_eq!(value["pricing_admission"], Value::Null);
            continue;
        }
        assert_eq!(
            selection["rejected"],
            json!([{
                "route_id": routing::EXACT_BETA_ROUTE_ID,
                "model": routing::EXACT_BETA_MODEL,
                "reason": REJECTED_REASON,
            }]),
            "{label}"
        );
        let pricing = &value["pricing_admission"];
        assert_eq!(pricing["selected_route_id"], routing::LUNA_ROUTE_ID);
        assert_eq!(pricing["selected_model"], latest(routing::LUNA_FAMILY));
        assert_eq!(pricing["reason"], REJECTED_REASON);
    }
}

// ---------------------------------------------------------------------------
// The manifest
// ---------------------------------------------------------------------------

#[test]
fn the_shipped_manifest_archives_the_beta_and_validates() {
    let manifest = shipped_manifest();
    profiles::validate_document(&manifest).expect("shipped manifest is valid");
    let output = scalens(&[
        "profiles",
        "validate",
        "--manifest",
        shipped_manifest_path().to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let record = &manifest["retiredRouteEvidence"][routing::EXACT_BETA_ROUTE_ID];
    assert_eq!(record["model"], routing::EXACT_BETA_MODEL);
    assert_eq!(record["retiredOn"], "2026-09-23");
    assert_eq!(record["retiredReason"], RETIRED_REASON);
    assert_eq!(
        record["qualificationEvidence"]["readOnlyObservation"],
        "exact beta at max returned research in a read-only nono cell on 2026-09-09"
    );
    assert!(
        manifest["routes"]
            .get(routing::EXACT_BETA_ROUTE_ID)
            .is_none()
    );
    assert!(
        manifest["workerRoutePolicy"]
            .get("cheapSecondaryRoute")
            .is_none()
    );

    // No active target, mode or Harness is left behind for the beta alone,
    // while the current reviewer Flash identity stays bound.
    let targets = manifest["modelTargets"].as_object().expect("targets");
    assert!(
        targets
            .values()
            .all(|target| target["model"] != routing::EXACT_BETA_MODEL)
    );
    assert!(
        manifest["agentModes"]
            .get("dsh-beta-headless-native")
            .is_none()
    );
    assert!(manifest["harnesses"].get("dsh-beta-working-tree").is_none());
    assert_eq!(
        routing::reviewer_identity(routing::REVIEW_DEEPSEEK_ROUTE_ID),
        Some((
            routing::REVIEW_DEEPSEEK_FAMILY,
            routing::REVIEW_FLASH_REASONING
        ))
    );
    let reviewer = &manifest["routes"][routing::REVIEW_DEEPSEEK_ROUTE_ID];
    assert_eq!(
        targets[reviewer["modelTargetId"].as_str().expect("target id")]["model"],
        "deepseek-v4.1-flash"
    );
}

#[test]
fn the_validator_refuses_an_active_route_on_the_expired_identity() {
    // An active route retargeted at the expired identity.
    let mut retargeted = shipped_manifest();
    retargeted["modelTargets"]["openai-luna-max"]["model"] = json!(routing::EXACT_BETA_MODEL);
    let error = profiles::validate_document(&retargeted).expect_err("retargeted route");
    assert!(error.to_string().contains(RETIRED_REASON), "{error}");

    // The retired route restored as an unselectable active route, with a
    // resolvable harness family, mode and profile.
    let mut restored = shipped_manifest();
    restored["modelTargets"]["deepseek-beta-flash-max"] = json!({
        "provider": "deepseek-official",
        "model": routing::EXACT_BETA_MODEL,
        "reasoning": "max",
    });
    restored["routes"][routing::EXACT_BETA_ROUTE_ID] = json!({
        "harnessFamily": "codex-cli",
        "agentModeId": "codex-cli-readonly",
        "modelTargetId": "deepseek-beta-flash-max",
        "capabilityProfileId": "read-only-worker",
        "status": "declared_unproven",
        "selectionEnabled": false,
    });
    let error = profiles::validate_document(&restored).expect_err("restored route");
    assert!(
        error.to_string().contains(&format!(
            "route {} targets a retired model identity: {RETIRED_REASON}",
            routing::EXACT_BETA_ROUTE_ID
        )),
        "{error}"
    );

    // A cheap branch may not name a route the live catalog no longer holds.
    let mut cheap_slot = restored.clone();
    cheap_slot["routes"]
        .as_object_mut()
        .expect("routes")
        .remove(routing::EXACT_BETA_ROUTE_ID);
    cheap_slot["workerRoutePolicy"]["cheapPrimaryRoute"] = json!(routing::EXACT_BETA_ROUTE_ID);
    let error = profiles::validate_document(&cheap_slot).expect_err("unresolved cheap branch");
    assert!(
        error.to_string().contains(routing::EXACT_BETA_ROUTE_ID),
        "{error}"
    );
}

// ---------------------------------------------------------------------------
// worker deepseek
// ---------------------------------------------------------------------------

#[test]
fn no_dsh_route_is_selectable_by_default() {
    assert_eq!(Route::default_for_dispatch(), Err(NoSelectableRoute));
    assert!(
        Route::ALL
            .iter()
            .all(|route| route.is_retired_for_dispatch())
    );
    assert_eq!(NoSelectableRoute.exit_code(), 2);
    assert!(
        NoSelectableRoute
            .to_string()
            .starts_with("no DSH route is selectable")
    );
}

#[test]
fn worker_deepseek_without_a_route_fails_closed_before_any_spawn() {
    let host = temporary();
    let workspace = host.path().join("workspace");
    let control = host.path().join("control");
    fs::create_dir_all(&workspace).expect("workspace");
    fs::create_dir_all(&control).expect("control");
    for check in [false, true] {
        let mut args = vec![
            "worker",
            "deepseek",
            "--workspace",
            workspace.to_str().expect("workspace"),
            "--control-dir",
            control.to_str().expect("control"),
            "--project-root",
            workspace.to_str().expect("workspace"),
        ];
        if check {
            args.push("--check");
        }
        args.extend(["--", "inspect the bounded packet"]);
        let output = scalens(&args);
        assert_eq!(output.status.code(), Some(2), "check={check}");
        assert!(output.stdout.is_empty(), "check={check}");
        let stderr = String::from_utf8(output.stderr).expect("stderr");
        assert_eq!(
            stderr,
            format!("deepseek-worker: {NoSelectableRoute}\n"),
            "check={check}"
        );
        // Nothing was prepared: no control directories, capsule or project
        // attribution exist, so no preflight and no process ever ran.
        for dir in [&workspace, &control] {
            assert_eq!(
                fs::read_dir(dir).expect("dir").count(),
                0,
                "check={check}: {}",
                dir.display()
            );
        }
    }
}

#[test]
fn worker_deepseek_refuses_the_retired_beta_route_by_name() {
    let host = temporary();
    let output = scalens(&[
        "worker",
        "deepseek",
        "--workspace",
        host.path().to_str().expect("workspace"),
        "--route",
        routing::EXACT_BETA_ROUTE_ID,
        "--",
        "inspect the bounded packet",
    ]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("stderr");
    assert!(
        stderr.contains(&format!(
            "route {} is retired for new dispatch: {RETIRED_REASON}",
            routing::EXACT_BETA_ROUTE_ID
        )),
        "{stderr}"
    );
    assert_eq!(fs::read_dir(host.path()).expect("dir").count(), 0);
}

#[test]
fn the_code_flag_is_rejected_as_an_unknown_option() {
    let host = temporary();
    let workspace = host.path().to_str().expect("workspace");
    for args in [
        vec!["worker", "deepseek", "--workspace", workspace, "--code"],
        vec![
            "worker",
            "deepseek",
            "--workspace",
            workspace,
            "--route",
            "dsh-pro-code",
            "--code",
            "--",
            "task",
        ],
    ] {
        let output = scalens(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8(output.stderr).expect("stderr");
        assert!(stderr.contains("unknown option: --code"), "{stderr}");
    }
    assert_eq!(fs::read_dir(host.path()).expect("dir").count(), 0);
}

#[test]
fn the_beta_config_flag_is_rejected_as_an_unknown_option() {
    let host = temporary();
    let workspace = host.path().join("workspace");
    fs::create_dir_all(&workspace).expect("workspace");
    let output = scalens(&[
        "worker",
        "deepseek",
        "--workspace",
        workspace.to_str().expect("workspace"),
        "--beta-config",
        "x.json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("stderr");
    assert!(stderr.contains("unknown option: --beta-config"), "{stderr}");
    assert_eq!(fs::read_dir(&workspace).expect("dir").count(), 0);
}

// ---------------------------------------------------------------------------
// History stays readable
// ---------------------------------------------------------------------------

#[test]
fn historical_beta_and_pro_code_ids_still_parse() {
    for (id, route, model) in [
        (
            routing::EXACT_BETA_ROUTE_ID,
            Route::FlashBeta,
            routing::EXACT_BETA_MODEL,
        ),
        ("dsh-pro-code", Route::ProCode, "deepseek-v4-pro"),
    ] {
        assert_eq!(Route::parse_historical(id).expect(id), route);
        assert_eq!(route.id(), id);
        assert_eq!(route.model(), model);
        // Stored receipts deserialize the same identifier.
        let stored: Route = serde_json::from_value(json!(id)).expect(id);
        assert_eq!(stored, route);
        assert_eq!(serde_json::to_value(route).expect(id), json!(id));
        // A new dispatch naming it is refused.
        let error = Route::parse(id).expect_err(id);
        assert!(
            error.message().contains("retired for new dispatch"),
            "{error}"
        );
    }
    assert_eq!(Route::ProCode.tools_mode(), "code");
    for route in Route::ALL {
        assert_eq!(Route::parse_historical(route.id()).expect("route"), route);
    }
}

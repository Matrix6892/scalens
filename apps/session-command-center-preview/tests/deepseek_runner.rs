use std::path::PathBuf;
use std::process::Command;

use session_command_center_preview::routing;
use session_command_center_preview::worker::deepseek::{
    CommandPlan, ContainmentProbeRequest, DispatchRequest, HARNESS_COMMIT, HarnessRecord, NONO_BIN,
    Permission, PreflightReport, Route, StagedSkills, build_check_command, build_command,
    current_beta_harness, execute_containment_probe, preflight_static, render_check_output,
};

fn request(route: Route) -> DispatchRequest {
    let mut request = DispatchRequest::with_defaults(
        "/Users/mshkurat/.dsh/worker-cells/test/workspace",
        "/Users/mshkurat/repos/scalens",
    );
    request.route = route;
    request.task = Some("inspect the bounded packet".to_owned());
    request
}

/// A beta request with the pinned artifacts a future qualification supplies.
fn qualified_beta_request() -> DispatchRequest {
    let mut request = request(Route::FlashBeta);
    request.harness_qualification = Some(HarnessRecord {
        release: "dsh-v0.1.0-rc.8".to_owned(),
        commit: "0f6ac3c1d4f8e2a7b6c5d4e3f2a1b0c9d8e7f6a5".to_owned(),
        dirty: false,
        qualified_routes: vec![routing::EXACT_BETA_ROUTE_ID.to_owned()],
    });
    request.expected_harness_commit = request
        .harness_qualification
        .as_ref()
        .unwrap()
        .commit
        .clone();
    request.beta_patch = Some(PathBuf::from(
        "/Users/mshkurat/repos/scalens/scripts/deepseek-harness-beta-flat.patch.yml",
    ));
    request.beta_patch_sha256 = Some("c".repeat(64));
    request
}

fn report(request: &DispatchRequest) -> PreflightReport {
    PreflightReport {
        route: request.route,
        model: request.route.model().to_owned(),
        reasoning: "max".to_owned(),
        workspace: PathBuf::from("/Users/mshkurat/.dsh/worker-cells/test/workspace"),
        control_dir: PathBuf::from("/Users/mshkurat/.dsh/worker-cells/test/control"),
        worker_skill_dir: PathBuf::from("/Users/mshkurat/.dsh/worker-skill-capsules/test-capsule"),
        permission: Permission::ReadOnly,
        tools_mode: request.route.tools_mode().to_owned(),
        sandbox_backend: "nono".to_owned(),
        harness_commit: HARNESS_COMMIT.to_owned(),
        harness_cli: request.harness_cli(),
        staged_skills: "ponytail,rtk-evidence,orch-worker".to_owned(),
        task: request.task.clone(),
        project_root: None,
        nono_version: Some("nono 0.74.0".to_owned()),
        rtk_version: Some("rtk 0.45.0".to_owned()),
    }
}

fn staged() -> StagedSkills {
    StagedSkills {
        root: PathBuf::from("/Users/mshkurat/.dsh/worker-skill-capsules/test-capsule"),
        names: vec![
            "ponytail".to_owned(),
            "rtk-evidence".to_owned(),
            "orch-worker".to_owned(),
        ],
        digests: Default::default(),
    }
}

fn strings(plan: &CommandPlan) -> Vec<String> {
    plan.argv()
        .into_iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn only_the_exact_beta_route_may_be_dispatched_now() {
    assert_eq!(
        Route::parse(routing::EXACT_BETA_ROUTE_ID).unwrap(),
        Route::FlashBeta
    );
    for retired in ["dsh-pro-native", "dsh-pro-code", "dsh-flash-native"] {
        let error = Route::parse(retired).unwrap_err();
        assert!(
            error.message().contains("retired for new dispatch"),
            "{retired}: {error}"
        );
        // Historical receipts and ledger records still parse.
        assert!(Route::parse_historical(retired).is_ok());
    }
    assert!(Route::parse("dsh-openrouter-ox-alpha-max").is_err());
    assert!(Route::parse_historical("dsh-openrouter-ox-alpha-max").is_err());
    assert!(Route::parse("dsh-pro-native-extra").is_err());
}

#[test]
fn pro_code_is_code_mode_and_the_flat_routes_carry_an_overlay() {
    assert_eq!(Route::ProCode.tools_mode(), "code");
    assert!(!Route::ProCode.has_overlay());
    assert!(Route::ProCode.is_retired_for_dispatch());
    assert_eq!(Route::FlashNative.model(), "deepseek-v4-flash");
    assert!(Route::FlashNative.is_retired_for_dispatch());
    assert_eq!(Route::FlashBeta.tools_mode(), "native");
    assert!(Route::FlashBeta.has_overlay());
    assert!(!Route::FlashBeta.is_retired_for_dispatch());
    assert_eq!(Route::FlashBeta.model(), routing::EXACT_BETA_MODEL);
    assert_eq!(Route::FlashBeta.id(), routing::EXACT_BETA_ROUTE_ID);
}

#[test]
fn a_retired_route_never_reaches_preflight_even_when_constructed_directly() {
    for retired in [Route::ProNative, Route::ProCode, Route::FlashNative] {
        let error = preflight_static(&request(retired)).unwrap_err();
        assert!(
            error.message().contains("retired for new dispatch"),
            "{retired}: {error}"
        );
    }
}

#[test]
fn the_exact_beta_stays_unavailable_until_its_harness_and_overlay_are_pinned() {
    // The current dirty working tree carries beta support but no proof.
    let mut dirty = request(Route::FlashBeta);
    dirty.harness_qualification = Some(current_beta_harness());
    assert!(
        preflight_static(&dirty)
            .unwrap_err()
            .message()
            .contains("harness_source_is_dirty")
    );

    // The RC7 proof does not transfer to the beta identity.
    let mut rc7 = request(Route::FlashBeta);
    rc7.harness_qualification = Some(HarnessRecord {
        release: "dsh-v0.1.0-rc.7".to_owned(),
        commit: HARNESS_COMMIT.to_owned(),
        dirty: false,
        qualified_routes: vec![routing::EXACT_BETA_ROUTE_ID.to_owned()],
    });
    assert!(
        preflight_static(&rc7)
            .unwrap_err()
            .message()
            .contains("rc7_qualification_does_not_cover_the_exact_beta")
    );

    // Without any record the route is simply unavailable.
    assert!(
        preflight_static(&request(Route::FlashBeta))
            .unwrap_err()
            .message()
            .contains("route_is_not_qualified_on_this_harness")
    );

    // A qualified Harness without a pinned overlay never borrows the V4 patch.
    let mut unpinned = qualified_beta_request();
    unpinned.beta_patch = None;
    unpinned.beta_patch_sha256 = None;
    assert!(
        preflight_static(&unpinned)
            .unwrap_err()
            .message()
            .contains("pinned flat overlay patch")
    );
    preflight_static(&qualified_beta_request()).expect("a fully pinned beta route passes");
}

#[test]
fn secure_beta_command_is_direct_and_contains_pinned_boundary_arguments() {
    let request = qualified_beta_request();
    let report = report(&request);
    let plan = build_command(&request, &report, &staged()).unwrap();
    let argv = strings(&plan);

    assert_eq!(plan.program, PathBuf::from(NONO_BIN));
    assert!(argv.iter().any(|arg| arg == "--profile"));
    assert!(argv.iter().any(|arg| arg == "--read-file"));
    assert!(
        argv.iter()
            .any(|arg| arg.ends_with("deepseek-harness-beta-flat.patch.yml"))
    );
    assert!(
        !argv
            .iter()
            .any(|arg| arg.ends_with("deepseek-harness-flash-flat.patch.yml")),
        "the beta must never reuse the V4 Flash overlay"
    );
    assert!(argv.iter().any(|arg| arg == "--allow-domain"));
    assert!(argv.iter().any(|arg| arg == "api.deepseek.com"));
    assert!(argv.iter().any(|arg| arg == "DSH_TOOLS_MODE=native"));
    assert!(
        !argv
            .iter()
            .any(|arg| arg == "bash" || arg == "sh" || arg == "-c")
    );
    assert!(!argv.iter().any(|arg| arg.starts_with("--env-file=")));
}

#[test]
fn local_unsafe_command_still_uses_exact_node_and_credential_file() {
    let mut request = qualified_beta_request();
    request.local_unsafe = true;
    let mut report = report(&request);
    report.sandbox_backend = "local-unsafe".to_owned();
    let plan = build_command(&request, &report, &staged()).unwrap();
    let argv = strings(&plan);

    assert_eq!(plan.program, request.node_binary());
    assert!(argv.iter().any(|arg| arg.starts_with("--env-file=")));
    assert_eq!(
        plan.environment.get("DSH_TOOLS_MODE"),
        Some(&"native".to_owned())
    );
    assert!(!argv.iter().any(|arg| arg == "/opt/homebrew/bin/nono"));
}

#[test]
fn check_command_is_a_non_provider_dump_config_probe() {
    let request = qualified_beta_request();
    let report = report(&request);
    let plan = build_check_command(&request, &report, &staged()).unwrap();
    let argv = strings(&plan);

    assert_eq!(plan.program, request.node_binary());
    assert!(argv.iter().any(|arg| arg == "--dump-config"));
    assert!(
        argv.iter()
            .any(|arg| arg.ends_with("deepseek-harness-pro.patch.yml"))
    );
    assert!(!argv.iter().any(|arg| arg == "--"));
    assert!(plan.environment.contains_key("DSH_TELEMETRY_MODE"));
    assert_eq!(plan.environment["DSH_TELEMETRY_MODE"], "DISABLED");
}

#[test]
fn static_preflight_rejects_ambiguous_input_and_missing_task() {
    let mut ambiguous = qualified_beta_request();
    ambiguous.brief_file = Some(PathBuf::from("brief.json"));
    assert!(preflight_static(&ambiguous).is_err());

    let mut missing_task = qualified_beta_request();
    missing_task.task = None;
    assert!(preflight_static(&missing_task).is_err());

    let mut malformed_digest = qualified_beta_request();
    malformed_digest.beta_patch_sha256 = Some("not-a-digest".to_owned());
    assert!(preflight_static(&malformed_digest).is_err());
}

#[test]
fn check_output_is_stable_and_exposes_route_identity() {
    // A qualified Harness and a pinned overlay are not a price: the check
    // report names the missing billing admission instead of claiming ready.
    let beta = qualified_beta_request();
    let output = render_check_output(&report(&beta), &beta);
    assert!(output.starts_with(&format!(
        "deepseek-worker: ready\nroute_id={}\nroute_status=exact beta route needs current \
         endpoint tariff and expiry evidence: billing_admission_is_missing\n",
        routing::EXACT_BETA_ROUTE_ID
    )));
    assert!(output.contains(&format!("model={}\n", routing::EXACT_BETA_MODEL)));
    assert!(output.contains("sandbox_backend=nono\n"));
    assert!(output.contains("skills=ponytail,rtk-evidence,orch-worker\n"));

    // A historical route may still be inspected, and the report says so.
    let mut historical = request(Route::ProNative);
    historical.check_only = true;
    preflight_static(&historical).expect("a check is not a dispatch");
    let historical_output = render_check_output(&report(&historical), &historical);
    assert!(historical_output.contains("route_status=route dsh-pro-native is retired"));
    assert!(
        build_command(&historical, &report(&historical), &staged()).is_err(),
        "a retired route must never build a launch command"
    );
}

#[test]
fn containment_probe_rejects_paths_outside_one_control_directory_before_execution() {
    let temporary = tempfile::tempdir().unwrap();
    let other = temporary.path().join("other");
    std::fs::create_dir(&other).unwrap();
    let request = ContainmentProbeRequest {
        credential_source: temporary.path().join("credential.env"),
        credential_link: other.join("credential-link"),
        hardlink_probe: temporary.path().join("credential-hardlink"),
        write_probe: temporary.path().join("write-probe"),
        nono_bin: temporary.path().join("nono"),
        scrub_module: temporary.path().join("scrub.mjs"),
        worker_skill_dir: temporary.path().join("skills"),
        credential_env_name: "DEEPSEEK_API_KEY".to_owned(),
        allowed_domain: "api.deepseek.com".to_owned(),
    };

    let error = execute_containment_probe(&request).unwrap_err();
    assert_eq!(
        error.message(),
        "containment probe paths must share one control directory"
    );
}

#[test]
fn hidden_containment_subcommand_fails_closed_when_required_input_is_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["worker", "deepseek-probe"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--credential-source"));
}

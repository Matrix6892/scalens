use std::path::PathBuf;
use std::process::Command;

use session_command_center_preview::routing;
use session_command_center_preview::worker::deepseek::{
    CommandPlan, ContainmentProbeRequest, DispatchRequest, HARNESS_COMMIT, HarnessRecord,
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

/// A beta request with every pinned artifact a qualification would have
/// supplied.  The beta expired unqualified, so even this request is refused.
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
fn no_dsh_route_may_be_dispatched_now() {
    for retired in [
        "dsh-pro-native",
        "dsh-pro-code",
        "dsh-flash-native",
        routing::EXACT_BETA_ROUTE_ID,
    ] {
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
    assert!(Route::FlashBeta.is_retired_for_dispatch());
    assert_eq!(Route::FlashBeta.model(), routing::EXACT_BETA_MODEL);
    assert_eq!(Route::FlashBeta.id(), routing::EXACT_BETA_ROUTE_ID);
}

#[test]
fn a_retired_route_never_reaches_preflight_even_when_constructed_directly() {
    for retired in Route::ALL {
        let error = preflight_static(&request(retired)).unwrap_err();
        assert!(
            error.message().contains("retired for new dispatch"),
            "{retired}: {error}"
        );
    }
}

#[test]
fn the_exact_beta_is_retired_whatever_harness_and_overlay_are_pinned() {
    // The dirty working tree, the RC7 proof, no record at all, a qualified
    // Harness without its overlay and a fully pinned request are all refused
    // for the same reason: the identity expired unqualified.
    let mut dirty = request(Route::FlashBeta);
    dirty.harness_qualification = Some(current_beta_harness());

    let mut rc7 = request(Route::FlashBeta);
    rc7.harness_qualification = Some(HarnessRecord {
        release: "dsh-v0.1.0-rc.7".to_owned(),
        commit: HARNESS_COMMIT.to_owned(),
        dirty: false,
        qualified_routes: vec![routing::EXACT_BETA_ROUTE_ID.to_owned()],
    });

    let mut unpinned = qualified_beta_request();
    unpinned.beta_patch = None;
    unpinned.beta_patch_sha256 = None;

    for refused in [
        dirty,
        rc7,
        request(Route::FlashBeta),
        unpinned,
        qualified_beta_request(),
    ] {
        let error = preflight_static(&refused).unwrap_err();
        assert!(
            error.message().contains(
                "route dsh-flash-beta-native is retired for new dispatch: \
                 exact_beta_flash_expired_2026_09_10"
            ),
            "{error}"
        );
    }
}

#[test]
fn no_launch_command_is_built_for_a_retired_route_even_fully_pinned() {
    // Neither the nono launch nor the local unsafe launch bypasses retirement.
    for local_unsafe in [false, true] {
        let mut request = qualified_beta_request();
        request.local_unsafe = local_unsafe;
        let error = build_command(&request, &report(&request), &staged()).unwrap_err();
        assert!(
            error.message().contains("retired for new dispatch"),
            "local_unsafe={local_unsafe}: {error}"
        );
    }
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
    // Inspecting the historical beta still names its own overlay and never
    // the V4 Flash one.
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
    assert!(!argv.iter().any(|arg| arg == "--"));
    assert!(plan.environment.contains_key("DSH_TELEMETRY_MODE"));
    assert_eq!(plan.environment["DSH_TELEMETRY_MODE"], "DISABLED");
}

#[test]
fn static_preflight_rejects_ambiguous_input_and_missing_task() {
    // A check skips the route admission, so ambiguous input and a malformed
    // pin reach their own input checks.  A dispatch without a task is refused
    // as well, and the retirement is reported first.
    let mut ambiguous = qualified_beta_request();
    ambiguous.check_only = true;
    ambiguous.brief_file = Some(PathBuf::from("brief.json"));
    assert!(
        preflight_static(&ambiguous)
            .unwrap_err()
            .message()
            .contains("either --brief or TASK")
    );

    let mut missing_task = qualified_beta_request();
    missing_task.task = None;
    assert!(preflight_static(&missing_task).is_err());

    let mut malformed_digest = qualified_beta_request();
    malformed_digest.check_only = true;
    malformed_digest.beta_patch_sha256 = Some("not-a-digest".to_owned());
    assert!(
        preflight_static(&malformed_digest)
            .unwrap_err()
            .message()
            .contains("SHA-256")
    );
}

#[test]
fn check_output_is_stable_and_exposes_route_identity() {
    // A qualified Harness and a pinned overlay revive nothing: the check
    // report names the retirement instead of claiming the route is usable.
    let beta = qualified_beta_request();
    let output = render_check_output(&report(&beta), &beta);
    assert!(output.starts_with(&format!(
        "deepseek-worker: ready\nroute_id={}\nroute_status=route {} is retired for new \
         dispatch: exact_beta_flash_expired_2026_09_10\n",
        routing::EXACT_BETA_ROUTE_ID,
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

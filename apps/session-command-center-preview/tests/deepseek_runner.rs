use std::path::PathBuf;
use std::process::Command;

use session_command_center_preview::worker::deepseek::{
    CommandPlan, ContainmentProbeRequest, DispatchRequest, HARNESS_COMMIT, Permission,
    PreflightReport, Route, StagedSkills, build_check_command, build_command,
    execute_containment_probe, preflight_static, render_check_output,
};

fn request(route: Route) -> DispatchRequest {
    let mut request = DispatchRequest::with_defaults(
        "/Users/mshkurat/.dsh/worker-cells/test/workspace",
        "/Users/mshkurat/repos/delegate-to-opus",
    );
    request.route = route;
    request.task = Some("inspect the bounded packet".to_owned());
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
fn exact_routes_have_no_ox_or_provider_alias() {
    assert_eq!(Route::parse("dsh-pro-native").unwrap(), Route::ProNative);
    assert_eq!(Route::parse("dsh-pro-code").unwrap(), Route::ProCode);
    assert_eq!(
        Route::parse("dsh-flash-native").unwrap(),
        Route::FlashNative
    );
    assert!(Route::parse("dsh-openrouter-ox-alpha-max").is_err());
    assert!(Route::parse("dsh-opencode-go-ox-alpha-free-max").is_err());
    assert!(Route::parse("dsh-pro-native-extra").is_err());
}

#[test]
fn pro_code_is_code_mode_and_flash_is_the_only_overlay_route() {
    assert_eq!(Route::ProCode.tools_mode(), "code");
    assert!(!Route::ProCode.has_overlay());
    assert_eq!(Route::FlashNative.tools_mode(), "native");
    assert!(Route::FlashNative.has_overlay());
    assert_eq!(Route::FlashNative.model(), "deepseek-v4-flash");
}

#[test]
fn secure_flash_command_is_direct_and_contains_pinned_boundary_arguments() {
    let request = request(Route::FlashNative);
    let report = report(&request);
    let plan = build_command(&request, &report, &staged()).unwrap();
    let argv = strings(&plan);

    assert_eq!(plan.program, PathBuf::from("/opt/homebrew/bin/nono"));
    assert!(argv.iter().any(|arg| arg == "--profile"));
    assert!(argv.iter().any(|arg| arg == "--read-file"));
    assert!(
        argv.iter()
            .any(|arg| arg.ends_with("deepseek-harness-flash-flat.patch.yml"))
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
    let mut request = request(Route::ProCode);
    request.local_unsafe = true;
    let mut report = report(&request);
    report.sandbox_backend = "local-unsafe".to_owned();
    let plan = build_command(&request, &report, &staged()).unwrap();
    let argv = strings(&plan);

    assert_eq!(plan.program, request.node_binary());
    assert!(argv.iter().any(|arg| arg.starts_with("--env-file=")));
    assert_eq!(
        plan.environment.get("DSH_TOOLS_MODE"),
        Some(&"code".to_owned())
    );
    assert!(!argv.iter().any(|arg| arg == "/opt/homebrew/bin/nono"));
}

#[test]
fn check_command_is_a_non_provider_dump_config_probe() {
    let request = request(Route::ProNative);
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
    let mut ambiguous = request(Route::ProNative);
    ambiguous.brief_file = Some(PathBuf::from("brief.json"));
    assert!(preflight_static(&ambiguous).is_err());

    let mut missing_task = request(Route::ProNative);
    missing_task.task = None;
    assert!(preflight_static(&missing_task).is_err());
}

#[test]
fn check_output_is_stable_and_exposes_route_identity() {
    let request = request(Route::FlashNative);
    let report = report(&request);
    let output = render_check_output(&report, &request);
    assert!(output.starts_with("deepseek-worker: ready\nroute_id=dsh-flash-native\n"));
    assert!(output.contains("model=deepseek-v4-flash\n"));
    assert!(output.contains("sandbox_backend=nono\n"));
    assert!(output.contains("skills=ponytail,rtk-evidence,orch-worker\n"));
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
    let output = Command::new(env!("CARGO_BIN_EXE_orch"))
        .args(["worker", "deepseek-probe"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--credential-source"));
}

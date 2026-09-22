use serde_json::Value;
use std::process::Command;

#[test]
fn doctor_reports_all_missing_repository_dependencies_without_changing_files() {
    let root = tempfile::tempdir().unwrap();
    let before = std::fs::read_dir(root.path()).unwrap().count();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["doctor", "--json", "--repository-root"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("typed diagnostic report");
    assert_eq!(report["ready"], false);
    let failures = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["ok"] == false)
        .collect::<Vec<_>>();
    for name in [
        "base_patch",
        "flash_patch",
        "sandbox_profile",
        "orch_worker_skill",
    ] {
        assert!(
            failures.iter().any(|check| check["name"] == name),
            "missing {name}"
        );
    }
    assert!(
        failures
            .iter()
            .all(|check| !check["repair"].as_str().unwrap().is_empty())
    );
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), before);
}

#[test]
fn doctor_never_executes_a_tool_with_unqualified_bytes() {
    use session_command_center_preview::worker::deepseek::{
        DispatchRequest, inspect_host_dependencies,
    };
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("executed");
    let fake = root.path().join("nono");
    std::fs::write(&fake, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut request = DispatchRequest::with_defaults(root.path(), root.path());
    request.harness_root = root.path().to_path_buf();
    request.canonical_harness_root = root.path().to_path_buf();
    request.nono_bin = fake.clone();
    request.rtk_bin = fake;
    let checks = inspect_host_dependencies(&request);
    assert!(
        checks
            .iter()
            .any(|check| check.name == "nono" && !check.ok && check.detail.contains("checksum"))
    );
    assert!(checks.iter().any(|check| check.name == "rtk" && !check.ok));
    assert!(!marker.exists());
}

#[cfg(target_os = "macos")]
#[test]
fn doctor_validates_credential_metadata_without_reading_contents() {
    use session_command_center_preview::worker::deepseek::{
        DispatchRequest, inspect_host_dependencies,
    };
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let credential = root.path().join("credential");
    std::fs::write(&credential, b"content must not be inspected").unwrap();
    std::fs::set_permissions(&credential, std::fs::Permissions::from_mode(0o600)).unwrap();
    // APFS can deny data reads while retaining mode 600 and readable metadata.
    // This distinguishes a metadata check from opening/copying the secret.
    let status = Command::new("/bin/chmod")
        .args(["+a", "everyone deny read"])
        .arg(&credential)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(std::fs::read(&credential).is_err());
    let mut request = DispatchRequest::with_defaults(root.path(), root.path());
    request.harness_root = root.path().to_path_buf();
    request.canonical_harness_root = root.path().to_path_buf();
    request.nono_bin = root.path().join("missing-nono");
    request.rtk_bin = root.path().join("missing-rtk");
    request.node_runtime_root = root.path().join("missing-node");
    request.credential_source = credential;
    let checks = inspect_host_dependencies(&request);
    let metadata = checks
        .iter()
        .find(|check| check.name == "credential_file_metadata")
        .unwrap();
    assert!(metadata.ok, "{}", metadata.detail);
}

#[test]
fn doctor_requires_installed_cli_dependencies_even_when_build_outputs_exist() {
    use session_command_center_preview::worker::deepseek::{
        DispatchRequest, inspect_host_dependencies,
    };
    let root = tempfile::tempdir().unwrap();
    let mut request = DispatchRequest::with_defaults(root.path(), root.path());
    request.harness_root = root.path().to_path_buf();
    request.canonical_harness_root = root.path().to_path_buf();
    request.nono_bin = root.path().join("missing-nono");
    request.rtk_bin = root.path().join("missing-rtk");
    request.node_runtime_root = root.path().join("missing-node");
    request.credential_source = root.path().join("missing-credential");
    for path in [request.harness_cli(), request.scrub_module()] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            "// generated output can survive removal of node_modules\n",
        )
        .unwrap();
    }
    let dependencies = [
        ("pnpm_install_metadata", "node_modules/.modules.yaml"),
        (
            "harness_cli_commander_dependency",
            "apps/cli/node_modules/commander/package.json",
        ),
        (
            "harness_cli_boot_dependency",
            "apps/cli/node_modules/@deepseek-ai/dsh-app-boot/package.json",
        ),
    ];
    let checks = inspect_host_dependencies(&request);
    for name in ["harness_cli", "harness_scrub_module"] {
        assert!(checks.iter().any(|check| check.name == name && check.ok));
    }
    for (name, _) in dependencies {
        assert!(
            checks.iter().any(|check| check.name == name && !check.ok),
            "missing diagnostic for {name}"
        );
    }
    for (_, relative) in dependencies {
        let path = root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "{}").unwrap();
    }
    let checks = inspect_host_dependencies(&request);
    for (name, _) in dependencies {
        assert!(
            checks.iter().any(|check| check.name == name && check.ok),
            "presence check failed for {name}"
        );
    }
}

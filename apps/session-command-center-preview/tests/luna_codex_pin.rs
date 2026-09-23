//! The Luna runner pins the native Codex executable and takes its identity
//! from the selected route.
//!
//! Every test builds a fake npm install: a launcher script at the real
//! `bin/codex.js` position and a fake native vendor executable whose bytes
//! decide the digest.  No test reaches a provider or a real Codex CLI.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::profiles;
use session_command_center_preview::worker::luna::{
    self, CODEX_VERSION, DispatchRequest, IsolatedWriteRequest, LunaError, LunaRoute, WritableCell,
    WriteQualification,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
const PROFILE: &str = "luna-pin-cell";

fn shipped_manifest() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .expect("shipped manifest is JSON")
}

/// A fake npm install of Codex `version` under `root`.
///
/// The launcher answers `--version`, `login status` and `debug models` (from
/// `catalog.json`, which [`default_catalog`] seeds), and for `exec` writes a
/// durable rollout that echoes the requested model and effort, exactly as the
/// real CLI records them.  Every invocation is appended to `calls.log`, so a
/// test can prove that nothing was spawned.
struct FakeCodex {
    launcher: PathBuf,
    vendor: PathBuf,
    calls: PathBuf,
    sessions: PathBuf,
    catalog: PathBuf,
}

impl FakeCodex {
    fn install(root: &Path, version: &str, vendor_bytes: Option<&[u8]>) -> Self {
        let (triple, platform_package) = luna::codex_vendor_target().expect("supported host");
        let package = root.join("npm/lib/node_modules/@openai/codex");
        let vendor = package
            .join("node_modules")
            .join(platform_package)
            .join("vendor")
            .join(triple)
            .join("bin/codex");
        let calls = root.join("calls.log");
        let sessions = root.join("sessions");
        let catalog = root.join("catalog.json");
        fs::create_dir_all(package.join("bin")).expect("package bin");
        fs::write(&catalog, default_catalog().to_string()).expect("model catalog");
        fs::create_dir_all(vendor.parent().expect("vendor bin")).expect("vendor directory");
        fs::write(
            package.join("package.json"),
            json!({"name": "@openai/codex", "version": version}).to_string(),
        )
        .expect("package metadata");
        if let Some(bytes) = vendor_bytes {
            fs::write(&vendor, bytes).expect("vendor executable");
        }
        let script = LAUNCHER
            .replace("@CALLS@", &calls.display().to_string())
            .replace("@SESSIONS@", &sessions.display().to_string())
            .replace("@CATALOG@", &catalog.display().to_string())
            .replace("@VERSION@", version);
        let target = package.join("bin/codex.js");
        fs::write(&target, script).expect("launcher");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).expect("launcher mode");
        // The configured launcher is a symbolic link, as npm installs it.
        let launcher = root.join("npm/bin/codex");
        fs::create_dir_all(launcher.parent().expect("bin")).expect("bin directory");
        std::os::unix::fs::symlink("../lib/node_modules/@openai/codex/bin/codex.js", &launcher)
            .expect("launcher link");
        Self {
            launcher,
            vendor,
            calls,
            sessions,
            catalog,
        }
    }

    fn set_catalog(&self, catalog: &Value) {
        fs::write(&self.catalog, catalog.to_string()).expect("model catalog");
    }

    fn spawned(&self) -> bool {
        self.calls.exists()
    }

    fn calls(&self) -> String {
        fs::read_to_string(&self.calls).unwrap_or_default()
    }
}

const LAUNCHER: &str = r#"#!/bin/sh
echo "$*" >> '@CALLS@'
case "$1" in
  --version) echo 'codex-cli @VERSION@'; exit 0 ;;
  login) echo 'Logged in using ChatGPT'; exit 0 ;;
  debug) cat '@CATALOG@'; exit 0 ;;
  exec) ;;
  *) exit 64 ;;
esac
model=''; effort=''; result=''; cwd=''
while [ $# -gt 0 ]; do
  case "$1" in
    --model) model="$2"; shift ;;
    --config|-c)
      case "$2" in
        model_reasoning_effort=*) effort=$(printf '%s' "$2" | sed 's/^model_reasoning_effort="\(.*\)"$/\1/') ;;
      esac
      shift ;;
    --output-last-message) result="$2"; shift ;;
    --cd) cwd="$2"; shift ;;
  esac
  shift
done
cat > /dev/null
printf '{"ok":true}' > "$result"
mkdir -p '@SESSIONS@/2026/09/23'
{
  printf '{"type":"session_meta","payload":{"id":"t-fake","cli_version":"@VERSION@","model_provider":"openai","cwd":"%s"}}\n' "$cwd"
  printf '{"type":"turn_context","payload":{"model":"%s","effort":"%s","approval_policy":"never","sandbox_policy":{"type":"read-only"}}}\n' "$model" "$effort"
  printf '%s\n' '{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1,"output_tokens":2,"total_tokens":3}},"rate_limits":{"credits":{"has_credits":false,"unlimited":false,"balance":"0"}}}}'
  printf '%s\n' '{"type":"event_msg","payload":{"type":"task_complete"}}'
} > '@SESSIONS@/2026/09/23/rollout-2026-09-23T00-00-00-t-fake.jsonl'
printf '%s\n' '{"type":"thread.started","thread_id":"t-fake"}'
printf '%s\n' '{"type":"item.completed","item":{"type":"agent_message","text":"{\"ok\":true}"}}'
printf '%s\n' '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":2}}'
"#;

/// The catalog shape `codex debug models` prints: the registry latest Luna is
/// the top listed slug; an older Luna carries an `upgrade`, and Astra is
/// another family.
fn default_catalog() -> Value {
    json!({"models": [
        {"slug": latest(models::ASTRA), "visibility": "list", "priority": 0, "upgrade": null},
        {"slug": latest(models::LUNA), "visibility": "list", "priority": 1, "upgrade": null},
        {"slug": "gpt-5.6-luna", "visibility": "list", "priority": 4,
         "upgrade": {"model": latest(models::LUNA)}},
    ]})
}

/// Bytes that look like a Mach-O executable, which is all the resolver reads.
fn native_bytes(tag: &str) -> Vec<u8> {
    let mut bytes = vec![0xcf, 0xfa, 0xed, 0xfe];
    bytes.extend_from_slice(tag.as_bytes());
    bytes
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// The shipped manifest with the 0.156.1 Harness re-pinned to `sha256`.
fn manifest_pinned_to(sha256: &str) -> Value {
    let mut manifest = shipped_manifest();
    manifest["harnesses"]["codex-cli-0.156.1"]["commit"] = json!(format!("sha256:{sha256}"));
    manifest
}

fn frozen_inputs(root: &Path) -> PathBuf {
    let inputs = root.join("inputs");
    fs::create_dir_all(&inputs).expect("inputs");
    for (name, body) in [
        ("packet.json", "{\"packet_id\":\"luna-pin\"}"),
        ("gate.json", "{\"gate\":\"frozen\"}"),
        ("schema.json", "{\"type\":\"object\"}"),
        ("context.md", "frozen context"),
        ("prompt.md", "frozen prompt"),
        ("skill.md", "frozen skill"),
    ] {
        fs::write(inputs.join(name), body).expect("input");
    }
    inputs
}

fn request(root: &Path, fake: &FakeCodex, route: LunaRoute, receipt: &str) -> DispatchRequest {
    let inputs = frozen_inputs(root);
    DispatchRequest {
        packet: inputs.join("packet.json"),
        context: inputs.join("context.md"),
        skills: vec![inputs.join("skill.md")],
        gate_bundle: inputs.join("gate.json"),
        prompt: inputs.join("prompt.md"),
        output_schema: inputs.join("schema.json"),
        parent_packet_digest: "a".repeat(64),
        receipt: root.join(receipt),
        route,
        timeout: Duration::from_secs(60),
        sessions_root: fake.sessions.clone(),
        codex_binary: fake.launcher.clone(),
    }
}

#[test]
fn a_matching_vendor_digest_dispatches_and_the_route_decides_the_model() {
    // Both routes bind the Luna family; the catalog of the attested CLI names
    // the exact model, and the qualified ID stays evidence only.
    let model = latest(models::LUNA);
    for (route_id, qualified) in [
        ("codex-luna-max", "gpt-6-luna"),
        ("codex-luna-6-max", "gpt-6-luna"),
    ] {
        let root = TempDir::new().expect("root");
        let bytes = native_bytes("codex 0.156.1");
        let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&bytes));
        let manifest = manifest_pinned_to(&digest(&bytes));
        let route = LunaRoute::from_manifest(&manifest, route_id).expect("route");
        assert_eq!(route.family.name(), models::LUNA);
        assert_eq!(route.qualified_model, qualified);
        assert_eq!(route.model, model);
        assert_eq!(route.reasoning, "max");

        let receipt = luna::dispatch(&request(root.path(), &fake, route, "receipt.json"))
            .unwrap_or_else(|failure| panic!("{route_id}: {failure}; calls: {}", fake.calls()));
        assert_eq!(receipt["status"], "attested");
        assert_eq!(receipt["route"]["route_id"], route_id);
        assert_eq!(receipt["route"]["executable_sha256"], digest(&bytes));
        assert_eq!(receipt["dispatch"]["requested_model"], model);
        assert_eq!(receipt["dispatch"]["model"], model);
        assert_eq!(receipt["dispatch"]["requested_reasoning_effort"], "max");
        assert_eq!(receipt["dispatch"]["cli_version"], CODEX_VERSION);
        assert_eq!(
            receipt["dispatch"]["model_identity"],
            json!({
                "family": models::LUNA,
                "registry_latest": model,
                "qualified_model": qualified,
                "model_drift": null,
            })
        );
        assert_eq!(receipt["result"], json!({"ok": true}));
        // The model reached the CLI from the catalog, not from a constant, and
        // the catalog was read after the pinned CLI was attested.
        let calls = fake.calls();
        assert!(
            calls.contains(&format!("--model {model} ")),
            "{route_id}: {calls}"
        );
        assert!(calls.contains("model_reasoning_effort=\"max\""), "{calls}");
        let order = calls.lines().collect::<Vec<_>>();
        let catalog = order
            .iter()
            .position(|line| *line == "debug models --bundled");
        let exec = order.iter().position(|line| line.starts_with("exec"));
        assert!(catalog.is_some() && catalog < exec, "{calls}");
    }
}

#[test]
fn a_newer_luna_in_the_catalog_dispatches_with_drift_and_no_code_change() {
    let root = TempDir::new().expect("root");
    let bytes = native_bytes("codex 0.156.1");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&bytes));
    let newer = "gpt-99-luna";
    fake.set_catalog(&json!([
        {"slug": "gpt-100-luna", "visibility": "hide", "priority": 0, "upgrade": null},
        {"slug": newer, "visibility": "list", "priority": 1, "upgrade": null},
        {"slug": latest(models::LUNA), "visibility": "list", "priority": 2,
         "upgrade": {"model": newer}},
    ]));
    let manifest = manifest_pinned_to(&digest(&bytes));
    let route = LunaRoute::from_manifest(&manifest, "codex-luna-max").expect("route");
    let receipt = luna::dispatch(&request(root.path(), &fake, route, "receipt.json"))
        .unwrap_or_else(|failure| panic!("{failure}; calls: {}", fake.calls()));
    assert_eq!(receipt["status"], "attested");
    assert_eq!(receipt["dispatch"]["requested_model"], newer);
    assert_eq!(receipt["dispatch"]["model"], newer);
    assert_eq!(
        receipt["dispatch"]["model_identity"]["model_drift"],
        json!({
            "family": models::LUNA,
            "registry_latest": latest(models::LUNA),
            "observed": newer,
        })
    );
    assert!(fake.calls().contains(&format!("--model {newer} ")));
}

#[test]
fn an_unresolvable_luna_latest_refuses_before_the_worker_spawns() {
    for catalog in [
        // No listed Luna at all.
        json!({"models": [
            {"slug": latest(models::ASTRA), "visibility": "list", "priority": 0, "upgrade": null},
        ]}),
        // Every Luna is superseded or hidden.
        json!({"models": [
            {"slug": latest(models::LUNA), "visibility": "list", "priority": 0,
             "upgrade": {"model": "elsewhere"}},
            {"slug": "gpt-99-luna", "visibility": "hide", "priority": 1, "upgrade": null},
        ]}),
        // Not a catalog.
        json!("unavailable"),
    ] {
        let root = TempDir::new().expect("root");
        let bytes = native_bytes("codex 0.156.1");
        let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&bytes));
        fake.set_catalog(&catalog);
        let manifest = manifest_pinned_to(&digest(&bytes));
        let route = LunaRoute::from_manifest(&manifest, "codex-luna-max").expect("route");
        let failure = luna::dispatch(&request(root.path(), &fake, route, "receipt.json"))
            .expect_err("an unresolvable latest must refuse");
        assert!(
            failure.to_string().contains("model_unresolved"),
            "{catalog}: {failure}"
        );
        let calls = fake.calls();
        assert!(calls.contains("debug models"), "{calls}");
        assert!(
            !calls.lines().any(|line| line.starts_with("exec")),
            "{calls}"
        );
        assert!(!root.path().join("receipt.json").exists());
    }
}

#[test]
fn a_mismatched_vendor_digest_refuses_before_any_process_starts() {
    let root = TempDir::new().expect("root");
    let installed = native_bytes("codex 0.156.2 after an auto-update");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&installed));
    let pinned = digest(&native_bytes("codex 0.156.1"));
    let route =
        LunaRoute::from_manifest(&manifest_pinned_to(&pinned), "codex-luna-max").expect("route");

    let failure = luna::dispatch(&request(root.path(), &fake, route, "receipt.json"))
        .expect_err("a foreign executable must be refused");
    match &failure {
        LunaError::ExecutableDigestMismatch {
            executable,
            expected,
            actual,
        } => {
            assert_eq!(expected, &pinned);
            assert_eq!(actual, &digest(&installed));
            assert_eq!(executable, &fake.vendor.canonicalize().expect("vendor"));
        }
        other => panic!("expected a typed digest mismatch, got {other:?}"),
    }
    let message = failure.to_string();
    assert!(message.contains(&pinned) && message.contains(&digest(&installed)));
    assert!(!fake.spawned(), "nothing may run: {}", fake.calls());
    assert!(!root.path().join("receipt.json").exists());
}

#[test]
fn a_missing_vendor_executable_refuses_before_any_process_starts() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, None);
    let pinned = digest(&native_bytes("codex 0.156.1"));
    let route =
        LunaRoute::from_manifest(&manifest_pinned_to(&pinned), "codex-luna-6-max").expect("route");

    let failure = luna::dispatch(&request(root.path(), &fake, route, "receipt.json"))
        .expect_err("an unresolved executable must be refused");
    match &failure {
        LunaError::ExecutableUnresolved {
            launcher, expected, ..
        } => {
            assert_eq!(launcher, &fake.launcher);
            assert_eq!(expected, &pinned);
        }
        other => panic!("expected an unresolved executable, got {other:?}"),
    }
    assert!(!fake.spawned(), "nothing may run: {}", fake.calls());
}

/// A script is never accepted as the pinned bytes: pinning the launcher is
/// exactly what let the 2026-09-23 auto-update through unnoticed.
#[test]
fn a_script_is_never_the_pinned_executable() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(b"#!/bin/sh\nexit 0\n"));
    let error = luna::resolve_codex_executable(&fake.launcher).expect_err("script vendor");
    assert!(error.contains("not a native executable"), "{error}");
    // The launcher script itself is refused too when it is named directly.
    let launcher_digest = digest(&fs::read(fake.launcher.canonicalize().unwrap()).unwrap());
    let error = luna::verify_codex_executable(
        &root
            .path()
            .join("npm/lib/node_modules/@openai/codex/bin/codex.js"),
        &launcher_digest,
    )
    .expect_err("the launcher digest is not a pin");
    assert!(
        matches!(error, LunaError::ExecutableUnresolved { .. }),
        "{error}"
    );
    assert!(!fake.spawned());
}

#[test]
fn an_isolated_write_refuses_a_foreign_executable_before_any_process_starts() {
    let root = TempDir::new().expect("root");
    let installed = native_bytes("codex 0.156.2");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&installed));
    let pinned = digest(&native_bytes("codex 0.156.1"));
    let route = LunaRoute::from_manifest(&manifest_pinned_to(&pinned), "codex-luna-isolated-write")
        .expect("write route");
    let cell = WritableCell::create_bridge_cell(root.path(), "cell").expect("bridge cell");
    let mut dispatch = request(root.path(), &fake, route, "unused.json");
    dispatch.receipt = cell.scratch().join("receipt.json");
    let write = IsolatedWriteRequest {
        dispatch,
        qualification: Some(WriteQualification {
            observed_at: "2026-09-23T18:00:00Z".to_owned(),
            codex_version: CODEX_VERSION.to_owned(),
            probe_receipt_sha256: "b".repeat(64),
            exec_permission_selector: luna::exec_permission_selector(PROFILE),
            expected_sandbox_policy: Some(cell.expected_containment()),
        }),
        cell,
        permission_profile: PROFILE.to_owned(),
    };
    let failure = luna::dispatch_isolated_write(&write).expect_err("foreign executable");
    assert!(
        matches!(failure, LunaError::ExecutableDigestMismatch { .. }),
        "{failure}"
    );
    assert!(!fake.spawned(), "nothing may run: {}", fake.calls());
    let receipt: Value =
        serde_json::from_slice(&fs::read(&write.dispatch.receipt).expect("failure receipt"))
            .expect("receipt json");
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["route"]["route_id"], "codex-luna-isolated-write");
    assert!(
        receipt["error"]
            .as_str()
            .is_some_and(|text| text.contains("codex_executable_digest_mismatch"))
    );
}

#[test]
fn a_route_is_only_run_by_its_own_containment_mode_and_release() {
    let manifest = shipped_manifest();
    let root = TempDir::new().expect("root");
    let bytes = native_bytes("codex 0.156.1");
    let fake = FakeCodex::install(root.path(), CODEX_VERSION, Some(&bytes));

    // The write route is never run through the read-only path.
    let write = LunaRoute::from_manifest(&manifest, "codex-luna-isolated-write").expect("route");
    let failure = luna::dispatch(&request(root.path(), &fake, write, "a.json")).expect_err("mode");
    assert!(
        failure.to_string().contains("exec-json-readonly"),
        "{failure}"
    );

    // The historical 0.148.0 reviewer is refused by release before any hash.
    let reviewer = LunaRoute::from_manifest(&manifest, "codex-luna-6-review-high").expect("route");
    assert_eq!(reviewer.model, latest(models::LUNA));
    assert_eq!(reviewer.qualified_model, "gpt-6-luna");
    let failure =
        luna::dispatch(&request(root.path(), &fake, reviewer, "b.json")).expect_err("release");
    assert!(failure.to_string().contains("0.148.0"), "{failure}");
    assert!(!fake.spawned());
}

#[test]
fn the_shipped_luna_routes_pin_the_vendor_executable_of_0_156_1() {
    let manifest = shipped_manifest();
    let vendor = "0196e89fe5a7598f816ee54232c3d7c26d75e502ab5cfe2c9240e81d90f7255a";
    for route_id in [
        "codex-luna-max",
        "codex-luna-isolated-write",
        "codex-luna-6-max",
    ] {
        let route = LunaRoute::from_manifest(&manifest, route_id).expect("route");
        assert_eq!(route.harness_id, "codex-cli-0.156.1", "{route_id}");
        assert_eq!(route.cli_version, CODEX_VERSION, "{route_id}");
        assert_eq!(route.executable_sha256, vendor, "{route_id}");
    }
    assert_eq!(CODEX_VERSION, "0.156.1");
    assert_eq!(luna::INSTALLED_CODEX_VERSION, "0.156.1");
    // The old pins stay readable history.
    for old in ["codex-cli-0.153.4", "codex-cli-0.148.0"] {
        assert!(manifest["harnesses"][old]["commit"].is_string(), "{old}");
    }
    let luna6 = &manifest["routes"]["codex-luna-6-max"];
    assert_eq!(luna6["status"], "declared_unproven");
    assert_eq!(luna6["selectionEnabled"], false);
    assert_eq!(
        luna6["agentModeId"],
        manifest["routes"]["codex-luna-max"]["agentModeId"]
    );
    // Qualified live on 2026-09-23 and superseded by the family-qualified
    // cheap route; kept unselectable for history.
    assert!(luna6["pendingQualification"].is_null());
    assert!(luna6["qualificationEvidence"]["rolloutSha256"].is_string());
    assert!(luna6["supersededBy"].is_string());
}

#[test]
fn the_validator_accepts_the_new_entries_but_never_a_selectable_unproven_route() {
    profiles::validate_document(&shipped_manifest()).expect("the shipped manifest validates");

    let mut selectable = shipped_manifest();
    selectable["routes"]["codex-luna-6-max"]["selectionEnabled"] = json!(true);
    let error = profiles::validate_document(&selectable).expect_err("unproven selection");
    assert!(
        error
            .to_string()
            .contains("selectable without qualification"),
        "{error}"
    );
}

fn doctor(root: &Path, launcher: &Path) -> Value {
    let output = Command::new(SCALENS)
        .args(["doctor", "--json", "--repository-root"])
        .arg(root)
        .arg("--codex-bin")
        .arg(launcher)
        .output()
        .expect("doctor runs");
    let report: Value = serde_json::from_slice(&output.stdout).expect("typed diagnostic report");
    report["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|check| check["name"] == "codex_luna_pin")
        .cloned()
        .expect("the Codex pin check")
}

fn repository_with(manifest: &Value) -> TempDir {
    let root = TempDir::new().expect("repository");
    let path = root
        .path()
        .join("plugins/scalens/assets/capability-profiles.json");
    fs::create_dir_all(path.parent().expect("assets")).expect("assets directory");
    fs::write(
        &path,
        serde_json::to_vec_pretty(manifest).expect("manifest"),
    )
    .expect("manifest");
    root
}

#[test]
fn doctor_turns_red_after_an_auto_update_without_running_codex() {
    let host = TempDir::new().expect("host");
    let pinned = native_bytes("codex 0.156.1");

    // Installed exactly as pinned: green.
    let exact = FakeCodex::install(&host.path().join("exact"), CODEX_VERSION, Some(&pinned));
    let repository = repository_with(&manifest_pinned_to(&digest(&pinned)));
    let check = doctor(repository.path(), &exact.launcher);
    assert_eq!(check["ok"], true, "{check}");

    // An auto-update replaced the vendor executable and the package version.
    let updated_bytes = native_bytes("codex 0.157.0");
    let updated = FakeCodex::install(
        &host.path().join("updated"),
        "0.157.0",
        Some(&updated_bytes),
    );
    let check = doctor(repository.path(), &updated.launcher);
    assert_eq!(check["ok"], false, "{check}");
    let detail = check["detail"].as_str().expect("detail");
    for expected in [
        "0.157.0",
        "0.156.1",
        digest(&updated_bytes).as_str(),
        digest(&pinned).as_str(),
        "codex-cli-0.156.1",
    ] {
        assert!(
            detail.contains(expected),
            "{expected} missing from {detail}"
        );
    }
    assert!(
        check["repair"]
            .as_str()
            .is_some_and(|repair| repair.contains("Do not relax the exact check")),
        "{check}"
    );

    // A digest change alone, with the version string unchanged, is also red.
    let rebuilt = FakeCodex::install(
        &host.path().join("rebuilt"),
        CODEX_VERSION,
        Some(&native_bytes("codex 0.156.1 rebuilt")),
    );
    assert_eq!(doctor(repository.path(), &rebuilt.launcher)["ok"], false);

    // A missing vendor executable is red with the launcher named.
    let missing = FakeCodex::install(&host.path().join("missing"), CODEX_VERSION, None);
    let check = doctor(repository.path(), &missing.launcher);
    assert_eq!(check["ok"], false);
    assert!(
        check["detail"].as_str().unwrap().contains("missing"),
        "{check}"
    );

    for fake in [&exact, &updated, &rebuilt, &missing] {
        assert!(
            !fake.spawned(),
            "doctor must never run Codex: {}",
            fake.calls()
        );
    }
}

/// `scalens models status` reads the catalog of the pinned Codex CLI only:
/// the registry latest listed on top is current, a newer listed Luna is drift
/// that `models sync` would patch, and a foreign executable is never run.
#[test]
fn models_status_reads_only_the_pinned_codex_catalog() {
    let host = TempDir::new().expect("host");
    let pinned = native_bytes("codex 0.156.1");
    let fake = FakeCodex::install(&host.path().join("codex"), CODEX_VERSION, Some(&pinned));
    let repository = repository_with(&manifest_pinned_to(&digest(&pinned)));
    let manifest = repository
        .path()
        .join("plugins/scalens/assets/capability-profiles.json");
    let state = host.path().join("bridge-state");
    let run = |action: &str, launcher: &Path| -> Value {
        let output = Command::new(SCALENS)
            .args(["models", action])
            .args(if action == "status" {
                &["--json"][..]
            } else {
                &[][..]
            })
            .arg("--manifest")
            .arg(&manifest)
            .arg("--bridge-state")
            .arg(&state)
            .arg("--codex-bin")
            .arg(launcher)
            .arg("--opencode-bin")
            .arg(host.path().join("no-opencode"))
            .output()
            .expect("scalens models");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("json")
    };
    let family = |report: &Value, name: &str| {
        report["families"]
            .as_array()
            .expect("families")
            .iter()
            .find(|family| family["family"] == name)
            .cloned()
            .expect(name)
    };

    let report = run("status", &fake.launcher);
    let luna = family(&report, models::LUNA);
    assert_eq!(luna["host"]["status"], "resolved", "{luna}");
    assert_eq!(luna["host"]["latest"], latest(models::LUNA));
    assert_eq!(luna["status"], "current");
    assert_eq!(
        family(&report, models::ASTRA)["host"]["latest"],
        latest(models::ASTRA)
    );
    assert_eq!(report["status"], "current");
    assert_eq!(report["provider_calls"], 0);
    // Only the bundled catalog is read: no refresh, and never a Worker.
    let calls = fake.calls();
    assert!(
        calls.lines().any(|line| line == "debug models --bundled"),
        "{calls}"
    );
    assert!(
        calls
            .lines()
            .all(|line| !line.starts_with("exec") && line != "debug models"),
        "{calls}"
    );

    let newer = "gpt-99-luna";
    fake.set_catalog(&json!([
        {"slug": newer, "visibility": "list", "priority": 0, "upgrade": null},
        {"slug": latest(models::LUNA), "visibility": "list", "priority": 1, "upgrade": {"model": newer}},
    ]));
    let report = run("status", &fake.launcher);
    let luna = family(&report, models::LUNA);
    assert_eq!(luna["status"], "drift");
    assert_eq!(
        luna["drift"],
        json!([{
            "family": models::LUNA,
            "registry_latest": latest(models::LUNA),
            "observed": newer,
            "source": "host_catalog",
        }])
    );
    assert_eq!(report["status"], "drift");
    let sync = run("sync", &fake.launcher);
    assert_eq!(sync["applied"], false);
    assert_eq!(
        sync["patch"],
        json!([{
            "op": "replace",
            "path": "/modelFamilies/luna/latest",
            "value": newer,
            "previous": latest(models::LUNA),
        }])
    );

    // An auto-updated executable is reported, never run.
    let updated_bytes = native_bytes("codex 0.157.0");
    let updated = FakeCodex::install(
        &host.path().join("updated"),
        "0.157.0",
        Some(&updated_bytes),
    );
    let report = run("status", &updated.launcher);
    let luna = family(&report, models::LUNA);
    assert_eq!(luna["host"]["status"], "unavailable", "{luna}");
    assert!(!updated.spawned(), "{}", updated.calls());
}

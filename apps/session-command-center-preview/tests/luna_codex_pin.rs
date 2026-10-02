//! The Luna runner observes the installed Codex CLI at dispatch and takes the
//! model identity from the selected route.
//!
//! Every test builds a fake npm install: a launcher script at the real
//! `bin/codex.js` position and a fake native vendor executable whose bytes
//! decide the digest.  The launcher answers the `--version` line, the help
//! probes and the listings the `codex-cli` harness family reads.  No test
//! reaches a provider or a real Codex CLI, and no release is pinned anywhere:
//! [`RELEASE`] is the only release string, and changing it changes nothing
//! else.

#[path = "fixtures/fake_harness.rs"]
mod fake_harness;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fake_harness::{CodexExtras, codex_help};
use serde_json::{Value, json};
use session_command_center_preview::harness::HarnessError;
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::profiles;
use session_command_center_preview::worker::luna::{
    self, DispatchRequest, IsolatedWriteRequest, LunaError, LunaRoute, WritableCell,
    WriteQualification,
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
const PROFILE: &str = "luna-pin-cell";
/// The release every fake reports unless a test chooses another one.
const RELEASE: &str = "3.4.5";

fn shipped_manifest() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .expect("shipped manifest is JSON")
}

/// A fake npm install of Codex under `root`.
///
/// The launcher answers `--version`, the help probes (`help`), `login status`
/// and `debug models` / `debug models --bundled` (from `catalog.json`, which
/// [`default_catalog`] seeds), and for `exec` writes a durable rollout that
/// echoes the requested model and effort, exactly as the real CLI records
/// them.  Every invocation is appended to `calls.log`, so a test can prove
/// what ran and that nothing was spawned.
struct FakeCodex {
    root: PathBuf,
    launcher: PathBuf,
    vendor: PathBuf,
    calls: PathBuf,
    sessions: PathBuf,
    catalog: PathBuf,
}

impl FakeCodex {
    /// A complete install of `version` whose vendor bytes are unique to it.
    fn release(root: &Path, version: &str) -> Self {
        Self::install(
            root,
            version,
            Some(&native_bytes(&format!("codex {version}"))),
            &codex_help(&[], &CodexExtras::default()),
        )
    }

    fn install(
        root: &Path,
        version: &str,
        vendor_bytes: Option<&[u8]>,
        help: &[(String, String)],
    ) -> Self {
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
        if let Some(bytes) = vendor_bytes {
            fs::write(&vendor, bytes).expect("vendor executable");
        }
        let help_dir = root.join("help");
        fs::create_dir_all(&help_dir).expect("help directory");
        let mut answers = String::new();
        for (index, (args, output)) in help.iter().enumerate() {
            let file = help_dir.join(format!("{index}.txt"));
            fs::write(&file, output).expect("help text");
            answers.push_str(&format!(
                "  '{args}') cat '{}'; exit 0 ;;\n",
                file.display()
            ));
        }
        let script = LAUNCHER
            .replace("@ANSWERS@", &answers)
            .replace("@CALLS@", &calls.display().to_string())
            .replace("@SESSIONS@", &sessions.display().to_string())
            .replace("@CATALOG@", &catalog.display().to_string())
            .replace("@VENDOR@", &vendor.display().to_string())
            .replace("@ROOT@", &root.display().to_string())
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
            root: root.to_path_buf(),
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

    /// The durable rollout records `release` instead of the `--version` one.
    fn set_rollout_release(&self, release: &str) {
        fs::write(self.root.join("rollout-version"), release).expect("rollout release");
    }

    /// The vendor executable is replaced while the model catalog is read,
    /// after the observation and before the Worker spawn.
    fn update_while_reading_the_catalog(&self) {
        fs::write(self.root.join("update-on-catalog"), "").expect("update flag");
    }

    fn spawned(&self) -> bool {
        self.calls.exists()
    }

    fn calls(&self) -> String {
        fs::read_to_string(&self.calls).unwrap_or_default()
    }

    /// Whether a Worker, a login check or a catalog read ran; help probes and
    /// `--version` are not any of these.
    fn ran_beyond_probes(&self) -> bool {
        self.calls().lines().any(|line| {
            (line.starts_with("exec") && line != "exec --help")
                || line == "login status"
                || line == "debug models --bundled"
                || line == "debug models"
        })
    }

    fn vendor_digest(&self) -> String {
        digest(&fs::read(&self.vendor).expect("vendor bytes"))
    }
}

const LAUNCHER: &str = r#"#!/bin/sh
echo "$*" >> '@CALLS@'
case "$*" in
  --version) echo 'codex-cli @VERSION@'; exit 0 ;;
@ANSWERS@  'login status') echo 'Logged in using ChatGPT'; exit 0 ;;
  'debug models'|'debug models --bundled')
    if [ -f '@ROOT@/update-on-catalog' ]; then printf 'updated' >> '@VENDOR@'; fi
    cat '@CATALOG@'; exit 0 ;;
esac
case "$1" in
  exec) ;;
  *) exit 64 ;;
esac
release='@VERSION@'
if [ -f '@ROOT@/rollout-version' ]; then release=$(cat '@ROOT@/rollout-version'); fi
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
  printf '{"type":"session_meta","payload":{"id":"t-fake","cli_version":"%s","model_provider":"openai","cwd":"%s"}}\n' "$release" "$cwd"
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
        {"slug": latest(models::SOL), "visibility": "list", "priority": 2, "upgrade": null},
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

fn frozen_inputs(root: &Path) -> PathBuf {
    let inputs = root.join("inputs");
    fs::create_dir_all(&inputs).expect("inputs");
    for (name, body) in [
        (
            "packet.json",
            "{\"packet_id\":\"luna-pin\",\"author_family\":\"opus\"}",
        ),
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

/// One dispatch request; observations are recorded under `state`.
fn request(
    root: &Path,
    fake: &FakeCodex,
    route: LunaRoute,
    receipt: &str,
    state: &Path,
) -> DispatchRequest {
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
        harness_state: state.to_path_buf(),
    }
}

fn shipped_route(route_id: &str) -> LunaRoute {
    LunaRoute::from_manifest(&shipped_manifest(), route_id).expect("route")
}

/// Dispatch the cheap route once against a fresh install of `version`.
fn dispatch_release(version: &str) -> (TempDir, FakeCodex, Value) {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(&root.path().join("codex"), version);
    let receipt = luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .unwrap_or_else(|failure| panic!("{version}: {failure}; calls: {}", fake.calls()));
    (root, fake, receipt)
}

fn read_only_failure_receipt(path: &Path, failure: &LunaError) -> Value {
    let receipt: Value = serde_json::from_slice(&fs::read(path).expect("durable failure receipt"))
        .expect("failure receipt JSON");
    assert_eq!(receipt.as_object().expect("receipt object").len(), 11);
    assert_eq!(receipt["schema_version"], 1);
    assert_eq!(receipt["runner_version"], luna::RUNNER_VERSION);
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["error"], failure.to_string());
    let expected_code = match failure {
        LunaError::Harness(cause) => json!(cause.code()),
        _ => Value::Null,
    };
    assert_eq!(receipt["error_code"], expected_code);
    assert!(receipt["route"].is_object());
    assert!(receipt["runner_wall_ms"].as_u64().is_some(), "{receipt}");
    assert_eq!(receipt["dispatch"].as_object().expect("dispatch").len(), 6);
    assert!(receipt["dispatch"]["worker_process_launched"].is_boolean());
    assert_eq!(receipt["evidence"].as_object().expect("evidence").len(), 1);
    assert!(receipt["evidence"].get("terminal_usage").is_some());
    if !receipt["bindings"].is_null() {
        let bindings = receipt["bindings"].as_object().expect("bindings");
        assert_eq!(bindings.len(), 8);
        for name in [
            "packet_digest",
            "context_digest",
            "skill_digest",
            "gate_bundle_digest",
            "prompt_digest",
            "effective_prompt_digest",
            "output_schema_digest",
            "parent_packet_digest",
        ] {
            assert!(
                bindings
                    .get(name)
                    .and_then(Value::as_str)
                    .is_some_and(|value| {
                        value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                    }),
                "missing or invalid {name}: {receipt}"
            );
        }
    }
    assert_eq!(
        fs::metadata(path)
            .expect("receipt metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    receipt
}

/// T1: packet validation keeps its original refusal even with no Codex executable.
#[test]
fn sol_low_without_acceptance_oracles_keeps_a_failure_receipt_before_any_codex_probe() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(root.path(), RELEASE);
    let mut dispatch_request = request(
        root.path(),
        &fake,
        shipped_route("codex-sol-low"),
        "receipt.json",
        &root.path().join("state"),
    );
    dispatch_request.codex_binary = root.path().join("codex-does-not-exist");
    assert!(!dispatch_request.codex_binary.exists());
    let packet: Value =
        serde_json::from_slice(&fs::read(&dispatch_request.packet).expect("packet"))
            .expect("packet JSON");
    assert!(packet.get("acceptance_oracles").is_none());

    let failure = luna::dispatch(&dispatch_request).expect_err("missing acceptance oracles");
    assert!(matches!(&failure, LunaError::Refused(_)), "{failure:?}");
    assert_eq!(
        failure.to_string(),
        "sol_low_requires_packet_id_and_named_acceptance_oracles"
    );
    assert!(!fake.spawned(), "no probe may run: {}", fake.calls());
    assert!(!dispatch_request.harness_state.exists());
    let receipt = read_only_failure_receipt(&dispatch_request.receipt, &failure);
    assert_eq!(receipt["route"]["route_id"], "codex-sol-low");
    assert!(receipt["harness_observed"].is_null());
    assert_eq!(receipt["dispatch"]["model_family"], models::SOL);
    assert_eq!(receipt["dispatch"]["model"], dispatch_request.route.model);
    assert_eq!(receipt["dispatch"]["reasoning_effort"], "low");
    assert!(receipt["dispatch"]["requested_cli_version"].is_null());
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert!(receipt["dispatch"]["thread_id"].is_null());
    assert!(receipt["bindings"].is_null());
    assert!(receipt["evidence"]["terminal_usage"].is_null());
}

#[test]
fn a_matching_vendor_digest_dispatches_and_the_route_decides_the_model() {
    // Both routes bind the Luna family; the catalog of the observed CLI names
    // the exact model, and the qualified ID stays evidence only.
    let model = latest(models::LUNA);
    for (route_id, qualified) in [
        ("codex-luna-max", "gpt-6-luna"),
        ("codex-luna-6-max", "gpt-6-luna"),
    ] {
        let root = TempDir::new().expect("root");
        let fake = FakeCodex::release(root.path(), RELEASE);
        let route = shipped_route(route_id);
        assert_eq!(route.family.name(), models::LUNA);
        assert_eq!(route.qualified_model, qualified);
        assert_eq!(route.model, model);
        assert_eq!(route.reasoning, "max");

        let dispatch_request = request(
            root.path(),
            &fake,
            route,
            "receipt.json",
            &root.path().join("state"),
        );
        let dispatch_started = std::time::Instant::now();
        let receipt = luna::dispatch(&dispatch_request)
            .unwrap_or_else(|failure| panic!("{route_id}: {failure}; calls: {}", fake.calls()));
        let dispatch_elapsed_ms = dispatch_started.elapsed().as_millis() as u64;
        assert_eq!(receipt["status"], "attested");
        assert_eq!(receipt["route"]["route_id"], route_id);
        assert_eq!(receipt["route"]["harness_family"], "codex-cli");
        assert_eq!(receipt["harness_observed"]["sha256"], fake.vendor_digest());
        assert_eq!(receipt["dispatch"]["requested_model"], model);
        assert_eq!(receipt["dispatch"]["model"], model);
        assert_eq!(receipt["dispatch"]["requested_reasoning_effort"], "max");
        assert_eq!(receipt["dispatch"]["requested_cli_version"], RELEASE);
        assert_eq!(receipt["dispatch"]["cli_version"], RELEASE);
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
        // T4: success exposes an integer duration and persists the same receipt.
        let runner_wall_ms = receipt["runner_wall_ms"]
            .as_u64()
            .expect("integer wall time");
        assert!(runner_wall_ms <= dispatch_elapsed_ms, "{receipt}");
        let persisted: Value = serde_json::from_slice(
            &fs::read(&dispatch_request.receipt).expect("successful receipt"),
        )
        .expect("successful receipt JSON");
        assert_eq!(persisted, receipt);
        assert_eq!(
            fs::metadata(&dispatch_request.receipt)
                .expect("receipt metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        // The model reached the CLI from the catalog, not from a constant.
        // The observation came first, then login, the catalog and the Worker.
        let calls = fake.calls();
        assert!(
            calls.contains(&format!("--model {model} ")),
            "{route_id}: {calls}"
        );
        assert!(calls.contains("model_reasoning_effort=\"max\""), "{calls}");
        let order = calls.lines().collect::<Vec<_>>();
        let at = |wanted: &str| order.iter().position(|line| *line == wanted);
        let exec = order
            .iter()
            .position(|line| line.starts_with("exec ") && *line != "exec --help");
        assert!(at("--version") < at("exec --help"), "{calls}");
        assert!(at("exec --help") < at("login status"), "{calls}");
        assert!(at("login status") < at("debug models"), "{calls}");
        assert!(at("debug models") < exec, "{calls}");
        assert!(
            !calls.lines().any(|line| line == "debug models --bundled"),
            "{calls}"
        );

        // T5: occupied receipt paths refuse before even a version or help probe.
        let original_bytes = fs::read(&dispatch_request.receipt).expect("original receipt");
        let failure = luna::dispatch(&dispatch_request).expect_err("existing receipt");
        assert!(matches!(&failure, LunaError::Refused(_)), "{failure:?}");
        assert_eq!(
            failure.to_string(),
            "receipt path already exists; use a fresh dispatch path"
        );
        assert_eq!(fake.calls(), calls, "no new process may run");
        assert_eq!(
            fs::read(&dispatch_request.receipt).expect("preserved receipt"),
            original_bytes
        );

        for kind in ["dangling-symlink", "directory"] {
            let mut refused_request = dispatch_request.clone();
            refused_request.receipt = root.path().join(format!("existing-{kind}"));
            let missing_target = root.path().join("missing-receipt-target");
            if kind == "directory" {
                fs::create_dir(&refused_request.receipt).expect("existing directory");
            } else {
                std::os::unix::fs::symlink(&missing_target, &refused_request.receipt)
                    .expect("dangling receipt symlink");
            }
            let failure = luna::dispatch(&refused_request).expect_err("occupied path");
            assert!(matches!(&failure, LunaError::Refused(_)), "{failure:?}");
            assert_eq!(
                failure.to_string(),
                "receipt path already exists; use a fresh dispatch path"
            );
            assert_eq!(fake.calls(), calls, "{kind}: no new process may run");
            let metadata =
                fs::symlink_metadata(&refused_request.receipt).expect("occupied path preserved");
            if kind == "directory" {
                assert!(metadata.is_dir());
                assert!(
                    fs::read_dir(&refused_request.receipt)
                        .expect("preserved directory")
                        .next()
                        .is_none()
                );
            } else {
                assert!(metadata.file_type().is_symlink());
                assert_eq!(
                    fs::read_link(&refused_request.receipt).expect("preserved symlink"),
                    missing_target
                );
                assert!(!missing_target.exists());
            }
        }

        // A regular file used as a parent gives an inspection error, not NotFound.
        let mut uninspectable_request = dispatch_request.clone();
        uninspectable_request.receipt = dispatch_request.receipt.join("child.json");
        let failure = luna::dispatch(&uninspectable_request).expect_err("invalid receipt parent");
        assert!(matches!(&failure, LunaError::Refused(_)), "{failure:?}");
        assert!(
            failure
                .to_string()
                .starts_with("cannot inspect receipt path: "),
            "{failure}"
        );
        assert_eq!(
            fake.calls(),
            calls,
            "inspection refusal must run no process"
        );
        assert_eq!(
            fs::read(&dispatch_request.receipt).expect("preserved receipt"),
            original_bytes
        );
    }
}

/// Design point 6: a never-seen release dispatches as a first observation,
/// the next dispatch of the same bytes is not first, and an update is first
/// again.  The observation is cached per digest in `0600` files.
#[test]
fn a_new_release_is_a_first_observation_once_and_an_update_is_first_again() {
    let root = TempDir::new().expect("root");
    let state = root.path().join("state");
    let fake = FakeCodex::release(&root.path().join("codex"), RELEASE);
    let dispatch = |name: &str, fake: &FakeCodex| {
        luna::dispatch(&request(
            root.path(),
            fake,
            shipped_route("codex-luna-max"),
            name,
            &state,
        ))
        .unwrap_or_else(|failure| panic!("{name}: {failure}; calls: {}", fake.calls()))
    };

    let first = dispatch("first.json", &fake);
    assert_eq!(
        first["harness_observed"],
        json!({
            "family": "codex-cli",
            "release": RELEASE,
            "sha256": fake.vendor_digest(),
            "first_observation": true,
        })
    );
    let cache = state
        .join("harness/codex-cli")
        .join(format!("{}.json", fake.vendor_digest()));
    let mode = |path: &Path| fs::metadata(path).expect("mode").permissions().mode() & 0o777;
    assert_eq!(mode(&cache), 0o600);
    assert_eq!(mode(&state.join("harness")), 0o700);
    assert_eq!(mode(&state.join("harness/codex-cli")), 0o700);

    let probes_before = fake
        .calls()
        .lines()
        .filter(|line| line.ends_with("--help"))
        .count();
    let second = dispatch("second.json", &fake);
    assert_eq!(second["harness_observed"]["first_observation"], false);
    assert_eq!(
        second["harness_observed"]["sha256"],
        first["harness_observed"]["sha256"]
    );
    // A cached digest is not probed again.
    assert_eq!(
        fake.calls()
            .lines()
            .filter(|line| line.ends_with("--help"))
            .count(),
        probes_before
    );

    // The CLI updated itself overnight: new bytes, new release, no edit.
    let updated_release = format!("{RELEASE}-next.1");
    let updated = FakeCodex::release(&root.path().join("updated"), &updated_release);
    let third = dispatch("third.json", &updated);
    assert_eq!(third["harness_observed"]["first_observation"], true);
    assert_eq!(third["harness_observed"]["release"], json!(updated_release));
    assert_eq!(third["dispatch"]["cli_version"], json!(updated_release));
}

/// Design point 6: the release string of the fake is the only input; every
/// value below follows it without another edit of this test or the code.
#[test]
fn changing_the_fake_release_string_needs_no_other_edit() {
    for version in [RELEASE, "0.0.1", "12.34.56", "7.0.0-alpha.3"] {
        let (_root, fake, receipt) = dispatch_release(version);
        assert_eq!(receipt["status"], "attested", "{version}");
        assert_eq!(receipt["harness_observed"]["release"], version);
        assert_eq!(receipt["harness_observed"]["first_observation"], true);
        assert_eq!(receipt["harness_observed"]["sha256"], fake.vendor_digest());
        assert_eq!(receipt["dispatch"]["requested_cli_version"], version);
        assert_eq!(receipt["dispatch"]["cli_version"], version);
    }
}

#[test]
fn a_newer_luna_in_the_catalog_dispatches_with_drift_and_no_code_change() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(root.path(), RELEASE);
    let newer = "gpt-99-luna";
    fake.set_catalog(&json!([
        {"slug": "gpt-100-luna", "visibility": "hide", "priority": 0, "upgrade": null},
        {"slug": newer, "visibility": "list", "priority": 1, "upgrade": null},
        {"slug": latest(models::LUNA), "visibility": "list", "priority": 2,
         "upgrade": {"model": newer}},
    ]));
    let receipt = luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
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
        // A stale catalog must not substitute a prior-generation model.
        json!({"models": [
            {"slug": "gpt-5.6-luna", "visibility": "list", "priority": 0, "upgrade": null},
        ]}),
    ] {
        let root = TempDir::new().expect("root");
        let fake = FakeCodex::release(root.path(), RELEASE);
        fake.set_catalog(&catalog);
        let failure = luna::dispatch(&request(
            root.path(),
            &fake,
            shipped_route("codex-luna-max"),
            "receipt.json",
            &root.path().join("state"),
        ))
        .expect_err("an unresolvable latest must refuse");
        assert!(
            failure.to_string().contains("model_unresolved"),
            "{catalog}: {failure}"
        );
        let calls = fake.calls();
        assert!(calls.lines().any(|line| line == "debug models"), "{calls}");
        assert!(
            !calls
                .lines()
                .any(|line| line.starts_with("exec") && line != "exec --help"),
            "{calls}"
        );
        // T2: catalog refusal retains observation and bindings without an exec attempt.
        let receipt = read_only_failure_receipt(&root.path().join("receipt.json"), &failure);
        assert_eq!(receipt["route"]["route_id"], "codex-luna-max");
        assert_eq!(
            receipt["harness_observed"],
            json!({
                "family": "codex-cli",
                "release": RELEASE,
                "sha256": fake.vendor_digest(),
                "first_observation": true,
            })
        );
        assert_eq!(receipt["dispatch"]["model_family"], models::LUNA);
        assert_eq!(receipt["dispatch"]["model"], latest(models::LUNA));
        assert_eq!(receipt["dispatch"]["reasoning_effort"], "max");
        assert_eq!(receipt["dispatch"]["requested_cli_version"], RELEASE);
        assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
        assert!(receipt["dispatch"]["thread_id"].is_null());
        assert!(receipt["bindings"].is_object());
        assert!(receipt["evidence"]["terminal_usage"].is_null());
    }
}

/// Design point 6: a CLI without a required flag is refused before any
/// Worker, login check or catalog read, with the missing flag named.
#[test]
fn a_cli_missing_a_required_flag_refuses_before_spawn_and_names_it() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::install(
        root.path(),
        RELEASE,
        Some(&native_bytes("codex without output schema")),
        &codex_help(&["--output-schema"], &CodexExtras::default()),
    );
    let failure = luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .expect_err("a missing required capability");
    match &failure {
        LunaError::Harness(HarnessError::CapabilityMissing {
            family,
            release,
            missing,
            ..
        }) => {
            assert_eq!(family, "codex-cli");
            assert_eq!(release, RELEASE);
            assert_eq!(missing.len(), 1, "{missing:?}");
            assert!(missing[0].starts_with("exec.output-schema"), "{missing:?}");
        }
        other => panic!("expected a typed missing capability, got {other:?}"),
    }
    let message = failure.to_string();
    assert!(message.contains("harness_capability_missing"), "{message}");
    assert!(message.contains("--output-schema"), "{message}");
    assert!(message.contains("codex exec --help"), "{message}");
    assert!(!fake.ran_beyond_probes(), "{}", fake.calls());
    // T2: a failed harness observation stays unknown, while input bindings survive.
    let receipt = read_only_failure_receipt(&root.path().join("receipt.json"), &failure);
    assert_eq!(receipt["route"]["route_id"], "codex-luna-max");
    assert!(receipt["harness_observed"].is_null());
    assert_eq!(receipt["dispatch"]["model_family"], models::LUNA);
    assert_eq!(receipt["dispatch"]["model"], latest(models::LUNA));
    assert_eq!(receipt["dispatch"]["reasoning_effort"], "max");
    assert!(receipt["dispatch"]["requested_cli_version"].is_null());
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert!(receipt["dispatch"]["thread_id"].is_null());
    assert!(receipt["bindings"].is_object());
    assert!(receipt["evidence"]["terminal_usage"].is_null());
}

/// Design point 6: a script, or nothing, where the native vendor executable
/// belongs is refused before anything runs; so is the launcher script named
/// directly.  A script can stay byte-identical across releases, so its digest
/// would never notice an update.
#[test]
fn a_script_or_a_missing_vendor_is_never_the_observed_executable() {
    for vendor in [Some(&b"#!/bin/sh\nexit 0\n"[..]), None] {
        let root = TempDir::new().expect("root");
        let fake = FakeCodex::install(
            root.path(),
            RELEASE,
            vendor,
            &codex_help(&[], &CodexExtras::default()),
        );
        let failure = luna::dispatch(&request(
            root.path(),
            &fake,
            shipped_route("codex-luna-6-max"),
            "receipt.json",
            &root.path().join("state"),
        ))
        .expect_err("no native executable");
        match &failure {
            LunaError::Harness(error @ HarnessError::ExecutableUnresolved { launcher, .. }) => {
                assert_eq!(error.code(), "harness_executable_unresolved");
                assert_eq!(launcher, &fake.launcher);
            }
            other => panic!("expected an unresolved executable, got {other:?}"),
        }
        assert!(!fake.spawned(), "nothing may run: {}", fake.calls());
        assert!(!root.path().join("state").exists());
    }

    let root = TempDir::new().expect("root");
    let fake = FakeCodex::install(
        root.path(),
        RELEASE,
        Some(b"#!/bin/sh\nexit 0\n"),
        &codex_help(&[], &CodexExtras::default()),
    );
    let error = luna::resolve_codex_executable(&fake.launcher).expect_err("script vendor");
    assert!(error.contains("not a native executable"), "{error}");
    let launcher_digest = digest(&fs::read(fake.launcher.canonicalize().unwrap()).unwrap());
    let error = luna::verify_codex_executable(
        &root
            .path()
            .join("npm/lib/node_modules/@openai/codex/bin/codex.js"),
        &launcher_digest,
    )
    .expect_err("the launcher digest is not an observation");
    assert!(
        matches!(error, LunaError::ExecutableUnresolved { .. }),
        "{error}"
    );
    assert!(!fake.spawned());
}

/// Bytes replaced between the observation and the spawn never run.
#[test]
fn an_update_after_the_observation_refuses_before_the_worker_spawns() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(root.path(), RELEASE);
    let observed = fake.vendor_digest();
    let resolved_model = "gpt-99-luna";
    fake.set_catalog(&json!({"models": [
        {"slug": resolved_model, "visibility": "list", "priority": 0, "upgrade": null},
    ]}));
    fake.update_while_reading_the_catalog();
    let failure = luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .expect_err("bytes changed after the observation");
    match &failure {
        LunaError::ExecutableDigestMismatch {
            executable,
            expected,
            actual,
        } => {
            assert_eq!(expected, &observed);
            assert_eq!(actual, &fake.vendor_digest());
            assert_ne!(expected, actual);
            assert_eq!(executable, &fake.vendor.canonicalize().expect("vendor"));
        }
        other => panic!("expected a typed digest mismatch, got {other:?}"),
    }
    assert!(
        !fake
            .calls()
            .lines()
            .any(|line| line.starts_with("exec ") && line != "exec --help"),
        "{}",
        fake.calls()
    );
    // T2: resolution completed, but the digest refusal still precedes exec.
    let receipt = read_only_failure_receipt(&root.path().join("receipt.json"), &failure);
    assert_eq!(receipt["route"]["route_id"], "codex-luna-max");
    assert_eq!(
        receipt["harness_observed"],
        json!({
            "family": "codex-cli",
            "release": RELEASE,
            "sha256": observed,
            "first_observation": true,
        })
    );
    assert_eq!(receipt["dispatch"]["model_family"], models::LUNA);
    assert_eq!(receipt["dispatch"]["model"], resolved_model);
    assert_eq!(receipt["dispatch"]["reasoning_effort"], "max");
    assert_eq!(receipt["dispatch"]["requested_cli_version"], RELEASE);
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert!(receipt["dispatch"]["thread_id"].is_null());
    assert!(receipt["bindings"].is_object());
    assert!(receipt["evidence"]["terminal_usage"].is_null());
}

/// Design point 6: the rollout must report the release observed at this
/// dispatch, not any fixed one.
#[test]
fn a_rollout_reporting_another_release_refuses() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(root.path(), RELEASE);
    let other = format!("{RELEASE}-other");
    fake.set_rollout_release(&other);
    let failure = luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .expect_err("another release in the rollout");
    let message = failure.to_string();
    assert!(message.contains(&other), "{message}");
    assert!(message.contains("observed at this dispatch"), "{message}");
    // T3: a later attestation failure retains the parsed exec identity and usage.
    let receipt = read_only_failure_receipt(&root.path().join("receipt.json"), &failure);
    assert_eq!(receipt["route"]["route_id"], "codex-luna-max");
    assert_eq!(
        receipt["harness_observed"],
        json!({
            "family": "codex-cli",
            "release": RELEASE,
            "sha256": fake.vendor_digest(),
            "first_observation": true,
        })
    );
    assert_eq!(receipt["dispatch"]["model_family"], models::LUNA);
    assert_eq!(receipt["dispatch"]["model"], latest(models::LUNA));
    assert_eq!(receipt["dispatch"]["reasoning_effort"], "max");
    assert_eq!(receipt["dispatch"]["requested_cli_version"], RELEASE);
    assert_eq!(receipt["dispatch"]["worker_process_launched"], true);
    assert_eq!(receipt["dispatch"]["thread_id"], "t-fake");
    assert!(receipt["bindings"].is_object());
    assert_eq!(
        receipt["evidence"]["terminal_usage"],
        json!({"input_tokens": 1, "output_tokens": 2})
    );
    assert!(
        fake.calls()
            .lines()
            .any(|line| line.starts_with("exec ") && line != "exec --help"),
        "{}",
        fake.calls()
    );
}

/// Design point 6: an optional capability the CLI offers changes the argv;
/// absent, the fallback argv runs.  An offered authority-widening option is
/// reported and never used.
#[test]
fn an_offered_disable_option_narrows_the_argv_and_its_absence_falls_back() {
    let exec_line = |fake: &FakeCodex| {
        fake.calls()
            .lines()
            .find(|line| line.starts_with("exec ") && *line != "exec --help")
            .map(str::to_owned)
            .expect("the Worker ran")
    };

    let root = TempDir::new().expect("root");
    let offered = FakeCodex::install(
        root.path(),
        RELEASE,
        Some(&native_bytes("codex with --disable")),
        &codex_help(
            &[],
            &CodexExtras {
                disable: true,
                features: vec!["apps", "hooks", "image_generation", "plugins", "shell_tool"],
            },
        ),
    );
    let receipt = luna::dispatch(&request(
        root.path(),
        &offered,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .unwrap_or_else(|failure| panic!("{failure}; calls: {}", offered.calls()));
    let line = exec_line(&offered);
    for feature in ["apps", "image_generation", "plugins"] {
        assert!(line.contains(&format!("--disable {feature} ")), "{line}");
    }
    // Only features the family names are turned off; a user hook stays.
    assert!(!line.contains("--disable hooks"), "{line}");
    assert!(!line.contains("--disable shell_tool"), "{line}");
    assert!(!line.contains("dangerously"), "{line}");
    let used = receipt["harness_capabilities"]["optional_used"]
        .as_array()
        .expect("optional capabilities used");
    for id in [
        "exec.disable",
        "disable-feature.apps",
        "disable-feature.plugins",
    ] {
        assert!(used.contains(&json!(id)), "{used:?}");
    }
    assert_eq!(
        receipt["harness_capabilities"]["refused_offered"],
        json!(["--dangerously-bypass-approvals-and-sandbox"])
    );

    // The same features listed without `--disable`: the fallback argv.
    let root = TempDir::new().expect("root");
    let fallback = FakeCodex::install(
        root.path(),
        RELEASE,
        Some(&native_bytes("codex without --disable")),
        &codex_help(
            &[],
            &CodexExtras {
                disable: false,
                features: vec!["apps", "plugins"],
            },
        ),
    );
    let receipt = luna::dispatch(&request(
        root.path(),
        &fallback,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &root.path().join("state"),
    ))
    .unwrap_or_else(|failure| panic!("{failure}; calls: {}", fallback.calls()));
    assert_eq!(receipt["status"], "attested");
    assert!(!exec_line(&fallback).contains("--disable"));
    assert_eq!(receipt["harness_capabilities"]["optional_used"], json!([]));
}

/// A receipt conflict refuses before lifecycle admission, input reads or CLI
/// observation, preserving the existing path instead of replacing its bytes.
#[test]
fn isolated_write_receipt_conflicts_refuse_before_cell_or_cli_effects() {
    use session_command_center_preview::storage::cells::CELL_ANCHOR_DIR;

    for kind in ["file", "directory", "dangling-symlink", "uninspectable"] {
        let root = TempDir::new().expect("root");
        let fake = FakeCodex::release(&root.path().join("codex"), RELEASE);
        let cell = WritableCell::create_bridge_cell(root.path(), "cell").expect("bridge cell");
        let state = root.path().join("state");
        let mut dispatch = request(
            root.path(),
            &fake,
            shipped_route("codex-luna-isolated-write"),
            "unused.json",
            &state,
        );
        dispatch.receipt = cell.scratch().join("receipt.json");
        let original = b"existing receipt bytes";
        let missing_target = root.path().join("missing-target");
        let blocked_parent = cell.scratch().join("blocked-parent");
        match kind {
            "file" => fs::write(&dispatch.receipt, original).expect("occupied file"),
            "directory" => {
                fs::create_dir(&dispatch.receipt).expect("occupied directory");
                fs::write(dispatch.receipt.join("kept"), original).expect("directory content");
            }
            "dangling-symlink" => {
                std::os::unix::fs::symlink(&missing_target, &dispatch.receipt)
                    .expect("dangling symlink");
            }
            "uninspectable" => {
                fs::write(&blocked_parent, original).expect("non-directory parent");
                dispatch.receipt = blocked_parent.join("receipt.json");
                // Receipt inspection must win even over an unreadable input.
                dispatch.packet = root.path().join("missing-packet.json");
            }
            _ => unreachable!(),
        }
        let write = IsolatedWriteRequest {
            dispatch,
            qualification: Some(WriteQualification {
                observed_at: "2026-09-23T18:00:00Z".to_owned(),
                codex_version: RELEASE.to_owned(),
                probe_receipt_sha256: "b".repeat(64),
                exec_permission_selector: luna::exec_permission_selector(PROFILE),
                expected_sandbox_policy: Some(cell.expected_containment()),
            }),
            cell,
            permission_profile: PROFILE.to_owned(),
        };
        assert!(!root.path().join(CELL_ANCHOR_DIR).exists());
        let failure = luna::dispatch_isolated_write(&write).expect_err("receipt refusal");
        let message = failure.to_string();
        if kind == "uninspectable" {
            assert!(
                message.starts_with("cannot inspect receipt path: "),
                "{message}"
            );
            assert_eq!(fs::read(&blocked_parent).unwrap(), original);
        } else {
            assert_eq!(
                message,
                "receipt path already exists; use a fresh dispatch path"
            );
            match kind {
                "file" => assert_eq!(fs::read(&write.dispatch.receipt).unwrap(), original),
                "directory" => {
                    assert!(
                        fs::symlink_metadata(&write.dispatch.receipt)
                            .unwrap()
                            .is_dir()
                    );
                    assert_eq!(
                        fs::read(write.dispatch.receipt.join("kept")).unwrap(),
                        original
                    );
                    assert_eq!(fs::read_dir(&write.dispatch.receipt).unwrap().count(), 1);
                }
                "dangling-symlink" => {
                    assert_eq!(
                        fs::read_link(&write.dispatch.receipt).unwrap(),
                        missing_target
                    );
                    assert!(!missing_target.exists());
                }
                _ => unreachable!(),
            }
        }
        assert!(
            !root.path().join(CELL_ANCHOR_DIR).exists(),
            "{kind}: lifecycle never began"
        );
        assert!(
            !write.cell.build().join("CACHEDIR.TAG").exists(),
            "{kind}: no cache adoption"
        );
        assert!(!state.exists(), "{kind}: no harness observation");
        assert!(
            !fake.spawned(),
            "{kind}: no CLI invocation: {}",
            fake.calls()
        );
        assert!(!fake.sessions.exists(), "{kind}: no provider rollout");
    }
}

/// A write qualification recorded on another release than the observed one
/// is refused after the observation and before login, catalog or Worker; the
/// failure receipt names what was observed.
#[test]
fn an_isolated_write_qualified_on_another_release_refuses_before_any_worker() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(&root.path().join("codex"), RELEASE);
    let cell = WritableCell::create_bridge_cell(root.path(), "cell").expect("bridge cell");
    let mut dispatch = request(
        root.path(),
        &fake,
        shipped_route("codex-luna-isolated-write"),
        "unused.json",
        &root.path().join("state"),
    );
    dispatch.receipt = cell.scratch().join("receipt.json");
    let qualified_on = format!("{RELEASE}-before");
    let write = IsolatedWriteRequest {
        dispatch,
        qualification: Some(WriteQualification {
            observed_at: "2026-09-23T18:00:00Z".to_owned(),
            codex_version: qualified_on.clone(),
            probe_receipt_sha256: "b".repeat(64),
            exec_permission_selector: luna::exec_permission_selector(PROFILE),
            expected_sandbox_policy: Some(cell.expected_containment()),
        }),
        cell,
        permission_profile: PROFILE.to_owned(),
    };
    let failure = luna::dispatch_isolated_write(&write).expect_err("another release");
    let message = failure.to_string();
    assert!(
        message.contains(&qualified_on) && message.contains(&format!("observed {RELEASE}")),
        "{message}"
    );
    assert!(!fake.ran_beyond_probes(), "{}", fake.calls());
    let receipt: Value =
        serde_json::from_slice(&fs::read(&write.dispatch.receipt).expect("failure receipt"))
            .expect("receipt json");
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["route"]["route_id"], "codex-luna-isolated-write");
    assert_eq!(receipt["harness_observed"]["release"], RELEASE);
    assert_eq!(receipt["harness_observed"]["sha256"], fake.vendor_digest());
    assert_eq!(receipt["dispatch"]["requested_cli_version"], RELEASE);
}

#[test]
fn a_route_is_only_run_by_its_own_containment_mode() {
    let root = TempDir::new().expect("root");
    let fake = FakeCodex::release(root.path(), RELEASE);

    // The write route is never run through the read-only path.
    let write = shipped_route("codex-luna-isolated-write");
    let failure = luna::dispatch(&request(
        root.path(),
        &fake,
        write,
        "a.json",
        &root.path().join("state"),
    ))
    .expect_err("mode");
    assert!(
        failure.to_string().contains("exec-json-readonly"),
        "{failure}"
    );
    assert!(!fake.spawned());

    // The reviewer route binds the same family; it is no longer refused for
    // a release it once named.
    let reviewer = shipped_route("codex-luna-6-review-high");
    assert_eq!(reviewer.model, latest(models::LUNA));
    assert_eq!(reviewer.qualified_model, "gpt-6-luna");
    assert_eq!(reviewer.harness.name(), "codex-cli");
}

#[test]
fn the_shipped_luna_routes_bind_the_codex_family_and_keep_old_releases_as_evidence() {
    let manifest = shipped_manifest();
    for route_id in [
        "codex-luna-max",
        "codex-luna-isolated-write",
        "codex-luna-6-max",
        "codex-luna-6-review-high",
    ] {
        let route = LunaRoute::from_manifest(&manifest, route_id).expect("route");
        assert_eq!(route.harness.name(), "codex-cli", "{route_id}");
        assert_eq!(manifest["routes"][route_id]["harnessFamily"], "codex-cli");
        assert!(manifest["routes"][route_id].get("harnessId").is_none());
    }
    // The old release entries stay readable history.
    let evidence = manifest["harnesses"]
        .as_object()
        .expect("release evidence")
        .values()
        .filter(|entry| entry["harness"] == "codex-cli")
        .count();
    assert!(evidence >= 2, "{evidence}");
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

    // A route that still binds a release is refused by the runner.
    let mut pinned = manifest.clone();
    pinned["routes"]["codex-luna-max"]["harnessId"] = json!("codex-cli-0.0.0");
    let error = LunaRoute::from_manifest(&pinned, "codex-luna-max").expect_err("release bound");
    assert!(
        error.to_string().contains("bind a harnessFamily"),
        "{error}"
    );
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

/// The `codex-cli` row of `scalens doctor --json`, and whether the doctor
/// passed as a whole.
fn doctor(root: &Path, launcher: &Path, state: &Path) -> Value {
    let missing = root.join("no-such-cli");
    let output = Command::new(SCALENS)
        .args(["doctor", "--json", "--repository-root"])
        .arg(root)
        .arg("--bridge-state")
        .arg(state)
        .arg("--codex-bin")
        .arg(launcher)
        .arg("--claude-bin")
        .arg(&missing)
        .arg("--opencode-bin")
        .arg(&missing)
        .output()
        .expect("doctor runs");
    let report: Value = serde_json::from_slice(&output.stdout).expect("typed diagnostic report");
    assert!(
        report["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .all(|check| check["name"] != "codex_luna_pin"),
        "the release pin check is gone"
    );
    let line = report["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|check| {
            check["name"] == "harnesses"
                && check["detail"]
                    .as_str()
                    .is_some_and(|detail| detail.starts_with("codex-cli:"))
        })
        .cloned()
        .expect("the codex-cli harnesses line");
    let row = report["harnesses"]["families"]
        .as_array()
        .expect("harness rows")
        .iter()
        .find(|row| row["family"] == "codex-cli")
        .cloned()
        .expect("codex-cli row");
    json!({"check": line, "row": row})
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

/// Design point 5: amber for a release never observed, green once a
/// dispatch recorded it, red for a missing required capability or no native
/// executable.  The doctor never runs a Worker, a login check or a catalog.
#[test]
fn the_doctor_line_is_amber_then_green_and_red_without_running_codex() {
    let host = TempDir::new().expect("host");
    let repository = repository_with(&shipped_manifest());
    let state = host.path().join("state");

    let fake = FakeCodex::release(&host.path().join("codex"), RELEASE);
    let amber = doctor(repository.path(), &fake.launcher, &state);
    assert_eq!(amber["row"]["status"], "amber", "{amber}");
    assert_eq!(amber["row"]["first_observation"], true);
    assert_eq!(amber["row"]["release"], RELEASE);
    assert_eq!(amber["check"]["ok"], true, "{amber}");
    let detail = amber["check"]["detail"].as_str().expect("detail");
    assert!(detail.contains("first observation"), "{detail}");
    assert!(detail.contains(&fake.vendor_digest()), "{detail}");
    // The doctor recorded nothing, so the release is still unobserved.
    assert!(!state.join("harness").exists());
    assert!(!fake.ran_beyond_probes(), "{}", fake.calls());

    let root = TempDir::new().expect("dispatch root");
    luna::dispatch(&request(
        root.path(),
        &fake,
        shipped_route("codex-luna-max"),
        "receipt.json",
        &state,
    ))
    .unwrap_or_else(|failure| panic!("{failure}; calls: {}", fake.calls()));
    let green = doctor(repository.path(), &fake.launcher, &state);
    assert_eq!(green["row"]["status"], "green", "{green}");
    assert_eq!(green["row"]["first_observation"], false);
    assert_eq!(green["row"]["cached"], true);
    let first_observed_at = green["row"]["first_observed_at"]
        .as_str()
        .expect("the dispatch recorded when it first observed the release");
    let detail = green["check"]["detail"].as_str().expect("detail");
    assert!(
        detail.contains(&format!("first observed {first_observed_at}")),
        "{detail}"
    );
    assert_eq!(amber["row"]["first_observed_at"], Value::Null);

    let lacking = FakeCodex::install(
        &host.path().join("lacking"),
        RELEASE,
        Some(&native_bytes("codex without --ignore-rules")),
        &codex_help(&["--ignore-rules"], &CodexExtras::default()),
    );
    let red = doctor(repository.path(), &lacking.launcher, &state);
    assert_eq!(red["row"]["status"], "red", "{red}");
    assert_eq!(red["check"]["ok"], false);
    let detail = red["check"]["detail"].as_str().expect("detail");
    assert!(
        detail.contains("missing required: exec.ignore-rules"),
        "{detail}"
    );
    assert!(!lacking.ran_beyond_probes(), "{}", lacking.calls());

    let missing = FakeCodex::install(
        &host.path().join("missing"),
        RELEASE,
        None,
        &codex_help(&[], &CodexExtras::default()),
    );
    let red = doctor(repository.path(), &missing.launcher, &state);
    assert_eq!(red["row"]["status"], "red");
    assert_eq!(red["row"]["error"]["code"], "harness_executable_unresolved");
    assert!(!missing.spawned(), "{}", missing.calls());
}

/// `scalens models status` reads the catalog of the observed Codex CLI only:
/// the registry latest listed on top is current, a newer listed Luna is drift
/// that `models sync` would patch, an updated CLI is read with no edit, and a
/// CLI that lacks a required capability is never asked for its catalog.
#[test]
fn models_status_reads_only_the_catalog_of_an_observed_codex() {
    let host = TempDir::new().expect("host");
    let fake = FakeCodex::release(&host.path().join("codex"), RELEASE);
    let repository = repository_with(&shipped_manifest());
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
            .all(|line| (!line.starts_with("exec") || line == "exec --help")
                && line != "debug models"
                && line != "login status"),
        "{calls}"
    );
    assert!(
        !state.join("harness").exists(),
        "a status report records nothing"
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

    // An updated CLI is simply observed and read: nothing to migrate.
    let updated = FakeCodex::release(&host.path().join("updated"), &format!("{RELEASE}-next"));
    let report = run("status", &updated.launcher);
    assert_eq!(family(&report, models::LUNA)["host"]["status"], "resolved");

    // A CLI without a required capability is reported, its catalog unread.
    let lacking = FakeCodex::install(
        &host.path().join("lacking"),
        RELEASE,
        Some(&native_bytes("codex without --json")),
        &codex_help(&["--json"], &CodexExtras::default()),
    );
    let report = run("status", &lacking.launcher);
    let luna = family(&report, models::LUNA);
    assert_eq!(luna["host"]["status"], "unavailable", "{luna}");
    assert!(!lacking.ran_beyond_probes(), "{}", lacking.calls());
}

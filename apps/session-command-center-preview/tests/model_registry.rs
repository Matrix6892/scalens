//! Latest by default: `modelFamilies` in the shipped manifest is the one place
//! a model release is recorded.
//!
//! Nothing here reaches a provider.  A controlled provider runs through the
//! real execution application, the CLI reads fixture job records, and every
//! assertion about "the current model" reads [`models::latest`], so moving a
//! family's `latest` edits no test.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::rc::Rc;

use serde_json::{Map, Value, json};
use session_command_center_preview::brief;
use session_command_center_preview::harness::Seal;
use session_command_center_preview::models::{self, Registry, latest};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{
    ExecutionProvider, ExecutionService, MODEL_DRIFT_EVENTS,
};
use session_command_center_preview::opus::profile::ProfileStore;
use session_command_center_preview::profiles;
use session_command_center_preview::worker::luna::LunaRoute;
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
/// A same-family Opus newer than any registry entry.
const NEWER_OPUS: &str = "claude-opus-99-9";

fn shipped_manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/scalens/assets/capability-profiles.json")
}

fn shipped_manifest() -> Value {
    serde_json::from_slice(&fs::read(shipped_manifest_path()).expect("shipped manifest"))
        .expect("shipped manifest is JSON")
}

fn scalens(args: &[&str]) -> Output {
    Command::new(SCALENS)
        .args(args)
        .output()
        .expect("run scalens")
}

fn text(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

// ---------------------------------------------------------------------------
// The bridge: a controlled provider through the real execution application
// ---------------------------------------------------------------------------

struct Controlled {
    calls: Rc<Cell<u32>>,
    /// The exact models the provider reports; `None` echoes the request.
    observed: Option<Vec<String>>,
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        let window = UsageWindow {
            utilization: 12.5,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "2.1.280 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: models::OPUS.into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: chrono::Utc::now().to_rfc3339(),
                source: "controlled-test-provider".into(),
                billing_mode: "claude.ai_subscription".into(),
                subscription_type: "max".into(),
                subscription_confirmed: true,
                five_hour: window.clone(),
                seven_day: window,
                seven_day_opus: None,
                seven_day_models: Default::default(),
                extra_usage: ExtraUsage {
                    enabled: false,
                    utilization: None,
                    monthly_limit: None,
                    used_credits: None,
                },
                maximum_relevant_utilization: 12.5,
            },
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        Ok(ClaudeResponse {
            result: "Controlled delivery.".into(),
            session_id: request.session_id.clone(),
            actual_models: self
                .observed
                .clone()
                .unwrap_or_else(|| vec![request.model.clone()]),
            model_usage: Map::new(),
            duration_ms: Some(1200.0),
            duration_api_ms: Some(900.0),
            total_cost_usd_estimate: Some(0.12),
            usage: json!({"input_tokens": 41, "output_tokens": 19})
                .as_object()
                .cloned()
                .unwrap_or_default(),
            subscription_usage: preflight.subscription_usage.clone(),
            subagent_count: 0,
            max_concurrent_subagents: 0,
            permission_denial_count: 0,
        })
    }
}

fn state_dir() -> TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir")
}

/// Run one delegation; `model` is the wire argument, omitted when `None`.
fn execute(
    state: &Path,
    model: Option<&str>,
    observed: Option<&[&str]>,
    calls: &Rc<Cell<u32>>,
) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
        observed: observed.map(|models| models.iter().map(|m| (*m).to_owned()).collect()),
    };
    let mut arguments = json!({"task": "Summarize the controlled fixture."});
    if let Some(model) = model {
        arguments["model"] = json!(model);
    }
    ExecutionService::with_provider(store, provider).execute(arguments.as_object().expect("object"))
}

fn drift_events(state: &Path) -> Vec<Value> {
    fs::read_to_string(state.join(MODEL_DRIFT_EVENTS))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("drift event"))
        .collect()
}

#[test]
fn a_default_request_accepts_a_newer_opus_records_it_and_reports_drift() {
    let state = state_dir();
    let calls = Rc::new(Cell::new(0));
    let result = execute(state.path(), None, Some(&[NEWER_OPUS]), &calls)
        .expect("a newer same-family model never fails the call");
    assert_eq!(calls.get(), 2, "one preflight and one call");
    assert_eq!(result["requested_model"], models::OPUS);
    assert_eq!(result["actual_models"], json!([NEWER_OPUS]));
    let drift = json!({
        "family": models::OPUS,
        "registry_latest": latest(models::OPUS),
        "observed": NEWER_OPUS,
    });
    assert_eq!(result["model_drift"], drift);
    assert_eq!(result["model_drift_recorded"], true);

    let events = drift_events(state.path());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event"], "model_drift");
    assert_eq!(events[0]["drift"], drift);
    assert_eq!(events[0]["delegation_id"], result["delegation_id"]);
}

#[test]
fn the_registry_latest_or_an_exact_request_reports_no_drift() {
    let calls = Rc::new(Cell::new(0));
    for (model, observed) in [
        (None, latest(models::OPUS)),
        (Some(models::OPUS), latest(models::OPUS)),
        (Some(latest(models::OPUS)), latest(models::OPUS)),
        (Some(models::FABLE), latest(models::FABLE)),
    ] {
        let state = state_dir();
        let result = execute(state.path(), model, Some(&[observed]), &calls)
            .unwrap_or_else(|error| panic!("{model:?}: {error:?}"));
        assert_eq!(result["model_drift"], Value::Null, "{model:?}");
        assert_eq!(result["model_drift_recorded"], Value::Null, "{model:?}");
        assert_eq!(result["requested_model"], model.unwrap_or(models::OPUS));
        assert!(drift_events(state.path()).is_empty());
    }
}

#[test]
fn a_retired_or_foreign_model_is_refused_before_any_provider_operation() {
    let calls = Rc::new(Cell::new(0));
    for model in [
        "claude-opus-5",
        latest(models::LUNA),
        latest(models::ASTRA),
        "claude-sonnet-5",
        "claude-opus",
        "sonnet",
    ] {
        let state = state_dir();
        let error = execute(state.path(), Some(model), None, &calls).expect_err(model);
        assert_eq!(error.code, "model_not_allowed", "{model}");
    }
    assert_eq!(calls.get(), 0, "nothing reached the provider");
    let retired = execute(state_dir().path(), Some("claude-opus-5"), None, &calls)
        .expect_err("retired Opus 5");
    assert!(retired.message.contains("opus_5_is_replaced_by_opus_5_5"));
}

// ---------------------------------------------------------------------------
// The validator
// ---------------------------------------------------------------------------

fn refused(edit: impl FnOnce(&mut Value)) -> String {
    let mut manifest = shipped_manifest();
    edit(&mut manifest);
    profiles::validate_document(&manifest)
        .expect_err("the validator must refuse")
        .to_string()
}

#[test]
fn the_validator_binds_every_target_to_its_family() {
    profiles::validate_document(&shipped_manifest()).expect("shipped manifest");

    let error = refused(|manifest| {
        manifest["modelTargets"]["anthropic-opus-5-high"]["model"] = json!(latest(models::FABLE));
    });
    assert!(
        error.contains("model target anthropic-opus-5-high model")
            && error.contains("does not match family opus"),
        "{error}"
    );
    let error = refused(|manifest| {
        manifest["modelTargets"]["openai-luna-6-high"]["model"] = json!("gpt-6-luna-preview");
    });
    assert!(error.contains("does not match family luna"), "{error}");
    // A target no route or policy names is still bound to a family.
    let extra = |target: Value| {
        move |manifest: &mut Value| manifest["modelTargets"]["extra-target"] = target
    };
    let error = refused(extra(json!({
        "provider": "anthropic", "family": "sonnet", "model": "claude-sonnet-5", "reasoning": "high",
    })));
    assert!(
        error.contains("model target extra-target names unknown family sonnet"),
        "{error}"
    );
    let error = refused(extra(json!({
        "provider": "opencode-go", "family": models::LUNA, "model": latest(models::LUNA), "reasoning": "max",
    })));
    assert!(
        error.contains("provider differs from family luna"),
        "{error}"
    );
    let error = refused(extra(json!({
        "provider": "anthropic", "model": latest(models::OPUS), "reasoning": "high",
    })));
    assert!(error.contains("family"), "{error}");
    // A policy target moved to another family is refused by its policy slot.
    let error = refused(|manifest| {
        manifest["modelTargets"]["anthropic-opus-5-high"]["family"] = json!(models::FABLE);
    });
    assert!(error.contains("model family"), "{error}");
    let error = refused(|manifest| {
        manifest["modelFamilies"]
            .as_object_mut()
            .expect("families")
            .remove(models::MUSE);
    });
    assert!(
        error.contains("modelFamilies must declare the code family muse"),
        "{error}"
    );
    // The registry itself: a retired or foreign latest, an unanchored pattern.
    for edit in [
        json!({"latest": "claude-opus-5"}),
        json!({"latest": latest(models::FABLE)}),
        json!({"idPattern": "claude-opus-.*"}),
    ] {
        let error = refused(|manifest| {
            for (key, value) in edit.as_object().expect("edit") {
                manifest["modelFamilies"][models::OPUS][key] = value.clone();
            }
        });
        assert!(
            error.contains("model registry is invalid"),
            "{edit}: {error}"
        );
    }

    // A target may keep an older qualified model of its family.
    let mut older = shipped_manifest();
    older["modelTargets"]["openai-luna-6-high"]["model"] = json!("gpt-5.6-luna");
    profiles::validate_document(&older).expect("an older qualified model is evidence");
}

// ---------------------------------------------------------------------------
// scalens models status / sync, and the doctor line
// ---------------------------------------------------------------------------

/// A completed bridge job record that observed `models`.
fn write_job(state: &Path, id: &str, arguments: Value, models: &[&str], finished_at: &str) {
    let jobs = state.join("jobs");
    fs::create_dir_all(&jobs).expect("jobs directory");
    let record = json!({
        "schema": 1,
        "job_id": id,
        "request_digest": "fixture-digest",
        "status": "completed",
        "created_at": "2026-09-23T09:00:00Z",
        "started_at": "2026-09-23T09:00:01Z",
        "finished_at": finished_at,
        "arguments": arguments,
        "result": {"ok": true, "actual_models": models},
    });
    fs::write(
        jobs.join(format!("{id}.json")),
        serde_json::to_vec(&record).expect("record"),
    )
    .expect("job record");
}

/// A bridge state whose newest alias-resolved Opus job observed [`NEWER_OPUS`],
/// beside turns that were pinned beforehand and therefore say nothing about
/// what the alias means today.
fn drifted_state() -> TempDir {
    let state = tempfile::tempdir().expect("state");
    write_job(
        state.path(),
        "00000000-0000-4000-8000-00000000000a",
        json!({"task": "old"}),
        &[latest(models::OPUS)],
        "2026-09-23T10:00:00Z",
    );
    write_job(
        state.path(),
        "00000000-0000-4000-8000-00000000000b",
        json!({"task": "new", "model": models::OPUS}),
        &[NEWER_OPUS],
        "2026-09-23T11:00:00Z",
    );
    write_job(
        state.path(),
        "00000000-0000-4000-8000-00000000000c",
        json!({"task": "exact", "model": "claude-opus-98-0"}),
        &["claude-opus-98-0"],
        "2026-09-23T12:00:00Z",
    );
    write_job(
        state.path(),
        "00000000-0000-4000-8000-00000000000d",
        json!({"task": "revision", "session_id": "00000000-0000-4000-8000-000000000001"}),
        &["claude-opus-97-0"],
        "2026-09-23T13:00:00Z",
    );
    state
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .map(|entry| entry.expect("entry"))
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| {
            (
                entry.path().to_path_buf(),
                fs::read(entry.path()).expect("bytes"),
            )
        })
        .collect()
}

/// `models status|sync` on `manifest` and `state`, with host CLIs that do not
/// exist, so no host catalog is read.
fn models_cli(action: &[&str], manifest: &Path, state: &Path) -> Output {
    let missing = state.join("no-such-cli");
    let mut args = vec!["models"];
    args.extend_from_slice(action);
    args.extend([
        "--manifest",
        text(manifest),
        "--bridge-state",
        text(state),
        "--codex-bin",
        text(&missing),
        "--opencode-bin",
        text(&missing),
    ]);
    scalens(&args)
}

#[test]
fn models_status_on_fixtures_prints_drift_without_any_provider_call() {
    let state = drifted_state();
    let before = tree(state.path());
    let output = models_cli(&["status"], &shipped_manifest_path(), state.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8(output.stdout).expect("text");
    assert!(
        printed.starts_with("scalens models status: drift (no provider calls)"),
        "{printed}"
    );
    assert!(
        printed.contains(&format!(
            "  opus: registry {}; host not_applicable",
            latest(models::OPUS)
        )),
        "{printed}"
    );
    assert!(
        printed.contains(&format!(
            "observed {NEWER_OPUS} at 2026-09-23T11:00:00Z; drift"
        )),
        "{printed}"
    );
    assert!(
        printed.contains(&format!(
            "    drift: bridge job 00000000-0000-4000-8000-00000000000b names {NEWER_OPUS}, registry {}",
            latest(models::OPUS)
        )),
        "{printed}"
    );
    assert!(printed.contains("Nothing to migrate."), "{printed}");
    // Pinned turns never count as alias observations.
    assert!(!printed.contains("claude-opus-98-0") && !printed.contains("claude-opus-97-0"));

    let output = models_cli(
        &["status", "--json"],
        &shipped_manifest_path(),
        state.path(),
    );
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["status"], "drift");
    assert_eq!(report["provider_calls"], 0);
    let family = |name: &str| {
        report["families"]
            .as_array()
            .expect("families")
            .iter()
            .find(|family| family["family"] == name)
            .cloned()
            .expect(name)
    };
    let opus = family(models::OPUS);
    assert_eq!(opus["registry_latest"], latest(models::OPUS));
    assert_eq!(opus["observed"]["model"], NEWER_OPUS);
    assert_eq!(opus["drift"][0]["observed"], NEWER_OPUS);
    let luna = family(models::LUNA);
    assert_eq!(luna["registry_latest"], latest(models::LUNA));
    assert_eq!(luna["host"]["status"], "unavailable");
    assert_eq!(luna["status"], "current");
    let neon = family("neon");
    assert_eq!(neon["resolver"], "registry");
    assert_eq!(neon["registry_latest"], latest("neon"));
    assert_eq!(neon["host"]["status"], "not_applicable");
    assert_eq!(neon["status"], "current");
    let shipped: Value = serde_json::from_str(
        &std::fs::read_to_string(shipped_manifest_path()).expect("shipped manifest"),
    )
    .expect("manifest json");
    assert_eq!(
        report["families"].as_array().expect("families").len(),
        shipped["modelFamilies"]
            .as_object()
            .expect("modelFamilies")
            .len()
    );

    // Read-only: the bridge state is byte-identical afterwards.
    assert_eq!(tree(state.path()), before);

    // Without observations nothing drifts.
    let empty = tempfile::tempdir().expect("empty state");
    let output = models_cli(
        &["status", "--json"],
        &shipped_manifest_path(),
        empty.path(),
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["status"], "current");
}

/// A Git checkout holding a copy of the shipped manifest.
fn checkout() -> (TempDir, PathBuf) {
    let root = tempfile::tempdir().expect("checkout");
    let status = Command::new("git")
        .args(["init", "-q", "--template="])
        .arg(root.path())
        .status()
        .expect("git init");
    assert!(status.success());
    let manifest = root.path().join("capability-profiles.json");
    fs::copy(shipped_manifest_path(), &manifest).expect("manifest copy");
    (root, manifest)
}

#[test]
fn models_sync_prints_the_patch_and_apply_moves_only_latest() {
    let state = drifted_state();
    let (_root, manifest) = checkout();
    let original = fs::read_to_string(&manifest).expect("manifest");
    let expected_patch = json!([{
        "op": "replace",
        "path": "/modelFamilies/opus/latest",
        "value": NEWER_OPUS,
        "previous": latest(models::OPUS),
    }]);

    let output = models_cli(&["sync"], &manifest, state.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(printed["applied"], false);
    assert_eq!(printed["patch"], expected_patch);
    assert_eq!(fs::read_to_string(&manifest).expect("manifest"), original);

    let output = models_cli(&["sync", "--apply"], &manifest, state.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(printed["applied"], true);
    let written = fs::read_to_string(&manifest).expect("manifest");
    let changed = original
        .lines()
        .zip(written.lines())
        .filter(|(before, after)| before != after)
        .collect::<Vec<_>>();
    assert_eq!(original.lines().count(), written.lines().count());
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].1.contains(NEWER_OPUS));
    let moved: Value = serde_json::from_str(&written).expect("json");
    profiles::validate_document(&moved).expect("the synced manifest validates");
    assert_eq!(moved["modelFamilies"]["opus"]["latest"], NEWER_OPUS);

    // Synced: a second sync has nothing left to patch.
    let output = models_cli(&["sync"], &manifest, state.path());
    let printed: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(printed["patch"], json!([]));
}

#[test]
fn models_sync_apply_refuses_outside_a_regular_file_in_a_git_checkout() {
    let state = drifted_state();
    // Not a Git checkout.
    let plain = tempfile::tempdir().expect("plain");
    let manifest = plain.path().join("capability-profiles.json");
    fs::copy(shipped_manifest_path(), &manifest).expect("manifest copy");
    let before = fs::read(&manifest).expect("bytes");
    let output = models_cli(&["sync", "--apply"], &manifest, state.path());
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not inside a Git checkout"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&manifest).expect("bytes"), before);

    // A symbolic link, even inside a checkout.
    let (root, real) = checkout();
    let link = root.path().join("linked.json");
    std::os::unix::fs::symlink(&real, &link).expect("link");
    let before = fs::read(&real).expect("bytes");
    let output = models_cli(&["sync", "--apply"], &link, state.path());
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not a regular file"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&real).expect("bytes"), before);

    // --apply belongs to sync only, and sync names its manifest.
    let output = scalens(&["models", "status", "--apply"]);
    assert!(!output.status.success());
    let output = scalens(&["models", "sync", "--bridge-state", text(state.path())]);
    assert!(!output.status.success());
}

#[test]
fn the_doctor_line_turns_amber_on_drift_without_running_host_clis() {
    let host = tempfile::tempdir().expect("isolated doctor home");
    let unavailable = host.path().join("missing-cli");
    let doctor = |state: &Path| {
        // Model reporting must survive unavailable harnesses. Keep quota reads
        // and CLI observations independent of the developer's installed tools.
        let output = Command::new(SCALENS)
            .env("HOME", host.path())
            .args([
                "doctor",
                "--json",
                "--repository-root",
                text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")),
                "--bridge-state",
                text(state),
                "--claude-bin",
                text(&unavailable),
                "--codex-bin",
                text(&unavailable),
                "--opencode-bin",
                text(&unavailable),
            ])
            .output()
            .expect("run doctor with unavailable harnesses");
        assert_eq!(output.status.code(), Some(2));
        let report: Value = serde_json::from_slice(&output.stdout).expect("doctor json");
        assert_eq!(report["harnesses"]["status"], "red", "{report}");
        report["models"].clone()
    };
    let state = drifted_state();
    let line = doctor(state.path());
    assert_eq!(line["status"], "amber", "{line}");
    assert!(
        line["detail"].as_str().expect("detail").contains(&format!(
            "opus registry {}, observed {NEWER_OPUS}",
            latest(models::OPUS)
        )),
        "{line}"
    );
    let empty = tempfile::tempdir().expect("empty");
    assert_eq!(doctor(empty.path())["status"], "green");
    assert_eq!(fs::read_dir(host.path()).unwrap().count(), 0);
}

// ---------------------------------------------------------------------------
// The proof: moving every `latest` needs no other edit
// ---------------------------------------------------------------------------

/// A newer exact ID of every family, in the family's own shape.
const MOVED: [(&str, &str); 7] = [
    (models::OPUS, "claude-opus-99-9"),
    (models::FABLE, "claude-fable-99-9"),
    (models::ASTRA, "gpt-99-astra"),
    (models::LUNA, "gpt-99-luna"),
    (models::DEEPSEEK_FLASH, "deepseek-v99-flash"),
    (models::GLM_FLASH, "glm-99-flash"),
    (models::MUSE, "muse-spark-99-contributor-free"),
];

/// What a dispatch observed for `family`.
fn observed(family: &str) -> Seal {
    Seal {
        family: family.to_owned(),
        release: "7.7.7".to_owned(),
        sha256: "f".repeat(64),
    }
}

#[test]
fn moving_every_family_latest_needs_no_other_edit() {
    let shipped = shipped_manifest();
    let mut moved = shipped.clone();
    for (family, id) in MOVED {
        moved["modelFamilies"][family]["latest"] = json!(id);
    }
    // Only `latest` changed: no target, route, policy or code constant.
    let mut unchanged = moved.clone();
    for family in models::CODE_FAMILIES {
        unchanged["modelFamilies"][family]["latest"] =
            shipped["modelFamilies"][family]["latest"].clone();
    }
    assert_eq!(unchanged, shipped);

    profiles::validate_document(&moved).expect("a moved registry validates unchanged");
    let registry = Registry::from_manifest(&moved).expect("moved registry");
    for (family, id) in MOVED {
        assert_eq!(registry.latest(family), Some(id), "{family}");
        assert_eq!(registry.family_of(id), Some(family), "{family}");
        // The shipped latest stays an accepted older member of its family.
        assert!(registry.accepts(family, latest(family)), "{family}");
    }

    // Prepared delegations bind the moved latest of their route's family.
    for route in ["claude-code-opus-high", "claude-code-opus-xhigh"] {
        let identity = brief::route_identity(&moved, route, &observed("claude-code")).expect(route);
        assert_eq!(identity.model, "claude-opus-99-9", "{route}");
    }
    let identity = brief::route_identity(&moved, "codex-luna-max", &observed("codex-cli"))
        .expect("Luna route");
    assert_eq!(identity.model, "gpt-99-luna");
    // The Luna runner starts from the moved latest; the qualified ID stays.
    for route in ["codex-luna-max", "codex-luna-6-max"] {
        let luna = LunaRoute::from_manifest(&moved, route).expect(route);
        assert_eq!(luna.model, "gpt-99-luna", "{route}");
        assert_eq!(
            luna.qualified_model,
            shipped["modelTargets"][shipped["routes"][route]["modelTargetId"]
                .as_str()
                .expect("target id")]["model"],
            "{route}"
        );
    }

    // The CLI validates and reports the moved file, with no other edit.
    let root = tempfile::tempdir().expect("root");
    let path = root.path().join("capability-profiles.json");
    fs::write(&path, serde_json::to_vec_pretty(&moved).expect("json")).expect("moved manifest");
    let output = scalens(&["profiles", "validate", "--manifest", text(&path)]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = models_cli(&["status", "--json"], &path, root.path());
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    for (family, id) in MOVED {
        let entry = report["families"]
            .as_array()
            .expect("families")
            .iter()
            .find(|entry| entry["family"] == family)
            .cloned()
            .expect(family);
        assert_eq!(entry["registry_latest"], id, "{family}");
    }
}

#[test]
fn native_catalog_cannot_downgrade_a_newly_registered_sol() {
    let family = session_command_center_preview::models::registry()
        .family("sol")
        .unwrap();
    let catalog = |slug: &str| serde_json::json!({"models":[{"slug":slug,"visibility":"list","upgrade":null,"priority":1}]});
    let stale = "gpt-0-sol";
    assert!(family.resolve_codex_catalog(&catalog(stale)).is_err());
    assert_eq!(
        family
            .resolve_codex_catalog(&catalog(family.latest()))
            .unwrap(),
        family.latest()
    );
    assert!(
        family
            .resolve_codex_catalog(&catalog("gpt-999-sol"))
            .is_ok()
    );
}

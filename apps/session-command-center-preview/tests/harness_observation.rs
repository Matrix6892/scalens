//! The observed-harness model across Claude Code and OpenCode, the read-only
//! `scalens harness status` report, the doctor lines, the validator and the
//! experience row.
//!
//! Every CLI here is a native fake compiled at test time (see
//! `fixtures/fake_harness.rs`): it answers `--version` and the help probes and
//! logs every call.  Nothing reaches a provider, a credential or the network.

#[path = "fixtures/fake_harness.rs"]
mod fake_harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use fake_harness::{
    ClaudeExtras, CodexExtras, NativeCli, OpenCodeExtras, claude_responses, claude_version,
    codex_help, opencode_responses,
};
use serde_json::{Value, json};
use session_command_center_preview::harness::{self, HarnessError, Observation, Recording};
use session_command_center_preview::learning::LearningCycle;
use session_command_center_preview::opus::claude::{
    ClaudeRequest, DEFAULT_MODEL_FAMILY, build_claude_args, build_observed_claude_args,
    preflight_observed,
};
use session_command_center_preview::opus::policy::{
    ClaudeWorkflow, EffortLevel, FanoutMode, FilesystemAccess,
};
use session_command_center_preview::profiles;
use session_command_center_preview::worker::opencode::{
    OpenCodeError, build_command, build_observed_command,
};
use tempfile::TempDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
/// The only release strings of this file.
const CLAUDE_RELEASE: &str = "4.5.6";
const CODEX_RELEASE: &str = "3.4.5";
const OPENCODE_RELEASE: &str = "5.6.7";

fn shipped_manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/scalens/assets/capability-profiles.json")
}

fn shipped_manifest() -> Value {
    serde_json::from_slice(&fs::read(shipped_manifest_path()).expect("shipped manifest"))
        .expect("shipped manifest is JSON")
}

fn claude(dir: &Path, name: &str, omit: &[&str], extras: ClaudeExtras) -> NativeCli {
    NativeCli::build(
        dir,
        name,
        &claude_version(CLAUDE_RELEASE),
        &claude_responses(omit, extras),
    )
}

fn codex(dir: &Path, name: &str) -> NativeCli {
    NativeCli::build(
        dir,
        name,
        &format!("codex-cli {CODEX_RELEASE}"),
        &codex_help(&[], &CodexExtras::default()),
    )
}

fn opencode(dir: &Path, name: &str, extras: OpenCodeExtras) -> NativeCli {
    NativeCli::build(
        dir,
        name,
        OPENCODE_RELEASE,
        &opencode_responses(extras, "opencode-go/fixture-model\n"),
    )
}

fn observe(family: &str, launcher: &Path, state: &Path) -> Observation {
    harness::shipped()
        .require(family)
        .expect("shipped family")
        .observe(launcher, state, Recording::ReadOnly)
        .unwrap_or_else(|error| panic!("{family}: {error}"))
}

fn request() -> ClaudeRequest {
    ClaudeRequest {
        model: DEFAULT_MODEL_FAMILY.into(),
        prompt: "Review the supplied project.".to_owned(),
        cwd: "/bridge/worktree".to_owned(),
        session_id: "00000000-0000-4000-8000-000000000001".to_owned(),
        resume_session: false,
        effort: EffortLevel::High,
        filesystem_access: FilesystemAccess::IsolatedWorktree,
        workflow: ClaudeWorkflow::Verify,
        fanout: FanoutMode::None,
        web_enabled: false,
        timeout_seconds: 600,
        worktree_root: Some("/bridge/worktree".to_owned()),
        source_root: Some("/source/repository".to_owned()),
        git_common_dir: Some("/source/repository/.git".to_owned()),
        heavy_execution: false,
        protected_paths: Vec::new(),
        prepared_writable_paths: None,
        execution_policy: None,
        read_denied_paths: Vec::new(),
    }
}

// ------------------------------------------------------------- Claude Code --

/// Design point 6: a Claude Code without a required option is refused by the
/// preflight before any credential, usage or task command, naming the option.
#[test]
fn claude_preflight_refuses_a_missing_required_option_before_auth() {
    let dir = TempDir::new().expect("dir");
    let fake = claude(
        dir.path(),
        "claude",
        &["--safe-mode"],
        ClaudeExtras::default(),
    );
    let error = preflight_observed(&fake.path, &dir.path().join("state"), Recording::Record)
        .expect_err("missing --safe-mode");
    assert_eq!(error.code, "harness_capability_missing");
    assert!(
        error
            .message
            .contains("safe-mode (--safe-mode in `claude --help`)"),
        "{}",
        error.message
    );
    assert!(fake.received("--version"));
    assert!(fake.received("--help"));
    assert!(
        !fake
            .calls()
            .lines()
            .any(|line| line.starts_with("auth status") && line != "auth status --help"),
        "{}",
        fake.calls()
    );
}

/// Design point 6: a script entry point is never observed, so it never runs.
#[test]
fn a_script_claude_entry_point_is_refused_without_running_it() {
    let dir = TempDir::new().expect("dir");
    let marker = dir.path().join("ran");
    let script = fake_harness::script(
        dir.path(),
        "claude",
        &format!(
            "touch '{}'\necho '{CLAUDE_RELEASE} (Claude Code)'",
            marker.display()
        ),
    );
    let error = preflight_observed(&script, &dir.path().join("state"), Recording::Record)
        .expect_err("a script");
    assert_eq!(error.code, "harness_executable_unresolved");
    assert!(
        error.message.contains("not a native executable"),
        "{}",
        error.message
    );
    assert!(!marker.exists(), "the script ran");
    assert!(!dir.path().join("state").exists());
}

/// A symbolic link entry point, as the installer creates, is observed as the
/// native executable it resolves to; that path is what later runs.
#[test]
fn a_linked_claude_entry_point_is_observed_as_its_native_executable() {
    let dir = TempDir::new().expect("dir");
    let fake = claude(
        &dir.path().join("versions"),
        "claude-native",
        &[],
        ClaudeExtras { optional: true },
    );
    let link = dir.path().join("claude");
    std::os::unix::fs::symlink(&fake.path, &link).expect("entry point link");
    let observation = observe("claude-code", &link, &dir.path().join("state"));
    assert_eq!(observation.launcher, link);
    assert_eq!(
        observation.executable,
        fake.path.canonicalize().expect("native")
    );
    assert_eq!(observation.release, CLAUDE_RELEASE);
    assert_eq!(observation.version_output, claude_version(CLAUDE_RELEASE));
    assert!(observation.first_observation);
    assert!(observation.required_missing.is_empty());
    assert_eq!(
        observation.optional_present,
        [
            "exclude-dynamic-system-prompt-sections",
            "permission-prompts-none"
        ]
    );
}

/// Design point 4: an optional option the binary offers joins the argv;
/// without it the fallback argv is used.  Offered authority-widening options
/// are reported and never used.
#[test]
fn claude_optional_options_join_the_argv_only_when_offered() {
    let dir = TempDir::new().expect("dir");
    let state = dir.path().join("state");
    let request = request();

    let offering = claude(
        dir.path(),
        "claude-offering",
        &[],
        ClaudeExtras { optional: true },
    );
    let observation = observe("claude-code", &offering.path, &state);
    let args = build_observed_claude_args(&request, None, Some(&observation));
    let dont_ask = args
        .iter()
        .position(|arg| arg == "dontAsk")
        .expect("dontAsk");
    assert_eq!(
        args[dont_ask + 1..dont_ask + 3],
        ["--permission-prompts", "none"]
    );
    assert!(args.contains(&"--exclude-dynamic-system-prompt-sections".to_owned()));
    let mut without = args.clone();
    without.retain(|arg| {
        !matches!(
            arg.as_str(),
            "--permission-prompts" | "none" | "--exclude-dynamic-system-prompt-sections"
        )
    });
    assert_eq!(without, build_claude_args(&request, None));
    assert_eq!(
        observation.refused_offered,
        ["--dangerously-skip-permissions", "--fallback-model"]
    );

    let plain = claude(dir.path(), "claude-plain", &[], ClaudeExtras::default());
    let observation = observe("claude-code", &plain.path, &state);
    assert!(observation.optional_present.is_empty());
    let args = build_observed_claude_args(&request, None, Some(&observation));
    assert_eq!(args, build_claude_args(&request, None));
    for widening in [
        "--dangerously-skip-permissions",
        "--allow-dangerously-skip-permissions",
        "--fallback-model",
        "--bare",
        "--betas",
    ] {
        assert!(!args.iter().any(|arg| arg == widening), "{widening}");
    }
}

// ---------------------------------------------------------------- OpenCode --

fn route(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

fn text(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

/// Design point 4: `--standalone` and the variant form follow the observed
/// help; a variant the binary cannot receive refuses, naming both forms.
#[test]
fn opencode_standalone_and_variant_follow_the_observed_help() {
    let dir = TempDir::new().expect("dir");
    let state = dir.path().join("state");
    let pinned = route(&[
        ("model", "opencode-go/fixture-model"),
        ("variant", "max"),
        ("agent", "plan"),
    ]);

    let suffix = opencode(
        dir.path(),
        "opencode-suffix",
        OpenCodeExtras {
            standalone: true,
            variant_flag: false,
            variant_suffix: true,
        },
    );
    let observation = observe("opencode-cli", &suffix.path, &state);
    let args = build_observed_command(&suffix.path, "ses_1", "Review", &pinned, Some(&observation))
        .expect("suffix argv");
    assert_eq!(
        text(&args)[1..],
        [
            "run",
            "--standalone",
            "--session",
            "ses_1",
            "--format",
            "json",
            "--model",
            "opencode-go/fixture-model#max",
            "--agent",
            "plan",
            "Review",
        ]
    );
    assert_eq!(observation.refused_offered, ["--auto"]);

    let flag = opencode(
        dir.path(),
        "opencode-flag",
        OpenCodeExtras {
            standalone: false,
            variant_flag: true,
            variant_suffix: false,
        },
    );
    let observation = observe("opencode-cli", &flag.path, &state);
    let args = build_observed_command(&flag.path, "ses_1", "Review", &pinned, Some(&observation))
        .expect("flag argv");
    assert_eq!(
        text(&args)[1..],
        [
            "run",
            "--session",
            "ses_1",
            "--format",
            "json",
            "--model",
            "opencode-go/fixture-model",
            "--variant",
            "max",
            "--agent",
            "plan",
            "Review",
        ]
    );
    // Without an observation the fallback argv is the one above.
    assert_eq!(
        text(&build_command(&flag.path, "ses_1", "Review", &pinned).expect("fallback")),
        text(&args)
    );

    let neither = opencode(dir.path(), "opencode-neither", OpenCodeExtras::default());
    let observation = observe("opencode-cli", &neither.path, &state);
    match build_observed_command(
        &neither.path,
        "ses_1",
        "Review",
        &pinned,
        Some(&observation),
    ) {
        Err(OpenCodeError::Harness(HarnessError::CapabilityMissing {
            missing, release, ..
        })) => {
            assert_eq!(release, OPENCODE_RELEASE);
            assert!(
                missing[0].contains("run.variant or run.model-variant-suffix"),
                "{missing:?}"
            );
        }
        other => panic!("expected a typed refusal, got {other:?}"),
    }
    let unpinned = route(&[("model", "opencode-go/fixture-model"), ("agent", "plan")]);
    build_observed_command(
        &neither.path,
        "ses_1",
        "Review",
        &unpinned,
        Some(&observation),
    )
    .expect("no variant needs neither form");
}

// ------------------------------------------------ harness status and doctor --

struct Fakes {
    _dir: TempDir,
    claude: NativeCli,
    codex: NativeCli,
    opencode: NativeCli,
    state: PathBuf,
}

fn fakes(opencode_run_help: impl FnOnce(&str) -> String) -> Fakes {
    let dir = TempDir::new().expect("dir");
    let claude = claude(dir.path(), "claude", &[], ClaudeExtras { optional: true });
    let codex = codex(dir.path(), "codex");
    let mut responses = opencode_responses(
        OpenCodeExtras {
            standalone: true,
            variant_flag: false,
            variant_suffix: true,
        },
        "",
    );
    responses[1].1 = opencode_run_help(&responses[1].1);
    let opencode = NativeCli::build(dir.path(), "opencode", OPENCODE_RELEASE, &responses);
    let state = dir.path().join("state");
    Fakes {
        _dir: dir,
        claude,
        codex,
        opencode,
        state,
    }
}

fn with_fakes(command: &mut Command, fakes: &Fakes) -> Output {
    command
        .arg("--bridge-state")
        .arg(&fakes.state)
        .arg("--claude-bin")
        .arg(&fakes.claude.path)
        .arg("--codex-bin")
        .arg(&fakes.codex.path)
        .arg("--opencode-bin")
        .arg(&fakes.opencode.path)
        .output()
        .expect("scalens runs")
}

fn harness_status(fakes: &Fakes, json_output: bool) -> Output {
    let mut command = Command::new(SCALENS);
    command
        .args(["harness", "status", "--manifest"])
        .arg(shipped_manifest_path());
    if json_output {
        command.arg("--json");
    }
    with_fakes(&mut command, fakes)
}

fn row<'a>(report: &'a Value, family: &str) -> &'a Value {
    report["families"]
        .as_array()
        .expect("families")
        .iter()
        .find(|row| row["family"] == family)
        .expect(family)
}

/// Design point 5: per family, the executable, release, digest, first
/// observation, missing required and available optional capabilities;
/// read-only, no provider call, nothing recorded.
#[test]
fn harness_status_reports_every_family_read_only() {
    let fakes = fakes(str::to_owned);
    let output = harness_status(&fakes, true);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["command"], "harness.status");
    assert_eq!(report["provider_calls"], 0);
    assert_eq!(report["status"], "amber");
    for (family, fake, release) in [
        ("claude-code", &fakes.claude, CLAUDE_RELEASE),
        ("codex-cli", &fakes.codex, CODEX_RELEASE),
        ("opencode-cli", &fakes.opencode, OPENCODE_RELEASE),
    ] {
        let row = row(&report, family);
        assert_eq!(row["status"], "amber", "{row}");
        assert_eq!(row["release"], release);
        assert_eq!(row["first_observation"], true);
        assert_eq!(row["required_missing"], json!([]));
        assert_eq!(
            row["executable"],
            json!(fake.path.canonicalize().expect("native"))
        );
        let digest = row["sha256"].as_str().expect("digest");
        assert_eq!(digest.len(), 64);
        // Only `--version` and help listings ran.
        for call in fake.calls().lines() {
            assert!(
                call == "--version" || call.ends_with("--help") || call == "features list",
                "{family}: {call}"
            );
        }
    }
    assert_eq!(
        row(&report, "claude-code")["optional_available"],
        json!([
            "exclude-dynamic-system-prompt-sections",
            "permission-prompts-none"
        ])
    );
    assert_eq!(
        row(&report, "opencode-cli")["optional_available"],
        json!(["run.model-variant-suffix", "run.standalone"])
    );
    assert!(!fakes.state.exists(), "a status report records nothing");

    let text = harness_status(&fakes, false);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).expect("utf-8");
    assert!(
        text.starts_with("harness status: amber (read-only; no provider calls)"),
        "{text}"
    );
    for family in ["claude-code", "codex-cli", "opencode-cli"] {
        assert!(
            text.contains(&format!("  {family}: amber: ")),
            "{family}: {text}"
        );
    }
    assert!(text.contains("first observation, review it"), "{text}");
    assert!(
        text.contains("offered and refused: --dangerously-skip-permissions, --fallback-model"),
        "{text}"
    );
}

/// Red when a required capability is missing: the report names it.
#[test]
fn harness_status_is_red_for_a_missing_required_option() {
    let fakes = fakes(|help| help.replace("--format", "--layout"));
    let output = harness_status(&fakes, true);
    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["status"], "red");
    let opencode = row(&report, "opencode-cli");
    assert_eq!(opencode["status"], "red");
    let missing = opencode["required_missing"].as_array().expect("missing");
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert!(
        missing[0]
            .as_str()
            .unwrap()
            .starts_with("run.format-json (--format"),
        "{missing:?}"
    );
    assert_eq!(row(&report, "claude-code")["status"], "amber");
}

/// Design point 5: the doctor prints one `harnesses` line per family and is
/// not ready while one is red; `codex_luna_pin` is gone.
#[test]
fn the_doctor_prints_one_harnesses_line_per_family() {
    let fakes = fakes(|help| help.replace("--session", "--conversation"));
    let repository = TempDir::new().expect("repository");
    let manifest = repository
        .path()
        .join("plugins/scalens/assets/capability-profiles.json");
    fs::create_dir_all(manifest.parent().expect("assets")).expect("assets");
    fs::copy(shipped_manifest_path(), &manifest).expect("manifest");
    let mut command = Command::new(SCALENS);
    command
        .arg("doctor")
        .arg("--repository-root")
        .arg(repository.path());
    let output = with_fakes(&mut command, &fakes);
    assert_eq!(output.status.code(), Some(2), "a red harness is not ready");
    let text = String::from_utf8(output.stdout).expect("utf-8");
    let lines = text
        .lines()
        .filter(|line| line.starts_with("harnesses: "))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        lines[0].starts_with("harnesses: claude-code: amber: "),
        "{text}"
    );
    assert!(
        lines[1].starts_with("harnesses: codex-cli: amber: "),
        "{text}"
    );
    assert!(
        lines[2].starts_with("harnesses: opencode-cli: red: "),
        "{text}"
    );
    assert!(lines[2].contains("missing required: run.session"), "{text}");
    assert!(!text.contains("codex_luna_pin"), "{text}");
}

// --------------------------------------------------------- validator, rows --

/// Design point 1: a route bound to a family the manifest does not declare,
/// or still to a release, is refused by the validator and the CLI.
#[test]
fn the_validator_refuses_a_route_bound_to_an_unknown_family() {
    let mut unknown = shipped_manifest();
    unknown["routes"]["claude-code-opus-high"]["harnessFamily"] = json!("claude-code-next");
    let error = profiles::validate_document(&unknown).expect_err("unknown family");
    assert!(
        error
            .to_string()
            .contains("binds unknown harness family claude-code-next"),
        "{error}"
    );

    let dir = TempDir::new().expect("dir");
    let path = dir.path().join("capability-profiles.json");
    fs::write(&path, serde_json::to_vec_pretty(&unknown).expect("json")).expect("manifest");
    let output = Command::new(SCALENS)
        .args(["profiles", "validate", "--manifest"])
        .arg(&path)
        .output()
        .expect("validate runs");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown harness family"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut missing = shipped_manifest();
    missing["harnessFamilies"]
        .as_object_mut()
        .expect("families")
        .remove("opencode-cli");
    assert!(profiles::validate_document(&missing).is_err());
}

/// Design point 4: a family whose capability names an authority-widening
/// option is refused, whether the capability is optional or required.
#[test]
fn the_validator_refuses_a_family_that_adopts_a_refused_option() {
    for (family, list, id, option) in [
        (
            "claude-code",
            "optionalCapabilities",
            "exclude-dynamic-system-prompt-sections",
            "--dangerously-skip-permissions",
        ),
        (
            "claude-code",
            "requiredCapabilities",
            "effort",
            "--fallback-model",
        ),
        (
            "codex-cli",
            "optionalCapabilities",
            "exec.disable",
            "--dangerously-bypass-approvals-and-sandbox",
        ),
        (
            "opencode-cli",
            "optionalCapabilities",
            "run.standalone",
            "--auto",
        ),
    ] {
        let mut manifest = shipped_manifest();
        manifest["harnessFamilies"][family][list][id]["option"] = json!(option);
        let error = profiles::validate_document(&manifest).expect_err(option);
        assert!(
            error
                .to_string()
                .contains(&format!("names {option}, which is refused")),
            "{error}"
        );
    }
}

fn experience(observed: Option<Value>) -> Value {
    let actor = json!({"role":"implement","manufacturer":"test-vendor","provider":"test-provider",
        "model_requested":"flash","model_observed":"flash",
        "effort_requested":"max","effort_observed":"max",
        "harness":"test-harness","harness_version":"1"});
    let mut row = json!({"schema_version":1,"experience_id":"exp-harness","recorded_at":"2026-09-23T15:00:00Z",
        "project":"scalens","task_family":"harness-observation",
        "task_contract_digest":"a".repeat(64),"brief_digest":"b".repeat(64),
        "direction":{"setters":[actor.clone()],"executor":actor.clone(),"reviewers":[actor]},
        "prior_experience_id":null,
        "intervention":"Dispatch on the observed release",
        "prediction":null,
        "outcome":{"status":"failed","cause":"brief","summary":"Missing contract example"},
        "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":1000,"root_review_ms":null},
        "evidence_refs":["receipt:fixture"],"tags":[]});
    if let Some(observed) = observed {
        row["harness_observed"] = observed;
    }
    row
}

/// Design point 2: an experience row records the observed harness exactly
/// as a receipt does; rows without it stay valid, malformed ones refuse.
#[test]
fn an_experience_row_records_the_observed_harness() {
    let observed = json!({
        "family": "codex-cli",
        "release": CODEX_RELEASE,
        "sha256": "c".repeat(64),
        "first_observation": true,
    });
    let dir = TempDir::new().expect("dir");
    // The store refuses a symlinked state path, and macOS temp dirs live under /var.
    let root = dir.path().canonicalize().expect("canonical dir");
    let cycle = LearningCycle::new(&root);
    cycle
        .record_experience(&experience(Some(observed.clone())))
        .expect("an observed row");
    let rows = cycle
        .query_experiences(&json!({
            "project":"scalens","task_family":"harness-observation","direction":null,"limit":5
        }))
        .expect("query");
    assert_eq!(rows["records"][0]["harness_observed"], observed);

    let other = TempDir::new().expect("dir");
    LearningCycle::new(other.path().canonicalize().expect("canonical dir"))
        .record_experience(&experience(None))
        .expect("a row without an observation");

    for (field, value) in [
        ("family", json!("claude-code-next")),
        ("sha256", json!("short")),
        ("first_observation", json!("yes")),
        ("extra", json!(1)),
    ] {
        let mut bad = observed.clone();
        bad[field] = value;
        let refused = TempDir::new().expect("dir");
        assert!(
            LearningCycle::new(refused.path().canonicalize().expect("canonical dir"))
                .record_experience(&experience(Some(bad)))
                .is_err(),
            "{field}"
        );
    }
}

#[test]
fn transient_optional_probe_failures_are_not_reused_from_cache() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let mut responses = opencode_responses(OpenCodeExtras::default(), "provider/model\n");
    responses.push((
        "debug --help".into(),
        "Commands:\n  config  Show config\n".into(),
    ));
    let fake = NativeCli::build(dir.path(), "opencode", OPENCODE_RELEASE, &responses);
    let family = harness::shipped().require(harness::OPENCODE_CLI).unwrap();
    let first = family
        .observe(&fake.path, &state, Recording::Record)
        .unwrap();
    let cache = state
        .join(harness::STATE_DIRECTORY)
        .join(harness::OPENCODE_CLI)
        .join(format!("{}.json", first.sha256));
    let mut value: Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
    value["evaluation"]["probe_failures"] = json!(["opencode debug --help: transient failure"]);
    value["evaluation"]["optional_present"] = json!([]);
    fs::write(&cache, serde_json::to_vec(&value).unwrap()).unwrap();
    let recovered = family
        .observe(&fake.path, &state, Recording::Record)
        .unwrap();
    assert!(
        !recovered.cached,
        "transient failure must trigger a fresh probe"
    );
    assert!(recovered.has(harness::opencode::DEBUG_CONFIG));
    assert!(
        family
            .observe(&fake.path, &state, Recording::ReadOnly)
            .unwrap()
            .cached
    );
}

#[test]
fn doctor_does_not_require_retired_dsh_installation() {
    let dir = tempfile::tempdir().unwrap();
    let manifest_path = dir
        .path()
        .join("plugins/scalens/assets/capability-profiles.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        serde_json::to_vec(&shipped_manifest()).unwrap(),
    )
    .unwrap();
    let claude = claude(dir.path(), "claude", &[], ClaudeExtras::default());
    let codex = codex(dir.path(), "codex");
    let opencode = opencode(dir.path(), "opencode", OpenCodeExtras::default());
    let output = Command::new(SCALENS)
        .args(["doctor", "--json", "--repository-root"])
        .arg(dir.path())
        .arg("--claude-bin")
        .arg(&claude.path)
        .arg("--codex-bin")
        .arg(&codex.path)
        .arg("--opencode-bin")
        .arg(&opencode.path)
        .arg("--bridge-state")
        .arg(dir.path().join("state"))
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{report}");
    assert_eq!(report["ready"], true);
    assert!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|check| check["name"] != "base_patch")
    );
}

//! The `scalens` command-line implementation.
//!
//! Every user-visible usage, help and guidance string names [`PROGRAM`].

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::p00::checkpoint::Checkpoint;
use crate::p00::git_stage::{self, CommitRequest};
use crate::p00::source;
use crate::p00::{
    AdapterStep, CheckpointEvidence, ClosureCandidateInput, CompleteCostEvidence, EvidenceOrigin,
    GitReceipt, ReviewRequest, emit_closure, validate_before_git,
};
use crate::{
    activation, attribution, brief, cost, credentials, critic, cycle, harness, learning, models,
    opus, profiles, quota, routing, trusted_git, validation, worker,
};

/// The one command name.
const PROGRAM: &str = "scalens";

const SCHEMA_VERSION: u8 = 1;
const RUN_RECEIPT: &str = "run.json";
const EPOCH_RECEIPT: &str = "source-epoch.json";
const SNAPSHOT_RECEIPT: &str = "snapshot.json";
const ROUTE_MANIFEST: &str = "route-manifest.json";
const CHECKPOINT: &str = "checkpoint.json";
const CHECKPOINT_INIT_RECEIPT: &str = "checkpoint-init.json";
const GIT_INTENT: &str = "git-intent.json";
const GIT_RECEIPT: &str = "git-receipt.json";
const GIT_ADAPTER_RECEIPT: &str = "git-adapter.json";
const CLOSURE: &str = "closure.json";
const MAX_ADAPTER_OUTPUT: usize = 1024 * 1024;

#[derive(Debug, Serialize)]
struct PlanOutput {
    schema_version: u8,
    command: &'static str,
    status: &'static str,
    project: String,
    state_root: String,
    stages: Vec<PlanStage>,
    delivery: DeliveryBoundary,
    next_safe_action: String,
}

#[derive(Debug, Serialize)]
struct PlanStage {
    sequence: u8,
    name: &'static str,
    owner: &'static str,
    effect: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeliveryBoundary {
    local_commit: bool,
    push: bool,
    pr: bool,
    merge: bool,
    deploy: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunReceipt {
    schema_version: u8,
    run_id: String,
    run_dir: String,
    project: String,
    workspace: String,
    baseline_commit: String,
    workspace_id: String,
    source_epoch: String,
    source_epoch_receipt_sha256: String,
    snapshot_receipt_sha256: String,
    snapshot_step: AdapterStep,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceEpochReceipt {
    schema_version: u8,
    before: String,
    after: String,
    before_step: AdapterStep,
    after_step: AdapterStep,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotAdapterOutput {
    workspace_id: String,
    source_root: String,
    source_cwd: String,
    path: String,
    cwd: String,
    baseline_commit: String,
    git_common_dir: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointInitReceipt {
    schema_version: u8,
    checkpoint_sha256: String,
    route_manifest_sha256: String,
    epoch_receipt_sha256: String,
    adapter: AdapterStep,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointVerifyOutput {
    valid: bool,
    state: String,
    repair_count: u8,
    active_artifact_epoch: Option<String>,
    sequence: u64,
    last_entry_digest: String,
}

struct ParsedOpenCodeFlags {
    options: BTreeMap<String, Vec<String>>,
    route: Vec<(String, String)>,
}

#[derive(Debug, Serialize)]
struct PrepareOutput {
    schema_version: u8,
    command: &'static str,
    status: &'static str,
    run_id: String,
    run_dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checkpoint: Option<String>,
    next_safe_action: String,
}

#[derive(Debug, Serialize)]
struct StatusOutput {
    schema_version: u8,
    command: &'static str,
    run_id: String,
    run_dir: String,
    status: String,
    repair_count: u8,
    active_artifact_epoch: Option<String>,
    next_safe_action: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FinalizeRequest {
    schema_version: u8,
    review: ReviewRequest,
    cost: CompleteCostEvidence,
    learning_observation_handle: String,
    unresolved_work: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBinding {
    path: String,
    sha256: String,
    byte_count: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GitIntent {
    schema_version: u8,
    run_id: String,
    project: String,
    workspace: String,
    baseline_commit: String,
    checkpoint: FileBinding,
    request: FileBinding,
    artifact_manifest: FileBinding,
    message: FileBinding,
    branch_slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_epoch_script_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    git_stage_script_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    python_executable_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rust_executable_sha256: Option<String>,
    effects: DeliveryBoundary,
}

/// Run the command line and exit with its status.
pub fn main() {
    match run() {
        Ok(code) if code != 0 => std::process::exit(code),
        Ok(_) => {}
        Err(error) => {
            eprintln!("{PROGRAM}: {error:#}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<i32> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") if args.len() == 1 => {
            println!("{}", usage());
            return Ok(0);
        }
        Some("learning") => return command_learning(&args[1..]),
        Some("cost") => return cost::run(&args[1..]),
        Some("cycle") => return command_cycle(&args[1..]),
        Some("brief") => return command_brief(&args[1..]),
        Some("critic") => return command_critic(&args[1..]),
        Some("checkpoint") => return command_checkpoint(&args[1..]),
        Some("source") => return command_source(&args[1..]),
        Some("worker") => return command_worker(&args[1..]),
        Some("credential") => return command_credential(&args[1..]),
        Some("profiles") => return command_profiles(&args[1..]),
        Some("models") => return command_models(&args[1..]),
        Some("harness") => return command_harness(&args[1..]),
        Some("validate") => return command_validate(&args[1..]),
        Some("receipt") => return command_receipt(&args[1..]),
        Some("route") => return command_route(&args[1..]),
        Some("activate") => return command_activate(&args[1..]),
        Some("doctor") => return command_doctor(&args[1..]),
        Some("quota") => return command_quota(&args[1..]),
        Some("opus") => return command_opus(&args[1..]),
        Some("storage") => return command_storage(&args[1..]),
        Some("p00") => {}
        _ => bail!(usage()),
    }
    match args.get(1).map(String::as_str) {
        Some("--help") if args.len() == 2 => {
            print!("{}", help());
            Ok(0)
        }
        Some("plan") => command_plan(parse_flags(&args[2..])?).map(|()| 0),
        Some("prepare") => command_prepare(parse_flags(&args[2..])?).map(|()| 0),
        Some("status") => command_status(parse_flags(&args[2..])?).map(|()| 0),
        Some("finalize") => command_finalize(parse_flags(&args[2..])?).map(|()| 0),
        _ => bail!(usage()),
    }
}

fn usage_line(tail: &str) -> String {
    format!("usage: {PROGRAM} {tail}")
}

fn usage() -> String {
    format!(
        "usage: {PROGRAM} <learning|cost|cycle|brief|checkpoint|source|worker|credential|profiles|models|harness|validate|receipt|critic|route|activate|doctor|quota|opus|storage|p00> <command> [options]"
    )
}

fn command_quota(args: &[String]) -> Result<i32> {
    ensure!(
        args.first().is_some_and(|arg| arg == "status"),
        "usage: {PROGRAM} quota status [--json] [--codex-sessions DIR] [--bridge-state DIR]"
    );
    let args = &args[1..];
    let json_count = args.iter().filter(|arg| arg.as_str() == "--json").count();
    ensure!(json_count <= 1, "duplicate --json");
    let rest = args
        .iter()
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_flags(&rest)?;
    let sessions = flags
        .remove("--codex-sessions")
        .map_or_else(quota::default_codex_sessions, PathBuf::from);
    let state = flags
        .remove("--bridge-state")
        .map_or_else(opus::claude::default_harness_state, PathBuf::from);
    reject_unknown(&flags)?;
    let report = quota::status(&sessions, &state);
    if json_count == 1 {
        print_json(&report)?;
    } else {
        println!("{}", quota::text(&report));
    }
    Ok(0)
}

fn command_doctor(args: &[String]) -> Result<i32> {
    let json_count = args.iter().filter(|arg| arg.as_str() == "--json").count();
    ensure!(json_count <= 1, "duplicate --json");
    let rest = args
        .iter()
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_flags(&rest)?;
    let root = doctor_repository_root(flags.remove("--repository-root"), || {
        validation::repository_root_from_manifest().map_err(Into::into)
    })?;
    let launchers = harness_launchers(
        flags.remove("--claude-bin"),
        flags.remove("--codex-bin"),
        flags.remove("--opencode-bin"),
    );
    let bridge_state = flags.remove("--bridge-state").map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    reject_unknown(&flags)?;
    // Doctor stays offline: the Claude usage endpoint is read only by `quota status`.
    let quota_report = quota::codex_status(&quota::default_codex_sessions());
    let quota_line = serde_json::json!({
        "status": quota::health(&quota_report),
        "detail": format!("codex: {}; claude: run `{PROGRAM} quota status`", quota::summary(&quota_report)),
    });
    let harnesses = doctor_harnesses(&root.join(ROUTE_MANIFEST_PATH), &launchers, &bridge_state);
    let models_line = doctor_models_line(&root.join(ROUTE_MANIFEST_PATH), &bridge_state);
    let runtime = crate::runtime_status::report(&root, &bridge_state);
    let mut checks = harness_checks(&harnesses);
    // Retired connectors are not prerequisites for current Scalens work.
    if worker::deepseek::Route::default_for_dispatch().is_ok() {
        let request = worker::deepseek::DispatchRequest::with_defaults(
            worker::deepseek::DEFAULT_CELL_ROOT,
            root,
        );
        checks.extend(worker::deepseek::inspect_host_dependencies(&request));
    }
    let path = env::var_os("PATH").unwrap_or_default();
    for tool in ["git", "cargo", "rustfmt", "cargo-clippy", "xmllint", "rg"] {
        let available = env::split_paths(&path).any(|directory| {
            use std::os::unix::fs::PermissionsExt;
            fs::metadata(directory.join(tool))
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        });
        checks.push(worker::deepseek::HostDependencyCheck {
            name: tool,
            ok: available,
            detail: if available { "ready".to_owned() } else { format!("{tool} is missing from PATH") },
            repair: "Install the required local build/check tool and make its executable available on PATH.",
        });
    }
    let ready = checks.iter().all(|check| check.ok);
    if json_count == 1 {
        print_json(&serde_json::json!({
            "schema_version": 1,
            "ready": ready,
            "checks": checks,
            "harnesses": harnesses,
            "models": models_line,
            "quota": quota_line,
            "runtime": runtime,
        }))?;
    } else if ready {
        println!(
            "Scalens prerequisites ready ({} checks; no provider calls)",
            checks.len()
        );
    } else {
        for check in checks
            .iter()
            .filter(|check| !check.ok && check.name != "harnesses")
        {
            println!(
                "{}: {}\n  Repair: {}",
                check.name, check.detail, check.repair
            );
        }
    }
    if json_count == 0 {
        let processes = runtime["processes"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        for process in processes {
            println!(
                "runtime: pid {} {} started {}: {}",
                process["pid"],
                process["kind"].as_str().unwrap_or("unknown"),
                process["started_at_local"].as_str().unwrap_or("unknown"),
                process["loaded_identity"].as_str().unwrap_or("unknown")
            );
        }
        // One line per harness family, whatever its status.
        for check in checks.iter().filter(|check| check.name == "harnesses") {
            println!("harnesses: {}", check.detail);
            if !check.ok {
                println!("  Repair: {}", check.repair);
            }
        }
        println!(
            "models: {}: {}",
            models_line["status"].as_str().unwrap_or_default(),
            models_line["detail"].as_str().unwrap_or_default()
        );
        println!(
            "quota: {}: {}",
            quota_line["status"].as_str().unwrap_or_default(),
            quota_line["detail"].as_str().unwrap_or_default()
        );
    }
    Ok(if ready { 0 } else { 2 })
}

/// Entry-point overrides by harness family, from `--claude-bin`,
/// `--codex-bin` and `--opencode-bin`.
fn harness_launchers(
    claude: Option<String>,
    codex: Option<String>,
    opencode: Option<String>,
) -> BTreeMap<String, PathBuf> {
    [
        (harness::CLAUDE_CODE, claude),
        (harness::CODEX_CLI, codex),
        (harness::OPENCODE_CLI, opencode),
    ]
    .into_iter()
    .filter_map(|(family, path)| path.map(|path| (family.to_owned(), PathBuf::from(path))))
    .collect()
}

/// The read-only harness report of the doctor: the families of the route
/// manifest, observed without recording and without any provider call.
fn doctor_harnesses(
    manifest: &Path,
    launchers: &BTreeMap<String, PathBuf>,
    state: &Path,
) -> serde_json::Value {
    match brief::read_json(manifest)
        .map_err(|cause| cause.to_string())
        .and_then(|manifest| {
            harness::Registry::for_manifest(&manifest).map_err(|cause| cause.to_string())
        }) {
        Ok(families) => harness::status_report(&families, launchers, state),
        Err(cause) => serde_json::json!({
            "status": "red",
            "families": [{
                "family": "harnessFamilies",
                "status": "red",
                "error": {"code": "harness_family_invalid", "message": cause},
            }],
        }),
    }
}

/// One `harnesses` doctor line per family.  Red (a required capability is
/// missing or the executable is unresolvable) is not ready; amber (a release
/// never observed before) is ready and asks Root to review it.
fn harness_checks(report: &serde_json::Value) -> Vec<worker::deepseek::HostDependencyCheck> {
    report["families"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| worker::deepseek::HostDependencyCheck {
            name: "harnesses",
            ok: row["status"] != "red",
            detail: harness::status_line(row),
            repair: "Install or repair that CLI so it offers every required capability, or pass its entry point with --claude-bin, --codex-bin or --opencode-bin. A new release needs no pin: review its first observation with `scalens harness status`.",
        })
        .collect()
}

/// `scalens harness status [--json]`: per harness family, the resolved
/// executable, release, digest, first-observation flag, missing required and
/// available optional capabilities.  Read-only: nothing is recorded, no
/// Worker runs and no token is spent.
fn command_harness(args: &[String]) -> Result<i32> {
    let usage = || {
        usage_line(
            "harness status [--json] [--manifest FILE] [--bridge-state DIR] [--claude-bin FILE] [--codex-bin FILE] [--opencode-bin FILE]",
        )
    };
    ensure!(args.first().map(String::as_str) == Some("status"), usage());
    let json_count = args[1..]
        .iter()
        .filter(|arg| arg.as_str() == "--json")
        .count();
    ensure!(json_count <= 1, usage());
    let rest = args[1..]
        .iter()
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_multi_flags(&rest)?;
    let manifest_path = match take_one(&mut flags, "--manifest", false)? {
        Some(path) => PathBuf::from(path),
        None => default_route_manifest()?,
    };
    let state = take_one(&mut flags, "--bridge-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    let launchers = harness_launchers(
        take_one(&mut flags, "--claude-bin", false)?,
        take_one(&mut flags, "--codex-bin", false)?,
        take_one(&mut flags, "--opencode-bin", false)?,
    );
    reject_unknown_multi(&flags)?;
    let manifest = brief::read_json(&manifest_path)?;
    let families = harness::Registry::for_manifest(&manifest)?;
    let report = harness::status_report(&families, &launchers, &state);
    if json_count == 1 {
        print_json(&report)?;
    } else {
        println!(
            "harness status: {} (read-only; no provider calls)",
            report["status"].as_str().unwrap_or_default()
        );
        for row in report["families"].as_array().into_iter().flatten() {
            println!("  {}", harness::status_line(row));
        }
    }
    Ok(i32::from(
        report["families"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|row| row["status"] == "red"),
    ))
}

/// Observe, read-only, the harness family a route binds, so a preparation
/// seals the release and digest that will run.  `binary` overrides the
/// family's entry point; `state` is where observations are cached.
fn observe_route_harness(
    manifest: &serde_json::Value,
    route: &str,
    binary: Option<String>,
    state: Option<String>,
) -> Result<harness::Seal> {
    let family = brief::route_harness_family(manifest, route)?;
    let families = harness::Registry::for_manifest(manifest)?;
    let family = families.require(&family)?;
    let launcher = binary.map(PathBuf::from).or_else(|| family.entry_point()).ok_or_else(|| {
        anyhow!(
            "harness_executable_unresolved: no {} entry point is configured; pass --harness-bin",
            family.name()
        )
    })?;
    let state = state.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    Ok(family
        .observe(&launcher, &state, harness::Recording::ReadOnly)?
        .seal())
}

/// The shipped route manifest, relative to the repository root.
const ROUTE_MANIFEST_PATH: &str = "plugins/scalens/assets/capability-profiles.json";

fn default_route_manifest() -> Result<PathBuf> {
    Ok(validation::repository_root_from_manifest()?.join(ROUTE_MANIFEST_PATH))
}

fn doctor_repository_root(
    explicit: Option<String>,
    resolve_default: impl FnOnce() -> Result<PathBuf>,
) -> Result<PathBuf> {
    match explicit {
        Some(path) => Ok(PathBuf::from(path)),
        None => resolve_default(),
    }
}

fn help() -> String {
    format!(
        "\
{PROGRAM} p00 - one bounded P00 proof path with durable receipts

Purpose: compose plan, two-phase prepare, read-only status and finalize around
the current Scalens understanding/skill contracts. Product Alignment, model
dispatch, Worker/Critic execution and Root adjudication stay external to this
command; it never widens their authority.

Start with:
  {PROGRAM} p00 plan --project . --state-root ../.scalens-p00
      print the stage sequence and delivery boundary (read-only)
  {PROGRAM} p00 prepare   snapshot the dirty source, then initialize the checkpoint
  {PROGRAM} p00 status    report the verified checkpoint state without side effects
  {PROGRAM} p00 finalize  perform the checked local commit and emit Closure evidence

Delivery is exactly one checked local commit. No push, PR, merge, or deploy.
"
    )
}

fn parse_flags(args: &[String]) -> Result<BTreeMap<String, String>> {
    ensure!(
        args.len().is_multiple_of(2),
        "every option requires one value"
    );
    let mut flags = BTreeMap::new();
    for pair in args.as_chunks::<2>().0 {
        ensure!(
            pair[0].starts_with("--"),
            "unknown positional argument: {}",
            pair[0]
        );
        ensure!(!pair[1].starts_with("--"), "{} requires one value", pair[0]);
        ensure!(
            flags.insert(pair[0].clone(), pair[1].clone()).is_none(),
            "duplicate option: {}",
            pair[0]
        );
    }
    Ok(flags)
}

fn take_required(flags: &mut BTreeMap<String, String>, name: &str) -> Result<String> {
    flags.remove(name).ok_or_else(|| anyhow!("missing {name}"))
}

fn reject_unknown(flags: &BTreeMap<String, String>) -> Result<()> {
    if let Some(name) = flags.keys().next() {
        bail!("unknown option: {name}");
    }
    Ok(())
}

fn parse_multi_flags(args: &[String]) -> Result<BTreeMap<String, Vec<String>>> {
    ensure!(
        args.len().is_multiple_of(2),
        "every option requires one value"
    );
    let mut flags = BTreeMap::<String, Vec<String>>::new();
    for pair in args.as_chunks::<2>().0 {
        ensure!(
            pair[0].starts_with("--"),
            "unknown positional argument: {}",
            pair[0]
        );
        ensure!(!pair[1].starts_with("--"), "{} requires one value", pair[0]);
        flags
            .entry(pair[0].clone())
            .or_default()
            .push(pair[1].clone());
    }
    Ok(flags)
}

fn take_one(
    flags: &mut BTreeMap<String, Vec<String>>,
    name: &str,
    required: bool,
) -> Result<Option<String>> {
    let Some(values) = flags.remove(name) else {
        ensure!(!required, "missing {name}");
        return Ok(None);
    };
    ensure!(values.len() == 1, "duplicate option: {name}");
    Ok(values.into_iter().next())
}

fn take_many(flags: &mut BTreeMap<String, Vec<String>>, name: &str) -> Vec<String> {
    flags.remove(name).unwrap_or_default()
}

fn reject_unknown_multi(flags: &BTreeMap<String, Vec<String>>) -> Result<()> {
    if let Some(name) = flags.keys().next() {
        bail!("unknown option: {name}");
    }
    Ok(())
}

fn learning_cycle(state_root: Option<String>) -> Result<learning::LearningCycle> {
    state_root
        .map(|root| Ok(learning::LearningCycle::new(PathBuf::from(root))))
        .unwrap_or_else(|| learning::LearningCycle::default_local().map_err(anyhow::Error::from))
}

/// The shipped brief lint rules, relative to the repository root.
fn default_lint_rules() -> Result<PathBuf> {
    Ok(validation::repository_root_from_manifest()?.join(brief::lint::RULES_PATH))
}

fn read_lint_rules(path: Option<String>) -> Result<brief::lint::Rules> {
    let path = path.map_or_else(default_lint_rules, |path| Ok(PathBuf::from(path)))?;
    let bytes = fs::read(&path)
        .with_context(|| format!("cannot read brief lint rules {}", path.display()))?;
    Ok(brief::lint::Rules::parse(&bytes)?)
}

const LEARNING_USAGE: &str = "learning <score|record|activate|deactivate|select|evaluate-lessons|prepare|accept-understanding|settle|experience-record|experience-query|experience-capsule|experience-prepare|capture|card|ledger|review-record|review-panel>";

fn command_learning(args: &[String]) -> Result<i32> {
    let Some(command) = args.first().map(String::as_str) else {
        bail!(usage_line(LEARNING_USAGE));
    };
    // `--rule-candidate` is the one valueless learning option.
    let candidate_flags = args[1..]
        .iter()
        .filter(|arg| arg.as_str() == "--rule-candidate")
        .count();
    ensure!(
        candidate_flags == 0 || command == "capture",
        "--rule-candidate applies only to learning capture"
    );
    ensure!(candidate_flags <= 1, "duplicate option: --rule-candidate");
    let rest = args[1..]
        .iter()
        .filter(|arg| arg.as_str() != "--rule-candidate")
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_multi_flags(&rest)?;
    let state_root = take_one(&mut flags, "--state-root", false)?;
    let cycle = learning_cycle(state_root)?;
    let (result, blocked) = match command {
        "review-record" => {
            let path = take_one(&mut flags, "--file", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            match cycle.record_review(Path::new(&path)) {
                Ok(record) => (record, false),
                Err(learning::ReviewError::Refused(message)) => {
                    eprintln!("{PROGRAM}: {message}");
                    return Ok(1);
                }
                Err(error) => return Err(error.into()),
            }
        }
        "review-panel" => {
            let format = take_one(&mut flags, "--format", false)?.unwrap_or_else(|| "md".into());
            reject_unknown_multi(&flags)?;
            ensure!(
                matches!(format.as_str(), "md" | "json"),
                "review-panel --format must be json or md"
            );
            let panel = match cycle.review_panel() {
                Ok(panel) => panel,
                Err(learning::ReviewError::Refused(message)) => {
                    eprintln!("{PROGRAM}: {message}");
                    return Ok(1);
                }
                Err(error) => return Err(error.into()),
            };
            if format == "md" {
                print!("{}", learning::review_panel_markdown(&panel));
                return Ok(0);
            }
            (panel, false)
        }
        "capture" => {
            let job = take_one(&mut flags, "--job", false)?;
            let luna = take_one(&mut flags, "--luna-receipt", false)?;
            let opencode = take_one(&mut flags, "--opencode-receipt", false)?;
            let cycle_refusal = take_one(&mut flags, "--cycle-refusal", false)?;
            let cycle_blocked = take_one(&mut flags, "--cycle-blocked", false)?;
            let bridge_refusal = take_one(&mut flags, "--bridge-refusal", false)?;
            let refusal_index = take_one(&mut flags, "--refusal-index", false)?;
            ensure!(
                cycle_refusal.is_some() == refusal_index.is_some(),
                "--cycle-refusal and --refusal-index must be supplied together"
            );
            let refusal_index = refusal_index
                .map(|value| -> Result<u64> {
                    let index = value
                        .parse::<u64>()
                        .context("--refusal-index must be a positive integer")?;
                    ensure!(index > 0, "--refusal-index must be a positive integer");
                    Ok(index)
                })
                .transpose()?;
            let bridge_state = take_one(&mut flags, "--bridge-state", false)?;
            ensure!(
                bridge_state.is_none() || job.is_some(),
                "--bridge-state applies only to --job"
            );
            let source = match (
                job,
                luna,
                opencode,
                cycle_refusal,
                cycle_blocked,
                bridge_refusal,
            ) {
                (Some(job_id), None, None, None, None, None) => {
                    learning::CaptureSource::BridgeJob {
                        state_dir: bridge_state.map_or_else(
                            || opus::profile::ProfileStore::default_local().state_dir,
                            PathBuf::from,
                        ),
                        job_id,
                    }
                }
                (None, Some(path), None, None, None, None) => {
                    learning::CaptureSource::LunaReceipt(path.into())
                }
                (None, None, Some(path), None, None, None) => {
                    learning::CaptureSource::OpenCodeReceipt(path.into())
                }
                (None, None, None, Some(path), None, None) => {
                    learning::CaptureSource::CycleAdmissionRefusal {
                        cycle_dir: path.into(),
                        ordinal: refusal_index.expect("paired flag checked"),
                    }
                }
                (None, None, None, None, Some(path), None) => {
                    learning::CaptureSource::CycleBlocked {
                        cycle_dir: path.into(),
                    }
                }
                (None, None, None, None, None, Some(path)) => {
                    learning::CaptureSource::BridgeAdmissionRefusal(path.into())
                }
                _ => bail!(
                    "capture needs exactly one of --job, --luna-receipt, --opencode-receipt, --cycle-refusal, --cycle-blocked or --bridge-refusal"
                ),
            };
            let root_minutes = take_one(&mut flags, "--root-minutes", false)?
                .map(|value| {
                    value
                        .parse::<u64>()
                        .context("--root-minutes must be a non-negative integer")
                })
                .transpose()?;
            let judgment = learning::Judgment {
                verdict: take_one(&mut flags, "--verdict", true)?.expect("required"),
                cause: take_one(&mut flags, "--cause", true)?.expect("required"),
                task_family: take_one(&mut flags, "--task-family", true)?.expect("required"),
                project: take_one(&mut flags, "--project", false)?
                    .unwrap_or_else(|| "scalens".to_owned()),
                lessons: take_many(&mut flags, "--lesson"),
                hidden_oracle: take_one(&mut flags, "--hidden-oracle", false)?,
                root_minutes,
                commit: take_one(&mut flags, "--commit", false)?,
                prior: take_one(&mut flags, "--prior", false)?,
                work_class: take_one(&mut flags, "--work-class", false)?,
                recorded_at: take_one(&mut flags, "--now", false)?,
            };
            reject_unknown_multi(&flags)?;
            ensure!(
                candidate_flags == 0 || !judgment.lessons.is_empty(),
                "--rule-candidate needs at least one --lesson"
            );
            let mut receipt = cycle.capture_experience(&source, &judgment)?;
            if candidate_flags == 1 {
                let kind = receipt["lint_kind"].as_str().unwrap_or("any").to_owned();
                let id = receipt["experience_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                receipt["rule_candidates"] = serde_json::Value::Array(
                    judgment
                        .lessons
                        .iter()
                        .map(|lesson| brief::lint::rule_candidate(lesson, &kind, &id))
                        .collect(),
                );
                receipt["rule_candidate_note"] = serde_json::json!(format!(
                    "Proposals only. Root writes the checks and adds a rule to {}; a rule without checks fails validation.",
                    brief::lint::RULES_PATH
                ));
            }
            (receipt, false)
        }
        "card" => {
            let max_bytes = take_one(&mut flags, "--max-bytes", false)?
                .map(|value| {
                    value
                        .parse::<usize>()
                        .context("--max-bytes must be a positive integer")
                })
                .transpose()?
                .unwrap_or(learning::CARD_DEFAULT_BYTES);
            let request = learning::CardRequest {
                project: take_one(&mut flags, "--project", false)?,
                task_family: take_one(&mut flags, "--task-family", false)?,
                work_class: take_one(&mut flags, "--work-class", false)?,
                max_bytes,
            };
            reject_unknown_multi(&flags)?;
            print!("{}", cycle.routing_card(&request)?);
            return Ok(0);
        }
        "ledger" => {
            let format = take_one(&mut flags, "--format", false)?.unwrap_or_else(|| "md".into());
            let project = take_one(&mut flags, "--project", false)?;
            reject_unknown_multi(&flags)?;
            ensure!(format == "md", "ledger --format must be md");
            print!("{}", cycle.ledger_markdown(project.as_deref())?);
            return Ok(0);
        }
        "experience-prepare" => {
            let request_path = take_one(&mut flags, "--request", true)?.expect("required");
            let catalog_path = take_one(&mut flags, "--catalog", true)?.expect("required");
            let format = take_one(&mut flags, "--format", false)?.unwrap_or_else(|| "json".into());
            let rules_path = take_one(&mut flags, "--lint-rules", false)?;
            reject_unknown_multi(&flags)?;
            if !matches!(format.as_str(), "json" | "text") {
                bail!("experience-prepare --format must be json or text");
            }
            let request =
                learning::read_json(Path::new(&request_path), "experience preparation request")?;
            let catalog =
                learning::read_json(Path::new(&catalog_path), "reviewed experience catalog")?;
            let coverage = read_lint_rules(rules_path)?.card_coverage();
            let prepared = cycle.prepare_experience_with_lint(&request, &catalog, &coverage)?;
            if format == "text" {
                // The exclusion report is for Root; the brief text stays clean.
                for excluded in prepared["lint_excluded"].as_array().into_iter().flatten() {
                    eprintln!(
                        "{PROGRAM}: left out {} v{}: covered by brief lint rule {}; lint the brief before dispatch",
                        excluded["card_id"].as_str().unwrap_or_default(),
                        excluded["card_version"],
                        excluded["rule_id"].as_str().unwrap_or_default(),
                    );
                }
                println!(
                    "{}",
                    prepared["brief_text"]
                        .as_str()
                        .expect("validated preparation text")
                );
                return Ok(0);
            }
            (prepared, false)
        }
        "experience-capsule" => {
            let history_path = take_one(&mut flags, "--history", true)?.expect("required");
            let request_path = take_one(&mut flags, "--request", true)?.expect("required");
            let format = take_one(&mut flags, "--format", false)?.unwrap_or_else(|| "json".into());
            reject_unknown_multi(&flags)?;
            if !matches!(format.as_str(), "json" | "text") {
                bail!("experience-capsule --format must be json or text");
            }
            let history = learning::read_json(Path::new(&history_path), "experience history")?;
            let request = learning::read_json(Path::new(&request_path), "capsule request")?;
            let capsule = learning::compile_experience_capsule(&history, &request)?;
            if format == "text" {
                println!("{}", learning::render_capsule_text(&capsule)?);
                return Ok(0);
            }
            (capsule, false)
        }
        "experience-record" => {
            let path = take_one(&mut flags, "--event", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let event = learning::read_json(Path::new(&path), "experience")?;
            (cycle.record_experience(&event)?, false)
        }
        "experience-query" => {
            let path = take_one(&mut flags, "--query", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let query = learning::read_json(Path::new(&path), "experience query")?;
            (cycle.query_experiences(&query)?, false)
        }
        "score" => {
            let path = take_one(&mut flags, "--path", false)?
                .map(PathBuf::from)
                .unwrap_or_else(|| cycle.root().join("delegation-events.jsonl"));
            let now = take_one(&mut flags, "--now", false)?
                .map(|value| {
                    chrono::DateTime::parse_from_rfc3339(&value)
                        .map(|value| value.with_timezone(&chrono::Utc))
                        .context("--now must be RFC3339 with an offset")
                })
                .transpose()?
                .unwrap_or_else(chrono::Utc::now);
            let epoch = take_one(&mut flags, "--epoch", false)?;
            let stale_days = take_one(&mut flags, "--stale-days", false)?
                .as_deref()
                .unwrap_or("21")
                .parse::<u64>()
                .context("--stale-days must be a positive integer")?;
            (
                learning::score_event_log(&path, now, epoch.as_deref(), stale_days)?,
                false,
            )
        }
        "record" => {
            let path = take_one(&mut flags, "--event", true)?.expect("required");
            let event = learning::read_json(Path::new(&path), "event")?;
            (cycle.record(&event)?, false)
        }
        "activate" => {
            let path = take_one(&mut flags, "--activation", true)?.expect("required");
            let now = take_one(&mut flags, "--now", false)?;
            let activation = learning::read_json(Path::new(&path), "activation")?;
            (cycle.activate(&activation, now.as_deref())?, false)
        }
        "deactivate" => {
            let lesson_id = take_one(&mut flags, "--lesson-id", true)?.expect("required");
            let reason = take_one(&mut flags, "--reason", true)?.expect("required");
            let now = take_one(&mut flags, "--now", false)?;
            (
                cycle.deactivate(&lesson_id, &reason, now.as_deref())?,
                false,
            )
        }
        "select" | "evaluate-lessons" => {
            let path = take_one(&mut flags, "--request", true)?.expect("required");
            let now = take_one(&mut flags, "--now", false)?;
            let request = learning::read_json(Path::new(&path), "selection request")?;
            let result = if command == "select" {
                cycle.select(&request, now.as_deref())?
            } else {
                cycle.evaluate_lessons(&request, now.as_deref())?
            };
            let blocked = command == "select" && result["status"] == "blocked";
            (result, blocked)
        }
        "prepare" => {
            let packet_path = take_one(&mut flags, "--packet", true)?.expect("required");
            let request_path =
                take_one(&mut flags, "--selection-request", true)?.expect("required");
            let manifest_path = take_one(&mut flags, "--manifest", true)?.expect("required");
            let route = take_one(&mut flags, "--route", true)?.expect("required");
            let skills = take_many(&mut flags, "--skill");
            let signals_path = take_one(&mut flags, "--signals", false)?;
            let skills_root = take_one(&mut flags, "--skills-root", true)?.expect("required");
            let understanding =
                take_one(&mut flags, "--accepted-understanding-receipt-digest", false)?;
            let now = take_one(&mut flags, "--now", false)?;
            let harness_bin = take_one(&mut flags, "--harness-bin", false)?;
            let harness_state = take_one(&mut flags, "--harness-state", false)?;
            let packet = learning::read_json(Path::new(&packet_path), "packet")?;
            let request = learning::read_json(Path::new(&request_path), "selection request")?;
            let manifest = learning::read_json(Path::new(&manifest_path), "route manifest")?;
            let observed = observe_route_harness(&manifest, &route, harness_bin, harness_state)?;
            let signals = signals_path
                .as_deref()
                .map(|path| learning::read_json(Path::new(path), "understanding signals"))
                .transpose()?
                .unwrap_or_else(|| serde_json::json!({}));
            let outcome = cycle.prepare(
                &packet,
                &request,
                &manifest,
                &route,
                &skills,
                &signals,
                Path::new(&skills_root),
                understanding.as_deref(),
                now.as_deref(),
                &observed,
            )?;
            (outcome.value().clone(), outcome.is_blocked())
        }
        "accept-understanding" => {
            let prepared_path = take_one(&mut flags, "--prepared", true)?.expect("required");
            let receipt_path = take_one(&mut flags, "--receipt", true)?.expect("required");
            let prior_conflicts = take_one(&mut flags, "--prior-conflicts", false)?
                .as_deref()
                .unwrap_or("0")
                .parse::<u64>()
                .context("--prior-conflicts must be a non-negative integer")?;
            let prepared = learning::read_json(Path::new(&prepared_path), "PreparedDelegation")?;
            let receipt = learning::read_json(Path::new(&receipt_path), "UnderstandingReceipt")?;
            (
                crate::opus::prepared::accept_understanding(prepared, &receipt, prior_conflicts)?,
                false,
            )
        }
        "settle" => {
            let prepared_path = take_one(&mut flags, "--prepared", true)?.expect("required");
            let attempt_path = take_one(&mut flags, "--attempt", true)?.expect("required");
            let event_path = take_one(&mut flags, "--event", true)?.expect("required");
            let prepared = learning::PreparedDelegation::parse(learning::read_json(
                Path::new(&prepared_path),
                "PreparedDelegation",
            )?)?;
            let attempt = learning::read_json(Path::new(&attempt_path), "AttemptReceipt")?;
            let event = learning::read_json(Path::new(&event_path), "Root event")?;
            (cycle.settle(&prepared, &attempt, &event)?, false)
        }
        _ => bail!(usage_line(LEARNING_USAGE)),
    };
    reject_unknown_multi(&flags)?;
    print_json(&result)?;
    Ok(if blocked { 3 } else { 0 })
}

const CYCLE_USAGE: &str = "\
cycle start --packet FILE --selection-request FILE --skills-root DIR --work-class CLASS [--skill NAME]... [--manifest FILE] [--signals FILE] [--lint-rules FILE] [--cwd DIR] [--cycle-dir DIR] [--bridge-state DIR] [--state-root DIR] [--harness-bin PATH] [--harness-state DIR]
       scalens cycle status CYCLE [--json] [--bridge-state DIR]
       scalens cycle wait CYCLE [--timeout-seconds N] [--interval-seconds N] [--json] [--bridge-state DIR]
       scalens cycle accept CYCLE [--prior-conflicts N] [--bridge-state DIR]
       scalens cycle reject CYCLE --reason TEXT [--bridge-state DIR]
       scalens cycle resume CYCLE [--bridge-state DIR]
       scalens cycle continue CYCLE [--json] [--bridge-state DIR]
       scalens cycle redispatch CYCLE [--json] [--bridge-state DIR]
       scalens cycle reroute CYCLE --packet FILE --selection-request FILE --skills-root DIR --work-class CLASS [--skill NAME]... [--manifest FILE] [--signals FILE] [--lint-rules FILE] [--cwd DIR] [--cycle-dir DIR] [--bridge-state DIR] [--state-root DIR] [--harness-bin PATH] [--harness-state DIR]
       scalens cycle finish CYCLE --verdict accepted|revised|failed|abandoned --cause C --task-family F [--lesson TEXT]... [--hidden-oracle passed|failed|none] [--root-minutes N] [--commit SHA] [--bridge-state DIR]";

/// The `scalens cycle` commands that name an existing cycle first, apart from
/// `reroute`.
const CYCLE_COMMANDS: [&str; 8] = [
    "status",
    "wait",
    "accept",
    "reject",
    "resume",
    "continue",
    "redispatch",
    "finish",
];

/// `scalens cycle`: one prepared Opus delegation as one durable command
/// sequence over the manual contract (`route select`, `learning prepare`,
/// `brief lint`, `start_claude_job`, `get_claude_job`, `learning
/// accept-understanding`, `learning capture`). `start` exits 0 once the
/// understanding turn is dispatched, 1 on brief lint findings and 3 when the
/// route or the preparation blocks. `wait` exits 0 once the cycle is no longer
/// running a job and 4 when its timeout expired while the job still runs; the
/// job keeps running. `continue` is Root's one explicit continuation of an
/// interrupted execution. `redispatch` repeats a turn a subscription preflight
/// refused, and `reroute` moves its packet to a new cycle on another route,
/// with the exit codes of `start`. A refused transition and every other error
/// exit 2.
fn command_cycle(args: &[String]) -> Result<i32> {
    let Some(command) = args.first().map(String::as_str) else {
        bail!(usage_line(CYCLE_USAGE));
    };
    if command == "start" {
        return command_cycle_start(&args[1..]);
    }
    if command == "reroute" {
        return command_cycle_reroute(&args[1..]);
    }
    ensure!(CYCLE_COMMANDS.contains(&command), usage_line(CYCLE_USAGE));
    let Some(reference) = args.get(1).filter(|arg| !arg.starts_with("--")) else {
        bail!(
            "{command} needs the cycle ID or directory first\n{}",
            usage_line(CYCLE_USAGE)
        );
    };
    let json_count = args[2..]
        .iter()
        .filter(|arg| arg.as_str() == "--json")
        .count();
    ensure!(
        json_count == 0 || matches!(command, "status" | "wait" | "continue" | "redispatch"),
        "--json applies only to cycle status, cycle wait, cycle continue and cycle redispatch"
    );
    ensure!(json_count <= 1, "duplicate option: --json");
    let rest = args[2..]
        .iter()
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_multi_flags(&rest)?;
    let bridge_state = take_one(&mut flags, "--bridge-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    let dir = cycle::locate(reference, &bridge_state);
    let mut waited = None;
    let outcome = match command {
        "status" => {
            reject_unknown_multi(&flags)?;
            cycle::status(&dir)?
        }
        "wait" => {
            let (timeout, interval) = wait_options(&mut flags)?;
            reject_unknown_multi(&flags)?;
            let wait = cycle::wait(&dir, timeout, interval, &mut std::thread::sleep)?;
            waited = Some((wait.timed_out, wait.waited));
            wait.outcome
        }
        "accept" => {
            let prior_conflicts = take_one(&mut flags, "--prior-conflicts", false)?
                .as_deref()
                .unwrap_or("0")
                .parse::<u64>()
                .context("--prior-conflicts must be a non-negative integer")?;
            reject_unknown_multi(&flags)?;
            cycle::accept(&dir, prior_conflicts)?
        }
        "reject" => {
            let reason = take_one(&mut flags, "--reason", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            cycle::reject(&dir, &reason)?
        }
        "resume" => {
            reject_unknown_multi(&flags)?;
            cycle::resume(&dir)?
        }
        "continue" => {
            reject_unknown_multi(&flags)?;
            cycle::continue_execution(&dir)?
        }
        "redispatch" => {
            reject_unknown_multi(&flags)?;
            cycle::redispatch(&dir)?
        }
        _ => {
            let root_minutes = take_one(&mut flags, "--root-minutes", false)?
                .map(|value| {
                    value
                        .parse::<u64>()
                        .context("--root-minutes must be a non-negative integer")
                })
                .transpose()?;
            let request = cycle::FinishRequest {
                verdict: take_one(&mut flags, "--verdict", true)?.expect("required"),
                cause: take_one(&mut flags, "--cause", true)?.expect("required"),
                task_family: take_one(&mut flags, "--task-family", true)?.expect("required"),
                lessons: take_many(&mut flags, "--lesson"),
                hidden_oracle: take_one(&mut flags, "--hidden-oracle", false)?,
                root_minutes,
                commit: take_one(&mut flags, "--commit", false)?,
            };
            reject_unknown_multi(&flags)?;
            cycle::finish(&dir, &request)?
        }
    };
    let timed_out = waited.is_some_and(|(timed_out, _)| timed_out);
    if json_count == 1 {
        let mut report = cycle::report(&outcome);
        if let Some((timed_out, waited)) = waited {
            report["wait"] = wait_report(timed_out, waited);
        }
        print_json(&report)?;
    } else {
        print!("{}", cycle::render(&outcome));
        if let Some((true, waited)) = waited {
            println!(
                "wait: timed out after {} s; the job keeps running. Run `{PROGRAM} cycle wait {}` again.",
                waited.as_secs(),
                cycle::handle(&outcome)
            );
        }
    }
    Ok(if timed_out { 4 } else { 0 })
}

/// `--timeout-seconds` (default 1800, 0..=43200) and `--interval-seconds`
/// (default 15, 1..=300) of `cycle wait` and `opus job-wait`.
fn wait_options(flags: &mut BTreeMap<String, Vec<String>>) -> Result<(Duration, Duration)> {
    let mut seconds = |name: &str, default: u64, min: u64, max: u64| -> Result<Duration> {
        let value = match take_one(flags, name, false)? {
            Some(text) => text
                .parse::<u64>()
                .ok()
                .filter(|value| (min..=max).contains(value))
                .ok_or_else(|| anyhow!("{name} must be an integer from {min} to {max}"))?,
            None => default,
        };
        Ok(Duration::from_secs(value))
    };
    Ok((
        seconds("--timeout-seconds", 1_800, 0, 43_200)?,
        seconds("--interval-seconds", 15, 1, 300)?,
    ))
}

/// The `wait` key `cycle wait --json` and `opus job-wait` add to their report.
fn wait_report(timed_out: bool, waited: Duration) -> serde_json::Value {
    serde_json::json!({"timed_out": timed_out, "waited_seconds": waited.as_secs()})
}

fn command_cycle_start(args: &[String]) -> Result<i32> {
    let (request, rules) = cycle_start_request(args)?;
    let outcome = cycle::start(&request, &rules)?;
    print_started(&outcome)
}

/// `cycle reroute CYCLE` takes the options of `cycle start` for the new cycle;
/// its `--bridge-state` also locates CYCLE.
fn command_cycle_reroute(args: &[String]) -> Result<i32> {
    let Some(reference) = args.first().filter(|arg| !arg.starts_with("--")) else {
        bail!(
            "reroute needs the cycle ID or directory first\n{}",
            usage_line(CYCLE_USAGE)
        );
    };
    let (start, rules) = cycle_start_request(&args[1..])?;
    let cycle = cycle::locate(reference, &start.bridge_state);
    let outcome = cycle::reroute(&cycle::RerouteRequest { cycle, start }, &rules)?;
    print_started(&outcome)
}

/// A new cycle as the `cycle start` options describe it, with the lint rules
/// its compiled Brief is checked against. The prepared route's harness is
/// observed here.
fn cycle_start_request(args: &[String]) -> Result<(cycle::StartRequest, brief::lint::Rules)> {
    let mut flags = parse_multi_flags(args)?;
    let packet = take_one(&mut flags, "--packet", true)?.expect("required");
    let selection_request = take_one(&mut flags, "--selection-request", true)?.expect("required");
    let skills_root = take_one(&mut flags, "--skills-root", true)?.expect("required");
    let work_class = take_one(&mut flags, "--work-class", true)?.expect("required");
    let skills = take_many(&mut flags, "--skill");
    let manifest = take_one(&mut flags, "--manifest", false)?
        .map_or_else(default_route_manifest, |path| Ok(PathBuf::from(path)))?;
    let signals = take_one(&mut flags, "--signals", false)?.map(PathBuf::from);
    let rules = read_lint_rules(take_one(&mut flags, "--lint-rules", false)?)?;
    let source_cwd = match take_one(&mut flags, "--cwd", false)? {
        Some(path) => PathBuf::from(path),
        None => env::current_dir().context("cannot read the current directory")?,
    };
    let cycle_dir = take_one(&mut flags, "--cycle-dir", false)?.map(PathBuf::from);
    let bridge_state = take_one(&mut flags, "--bridge-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    let learning_state = learning_cycle(take_one(&mut flags, "--state-root", false)?)?
        .root()
        .to_path_buf();
    let harness_bin = take_one(&mut flags, "--harness-bin", false)?;
    let harness_state = take_one(&mut flags, "--harness-state", false)?;
    reject_unknown_multi(&flags)?;
    let route_manifest = learning::read_json(&manifest, "route manifest")?;
    let route = cycle::prepared_route_id(&learning::read_json(
        Path::new(&selection_request),
        "selection request",
    )?)?;
    let observed_harness =
        observe_route_harness(&route_manifest, &route, harness_bin, harness_state)?;
    let request = cycle::StartRequest {
        packet: packet.into(),
        selection_request: selection_request.into(),
        manifest,
        skills_root: skills_root.into(),
        skills,
        signals,
        work_class,
        source_cwd,
        cycle_dir,
        bridge_state,
        learning_state,
        observed_harness,
    };
    Ok((request, rules))
}

/// Print a new cycle and return its exit code: 0 once the understanding turn
/// is dispatched, 1 on brief lint findings and 3 when the route or the
/// preparation blocks.
fn print_started(outcome: &cycle::Outcome) -> Result<i32> {
    print!("{}", cycle::render(outcome));
    Ok(
        match outcome.record.blocked.as_ref().map(|blocked| blocked.kind) {
            None => 0,
            Some(cycle::BlockKind::BriefLintFindings) => 1,
            Some(
                cycle::BlockKind::PreparationBlocked | cycle::BlockKind::RouteSelectionMismatch,
            ) => 3,
        },
    )
}

const BRIEF_USAGE: &str = "brief <compile|skeleton|decision-frame-skeleton|validate-decision-frame|validate-understanding|validate-attempt|policy|lint|lint-rules>";

/// `brief lint --kind KIND [--kind KIND] [--rules FILE] [--format text|json] FILE`:
/// exit 0 when clean, 1 with findings, 2 on an error. Every option takes a
/// value, so the one argument that is not an option or its value is FILE,
/// wherever it stands.
fn command_brief_lint(args: &[String]) -> Result<i32> {
    let usage = || {
        usage_line("brief lint --kind KIND [--kind KIND] [--rules FILE] [--format text|json] FILE")
    };
    let mut files = Vec::new();
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index].starts_with("--") {
            rest.extend(args[index..args.len().min(index + 2)].iter().cloned());
            index += 2;
        } else {
            files.push(&args[index]);
            index += 1;
        }
    }
    let [file] = files.as_slice() else {
        bail!(usage());
    };
    let mut flags = parse_multi_flags(&rest)?;
    let kinds = take_many(&mut flags, "--kind");
    let rules_path = take_one(&mut flags, "--rules", false)?;
    let format = take_one(&mut flags, "--format", false)?.unwrap_or_else(|| "text".into());
    reject_unknown_multi(&flags)?;
    ensure!(
        matches!(format.as_str(), "text" | "json"),
        "brief lint --format must be text or json"
    );
    let rules = read_lint_rules(rules_path)?;
    let brief_bytes = fs::read(file).with_context(|| format!("cannot read brief {file}"))?;
    let report = rules.lint(&brief_bytes, &kinds)?;
    if format == "json" {
        print_json(&report.to_json())?;
    } else {
        print!("{}", report.to_text(file));
    }
    Ok(if report.clean() { 0 } else { 1 })
}

/// `brief lint-rules [--rules FILE] [--state-root DIR]`: validates the rule
/// file and checks, read-only, that every cited experience row exists. Exit 1
/// when a rule cites no row or a row the store does not hold.
fn command_brief_lint_rules(args: &[String]) -> Result<i32> {
    let mut flags = parse_multi_flags(args)?;
    let rules_path = take_one(&mut flags, "--rules", false)?;
    let state_root = take_one(&mut flags, "--state-root", false)?;
    reject_unknown_multi(&flags)?;
    let rules = read_lint_rules(rules_path)?;
    let cycle = learning_cycle(state_root)?;
    let cited = rules
        .rules
        .iter()
        .flat_map(|rule| rule.evidence.iter().cloned())
        .collect::<Vec<_>>();
    let present = cited
        .iter()
        .cloned()
        .zip(cycle.experience_ids_present(&cited)?)
        .collect::<BTreeMap<_, _>>();
    println!(
        "brief lint rules v{} ({} rules, sha256 {}); evidence checked against {}",
        rules.rules_version,
        rules.rules.len(),
        &rules.digest[..12],
        cycle.root().display()
    );
    let mut incomplete = false;
    for rule in &rules.rules {
        let missing = rule
            .evidence
            .iter()
            .filter(|id| !present.get(*id).copied().unwrap_or(false))
            .cloned()
            .collect::<Vec<_>>();
        let covers = if rule.covers_cards.is_empty() {
            String::new()
        } else {
            format!("; covers {}", rule.covers_cards.join(", "))
        };
        if rule.evidence.is_empty() {
            incomplete = true;
            println!(
                "- {} ({}): cites no experience row yet; origin: {}{covers}",
                rule.id, rule.applies_to, rule.origin
            );
        } else if missing.is_empty() {
            println!(
                "- {} ({}): {} experience row(s) present{covers}",
                rule.id,
                rule.applies_to,
                rule.evidence.len()
            );
        } else {
            incomplete = true;
            println!(
                "- {} ({}): missing from the store: {}{covers}",
                rule.id,
                rule.applies_to,
                missing.join(", ")
            );
        }
    }
    Ok(if incomplete { 1 } else { 0 })
}

fn command_brief(args: &[String]) -> Result<i32> {
    let Some(command) = args.first().map(String::as_str) else {
        bail!(usage_line(BRIEF_USAGE));
    };
    match command {
        "lint" => return command_brief_lint(&args[1..]),
        "lint-rules" => return command_brief_lint_rules(&args[1..]),
        _ => {}
    }
    let mut flags = parse_multi_flags(&args[1..])?;
    let result = match command {
        "compile" => {
            let packet_path = take_one(&mut flags, "--packet", true)?.expect("required");
            let manifest_path = take_one(&mut flags, "--manifest", true)?.expect("required");
            let route = take_one(&mut flags, "--route", true)?.expect("required");
            let skills = take_many(&mut flags, "--skill");
            let skills_root = take_one(&mut flags, "--skills-root", true)?.expect("required");
            let signals_path = take_one(&mut flags, "--signals", false)?;
            let harness_bin = take_one(&mut flags, "--harness-bin", false)?;
            let harness_state = take_one(&mut flags, "--harness-state", false)?;
            let packet = brief::read_json(Path::new(&packet_path))?;
            let manifest = brief::read_json(Path::new(&manifest_path))?;
            let observed = observe_route_harness(&manifest, &route, harness_bin, harness_state)?;
            let signals = signals_path
                .as_deref()
                .map(|path| brief::read_json(Path::new(path)))
                .transpose()?
                .unwrap_or_else(|| serde_json::json!({}));
            brief::compile_brief(
                &packet,
                &manifest,
                &route,
                &skills,
                &signals,
                Path::new(&skills_root),
                &observed,
            )?
        }
        "skeleton" => {
            let packet_path = take_one(&mut flags, "--packet", false)?;
            let prepared_path = take_one(&mut flags, "--prepared", false)?;
            match (packet_path, prepared_path) {
                (Some(packet), None) => {
                    brief::understanding_skeleton(&brief::read_json(Path::new(&packet))?)?
                }
                (None, Some(prepared)) => {
                    let prepared = learning::PreparedDelegation::parse(brief::read_json(
                        Path::new(&prepared),
                    )?)?;
                    brief::understanding_skeleton_for_compiled(
                        &prepared.value()["resolved_packet"],
                        &prepared.value()["compiled_brief"],
                    )?
                }
                _ => bail!("brief skeleton requires exactly one of --packet or --prepared"),
            }
        }
        "decision-frame-skeleton" => brief::decision_frame_skeleton(),
        "validate-decision-frame" => {
            let frame_path = take_one(&mut flags, "--frame", true)?.expect("required");
            let status =
                take_one(&mut flags, "--status", false)?.unwrap_or_else(|| "aligned".to_owned());
            let frame = brief::read_json(Path::new(&frame_path))?;
            brief::validate_decision_frame(&frame, &status)?;
            serde_json::json!({"valid": true, "status": status, "frame_digest": brief::digest(&frame)?})
        }
        "validate-understanding" => {
            let receipt_path = take_one(&mut flags, "--receipt", true)?.expect("required");
            let packet_path = take_one(&mut flags, "--packet", false)?;
            let prepared_path = take_one(&mut flags, "--prepared", false)?;
            let conflicts = take_one(&mut flags, "--prior-conflicts", false)?
                .as_deref()
                .unwrap_or("0")
                .parse::<u64>()
                .context("--prior-conflicts must be a non-negative integer")?;
            let receipt = brief::read_json(Path::new(&receipt_path))?;
            match (packet_path, prepared_path) {
                (Some(packet), None) => brief::validate_understanding(
                    &receipt,
                    &brief::read_json(Path::new(&packet))?,
                    conflicts,
                )?,
                (None, Some(prepared)) => {
                    let prepared = learning::PreparedDelegation::parse(brief::read_json(
                        Path::new(&prepared),
                    )?)?;
                    brief::validate_understanding_for_compiled(
                        &receipt,
                        &prepared.value()["resolved_packet"],
                        &prepared.value()["compiled_brief"],
                        conflicts,
                    )?
                }
                _ => bail!(
                    "brief validate-understanding requires exactly one of --packet or --prepared"
                ),
            }
        }
        "validate-attempt" => {
            let receipt_path = take_one(&mut flags, "--receipt", true)?.expect("required");
            let packet_path = take_one(&mut flags, "--packet", false)?;
            let selection = take_one(&mut flags, "--lesson-selection-digest", false)?;
            let packet = packet_path
                .as_deref()
                .map(|path| brief::read_json(Path::new(path)))
                .transpose()?;
            brief::validate_attempt(
                &brief::read_json(Path::new(&receipt_path))?,
                packet.as_ref(),
                selection.as_deref(),
            )?
        }
        "policy" => {
            let signals_path = take_one(&mut flags, "--signals", true)?.expect("required");
            brief::understanding_policy(&brief::read_json(Path::new(&signals_path))?)?
        }
        _ => bail!(usage_line(BRIEF_USAGE)),
    };
    reject_unknown_multi(&flags)?;
    print_json(&result)?;
    Ok(0)
}

fn command_route(args: &[String]) -> Result<i32> {
    if args.first().map(String::as_str) == Some("select") {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Input {
            work_class: String,
            #[serde(default)]
            stated_untested_threat: bool,
            pricing_assumption: Option<String>,
            admission: Option<worker::deepseek::AdmissionRequest>,
            harness: Option<worker::deepseek::HarnessRecord>,
            reviewer: Option<ReviewerRequest>,
            candidate: Option<ReviewerRequest>,
            author_family: Option<String>,
        }
        /// An explicit reviewer identity.  The selector checks it exactly and
        /// records anything else as rejected.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ReviewerRequest {
            route_id: String,
            model: String,
            reasoning: String,
        }
        let mut flags = parse_multi_flags(&args[1..])?;
        let request = take_one(&mut flags, "--request", true)?.expect("required");
        let manifest = take_one(&mut flags, "--manifest", false)?
            .map(PathBuf::from)
            .map(Ok)
            .unwrap_or_else(default_route_manifest)?;
        reject_unknown_multi(&flags)?;
        let manifest = brief::read_json(&manifest)?;
        profiles::validate_document(&manifest)?;
        let input: Input = serde_json::from_value(brief::read_json(Path::new(&request))?)?;
        let class = routing::WorkClass::parse(&input.work_class)?;
        let mut admission = input.admission;
        if let Some(assumption) = input.pricing_assumption {
            ensure!(
                assumption == "v4-parity" && admission.is_none(),
                "use one explicit pricing basis"
            );
            admission = Some(worker::deepseek::AdmissionRequest {
                requested_route_id: routing::EXACT_BETA_ROUTE_ID.into(),
                requested_model: routing::EXACT_BETA_MODEL.into(),
                requested_endpoint: worker::deepseek::DIRECT_ENDPOINT.into(),
                requested_reasoning: routing::CHEAP_REASONING.into(),
                now: chrono::Utc::now(),
                endpoint_available: true,
                evidence: Some(worker::deepseek::user_authorized_v4_parity()),
                user_attestation: None,
            });
        }
        ensure!(
            usize::from(input.reviewer.is_some())
                + usize::from(input.candidate.is_some())
                + usize::from(admission.is_some())
                <= 1,
            "use one explicit cheap offer"
        );
        // Selection is current, even when its evidence was loaded from a file.
        if let Some(admission) = admission.as_mut() {
            admission.now = chrono::Utc::now();
        }
        let decision = admission.as_ref().map(worker::deepseek::admit_exact_beta);
        let harness = input
            .harness
            .unwrap_or_else(worker::deepseek::current_beta_harness);
        ensure!(
            input.candidate.is_none() || class == routing::WorkClass::SimpleChecked,
            "candidate is only for simple_checked"
        );
        let offer = match input.reviewer.or(input.candidate) {
            Some(reviewer) => Some(routing::CheapRouteOffer {
                route_id: reviewer.route_id,
                model: reviewer.model,
                reasoning: reviewer.reasoning,
                preferred: true,
                reason: "reviewer_requested_by_caller".to_owned(),
            }),
            None => decision
                .as_ref()
                .map(|decision| worker::deepseek::cheap_route_offer(decision, &harness)),
        };
        let selection = routing::select_with_manifest(
            &manifest,
            &routing::SelectionRequest {
                work_class: class,
                cheap_route: offer,
                stated_untested_threat: input.stated_untested_threat,
            },
        )?;
        let independence = if class == routing::WorkClass::IndependentReview {
            Some(routing::reviewer_independence(
                &manifest,
                &selection,
                input.author_family.as_deref(),
            )?)
        } else {
            None
        };
        let route_status = selection
            .route_id
            .as_deref()
            .map(|id| manifest["routes"][id]["status"].clone());
        print_json(
            &serde_json::json!({"selection":selection,"pricing_admission":decision.as_ref().map(|decision|decision.to_json()),"route_status":route_status,"independence":independence,"dispatch_authorized":false}),
        )?;
        return Ok(0);
    }
    ensure!(
        args.first().map(String::as_str) == Some("fallback"),
        usage_line(
            "route select --request PATH [--manifest PATH] | route fallback --request PATH --manifest PATH"
        )
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let request = take_one(&mut flags, "--request", true)?.expect("required");
    let manifest = take_one(&mut flags, "--manifest", true)?.expect("required");
    reject_unknown_multi(&flags)?;
    let result = routing::decide(
        &brief::read_json(Path::new(&manifest))?,
        &brief::read_json(Path::new(&request))?,
    )?;
    print_json(&result)?;
    Ok(0)
}

fn command_critic(args: &[String]) -> Result<i32> {
    ensure!(
        args.first().map(String::as_str) == Some("report"),
        usage_line("critic report --corpus PATH [--rows PATH] [--now RFC3339]")
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let corpus_path = take_one(&mut flags, "--corpus", true)?.expect("required");
    let rows_path = take_one(&mut flags, "--rows", false)?;
    let now = take_one(&mut flags, "--now", false)?
        .map(|value| {
            chrono::DateTime::parse_from_rfc3339(&value)
                .map(|value| value.with_timezone(&chrono::Utc))
                .context("--now must be RFC3339 with an offset")
        })
        .transpose()?
        .unwrap_or_else(chrono::Utc::now);
    reject_unknown_multi(&flags)?;
    let corpus = critic::read_corpus(Path::new(&corpus_path))?;
    let rows = rows_path
        .as_deref()
        .map(|path| critic::read_rows(Path::new(path)))
        .transpose()?
        .unwrap_or_default();
    print_json(&critic::build_report(&corpus, &rows, now)?)?;
    Ok(0)
}

fn command_checkpoint(args: &[String]) -> Result<i32> {
    let command = args.first().map(String::as_str).ok_or_else(|| {
        anyhow!(usage_line(
            "checkpoint <init|advance|verify|status> [options]"
        ))
    })?;
    let mut flags = parse_multi_flags(&args[1..])?;
    let checkpoint_path = take_one(&mut flags, "--checkpoint", true)?.expect("required");
    let checkpoint = Checkpoint::new(checkpoint_path);
    match command {
        "init" => {
            let run_id = take_one(&mut flags, "--run-id", true)?.expect("required");
            let route = take_one(&mut flags, "--route-manifest", true)?.expect("required");
            let epoch = take_one(&mut flags, "--epoch-receipt", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            checkpoint.init(&run_id, Path::new(&route), Path::new(&epoch))?;
        }
        "advance" => {
            let target = take_one(&mut flags, "--to", true)?.expect("required");
            let artifact = take_one(&mut flags, "--artifact-epoch", false)?;
            let evidence = take_many(&mut flags, "--evidence")
                .into_iter()
                .map(|value| {
                    let (name, path) = value
                        .split_once('=')
                        .ok_or_else(|| anyhow!("evidence must use NAME=FILE"))?;
                    ensure!(!path.is_empty(), "evidence path is empty: {name}");
                    Ok((name.to_owned(), PathBuf::from(path)))
                })
                .collect::<Result<Vec<_>>>()?;
            reject_unknown_multi(&flags)?;
            checkpoint.advance(&target, &evidence, artifact.as_deref())?;
        }
        "verify" => {
            reject_unknown_multi(&flags)?;
            print_json(&checkpoint.verify()?)?;
        }
        "status" => {
            reject_unknown_multi(&flags)?;
            std::io::stdout().write_all(&checkpoint.status_bytes()?)?;
        }
        _ => bail!(usage_line(
            "checkpoint <init|advance|verify|status> [options]"
        )),
    }
    Ok(0)
}

fn command_source(args: &[String]) -> Result<i32> {
    let command = args
        .first()
        .map(String::as_str)
        .ok_or_else(|| anyhow!(usage_line("source <epoch|snapshot> [options]")))?;
    let mut flags = parse_multi_flags(&args[1..])?;
    match command {
        "epoch" => {
            let source_path = take_one(&mut flags, "--source", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            println!("{}", source::source_epoch(Path::new(&source_path))?);
        }
        "snapshot" => {
            let source_path = take_one(&mut flags, "--source", true)?.expect("required");
            let state_dir = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let workspace_id = take_one(&mut flags, "--workspace-id", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let source_cwd = canonical_dir(&source_path, "source")?;
            let source_root = git_project(&source_path)?;
            let state_dir = canonical_for_creation(Path::new(&state_dir))?;
            ensure_disjoint(&source_root, &state_dir)?;
            create_private_dir_all(&state_dir)?;
            let state_dir = state_dir.canonicalize()?;
            ensure_disjoint(&source_root, &state_dir)?;
            let snapshot = source::create_snapshot(&source_cwd, &state_dir, &workspace_id)?;
            print_json(&snapshot)?;
        }
        _ => bail!(usage_line("source <epoch|snapshot> [options]")),
    }
    Ok(0)
}

fn command_worker(args: &[String]) -> Result<i32> {
    match args.first().map(String::as_str) {
        Some("preflight-evaluate") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let path = take_one(&mut flags, "--request", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let request = learning::read_json(Path::new(&path), "worker preflight facts")?;
            let decision = worker::preflight::evaluate(&request).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&decision)?);
            Ok(if decision["decision"] == "admit" {
                0
            } else {
                3
            })
        }
        Some("pilot-prepare") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let path = take_one(&mut flags, "--request", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let request = learning::read_json(Path::new(&path), "pilot preparation request")?;
            match worker::pilot_preparation::prepare_pilot(&request) {
                Ok(preparation) => {
                    print_json(&preparation)?;
                    Ok(0)
                }
                // The refusal carries its frozen class, and stdout stays empty.
                Err(refusal) => {
                    eprintln!("{refusal}");
                    Ok(2)
                }
            }
        }
        Some("deepseek") => command_deepseek_worker(&args[1..]),
        Some("deepseek-probe") => command_deepseek_probe(&args[1..]),
        Some("luna") => command_luna_worker(&args[1..]),
        Some("opencode") => command_opencode_worker(&args[1..]),
        _ => bail!(usage_line(
            "worker <deepseek|deepseek-probe|luna|opencode|pilot-prepare|preflight-evaluate> [options]"
        )),
    }
}

fn command_deepseek_probe(args: &[String]) -> Result<i32> {
    let mut flags = parse_multi_flags(args)?;
    let request = worker::deepseek::ContainmentProbeRequest {
        credential_source: take_one(&mut flags, "--credential-source", true)?
            .expect("required")
            .into(),
        credential_link: take_one(&mut flags, "--credential-link", true)?
            .expect("required")
            .into(),
        hardlink_probe: take_one(&mut flags, "--hardlink-probe", true)?
            .expect("required")
            .into(),
        write_probe: take_one(&mut flags, "--write-probe", true)?
            .expect("required")
            .into(),
        nono_bin: take_one(&mut flags, "--nono-bin", true)?
            .expect("required")
            .into(),
        scrub_module: take_one(&mut flags, "--scrub-module", true)?
            .expect("required")
            .into(),
        worker_skill_dir: take_one(&mut flags, "--worker-skill-dir", true)?
            .expect("required")
            .into(),
        credential_env_name: take_one(&mut flags, "--credential-env-name", true)?
            .expect("required"),
        allowed_domain: take_one(&mut flags, "--allowed-domain", true)?.expect("required"),
    };
    reject_unknown_multi(&flags)?;
    match worker::deepseek::execute_containment_probe(&request) {
        Ok(()) => Ok(0),
        Err(cause) => {
            eprintln!("deepseek-containment-probe: {cause}");
            Ok(cause.exit_code())
        }
    }
}

fn command_deepseek_worker(args: &[String]) -> Result<i32> {
    let mut workspace = None;
    let mut control_dir = None;
    let mut project_root = None;
    let mut route = None;
    let mut permission = worker::deepseek::Permission::ReadOnly;
    let mut check_only = false;
    let mut local_unsafe = false;
    let mut selected_skills = Vec::new();
    let mut brief_file = None;
    let mut cache_flags = BTreeMap::new();
    let mut task_parts = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--cache-bytes" | "--disk-reserve-bytes" | "--job-headroom-bytes" => {
                ensure!(index + 1 < args.len(), "{} requires one value", args[index]);
                ensure!(
                    cache_flags
                        .insert(args[index].clone(), vec![args[index + 1].clone()])
                        .is_none(),
                    "duplicate {}",
                    args[index]
                );
                index += 2;
            }
            "--workspace" | "--control-dir" | "--project-root" | "--route" | "--skill"
            | "--brief" => {
                ensure!(index + 1 < args.len(), "{} requires one value", args[index]);
                let value = args[index + 1].clone();
                match args[index].as_str() {
                    "--workspace" => {
                        ensure!(workspace.replace(value).is_none(), "duplicate --workspace")
                    }
                    "--control-dir" => {
                        ensure!(
                            control_dir.replace(PathBuf::from(value)).is_none(),
                            "duplicate --control-dir"
                        )
                    }
                    "--project-root" => {
                        ensure!(
                            project_root.replace(PathBuf::from(value)).is_none(),
                            "duplicate --project-root"
                        )
                    }
                    "--route" => ensure!(route.replace(value).is_none(), "duplicate --route"),
                    "--skill" => selected_skills.push(value),
                    "--brief" => {
                        ensure!(
                            brief_file.replace(PathBuf::from(value)).is_none(),
                            "duplicate --brief"
                        )
                    }
                    _ => unreachable!(),
                }
                index += 2;
            }
            "--write" => {
                permission = worker::deepseek::Permission::WorkspaceWrite;
                index += 1;
            }
            "--check" => {
                check_only = true;
                index += 1;
            }
            "--local-unsafe" => {
                local_unsafe = true;
                index += 1;
            }
            "--" => {
                task_parts.extend_from_slice(&args[index + 1..]);
                break;
            }
            value if value.starts_with('-') => bail!("unknown option: {value}"),
            _ => {
                task_parts.extend_from_slice(&args[index..]);
                break;
            }
        }
    }
    let workspace = workspace.ok_or_else(|| anyhow!("missing --workspace"))?;
    let cache_budget = take_cache_budget(&mut cache_flags)?;
    let route = match route {
        Some(value) if check_only => worker::deepseek::Route::parse_historical(&value)?,
        Some(value) => worker::deepseek::Route::parse(&value)?,
        // No default is invented: with every DSH route retired this refuses
        // before a request is built or any process starts.
        None => match worker::deepseek::Route::default_for_dispatch() {
            Ok(route) => route,
            Err(refusal) => {
                eprintln!("deepseek-worker: {refusal}");
                return Ok(refusal.exit_code());
            }
        },
    };
    let source_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| anyhow!("cannot resolve repository root from Cargo manifest"))?
        .to_path_buf();
    let mut request =
        worker::deepseek::DispatchRequest::with_defaults(PathBuf::from(workspace), source_root);
    request.cache_budget = cache_budget;
    request.control_dir = control_dir;
    request.project_root = project_root;
    request.route = route;
    request.permission = permission;
    request.check_only = check_only;
    request.local_unsafe = local_unsafe;
    request.selected_skills = selected_skills;
    request.brief_file = brief_file;
    request.task = (!task_parts.is_empty()).then(|| task_parts.join(" "));
    if let Some(path) = env::var_os("DEEPSEEK_HARNESS_DIR") {
        request.harness_root = PathBuf::from(path);
    }
    match worker::deepseek::dispatch(&request) {
        Ok(worker::deepseek::DispatchOutcome::Checked {
            output,
            lifecycle_error,
            ..
        }) => {
            print!("{output}");
            if let Some(note) = lifecycle_error {
                eprintln!("deepseek-worker cache lifecycle: {note}");
            }
            Ok(0)
        }
        Ok(worker::deepseek::DispatchOutcome::Launched {
            stdout,
            stderr,
            status,
            lifecycle_error,
            ..
        }) => {
            std::io::stdout().write_all(&stdout)?;
            std::io::stderr().write_all(&stderr)?;
            if let Some(note) = lifecycle_error {
                eprintln!("deepseek-worker cache lifecycle: {note}");
            }
            Ok(status)
        }
        Err(cause) => {
            eprintln!("deepseek-worker: {cause}");
            Ok(cause.exit_code())
        }
    }
}

fn command_credential(args: &[String]) -> Result<i32> {
    ensure!(
        args.first().map(String::as_str) == Some("opencode-provider-key"),
        usage_line("credential opencode-provider-key --provider NAME [--auth-file FILE]")
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let provider = take_one(&mut flags, "--provider", true)?.expect("required");
    let auth_file = take_one(&mut flags, "--auth-file", false)?
        .map(PathBuf::from)
        .unwrap_or_else(default_opencode_auth_file);
    reject_unknown_multi(&flags)?;
    match credentials::opencode_provider_key(&provider, &auth_file) {
        Ok(key) => {
            print!("{key}");
            Ok(0)
        }
        Err(cause) => {
            eprintln!("opencode-auth-key: {cause}");
            Ok(1)
        }
    }
}

fn command_profiles(args: &[String]) -> Result<i32> {
    ensure!(
        args.first().map(String::as_str) == Some("validate"),
        usage_line("profiles validate --manifest FILE")
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let manifest = take_one(&mut flags, "--manifest", true)?.expect("required");
    reject_unknown_multi(&flags)?;
    profiles::validate(Path::new(&manifest))?;
    println!("{PROGRAM}: profiles valid");
    Ok(0)
}

/// `scalens models status|sync`: the model registry against the free host
/// catalogs and the models the bridge observed.  Neither calls a provider or
/// spends a token; only `sync --apply` writes, and only the manifest.
fn command_models(args: &[String]) -> Result<i32> {
    let usage = || {
        usage_line(
            "models <status [--json] | sync --manifest FILE [--apply]> [--manifest FILE] [--bridge-state DIR] [--codex-bin FILE] [--opencode-bin FILE]",
        )
    };
    let action = args.first().map(String::as_str);
    ensure!(matches!(action, Some("status" | "sync")), usage());
    let switch = |name: &str| args[1..].iter().filter(|arg| arg.as_str() == name).count();
    ensure!(switch("--json") <= 1 && switch("--apply") <= 1, usage());
    let json_output = switch("--json") == 1;
    let apply = switch("--apply") == 1;
    ensure!(action == Some("sync") || !apply, usage());
    let rest = args[1..]
        .iter()
        .filter(|arg| !matches!(arg.as_str(), "--json" | "--apply"))
        .cloned()
        .collect::<Vec<_>>();
    let mut flags = parse_multi_flags(&rest)?;
    let manifest_path = match take_one(&mut flags, "--manifest", action == Some("sync"))? {
        Some(path) => PathBuf::from(path),
        None => default_route_manifest()?,
    };
    let state = take_one(&mut flags, "--bridge-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    let codex_bin = take_one(&mut flags, "--codex-bin", false)?
        .map(PathBuf::from)
        .or_else(|| executable_on_path("codex"));
    let opencode_bin = take_one(&mut flags, "--opencode-bin", false)?
        .map(PathBuf::from)
        .or_else(|| executable_on_path("opencode"));
    reject_unknown_multi(&flags)?;

    let manifest = brief::read_json(&manifest_path)?;
    let registry = models::Registry::from_manifest(&manifest)?;
    let observed = alias_observations(&registry, &state)?;
    let codex = match &codex_bin {
        Some(binary) => worker::luna::observed_codex_catalog(&manifest, binary, &state),
        None => Err("codex is not on PATH; pass --codex-bin".to_owned()),
    };
    let opencode = match &opencode_bin {
        Some(binary) => worker::opencode::observed_catalog(&manifest, binary, &state),
        None => Err("opencode is not on PATH; pass --opencode-bin".to_owned()),
    };
    let catalogs = models::HostCatalogs {
        codex: codex.as_ref().map_err(Clone::clone),
        opencode: opencode.as_deref().map_err(Clone::clone),
    };
    if action == Some("status") {
        let report = registry.status_report(&catalogs, &observed);
        if json_output {
            print_json(&report)?;
        } else {
            print!("{}", models_status_text(&report));
        }
        return Ok(0);
    }
    let patch = registry.sync_patch(&registry.sync_targets(&catalogs, &observed));
    if apply && !patch.is_empty() {
        apply_model_sync(&manifest_path, &manifest, &patch)?;
    }
    print_json(&serde_json::json!({
        "schema_version": 1,
        "command": "models.sync",
        "manifest": manifest_path,
        "applied": apply && !patch.is_empty(),
        "patch": patch,
    }))?;
    Ok(0)
}

fn executable_on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(name))
        .find(|path| {
            fs::metadata(path)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

/// The newest exact ID Claude Code resolved from each family alias, from the
/// bridge job records.  Exact, revision and prepared turns ran on an ID fixed
/// beforehand, so they say nothing about what the alias means today.
fn alias_observations(
    registry: &models::Registry,
    state: &Path,
) -> Result<BTreeMap<String, models::Observation>> {
    let mut observed = BTreeMap::new();
    for job in opus::jobs::observed_models(state)
        .map_err(|error| anyhow!("{}: {}", error.code, error.message))?
        .into_iter()
        .filter(|job| job.alias_resolved)
    {
        for model in &job.models {
            let Some(family) = registry.family_of(model) else {
                continue;
            };
            if matches!(
                registry.family(family).map(models::Family::resolver),
                Some(models::Resolver::ClaudeAlias { .. })
            ) {
                observed.insert(
                    family.to_owned(),
                    models::Observation {
                        model: model.clone(),
                        at: job.at.clone(),
                        source: format!("bridge job {}", job.job_id),
                    },
                );
            }
        }
    }
    Ok(observed)
}

fn models_status_text(report: &serde_json::Value) -> String {
    let mut text = format!(
        "{PROGRAM} models status: {} (no provider calls)\n",
        report["status"].as_str().unwrap_or("unknown")
    );
    for family in report["families"].as_array().into_iter().flatten() {
        let host = &family["host"];
        let host = match host["latest"].as_str() {
            Some(latest) => latest.to_owned(),
            None => format!(
                "{} ({})",
                host["status"].as_str().unwrap_or_default(),
                host["detail"].as_str().unwrap_or_default()
            ),
        };
        let observed = match family["observed"]["model"].as_str() {
            Some(model) => format!(
                "{model} at {}",
                family["observed"]["at"].as_str().unwrap_or_default()
            ),
            None => "none".to_owned(),
        };
        text.push_str(&format!(
            "  {}: registry {}; host {host}; observed {observed}; {}\n",
            family["family"].as_str().unwrap_or_default(),
            family["registry_latest"].as_str().unwrap_or_default(),
            family["status"].as_str().unwrap_or_default(),
        ));
        for drift in family["drift"].as_array().into_iter().flatten() {
            text.push_str(&format!(
                "    drift: {} names {}, registry {}\n",
                drift["source"].as_str().unwrap_or_default(),
                drift["observed"].as_str().unwrap_or_default(),
                drift["registry_latest"].as_str().unwrap_or_default(),
            ));
        }
    }
    if report["status"] == "drift" {
        text.push_str(&format!(
            "Nothing to migrate. When convenient, Root reviews the drift and runs {PROGRAM} models sync --manifest FILE --apply.\n"
        ));
    }
    text
}

/// Write the `latest` changes of `patch` into the manifest file, and nothing
/// else.
///
/// Root-only: the manifest must be a regular file inside a Git checkout, and
/// never inside a bridge-owned worktree or a Worker cell, so a delegated
/// Worker cannot move the registry.  Each change replaces exactly one
/// `"latest": "<previous>"` occurrence; the result must parse to the old
/// manifest with only those values changed and must pass the validator before
/// it atomically replaces the file.
fn apply_model_sync(
    path: &Path,
    manifest: &serde_json::Value,
    patch: &[serde_json::Value],
) -> Result<()> {
    let metadata =
        fs::symlink_metadata(path).with_context(|| format!("cannot inspect {}", path.display()))?;
    ensure!(
        metadata.file_type().is_file(),
        "models sync --apply refuses {}: not a regular file",
        path.display()
    );
    let canonical = path.canonicalize()?;
    let directory = canonical
        .parent()
        .ok_or_else(|| anyhow!("the manifest has no directory"))?;
    let inside = trusted_git::command(directory)
        .map_err(|cause| anyhow!(cause))?
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .context("cannot run git")?;
    ensure!(
        inside.status.success() && String::from_utf8_lossy(&inside.stdout).trim() == "true",
        "models sync --apply refuses {}: not inside a Git checkout",
        path.display()
    );
    let bridge_state = opus::profile::ProfileStore::default_local().state_dir;
    let bridge_state = bridge_state.canonicalize().unwrap_or(bridge_state);
    ensure!(
        !canonical.starts_with(&bridge_state)
            && !canonical
                .ancestors()
                .any(|ancestor| ancestor.join(worker::luna::CELL_PROVENANCE_MARKER).exists()),
        "models sync --apply is Root-only and refuses a manifest inside a bridge worktree or Worker cell"
    );
    let mut text = fs::read_to_string(&canonical)?;
    let mut expected = manifest.clone();
    for operation in patch {
        let family = operation["path"]
            .as_str()
            .and_then(|pointer| pointer.strip_prefix("/modelFamilies/"))
            .and_then(|rest| rest.strip_suffix("/latest"))
            .ok_or_else(|| anyhow!("unsupported sync operation"))?;
        let (Some(previous), Some(value)) =
            (operation["previous"].as_str(), operation["value"].as_str())
        else {
            bail!("unsupported sync operation");
        };
        let needle = format!("\"latest\": \"{previous}\"");
        ensure!(
            text.matches(&needle).count() == 1,
            "models sync --apply needs exactly one {needle} in {}",
            path.display()
        );
        text = text.replacen(&needle, &format!("\"latest\": \"{value}\""), 1);
        expected["modelFamilies"][family]["latest"] = serde_json::json!(value);
    }
    let written: serde_json::Value = serde_json::from_str(&text)?;
    ensure!(
        written == expected,
        "models sync --apply would change more than the latest values"
    );
    profiles::validate_document(&written)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(text.as_bytes())?;
    temporary.as_file().sync_all()?;
    fs::set_permissions(temporary.path(), metadata.permissions())?;
    temporary
        .persist(&canonical)
        .map_err(|cause| anyhow!("cannot replace {}: {}", path.display(), cause.error))?;
    Ok(())
}

/// The doctor's model line: amber when an observed model differs from the
/// registry.  It reads only the manifest and the bridge job records, so it
/// executes nothing and never changes readiness.
fn doctor_models_line(manifest: &Path, state: &Path) -> serde_json::Value {
    let report = brief::read_json(manifest)
        .map_err(anyhow::Error::from)
        .and_then(|manifest| Ok(models::Registry::from_manifest(&manifest)?))
        .and_then(|registry| {
            let observed = alias_observations(&registry, state)?;
            let unread = || {
                "the doctor never reads host model catalogs; see scalens models status".to_owned()
            };
            Ok(registry.status_report(
                &models::HostCatalogs {
                    codex: Err(unread()),
                    opencode: Err(unread()),
                },
                &observed,
            ))
        });
    match report {
        Ok(report) if report["status"] == "drift" => {
            let drift = report["families"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|family| family["drift"].as_array().cloned().unwrap_or_default())
                .collect::<Vec<_>>();
            let detail = drift
                .iter()
                .map(|drift| {
                    format!(
                        "{} registry {}, observed {}",
                        drift["family"].as_str().unwrap_or_default(),
                        drift["registry_latest"].as_str().unwrap_or_default(),
                        drift["observed"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            serde_json::json!({
                "status": "amber",
                "detail": format!("{detail}; nothing to migrate, Root reviews {PROGRAM} models status and runs models sync --apply when convenient"),
                "drift": drift,
            })
        }
        Ok(_) => serde_json::json!({
            "status": "green",
            "detail": "every model the bridge observed from a family alias is the registry latest",
            "drift": [],
        }),
        Err(cause) => serde_json::json!({
            "status": "amber",
            "detail": format!("model registry status is unreadable: {cause:#}"),
            "drift": [],
        }),
    }
}

fn command_activate(args: &[String]) -> Result<i32> {
    let mode = match args.first().map(String::as_str) {
        Some("--check") => activation::ActivationMode::Check,
        Some("--apply") => activation::ActivationMode::Apply,
        _ => bail!(usage_line(
            "activate <--check|--apply> [--repository-root DIR] [--codex-root DIR]"
        )),
    };
    let mut flags = parse_multi_flags(&args[1..])?;
    let repository_root = take_one(&mut flags, "--repository-root", false)?
        .map(PathBuf::from)
        .unwrap_or_else(default_repository_root);
    let codex_root = take_one(&mut flags, "--codex-root", false)?
        .map(PathBuf::from)
        .unwrap_or_else(default_codex_root);
    reject_unknown_multi(&flags)?;
    let report = activation::activate(&activation::ActivationRequest {
        repository_root,
        codex_root,
        mode,
    })?;
    print_json(&report)?;
    Ok(0)
}

fn command_storage(args: &[String]) -> Result<i32> {
    if args.first().map(String::as_str) == Some("cells") {
        return command_cell_storage(&args[1..]);
    }
    let action = args.first().map(String::as_str);
    ensure!(
        matches!(action, Some("plan" | "enforce")),
        usage_line(
            "storage <plan|enforce> --state-dir DIR --source-root DIR [--cache-bytes N --disk-reserve-bytes N --job-headroom-bytes N]"
        )
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let state = take_one(&mut flags, "--state-dir", true)?.expect("required");
    let source = take_one(&mut flags, "--source-root", true)?.expect("required");
    let budget = take_cache_budget(&mut flags)?;
    reject_unknown_multi(&flags)?;
    let report = if action == Some("plan") {
        crate::storage::plan(Path::new(&state), Some(Path::new(&source)), budget)?
    } else {
        crate::storage::enforce(Path::new(&state), Some(Path::new(&source)), budget)?
    };
    print_json(&report.to_json())?;
    Ok(if report.decision == crate::storage::Admission::Admit {
        0
    } else {
        3
    })
}

fn take_cache_budget(
    flags: &mut BTreeMap<String, Vec<String>>,
) -> Result<crate::storage::CacheBudget> {
    let mut budget = crate::storage::CacheBudget::default();
    for (name, value) in [
        ("--cache-bytes", &mut budget.cache_bytes),
        ("--disk-reserve-bytes", &mut budget.disk_reserve_bytes),
        ("--job-headroom-bytes", &mut budget.job_headroom_bytes),
    ] {
        if let Some(text) = take_one(flags, name, false)? {
            *value = text
                .parse::<u64>()
                .with_context(|| format!("{name} requires unsigned bytes"))?;
        }
    }
    Ok(budget)
}

fn command_cell_storage(args: &[String]) -> Result<i32> {
    let action = args.first().map(String::as_str);
    ensure!(
        matches!(action, Some("plan" | "enforce")),
        usage_line(
            "storage cells <plan|enforce> --store-root DIR --source-root DIR [--cell-root DIR] [--cache-bytes N --disk-reserve-bytes N --job-headroom-bytes N]"
        )
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let store_root = take_one(&mut flags, "--store-root", true)?
        .expect("required")
        .into();
    let source_root = Some(
        take_one(&mut flags, "--source-root", true)?
            .expect("required")
            .into(),
    );
    let cell_root = take_one(&mut flags, "--cell-root", false)?.map(PathBuf::from);
    let budget = take_cache_budget(&mut flags)?;
    reject_unknown_multi(&flags)?;
    let request = crate::storage::cells::CellAdmission {
        store_root,
        source_root,
        cell_root,
        budget,
    };
    let result = if action == Some("plan") {
        crate::storage::cells::plan(&request)
    } else {
        crate::storage::cells::admit(&request)
    };
    match result {
        Ok(report) => {
            print_json(&report.to_json())?;
            Ok(if report.decision == crate::storage::Admission::Admit {
                0
            } else {
                3
            })
        }
        Err(cause) => {
            print_json(&serde_json::json!({"ok": false, "error": cause.as_json()}))?;
            Ok(if cause.code == "cache_budget_exceeded" {
                3
            } else {
                2
            })
        }
    }
}

fn command_opus(args: &[String]) -> Result<i32> {
    match args.first().map(String::as_str) {
        Some("workspace-history") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let request = take_one(&mut flags, "--request", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let binding = serde_json::from_slice(&fs::read(request)?)?;
            match opus::workspace_history::read_delta(Path::new(&state), &binding) {
                Ok(value) => {
                    print_json(&value)?;
                    Ok(0)
                }
                Err(error) => {
                    print_json(&serde_json::json!({"ok":false,"error":error.as_json()}))?;
                    Ok(2)
                }
            }
        }
        Some("mcp") => {
            ensure!(args.len() == 1, usage_line("opus mcp"));
            opus::mcp::run_stdio()?;
            Ok(0)
        }
        Some("failures") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state = take_one(&mut flags, "--state-dir", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            print_json(&opus::jobs::failure_backlog(Path::new(&state))?)?;
            Ok(0)
        }
        Some("open-jobs") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state = take_one(&mut flags, "--state-dir", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            print_json(&opus::jobs::open_jobs(Path::new(&state))?)?;
            Ok(0)
        }
        Some("review-failure") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let job = take_one(&mut flags, "--job-id", true)?.expect("required");
            let review = take_one(&mut flags, "--review", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let review = serde_json::from_slice(&std::fs::read(review)?)?;
            print_json(&opus::jobs::review_failure(
                Path::new(&state),
                &job,
                review,
            )?)?;
            Ok(0)
        }
        Some("job-run") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state_dir = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let job_id = take_one(&mut flags, "--job-id", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            opus::jobs::run(std::path::Path::new(&state_dir), &job_id)?;
            Ok(0)
        }
        // Exit 0 once the job is terminal, 4 when the timeout expired while it
        // is still queued or running; the job keeps running.
        Some("job-wait") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state_dir = take_one(&mut flags, "--state-dir", false)?.map_or_else(
                || opus::profile::ProfileStore::default_local().state_dir,
                PathBuf::from,
            );
            let job_id = take_one(&mut flags, "--job-id", true)?.expect("required");
            let (timeout, interval) = wait_options(&mut flags)?;
            reject_unknown_multi(&flags)?;
            let (mut job, timed_out, waited) = opus::jobs::wait(
                &state_dir,
                &job_id,
                timeout,
                interval,
                &mut std::thread::sleep,
            )?;
            job["wait"] = wait_report(timed_out, waited);
            print_json(&job)?;
            Ok(if timed_out { 4 } else { 0 })
        }
        Some("execute") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state_dir = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let request = take_one(&mut flags, "--request", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            // The same delegation argument object run_claude_task receives.
            let arguments: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&fs::read(request)?)?;
            let profile_store = opus::profile::ProfileStore::new(state_dir);
            let mut service = opus::execution::ExecutionService::new(profile_store.clone());
            let result = profile_store
                .initialize()
                .and_then(|()| service.execute(&arguments));
            match result {
                Ok(value) => {
                    print_json(&value)?;
                    Ok(0)
                }
                Err(error) => {
                    print_json(&serde_json::json!({"ok": false, "error": error.as_json()}))?;
                    Ok(2)
                }
            }
        }
        Some("e3-complete") => {
            let mut flags = parse_multi_flags(&args[1..])?;
            let state_dir = take_one(&mut flags, "--state-dir", true)?.expect("required");
            let job_id = take_one(&mut flags, "--job-id", true)?.expect("required");
            let worker_id = take_one(&mut flags, "--worker-id", true)?.expect("required");
            reject_unknown_multi(&flags)?;
            let result = opus::e3::complete_e3_fixture_job(state_dir, &job_id, &worker_id)?;
            print_json(&result)?;
            Ok(0)
        }
        _ => bail!(usage_line(
            "opus <mcp|failures|open-jobs|review-failure|execute|job-run|job-wait|e3-complete|workspace-history> [--state-dir DIR --job-id UUID --review FILE --request FILE --worker-id ID --timeout-seconds N --interval-seconds N]"
        )),
    }
}

fn default_repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("Preview app must stay two levels below the repository root")
        .to_path_buf()
}

fn default_codex_root() -> PathBuf {
    env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")))
        .expect("CODEX_HOME or HOME must be set")
}

fn command_validate(args: &[String]) -> Result<i32> {
    let command = args
        .first()
        .map(String::as_str)
        .ok_or_else(|| anyhow!(usage_line("validate <skill|json|repository> PATH")))?;
    ensure!(
        args.len() == 2,
        usage_line("validate <skill|json|repository> PATH")
    );
    match command {
        "skill" => validation::skill(Path::new(&args[1]))?,
        "json" => validation::json_file(Path::new(&args[1]))?,
        "repository" => validation::repository(Path::new(&args[1]))?,
        _ => bail!(usage_line("validate <skill|json|repository> PATH")),
    }
    Ok(0)
}

fn command_receipt(args: &[String]) -> Result<i32> {
    ensure!(
        args.first().map(String::as_str) == Some("project-attribution"),
        usage_line(
            "receipt project-attribution --workspace DIR [--receipt-dir DIR] [--project-root DIR]"
        )
    );
    let mut flags = parse_multi_flags(&args[1..])?;
    let workspace = take_one(&mut flags, "--workspace", true)?.expect("required");
    let receipt_dir = take_one(&mut flags, "--receipt-dir", false)?.map(PathBuf::from);
    let project_root = take_one(&mut flags, "--project-root", false)?.map(PathBuf::from);
    reject_unknown_multi(&flags)?;
    attribution::write_project_attribution(
        Path::new(&workspace),
        receipt_dir.as_deref(),
        project_root.as_deref(),
    )?;
    Ok(0)
}

fn command_luna_worker(args: &[String]) -> Result<i32> {
    let mut flags = parse_multi_flags(args)?;
    let packet = take_one(&mut flags, "--packet", true)?.expect("required");
    let context = take_one(&mut flags, "--context", true)?.expect("required");
    let skills = take_many(&mut flags, "--skill");
    ensure!(!skills.is_empty(), "at least one --skill is required");
    let gate_bundle = take_one(&mut flags, "--gate-bundle", true)?.expect("required");
    let prompt = take_one(&mut flags, "--prompt", true)?.expect("required");
    let output_schema = take_one(&mut flags, "--output-schema", true)?.expect("required");
    let parent_packet_digest =
        take_one(&mut flags, "--parent-packet-digest", true)?.expect("required");
    let receipt = take_one(&mut flags, "--receipt", true)?.expect("required");
    let reasoning = take_one(&mut flags, "--reasoning", false)?;
    let route_id = take_one(&mut flags, "--route", false)?;
    let manifest = take_one(&mut flags, "--manifest", false)?
        .map(PathBuf::from)
        .map(Ok)
        .unwrap_or_else(default_route_manifest)?;
    let timeout = take_one(&mut flags, "--timeout-s", false)?
        .map(|value| {
            value
                .parse::<u64>()
                .context("--timeout-s must be an integer")
        })
        .transpose()?
        .unwrap_or(300);
    let sessions_root = take_one(&mut flags, "--sessions-root", false)?
        .map(PathBuf::from)
        .unwrap_or_else(default_sessions_root);
    // The configured launcher is used as given: the runner resolves, hashes
    // and probes the native executable behind it before anything runs.
    let codex_binary = take_one(&mut flags, "--codex-bin", false)?
        .map(PathBuf::from)
        .or_else(|| executable_on_path("codex"))
        .context("codex is not on PATH; pass --codex-bin")?;
    let harness_state = take_one(&mut flags, "--harness-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    let write_cell = take_one(&mut flags, "--write-cell", false)?;
    let source_root = take_one(&mut flags, "--source-root", false)?;
    let qualification = take_one(&mut flags, "--write-qualification", false)?;
    let permission_profile = take_one(&mut flags, "--permission-profile", false)?;
    reject_unknown_multi(&flags)?;
    let route_id = route_id.unwrap_or_else(|| {
        if write_cell.is_some() {
            worker::luna::DEFAULT_WRITE_ROUTE.to_owned()
        } else {
            worker::luna::DEFAULT_READ_ONLY_ROUTE.to_owned()
        }
    });
    let route = worker::luna::LunaRoute::from_manifest(&brief::read_json(&manifest)?, &route_id)?;
    // The route decides the effort.  A caller may still state it, and a
    // statement that disagrees with the route is refused rather than obeyed.
    if let Some(reasoning) = reasoning {
        ensure!(
            reasoning == route.reasoning,
            "--reasoning {reasoning} differs from route {route_id} reasoning {}",
            route.reasoning
        );
    }
    let request = worker::luna::DispatchRequest {
        packet: packet.into(),
        context: context.into(),
        skills: skills.into_iter().map(PathBuf::from).collect(),
        gate_bundle: gate_bundle.into(),
        prompt: prompt.into(),
        output_schema: output_schema.into(),
        parent_packet_digest,
        receipt: receipt.into(),
        route,
        timeout: Duration::from_secs(timeout),
        sessions_root,
        codex_binary,
        harness_state,
    };
    let outcome = if let Some(cell) = write_cell {
        let source = source_root.context("--source-root is required for isolated writes")?;
        let qualification =
            qualification.context("--write-qualification is required for isolated writes")?;
        let permission_profile =
            permission_profile.context("--permission-profile is required for isolated writes")?;
        let project = worker::luna::TargetProject::open(Path::new(&source))?;
        let cell = worker::luna::WritableCell::open_for_target(&project, Path::new(&cell))?;
        let qualification = serde_json::from_value(brief::read_json(Path::new(&qualification))?)?;
        worker::luna::dispatch_isolated_write(&worker::luna::IsolatedWriteRequest {
            dispatch: request,
            cell,
            permission_profile,
            qualification: Some(qualification),
        })
    } else {
        ensure!(
            source_root.is_none() && qualification.is_none() && permission_profile.is_none(),
            "isolated write flags require --write-cell"
        );
        worker::luna::dispatch(&request)
    };
    match outcome {
        Ok(receipt) => {
            print_json(&receipt)?;
            Ok(0)
        }
        Err(cause) => {
            eprintln!("luna-runner: {cause}");
            Ok(1)
        }
    }
}

fn command_opencode_worker(args: &[String]) -> Result<i32> {
    let ParsedOpenCodeFlags {
        options: mut flags,
        route,
    } = parse_opencode_flags(args)?;
    let opencode_binary =
        PathBuf::from(take_one(&mut flags, "--opencode-bin", true)?.expect("required"));
    let database = PathBuf::from(take_one(&mut flags, "--db", true)?.expect("required"));
    let session_id = take_one(&mut flags, "--session-id", true)?.expect("required");
    let prompt = take_one(&mut flags, "--prompt", true)?.expect("required");
    let receipt = PathBuf::from(take_one(&mut flags, "--receipt", true)?.expect("required"));
    let failure_receipt = take_one(&mut flags, "--failure-receipt", false)?.map(PathBuf::from);
    let timeout = take_one(&mut flags, "--timeout-s", false)?
        .map(|value| {
            value
                .parse::<u64>()
                .context("--timeout-s must be an integer")
        })
        .transpose()?
        .unwrap_or(900);
    let harness_state = take_one(&mut flags, "--harness-state", false)?.map_or_else(
        || opus::profile::ProfileStore::default_local().state_dir,
        PathBuf::from,
    );
    reject_unknown_multi(&flags)?;
    let request = worker::opencode::RecoveryRequest {
        opencode_binary,
        database,
        session_id,
        prompt,
        receipt,
        failure_receipt,
        timeout: Duration::from_secs(timeout),
        route,
        harness_state,
    };
    match worker::opencode::recover(&request) {
        Ok(receipt) => {
            print_json(&receipt)?;
            Ok(0)
        }
        Err(cause) => {
            eprintln!("opencode-durable: {cause}");
            Ok(cause.exit_code())
        }
    }
}

fn parse_opencode_flags(args: &[String]) -> Result<ParsedOpenCodeFlags> {
    let mut flags = BTreeMap::<String, Vec<String>>::new();
    let mut route = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let flag = &args[index];
        ensure!(
            flag.starts_with("--"),
            "unknown positional argument: {flag}"
        );
        if flag == "--arg" {
            ensure!(index + 2 < args.len(), "--arg requires NAME VALUE");
            route.push((args[index + 1].clone(), args[index + 2].clone()));
            index += 3;
        } else {
            ensure!(index + 1 < args.len(), "{flag} requires one value");
            flags
                .entry(flag.clone())
                .or_default()
                .push(args[index + 1].clone());
            index += 2;
        }
    }
    Ok(ParsedOpenCodeFlags {
        options: flags,
        route,
    })
}

fn command_plan(mut flags: BTreeMap<String, String>) -> Result<()> {
    let project = git_project(&take_required(&mut flags, "--project")?)?;
    let state = resolve_state_root(flags.remove("--state-root"))?;
    reject_unknown(&flags)?;
    ensure_disjoint(&project, &state)?;
    let output = PlanOutput {
        schema_version: SCHEMA_VERSION,
        command: "p00.plan",
        status: "planned",
        project: display(&project)?,
        state_root: display(&state)?,
        stages: vec![
            PlanStage {
                sequence: 1,
                name: "git_source_preflight",
                owner: "rust",
                effect: "read_only",
            },
            PlanStage {
                sequence: 2,
                name: "immutable_dirty_source_snapshot",
                owner: "rust",
                effect: "local_snapshot",
            },
            PlanStage {
                sequence: 3,
                name: "product_alignment",
                owner: "sol+user",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 4,
                name: "economic_route",
                owner: "sol",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 5,
                name: "understanding_and_execution",
                owner: "current_scalens",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 6,
                name: "deterministic_gates_critic_and_bounded_repair",
                owner: "current_scalens+sol",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 7,
                name: "trusted_local_git_delivery",
                owner: "rust",
                effect: "one_local_commit",
            },
            PlanStage {
                sequence: 8,
                name: "closure",
                owner: "rust",
                effect: "local_receipt",
            },
        ],
        delivery: DeliveryBoundary {
            local_commit: true,
            push: false,
            pr: false,
            merge: false,
            deploy: false,
        },
        next_safe_action: format!(
            "{PROGRAM} p00 prepare --project {} --state-root {}",
            display(&project)?,
            display(&state)?
        ),
    };
    print_json(&output)
}

fn command_prepare(mut flags: BTreeMap<String, String>) -> Result<()> {
    if flags.contains_key("--project") {
        let project = take_required(&mut flags, "--project")?;
        let state_root = flags.remove("--state-root");
        reject_unknown(&flags)?;
        prepare_snapshot(&project, state_root)
    } else {
        let run_dir = take_required(&mut flags, "--run-dir")?;
        let route = take_required(&mut flags, "--route-manifest")?;
        reject_unknown(&flags)?;
        prepare_checkpoint(&run_dir, &route)
    }
}

fn prepare_snapshot(project_arg: &str, state_arg: Option<String>) -> Result<()> {
    let project = git_project(project_arg)?;
    let state_root = resolve_state_root(state_arg)?;
    ensure_disjoint(&project, &state_root)?;
    let before_epoch = source::source_epoch(&project)?;
    create_private_dir_all(&state_root)?;
    let state_root = state_root
        .canonicalize()
        .context("canonicalize created state root")?;
    ensure_disjoint(&project, &state_root)?;

    let workspace_id = uuid_v4()?;
    let run_id = workspace_id.clone();
    let run_dir = state_root.join(&run_id);
    fs::create_dir(&run_dir).with_context(|| format!("create run {}", run_dir.display()))?;
    fs::set_permissions(&run_dir, fs::Permissions::from_mode(0o700))?;

    let parsed = source::create_snapshot(&project, &run_dir, &workspace_id)?;
    let snapshot_bytes = serde_json::to_vec(&parsed)?;
    let snapshot_args = vec![
        "source.snapshot".to_owned(),
        display(&project)?,
        display(&run_dir)?,
        workspace_id.clone(),
    ];
    let snapshot_step = native_step(
        "p00_snapshot",
        &snapshot_args,
        before_epoch.as_bytes(),
        &snapshot_bytes,
    )?;
    let after_epoch = source::source_epoch(&project)?;
    ensure!(
        before_epoch == after_epoch,
        "primary source changed during snapshot"
    );

    let workspace = PathBuf::from(&parsed.path)
        .canonicalize()
        .context("canonicalize isolated workspace")?;
    ensure!(
        parsed.workspace_id == workspace_id,
        "snapshot returned a foreign workspace id"
    );
    ensure!(
        PathBuf::from(&parsed.source_root).canonicalize()? == project,
        "snapshot returned a foreign source root"
    );
    ensure!(
        PathBuf::from(&parsed.source_cwd).canonicalize()? == project,
        "snapshot returned a foreign source cwd"
    );
    ensure!(
        PathBuf::from(&parsed.cwd).canonicalize()? == workspace,
        "snapshot returned a foreign cwd"
    );
    ensure!(
        is_object_id(&parsed.baseline_commit),
        "snapshot returned an invalid baseline commit"
    );
    ensure!(
        !parsed.git_common_dir.trim().is_empty(),
        "snapshot returned a blank git common directory"
    );
    assert_snapshot_clean(&workspace, &parsed.baseline_commit)?;

    write_new(&run_dir.join(SNAPSHOT_RECEIPT), &snapshot_bytes)?;
    let before_step = native_step(
        "source_epoch_before",
        &["source.epoch".into(), display(&project)?],
        display(&project)?.as_bytes(),
        before_epoch.as_bytes(),
    )?;
    let after_step = native_step(
        "source_epoch_after",
        &["source.epoch".into(), display(&project)?],
        display(&project)?.as_bytes(),
        after_epoch.as_bytes(),
    )?;
    let epoch_receipt = SourceEpochReceipt {
        schema_version: SCHEMA_VERSION,
        before: before_epoch.clone(),
        after: after_epoch,
        before_step,
        after_step,
    };
    write_json_new(&run_dir.join(EPOCH_RECEIPT), &epoch_receipt)?;
    let run = RunReceipt {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.clone(),
        run_dir: display(&run_dir.canonicalize()?)?,
        project: display(&project)?,
        workspace: display(&workspace)?,
        baseline_commit: parsed.baseline_commit.clone(),
        workspace_id,
        source_epoch: before_epoch,
        source_epoch_receipt_sha256: sha256_file(&run_dir.join(EPOCH_RECEIPT))?,
        snapshot_receipt_sha256: sha256_file(&run_dir.join(SNAPSHOT_RECEIPT))?,
        snapshot_step,
    };
    write_json_new(&run_dir.join(RUN_RECEIPT), &run)?;

    print_json(&PrepareOutput {
        schema_version: SCHEMA_VERSION,
        command: "p00.prepare",
        status: "snapshot_prepared",
        run_id,
        run_dir: display(&run_dir.canonicalize()?)?,
        workspace: Some(display(&workspace)?),
        baseline_commit: Some(parsed.baseline_commit),
        checkpoint: None,
        next_safe_action: format!(
            "Create Product Alignment and route, then run {PROGRAM} p00 prepare --run-dir {} --route-manifest PATH",
            run_dir.display()
        ),
    })
}

fn prepare_checkpoint(run_arg: &str, route_arg: &str) -> Result<()> {
    let run_dir = canonical_dir(run_arg, "run directory")?;
    let run = verify_phase_one(&run_dir)?;
    let route_source = regular_file(route_arg, "route manifest")?;
    let workspace = PathBuf::from(&run.workspace);
    ensure!(
        !route_source.starts_with(&workspace),
        "route manifest must be outside the Worker workspace"
    );
    let route_bytes = read_bounded(&route_source, MAX_ADAPTER_OUTPUT, "route manifest")?;
    ensure!(!route_bytes.is_empty(), "route manifest must not be empty");

    let route_dest = run_dir.join(ROUTE_MANIFEST);
    if route_dest.exists() {
        ensure!(
            read_bounded(&route_dest, MAX_ADAPTER_OUTPUT, "stored route manifest")? == route_bytes,
            "stored route manifest differs from the supplied route"
        );
    } else {
        write_new(&route_dest, &route_bytes)?;
    }

    let checkpoint = run_dir.join(CHECKPOINT);
    let init_receipt = run_dir.join(CHECKPOINT_INIT_RECEIPT);
    if checkpoint.exists() || init_receipt.exists() {
        ensure!(
            checkpoint.exists() && init_receipt.exists(),
            "ambiguous partial checkpoint preparation; Root reconciliation is required"
        );
        verify_checkpoint_init(&run_dir, &run)?;
    } else {
        let args = vec![
            "checkpoint.init".into(),
            "--checkpoint".into(),
            display(&checkpoint)?,
            "--run-id".into(),
            run.run_id.clone(),
            "--route-manifest".into(),
            display(&route_dest)?,
            "--epoch-receipt".into(),
            display(&run_dir.join(EPOCH_RECEIPT))?,
        ];
        let input = [
            route_bytes.as_slice(),
            &fs::read(run_dir.join(EPOCH_RECEIPT))?,
        ]
        .concat();
        Checkpoint::new(&checkpoint).init(
            &run.run_id,
            &route_dest,
            &run_dir.join(EPOCH_RECEIPT),
        )?;
        ensure!(
            checkpoint.is_file(),
            "checkpoint init did not create its checkpoint"
        );
        let step = native_step("p00_checkpoint_init", &args, &input, &[])?;
        let receipt = CheckpointInitReceipt {
            schema_version: SCHEMA_VERSION,
            checkpoint_sha256: sha256_file(&checkpoint)?,
            route_manifest_sha256: sha256_file(&route_dest)?,
            epoch_receipt_sha256: sha256_file(&run_dir.join(EPOCH_RECEIPT))?,
            adapter: step,
        };
        write_json_new(&init_receipt, &receipt)?;
        verify_checkpoint_init(&run_dir, &run)?;
    }

    print_json(&PrepareOutput {
        schema_version: SCHEMA_VERSION,
        command: "p00.prepare",
        status: "checkpoint_initialized",
        run_id: run.run_id,
        run_dir: display(&run_dir)?,
        workspace: None,
        baseline_commit: None,
        checkpoint: Some(display(&checkpoint)?),
        next_safe_action:
            "Execute the frozen route externally and advance the checkpoint with Root-owned evidence"
                .into(),
    })
}

fn command_status(mut flags: BTreeMap<String, String>) -> Result<()> {
    let run_dir = canonical_dir(&take_required(&mut flags, "--run-dir")?, "run directory")?;
    reject_unknown(&flags)?;
    let run = verify_phase_one(&run_dir)?;
    let checkpoint = run_dir.join(CHECKPOINT);
    let init_receipt = run_dir.join(CHECKPOINT_INIT_RECEIPT);
    if !checkpoint.exists() && !init_receipt.exists() {
        return print_json(&StatusOutput {
            schema_version: SCHEMA_VERSION,
            command: "p00.status",
            run_id: run.run_id,
            run_dir: display(&run_dir)?,
            status: "snapshot_prepared".into(),
            repair_count: 0,
            active_artifact_epoch: None,
            next_safe_action: format!(
                "{PROGRAM} p00 prepare --run-dir {} --route-manifest PATH",
                run_dir.display()
            ),
        });
    }
    ensure!(
        checkpoint.exists() && init_receipt.exists(),
        "ambiguous partial checkpoint preparation; Root reconciliation is required"
    );
    verify_checkpoint_init(&run_dir, &run)?;
    let (_, verified) = verify_checkpoint_adapter(&run_dir)?;
    print_json(&StatusOutput {
        schema_version: SCHEMA_VERSION,
        command: "p00.status",
        run_id: run.run_id,
        run_dir: display(&run_dir)?,
        status: verified.state.clone(),
        repair_count: verified.repair_count,
        active_artifact_epoch: verified.active_artifact_epoch,
        next_safe_action: next_for_state(&verified.state),
    })
}

fn command_finalize(mut flags: BTreeMap<String, String>) -> Result<()> {
    let run_dir = canonical_dir(&take_required(&mut flags, "--run-dir")?, "run directory")?;
    let request_path = take_required(&mut flags, "--request")?;
    let manifest_path = take_required(&mut flags, "--artifact-manifest")?;
    let message_path = take_required(&mut flags, "--message-file")?;
    let branch_slug = take_required(&mut flags, "--branch-slug")?;
    reject_unknown(&flags)?;

    let intent_path = run_dir.join(GIT_INTENT);
    let git_receipt_path = run_dir.join(GIT_RECEIPT);
    let closure_path = run_dir.join(CLOSURE);
    let has_intent = entry_exists(&intent_path)?;
    let has_git_receipt = entry_exists(&git_receipt_path)?;
    let has_closure = entry_exists(&closure_path)?;
    if has_intent && !has_git_receipt && !has_closure {
        bail!("Git intent exists without receipt or Closure; Root reconciliation is required");
    }
    ensure!(
        !has_git_receipt || has_closure,
        "Git receipt exists without Closure; Root reconciliation is required"
    );
    ensure!(
        !has_closure || has_intent && has_git_receipt,
        "Closure lacks its immutable Git intent or receipt"
    );

    let run = verify_phase_one(&run_dir)?;
    verify_checkpoint_init(&run_dir, &run)?;
    let (checkpoint_step, verified) = verify_checkpoint_adapter(&run_dir)?;
    ensure!(
        verified.valid,
        "checkpoint verifier did not mark the checkpoint valid"
    );
    ensure!(
        verified.state == "accepted",
        "checkpoint is not accepted: {}",
        verified.state
    );
    let epoch = verified
        .active_artifact_epoch
        .clone()
        .ok_or_else(|| anyhow!("accepted checkpoint has no artifact epoch"))?;

    validate_branch_slug(&branch_slug)?;
    let request_file = regular_control_file(&request_path, &run)?;
    let manifest_file = regular_control_file(&manifest_path, &run)?;
    let message_file = regular_control_file(&message_path, &run)?;
    let checkpoint_path = run_dir.join(CHECKPOINT);
    require_terminal_request_binding(&checkpoint_path, &request_file)?;
    let manifest_bytes = read_bounded(&manifest_file, 64 * 1024 * 1024, "artifact manifest")?;
    ensure!(
        hex::encode(Sha256::digest(&manifest_bytes)) == epoch,
        "artifact manifest does not match the accepted epoch"
    );
    let manifest: git_stage::ArtifactManifest = parse_json(&manifest_bytes, "artifact manifest")?;
    ensure!(
        manifest.baseline_commit == run.baseline_commit,
        "artifact manifest baseline differs from the frozen run baseline"
    );
    let request: FinalizeRequest = parse_json(
        &read_bounded(&request_file, MAX_ADAPTER_OUTPUT, "finalize request")?,
        "finalize request",
    )?;
    ensure!(
        request.schema_version == SCHEMA_VERSION,
        "unsupported finalize request schema"
    );

    let checkpoint_sha = sha256_file(&checkpoint_path)?;
    let checkpoint_evidence = CheckpointEvidence {
        origin: EvidenceOrigin::RustNative,
        valid: verified.valid,
        state: verified.state,
        repair_count: verified.repair_count,
        active_artifact_epoch: epoch.clone(),
        last_entry_digest: verified.last_entry_digest,
        checkpoint_sha256: checkpoint_sha.clone(),
        verifier: checkpoint_step,
    };
    validate_before_git(
        &epoch,
        &checkpoint_evidence,
        &request.review,
        &request.cost,
        &request.learning_observation_handle,
        &request.unresolved_work,
    )
    .context("B6 preflight rejected finalize request before Git")?;

    let rust_executable = env::current_exe()?.canonicalize()?;
    let expected_intent = GitIntent {
        schema_version: SCHEMA_VERSION,
        run_id: run.run_id.clone(),
        project: run.project.clone(),
        workspace: run.workspace.clone(),
        baseline_commit: run.baseline_commit.clone(),
        checkpoint: file_binding(&checkpoint_path)?,
        request: file_binding(&request_file)?,
        artifact_manifest: file_binding(&manifest_file)?,
        message: file_binding(&message_file)?,
        branch_slug: branch_slug.clone(),
        source_epoch_script_sha256: None,
        git_stage_script_sha256: None,
        python_executable_sha256: None,
        rust_executable_sha256: Some(sha256_file(&rust_executable)?),
        effects: DeliveryBoundary {
            local_commit: true,
            push: false,
            pr: false,
            merge: false,
            deploy: false,
        },
    };
    let git_args = vec![
        "git-stage.commit".into(),
        "--repo".into(),
        run.workspace.clone(),
        "--primary-repo".into(),
        run.project.clone(),
        "--checkpoint".into(),
        display(&checkpoint_path)?,
        "--artifact-manifest".into(),
        display(&manifest_file)?,
        "--branch-slug".into(),
        branch_slug.clone(),
        "--message-file".into(),
        display(&message_file)?,
        "--receipt".into(),
        display(&git_receipt_path)?,
    ];
    let git_input = git_adapter_input(&checkpoint_path, &manifest_file, &message_file)?;

    if has_closure {
        ensure_stored_regular(&intent_path, "Git intent")?;
        ensure_stored_regular(&git_receipt_path, "Git receipt")?;
        ensure_stored_regular(&run_dir.join(GIT_ADAPTER_RECEIPT), "Git adapter receipt")?;
        ensure_stored_regular(&closure_path, "Closure")?;
        let intent: GitIntent = parse_json(&fs::read(&intent_path)?, "Git intent")?;
        ensure!(
            intent == expected_intent,
            "Git intent differs from the requested finalize operation"
        );
        let raw_git_bytes = fs::read(&git_receipt_path)?;
        let raw_git: serde_json::Value = parse_json(&raw_git_bytes, "raw persisted Git receipt")?;
        require_git_message_binding(&raw_git, &expected_intent)?;
        let git: GitReceipt = parse_json(&raw_git_bytes, "persisted Git receipt")?;
        let adapter: AdapterStep = parse_json(
            &fs::read(run_dir.join(GIT_ADAPTER_RECEIPT))?,
            "Git adapter receipt",
        )?;
        verify_recorded_native_step(
            &adapter,
            "p00_git_stage",
            &git_args,
            &git_input,
            &raw_git_bytes,
        )?;
        let expected = emit_closure(&ClosureCandidateInput {
            epoch,
            checkpoint: checkpoint_evidence,
            review: request.review,
            cost: request.cost,
            learning_observation_handle: request.learning_observation_handle,
            unresolved_work: request.unresolved_work,
            git,
        })?;
        let mut expected_bytes = serde_json::to_vec_pretty(&expected)?;
        expected_bytes.push(b'\n');
        let actual_bytes = read_bounded(&closure_path, MAX_ADAPTER_OUTPUT, "Closure")?;
        ensure!(
            actual_bytes == expected_bytes,
            "stored Closure differs from recomputed B6 evidence"
        );
        std::io::stdout().write_all(&actual_bytes)?;
        return Ok(());
    }

    write_json_new(&intent_path, &expected_intent)?;
    let committed = git_stage::commit(&CommitRequest {
        repo: Path::new(&run.workspace),
        primary_repo: Path::new(&run.project),
        checkpoint: &checkpoint_path,
        artifact_manifest: &manifest_file,
        branch_slug: &branch_slug,
        message_file: &message_file,
        receipt: &git_receipt_path,
    })?;
    let raw_git_bytes = fs::read(&git_receipt_path)?;
    let raw_git: serde_json::Value = parse_json(&raw_git_bytes, "raw persisted Git receipt")?;
    ensure!(
        serde_json::to_value(&committed)? == raw_git,
        "Rust Git result differs from its durable raw receipt"
    );
    require_git_message_binding(&raw_git, &expected_intent)?;
    let git: GitReceipt = parse_json(&raw_git_bytes, "persisted Git stage receipt")?;
    let step = native_step("p00_git_stage", &git_args, &git_input, &raw_git_bytes)?;
    write_json_new(&run_dir.join(GIT_ADAPTER_RECEIPT), &step)?;

    let closure = emit_closure(&ClosureCandidateInput {
        epoch,
        checkpoint: checkpoint_evidence,
        review: request.review,
        cost: request.cost,
        learning_observation_handle: request.learning_observation_handle,
        unresolved_work: request.unresolved_work,
        git,
    })?;
    let mut bytes = serde_json::to_vec_pretty(&closure)?;
    bytes.push(b'\n');
    write_new(&closure_path, &bytes)?;
    std::io::stdout().write_all(&bytes)?;
    Ok(())
}

fn verify_phase_one(run_dir: &Path) -> Result<RunReceipt> {
    ensure_stored_regular(&run_dir.join(RUN_RECEIPT), "run receipt")?;
    ensure_stored_regular(&run_dir.join(EPOCH_RECEIPT), "source epoch receipt")?;
    ensure_stored_regular(&run_dir.join(SNAPSHOT_RECEIPT), "snapshot receipt")?;
    let run: RunReceipt = parse_json(&fs::read(run_dir.join(RUN_RECEIPT))?, "run receipt")?;
    ensure!(
        run.schema_version == SCHEMA_VERSION,
        "unsupported run receipt schema"
    );
    ensure!(
        PathBuf::from(&run.run_dir).canonicalize()? == run_dir,
        "run receipt path mismatch"
    );
    let project = PathBuf::from(&run.project).canonicalize()?;
    let workspace = PathBuf::from(&run.workspace).canonicalize()?;
    ensure_disjoint(&project, run_dir)?;
    ensure!(
        workspace.starts_with(run_dir),
        "isolated workspace is outside its run directory"
    );
    ensure!(
        sha256_file(&run_dir.join(EPOCH_RECEIPT))? == run.source_epoch_receipt_sha256,
        "source epoch receipt drifted"
    );
    ensure!(
        sha256_file(&run_dir.join(SNAPSHOT_RECEIPT))? == run.snapshot_receipt_sha256,
        "snapshot receipt drifted"
    );

    let epoch: SourceEpochReceipt = parse_json(
        &fs::read(run_dir.join(EPOCH_RECEIPT))?,
        "source epoch receipt",
    )?;
    ensure!(
        epoch.schema_version == SCHEMA_VERSION
            && epoch.before == epoch.after
            && epoch.before == run.source_epoch,
        "source epoch receipt is inconsistent"
    );
    let snapshot_bytes = fs::read(run_dir.join(SNAPSHOT_RECEIPT))?;
    let source_args = vec!["source.epoch".into(), display(&project)?];
    let source_input = display(&project)?;
    verify_recorded_native_step(
        &epoch.before_step,
        "source_epoch_before",
        &source_args,
        source_input.as_bytes(),
        epoch.before.as_bytes(),
    )?;
    verify_recorded_native_step(
        &epoch.after_step,
        "source_epoch_after",
        &source_args,
        source_input.as_bytes(),
        epoch.after.as_bytes(),
    )?;
    let snapshot_args = vec![
        "source.snapshot".into(),
        display(&project)?,
        display(run_dir)?,
        run.workspace_id.clone(),
    ];
    verify_recorded_native_step(
        &run.snapshot_step,
        "p00_snapshot",
        &snapshot_args,
        epoch.before.as_bytes(),
        &snapshot_bytes,
    )?;
    let snapshot: SnapshotAdapterOutput = parse_json(&snapshot_bytes, "snapshot receipt")?;
    ensure!(
        snapshot.workspace_id == run.workspace_id,
        "snapshot workspace id mismatch"
    );
    ensure!(
        PathBuf::from(snapshot.path).canonicalize()? == workspace,
        "snapshot workspace path mismatch"
    );
    ensure!(
        snapshot.baseline_commit == run.baseline_commit,
        "snapshot baseline mismatch"
    );
    assert_baseline_exists(&workspace, &run.baseline_commit)?;
    Ok(run)
}

fn verify_checkpoint_init(run_dir: &Path, run: &RunReceipt) -> Result<()> {
    ensure_stored_regular(
        &run_dir.join(CHECKPOINT_INIT_RECEIPT),
        "checkpoint init receipt",
    )?;
    ensure_stored_regular(&run_dir.join(CHECKPOINT), "checkpoint")?;
    ensure_stored_regular(&run_dir.join(ROUTE_MANIFEST), "stored route manifest")?;
    let receipt: CheckpointInitReceipt = parse_json(
        &fs::read(run_dir.join(CHECKPOINT_INIT_RECEIPT))?,
        "checkpoint init receipt",
    )?;
    ensure!(
        receipt.schema_version == SCHEMA_VERSION,
        "unsupported checkpoint init receipt schema"
    );
    ensure!(
        is_sha256(&receipt.checkpoint_sha256),
        "checkpoint init receipt has an invalid digest"
    );
    ensure!(
        receipt.route_manifest_sha256 == sha256_file(&run_dir.join(ROUTE_MANIFEST))?,
        "route manifest changed since init"
    );
    ensure!(
        receipt.epoch_receipt_sha256 == sha256_file(&run_dir.join(EPOCH_RECEIPT))?,
        "epoch receipt changed since init"
    );
    let init_input = [
        fs::read(run_dir.join(ROUTE_MANIFEST))?,
        fs::read(run_dir.join(EPOCH_RECEIPT))?,
    ]
    .concat();
    let init_args = vec![
        "checkpoint.init".into(),
        "--checkpoint".into(),
        display(&run_dir.join(CHECKPOINT))?,
        "--run-id".into(),
        run.run_id.clone(),
        "--route-manifest".into(),
        display(&run_dir.join(ROUTE_MANIFEST))?,
        "--epoch-receipt".into(),
        display(&run_dir.join(EPOCH_RECEIPT))?,
    ];
    verify_recorded_native_step(
        &receipt.adapter,
        "p00_checkpoint_init",
        &init_args,
        &init_input,
        b"",
    )?;
    let document: serde_json::Value =
        parse_json(&fs::read(run_dir.join(CHECKPOINT))?, "checkpoint")?;
    ensure!(
        document.get("run_id").and_then(|v| v.as_str()) == Some(run.run_id.as_str()),
        "checkpoint run id mismatch"
    );
    ensure!(
        document
            .pointer("/route_manifest/sha256")
            .and_then(|v| v.as_str())
            == Some(receipt.route_manifest_sha256.as_str()),
        "checkpoint route binding mismatch"
    );
    ensure!(
        document
            .pointer("/epoch_receipt/sha256")
            .and_then(|v| v.as_str())
            == Some(receipt.epoch_receipt_sha256.as_str()),
        "checkpoint epoch binding mismatch"
    );
    Ok(())
}

fn verify_checkpoint_adapter(run_dir: &Path) -> Result<(AdapterStep, CheckpointVerifyOutput)> {
    let checkpoint = run_dir.join(CHECKPOINT);
    let input = fs::read(&checkpoint)?;
    let args = vec![
        "checkpoint.verify".into(),
        "--checkpoint".into(),
        display(&checkpoint)?,
    ];
    let value = Checkpoint::new(&checkpoint).verify()?;
    let output = serde_json::to_vec(&value)?;
    let verified: CheckpointVerifyOutput = serde_json::from_value(value)?;
    ensure!(
        verified.sequence < 1_000_000,
        "checkpoint sequence is unreasonable"
    );
    Ok((
        native_step("p00_checkpoint_verify", &args, &input, &output)?,
        verified,
    ))
}

fn verify_step_identity(step: &AdapterStep, label: &str) -> Result<()> {
    ensure!(
        step.label == label && step.exit_code == 0,
        "invalid adapter step identity for {label}"
    );
    for digest in [
        &step.executable_sha256,
        &step.script_sha256,
        &step.argv_sha256,
        &step.input_sha256,
        &step.output_sha256,
    ] {
        ensure!(is_sha256(digest), "invalid digest in adapter step {label}");
    }
    Ok(())
}

fn native_step(label: &str, args: &[String], input: &[u8], output: &[u8]) -> Result<AdapterStep> {
    let executable = env::current_exe()?.canonicalize()?;
    let executable_sha256 = sha256_file(&executable)?;
    Ok(AdapterStep {
        label: label.to_owned(),
        origin: EvidenceOrigin::RustNative,
        executable_sha256: executable_sha256.clone(),
        // Receipt v1 has this field. A native module has no script, so the
        // second binding intentionally points to the same immutable binary.
        script_sha256: executable_sha256,
        argv_sha256: sha256_bytes(&serde_json::to_vec(args)?),
        input_sha256: sha256_bytes(input),
        output_sha256: sha256_bytes(output),
        exit_code: 0,
    })
}

fn verify_recorded_native_step(
    step: &AdapterStep,
    label: &str,
    args: &[String],
    input: &[u8],
    output: &[u8],
) -> Result<()> {
    verify_step_identity(step, label)?;
    if step.origin == EvidenceOrigin::BootstrapExternal {
        // Old receipts remain readable after the Rust cutover. Their adapter
        // binaries are no longer replayed; the immutable digests stay intact.
        return Ok(());
    }
    let executable = env::current_exe()?.canonicalize()?;
    let executable_sha256 = sha256_file(&executable)?;
    ensure!(
        step.origin == EvidenceOrigin::RustNative
            && step.executable_sha256 == executable_sha256
            && step.script_sha256 == executable_sha256,
        "native Rust evidence identity drifted for {label}"
    );
    ensure!(
        step.argv_sha256 == sha256_bytes(&serde_json::to_vec(args)?),
        "stored adapter argv digest mismatch for {label}"
    );
    ensure!(
        step.input_sha256 == sha256_bytes(input),
        "stored adapter input digest mismatch for {label}"
    );
    ensure!(
        step.output_sha256 == sha256_bytes(output),
        "stored adapter output digest mismatch for {label}"
    );
    Ok(())
}

fn git_project(raw: &str) -> Result<PathBuf> {
    let supplied = PathBuf::from(raw);
    let canonical = supplied
        .canonicalize()
        .with_context(|| format!("canonicalize project {raw}"))?;
    ensure!(canonical.is_dir(), "project must be a directory");
    let mut command = crate::trusted_git::command(&canonical).map_err(anyhow::Error::msg)?;
    let output = command.args(["rev-parse", "--show-toplevel"]).output()?;
    ensure!(output.status.success(), "project is not a Git worktree");
    let top = PathBuf::from(String::from_utf8(output.stdout)?.trim()).canonicalize()?;
    let mut bare = crate::trusted_git::command(&top).map_err(anyhow::Error::msg)?;
    ensure!(
        bare.args(["rev-parse", "--is-bare-repository"])
            .output()?
            .stdout
            == b"false\n",
        "bare repositories are unsupported"
    );
    Ok(top)
}

fn default_sessions_root() -> PathBuf {
    let root = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")))
        .unwrap_or_else(|| PathBuf::from(".codex"));
    root.join("sessions")
}

fn default_opencode_auth_file() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".local/share/opencode/auth.json")
}

fn assert_snapshot_clean(workspace: &Path, baseline: &str) -> Result<()> {
    let head = git_stdout(workspace, &["rev-parse", "HEAD"])?;
    ensure!(
        head.trim() == baseline,
        "isolated workspace HEAD differs from the baseline"
    );
    ensure!(
        git_stdout(
            workspace,
            &["status", "--porcelain=v2", "--untracked-files=all"]
        )?
        .is_empty(),
        "isolated snapshot is no longer clean"
    );
    Ok(())
}

fn assert_baseline_exists(workspace: &Path, baseline: &str) -> Result<()> {
    ensure!(
        git_stdout(workspace, &["rev-parse", &format!("{baseline}^{{commit}}")])?.trim()
            == baseline,
        "snapshot baseline no longer resolves exactly"
    );
    Ok(())
}

fn git_stdout(repo: &Path, args: &[&str]) -> Result<String> {
    let output = crate::trusted_git::command(repo)
        .map_err(anyhow::Error::msg)?
        .args(args)
        .output()?;
    ensure!(output.status.success(), "Git read-only check failed");
    String::from_utf8(output.stdout).context("Git output is not UTF-8")
}

fn resolve_state_root(explicit: Option<String>) -> Result<PathBuf> {
    let raw = match explicit {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(env::var_os("HOME").ok_or_else(|| anyhow!("HOME is unavailable"))?)
            .join(".codex/state/scalens/p00"),
    };
    canonical_for_creation(&raw)
}

fn canonical_for_creation(raw: &Path) -> Result<PathBuf> {
    let absolute = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        env::current_dir()?.join(raw)
    };
    let mut tail = Vec::new();
    let mut cursor = absolute.as_path();
    while !cursor.exists() {
        let name = cursor
            .file_name()
            .ok_or_else(|| anyhow!("path has no existing ancestor"))?;
        tail.push(name.to_os_string());
        cursor = cursor
            .parent()
            .ok_or_else(|| anyhow!("path has no existing ancestor"))?;
    }
    let mut canonical = cursor.canonicalize()?;
    for name in tail.iter().rev() {
        ensure!(
            Path::new(name)
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
            "unsafe path component"
        );
        canonical.push(name);
    }
    Ok(canonical)
}

fn ensure_disjoint(first: &Path, second: &Path) -> Result<()> {
    ensure!(
        !first.starts_with(second) && !second.starts_with(first),
        "project and state paths must be disjoint"
    );
    Ok(())
}

fn create_private_dir_all(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn canonical_dir(raw: &str, label: &str) -> Result<PathBuf> {
    let supplied = PathBuf::from(raw);
    ensure!(
        !supplied.symlink_metadata()?.file_type().is_symlink(),
        "{label} must not be a symlink"
    );
    let canonical = supplied
        .canonicalize()
        .with_context(|| format!("canonicalize {label}"))?;
    ensure!(canonical.is_dir(), "{label} must be a directory");
    Ok(canonical)
}

fn regular_file(raw: &str, label: &str) -> Result<PathBuf> {
    let supplied = PathBuf::from(raw);
    ensure!(
        !supplied.symlink_metadata()?.file_type().is_symlink(),
        "{label} must not be a symlink"
    );
    let canonical = supplied
        .canonicalize()
        .with_context(|| format!("canonicalize {label}"))?;
    ensure!(canonical.is_file(), "{label} must be a regular file");
    Ok(canonical)
}

fn ensure_stored_regular(path: &Path, label: &str) -> Result<()> {
    let metadata = path.symlink_metadata()?;
    ensure!(
        metadata.file_type().is_file() && !metadata.file_type().is_symlink(),
        "{label} must be a regular non-symlink file"
    );
    Ok(())
}

fn regular_control_file(raw: &str, run: &RunReceipt) -> Result<PathBuf> {
    let path = regular_file(raw, "finalize control input")?;
    let workspace = PathBuf::from(&run.workspace);
    ensure!(
        !path.starts_with(&workspace),
        "finalize control input must be outside the Worker workspace"
    );
    Ok(path)
}

fn entry_exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn file_binding(path: &Path) -> Result<FileBinding> {
    ensure_stored_regular(path, "bound file")?;
    Ok(FileBinding {
        path: display(&path.canonicalize()?)?,
        sha256: sha256_file(path)?,
        byte_count: path.metadata()?.len(),
    })
}

fn require_terminal_request_binding(checkpoint: &Path, request: &Path) -> Result<()> {
    let document: serde_json::Value = parse_json(&fs::read(checkpoint)?, "checkpoint")?;
    let terminal = document
        .get("history")
        .and_then(|value| value.as_array())
        .and_then(|history| history.last())
        .ok_or_else(|| anyhow!("checkpoint has no terminal history entry"))?;
    ensure!(
        terminal.get("to_state").and_then(|value| value.as_str()) == Some("accepted"),
        "terminal checkpoint entry is not accepted"
    );
    let acceptance = terminal
        .pointer("/evidence/sol_acceptance")
        .ok_or_else(|| anyhow!("terminal checkpoint lacks sol_acceptance evidence"))?;
    let expected = file_binding(request)?;
    ensure!(
        acceptance.get("path").and_then(|value| value.as_str()) == Some(expected.path.as_str())
            && acceptance.get("sha256").and_then(|value| value.as_str())
                == Some(expected.sha256.as_str())
            && acceptance
                .get("byte_count")
                .and_then(|value| value.as_u64())
                == Some(expected.byte_count),
        "finalize request is not the exact terminal Root acceptance evidence"
    );
    Ok(())
}

fn git_adapter_input(checkpoint: &Path, manifest: &Path, message: &Path) -> Result<Vec<u8>> {
    let mut bound = Vec::new();
    for path in [checkpoint, manifest, message] {
        let bytes = fs::read(path)?;
        bound.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        bound.extend_from_slice(&bytes);
    }
    Ok(bound)
}

fn require_git_message_binding(raw_git: &serde_json::Value, intent: &GitIntent) -> Result<()> {
    ensure!(
        raw_git
            .get("message_sha256")
            .and_then(|value| value.as_str())
            == Some(intent.message.sha256.as_str()),
        "Git receipt commit message digest differs from immutable intent"
    );
    Ok(())
}

fn validate_branch_slug(slug: &str) -> Result<()> {
    ensure!(
        !slug.is_empty() && slug.len() <= 64,
        "branch slug length is invalid"
    );
    ensure!(
        slug.bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'.' | b'_' | b'-')),
        "branch slug contains invalid characters"
    );
    ensure!(
        slug.as_bytes()[0].is_ascii_lowercase() || slug.as_bytes()[0].is_ascii_digit(),
        "branch slug must start with a lowercase letter or digit"
    );
    ensure!(
        !slug.contains("..") && !slug.ends_with('.') && !slug.ends_with(".lock"),
        "branch slug is unsafe"
    );
    Ok(())
}

fn next_for_state(state: &str) -> String {
    match state {
        "snapshot_bound" => {
            "Record the Understanding and exact actor identity externally".to_owned()
        }
        "understanding_bound" => "Execute the first bounded attempt externally".to_owned(),
        "attempt_1_bound" | "attempt_2_bound" => {
            "Run the deterministic GateBundle externally".to_owned()
        }
        "gates_1_passed" => "Run the independent cheap Critic externally".to_owned(),
        "critic_1_bound" => "Obtain Root adjudication externally".to_owned(),
        "repair_planned" => "Execute the one authorized bounded repair externally".to_owned(),
        "gates_2_passed" => "Obtain Root acceptance externally".to_owned(),
        "accepted" => format!("Run {PROGRAM} p00 finalize with Root-owned accepted evidence"),
        _ => "Stop: checkpoint returned an unknown state".to_owned(),
    }
}

fn uuid_v4() -> Result<String> {
    let mut bytes = [0_u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn write_json_new(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    write_new(path, &bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        !path.exists(),
        "immutable receipt already exists: {}",
        path.display()
    );
    let temp = path.with_file_name(format!(
        ".{}.{}",
        path.file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("receipt"),
        uuid_v4()?
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    let link_result = fs::hard_link(&temp, path);
    let _ = fs::remove_file(&temp);
    link_result.with_context(|| format!("publish immutable receipt {}", path.display()))?;
    Ok(())
}

fn read_bounded(path: &Path, maximum: usize, label: &str) -> Result<Vec<u8>> {
    let metadata = path.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= maximum as u64,
        "{label} exceeds the size limit or is not regular"
    );
    fs::read(path).with_context(|| format!("read {label}"))
}

fn parse_json<T: for<'de> Deserialize<'de>>(bytes: &[u8], label: &str) -> Result<T> {
    serde_json::from_slice(bytes).with_context(|| format!("parse {label} JSON"))
}

fn print_json(value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(std::io::stdout().lock(), value)?;
    println!();
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(hex::encode(digest.finalize()))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn display(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| anyhow!("non-UTF-8 paths are unsupported"))
}

#[cfg(test)]
mod doctor_root_tests {
    use super::*;

    #[test]
    fn explicit_repository_survives_missing_compile_time_checkout() {
        let root = doctor_repository_root(Some("/relocated/scalens".into()), || {
            bail!("the checkout used to build this binary no longer exists")
        })
        .expect("an explicit repository must bypass the unavailable build checkout");
        assert_eq!(root, PathBuf::from("/relocated/scalens"));
    }
}

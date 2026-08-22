use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use session_command_center_preview::p00::{
    AdapterStep, CheckpointEvidence, ClosureCandidateInput, CompleteCostEvidence, EvidenceOrigin,
    GitReceipt, ReviewRequest, emit_closure, validate_before_git,
};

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

#[derive(Debug, Deserialize)]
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
    source_epoch_script_sha256: String,
    git_stage_script_sha256: String,
    python_executable_sha256: String,
    effects: DeliveryBoundary,
}

struct AdapterRun {
    stdout: Vec<u8>,
    step: AdapterStep,
}

struct FixedPaths {
    source_epoch: PathBuf,
    snapshot: PathBuf,
    checkpoint: PathBuf,
    git_stage: PathBuf,
    node: PathBuf,
    python: PathBuf,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("orch: {error:#}");
        std::process::exit(2);
    }
}

fn run() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    ensure!(args.first().map(String::as_str) == Some("p00"), usage());
    match args.get(1).map(String::as_str) {
        Some("--help") if args.len() == 2 => {
            print!("{HELP}");
            Ok(())
        }
        Some("plan") => command_plan(parse_flags(&args[2..])?),
        Some("prepare") => command_prepare(parse_flags(&args[2..])?),
        Some("status") => command_status(parse_flags(&args[2..])?),
        Some("finalize") => command_finalize(parse_flags(&args[2..])?),
        _ => bail!(usage()),
    }
}

fn usage() -> &'static str {
    "usage: orch p00 <plan|prepare|status|finalize> [options]"
}

const HELP: &str = "\
orch p00 - one bounded P00 proof path with durable receipts

Purpose: compose plan, two-phase prepare, read-only status and finalize around
the current Orch understanding/skill contracts. Product Alignment, model
dispatch, Worker/Critic execution and Sol adjudication stay external to this
command; it never widens their authority.

Start with:
  orch p00 plan --project . --state-root ../.orch-p00
      print the stage sequence and delivery boundary (read-only)
  orch p00 prepare   snapshot the dirty source, then initialize the checkpoint
  orch p00 status    report the verified checkpoint state without side effects
  orch p00 finalize  perform the checked local commit and emit Closure evidence

Delivery is exactly one checked local commit. No push, PR, merge, or deploy.
";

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
                owner: "bootstrap_external:node",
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
                owner: "current_orch",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 6,
                name: "deterministic_gates_critic_and_bounded_repair",
                owner: "current_orch+sol",
                effect: "external_to_command",
            },
            PlanStage {
                sequence: 7,
                name: "trusted_local_git_delivery",
                owner: "bootstrap_external:python",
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
            "orch p00 prepare --project {} --state-root {}",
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
    let fixed = FixedPaths::discover()?;

    let before = source_epoch(&fixed, &project, "source_epoch_before")?;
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

    let snapshot_args = vec![
        display(&fixed.snapshot)?,
        display(&project)?,
        display(&run_dir)?,
        workspace_id.clone(),
    ];
    let snapshot = run_adapter(
        "p00_snapshot",
        &fixed.node,
        &fixed.snapshot,
        &snapshot_args,
        before.stdout.as_slice(),
    )?;
    let parsed: SnapshotAdapterOutput = parse_json(&snapshot.stdout, "snapshot adapter")?;
    let after = source_epoch(&fixed, &project, "source_epoch_after")?;
    let before_epoch = one_sha256_line(&before.stdout, "source epoch before")?;
    let after_epoch = one_sha256_line(&after.stdout, "source epoch after")?;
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

    write_new(&run_dir.join(SNAPSHOT_RECEIPT), &snapshot.stdout)?;
    let epoch_receipt = SourceEpochReceipt {
        schema_version: SCHEMA_VERSION,
        before: before_epoch.clone(),
        after: after_epoch,
        before_step: before.step,
        after_step: after.step,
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
        snapshot_step: snapshot.step,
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
            "Create Product Alignment and route, then run orch p00 prepare --run-dir {} --route-manifest PATH",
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
            "ambiguous partial checkpoint preparation; Sol reconciliation is required"
        );
        verify_checkpoint_init(&run_dir, &run)?;
    } else {
        let fixed = FixedPaths::discover()?;
        let args = vec![
            display(&fixed.checkpoint)?,
            "init".into(),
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
        let result = run_adapter(
            "p00_checkpoint_init",
            &fixed.python,
            &fixed.checkpoint,
            &args,
            &input,
        )?;
        ensure!(
            result.stdout.is_empty(),
            "checkpoint init returned unexpected output"
        );
        ensure!(
            checkpoint.is_file(),
            "checkpoint init did not create its checkpoint"
        );
        let receipt = CheckpointInitReceipt {
            schema_version: SCHEMA_VERSION,
            checkpoint_sha256: sha256_file(&checkpoint)?,
            route_manifest_sha256: sha256_file(&route_dest)?,
            epoch_receipt_sha256: sha256_file(&run_dir.join(EPOCH_RECEIPT))?,
            adapter: result.step,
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
            "Execute the frozen route externally and advance the checkpoint with Sol-owned evidence"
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
                "orch p00 prepare --run-dir {} --route-manifest PATH",
                run_dir.display()
            ),
        });
    }
    ensure!(
        checkpoint.exists() && init_receipt.exists(),
        "ambiguous partial checkpoint preparation; Sol reconciliation is required"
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
        next_safe_action: next_for_state(&verified.state).into(),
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
        bail!("Git intent exists without receipt or Closure; Sol reconciliation is required");
    }
    ensure!(
        !has_git_receipt || has_closure,
        "Git receipt exists without Closure; Sol reconciliation is required"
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
    ensure!(
        sha256_file(&manifest_file)? == epoch,
        "artifact manifest does not match the accepted epoch"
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
        origin: EvidenceOrigin::BootstrapExternal,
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

    let fixed = FixedPaths::discover()?;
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
        source_epoch_script_sha256: sha256_file(&fixed.source_epoch)?,
        git_stage_script_sha256: sha256_file(&fixed.git_stage)?,
        python_executable_sha256: sha256_file(&fixed.python)?,
        effects: DeliveryBoundary {
            local_commit: true,
            push: false,
            pr: false,
            merge: false,
            deploy: false,
        },
    };
    let git_args = vec![
        display(&fixed.git_stage)?,
        "commit".into(),
        "--repo".into(),
        run.workspace.clone(),
        "--primary-repo".into(),
        run.project.clone(),
        "--checkpoint".into(),
        display(&checkpoint_path)?,
        "--artifact-manifest".into(),
        display(&manifest_file)?,
        "--branch-slug".into(),
        branch_slug,
        "--message-file".into(),
        display(&message_file)?,
        "--source-epoch-cli".into(),
        display(&fixed.source_epoch)?,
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
        verify_recorded_step(
            &adapter,
            "p00_git_stage",
            &fixed.python,
            &fixed.git_stage,
            &git_args,
            &git_input,
            &python_json_line(&raw_git)?,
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
    let git_run = run_adapter(
        "p00_git_stage",
        &fixed.python,
        &fixed.git_stage,
        &git_args,
        &git_input,
    )?;
    let raw_git_stdout: serde_json::Value = parse_json(&git_run.stdout, "Git stage receipt")?;
    let git: GitReceipt = parse_json(&git_run.stdout, "Git stage receipt")?;
    let raw_git_bytes = fs::read(&git_receipt_path)?;
    let raw_git: serde_json::Value = parse_json(&raw_git_bytes, "raw persisted Git receipt")?;
    ensure!(
        raw_git_stdout == raw_git,
        "Git adapter stdout differs from its durable raw receipt"
    );
    require_git_message_binding(&raw_git, &expected_intent)?;
    let persisted_git: GitReceipt = parse_json(&raw_git_bytes, "persisted Git stage receipt")?;
    ensure!(
        git == persisted_git,
        "Git adapter stdout differs from its durable receipt"
    );
    write_json_new(&run_dir.join(GIT_ADAPTER_RECEIPT), &git_run.step)?;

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
    let fixed = FixedPaths::discover()?;
    let snapshot_bytes = fs::read(run_dir.join(SNAPSHOT_RECEIPT))?;
    let source_args = vec![display(&fixed.source_epoch)?, display(&project)?];
    let source_input = display(&project)?;
    let before_output = format!("{}\n", epoch.before);
    let after_output = format!("{}\n", epoch.after);
    verify_recorded_step(
        &epoch.before_step,
        "source_epoch_before",
        &fixed.node,
        &fixed.source_epoch,
        &source_args,
        source_input.as_bytes(),
        before_output.as_bytes(),
    )?;
    verify_recorded_step(
        &epoch.after_step,
        "source_epoch_after",
        &fixed.node,
        &fixed.source_epoch,
        &source_args,
        source_input.as_bytes(),
        after_output.as_bytes(),
    )?;
    let snapshot_args = vec![
        display(&fixed.snapshot)?,
        display(&project)?,
        display(run_dir)?,
        run.workspace_id.clone(),
    ];
    verify_recorded_step(
        &run.snapshot_step,
        "p00_snapshot",
        &fixed.node,
        &fixed.snapshot,
        &snapshot_args,
        before_output.as_bytes(),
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
    let fixed = FixedPaths::discover()?;
    let init_input = [
        fs::read(run_dir.join(ROUTE_MANIFEST))?,
        fs::read(run_dir.join(EPOCH_RECEIPT))?,
    ]
    .concat();
    let init_args = vec![
        display(&fixed.checkpoint)?,
        "init".into(),
        "--checkpoint".into(),
        display(&run_dir.join(CHECKPOINT))?,
        "--run-id".into(),
        run.run_id.clone(),
        "--route-manifest".into(),
        display(&run_dir.join(ROUTE_MANIFEST))?,
        "--epoch-receipt".into(),
        display(&run_dir.join(EPOCH_RECEIPT))?,
    ];
    verify_recorded_step(
        &receipt.adapter,
        "p00_checkpoint_init",
        &fixed.python,
        &fixed.checkpoint,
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
    let fixed = FixedPaths::discover()?;
    let checkpoint = run_dir.join(CHECKPOINT);
    let input = fs::read(&checkpoint)?;
    let args = vec![
        display(&fixed.checkpoint)?,
        "verify".into(),
        "--checkpoint".into(),
        display(&checkpoint)?,
    ];
    let result = run_adapter(
        "p00_checkpoint_verify",
        &fixed.python,
        &fixed.checkpoint,
        &args,
        &input,
    )?;
    let verified: CheckpointVerifyOutput = parse_json(&result.stdout, "checkpoint verifier")?;
    ensure!(
        verified.sequence < 1_000_000,
        "checkpoint sequence is unreasonable"
    );
    Ok((result.step, verified))
}

impl FixedPaths {
    fn discover() -> Result<Self> {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo = manifest
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| anyhow!("cannot derive repository root"))?;
        let source_epoch = fixed_file(
            &repo.join("scripts/p00-source-epoch.mjs"),
            "source epoch adapter",
        )?;
        let snapshot = fixed_file(&repo.join("scripts/p00-snapshot.mjs"), "snapshot adapter")?;
        let checkpoint = fixed_file(
            &repo.join("plugins/deepseek-harness-orchestrator/scripts/p00_checkpoint.py"),
            "checkpoint adapter",
        )?;
        let git_stage = fixed_file(
            &repo.join("plugins/deepseek-harness-orchestrator/scripts/p00_git_stage.py"),
            "Git stage adapter",
        )?;
        Ok(Self {
            source_epoch,
            snapshot,
            checkpoint,
            git_stage,
            node: find_executable("node")?,
            python: find_executable("python3")?,
        })
    }
}

fn source_epoch(fixed: &FixedPaths, project: &Path, label: &str) -> Result<AdapterRun> {
    let args = vec![display(&fixed.source_epoch)?, display(project)?];
    let run = run_adapter(
        label,
        &fixed.node,
        &fixed.source_epoch,
        &args,
        display(project)?.as_bytes(),
    )?;
    one_sha256_line(&run.stdout, label)?;
    Ok(run)
}

fn run_adapter(
    label: &str,
    executable: &Path,
    script: &Path,
    args: &[String],
    input: &[u8],
) -> Result<AdapterRun> {
    let executable_sha = sha256_file(executable)?;
    let script_sha = sha256_file(script)?;
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    clear_git_environment(&mut command);
    let mut child = command
        .spawn()
        .with_context(|| format!("start fixed adapter {label}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("adapter stdout unavailable"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| anyhow!("adapter stderr unavailable"))?;
    let out_reader = thread::spawn(move || read_pipe(stdout));
    let err_reader = thread::spawn(move || read_pipe(stderr));
    let status = child
        .wait()
        .with_context(|| format!("wait for fixed adapter {label}"))?;
    let (stdout, stdout_overflow) = out_reader
        .join()
        .map_err(|_| anyhow!("adapter stdout reader panicked"))??;
    let (stderr, stderr_overflow) = err_reader
        .join()
        .map_err(|_| anyhow!("adapter stderr reader panicked"))??;
    ensure!(
        !stdout_overflow && !stderr_overflow,
        "fixed adapter {label} exceeded the output limit"
    );
    let exit_code = status.code().unwrap_or(-1);
    ensure!(
        exit_code == 0,
        "fixed adapter {label} exited {exit_code}; stderr_sha256={}",
        sha256_bytes(&stderr)
    );
    ensure!(
        sha256_file(executable)? == executable_sha,
        "fixed adapter executable changed during {label}"
    );
    ensure!(
        sha256_file(script)? == script_sha,
        "fixed adapter script changed during {label}"
    );
    Ok(AdapterRun {
        step: AdapterStep {
            label: label.into(),
            origin: EvidenceOrigin::BootstrapExternal,
            executable_sha256: executable_sha,
            script_sha256: script_sha,
            argv_sha256: sha256_bytes(&serde_json::to_vec(args)?),
            input_sha256: sha256_bytes(input),
            output_sha256: sha256_bytes(&stdout),
            exit_code,
        },
        stdout,
    })
}

fn read_pipe(mut pipe: impl Read) -> Result<(Vec<u8>, bool)> {
    let mut kept = Vec::new();
    let mut buffer = [0_u8; 8192];
    let mut total = 0_usize;
    loop {
        let count = pipe.read(&mut buffer)?;
        if count == 0 {
            return Ok((kept, total > MAX_ADAPTER_OUTPUT));
        }
        total = total.saturating_add(count);
        if kept.len() < MAX_ADAPTER_OUTPUT {
            let remaining = MAX_ADAPTER_OUTPUT - kept.len();
            kept.extend_from_slice(&buffer[..count.min(remaining)]);
        }
    }
}

fn verify_step_identity(step: &AdapterStep, label: &str) -> Result<()> {
    ensure!(
        step.label == label
            && step.origin == EvidenceOrigin::BootstrapExternal
            && step.exit_code == 0,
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

fn verify_fixed_step(step: &AdapterStep, executable: &Path, script: &Path) -> Result<()> {
    ensure!(
        step.executable_sha256 == sha256_file(executable)?,
        "fixed adapter executable digest drifted"
    );
    ensure!(
        step.script_sha256 == sha256_file(script)?,
        "fixed adapter script digest drifted"
    );
    Ok(())
}

fn verify_recorded_step(
    step: &AdapterStep,
    label: &str,
    executable: &Path,
    script: &Path,
    args: &[String],
    input: &[u8],
    output: &[u8],
) -> Result<()> {
    verify_step_identity(step, label)?;
    verify_fixed_step(step, executable, script)?;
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
    let mut command = Command::new("git");
    clear_git_environment(&mut command);
    let output = command
        .arg("-C")
        .arg(&canonical)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;
    ensure!(output.status.success(), "project is not a Git worktree");
    let top = PathBuf::from(String::from_utf8(output.stdout)?.trim()).canonicalize()?;
    let mut bare = Command::new("git");
    clear_git_environment(&mut bare);
    ensure!(
        bare.arg("-C")
            .arg(&top)
            .args(["rev-parse", "--is-bare-repository"])
            .output()?
            .stdout
            == b"false\n",
        "bare repositories are unsupported"
    );
    Ok(top)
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
    let mut command = Command::new("git");
    clear_git_environment(&mut command);
    let output = command.arg("-C").arg(repo).args(args).output()?;
    ensure!(output.status.success(), "Git read-only check failed");
    String::from_utf8(output.stdout).context("Git output is not UTF-8")
}

fn clear_git_environment(command: &mut Command) {
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_COMMON_DIR",
    ] {
        command.env_remove(key);
    }
}

fn resolve_state_root(explicit: Option<String>) -> Result<PathBuf> {
    let raw = match explicit {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(env::var_os("HOME").ok_or_else(|| anyhow!("HOME is unavailable"))?)
            .join(".codex/state/orch/p00"),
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
        "finalize request is not the exact terminal Sol acceptance evidence"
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

fn python_json_line(value: &serde_json::Value) -> Result<Vec<u8>> {
    fn append(value: &serde_json::Value, output: &mut String) -> Result<()> {
        match value {
            serde_json::Value::Null => output.push_str("null"),
            serde_json::Value::Bool(value) => {
                output.push_str(if *value { "true" } else { "false" })
            }
            serde_json::Value::Number(value) => output.push_str(&value.to_string()),
            serde_json::Value::String(value) => output.push_str(&serde_json::to_string(value)?),
            serde_json::Value::Array(values) => {
                output.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        output.push_str(", ");
                    }
                    append(value, output)?;
                }
                output.push(']');
            }
            serde_json::Value::Object(values) => {
                output.push('{');
                let mut keys = values.keys().collect::<Vec<_>>();
                keys.sort();
                for (index, key) in keys.into_iter().enumerate() {
                    if index > 0 {
                        output.push_str(", ");
                    }
                    output.push_str(&serde_json::to_string(key)?);
                    output.push_str(": ");
                    append(&values[key], output)?;
                }
                output.push('}');
            }
        }
        Ok(())
    }

    let mut output = String::new();
    append(value, &mut output)?;
    output.push('\n');
    Ok(output.into_bytes())
}

fn fixed_file(path: &Path, label: &str) -> Result<PathBuf> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("missing fixed {label}"))?;
    ensure!(canonical.is_file(), "fixed {label} must be a regular file");
    Ok(canonical)
}

fn find_executable(name: &str) -> Result<PathBuf> {
    let path = env::var_os("PATH").ok_or_else(|| anyhow!("PATH is unavailable"))?;
    for directory in env::split_paths(&path) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return candidate
                .canonicalize()
                .with_context(|| format!("canonicalize {name}"));
        }
    }
    bail!("required executable is unavailable: {name}")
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

fn next_for_state(state: &str) -> &'static str {
    match state {
        "snapshot_bound" => "Record the Understanding and exact actor identity externally",
        "understanding_bound" => "Execute the first bounded attempt externally",
        "attempt_1_bound" | "attempt_2_bound" => "Run the deterministic GateBundle externally",
        "gates_1_passed" => "Run the independent cheap Critic externally",
        "critic_1_bound" => "Obtain Sol adjudication externally",
        "repair_planned" => "Execute the one authorized bounded repair externally",
        "gates_2_passed" => "Obtain Sol acceptance externally",
        "accepted" => "Run orch p00 finalize with Sol-owned accepted evidence",
        _ => "Stop: checkpoint returned an unknown state",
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

fn one_sha256_line(bytes: &[u8], label: &str) -> Result<String> {
    let value = std::str::from_utf8(bytes)?.trim_end_matches('\n');
    ensure!(
        is_sha256(value) && !value.contains('\n'),
        "{label} did not return one lowercase SHA-256 digest"
    );
    Ok(value.into())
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

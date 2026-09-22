use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::{TempDir, tempdir};
use walkdir::WalkDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");

struct Fixture {
    _temp: TempDir,
    project: PathBuf,
    state_root: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
struct PrimaryFingerprint {
    head: Vec<u8>,
    index: Vec<u8>,
    status: Vec<u8>,
    remote_refs: Vec<u8>,
}

impl Fixture {
    fn dirty() -> Self {
        Self::dirty_with_object_format("sha1")
    }

    fn dirty_with_object_format(format: &str) -> Self {
        let temp = tempdir().unwrap();
        let project = temp.path().join("project");
        let state_root = temp.path().join("state");
        fs::create_dir(&project).unwrap();
        command_ok(
            Command::new("git")
                .args(["init", "-q", &format!("--object-format={format}")])
                .current_dir(&project),
        );
        git_ok(&project, ["config", "user.name", "P00 Test"]);
        git_ok(
            &project,
            ["config", "user.email", "p00-test@example.invalid"],
        );
        fs::write(project.join("tracked.txt"), b"committed tracked\n").unwrap();
        fs::write(project.join("staged.txt"), b"committed staged\n").unwrap();
        git_ok(&project, ["add", "."]);
        git_ok(&project, ["commit", "-q", "-m", "fixture baseline"]);

        fs::write(project.join("tracked.txt"), b"dirty unstaged\n").unwrap();
        fs::write(project.join("staged.txt"), b"dirty staged\n").unwrap();
        git_ok(&project, ["add", "staged.txt"]);
        fs::write(project.join("untracked.txt"), b"untracked input\n").unwrap();

        Self {
            _temp: temp,
            project,
            state_root,
        }
    }

    fn phase_one(&self) -> Value {
        scalens_ok(&[
            "p00",
            "prepare",
            "--project",
            path_text(&self.project),
            "--state-root",
            path_text(&self.state_root),
        ])
    }

    fn route_manifest(&self, label: &str) -> PathBuf {
        let path = self._temp.path().join(format!("route-{label}.json"));
        write_json(
            &path,
            &json!({
                "schema_version": 1,
                "route": "local-test",
                "model": "fixture",
                "harness": "black-box"
            }),
        );
        path
    }
}

fn path_text(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn command_output(command: &mut Command) -> Output {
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
    command.output().unwrap()
}

fn command_ok(command: &mut Command) -> Output {
    let output = command_output(command);
    assert!(
        output.status.success(),
        "command failed with {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn command_fails(command: &mut Command) -> Output {
    let output = command_output(command);
    assert!(
        !output.status.success(),
        "command unexpectedly succeeded\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn scalens_command(args: &[&str]) -> Command {
    let mut command = Command::new(SCALENS);
    command.args(args);
    command
}

fn scalens_ok(args: &[&str]) -> Value {
    let output = command_ok(&mut scalens_command(args));
    assert!(output.stderr.is_empty(), "successful CLI wrote stderr");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "scalens stdout is not JSON: {error}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn scalens_fails(args: &[&str]) -> Output {
    command_fails(&mut scalens_command(args))
}

#[test]
fn low_level_snapshot_rejects_state_inside_the_source_repository() {
    let fixture = Fixture::dirty();
    let nested_state = fixture.project.join(".unsafe-state");
    scalens_fails(&[
        "source",
        "snapshot",
        "--source",
        path_text(&fixture.project),
        "--state-dir",
        path_text(&nested_state),
        "--workspace-id",
        "00000000-0000-4000-8000-000000000001",
    ]);
    assert!(!nested_state.exists());
}

fn git_output<I, S>(repo: &Path, args: I) -> Vec<u8>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    command_ok(Command::new("git").arg("-C").arg(repo).args(args)).stdout
}

fn git_ok<I, S>(repo: &Path, args: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    git_output(repo, args);
}

fn trimmed(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap().trim()
}

fn primary_fingerprint(repo: &Path) -> PrimaryFingerprint {
    let raw_index = git_output(repo, ["rev-parse", "--git-path", "index"]);
    let raw_index = PathBuf::from(trimmed(&raw_index));
    let index = if raw_index.is_absolute() {
        raw_index
    } else {
        repo.join(raw_index)
    };
    PrimaryFingerprint {
        head: git_output(repo, ["rev-parse", "HEAD"]),
        index: fs::read(index).unwrap(),
        status: git_output(
            repo,
            ["status", "--porcelain=v2", "-z", "--untracked-files=all"],
        ),
        remote_refs: git_output(
            repo,
            [
                "for-each-ref",
                "--format=%(refname) %(objectname)",
                "refs/remotes",
            ],
        ),
    }
}

fn codex_refs(repo: &Path) -> Vec<String> {
    String::from_utf8(git_output(
        repo,
        ["for-each-ref", "--format=%(refname)", "refs/heads/codex"],
    ))
    .unwrap()
    .lines()
    .map(str::to_owned)
    .collect()
}

fn directory_snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().is_file() || entry.file_type().is_symlink())
        .map(|entry| {
            let path = entry.into_path();
            let relative = path.strip_prefix(root).unwrap().to_owned();
            let bytes = if path.is_symlink() {
                fs::read_link(&path)
                    .unwrap()
                    .as_os_str()
                    .as_encoded_bytes()
                    .to_vec()
            } else {
                fs::read(&path).unwrap()
            };
            (relative, bytes)
        })
        .collect::<Vec<_>>();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn write_json(path: &Path, value: &Value) {
    let mut bytes = serde_json::to_vec_pretty(value).unwrap();
    bytes.push(b'\n');
    fs::write(path, bytes).unwrap();
}

fn sha256_file(path: &Path) -> String {
    hex::encode(Sha256::digest(fs::read(path).unwrap()))
}

fn phase_one_paths(result: &Value) -> (PathBuf, PathBuf, String) {
    assert_eq!(result["schema_version"], 1);
    assert_eq!(result["command"], "p00.prepare");
    assert_eq!(result["status"], "snapshot_prepared");
    let run_dir = PathBuf::from(result["run_dir"].as_str().unwrap());
    let workspace = PathBuf::from(result["workspace"].as_str().unwrap());
    let baseline = result["baseline_commit"].as_str().unwrap().to_owned();
    assert!(run_dir.join("run.json").is_file());
    assert!(run_dir.join("source-epoch.json").is_file());
    assert!(run_dir.join("snapshot.json").is_file());
    assert!(!run_dir.join("checkpoint.json").exists());
    (run_dir, workspace, baseline)
}

fn phase_two(run_dir: &Path, route_manifest: &Path) -> Value {
    scalens_ok(&[
        "p00",
        "prepare",
        "--run-dir",
        path_text(run_dir),
        "--route-manifest",
        path_text(route_manifest),
    ])
}

fn checkpoint_advance(
    checkpoint: &Path,
    state: &str,
    epoch: Option<&str>,
    evidence: &[(&str, &Path)],
) {
    let mut command = Command::new(SCALENS);
    command
        .args(["checkpoint", "advance", "--checkpoint"])
        .arg(checkpoint)
        .args(["--to", state]);
    for (name, path) in evidence {
        command.args(["--evidence", &format!("{name}={}", path_text(path))]);
    }
    if let Some(epoch) = epoch {
        command.args(["--artifact-epoch", epoch]);
    }
    command_ok(&mut command);
}

fn evidence_file(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, format!("evidence:{name}\n")).unwrap();
    path
}

fn advance_to_accepted(
    checkpoint: &Path,
    root: &Path,
    epoch: &str,
    request_path: &Path,
) -> PathBuf {
    fs::create_dir_all(root).unwrap();
    let understanding = evidence_file(root, "understanding-receipt.json");
    let identity = evidence_file(root, "identity-receipt.json");
    checkpoint_advance(
        checkpoint,
        "understanding_bound",
        None,
        &[
            ("understanding_receipt", &understanding),
            ("identity_receipt", &identity),
        ],
    );

    let attempt = evidence_file(root, "attempt-receipt.json");
    let artifact = evidence_file(root, "artifact-receipt.json");
    checkpoint_advance(
        checkpoint,
        "attempt_1_bound",
        Some(epoch),
        &[
            ("attempt_receipt", &attempt),
            ("artifact_receipt", &artifact),
        ],
    );
    let gate = evidence_file(root, "gate-bundle.json");
    checkpoint_advance(
        checkpoint,
        "gates_1_passed",
        Some(epoch),
        &[("gate_bundle", &gate)],
    );
    let critic = evidence_file(root, "critic-receipt.json");
    checkpoint_advance(
        checkpoint,
        "critic_1_bound",
        Some(epoch),
        &[("critic_receipt", &critic)],
    );
    write_json(request_path, &request(epoch, &sha256_file(&gate)));
    checkpoint_advance(
        checkpoint,
        "accepted",
        Some(epoch),
        &[("sol_acceptance", request_path)],
    );
    gate
}

fn request(epoch: &str, gate_digest: &str) -> Value {
    json!({
        "schema_version": 1,
        "review": {
            "epoch": epoch,
            "worker": "worker-fixture",
            "critic": "critic-fixture",
            "sol": "sol-root",
            "gates": [{
                "name": "deterministic-fixture-gate",
                "epoch": epoch,
                "passed": true,
                "evidence_sha256": gate_digest
            }],
            "findings": [],
            "completed_repairs": 0
        },
        "cost": {
            "first_pass": "evidence/first-pass",
            "rework": "evidence/rework-none",
            "wall_time": "evidence/wall-time",
            "model_usage": "evidence/model-usage",
            "cache_reads": "evidence/cache-reads",
            "waiting": "evidence/waiting",
            "critic": "evidence/critic",
            "sol_review": "evidence/sol-review",
            "integration": "evidence/integration",
            "escaped_defects": "evidence/escaped-defects-none"
        },
        "learning_observation_handle": "evidence/learning-observation",
        "unresolved_work": []
    })
}

fn finalize_args<'a>(
    run_dir: &'a Path,
    request: &'a Path,
    manifest: &'a Path,
    message: &'a Path,
) -> Vec<&'a str> {
    vec![
        "p00",
        "finalize",
        "--run-dir",
        path_text(run_dir),
        "--request",
        path_text(request),
        "--artifact-manifest",
        path_text(manifest),
        "--message-file",
        path_text(message),
        "--branch-slug",
        "fixture-proof",
    ]
}

#[test]
fn help_exact_arity_shows_runnable_plan_and_stays_effect_free() {
    let fixture = Fixture::dirty();
    let before = primary_fingerprint(&fixture.project);
    let shown_state_root = fixture._temp.path().join(".scalens-p00");
    assert!(!fixture.state_root.exists());
    assert!(!shown_state_root.exists());

    let help = command_ok(&mut scalens_command(&["p00", "--help"]));
    assert!(help.stderr.is_empty(), "help wrote stderr");
    let stdout = String::from_utf8(help.stdout).unwrap();
    for needle in [
        "Purpose",
        "Start with",
        "p00 prepare",
        "p00 status",
        "p00 finalize",
        "checked local commit",
        "No push, PR, merge, or deploy",
    ] {
        assert!(stdout.contains(needle), "help lacks {needle:?}:\n{stdout}");
    }

    let plan_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with("scalens p00 plan"))
        .expect("help shows a plan command");
    let shown: Vec<&str> = plan_line.split_whitespace().collect();
    assert_eq!(
        shown.as_slice(),
        [
            "scalens",
            "p00",
            "plan",
            "--project",
            ".",
            "--state-root",
            "../.scalens-p00"
        ]
    );

    let mut shown_command = Command::new(SCALENS);
    shown_command
        .args(&shown[1..])
        .current_dir(&fixture.project);
    let planned = command_ok(&mut shown_command);
    assert!(planned.stderr.is_empty(), "plan wrote stderr");
    let plan: Value = serde_json::from_slice(&planned.stdout).unwrap();
    assert_eq!(plan["command"], "p00.plan");
    assert_eq!(plan["status"], "planned");

    let trailing = scalens_fails(&["p00", "--help", "unexpected-extra"]);
    assert_eq!(trailing.status.code(), Some(2));
    assert!(trailing.stdout.is_empty());
    assert!(!trailing.stderr.is_empty());

    let unknown = scalens_fails(&["p00", "bogus"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(unknown.stdout.is_empty());
    assert!(!unknown.stderr.is_empty());

    assert!(!fixture.state_root.exists());
    assert!(!shown_state_root.exists());
    assert_eq!(primary_fingerprint(&fixture.project), before);
}

#[test]
fn plan_is_byte_deterministic_and_effect_free() {
    let fixture = Fixture::dirty();
    assert!(!fixture.state_root.exists());
    let args = [
        "p00",
        "plan",
        "--project",
        path_text(&fixture.project),
        "--state-root",
        path_text(&fixture.state_root),
    ];

    let first = command_ok(&mut scalens_command(&args));
    let second = command_ok(&mut scalens_command(&args));
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stderr, second.stderr);
    assert!(!fixture.state_root.exists());

    let plan: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(plan["schema_version"], 1);
    assert_eq!(plan["command"], "p00.plan");
    assert_eq!(plan["status"], "planned");
    let stages = plan["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 8);
    assert_eq!(stages[0]["name"], "git_source_preflight");
    assert_eq!(stages[7]["name"], "closure");
    assert_eq!(plan["delivery"]["local_commit"], true);
    assert_eq!(plan["delivery"]["push"], false);
    assert_eq!(plan["delivery"]["pr"], false);
    assert_eq!(plan["delivery"]["merge"], false);
    assert_eq!(plan["delivery"]["deploy"], false);
    assert!(
        plan["next_safe_action"]
            .as_str()
            .unwrap()
            .contains("prepare")
    );
}

#[test]
fn phase_one_snapshots_dirty_staged_and_untracked_source_without_primary_drift() {
    let fixture = Fixture::dirty();
    let before = primary_fingerprint(&fixture.project);
    let result = fixture.phase_one();
    let (run_dir, workspace, baseline) = phase_one_paths(&result);

    assert_ne!(workspace, fixture.project);
    assert_eq!(
        fs::read(workspace.join("tracked.txt")).unwrap(),
        b"dirty unstaged\n"
    );
    assert_eq!(
        fs::read(workspace.join("staged.txt")).unwrap(),
        b"dirty staged\n"
    );
    assert_eq!(
        fs::read(workspace.join("untracked.txt")).unwrap(),
        b"untracked input\n"
    );
    assert_eq!(
        trimmed(&git_output(&workspace, ["rev-parse", "HEAD"])),
        baseline
    );
    assert!(git_output(&workspace, ["status", "--porcelain=v1", "-z"]).is_empty());
    assert_eq!(primary_fingerprint(&fixture.project), before);

    let run: Value = serde_json::from_slice(&fs::read(run_dir.join("run.json")).unwrap()).unwrap();
    assert_eq!(
        run["project"],
        fixture.project.canonicalize().unwrap().to_str().unwrap()
    );
    assert_eq!(run["workspace"], workspace.to_str().unwrap());
    assert_eq!(run["baseline_commit"], baseline);
}

#[test]
fn phase_two_is_idempotent_and_status_is_read_only_and_rejects_tampering() {
    let fixture = Fixture::dirty();
    let result = fixture.phase_one();
    let (run_dir, _, _) = phase_one_paths(&result);

    let before_status = directory_snapshot(&fixture.state_root);
    let snapshot_status = scalens_ok(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    assert_eq!(snapshot_status["status"], "snapshot_prepared");
    assert_eq!(directory_snapshot(&fixture.state_root), before_status);

    let route = fixture.route_manifest("first");
    let initialized = phase_two(&run_dir, &route);
    assert_eq!(initialized["status"], "checkpoint_initialized");
    let checkpoint = run_dir.join("checkpoint.json");
    let checkpoint_before = fs::read(&checkpoint).unwrap();
    let route_before = fs::read(run_dir.join("route-manifest.json")).unwrap();

    let repeated = phase_two(&run_dir, &route);
    assert_eq!(repeated, initialized);
    assert_eq!(fs::read(&checkpoint).unwrap(), checkpoint_before);
    assert_eq!(
        fs::read(run_dir.join("route-manifest.json")).unwrap(),
        route_before
    );

    let changed_route = fixture.route_manifest("changed");
    fs::write(&changed_route, b"{\"route\":\"different\"}\n").unwrap();
    scalens_fails(&[
        "p00",
        "prepare",
        "--run-dir",
        path_text(&run_dir),
        "--route-manifest",
        path_text(&changed_route),
    ]);
    assert_eq!(fs::read(&checkpoint).unwrap(), checkpoint_before);
    assert_eq!(
        fs::read(run_dir.join("route-manifest.json")).unwrap(),
        route_before
    );

    let before_verify = directory_snapshot(&fixture.state_root);
    let status = scalens_ok(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    assert_eq!(status["status"], "snapshot_bound");
    assert_eq!(status["repair_count"], 0);
    assert!(status["active_artifact_epoch"].is_null());
    assert_eq!(directory_snapshot(&fixture.state_root), before_verify);

    let run_path = run_dir.join("run.json");
    let run_bytes = fs::read(&run_path).unwrap();
    let mut run_value: Value = serde_json::from_slice(&run_bytes).unwrap();
    run_value["snapshot_step"]["argv_sha256"] = Value::String("0".repeat(64));
    write_json(&run_path, &run_value);
    scalens_fails(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    fs::write(&run_path, &run_bytes).unwrap();

    let epoch_path = run_dir.join("source-epoch.json");
    let epoch_bytes = fs::read(&epoch_path).unwrap();
    let mut epoch_value: Value = serde_json::from_slice(&epoch_bytes).unwrap();
    epoch_value["before_step"]["input_sha256"] = Value::String("0".repeat(64));
    write_json(&epoch_path, &epoch_value);
    let mut rebound_run: Value = serde_json::from_slice(&run_bytes).unwrap();
    rebound_run["source_epoch_receipt_sha256"] = Value::String(sha256_file(&epoch_path));
    write_json(&run_path, &rebound_run);
    scalens_fails(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    fs::write(&epoch_path, &epoch_bytes).unwrap();
    fs::write(&run_path, &run_bytes).unwrap();

    let init_path = run_dir.join("checkpoint-init.json");
    let init_bytes = fs::read(&init_path).unwrap();
    let mut init_value: Value = serde_json::from_slice(&init_bytes).unwrap();
    init_value["adapter"]["output_sha256"] = Value::String("0".repeat(64));
    write_json(&init_path, &init_value);
    scalens_fails(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    fs::write(&init_path, &init_bytes).unwrap();

    fs::write(run_dir.join("source-epoch.json"), b"tampered\n").unwrap();
    let tampered_before = directory_snapshot(&fixture.state_root);
    scalens_fails(&["p00", "status", "--run-dir", path_text(&run_dir)]);
    assert_eq!(directory_snapshot(&fixture.state_root), tampered_before);
}

#[test]
fn finalize_rejects_invalid_inputs_before_git_then_commits_once_and_closes() {
    let fixture = Fixture::dirty();
    let primary_before = primary_fingerprint(&fixture.project);
    let result = fixture.phase_one();
    let (run_dir, workspace, baseline) = phase_one_paths(&result);
    let route = fixture.route_manifest("finalize");
    phase_two(&run_dir, &route);

    fs::write(workspace.join("result.txt"), b"accepted useful result\n").unwrap();
    let manifest = fixture._temp.path().join("artifact-manifest.json");
    write_json(
        &manifest,
        &json!({
            "schema_version": 1,
            "baseline_commit": baseline,
            "entries": [{
                "operation": "upsert",
                "path": "result.txt",
                "sha256": hex::encode(Sha256::digest(b"accepted useful result\n")),
                "mode": "100644"
            }]
        }),
    );
    let epoch = sha256_file(&manifest);
    let message = fixture._temp.path().join("message.txt");
    fs::write(&message, b"P00 fixture result\n").unwrap();
    let request_path = fixture._temp.path().join("request.json");
    let placeholder_gate = "1".repeat(64);
    write_json(&request_path, &request(&epoch, &placeholder_gate));

    let refs_before = codex_refs(&fixture.project);
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_before);
    assert!(!run_dir.join("git-receipt.json").exists());
    assert!(!run_dir.join("closure.json").exists());

    let gate = advance_to_accepted(
        &run_dir.join("checkpoint.json"),
        &fixture._temp.path().join("acceptance-evidence"),
        &epoch,
        &request_path,
    );
    let gate_digest = sha256_file(&gate);

    let self_accepted_path = fixture._temp.path().join("request-self-accepted.json");
    let mut self_accepted = request(&epoch, &gate_digest);
    self_accepted["review"]["critic"] = self_accepted["review"]["worker"].clone();
    write_json(&self_accepted_path, &self_accepted);
    scalens_fails(&finalize_args(
        &run_dir,
        &self_accepted_path,
        &manifest,
        &message,
    ));
    assert_eq!(codex_refs(&fixture.project), refs_before);

    let incomplete_path = fixture._temp.path().join("request-incomplete-cost.json");
    let mut incomplete = request(&epoch, &gate_digest);
    incomplete["cost"]["model_usage"] = Value::String(String::new());
    write_json(&incomplete_path, &incomplete);
    scalens_fails(&finalize_args(
        &run_dir,
        &incomplete_path,
        &manifest,
        &message,
    ));
    assert_eq!(codex_refs(&fixture.project), refs_before);

    let stale_path = fixture._temp.path().join("request-stale.json");
    let mut stale = request(&epoch, &gate_digest);
    stale["review"]["epoch"] = Value::String("2".repeat(64));
    write_json(&stale_path, &stale);
    scalens_fails(&finalize_args(&run_dir, &stale_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_before);
    assert!(!run_dir.join("git-receipt.json").exists());

    let isolated_before = primary_fingerprint(&workspace);
    let closure = scalens_ok(&finalize_args(&run_dir, &request_path, &manifest, &message));
    let closure_bytes = fs::read(run_dir.join("closure.json")).unwrap();
    assert!(run_dir.join("git-intent.json").is_file());
    assert_eq!(
        serde_json::from_slice::<Value>(&closure_bytes).unwrap(),
        closure
    );

    let refs_after = codex_refs(&fixture.project);
    assert_eq!(refs_after.len(), refs_before.len() + 1);
    let git = &closure["git"];
    assert_eq!(git["branch"], "codex/fixture-proof");
    assert_eq!(git["baseline_commit"], baseline);
    assert_eq!(git["effects"]["push"], false);
    assert_eq!(git["effects"]["pr"], false);
    assert_eq!(git["effects"]["merge"], false);
    assert_eq!(git["effects"]["deploy"], false);
    let commit = git["commit"].as_str().unwrap();
    assert_eq!(
        trimmed(&git_output(
            &fixture.project,
            ["rev-parse", &format!("{commit}^")]
        )),
        baseline
    );
    assert_eq!(
        git_output(&fixture.project, ["show", &format!("{commit}:result.txt")]),
        b"accepted useful result\n"
    );
    assert_eq!(primary_fingerprint(&fixture.project), primary_before);
    assert_eq!(primary_fingerprint(&workspace), isolated_before);

    let repeated = scalens_ok(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(repeated, closure);
    assert_eq!(
        fs::read(run_dir.join("closure.json")).unwrap(),
        closure_bytes
    );
    assert_eq!(codex_refs(&fixture.project), refs_after);

    let git_adapter_path = run_dir.join("git-adapter.json");
    let git_adapter_bytes = fs::read(&git_adapter_path).unwrap();
    let mut git_adapter: Value = serde_json::from_slice(&git_adapter_bytes).unwrap();
    git_adapter["argv_sha256"] = Value::String("4".repeat(64));
    write_json(&git_adapter_path, &git_adapter);
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);
    fs::write(&git_adapter_path, &git_adapter_bytes).unwrap();

    let git_receipt_path = run_dir.join("git-receipt.json");
    let git_receipt_bytes = fs::read(&git_receipt_path).unwrap();
    let mut raw_git: Value = serde_json::from_slice(&git_receipt_bytes).unwrap();
    raw_git["message_sha256"] = Value::String("5".repeat(64));
    write_json(&git_receipt_path, &raw_git);
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);
    fs::write(&git_receipt_path, &git_receipt_bytes).unwrap();

    scalens_fails(&finalize_args(
        &run_dir,
        &self_accepted_path,
        &manifest,
        &message,
    ));
    assert_eq!(codex_refs(&fixture.project), refs_after);

    let closure_path = run_dir.join("closure.json");
    let mut foreign_closure = closure.clone();
    foreign_closure["checkpoint"]["checkpoint_sha256"] = Value::String("3".repeat(64));
    write_json(&closure_path, &foreign_closure);
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);
    fs::write(&closure_path, &closure_bytes).unwrap();

    let external_closure = fixture._temp.path().join("external-closure.json");
    fs::write(&external_closure, &closure_bytes).unwrap();
    fs::remove_file(&closure_path).unwrap();
    std::os::unix::fs::symlink(&external_closure, &closure_path).unwrap();
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);
    fs::remove_file(&closure_path).unwrap();
    fs::write(&closure_path, &closure_bytes).unwrap();

    fs::remove_file(run_dir.join("closure.json")).unwrap();
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);

    fs::remove_file(run_dir.join("git-receipt.json")).unwrap();
    scalens_fails(&finalize_args(&run_dir, &request_path, &manifest, &message));
    assert_eq!(codex_refs(&fixture.project), refs_after);
}

#[test]
fn finalize_rejects_a_manifest_from_another_baseline_before_any_git_intent() {
    let fixture = Fixture::dirty();
    let primary_before = primary_fingerprint(&fixture.project);
    let result = fixture.phase_one();
    let (run_dir, workspace, frozen_baseline) = phase_one_paths(&result);
    let parent_baseline = trimmed(&git_output(
        &fixture.project,
        ["rev-parse", &format!("{frozen_baseline}^")],
    ))
    .to_owned();
    assert_ne!(parent_baseline, frozen_baseline);
    assert_eq!(
        fs::read(workspace.join("tracked.txt")).unwrap(),
        b"dirty unstaged\n"
    );
    assert_eq!(
        fs::read(workspace.join("staged.txt")).unwrap(),
        b"dirty staged\n"
    );
    assert_eq!(
        fs::read(workspace.join("untracked.txt")).unwrap(),
        b"untracked input\n"
    );
    let route = fixture.route_manifest("audit-wrong-baseline");
    phase_two(&run_dir, &route);
    fs::write(workspace.join("result.txt"), b"accepted useful result\n").unwrap();
    let manifest = fixture._temp.path().join("artifact-manifest.json");
    write_json(
        &manifest,
        &json!({
            "schema_version": 1,
            "baseline_commit": parent_baseline,
            "entries": [{
                "operation": "upsert",
                "path": "result.txt",
                "sha256": hex::encode(Sha256::digest(b"accepted useful result\n")),
                "mode": "100644"
            }]
        }),
    );
    let epoch = sha256_file(&manifest);
    let message = fixture._temp.path().join("message.txt");
    fs::write(&message, b"P00 audit wrong-baseline reproduction\n").unwrap();
    let request_path = fixture._temp.path().join("request.json");
    advance_to_accepted(
        &run_dir.join("checkpoint.json"),
        &fixture._temp.path().join("acceptance-evidence"),
        &epoch,
        &request_path,
    );
    for _ in 0..2 {
        let output = command_output(&mut scalens_command(&finalize_args(
            &run_dir,
            &request_path,
            &manifest,
            &message,
        )));
        assert!(
            !output.status.success(),
            "wrong frozen baseline must be rejected before delivery"
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains("baseline"));
        for file in [
            "git-intent.json",
            "git-receipt.json",
            "git-adapter.json",
            "closure.json",
        ] {
            assert!(
                !run_dir.join(file).exists(),
                "created {file} for a rejected baseline"
            );
        }
        assert!(codex_refs(&fixture.project).is_empty());
        assert_eq!(primary_fingerprint(&fixture.project), primary_before);
        assert_eq!(
            fs::read(workspace.join("untracked.txt")).unwrap(),
            b"untracked input\n"
        );
    }
}

#[test]
fn sha256_repository_delivers_a_complete_closure_and_replays_without_new_effects() {
    let fixture = Fixture::dirty_with_object_format("sha256");
    let primary_before = primary_fingerprint(&fixture.project);
    let prepared = fixture.phase_one();
    let (run_dir, workspace, baseline) = phase_one_paths(&prepared);
    assert_eq!(baseline.len(), 64);
    phase_two(&run_dir, &fixture.route_manifest("sha256"));
    fs::write(workspace.join("result.txt"), b"sha256 result\n").unwrap();
    let manifest = fixture._temp.path().join("artifact-manifest.json");
    write_json(
        &manifest,
        &json!({
            "schema_version": 1,
            "baseline_commit": baseline,
            "entries": [{"operation": "upsert", "path": "result.txt",
                "sha256": hex::encode(Sha256::digest(b"sha256 result\n")), "mode": "100644"}]
        }),
    );
    let message = fixture._temp.path().join("message.txt");
    fs::write(&message, b"SHA256 fixture\n").unwrap();
    let request_path = fixture._temp.path().join("request.json");
    advance_to_accepted(
        &run_dir.join("checkpoint.json"),
        &fixture._temp.path().join("acceptance-evidence"),
        &sha256_file(&manifest),
        &request_path,
    );
    let closure = scalens_ok(&finalize_args(&run_dir, &request_path, &manifest, &message));
    let committed = closure["git"]["commit"].as_str().unwrap();
    assert_eq!(committed.len(), 64);
    assert_eq!(closure["git"]["baseline_commit"], baseline);
    assert_eq!(
        git_output(
            &fixture.project,
            ["show", &format!("{committed}:untracked.txt")]
        ),
        b"untracked input\n"
    );
    assert_eq!(
        git_output(
            &fixture.project,
            ["show", &format!("{committed}:result.txt")]
        ),
        b"sha256 result\n"
    );
    let refs = codex_refs(&fixture.project);
    assert_eq!(
        scalens_ok(&finalize_args(&run_dir, &request_path, &manifest, &message)),
        closure
    );
    assert_eq!(codex_refs(&fixture.project), refs);
    assert_eq!(primary_fingerprint(&fixture.project), primary_before);
}

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use serde_json::json;
use session_command_center_preview::opus::e3::{
    E3FixtureStore, FIXED_RESULT, FixtureEventType, FixtureJobStatus, complete_e3_fixture_job,
};
use session_command_center_preview::opus::worktree::{
    capture_git_source_epoch, create_isolated_worktree, inspect_isolated_worktree,
    remove_isolated_worktree,
};
use tempfile::tempdir;

fn git(cwd: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn e3_fixture_recovers_across_connection_and_is_idempotent() {
    let state = tempdir().unwrap();
    let mut client_a = E3FixtureStore::new(state.path(), "e3-client-a", false);
    let started = client_a.start("request-key", "case-label").unwrap();
    assert_eq!(started["status"], "running");
    assert_eq!(started["spawn_count"], 1);
    assert_eq!(
        started["events"][1]["type"],
        serde_json::Value::String("fake_spawn".into())
    );

    client_a.record_connection_closed().unwrap();
    let queued = E3FixtureStore::new(state.path(), "e3-client-b", false)
        .get(started["job_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(queued["events"][2]["type"], "client_disconnected");

    let completed = complete_e3_fixture_job(
        state.path(),
        started["job_id"].as_str().unwrap(),
        "e3-worker",
    )
    .unwrap();
    assert_eq!(completed["status"], "completed");
    assert_eq!(completed["result_bytes"], FIXED_RESULT);
    assert_eq!(completed["network_used"], false);
    assert_eq!(completed["credentials_used"], false);
    assert_eq!(completed["provider_cost_usd"], 0);
    assert_eq!(completed["events"][3]["type"], "fake_complete");
    assert_eq!(completed["events"][3]["connection_id"], "e3-worker");

    let again = E3FixtureStore::new(state.path(), "e3-client-c", false)
        .start("request-key", "case-label")
        .unwrap();
    assert_eq!(again["job_id"], started["job_id"]);
    assert_eq!(again["events"], completed["events"]);
    assert_eq!(again["retrieval_connection_id"], "e3-client-c");

    let conflict = E3FixtureStore::new(state.path(), "e3-client-c", false)
        .start("request-key", "different-case")
        .unwrap_err();
    assert_eq!(conflict.code, "request_key_conflict");
}

#[test]
fn e3_fixture_persists_queued_record_when_stopped_before_spawn() {
    let state = tempdir().unwrap();
    let mut client_a = E3FixtureStore::new(state.path(), "e3-stop-client", true);
    let error = client_a.start("pre-spawn", "proof").unwrap_err();
    assert_eq!(error.code, "fixture_stopped_after_record");
    let job_id = error.details.unwrap()["job_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let recovery = E3FixtureStore::new(state.path(), "e3-recovery", false)
        .get(&job_id)
        .unwrap();
    assert_eq!(recovery["status"], "queued");
    assert_eq!(recovery["spawn_count"], 0);
    assert_eq!(recovery["events"][0]["type"], "queued");
}

#[test]
fn worktree_copies_dirty_state_and_requires_reviewed_fingerprint_to_remove() {
    let root = tempdir().unwrap();
    let source = root.path().join("source");
    let state = root.path().join("state");
    fs::create_dir_all(&source).unwrap();
    git(&source, &["init", "--quiet"]);
    fs::write(source.join("tracked.txt"), "committed\n").unwrap();
    git(&source, &["add", "tracked.txt"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Rust test",
            "-c",
            "user.email=rust-test@invalid",
            "commit",
            "--quiet",
            "-m",
            "initial",
        ],
    );
    fs::write(source.join("tracked.txt"), "dirty\n").unwrap();
    fs::write(source.join("staged.txt"), "staged\n").unwrap();
    git(&source, &["add", "staged.txt"]);
    fs::write(source.join("untracked.txt"), "untracked\n").unwrap();

    let epoch_before = capture_git_source_epoch(&source).unwrap();
    let isolated =
        create_isolated_worktree(&source, &state, "40000000-0000-4000-8000-000000000001").unwrap();
    assert_eq!(
        fs::read_to_string(Path::new(&isolated.path).join("tracked.txt")).unwrap(),
        "dirty\n"
    );
    assert_eq!(
        fs::read_to_string(Path::new(&isolated.path).join("staged.txt")).unwrap(),
        "staged\n"
    );
    assert_eq!(
        fs::read_to_string(Path::new(&isolated.path).join("untracked.txt")).unwrap(),
        "untracked\n"
    );
    assert_eq!(capture_git_source_epoch(&source).unwrap(), epoch_before);

    let baseline = inspect_isolated_worktree(
        Path::new(&isolated.path),
        Path::new(&isolated.cwd),
        &state,
        &isolated.baseline_commit,
    )
    .unwrap();
    assert!(baseline.changed_files.is_empty());

    fs::write(
        Path::new(&isolated.path).join("tracked.txt"),
        "worker change\n",
    )
    .unwrap();
    fs::write(
        Path::new(&isolated.path).join("generated.txt"),
        "generated\n",
    )
    .unwrap();
    symlink(
        source.join("tracked.txt"),
        Path::new(&isolated.path).join("escape-link"),
    )
    .unwrap();
    let symlink_error = inspect_isolated_worktree(
        Path::new(&isolated.path),
        Path::new(&isolated.cwd),
        &state,
        &isolated.baseline_commit,
    )
    .unwrap_err();
    assert_eq!(symlink_error.code, "external_worktree_symlink");
    fs::remove_file(Path::new(&isolated.path).join("escape-link")).unwrap();

    let changed = inspect_isolated_worktree(
        Path::new(&isolated.path),
        Path::new(&isolated.cwd),
        &state,
        &isolated.baseline_commit,
    )
    .unwrap();
    assert_eq!(changed.changed_files, vec!["generated.txt", "tracked.txt"]);
    assert!(changed.diff_stat.contains("tracked.txt"));
    assert!(changed.diff_stat.contains("1 untracked file"));

    let mismatch = remove_isolated_worktree(
        Path::new(&isolated.path),
        Path::new(&isolated.cwd),
        &state,
        &isolated.baseline_commit,
        &"0".repeat(64),
    )
    .unwrap_err();
    assert_eq!(mismatch.code, "worktree_diff_changed");
    assert!(Path::new(&isolated.path).is_dir());

    let removed = remove_isolated_worktree(
        Path::new(&isolated.path),
        Path::new(&isolated.cwd),
        &state,
        &isolated.baseline_commit,
        &changed.diff_sha256,
    )
    .unwrap();
    assert_eq!(removed.diff_sha256, changed.diff_sha256);
    assert!(!Path::new(&isolated.path).exists());
}

#[test]
fn worktree_rejects_non_git_and_unmanaged_paths() {
    let root = tempdir().unwrap();
    let plain = root.path().join("plain");
    let state = root.path().join("state");
    fs::create_dir_all(&plain).unwrap();
    let error = create_isolated_worktree(&plain, &state, "50000000-0000-4000-8000-000000000001")
        .unwrap_err();
    assert_eq!(error.code, "git_repository_required");
}

#[test]
fn fixture_json_types_remain_stable() {
    assert_eq!(
        serde_json::to_value(FixtureJobStatus::Queued).unwrap(),
        json!("queued")
    );
    assert_eq!(
        serde_json::to_value(FixtureEventType::ClientDisconnected).unwrap(),
        json!("client_disconnected")
    );
}

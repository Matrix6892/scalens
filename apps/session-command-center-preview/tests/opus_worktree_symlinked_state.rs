//! A bridge state directory reached through a symlink (the former
//! `delegate-to-opus` path) must still yield canonical worktree paths: Claude
//! Code checks Edit/Write grants against canonical paths, so an alias in the
//! worktree root denied every write inside the Worker's own worktree
//! (bug report 2026-09-24, KeyIntent jobs 2b04c8b0 and 3fe8f861).

use std::fs;
use std::path::Path;
use std::process::Command;

use session_command_center_preview::opus::worktree::{
    create_isolated_worktree, inspect_isolated_worktree, remove_isolated_worktree,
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
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_symlinked_state_directory_yields_canonical_worktree_paths() {
    let root = tempdir().unwrap();
    let root = fs::canonicalize(root.path()).unwrap();
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    git(&source, &["init", "-q"]);
    git(
        &source,
        &["config", "user.email", "fixture@example.invalid"],
    );
    git(&source, &["config", "user.name", "Fixture"]);
    fs::write(source.join("tracked.txt"), "one\n").unwrap();
    git(&source, &["add", "tracked.txt"]);
    git(&source, &["commit", "-q", "-m", "baseline"]);

    let real_state = root.join("scalens-bridge");
    fs::create_dir_all(&real_state).unwrap();
    let alias_state = root.join("delegate-to-opus");
    std::os::unix::fs::symlink(&real_state, &alias_state).unwrap();

    let isolated = create_isolated_worktree(
        &source,
        &alias_state,
        "60000000-0000-4000-8000-000000000001",
    )
    .unwrap();
    let path = Path::new(&isolated.path);
    assert_eq!(
        fs::canonicalize(path).unwrap(),
        path,
        "worktree path is canonical"
    );
    assert!(
        path.starts_with(real_state.join("worktrees")),
        "{}",
        path.display()
    );
    let cwd = Path::new(&isolated.cwd);
    assert_eq!(
        fs::canonicalize(cwd).unwrap(),
        cwd,
        "worktree cwd is canonical"
    );

    // A record written through the alias (as the pre-rename bridge did) is
    // still inspected and removed through the alias.
    let alias_path = alias_state
        .join("worktrees")
        .join("60000000-0000-4000-8000-000000000001");
    let snapshot = inspect_isolated_worktree(
        &alias_path,
        &alias_path,
        &alias_state,
        &isolated.baseline_commit,
    )
    .unwrap();
    remove_isolated_worktree(
        &alias_path,
        &alias_path,
        &alias_state,
        &isolated.baseline_commit,
        &snapshot.diff_sha256,
    )
    .unwrap();
    assert!(!path.exists());
}

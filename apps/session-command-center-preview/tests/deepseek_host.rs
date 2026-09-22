//! Host-level DeepSeek Harness containment check.
//!
//! This test performs no provider call: `scalens worker deepseek --check` runs
//! only the pinned local preflight, sandbox assertions and Harness
//! `--dump-config`.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const CELL_ROOT: &str = "/Users/mshkurat/.dsh/worker-cells";

fn command(workspace: &Path, control: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scalens"));
    command.args([
        "worker",
        "deepseek",
        "--route",
        "dsh-pro-native",
        "--workspace",
        workspace.to_str().unwrap(),
        "--control-dir",
        control.to_str().unwrap(),
        "--project-root",
        workspace.to_str().unwrap(),
        "--check",
    ]);
    command
}

fn run(command: &mut Command) -> Output {
    command.output().unwrap()
}

fn git(workspace: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git command failed: {args:?}");
}

fn git_status(workspace: &Path) -> Vec<u8> {
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(["status", "--porcelain=v1", "-z"])
        .output()
        .unwrap();
    assert!(output.status.success());
    output.stdout
}

#[test]
fn real_host_check_preserves_workspace_and_rejects_control_escape() {
    let cell_root = Path::new(CELL_ROOT);
    assert!(cell_root.is_dir(), "managed DeepSeek cell root is missing");
    let temporary = tempfile::Builder::new()
        .prefix("rust-control-layout-")
        .tempdir_in(cell_root)
        .unwrap();
    let workspace = temporary.path().join("worktrees/task");
    let control = temporary.path().join("control/task");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(&control).unwrap();

    git(&workspace, &["init", "--quiet"]);
    fs::write(workspace.join("tracked.txt"), b"baseline\n").unwrap();
    git(&workspace, &["add", "tracked.txt"]);
    git(
        &workspace,
        &[
            "-c",
            "user.name=Rust Control Layout Test",
            "-c",
            "user.email=rust-control-layout@invalid",
            "commit",
            "--quiet",
            "-m",
            "baseline",
        ],
    );

    let before = git_status(&workspace);
    let checked = run(&mut command(&workspace, &control));
    assert!(
        checked.status.success(),
        "host check failed: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
    assert_eq!(before, git_status(&workspace));
    let stdout = String::from_utf8(checked.stdout).unwrap();
    assert!(stdout.contains(&format!("workspace={}\n", workspace.display())));
    assert!(stdout.contains(&format!("control_dir={}\n", control.display())));
    for artifact in [
        ".dsh-home",
        ".tmp",
        ".rtk-raw",
        ".session-command-center-project.json",
    ] {
        assert!(!workspace.join(artifact).exists());
    }
    assert!(control.join(".dsh-home").is_dir());
    assert!(control.join(".tmp").is_dir());
    assert!(
        control
            .join(".session-command-center-project.json")
            .is_file()
    );

    // A concurrent check is now a dispatch lifecycle too: the exact same
    // cell must refuse before staging, then work again after the lease ends.
    let activity =
        session_command_center_preview::storage::cells::hold_activity(temporary.path()).unwrap();
    let blocked = run(&mut command(&workspace, &control));
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("cell_activity_unavailable"));
    drop(activity);
    let resumed = run(&mut command(&workspace, &control));
    assert!(
        resumed.status.success(),
        "{}",
        String::from_utf8_lossy(&resumed.stderr)
    );
    assert!(
        fs::read_dir(control.join(".tmp"))
            .unwrap()
            .filter_map(Result::ok)
            .all(|entry| !entry
                .file_name()
                .to_string_lossy()
                .contains("deepseek-worker"))
    );

    let nested = workspace.join("nested-control");
    fs::create_dir(&nested).unwrap();
    assert!(!run(&mut command(&workspace, &nested)).status.success());

    let real_control = temporary.path().join("real-control");
    let linked_control = temporary.path().join("linked-control");
    fs::create_dir(&real_control).unwrap();
    symlink(&real_control, &linked_control).unwrap();
    assert!(
        !run(&mut command(&workspace, &linked_control))
            .status
            .success()
    );

    let other_cell = tempfile::Builder::new()
        .prefix("rust-control-layout-other-")
        .tempdir_in(cell_root)
        .unwrap();
    assert!(
        !run(&mut command(&workspace, other_cell.path()))
            .status
            .success()
    );
}

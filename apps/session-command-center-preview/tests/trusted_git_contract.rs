use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use session_command_center_preview::opus::worktree::{
    capture_git_source_epoch, create_isolated_worktree,
};
use session_command_center_preview::p00::source;
use tempfile::{TempDir, tempdir};

struct Fixture {
    _root: TempDir,
    repo: PathBuf,
    state: PathBuf,
    marker: PathBuf,
    helper: PathBuf,
}

impl Fixture {
    fn new(attributes: &str) -> Self {
        let root = tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["config", "user.name", "Trusted Git test"]);
        git(&repo, &["config", "user.email", "git-test@invalid"]);
        fs::write(repo.join("tracked.txt"), b"original\n").unwrap();
        fs::write(repo.join(".gitattributes"), attributes).unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "baseline"]);
        fs::write(repo.join("tracked.txt"), b"accepted dirty bytes\n").unwrap();
        let marker = root.path().join("outside-marker");
        let helper = root.path().join("extension");
        fs::write(
            &helper,
            format!("#!/bin/sh\ntouch '{}'\ncat \"$@\"\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        Self {
            state: root.path().join("state"),
            _root: root,
            repo,
            marker,
            helper,
        }
    }

    fn configure(&self, key: &str) {
        git(&self.repo, &["config", key, self.helper.to_str().unwrap()]);
    }
}

fn git(repo: &Path, args: &[&str]) {
    let result = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn source_epochs_ignore_textconv_and_external_diff_and_bind_raw_bytes() {
    for key in [
        "diff.attack.textconv",
        "diff.attack.command",
        "diff.external",
    ] {
        let fixture = Fixture::new("tracked.txt diff=attack\n");
        fixture.configure(key);
        let before = source::source_epoch(&fixture.repo).unwrap();
        let opus_before = capture_git_source_epoch(&fixture.repo).unwrap();
        assert!(!fixture.marker.exists(), "source epochs executed {key}");
        assert_eq!(before, opus_before);
        fs::write(fixture.repo.join("tracked.txt"), b"different raw bytes\n").unwrap();
        assert_ne!(before, source::source_epoch(&fixture.repo).unwrap());
        assert_ne!(
            opus_before,
            capture_git_source_epoch(&fixture.repo).unwrap()
        );
        assert!(!fixture.marker.exists(), "source epochs executed {key}");
    }
}

#[test]
fn snapshots_reject_content_filters_without_executing_or_rewriting_them() {
    for key in [
        "filter.attack.clean",
        "filter.attack.smudge",
        "filter.attack.process",
    ] {
        for opus in [false, true] {
            let fixture = Fixture::new("tracked.txt filter=attack\n");
            fixture.configure(key);
            let result = if opus {
                create_isolated_worktree(
                    &fixture.repo,
                    &fixture.state,
                    "00000000-0000-4000-8000-000000000001",
                )
                .map(|_| ())
                .map_err(|error| error.to_string())
            } else {
                source::create_snapshot(
                    &fixture.repo,
                    &fixture.state,
                    "00000000-0000-4000-8000-000000000001",
                )
                .map(|_| ())
                .map_err(|error| error.to_string())
            };
            assert!(
                !fixture.marker.exists(),
                "snapshot executed {key}; opus={opus}: {result:?}"
            );
            assert!(result.unwrap_err().contains("content filters"));
            assert_eq!(
                fs::read(fixture.repo.join("tracked.txt")).unwrap(),
                b"accepted dirty bytes\n"
            );
        }
    }
}

#[test]
fn snapshots_do_not_run_repository_hooks_or_fsmonitor() {
    for opus in [false, true] {
        let fixture = Fixture::new("");
        fixture.configure("core.fsmonitor");
        let hooks = fixture._root.path().join("hooks");
        fs::create_dir(&hooks).unwrap();
        for hook in [
            "post-checkout",
            "pre-commit",
            "post-commit",
            "reference-transaction",
        ] {
            fs::copy(&fixture.helper, hooks.join(hook)).unwrap();
        }
        git(
            &fixture.repo,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );
        if opus {
            create_isolated_worktree(
                &fixture.repo,
                &fixture.state,
                "00000000-0000-4000-8000-000000000001",
            )
            .unwrap();
        } else {
            source::create_snapshot(
                &fixture.repo,
                &fixture.state,
                "00000000-0000-4000-8000-000000000001",
            )
            .unwrap();
        }
        assert!(
            !fixture.marker.exists(),
            "snapshot executed hooks/fsmonitor; opus={opus}"
        );
    }
}

#[test]
fn snapshot_checks_target_worktree_config_before_any_checkout() {
    for opus in [false, true] {
        let fixture = Fixture::new("tracked.txt filter=attack\n");
        let included = fixture._root.path().join("worktree-filter-config");
        fs::write(
            &included,
            format!(
                "[filter \"attack\"]\n\tsmudge = {}\n",
                fixture.helper.display()
            ),
        )
        .unwrap();
        git(
            &fixture.repo,
            &[
                "config",
                "includeIf.gitdir:**/worktrees/**.path",
                included.to_str().unwrap(),
            ],
        );
        source::source_epoch(&fixture.repo).unwrap();
        let result = if opus {
            create_isolated_worktree(
                &fixture.repo,
                &fixture.state,
                "00000000-0000-4000-8000-000000000001",
            )
            .map(|_| ())
            .map_err(|error| error.to_string())
        } else {
            source::create_snapshot(
                &fixture.repo,
                &fixture.state,
                "00000000-0000-4000-8000-000000000001",
            )
            .map(|_| ())
            .map_err(|error| error.to_string())
        };
        assert!(
            !fixture.marker.exists(),
            "target checkout executed conditional smudge; opus={opus}: {result:?}"
        );
        assert!(result.unwrap_err().contains("content filters"));
    }
}

#[test]
fn cli_scrubs_hostile_git_environment_before_project_inspection() {
    let fixture = Fixture::new("");
    let result = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["p00", "prepare", "--project"])
        .arg(&fixture.repo)
        .arg("--state-root")
        .arg(&fixture.state)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.fsmonitor")
        .env("GIT_CONFIG_VALUE_0", &fixture.helper)
        .env("GIT_EXTERNAL_DIFF", &fixture.helper)
        .env("GIT_DIR", fixture._root.path().join("nonexistent-git-dir"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        !fixture.marker.exists(),
        "CLI executed environment-controlled Git extension"
    );
}

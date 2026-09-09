//! The canonical `scalens` binary and the `orch` alias are one implementation:
//! same commands, same exit codes, and output that differs only by the label.

use std::process::{Command, Output};

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");
const ORCH: &str = env!("CARGO_BIN_EXE_orch");

fn run(binary: &str, args: &[&str]) -> Output {
    Command::new(binary).args(args).output().unwrap()
}

#[test]
fn help_is_labelled_per_binary_and_otherwise_identical() {
    let scalens = run(SCALENS, &["p00", "--help"]);
    let orch = run(ORCH, &["p00", "--help"]);
    assert!(scalens.status.success() && orch.status.success());

    let scalens_help = String::from_utf8(scalens.stdout).unwrap();
    let orch_help = String::from_utf8(orch.stdout).unwrap();
    assert!(orch_help.contains("orch p00 plan --project . --state-root ../.orch-p00"));
    assert!(scalens_help.contains("scalens p00 plan --project . --state-root ../.orch-p00"));
    assert_eq!(scalens_help.replace("scalens", "orch"), orch_help);
}

#[test]
fn usage_errors_share_one_implementation() {
    let scalens = run(SCALENS, &["validate"]);
    let orch = run(ORCH, &["validate"]);
    assert_eq!(scalens.status.code(), Some(2));
    assert_eq!(scalens.status.code(), orch.status.code());

    let scalens_error = String::from_utf8(scalens.stderr).unwrap();
    let orch_error = String::from_utf8(orch.stderr).unwrap();
    assert!(orch_error.starts_with("orch: usage: orch validate "));
    assert!(scalens_error.starts_with("scalens: usage: scalens validate "));
    assert_eq!(scalens_error.replace("scalens", "orch"), orch_error);
}

#[test]
fn both_binaries_validate_the_canonical_skill() {
    let root = session_command_center_preview::validation::repository_root_from_manifest().unwrap();
    let skill = root.join("plugins/scalens/skills/scalens");
    for binary in [SCALENS, ORCH] {
        let output = run(binary, &["validate", "skill", skill.to_str().unwrap()]);
        assert!(
            output.status.success(),
            "{binary} rejected the canonical skill: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

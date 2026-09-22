//! `scalens` is the only command: help, usage errors and guidance name it, and
//! the retired `orch` label appears nowhere in that output.

use std::process::{Command, Output};

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");

fn run(args: &[&str]) -> Output {
    Command::new(SCALENS).args(args).output().unwrap()
}

fn names_retired_label(text: &str) -> bool {
    regex::Regex::new(r"(?i)\borch\b").unwrap().is_match(text)
}

#[test]
fn only_the_scalens_binary_is_built() {
    assert!(option_env!("CARGO_BIN_EXE_orch").is_none());
}

#[test]
fn help_names_only_scalens() {
    let output = run(&["p00", "--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("scalens p00 plan --project . --state-root ../.scalens-p00"));
    assert!(!names_retired_label(&help), "{help}");
}

#[test]
fn usage_errors_name_only_scalens() {
    for (args, prefix) in [
        (&[][..], "scalens: usage: scalens <learning|"),
        (&["validate"][..], "scalens: usage: scalens validate "),
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.starts_with(prefix), "{error}");
        assert!(!names_retired_label(&error), "{error}");
    }
}

#[test]
fn the_binary_validates_the_canonical_skill() {
    let root = session_command_center_preview::validation::repository_root_from_manifest().unwrap();
    let skill = root.join("plugins/scalens/skills/scalens");
    let output = run(&["validate", "skill", skill.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "scalens rejected the canonical skill: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn top_level_help_prints_usage_and_succeeds() {
    for flag in ["--help", "-h", "help"] {
        let output = run(&[flag]);
        assert!(output.status.success(), "{flag}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(
            help.starts_with("usage: scalens <learning|"),
            "{flag}: {help}"
        );
    }
    // Without a command it is still a usage error.
    assert_eq!(run(&[]).status.code(), Some(2));
}

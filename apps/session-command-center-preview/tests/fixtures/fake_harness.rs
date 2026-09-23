//! Deterministic fake harness CLIs for the observed-harness tests.
//!
//! A native fake is a small Rust program compiled with `rustc` at test time:
//! it prints the version line it was built with and one fixed text per
//! argument list, and appends every argument list it receives to
//! `<executable>.calls`.  The version line is compiled in, so two releases
//! always have two digests.  Nothing here calls a provider or the network.
//!
//! The help texts carry exactly the options the shipped harness families
//! require, so a test states what a fake lacks or adds rather than copying
//! a real CLI's help.  A release string appears nowhere but in the test that
//! chooses it.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One compiled fake CLI.
pub struct NativeCli {
    pub path: PathBuf,
}

impl NativeCli {
    /// Compile a fake at `dir/name` that prints `version_line` for
    /// `--version` and `responses[i].1` for the argument list
    /// `responses[i].0` (arguments joined by one space).  Anything else exits
    /// 2.  `exit_codes` overrides the exit status of one argument list.
    pub fn build(
        dir: &Path,
        name: &str,
        version_line: &str,
        responses: &[(String, String)],
    ) -> Self {
        Self::build_with_exits(dir, name, version_line, responses, &[])
    }

    pub fn build_with_exits(
        dir: &Path,
        name: &str,
        version_line: &str,
        responses: &[(String, String)],
        exit_codes: &[(String, i32)],
    ) -> Self {
        fs::create_dir_all(dir).expect("fake directory");
        let source = dir.join(format!("{name}.rs"));
        let path = dir.join(name);
        let table = responses
            .iter()
            .map(|(args, output)| format!("    ({args:?}, {output:?}),\n"))
            .collect::<String>();
        let exits = exit_codes
            .iter()
            .map(|(args, code)| format!("    ({args:?}, {code}),\n"))
            .collect::<String>();
        fs::write(
            &source,
            format!(
                r#"
use std::io::Write;

const VERSION: &str = {version_line:?};
const RESPONSES: &[(&str, &str)] = &[
{table}];
const EXITS: &[(&str, i32)] = &[
{exits}];

fn main() {{
    let args = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    if let Ok(exe) = std::env::current_exe() {{
        let log = format!("{{}}.calls", exe.display());
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log) {{
            let _ = writeln!(file, "{{args}}");
        }}
    }}
    let code = EXITS.iter().find(|(key, _)| *key == args).map(|(_, code)| *code);
    if args == "--version" {{
        println!("{{VERSION}}");
        std::process::exit(code.unwrap_or(0));
    }}
    match RESPONSES.iter().find(|(key, _)| *key == args) {{
        Some((_, output)) => {{
            print!("{{output}}");
            std::process::exit(code.unwrap_or(0));
        }}
        None => {{
            eprintln!("fake: unknown arguments: {{args}}");
            std::process::exit(2);
        }}
    }}
}}
"#
            ),
        )
        .expect("fake source");
        let output = Command::new("rustc")
            .args(["--edition=2024", "-C", "debuginfo=0"])
            .arg(&source)
            .arg("-o")
            .arg(&path)
            .output()
            .expect("rustc runs");
        assert!(
            output.status.success(),
            "fake CLI compilation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Self { path }
    }

    /// Every argument list this fake received, one per line.
    pub fn calls(&self) -> String {
        let canonical = self
            .path
            .canonicalize()
            .unwrap_or_else(|_| self.path.clone());
        fs::read_to_string(format!("{}.calls", canonical.display())).unwrap_or_default()
    }

    pub fn received(&self, args: &str) -> bool {
        self.calls().lines().any(|line| line == args)
    }
}

/// A shell script in place of a native executable.
pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("script directory");
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("script");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("script mode");
    path
}

fn option_lines(options: &[&str]) -> String {
    options
        .iter()
        .map(|option| format!("  {option} <value>    fixture option\n"))
        .collect()
}

/// Options the Claude Code adapter requires and matches by option alone.
pub const CLAUDE_OPTIONS: &[&str] = &[
    "--add-dir",
    "--append-system-prompt",
    "--effort",
    "--mcp-config",
    "--model",
    "--name",
    "--no-chrome",
    "--no-session-persistence",
    "--print",
    "--prompt-suggestions",
    "--resume",
    "--safe-mode",
    "--session-id",
    "--settings",
    "--strict-mcp-config",
    "--tools",
    "--verbose",
];

/// What a fake Claude Code offers beyond the required options.
#[derive(Clone, Copy, Default)]
pub struct ClaudeExtras {
    /// `--exclude-dynamic-system-prompt-sections` and `--permission-prompts`.
    pub optional: bool,
}

/// The probe responses of a fake Claude Code without the options in `omit`.
pub fn claude_responses(omit: &[&str], extras: ClaudeExtras) -> Vec<(String, String)> {
    let kept = CLAUDE_OPTIONS
        .iter()
        .copied()
        .filter(|option| !omit.contains(option))
        .collect::<Vec<_>>();
    let mut root = format!(
        "Usage: claude [options]\n\nOptions:\n{}",
        option_lines(&kept)
    );
    if !omit.contains(&"--output-format") {
        root.push_str(
            "  --output-format <format>   (choices: \"text\", \"json\", \"stream-json\")\n",
        );
    }
    if !omit.contains(&"--permission-mode") {
        root.push_str("  --permission-mode <mode>   (choices: \"dontAsk\", \"plan\")\n");
    }
    // Offered by the CLI, refused by Scalens: listed, never used.
    root.push_str(
        "  --dangerously-skip-permissions   bypass\n  --fallback-model <model>   fallback\n",
    );
    if extras.optional {
        root.push_str(
            "  --exclude-dynamic-system-prompt-sections\n      Move per-machine sections.\n",
        );
        root.push_str(
            "  --permission-prompts <target>   \"host\" or \"none\" (choices: \"host\", \"none\")\n",
        );
    }
    root.push_str("\nCommands:\n  auth                 Manage authentication\n");
    vec![
        ("--help".to_owned(), root),
        (
            "auth status --help".to_owned(),
            "Usage: claude auth status [options]\n  --json  Output as JSON\n".to_owned(),
        ),
    ]
}

/// The version line Claude Code prints for `release`.
pub fn claude_version(release: &str) -> String {
    format!("{release} (Claude Code)")
}

/// Options the Codex `exec` subcommand must list.
pub const CODEX_EXEC_OPTIONS: &[&str] = &[
    "--cd",
    "--config",
    "--ignore-rules",
    "--ignore-user-config",
    "--json",
    "--model",
    "--output-last-message",
    "--output-schema",
    "--skip-git-repo-check",
];

/// What a fake Codex offers beyond the required options.
#[derive(Clone, Default)]
pub struct CodexExtras {
    /// `exec --disable <FEATURE>`.
    pub disable: bool,
    /// Rows of `codex features list`.
    pub features: Vec<&'static str>,
}

/// `(arguments, output)` of the Codex help probes without the `exec`
/// options in `omit`.
pub fn codex_help(omit: &[&str], extras: &CodexExtras) -> Vec<(String, String)> {
    let kept = CODEX_EXEC_OPTIONS
        .iter()
        .copied()
        .filter(|option| !omit.contains(option))
        .collect::<Vec<_>>();
    let mut exec = format!(
        "Usage: codex exec [OPTIONS]\n\nOptions:\n{}",
        option_lines(&kept)
    );
    if !omit.contains(&"--sandbox") {
        exec.push_str("  -s, --sandbox <SANDBOX_MODE>\n          [possible values: read-only, workspace-write]\n");
    }
    exec.push_str("      --dangerously-bypass-approvals-and-sandbox\n");
    if extras.disable {
        exec.push_str("      --disable <FEATURE>\n          Disable a feature (repeatable)\n");
    }
    let features = extras
        .features
        .iter()
        .map(|feature| format!("{feature:<40} stable             true\n"))
        .collect::<String>();
    vec![
        (
            "--help".to_owned(),
            "Commands:\n  exec              Run Codex non-interactively\n  login             Manage login\n  debug             Debugging tools\n  features          Inspect feature flags\n".to_owned(),
        ),
        ("exec --help".to_owned(), exec),
        (
            "login --help".to_owned(),
            "Commands:\n  status  Show login status\n".to_owned(),
        ),
        (
            "debug models --help".to_owned(),
            "Options:\n      --bundled\n          Skip refresh\n".to_owned(),
        ),
        ("features list".to_owned(), features),
    ]
}

/// What a fake OpenCode offers beyond the required options.
#[derive(Clone, Copy, Default)]
pub struct OpenCodeExtras {
    pub standalone: bool,
    /// A separate `--variant` flag.
    pub variant_flag: bool,
    /// `--model` documents the `provider/model#variant` form.
    pub variant_suffix: bool,
}

/// The probe responses of a fake OpenCode.  `models` is what `opencode
/// models` (with or without `--standalone`) lists.
pub fn opencode_responses(extras: OpenCodeExtras, models: &str) -> Vec<(String, String)> {
    let mut run = String::from(
        "USAGE\n  opencode run [flags] [<message...>]\n\nFLAGS\n  --session, -s string    Session ID to continue\n  --agent string          Agent to use\n  --format choice         Output format (choices: default, json)\n",
    );
    run.push_str(if extras.variant_suffix {
        "  --model, -m string      Model to use in the format provider/model#variant\n"
    } else {
        "  --model, -m string      Model to use\n"
    });
    if extras.variant_flag {
        run.push_str("  --variant string        Model variant\n");
    }
    if extras.standalone {
        run.push_str("  --standalone            Run with a private server\n");
    }
    run.push_str("  --auto                  Auto-approve permissions\n");
    let mut models_help = String::from("USAGE\n  opencode models [flags]\n");
    if extras.standalone {
        models_help.push_str("  --standalone   Run with a private server\n");
    }
    vec![
        (
            "--help".to_owned(),
            "SUBCOMMANDS\n  models   List all available models\n  run      Run OpenCode with a message\n".to_owned(),
        ),
        ("run --help".to_owned(), run),
        ("models --help".to_owned(), models_help),
        ("models".to_owned(), models.to_owned()),
        ("models --standalone".to_owned(), models.to_owned()),
    ]
}

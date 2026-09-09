//! Git commands used by the trusted controller, outside Worker isolation.
//!
//! Repository configuration must not turn an inspection, snapshot or delivery
//! into arbitrary program execution. External diff and text conversion are
//! disabled by the callers' diff flags. Content filters are unsupported: reject
//! their configuration rather than silently committing different bytes.

use std::env;
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

/// Prepare a checked command in a repository. Callers may add only fixed local
/// Git operations; this is not a general-purpose network or user-command API.
pub fn command(repo: &Path) -> Result<Command, String> {
    checked_command(&[OsStr::new("-C"), repo.as_os_str()])
}

pub(crate) fn command_with_prefix(prefix: &[&str]) -> Result<Command, String> {
    checked_command(&prefix.iter().map(OsStr::new).collect::<Vec<_>>())
}

fn checked_command(prefix: &[&OsStr]) -> Result<Command, String> {
    let output = base_command()
        .args(prefix)
        .args([
            "config",
            "--includes",
            "--null",
            "--name-only",
            "--get-regexp",
            r"^filter\..*\.(clean|smudge|process)$",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|cause| format!("cannot inspect trusted Git configuration: {cause}"))?;
    if !output.stdout.is_empty() {
        return Err("Git content filters are unsupported for trusted snapshots and delivery; use a source repository without configured clean, smudge or process filters".into());
    }
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err("cannot inspect trusted Git configuration".into());
    }
    let mut command = base_command();
    command.args(prefix);
    Ok(command)
}

fn base_command() -> Command {
    let mut command = Command::new("git");
    command.env_clear();
    for key in ["HOME", "PATH", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    command.envs([
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", "/usr/bin/false"),
        ("SSH_ASKPASS", "/usr/bin/false"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GCM_INTERACTIVE", "Never"),
    ]);
    command.arg("--no-pager");
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "core.pager=",
        "credential.helper=",
        "commit.gpgSign=false",
        "tag.gpgSign=false",
        "gc.auto=0",
        "maintenance.auto=false",
        "submodule.recurse=false",
        "protocol.allow=never",
    ] {
        command.args(["-c", setting]);
    }
    command
}

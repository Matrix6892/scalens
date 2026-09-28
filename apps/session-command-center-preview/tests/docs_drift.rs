//! Documentation must not drift from the runtime: `LLM-INDEX.md` routes every
//! CLI group, relative Markdown links resolve, and `continue.md` stays a
//! handoff instead of growing into an archive.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use regex::Regex;
use walkdir::WalkDir;

const SCALENS: &str = env!("CARGO_BIN_EXE_scalens");

/// Directories that hold build output, runtime state or third-party material.
const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "target",
    "artifacts",
    "graphify-out",
    "tmp",
    ".tmp",
    ".planning",
    ".scalens-context",
    "node_modules",
];

fn repository_root() -> PathBuf {
    session_command_center_preview::validation::repository_root_from_manifest().unwrap()
}

/// The group list comes from the usage error itself, so the test follows the
/// binary rather than a copy of its command table.
fn cli_groups() -> Vec<String> {
    let output = Command::new(SCALENS).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let line = stderr.lines().next().unwrap_or_default();
    let start = line.find('<').map(|index| index + 1).unwrap();
    let end = line[start..].find('>').map(|index| index + start).unwrap();
    let groups = line[start..end]
        .split('|')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert!(groups.len() >= 10, "unexpected usage line: {line}");
    groups
}

#[test]
fn llm_index_routes_every_cli_group() {
    let index = fs::read_to_string(repository_root().join("LLM-INDEX.md")).unwrap();
    let missing = cli_groups()
        .into_iter()
        .filter(|group| !index.contains(&format!("`{group}")))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "LLM-INDEX.md does not name these CLI groups in its runtime entry point: {missing:?}"
    );
}

#[test]
fn relative_markdown_links_resolve() {
    let root = repository_root();
    let link = Regex::new(r"\]\(([^)\s]+)\)").unwrap();
    let mut broken = Vec::new();
    let walker = WalkDir::new(&root).into_iter().filter_entry(|entry| {
        !(entry.file_type().is_dir()
            && SKIPPED_DIRS.contains(&entry.file_name().to_string_lossy().as_ref()))
    });
    for entry in walker {
        let entry = entry.unwrap();
        if !entry.file_type().is_file()
            || entry
                .path()
                .extension()
                .is_none_or(|extension| extension != "md")
        {
            continue;
        }
        let text = fs::read_to_string(entry.path()).unwrap();
        for capture in link.captures_iter(&text) {
            let href = &capture[1];
            if href.starts_with("http://")
                || href.starts_with("https://")
                || href.starts_with("mailto:")
                || href.starts_with('#')
            {
                continue;
            }
            let target = href.split('#').next().unwrap_or_default();
            if target.is_empty() {
                continue;
            }
            let resolved = entry.path().parent().unwrap().join(target);
            if !resolved.exists() {
                let file = entry.path().strip_prefix(&root).unwrap().display();
                broken.push(format!("{file} -> {href}"));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "relative Markdown links that do not resolve:\n{}",
        broken.join("\n")
    );
}

#[test]
fn continue_md_stays_a_handoff() {
    let bytes = fs::metadata(repository_root().join("continue.md"))
        .unwrap()
        .len();
    assert!(
        bytes <= 40_000,
        "continue.md is {bytes} bytes; move finished checkpoints to docs/archive/ and keep the current state"
    );
}

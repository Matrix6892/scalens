//! Documentation must not drift from the runtime: `LLM-INDEX.md` routes every
//! CLI group, local Markdown links resolve, and `continue.md` stays a
//! handoff instead of growing into an archive.

use std::fs;
use std::path::{Path, PathBuf};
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
fn local_markdown_links_resolve() {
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
            let resolved = entry
                .path()
                .parent()
                .unwrap()
                .join(editor_link_path(target));
            if !resolved.exists() {
                let file = entry.path().strip_prefix(&root).unwrap().display();
                broken.push(format!("{file} -> {href}"));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "local Markdown links that do not resolve:\n{}",
        broken.join("\n")
    );
}

/// Codex editor links may append a positive line number to an absolute path.
/// Existing colon filenames and relative paths keep their literal meaning.
fn editor_link_path(target: &str) -> &str {
    if Path::new(target).is_absolute()
        && !Path::new(target).exists()
        && let Some((path, line)) = target.rsplit_once(':')
        && line.parse::<usize>().is_ok_and(|number| number > 0)
    {
        path
    } else {
        target
    }
}

#[test]
fn editor_links_keep_file_existence_and_positive_line_checks() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("source.rs");
    fs::write(&file, "source\n").unwrap();
    assert!(Path::new(editor_link_path(&format!("{}:12", file.display()))).exists());
    for suffix in ["0", "unknown", "-1"] {
        assert!(!Path::new(editor_link_path(&format!("{}:{suffix}", file.display()))).exists());
    }
    let missing = directory.path().join("missing.rs");
    assert!(!Path::new(editor_link_path(&format!("{}:12", missing.display()))).exists());
    let colon_file = directory.path().join("literal:12");
    fs::write(&colon_file, "literal\n").unwrap();
    assert_eq!(
        editor_link_path(colon_file.to_str().unwrap()),
        colon_file.to_str().unwrap()
    );
    assert_eq!(editor_link_path("docs/source.md:12"), "docs/source.md:12");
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

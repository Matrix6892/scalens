//! Repository-owned validation that avoids language-specific helper scripts.

use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;
use thiserror::Error;
use walkdir::WalkDir;

use crate::worker::read_file;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ValidationError(String);

fn error(message: impl Into<String>) -> ValidationError {
    ValidationError(message.into())
}

pub fn json_file(path: &Path) -> Result<(), ValidationError> {
    let bytes = read_file(path, 32 * 1024 * 1024, "JSON file").map_err(error)?;
    let _: Value = serde_json::from_slice(&bytes)
        .map_err(|cause| error(format!("{} is invalid JSON: {cause}", path.display())))?;
    Ok(())
}

pub fn skill(directory: &Path) -> Result<(), ValidationError> {
    let directory = directory
        .canonicalize()
        .map_err(|cause| error(format!("skill directory is unavailable: {cause}")))?;
    if !directory.is_dir() {
        return Err(error("skill path must be a directory"));
    }
    let skill_path = directory.join("SKILL.md");
    let bytes = read_file(&skill_path, 4 * 1024 * 1024, "SKILL.md").map_err(error)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|cause| error(format!("SKILL.md is not UTF-8: {cause}")))?;
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return Err(error("SKILL.md must start with YAML frontmatter"));
    }
    let mut frontmatter = Vec::new();
    let mut closed = false;
    for line in &mut lines {
        if line == "---" {
            closed = true;
            break;
        }
        frontmatter.push(line);
    }
    if !closed {
        return Err(error("SKILL.md frontmatter is not closed"));
    }
    let name = frontmatter_value(&frontmatter, "name")?;
    frontmatter_value(&frontmatter, "description")?;
    if !name
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(error("skill name must use lowercase kebab-case"));
    }
    if lines.collect::<Vec<_>>().join("\n").trim().is_empty() {
        return Err(error("SKILL.md body must not be empty"));
    }
    validate_local_links(&directory, text)?;
    Ok(())
}

pub fn repository(root: &Path) -> Result<(), ValidationError> {
    let root = root
        .canonicalize()
        .map_err(|cause| error(format!("repository root is unavailable: {cause}")))?;
    for (relative, expected) in [
        ("README.md", "# Orch"),
        ("AGENTS.md", "# Orch — development entry point"),
        (
            "plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/SKILL.md",
            "name: orchestrate-deepseek-harness",
        ),
        (
            "plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json",
            "    \"name\": \"Orch project\"",
        ),
    ] {
        require_exact_line(&root.join(relative), expected)?;
    }
    if !root.join("src/delegate-to-opus/SKILL.md").is_file() {
        return Err(error("Delegate Opus compatibility skill is missing"));
    }
    let plugin = root.join("plugins/deepseek-harness-orchestrator");
    for entry in WalkDir::new(&plugin).follow_links(false) {
        let entry = entry.map_err(|cause| error(format!("cannot scan plugin tree: {cause}")))?;
        if entry.file_type().is_file() && entry.file_name() == "events.jsonl" {
            return Err(error(format!(
                "runtime learning ledger must not be committed: {}",
                entry.path().display()
            )));
        }
    }
    Ok(())
}

fn require_exact_line(path: &Path, expected: &str) -> Result<(), ValidationError> {
    let bytes = read_file(path, 16 * 1024 * 1024, "repository identity file").map_err(error)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|cause| error(format!("{} is not UTF-8: {cause}", path.display())))?;
    if !text.lines().any(|line| line == expected) {
        return Err(error(format!(
            "{} is missing exact identity line: {expected}",
            path.display()
        )));
    }
    Ok(())
}

fn frontmatter_value(lines: &[&str], name: &str) -> Result<String, ValidationError> {
    let prefix = format!("{name}:");
    let values = lines
        .iter()
        .filter_map(|line| line.strip_prefix(&prefix))
        .map(|value| value.trim().trim_matches('"').to_owned())
        .collect::<Vec<_>>();
    if values.len() != 1 || values[0].is_empty() {
        return Err(error(format!(
            "SKILL.md frontmatter requires exactly one non-empty {name}"
        )));
    }
    Ok(values[0].clone())
}

fn validate_local_links(directory: &Path, text: &str) -> Result<(), ValidationError> {
    let links = Regex::new(r"\]\(([^)]+)\)").expect("static regex");
    for capture in links.captures_iter(text) {
        let raw = capture.get(1).expect("capture").as_str();
        if raw.starts_with("http://")
            || raw.starts_with("https://")
            || raw.starts_with('#')
            || raw.starts_with("mailto:")
        {
            continue;
        }
        let path = raw.split('#').next().unwrap_or(raw);
        if path.is_empty() {
            continue;
        }
        let candidate = directory.join(path);
        let resolved = candidate
            .canonicalize()
            .map_err(|_| error(format!("SKILL.md contains a missing local link: {raw}")))?;
        if !resolved.starts_with(directory) && !is_inside_repository(&resolved, directory)? {
            return Err(error(format!(
                "SKILL.md local link escapes the repository: {raw}"
            )));
        }
    }
    Ok(())
}

fn is_inside_repository(path: &Path, from: &Path) -> Result<bool, ValidationError> {
    let mut cursor = Some(from);
    while let Some(candidate) = cursor {
        if candidate.join(".git").exists() {
            return Ok(path.starts_with(candidate));
        }
        cursor = candidate.parent();
    }
    Err(error(
        "cannot locate repository root for skill link validation",
    ))
}

pub fn repository_root_from_manifest() -> Result<PathBuf, ValidationError> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|cause| error(format!("cannot resolve repository root: {cause}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_skills_validate() {
        let root = repository_root_from_manifest().unwrap();
        skill(
            &root.join("plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"),
        )
        .unwrap();
        skill(&root.join("src/delegate-to-opus")).unwrap();
    }

    #[test]
    fn plugin_manifest_is_json() {
        let root = repository_root_from_manifest().unwrap();
        json_file(&root.join("plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json"))
            .unwrap();
    }

    #[test]
    fn canonical_repository_identity_is_valid() {
        repository(&repository_root_from_manifest().unwrap()).unwrap();
    }
}

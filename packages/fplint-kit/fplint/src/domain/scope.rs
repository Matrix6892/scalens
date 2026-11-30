use super::args::Scope;
use std::{
    collections::BTreeSet,
    path::{Component, Path},
};

/// Normalize relative path components to `/`-separated form without leading `./`.
pub fn normalize_rel(file: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in Path::new(file).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => parts.push("..".to_owned()),
            Component::RootDir => parts.push(String::new()),
            Component::Prefix(prefix) => parts.push(prefix.as_os_str().to_string_lossy().into_owned()),
        }
    }
    parts.join("/")
}

/// Exact normalized path membership (no arbitrary suffix matching across crates).
pub fn path_in_set(file: &str, set: &BTreeSet<String>) -> bool {
    let target = normalize_rel(file);
    set.iter().any(|entry| normalize_rel(entry) == target)
}

/// Add repo-root-prefixed variants (when CWD is a subdirectory of the Git root)
/// so workspace-root Cargo diagnostics match the exact changed files without suffix collisions.
pub fn with_git_prefix(cwd_paths: &BTreeSet<String>, git_prefix: &str) -> BTreeSet<String> {
    let clean_prefix = normalize_rel(git_prefix);
    let mut out = BTreeSet::new();
    for path in cwd_paths {
        let norm = normalize_rel(path);
        if !clean_prefix.is_empty() {
            out.insert(format!("{clean_prefix}/{norm}"));
        }
        out.insert(norm);
    }
    out
}

/// Resolve file and directory targets for an external `#[cfg(test)] mod <name>;`.
pub fn test_module_targets(declaring_file: &str, mod_name: &str) -> (String, String) {
    let norm = normalize_rel(declaring_file);
    let path = Path::new(&norm);
    let parent = path
        .parent()
        .map(|p| normalize_rel(&p.to_string_lossy()))
        .unwrap_or_default();
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let is_dir_owner = matches!(file_name, "lib.rs" | "main.rs" | "mod.rs");
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let base = if is_dir_owner {
        parent
    } else if parent.is_empty() {
        stem.to_owned()
    } else {
        format!("{parent}/{stem}")
    };
    if base.is_empty() {
        (format!("{mod_name}.rs"), mod_name.to_owned())
    } else {
        (format!("{base}/{mod_name}.rs"), format!("{base}/{mod_name}"))
    }
}

/// Check whether a file belongs to any resolved external test module file or subtree.
pub fn is_excluded_test_module(
    file: &str,
    excluded_files: &BTreeSet<String>,
    excluded_dirs: &BTreeSet<String>,
) -> bool {
    let norm = normalize_rel(file);
    if excluded_files.contains(&norm) {
        return true;
    }
    excluded_dirs
        .iter()
        .any(|dir| norm.strip_prefix(dir.as_str()).is_some_and(|rest| rest.starts_with('/')))
}

pub fn git_paths(output: &[u8]) -> Result<BTreeSet<String>, String> {
    let text = std::str::from_utf8(output).map_err(|err| format!("invalid UTF-8 Git path: {err}"))?;
    Ok(text
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

pub enum Selection {
    Changed(BTreeSet<String>),
    Full,
    Fallback(String),
}

pub fn selection(
    scope: Scope,
    changes: impl FnOnce() -> Result<BTreeSet<String>, String>,
) -> Result<Selection, String> {
    if scope == Scope::Full {
        return Ok(Selection::Full);
    }
    match changes() {
        Ok(set) => Ok(Selection::Changed(set)),
        Err(err) if scope == Scope::ChangedOrFull => Ok(Selection::Fallback(err)),
        Err(err) => Err(err),
    }
}

use super::args::Scope;
use std::{collections::BTreeSet, path::Path};

/// Compare complete components, including when Cargo reports a workspace-relative suffix.
pub fn path_in_set(file: &str, set: &BTreeSet<String>) -> bool {
    let file = Path::new(file).strip_prefix(".").unwrap_or(Path::new(file));
    set.iter().any(|entry| {
        let path = Path::new(entry);
        path.ends_with(file) || file.ends_with(path)
    })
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

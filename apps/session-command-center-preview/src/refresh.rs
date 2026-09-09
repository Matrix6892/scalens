//! Synchronous source refresh: re-runs the existing adapters against the
//! opened project and imports every successful discovery into the registry.
//! Provider stores are only read; provider files are never touched.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::{
    AdapterError, CodexAdapter, DeepSeekHarnessAdapter, ProjectRef, Registry, SessionRecord,
    SessionSourceAdapter,
};

pub const REFRESH_SOURCES_LABEL: &str = "Refresh sources";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshOutcome {
    pub imported: usize,
    pub warnings: Vec<String>,
}

/// The minimum immutable configuration needed to repeat discovery.
#[derive(Clone)]
pub struct SourceRefresher {
    project: ProjectRef,
    codex: CodexAdapter,
    deepseek: DeepSeekHarnessAdapter,
}

impl SourceRefresher {
    pub fn new(
        project: ProjectRef,
        codex_root: impl Into<PathBuf>,
        deepseek_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            project,
            codex: CodexAdapter::new(codex_root),
            deepseek: DeepSeekHarnessAdapter::new(deepseek_root),
        }
    }

    pub fn refresh(&self, registry: &mut Registry) -> Result<RefreshOutcome> {
        apply_refresh(
            registry,
            self.codex.discover(&self.project),
            self.deepseek.discover(&self.project),
        )
    }
}

/// Imports successful discoveries and retains failures as named warnings.
pub fn apply_refresh(
    registry: &mut Registry,
    codex: Result<Vec<SessionRecord>, AdapterError>,
    deepseek: Result<Vec<SessionRecord>, AdapterError>,
) -> Result<RefreshOutcome> {
    // ponytail: adapters return `Ok` for missing roots, so tests inject only
    // their Result values instead of introducing a mock adapter framework.
    let mut warnings = Vec::new();
    let mut records = Vec::new();
    match codex {
        Ok(discovered) => records.extend(discovered),
        Err(error) => warnings.push(format!("Codex: {error}")),
    }
    match deepseek {
        Ok(discovered) => records.extend(discovered),
        Err(error) => warnings.push(format!("DeepSeek Harness: {error}")),
    }
    registry.start_operation("session-import")?;
    registry.import(&records)?;
    registry.complete_operation("session-import")?;
    Ok(RefreshOutcome {
        imported: records.len(),
        warnings,
    })
}

/// Cache only provider metadata. Unix identity/change time catches replacement
/// and same-size rewrites even when a writer restores the original mtime.
/// Platforms without this identity never reuse a parsed entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileStamp {
    #[cfg(unix)]
    identity: (u64, u64, u64, i64, i64, i64, i64),
}

pub(crate) fn file_stamp(path: &Path) -> Option<FileStamp> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = std::fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        Some(FileStamp {
            identity: (
                metadata.dev(),
                metadata.ino(),
                metadata.len(),
                metadata.mtime(),
                metadata.mtime_nsec(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            ),
        })
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

#[cfg(test)]
pub(crate) type ReadHook = std::sync::Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>>;

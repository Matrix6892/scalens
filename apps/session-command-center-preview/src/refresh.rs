//! Synchronous source refresh: re-runs the existing adapters against the
//! opened project and imports every successful discovery into the registry.
//! Provider stores are only read; provider files are never touched.

use std::path::PathBuf;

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
pub struct SourceRefresher {
    project: ProjectRef,
    codex_root: PathBuf,
    deepseek_root: PathBuf,
}

impl SourceRefresher {
    pub fn new(
        project: ProjectRef,
        codex_root: impl Into<PathBuf>,
        deepseek_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            project,
            codex_root: codex_root.into(),
            deepseek_root: deepseek_root.into(),
        }
    }

    pub fn refresh(&self, registry: &mut Registry) -> Result<RefreshOutcome> {
        apply_refresh(
            registry,
            CodexAdapter::new(&self.codex_root).discover(&self.project),
            DeepSeekHarnessAdapter::new(&self.deepseek_root).discover(&self.project),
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

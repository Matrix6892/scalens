//! Provider-neutral session contract for the local Preview.
//! Synchronous and local only: adapters implement [`SessionSourceAdapter`].

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

pub mod activation;
pub mod attribution;
pub mod brief;
pub mod cli;
mod closure;
mod codex;
pub mod cost;
pub mod credentials;
pub mod critic;
pub mod cycle;
mod deepseek;
pub mod harness;
mod held_lock;
mod history;
mod job_seam;
pub mod learning;
mod lifecycle;
pub mod models;
pub mod opus;
pub mod p00;
pub mod profiles;
pub mod quota;
mod refresh;
mod registry;
pub mod routing;
pub mod runtime_status;
mod snapshot;
pub mod storage;
pub mod trusted_git;
#[cfg(feature = "gui")]
pub mod ui;
pub mod validation;
pub mod worker;
pub use closure::{ClosureDraft, ClosureDraftError};
pub use codex::CodexAdapter;
pub use deepseek::DeepSeekHarnessAdapter;
pub use job_seam::{DurableJobAdapter, DurableJobRecord, DurableJobState, recover_job};
pub use lifecycle::{ActionBlocker, RequestedAction, SessionActionPreview};
pub use refresh::{REFRESH_SOURCES_LABEL, RefreshOutcome, SourceRefresher, apply_refresh};
pub use registry::{Registry, SearchHit, SearchResults, SessionClosureReceipt, SnapshotBinding};
pub use snapshot::{CleanupReceipt, RawTranscriptSnapshot, SnapshotStore};
#[cfg(feature = "gui")]
pub use ui::{CommandCenterApp, OpenSourceAction, filter_sessions, row_label};

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NativeLocator {
    provider: String,
    native_id: String,
}

impl NativeLocator {
    pub fn new(provider: impl Into<String>, native_id: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            native_id: native_id.into(),
        }
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn native_id(&self) -> &str {
        &self.native_id
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StableSessionId(String);

impl fmt::Display for StableSessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl StableSessionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn stable_session_id(locator: &NativeLocator) -> StableSessionId {
    let mut hasher = Sha256::new();
    let provider = locator.provider().as_bytes();
    let native_id = locator.native_id().as_bytes();
    hasher.update((provider.len() as u64).to_be_bytes());
    hasher.update(provider);
    hasher.update((native_id.len() as u64).to_be_bytes());
    hasher.update(native_id);
    StableSessionId(hex::encode(hasher.finalize()))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectRef {
    namespace: String,
    canonical_root: String,
}

impl ProjectRef {
    pub fn new(namespace: impl Into<String>, canonical_root: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            canonical_root: canonical_root.into(),
        }
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn canonical_root(&self) -> &str {
        &self.canonical_root
    }

    /// Match aliases only when both paths resolve to the same existing directory.
    /// Keep provider locators/source paths unchanged; unavailable paths match literally.
    pub fn matches_root(&self, candidate: &str) -> bool {
        if candidate == self.canonical_root {
            return !candidate.is_empty();
        }
        match (
            std::fs::canonicalize(candidate),
            std::fs::canonicalize(&self.canonical_root),
        ) {
            (Ok(candidate), Ok(opened)) => candidate == opened && opened.is_dir(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SessionOperation {
    Discover,
    Read,
    Open,
    Resume,
    Fork,
    Archive,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CapabilitySupport {
    Proven,
    Unsupported,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SupportError {
    #[error("operation is not proven: {0:?}")]
    NotProven(CapabilitySupport),
}

impl SupportError {
    pub fn support(&self) -> CapabilitySupport {
        match self {
            Self::NotProven(state) => *state,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityManifest {
    by_operation: BTreeMap<SessionOperation, CapabilitySupport>,
}

impl CapabilityManifest {
    pub fn new(by_operation: BTreeMap<SessionOperation, CapabilitySupport>) -> Self {
        Self { by_operation }
    }

    pub fn get(&self, operation: SessionOperation) -> CapabilitySupport {
        self.by_operation
            .get(&operation)
            .copied()
            .unwrap_or(CapabilitySupport::Unknown)
    }

    pub fn require(&self, operation: SessionOperation) -> Result<CapabilitySupport, SupportError> {
        match self.get(operation) {
            CapabilitySupport::Proven => Ok(CapabilitySupport::Proven),
            state => Err(SupportError::NotProven(state)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionState {
    Running,
    Interrupted,
    Completed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreservationState {
    ProviderOnly,
    Snapshotted,
    RegistryArchived,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RawHistoryHandle {
    OnDisk(PathBuf),
    Snapshot(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRecord {
    pub stable_id: StableSessionId,
    pub locator: NativeLocator,
    pub project: ProjectRef,
    pub title: Option<String>,
    pub workstream: Option<String>,
    pub run: Option<String>,
    pub parent: Option<StableSessionId>,
    pub execution: ExecutionState,
    pub preservation: PreservationState,
    pub model: Option<String>,
    pub usage: Option<TokenUsage>,
    pub raw_history: RawHistoryHandle,
    pub attention: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{operation:?} is {support:?}: {detail}")]
pub struct AdapterError {
    pub operation: SessionOperation,
    support: CapabilitySupport,
    pub detail: String,
}

impl AdapterError {
    pub fn unsupported(operation: SessionOperation, detail: impl Into<String>) -> Self {
        Self {
            operation,
            support: CapabilitySupport::Unsupported,
            detail: detail.into(),
        }
    }

    pub fn unknown(operation: SessionOperation, detail: impl Into<String>) -> Self {
        Self {
            operation,
            support: CapabilitySupport::Unknown,
            detail: detail.into(),
        }
    }

    pub fn schema_drift(operation: SessionOperation, detail: impl Into<String>) -> Self {
        Self::unknown(operation, detail)
    }

    pub fn support(&self) -> CapabilitySupport {
        self.support
    }
}

pub trait SessionSourceAdapter {
    fn capabilities(&self) -> &CapabilityManifest;
    fn discover(&self, project: &ProjectRef) -> Result<Vec<SessionRecord>, AdapterError>;
    fn read(&self, locator: &NativeLocator) -> Result<SessionRecord, AdapterError>;
    fn open(&self, locator: &NativeLocator) -> Result<(), AdapterError>;
}

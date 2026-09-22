//! The one typed preservation transition of `scalens.session-preservation.v1`.
//!
//! Registry owns preservation state, `SnapshotStore` owns the content-addressed
//! bytes. Every change of the persisted `(archived, binding)` pair is decided
//! here, so a refusal cannot depend on which caller asked for it. Observing
//! external execution is not an event: a re-import keeps archive and binding.

use anyhow::{Result, bail};

use crate::SnapshotBinding;

/// The persisted preservation state of one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Preservation {
    /// Active session without a local snapshot.
    ActiveProviderOnly,
    /// Active session with a local snapshot.
    ActiveSnapshotted(SnapshotBinding),
    /// Archived session with a local snapshot.
    ArchivedSnapshotted(SnapshotBinding),
    /// Archived row without a local snapshot: historical or externally edited
    /// data that must stay readable and unarchivable.
    ArchivedProviderOnly,
}

/// The events that may change a [`Preservation`].
pub(super) enum Event {
    Archive(SnapshotBinding),
    Unarchive,
    Unbind,
}

impl Preservation {
    pub(super) fn new(archived: bool, binding: Option<SnapshotBinding>) -> Self {
        match (archived, binding) {
            (false, None) => Self::ActiveProviderOnly,
            (false, Some(binding)) => Self::ActiveSnapshotted(binding),
            (true, Some(binding)) => Self::ArchivedSnapshotted(binding),
            (true, None) => Self::ArchivedProviderOnly,
        }
    }

    pub(super) fn archived(&self) -> bool {
        matches!(
            self,
            Self::ArchivedSnapshotted(_) | Self::ArchivedProviderOnly
        )
    }

    pub(super) fn binding(&self) -> Option<&SnapshotBinding> {
        match self {
            Self::ActiveSnapshotted(binding) | Self::ArchivedSnapshotted(binding) => Some(binding),
            Self::ActiveProviderOnly | Self::ArchivedProviderOnly => None,
        }
    }

    /// The only legal preservation transitions. An illegal event refuses and
    /// leaves the stored record exactly as it was.
    pub(super) fn apply(self, event: Event) -> Result<Self> {
        Ok(match (self, event) {
            (_, Event::Archive(binding)) => Self::ArchivedSnapshotted(binding),
            (Self::ArchivedSnapshotted(binding), Event::Unarchive) => {
                Self::ActiveSnapshotted(binding)
            }
            (Self::ArchivedProviderOnly, Event::Unarchive) => Self::ActiveProviderOnly,
            (state @ (Self::ActiveProviderOnly | Self::ActiveSnapshotted(_)), Event::Unarchive) => {
                state
            }
            (Self::ArchivedSnapshotted(_) | Self::ArchivedProviderOnly, Event::Unbind) => {
                bail!("an archived session keeps its snapshot binding until it is unarchived")
            }
            (Self::ActiveProviderOnly | Self::ActiveSnapshotted(_), Event::Unbind) => {
                Self::ActiveProviderOnly
            }
        })
    }
}

/// A binding names 64 hexadecimal SHA-256 characters and a byte count SQLite can
/// hold. A valid digest is normalized to lowercase; anything else is refused
/// instead of being stored as a record that later reads as a working snapshot.
pub(super) fn checked_binding(digest: &str, size_bytes: u64) -> Result<SnapshotBinding> {
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("snapshot digest is not 64 hexadecimal SHA-256 characters: {digest:?}")
    }
    if i64::try_from(size_bytes).is_err() {
        bail!("snapshot size {size_bytes} exceeds SQLite INTEGER")
    }
    Ok(SnapshotBinding {
        digest: digest.to_ascii_lowercase(),
        size_bytes,
    })
}

/// Read one persisted binding. A malformed digest or a negative size is an error
/// naming the record, never an absent binding and never a size of zero.
pub(super) fn stored_binding(digest: String, size_bytes: i64) -> Result<SnapshotBinding> {
    let Ok(size_bytes) = u64::try_from(size_bytes) else {
        bail!("stored snapshot size is negative: {size_bytes}")
    };
    checked_binding(&digest, size_bytes)
}

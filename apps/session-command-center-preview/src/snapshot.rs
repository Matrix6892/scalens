use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawTranscriptSnapshot {
    pub source_identity: String,
    pub digest: String,
    pub size_bytes: u64,
    pub captured_unix_ms: u128,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupReceipt {
    pub digest: String,
    pub removed_bytes: u64,
}

pub struct SnapshotStore {
    root: PathBuf,
}

impl SnapshotStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root).context("create snapshot directory")?;
        Ok(Self {
            root: root.canonicalize().context("resolve snapshot directory")?,
        })
    }

    pub fn capture(
        &self,
        source_identity: impl Into<String>,
        source: &Path,
    ) -> Result<RawTranscriptSnapshot> {
        let bytes = fs::read(source).with_context(|| format!("read {}", source.display()))?;
        let digest = hex::encode(Sha256::digest(&bytes));
        let path = self.path_for_digest(&digest)?;
        if fs::symlink_metadata(&path).is_err() {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let temporary = self
                .root
                .join(format!(".{digest}.tmp-{}-{unique}", std::process::id()));
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
                .context("create atomic snapshot temp file")?;
            output.write_all(&bytes).context("write snapshot bytes")?;
            output.sync_all().context("sync snapshot bytes")?;
            match fs::hard_link(&temporary, &path) {
                Ok(()) => fs::remove_file(&temporary).context("remove published snapshot temp")?,
                Err(_) if fs::symlink_metadata(&path).is_ok() => {
                    fs::remove_file(&temporary).context("remove duplicate snapshot temp")?;
                }
                Err(error) => return Err(error).context("publish snapshot"),
            }
        }
        self.verify_snapshot(&path, &digest)?;
        Ok(RawTranscriptSnapshot {
            source_identity: source_identity.into(),
            digest,
            size_bytes: bytes.len() as u64,
            captured_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            path,
        })
    }

    pub fn export(&self, digest: &str, destination: &Path) -> Result<u64> {
        let source = self.path_for_digest(digest)?;
        self.verify_snapshot(&source, &digest.to_ascii_lowercase())?;
        fs::copy(source, destination).context("export snapshot")
    }

    pub fn export_default(&self, digest: &str) -> Result<PathBuf> {
        let exports = self.root.parent().unwrap_or(&self.root).join("exports");
        fs::create_dir_all(&exports).context("create snapshot export directory")?;
        let destination = exports.join(digest.to_ascii_lowercase());
        self.export(digest, &destination)?;
        Ok(destination)
    }

    pub fn cleanup(&self, digest: &str) -> Result<CleanupReceipt> {
        let path = self.path_for_digest(digest)?;
        self.verify_snapshot(&path, &digest.to_ascii_lowercase())?;
        let removed_bytes = fs::symlink_metadata(&path)
            .context("inspect snapshot before cleanup")?
            .len();
        fs::remove_file(path).context("cleanup snapshot")?;
        Ok(CleanupReceipt {
            digest: digest.into(),
            removed_bytes,
        })
    }

    fn path_for_digest(&self, digest: &str) -> Result<PathBuf> {
        if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            bail!("invalid SHA-256 digest")
        }
        Ok(self.root.join(digest.to_ascii_lowercase()))
    }

    fn verify_snapshot(&self, path: &Path, expected_digest: &str) -> Result<()> {
        let metadata = fs::symlink_metadata(path).context("inspect snapshot")?;
        if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
            bail!("snapshot path is not a regular file")
        }
        let actual = hex::encode(Sha256::digest(
            fs::read(path).context("verify snapshot bytes")?,
        ));
        if actual != expected_digest {
            bail!("snapshot digest does not match its content-addressed path")
        }
        Ok(())
    }
}

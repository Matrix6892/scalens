//! Attested local Worker launchers.

pub mod deepseek;
pub mod luna;
pub mod opencode;
pub mod pilot_preparation;
pub mod preflight;
pub(crate) mod process;

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(crate) fn read_file(path: &Path, maximum: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| format!("cannot read {label}: {cause}"))?;
    let metadata = file
        .metadata()
        .map_err(|cause| format!("cannot inspect {label}: {cause}"))?;
    if !metadata.is_file() || metadata.len() > maximum {
        return Err(format!("{label} is not a bounded regular file"));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.read_to_end(&mut bytes)
        .map_err(|cause| format!("cannot read {label}: {cause}"))?;
    Ok(bytes)
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    read_file(path, 1024 * 1024 * 1024, "file").map(|bytes| sha256(&bytes))
}

/// The directory a receipt lands in. A bare file name such as `receipt.json`
/// has an empty parent, which cannot be canonicalized; it means the current
/// directory.
fn receipt_parent(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

pub(crate) fn write_json_new(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        return Err("receipt path already exists; use a fresh dispatch path".into());
    }
    let parent = receipt_parent(path);
    fs::create_dir_all(parent).map_err(|cause| format!("cannot create receipt parent: {cause}"))?;
    let parent = parent
        .canonicalize()
        .map_err(|cause| format!("cannot resolve receipt parent: {cause}"))?;
    let destination = parent.join(
        path.file_name()
            .ok_or_else(|| "receipt path has no file name".to_owned())?,
    );
    if fs::symlink_metadata(&destination).is_ok() {
        return Err("receipt path already exists; use a fresh dispatch path".into());
    }
    let mut temporary = NamedTempFile::new_in(&parent)
        .map_err(|cause| format!("cannot create temporary receipt: {cause}"))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|cause| format!("cannot secure receipt: {cause}"))?;
    serde_json::to_writer_pretty(&mut temporary, value)
        .map_err(|cause| format!("cannot encode receipt: {cause}"))?;
    temporary
        .write_all(b"\n")
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|cause| format!("cannot persist receipt: {cause}"))?;
    temporary
        .persist_noclobber(destination)
        .map_err(|cause| format!("receipt path was claimed concurrently: {cause}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_receipt_file_name_lands_in_the_current_directory() {
        // Regression: `--receipt receipt.json` lost a finished 9-minute Luna
        // review because `Path::parent` is empty and cannot be canonicalized.
        assert_eq!(receipt_parent(Path::new("receipt.json")), Path::new("."));
        assert_eq!(
            receipt_parent(Path::new("runs/receipt.json")),
            Path::new("runs")
        );
        assert_eq!(receipt_parent(Path::new("/receipt.json")), Path::new("/"));
    }
}

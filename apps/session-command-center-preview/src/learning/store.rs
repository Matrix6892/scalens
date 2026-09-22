use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use fs2::FileExt;
use tempfile::NamedTempFile;

use super::{LearningError, Result};

pub(crate) const LEDGER_NAME: &str = "delegation-events.jsonl";
pub(crate) const REGISTRY_NAME: &str = "delegation-lessons.json";
const LOCK_NAME: &str = ".delegation-learning.lock";
const MAX_STATE_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct LockedState {
    root: PathBuf,
    lock: File,
}

impl LockedState {
    pub(crate) fn read_optional(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let path = self.root.join(name);
        let mut file = match open_nofollow(&path, false) {
            Ok(file) => file,
            Err(LearningError::MissingState(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take((MAX_STATE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|source| LearningError::Io {
                action: "read runtime state",
                path: path.clone(),
                source,
            })?;
        if bytes.len() > MAX_STATE_BYTES {
            return Err(LearningError::Contract(format!(
                "runtime state exceeds 16 MiB: {}",
                path.display()
            )));
        }
        Ok(Some(bytes))
    }

    pub(crate) fn read_required(&self, name: &str) -> Result<Vec<u8>> {
        self.read_optional(name)?.ok_or_else(|| {
            LearningError::MissingState(format!(
                "runtime state does not exist: {}",
                self.root.join(name).display()
            ))
        })
    }

    pub(crate) fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<()> {
        if bytes.len() > MAX_STATE_BYTES {
            return Err(LearningError::Contract(
                "runtime state would exceed 16 MiB".to_owned(),
            ));
        }
        let target = self.root.join(name);
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(LearningError::Contract(format!(
                    "runtime state target must not be a symlink: {}",
                    target.display()
                )));
            }
            Ok(_) | Err(_) => {}
        }
        let mut temporary =
            NamedTempFile::new_in(&self.root).map_err(|source| LearningError::Io {
                action: "create temporary runtime state",
                path: self.root.clone(),
                source,
            })?;
        temporary
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|source| LearningError::Io {
                action: "set runtime state permissions",
                path: temporary.path().to_path_buf(),
                source,
            })?;
        temporary
            .write_all(bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(|source| LearningError::Io {
                action: "write runtime state",
                path: temporary.path().to_path_buf(),
                source,
            })?;
        temporary
            .persist(&target)
            .map_err(|error| LearningError::Io {
                action: "replace runtime state",
                path: target.clone(),
                source: error.error,
            })?;
        File::open(&self.root)
            .and_then(|directory| directory.sync_all())
            .map_err(|source| LearningError::Io {
                action: "sync runtime state directory",
                path: self.root.clone(),
                source,
            })?;
        Ok(())
    }
}

impl Drop for LockedState {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.lock);
    }
}

pub(crate) fn lock(root: &Path, create: bool) -> Result<LockedState> {
    let root = validate_root(root, create)?;
    let lock_path = root.join(LOCK_NAME);
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&lock_path)
        .map_err(|source| LearningError::Io {
            action: "open runtime state lock",
            path: lock_path,
            source,
        })?;
    FileExt::lock_exclusive(&lock).map_err(|source| LearningError::Io {
        action: "lock runtime state",
        path: root.clone(),
        source,
    })?;
    Ok(LockedState { root, lock })
}

pub(super) fn validate_root(root: &Path, create: bool) -> Result<PathBuf> {
    if !root.is_absolute() {
        return Err(LearningError::Contract(
            "state root must be an absolute path".to_owned(),
        ));
    }
    let mut normalized = PathBuf::new();
    for component in root.components() {
        match component {
            Component::RootDir | Component::Prefix(_) => normalized.push(component.as_os_str()),
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
        }
        if normalized.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(&normalized) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(LearningError::Contract(format!(
                    "state path must not contain a symlink: {}",
                    normalized.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(LearningError::Io {
                    action: "inspect state path",
                    path: normalized.clone(),
                    source,
                });
            }
        }
    }
    if create {
        fs::create_dir_all(&normalized).map_err(|source| LearningError::Io {
            action: "create state root",
            path: normalized.clone(),
            source,
        })?;
        fs::set_permissions(&normalized, fs::Permissions::from_mode(0o700)).map_err(|source| {
            LearningError::Io {
                action: "set state root permissions",
                path: normalized.clone(),
                source,
            }
        })?;
    }
    let metadata = fs::symlink_metadata(&normalized).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            LearningError::MissingState(format!(
                "state root does not exist: {}",
                normalized.display()
            ))
        } else {
            LearningError::Io {
                action: "inspect state root",
                path: normalized.clone(),
                source,
            }
        }
    })?;
    if !metadata.is_dir() {
        return Err(LearningError::Contract(format!(
            "state root is not a directory: {}",
            normalized.display()
        )));
    }
    Ok(normalized)
}

fn open_nofollow(path: &Path, create: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).custom_flags(libc::O_NOFOLLOW);
    if create {
        options.create(true).mode(0o600);
    }
    options.open(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            LearningError::MissingState(format!("runtime state does not exist: {}", path.display()))
        } else {
            LearningError::Io {
                action: "open runtime state",
                path: path.to_path_buf(),
                source,
            }
        }
    })
}

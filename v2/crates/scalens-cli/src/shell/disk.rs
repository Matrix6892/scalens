use super::Result;
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub fn parent(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
}
pub fn lock(dir: &Path) -> Result<File> {
    let file = File::open(dir)?;
    file.lock()?;
    Ok(file)
}
pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(buf) => Ok(Some(buf)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub fn reject_symlinks(path: &Path) -> Result<()> {
    let normalized: PathBuf = path.components().collect();
    for part in normalized.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match fs::symlink_metadata(part) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!("refusing symlink {}", part.display()).into());
            }
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!(".scalens-tmp-{}", std::process::id()));
    let mut f = OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let mut write = || -> Result<()> {
        if let Ok(meta) = path.metadata() {
            f.set_permissions(meta.permissions())?;
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&temp, path)?;
        Ok(())
    };
    if let Err(e) = write() {
        fs::remove_file(temp)?;
        return Err(e);
    }
    Ok(())
}

pub fn resolved(path: &Path) -> Result<PathBuf> {
    if path.try_exists()? {
        return Ok(path.canonicalize()?);
    }
    if path.is_symlink() {
        return Err(format!("dangling symlink {}", path.display()).into());
    }
    let name = path.file_name().ok_or("invalid path")?;
    Ok(resolved(parent(path))?.join(name))
}

pub fn git_root(path: &Path) -> Result<Option<PathBuf>> {
    if !path.ancestors().any(|p| p.join(".git").exists()) {
        return Ok(None);
    }
    let result = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned().into());
    }
    Ok(Some(PathBuf::from(String::from_utf8(result.stdout)?.trim_end())))
}

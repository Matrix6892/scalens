use super::Result;
use std::{
    env,
    ffi::OsStr,
    fs::{self, File, Metadata, Permissions},
    io::{ErrorKind, Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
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

pub fn check_path(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty() || path.components().any(|c| c == Component::ParentDir) {
        return Err(format!("invalid path {}", path.display()).into());
    }
    reject_symlinks(path)
}

pub fn read_regular(path: &Path) -> Result<Option<Vec<u8>>> {
    check_path(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => read(path),
        Ok(_) => Err(format!("expected regular file {}", path.display()).into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn check_unshared_regular(path: &Path) -> Result<Option<Metadata>> {
    check_path(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.nlink() == 1 => Ok(Some(meta)),
        Ok(_) => Err(format!("expected unshared regular file {}", path.display()).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn read_unshared_regular(path: &Path) -> Result<Option<Vec<u8>>> {
    let Some(expected) = check_unshared_regular(path)? else {
        return Ok(None);
    };
    let mut file = File::open(path)?;
    let opened = file.metadata()?;
    let current = check_unshared_regular(path)?.ok_or("missing file after open")?;
    let identity = |meta: &Metadata| (meta.dev(), meta.ino());
    if !opened.is_file()
        || opened.nlink() != 1
        || identity(&opened) != identity(&expected)
        || identity(&opened) != identity(&current)
    {
        return Err(format!("unshared file changed while opening {}", path.display()).into());
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn stage_bytes(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() && !meta.file_type().is_symlink() => {
            return Err(format!("refusing to overwrite non-regular {}", path.display()).into());
        }
        Ok(_) => (),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let dir = parent(path);
    let mut f = tempfile::Builder::new()
        .prefix(".scalens-tmp-")
        .suffix(".tmp")
        .permissions(Permissions::from_mode(0o666))
        .tempfile_in(dir)?;
    if let Ok(meta) = path.metadata() {
        f.as_file().set_permissions(meta.permissions())?;
    }
    f.write_all(bytes)?;
    Ok(f)
}

pub fn stage(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    mkdir(parent(path))?;
    let staged = stage_bytes(path, bytes)?;
    staged.as_file().sync_all()?;
    Ok(staged)
}

pub fn replace_nosync_unshared(path: &Path, bytes: &[u8]) -> Result<()> {
    check_unshared_regular(path)?.ok_or("missing file before replacement")?;
    let staged = stage_bytes(path, bytes)?;
    check_unshared_regular(path)?.ok_or("missing file before replacement")?;
    staged.persist(path)?;
    Ok(())
}

pub fn sweep_temp(root: &Path, dir: &Path) {
    let Ok(rel) = dir.strip_prefix(root) else { return; };
    if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()) { return; }
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        let Component::Normal(part) = comp else { return; };
        cur.push(part);
        if !fs::symlink_metadata(&cur).is_ok_and(|m| m.is_dir()) { return; }
    }
    let (Ok(canon_root), Ok(canon_dir)) = (root.canonicalize(), cur.canonicalize()) else { return; };
    if !canon_dir.starts_with(&canon_root) { return; }
    let Ok(entries) = fs::read_dir(&canon_dir) else { return; };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_str().is_some_and(|n| n.starts_with(".scalens-tmp-") && n.ends_with(".tmp"))
            && fs::symlink_metadata(&path).is_ok_and(|m| m.is_file())
        {
            fs::remove_file(path).ok();
        }
    }
}

pub fn persist(path: &Path, staged: tempfile::NamedTempFile) -> Result<()> {
    staged.persist(path)?;
    File::open(parent(path))?.sync_all()?;
    Ok(())
}

pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    persist(path, stage(path, bytes)?)
}

pub fn mkdir(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        let dir = parent(path);
        mkdir(dir)?;
        match fs::create_dir(path) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && path.is_dir() => (),
            Err(e) => return Err(e.into()),
        }
        File::open(dir)?.sync_all()?;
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

fn check_clean_dir(raw: &str, require_abs: bool) -> Result<PathBuf> {
    if raw.trim().is_empty() {
        return Err("empty --state-dir".into());
    }
    let path = Path::new(raw);
    if require_abs && !path.is_absolute() {
        return Err(format!("state-dir {raw} must be an absolute path").into());
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(format!("refusing parent traversal in state-dir {raw}").into());
    }
    reject_symlinks(path)?;
    resolved(path)
}

pub fn state_root_opt(raw: Option<&str>) -> Result<PathBuf> {
    let canonical = env::var("SCALENS_CANONICAL_STATE_DIR").ok().filter(|v| !v.trim().is_empty());
    let fallback;
    let raw = if let Some(path) = raw.or(canonical.as_deref()) { path } else {
        fallback = env::var("XDG_STATE_HOME").ok().filter(|s| Path::new(s).is_absolute())
            .map(|dir| Path::new(&dir).join("scalens-v2"))
            .or_else(|| env::var("HOME").ok().filter(|s| Path::new(s).is_absolute())
                .map(|home| Path::new(&home).join(".local/state/scalens-v2")))
            .ok_or("set --state-dir or an absolute HOME")?;
        fallback.to_str().ok_or("expected UTF-8 state directory")?
    };
    let target = check_clean_dir(raw, canonical.is_some())?;
    if let Some(expected_raw) = canonical {
        let expected = check_clean_dir(&expected_raw, true)?;
        if target != expected {
            return Err(format!(
                "state-dir {} does not match SCALENS_CANONICAL_STATE_DIR {}",
                target.display(),
                expected.display()
            )
            .into());
        }
    }
    if target.file_name() == Some(OsStr::new("memory"))
        && target.parent().is_some_and(|p| p.join("events.jsonl").exists())
    {
        return Err(format!(
            "refusing nested memory state-dir {}; use canonical parent {}",
            target.display(),
            parent(&target).display()
        )
        .into());
    }
    Ok(target)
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

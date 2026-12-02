use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn visit(
    root: &Path,
    path: &Path,
    files: &mut Vec<PathBuf>,
    track: &mut impl FnMut(&Path),
) -> io::Result<()> {
    let full = root.join(path);
    track(&full);
    let kind = fs::symlink_metadata(&full)?.file_type();
    if kind.is_dir() {
        for entry in fs::read_dir(full)? {
            visit(root, &path.join(entry?.file_name()), files, track)?;
        }
    } else if kind.is_file() {
        files.push(path.into());
    } else {
        return Err(io::Error::other(format!(
            "expected regular source entry at {}",
            path.display()
        )));
    }
    Ok(())
}

fn collect(
    root: &Path,
    entries: &[&str],
    track: &mut impl FnMut(&Path),
) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in entries {
        visit(root, Path::new(entry), &mut files, track)?;
    }
    Ok(files)
}

fn hash<'a>(root: &Path, names: impl IntoIterator<Item = &'a str>) -> io::Result<String> {
    let mut digest = Sha256::new();
    for relative in names {
        digest.update(relative.as_bytes());
        digest.update([0]);
        digest.update(Sha256::digest(fs::read(root.join(relative))?));
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn utf8(paths: &[PathBuf]) -> io::Result<Vec<&str>> {
    paths
        .iter()
        .map(|path| {
            path.to_str()
                .ok_or_else(|| io::Error::other("non-UTF-8 source path"))
        })
        .collect()
}

pub fn product_digest(root: &Path, mut track: impl FnMut(&Path)) -> io::Result<String> {
    let files = collect(
        root,
        &[
            "Cargo.toml",
            "Cargo.lock",
            "clippy.toml",
            "crates/scalens-core/Cargo.toml",
            "crates/scalens-cli/Cargo.toml",
            "crates/scalens-cli/build.rs",
            "crates/scalens-core/src",
            "crates/scalens-cli/src",
        ],
        &mut track,
    )?;
    // The CLI build script sorts UTF-8 names rather than Path components.
    let mut names = utf8(&files)?;
    names.sort_unstable();
    hash(root, names)
}

pub fn workspace_files(root: &Path, mut track: impl FnMut(&Path)) -> io::Result<Vec<PathBuf>> {
    let mut files = collect(
        root,
        &["Cargo.toml", "Cargo.lock", "clippy.toml", "crates"],
        &mut track,
    )?;
    files.sort();
    Ok(files)
}

pub fn workspace_digest(root: &Path, track: impl FnMut(&Path)) -> io::Result<String> {
    hash(root, utf8(&workspace_files(root, track)?)?)
}

use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn collect(root: &Path, dir: &str, files: &mut Vec<String>) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", root.join(dir).display());
    for entry in fs::read_dir(root.join(dir))? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("expected UTF-8 source path"))?;
        let relative = format!("{dir}/{name}");
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect(root, &relative, files)?;
        } else if ty.is_file() {
            files.push(relative);
        } else {
            return Err(io::Error::other(format!(
                "unsupported source entry {relative}"
            )));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let manifest = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("missing CARGO_MANIFEST_DIR"))?,
    );
    let root = manifest.join("../..");
    let mut files = [
        "Cargo.toml",
        "Cargo.lock",
        "clippy.toml",
        "crates/scalens-core/Cargo.toml",
        "crates/scalens-cli/Cargo.toml",
        "crates/scalens-cli/build.rs",
    ]
    .map(str::to_owned)
    .to_vec();
    for dir in ["crates/scalens-core/src", "crates/scalens-cli/src"] {
        collect(&root, dir, &mut files)?;
    }
    files.sort_unstable();
    let mut digest = Sha256::new();
    for relative in files {
        let path = root.join(&relative);
        println!("cargo:rerun-if-changed={}", path.display());
        digest.update(relative.as_bytes());
        digest.update([0]);
        digest.update(Sha256::digest(fs::read(path)?));
    }
    println!(
        "cargo:rustc-env=SCALENS_CLI_SOURCE_SHA256={:x}",
        digest.finalize()
    );
    Ok(())
}

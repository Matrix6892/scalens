#[path = "src/source.rs"]
mod source;

use std::{
    env, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    let manifest = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or_else(|| io::Error::other("missing CARGO_MANIFEST_DIR"))?;
    let root = PathBuf::from(manifest).join("../..");
    let track = |path: &Path| println!("cargo:rerun-if-changed={}", path.display());
    let product = source::product_digest(&root, track)?;
    let workspace = source::workspace_digest(&root, track)?;
    println!("cargo:rustc-env=SCALENS_GATE_PRODUCT_SHA256={product}");
    println!("cargo:rustc-env=SCALENS_GATE_WORKSPACE_SHA256={workspace}");
    Ok(())
}

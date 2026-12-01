use super::{Result, args::Args, disk, gate, pin};
use scalens_core::domain::{
    mutate::{MutantManifest, MutationReport, apply_variant},
    pin::Tool,
};
use std::{env, fs, path::Path};

fn copy_tree(source: &Path, dest: &Path, scratch: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let from = entry.path();
        if name == ".git" || name == "target" || from == scratch {
            continue;
        }
        let to = dest.join(name);
        let ty = entry.file_type()?;
        if ty.is_dir() {
            fs::create_dir(&to)?;
            copy_tree(&from, &to, scratch)?;
        } else if ty.is_file() {
            fs::copy(from, to)?;
        } else {
            return Err(format!("unsupported source entry {}", from.display()).into());
        }
    }
    Ok(())
}

fn run_copy(
    snapshot: &Path,
    scratch: &Path,
    checker: &Tool,
    args: &Args,
    patch: Option<(&str, &str)>,
) -> Result<i32> {
    let copy = tempfile::tempdir_in(scratch)?;
    copy_tree(snapshot, copy.path(), scratch)?;
    if let Some((file, text)) = patch {
        disk::replace(&copy.path().join(file), text.as_bytes())?;
    }
    let (output, _) = pin::execute(checker, args, Some(copy.path()))?;
    let code = output
        .status
        .code()
        .ok_or("checker terminated without an exit code")?;
    if matches!(code, 126 | 127) {
        return Err(format!("checker setup failed with exit {code}").into());
    }
    Ok(code)
}

fn prepare_patches<'a>(
    snapshot: &Path,
    manifest: &'a MutantManifest,
) -> Result<Vec<(&'a str, String)>> {
    manifest
        .variants()
        .iter()
        .map(|variant| {
            let original = disk::read_regular(&snapshot.join(&variant.file))?
                .ok_or_else(|| format!("{}: missing source file {}", variant.id, variant.file))?;
            let patched = apply_variant(std::str::from_utf8(&original)?, variant)?;
            Ok((variant.file.as_str(), patched))
        })
        .collect()
}

pub fn run(args: &Args) -> Result<(serde_json::Value, bool)> {
    let manifest =
        disk::read_regular(Path::new(args.get("manifest")?))?.ok_or("missing mutant manifest")?;
    let manifest: MutantManifest = serde_json::from_slice(&manifest)?;
    let source = gate::directory(args.get("source-dir")?)?;
    let base = match args.opt("scratch-dir") {
        Some(path) => gate::directory(path)?,
        None => env::temp_dir().canonicalize()?,
    };
    let pins = Path::new(args.get("pins")?);
    disk::check_path(pins)?;
    if !pins.is_file() {
        return Err("expected a regular pin manifest file".into());
    }
    let (checker, sha256) = pin::selected(args)?;

    let scratch = tempfile::Builder::new()
        .prefix("scalens-mutate-")
        .tempdir_in(base)?;
    let snapshot = scratch.path().join("source");
    fs::create_dir(&snapshot)?;
    copy_tree(&source, &snapshot, scratch.path())?;

    let patches = prepare_patches(&snapshot, &manifest)?;
    let clean_exit = run_copy(&snapshot, scratch.path(), &checker, args, None)?;
    let mut exits = Vec::new();
    if clean_exit == 0 {
        for (file, patch) in patches {
            // Discard the entire run copy before applying the next variant.
            exits.push(run_copy(
                &snapshot,
                scratch.path(),
                &checker,
                args,
                Some((file, &patch)),
            )?);
        }
    }
    let report = MutationReport::seal(args.get("tool")?, sha256, manifest, clean_exit, exits)?;
    Ok((serde_json::to_value(&report)?, report.passed()))
}

use super::{Result, args::Args, disk, gate, pin};
use scalens_core::domain::{
    mutate::{
        MutantManifest, MutationProvenance, MutationReport, VariantRun, apply_variant,
        extract_gate_verdict, gate_setup_error,
    },
    pin::Tool,
    types::InputDigest,
};
use sha2::{Digest, Sha256};
use std::{env, fs, io, path::Path};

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
) -> Result<(i32, String, String)> {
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
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if matches!(code, 2 | 126 | 127) {
        let detail = gate_setup_error(code, &stdout).map_or_else(String::new, |err| format!(": {err}"));
        return Err(format!("checker setup failed with exit {code}{detail}").into());
    }
    Ok((code, stdout, stderr))
}

fn snapshot_digest(snapshot: &Path) -> Result<InputDigest> {
    let mut digest = Sha256::new();
    for relative in gate::source_files(snapshot)? {
        let mut file_digest = Sha256::new();
        io::copy(&mut fs::File::open(snapshot.join(&relative))?, &mut file_digest)?;
        digest.update(relative.as_os_str().as_encoded_bytes());
        digest.update([0]);
        digest.update(file_digest.finalize());
    }
    Ok(format!("{:x}", digest.finalize()).parse()?)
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

pub fn run(args: &Args) -> Result<MutationReport> {
    let manifest =
        disk::read_regular(Path::new(args.get("manifest")?))?.ok_or("missing mutant manifest")?;
    let manifest_sha256 = InputDigest::hash(&manifest);
    let manifest: MutantManifest = serde_json::from_slice(&manifest)?;
    let expected = args.opt("expect-failure-contains");
    if expected.is_some_and(|text| text.trim().is_empty()) {
        return Err("expected a nonempty --expect-failure-contains".into());
    }
    let argv = gate::argv(args)?;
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
    let source_sha256 = snapshot_digest(&snapshot)?;

    let (clean_exit, structured_gate, runs) =
        run_variants(&snapshot, scratch.path(), &checker, args, &manifest)?;
    let provenance = MutationProvenance {
        argv,
        expect_failure_contains: expected.map(str::to_owned),
        manifest_sha256,
        source_sha256,
        tool: args.get("tool")?.into(),
        tool_sha256: sha256,
    };
    Ok(MutationReport::seal(provenance, manifest, clean_exit, structured_gate, runs)?)
}

fn run_variants(
    snapshot: &Path,
    scratch: &Path,
    checker: &Tool,
    args: &Args,
    manifest: &MutantManifest,
) -> Result<(i32, bool, Vec<VariantRun>)> {
    let patches = prepare_patches(snapshot, manifest)?;
    let (clean_exit, stdout, _) = run_copy(snapshot, scratch, checker, args, None)?;
    if let Some(error) = gate_setup_error(clean_exit, &stdout) {
        return Err(format!("clean checker setup failed: {error}").into());
    }
    let structured_gate = extract_gate_verdict(&stdout).is_some();
    let mut runs = Vec::new();
    if clean_exit == 0 {
        for (file, patch) in patches {
            let (exit_code, stdout, stderr) = run_copy(snapshot, scratch, checker, args, Some((file, &patch)))?;
            runs.push(VariantRun {
                exit_code,
                stdout,
                stderr,
                patched_sha256: InputDigest::hash(patch.as_bytes()),
            });
        }
    }
    Ok((clean_exit, structured_gate, runs))
}

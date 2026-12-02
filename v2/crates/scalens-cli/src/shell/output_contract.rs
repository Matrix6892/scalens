use super::{Result, args::Args, disk, write_stdout};
use scalens_core::domain::output_contract::{
    CompiledOutputContract, QualificationVerdict, parse_contract, qualify,
};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub fn load_contract(path: &Path) -> Result<CompiledOutputContract> {
    let bytes = disk::read_regular(path)?
        .ok_or_else(|| format!("missing output contract {}", path.display()))?;
    parse_contract(&bytes)
        .map_err(|error| format!("invalid output contract {}: {error}", path.display()).into())
}

pub fn qualify_file(
    contract: &CompiledOutputContract,
    sample_path: &Path,
) -> Result<QualificationVerdict> {
    let bytes = disk::read_regular(sample_path)?
        .ok_or_else(|| format!("missing sample {}", sample_path.display()))?;
    Ok(qualify(contract, &bytes))
}

fn resolve_out(args: &Args) -> Result<Option<PathBuf>> {
    let Some(out) = args.opt("out") else { return Ok(None); };
    let path = Path::new(out);
    disk::check_path(path)?;
    let resolved = disk::resolved(path)?;
    match fs::symlink_metadata(&resolved) {
        Ok(meta) if !meta.is_file() => {
            return Err(format!("refusing to write --out to non-regular {}", resolved.display()).into());
        }
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    if let Some(existing_parent) = resolved.ancestors().skip(1).find(|p| p.exists())
        && !existing_parent.is_dir()
    {
        return Err(format!("invalid --out parent {}", existing_parent.display()).into());
    }
    Ok(Some(resolved))
}

pub fn run(args: &Args) -> Result<u8> {
    let contract_path = Path::new(args.get("contract")?);
    let sample_path = Path::new(args.get("sample")?);
    let out_resolved = resolve_out(args)?;
    let contract = load_contract(contract_path)?;
    let verdict = qualify_file(&contract, sample_path)?;
    if let Some(out) = &out_resolved
        && (*out == disk::resolved(contract_path)? || *out == disk::resolved(sample_path)?)
    {
        return Err("refusing to overwrite --contract or --sample with --out".into());
    }
    let value = serde_json::to_value(&verdict)?;
    let pretty = serde_json::to_vec_pretty(&value)?;
    let staged = out_resolved.as_deref().map(|out| disk::stage(out, &pretty)).transpose()?;
    write_stdout(args, &value)?;
    if let (Some(out), Some(staged)) = (out_resolved, staged) {
        disk::persist(&out, staged)?;
    }
    Ok(u8::from(!verdict.passed()))
}

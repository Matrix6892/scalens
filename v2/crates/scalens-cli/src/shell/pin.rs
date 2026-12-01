use super::{Result, args::Args, disk};
use scalens_core::domain::{pin::{Manifest, Tool}, types::ToolDigest};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
};

fn load(file: &str) -> Result<BTreeMap<String, Tool>> {
    let read = || -> Result<_> {
        if fs::symlink_metadata(file)?.file_type().is_symlink() {
            return Err("refusing symlink pin manifest".into());
        }
        let manifest: Manifest = serde_json::from_slice(&fs::read(file)?)?;
        Ok(manifest.into_tools())
    };
    read().map_err(|err| format!("{file}: {err}").into())
}

fn lookup<'a>(tools: &'a BTreeMap<String, Tool>, name: &str) -> Result<&'a Tool> {
    tools.get(name).ok_or_else(|| format!("tool {name:?} is not pinned").into())
}

fn check(pin: &Tool) -> Result<(String, u64)> {
    let path = Path::new(&pin.path);
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || path.canonicalize()? != path {
        return Err("symlink in pinned path".into());
    }
    if !meta.is_file() {
        return Err("expected a regular file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err("file is not executable".into());
        }
    }
    let mut hash = Sha256::new();
    let size = io::copy(&mut fs::File::open(path)?, &mut hash)?;
    let sha256 = format!("{:x}", hash.finalize());
    if !sha256.eq_ignore_ascii_case(&pin.sha256) {
        return Err(format!("expected SHA-256 {}, got {sha256}", pin.sha256).into());
    }
    Ok((sha256, size))
}

fn verified(name: &str, pin: &Tool) -> Result<(String, u64)> {
    check(pin).map_err(|err| format!("{name} ({}): {err}", pin.path).into())
}

pub fn verify_all(file: &str) -> Result<()> {
    disk::check_path(Path::new(file))?;
    if !Path::new(file).is_file() {
        return Err("expected a regular pin manifest file".into());
    }
    let tools = load(file)?;
    for (name, pin) in &tools {
        verified(name, pin)?;
    }
    Ok(())
}

pub fn verify_names(file: &str, names: &str) -> Result<()> {
    disk::check_path(Path::new(file))?;
    if !Path::new(file).is_file() {
        return Err("expected a regular pin manifest file".into());
    }
    let tools = load(file)?;
    for name in names.split(',').map(str::trim) {
        verified(name, lookup(&tools, name)?)?;
    }
    Ok(())
}

pub fn verify(a: &Args) -> Result<Value> {
    let tools = load(a.get("pins")?)?;
    let selected = match a.opt("tool") {
        Some(name) => vec![(name, lookup(&tools, name)?)],
        None => tools.iter().map(|(name, pin)| (name.as_str(), pin)).collect(),
    };
    let mut rows = Vec::new();
    for (name, pin) in selected {
        let (sha256, size) = verified(name, pin)?;
        rows.push(json!({"tool":name,"path":pin.path,"sha256":sha256,"size_bytes":size}));
    }
    Ok(json!({"ok":true,"tools":rows}))
}

pub fn selected(a: &Args) -> Result<(Tool, ToolDigest)> {
    let name = a.get("tool")?;
    let mut tools = load(a.get("pins")?)?;
    let pin = tools.remove(name).ok_or_else(|| format!("tool {name:?} is not pinned"))?;
    let (sha256, _) = verified(name, &pin)?;
    Ok((pin, sha256.parse()?))
}

pub fn execute(pin: &Tool, a: &Args, dir: Option<&Path>) -> Result<(Output, Duration)> {
    let mut command = Command::new(&pin.path);
    command.args(&a.forwarded);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let start = Instant::now();
    let output = command.output().map_err(|err| format!("{}: {err}", pin.path))?;
    Ok((output, start.elapsed()))
}

pub fn run(a: &Args) -> Result<(Value, u8)> {
    let name = a.get("tool")?;
    let (pin, sha256) = selected(a)?;
    let (output, elapsed) = execute(&pin, a, None)?;
    let wall_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    let exit_code = output.status.code().unwrap_or(2);
    let argv: Vec<_> = a.forwarded.iter().map(|arg| arg.to_string_lossy()).collect();
    let receipt = json!({
        "tool": name, "path": pin.path, "sha256":sha256, "argv":argv,
        "exit_code":exit_code, "wall_ms":wall_ms,
        "stdout_sha256":format!("{:x}", Sha256::digest(&output.stdout)),
        "stderr_sha256":format!("{:x}", Sha256::digest(&output.stderr)),
        "stdout":String::from_utf8_lossy(&output.stdout),
        "stderr":String::from_utf8_lossy(&output.stderr)
    });
    Ok((receipt, u8::try_from(exit_code.clamp(0, 255))?))
}

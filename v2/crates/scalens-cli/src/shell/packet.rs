use super::{Result, args::Args, disk, inspect::canonical_scope};
use scalens_core::domain::{packet::{CompiledPacket, WorkPacket}, scope};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn load(file: &str) -> Result<(CompiledPacket, Vec<PathBuf>)> {
    let read = || -> Result<_> {
        disk::reject_symlinks(Path::new(file))?;
        if !fs::symlink_metadata(file)?.is_file() {
            return Err("expected a regular packet file".into());
        }
        let packet: WorkPacket = serde_json::from_slice(&fs::read(file)?)?;
        let compiled = packet.compile()?;
        let paths =
            compiled.packet().writable_paths.iter().map(|p| canonical_scope(p)).collect::<Result<_>>()?;
        Ok((compiled, paths))
    };
    read().map_err(|err| format!("{file}: {err}").into())
}

pub fn check(a: &Args) -> Result<Value> {
    if a.files.is_empty() {
        return Err("provide at least one packet file".into());
    }
    let mut rows = Vec::new();
    let mut scopes: Vec<(&str, PathBuf)> = Vec::new();
    for file in &a.files {
        let (compiled, paths) = load(file)?;
        let packet = compiled.packet();
        for path in &paths {
            if let Some((prior_file, prior)) = scopes.iter().find(|(_, p)| scope::overlaps(path, p))
            {
                return Err(format!(
                    "{file}: {} overlaps {} in {prior_file}",
                    path.display(),
                    prior.display()
                )
                .into());
            }
        }
        scopes.extend(paths.into_iter().map(|p| (file.as_str(), p)));
        let tools: Vec<_> = packet.criteria.iter().map(|c| &c.gate_tool).collect();
        rows.push(json!({"file": file, "attempt_id": packet.attempt_id,
            "packet_sha256": compiled.digest(), "input_sha256": packet.input_sha256, "gate_tools": tools}));
    }
    Ok(json!({"ok": true, "packets": rows}))
}

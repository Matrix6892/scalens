use super::{Result, args::Args, disk, pin};
use scalens_core::domain::admit::{self, Request};
use serde_json::Value;
use std::{path::Path, process::Command};

fn number(a: &Args, key: &str) -> Result<Option<u32>> {
    Ok(a.opt(key).map(str::parse).transpose()?)
}

fn check_scratch(raw: &str) -> Result<bool> {
    let path = Path::new(raw);
    disk::check_path(path)?;
    let path = path.canonicalize()?;
    if !path.is_dir() {
        return Ok(false);
    }
    let output = Command::new("df")
        .arg("-Pk")
        .arg(&path)
        .env("LC_ALL", "C")
        .output()?;
    if !output.status.success() {
        return Ok(false);
    }
    let stdout = std::str::from_utf8(&output.stdout)?;
    let available: u64 = stdout
        .lines()
        .nth(1)
        .and_then(|line| line.split_whitespace().nth(3))
        .ok_or("missing df available space")?
        .parse()?;
    if available < 65536 {
        return Ok(false);
    }
    let probe = tempfile::Builder::new()
        .prefix(".scalens-admit-")
        .tempfile_in(path)?;
    probe.close()?;
    Ok(true)
}

pub fn run(a: &Args) -> Result<(Value, u8)> {
    let model = a.get("model")?;
    if model.trim().is_empty() {
        return Err("empty --model".into());
    }
    let public_data = match a.opt("data-class") {
        Some("public") => true,
        None | Some("private") => false,
        Some(_) => return Err("expected --data-class public or private".into()),
    };
    let mut report = admit::preflight(&Request {
        model: model.into(),
        public_data,
        effort: a.opt("effort").map(str::to_owned),
        role: a.opt("role").map(str::to_owned),
        active_slots: number(a, "active-slots")?.unwrap_or_default(),
        slot_cap: number(a, "slot-cap")?,
        free_qa_headroom: number(a, "free-qa-headroom")?.unwrap_or_default(),
        depth: number(a, "depth")?.unwrap_or_default(),
    });
    if a.opt("pins").is_none() && a.opt("tools").is_some() {
        return Err("--tools requires --pins".into());
    }
    if report.allowed() {
        match (a.opt("pins"), a.opt("tools")) {
            (Some(file), Some(names)) => report.pins(pin::verify_names(file, names).is_ok()),
            (Some(file), None) => report.pins(pin::verify_all(file).is_ok()),
            (None, _) => (),
        }
        if let Some(path) = a.opt("scratch-dir") {
            report.scratch(check_scratch(path).is_ok_and(|ok| ok));
        }
    }
    Ok((report.report(), u8::from(!report.allowed())))
}

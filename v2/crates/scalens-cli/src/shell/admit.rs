use super::{Result, args::Args, disk, pin};
use scalens_core::domain::{
    admit::{self, DataClass, FleetPolicy, PinSelection, Request},
    attempt::profile::utc_rfc3339,
};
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
    let data_class = DataClass::parse(a.opt("data-class"))?;
    let mut request = Request {
        model: model.into(),
        data_class,
        effort: a.opt("effort").map(str::to_owned),
        role: a.opt("role").map(str::to_owned),
        active_slots: number(a, "active-slots")?.unwrap_or_default(),
        slot_cap: number(a, "slot-cap")?,
        free_qa_headroom: number(a, "free-qa-headroom")?.unwrap_or_default(),
        depth: number(a, "depth")?.unwrap_or_default(),
    };
    let mut policy = a.opt("fleet-policy").map(|file| -> Result<FleetPolicy> {
        let bytes = disk::read_regular(Path::new(file))?.ok_or("missing fleet policy")?;
        Ok(serde_json::from_slice(&bytes)?)
    }).transpose()?;
    let routing = if let Some(policy) = &mut policy {
        let ts = match a.opt("utc-ts") {
            Some(ts) => ts.to_owned(),
            None => utc_rfc3339(super::attempt::now()?)?,
        };
        Some(policy.route(&mut request, &ts)?)
    } else {
        if a.has("utc-ts") { return Err("--utc-ts requires --fleet-policy".into()); }
        None
    };
    let mut report = admit::preflight(&request);
    let pins = PinSelection::parse(a.opt("pins"), a.opt("tools"))?;
    if report.allowed() {
        match pins {
            PinSelection::Named(file, names) => report.pins(pin::verify_names(&file, &names).is_ok()),
            PinSelection::All(file) => report.pins(pin::verify_all(&file).is_ok()),
            PinSelection::None => (),
        }
        if let Some(path) = a.opt("scratch-dir") {
            report.scratch(check_scratch(path).is_ok_and(|ok| ok));
        }
    }
    let mut value = serde_json::to_value(report.report())?;
    if let Some(routing) = routing {
        value.as_object_mut().ok_or("expected admission report object")?
            .insert("routing_window".into(), serde_json::to_value(routing)?);
    }
    Ok((value, u8::from(!report.allowed())))
}

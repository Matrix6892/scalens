use super::{Result, args::Args, disk};
use scalens_core::domain::{ambition, receipt::GateReceipt};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub fn advance(a: &Args) -> Result<Value> {
    let path = Path::new(a.get("state")?);
    let _lock = if a.has("write") { Some(disk::lock(disk::parent(path))?) } else { None };
    let state = match disk::read(path)? {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => ambition::State::default(),
    };
    let transition = match (a.opt("observation"), a.opt("receipt")) {
        (Some(file), None) => ambition::advance(state, serde_json::from_slice(&fs::read(file)?)?)?,
        (None, Some(file)) => {
            disk::reject_symlinks(Path::new(file))?;
            let receipt: GateReceipt = serde_json::from_slice(&fs::read(file)?)?;
            ambition::advance_receipt(state, receipt.verify_floor()?)?
        }
        _ => return Err("provide exactly one of --observation or --receipt".into()),
    };
    if a.has("write") && transition.decision != "HOLD_DUPLICATE" {
        disk::replace(path, &serde_json::to_vec_pretty(&transition.state)?)?;
    }
    Ok(json!(transition))
}

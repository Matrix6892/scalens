use super::{Result, args::Args, disk, read_json};
use scalens_core::domain::ledger::{self, Event};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

fn record(args: &Args) -> Result<Event> {
    let mut obj = serde_json::Map::new();
    for key in [
        "project",
        "model",
        "effort",
        "role",
        "outcome",
        "failure-class",
        "verified-bugs",
        "paranoia-cut",
        "steps",
        "wall-secs",
    ] {
        if let Some(val) = args.opt(key) {
            let value = match key {
                "verified-bugs" | "paranoia-cut" | "steps" | "wall-secs" => {
                    serde_json::from_str(val)?
                }
                _ => json!(val),
            };
            obj.insert(key.replace('-', "_"), value);
        }
    }
    let data = if let Some(file) = args.opt("event") {
        if !obj.is_empty() {
            return Err("supply an event file or individual fields".into());
        }
        read_json(file)?
    } else {
        Value::Object(obj)
    };
    let event: Event = serde_json::from_value(data)?;
    event.validate()?;
    Ok(event)
}

fn matches(e: &Event, args: &Args) -> bool {
    for (k, v) in [
        ("project", Some(e.project.as_str())),
        ("model", Some(e.model.as_str())),
        ("effort", Some(e.effort.as_str())),
        ("outcome", Some(e.outcome.as_str())),
        ("failure-class", e.failure_class.as_deref()),
    ] {
        if args.opt(k).is_some_and(|needle| Some(needle) != v) {
            return false;
        }
    }
    args.opt("role").is_none_or(|role| json!(e.role) == role)
}

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let dir = Path::new(args.get("state-dir")?);
    let new = if sub == "record" {
        Some(record(args)?)
    } else {
        None
    };
    if new.is_some() {
        fs::create_dir_all(dir)?;
    }
    let _lock = if dir.try_exists()? {
        Some(disk::lock(dir)?)
    } else {
        None
    };
    let path = dir.join("events.jsonl");
    let bytes = disk::read(&path)?.unwrap_or_default();
    let mut rows = Vec::new();
    for (i, line) in std::str::from_utf8(&bytes)?.lines().enumerate() {
        let event: Event =
            serde_json::from_str(line).map_err(|e| format!("ledger line {}: {e}", i + 1))?;
        event.validate()?;
        rows.push(event);
    }
    if let Some(event) = new {
        let mut line = Vec::new();
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            line.push(b'\n');
        }
        serde_json::to_writer(&mut line, &event)?;
        line.push(b'\n');
        let mut file = OpenOptions::new().append(true).create(true).open(path)?;
        let offset = file.metadata()?.len();
        if let Err(error) = file.write_all(&line).and_then(|()| file.sync_data()) {
            file.set_len(offset)?;
            file.sync_data()?;
            return Err(error.into());
        }
        return Ok(json!({"recorded":event}));
    }
    Ok(match sub {
        "panel" => ledger::panel(&rows),
        "compress" => ledger::compress(&rows),
        _ => json!({"events":rows.iter().filter(|e|matches(e,args)).collect::<Vec<_>>()}),
    })
}

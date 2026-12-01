use super::{Result, args::Args, attempt, disk, read_json};
use scalens_core::domain::{
    ledger::{self, Event},
    report,
};
use serde_json::{Map, Value, json};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const TELEMETRY: &str = "wall-secs steps verified-bugs paranoia-cut failure-class task-class rework-count pending-questions multiplier fplint-clean end-to-end-verified ts campaign-id wave-id incident-id protocol-version sop-sha256 block-reason activated-gates eligible-failure-classes coordinator";

pub fn fields(args: &Args, schema: &str, obj: &mut Map<String, Value>) -> Result<()> {
    for key in schema.split_whitespace() {
        if let Some(val) = args.opt(key) {
            let value = match key {
                "fplint-clean" | "end-to-end-verified" => json!(val.parse::<bool>()?),
                "wall-secs" | "steps" | "verified-bugs" | "paranoia-cut" | "rework-count"
                | "pending-questions" | "multiplier" => Value::Number(serde_json::from_str(val)?),
                "activated-gates" | "eligible-failure-classes" => json!(val.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>()),
                _ => json!(val),
            };
            obj.insert(key.replace('-', "_"), value);
        }
    }
    Ok(())
}

pub fn record(args: &Args) -> Result<Event> {
    let mut obj = Map::new();
    fields(args, "project model effort role outcome attempt-id", &mut obj)?;
    fields(args, TELEMETRY, &mut obj)?;
    let value = match args.opt("event") {
        Some(file) if obj.is_empty() => read_json(file)?,
        Some(_) => return Err("supply an event file or individual fields".into()),
        None => Value::Object(obj),
    };
    let event: Event = serde_json::from_value(value)?;
    event.validate()?;
    Ok(event)
}

fn matches(e: &Event, args: &Args) -> bool {
    for (k, v) in [
        ("project", Some(e.project.as_str())),
        ("model", Some(e.model.as_str())),
        ("coordinator", e.coordinator.as_deref()),
        ("effort", Some(e.effort.as_str())),
        ("outcome", Some(e.outcome.as_str())),
        ("failure-class", e.failure_class.as_deref()),
        ("campaign-id", e.campaign_id.as_deref()),
        ("block-reason", e.block_reason.as_deref()),
    ] {
        if args.opt(k).is_some_and(|needle| Some(needle) != v) {
            return false;
        }
    }
    args.opt("role").is_none_or(|role| json!(e.role) == role)
}

pub struct Ledger {
    path: PathBuf,
    bytes: Vec<u8>,
    pub rows: Vec<Event>,
}

impl Ledger {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join("events.jsonl");
        let bytes = disk::read_regular(&path)?.unwrap_or_default();
        let mut rows = Vec::new();
        for (i, line) in std::str::from_utf8(&bytes)?.lines().enumerate() {
            let event: Event =
                serde_json::from_str(line).map_err(|e| format!("ledger line {}: {e}", i + 1))?;
            event.validate()?;
            rows.push(event);
        }
        Ok(Self { path, bytes, rows })
    }

    pub fn append(mut self, event: &Event) -> Result<()> {
        if !self.bytes.is_empty() && !self.bytes.ends_with(b"\n") {
            self.bytes.push(b'\n');
        }
        serde_json::to_writer(&mut self.bytes, event)?;
        self.bytes.push(b'\n');
        disk::replace(&self.path, &self.bytes)
    }
}

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let dir = disk::state_root(args.get("state-dir")?)?;
    let new = (sub == "record").then(|| record(args)).transpose()?;
    if new.is_some() {
        disk::mkdir(&dir)?;
    }
    let rows = if dir.try_exists()? {
        let _lock = disk::lock(&dir)?;
        attempt::replay(&dir)?;
        let ledger = Ledger::load(&dir)?;
        if let Some(event) = new {
            ledger.append(&event)?;
            return Ok(json!({"recorded":event}));
        }
        ledger.rows
    } else {
        Vec::new()
    };
    Ok(match sub {
        "panel" => ledger::panel(&rows),
        "compress" => ledger::compress(&rows),
        "synthesize" => {
            let mut value = report::synthesize(&rows, args.opt("project"));
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ledger_path".into(), json!(dir.join("events.jsonl").display().to_string()));
            }
            value
        }
        _ => json!({"events":rows.iter().filter(|e|matches(e,args)).collect::<Vec<_>>()}),
    })
}

pub fn write_report(args: &Args) -> Result<()> {
    let format = args.opt("format").unwrap_or("json");
    if !matches!(format, "json" | "md") {
        return Err("expected --format json or md".into());
    }
    let state = disk::state_root(args.get("state-dir")?)?;
    let value = run("synthesize", args)?;
    let output = match format {
        "md" => report::markdown(&value),
        _ if args.has("json") => format!("{}\n", serde_json::to_string(&value)?),
        _ => format!("{}\n", serde_json::to_string_pretty(&value)?),
    };
    if let Some(file) = args.opt("out") {
        let path = Path::new(file);
        disk::reject_symlinks(path)?;
        if disk::resolved(path)?.starts_with(&state) {
            return Err("refusing to write report inside --state-dir".into());
        }
        return disk::replace(path, output.as_bytes());
    }
    io::stdout().lock().write_all(output.as_bytes())?;
    Ok(())
}

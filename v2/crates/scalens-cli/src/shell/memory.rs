use super::{Result, args::Args, attempt, disk, inbox};
use scalens_core::domain::{
    attempt::profile::{FplintScopes, utc_rfc3339},
    ledger::{self, Event, RawEvent},
    report::{self, coverage},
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
                "ts" if val == "now" => json!(utc_rfc3339(attempt::now()?)?),
                _ => json!(val),
            };
            obj.insert(key.replace('-', "_"), value);
        }
    }
    Ok(())
}

pub fn scopes(args: &Args) -> Result<Option<FplintScopes>> {
    args.opt("fplint-scopes").map(|file| {
        let bytes = disk::read_regular(Path::new(file))?.ok_or("missing fplint scopes")?;
        Ok(serde_json::from_slice(&bytes)?)
    }).transpose()
}

pub fn record(args: &Args, prior: Option<&Event>) -> Result<Event> {
    let mut obj = Map::new();
    fields(args, "project model effort role outcome attempt-id", &mut obj)?;
    fields(args, TELEMETRY, &mut obj)?;
    let mut event: RawEvent = match args.opt("event") {
        Some(file) if obj.is_empty() => serde_json::from_slice(&std::fs::read(file)?)?,
        Some(_) => return Err("supply an event file or individual fields".into()),
        None => serde_json::from_value(Value::Object(obj))?,
    };
    if let Some(scopes) = scopes(args)? { scopes.apply(&mut event)?; }
    if args.opt("ts") == Some("now") && let Some(prior) = prior { event.ts.clone_from(&prior.ts); }
    Ok(event.try_into()?)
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
            rows.push(event);
        }
        Ok(Self { path, bytes, rows })
    }

    pub fn stage_append(&self, event: &Event) -> Result<(PathBuf, tempfile::NamedTempFile)> {
        let mut bytes = self.bytes.clone();
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            bytes.push(b'\n');
        }
        serde_json::to_writer(&mut bytes, event)?;
        bytes.push(b'\n');
        let staged = disk::stage(&self.path, &bytes)?;
        Ok((self.path.clone(), staged))
    }

    pub fn append(self, event: &Event) -> Result<()> {
        inbox::check_ledger_event(disk::parent(&self.path), event)?;
        let (path, staged) = self.stage_append(event)?;
        disk::persist(&path, staged)
    }
}

pub fn read_events(dir: &Path) -> Result<Vec<Event>> {
    if !dir.try_exists()? { return Ok(Vec::new()); }
    let _lock = disk::lock(dir)?;
    attempt::replay(dir)?;
    Ok(Ledger::load(dir)?.rows)
}

pub fn run(sub: &str, args: &Args) -> Result<Value> {
    let dir = disk::state_root_opt(args.opt("state-dir"))?;
    if sub == "record" {
        let _validate = record(args, None)?;
        disk::mkdir(&dir)?;
        let _lock = disk::lock(&dir)?;
        attempt::replay(&dir)?;
        let ledger = Ledger::load(&dir)?;
        let prior = match (args.opt("project"), args.opt("incident-id")) {
            (Some(project), Some(id)) => inbox::find_event(&dir, id)?
                .filter(|e| e.project == project && e.attempt_id.as_deref() == args.opt("attempt-id"))
                .or_else(|| {
                    ledger.rows.iter().find(|r| {
                        r.project == project
                            && r.incident_id.as_deref() == Some(id)
                            && r.attempt_id.as_deref() == args.opt("attempt-id")
                    }).cloned()
                }),
            _ => None,
        };
        let event = record(args, prior.as_ref())?;
        inbox::check_ledger_event(&dir, &event)?;
        if let Some(id) = event.incident_id.as_deref()
            && let Some(existing) = ledger.rows.iter().find(|r| {
                r.project == event.project
                    && r.incident_id.as_deref() == Some(id)
                    && r.attempt_id == event.attempt_id
            })
        {
            if existing != &event {
                return Err("incident id conflicts with existing ledger event".into());
            }
            std::fs::File::open(&dir)?.sync_all()?;
            return Ok(json!({"recorded":event}));
        }
        ledger.append(&event)?;
        return Ok(json!({"recorded":event}));
    }
    let rows = read_events(&dir)?;
    Ok(match sub {
        "panel" => serde_json::to_value(ledger::panel(&rows))?,
        "compress" => serde_json::to_value(ledger::compress(&rows))?,
        _ => json!({"events":rows.iter().filter(|e|matches(e,args)).collect::<Vec<_>>()}),
    })
}

pub fn write_report(sub: &str, args: &Args) -> Result<()> {
    let format = args.opt("format").unwrap_or("json");
    if !matches!(format, "json" | "md") {
        return Err("expected --format json or md".into());
    }
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let rows = read_events(&state)?;
    let project = args.opt("project");
    let output = match sub {
        "coverage" => {
            let coverage = coverage::analyze(&rows, project);
            if format == "md" { coverage::markdown(&coverage) }
            else { report_json(serde_json::to_value(coverage)?, &state, args.has("json"))? }
        }
        _ => {
            let report = report::synthesize(&rows, project);
            if format == "md" { report::markdown(&report) }
            else { report_json(serde_json::to_value(report)?, &state, args.has("json"))? }
        }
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

fn report_json(mut value: Value, state: &Path, compact: bool) -> Result<String> {
    value.as_object_mut().ok_or("expected report object")?.insert(
        "ledger_path".into(), json!(state.join("events.jsonl").display().to_string()),
    );
    let json = if compact { serde_json::to_string(&value)? } else { serde_json::to_string_pretty(&value)? };
    Ok(format!("{json}\n"))
}

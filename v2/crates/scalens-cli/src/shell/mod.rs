mod args;
mod disk;
mod inspect;
mod memory;
mod onboard;
mod pin;
use args::{Args, Tail};
use scalens_core::domain::{ambition, triage};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    path::Path,
};

type Error = Box<dyn std::error::Error>;
type Result<T> = std::result::Result<T, Error>;

fn read_json(file: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn advance(a: &Args) -> Result<Value> {
    let path = Path::new(a.get("state")?);
    let parent = disk::parent(path);
    let _lock = if a.has("write") {
        Some(disk::lock(parent)?)
    } else {
        None
    };
    let state = match disk::read(path)? {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => ambition::State::default(),
    };
    let obs = serde_json::from_value(read_json(a.get("observation")?)?)?;
    let transition = ambition::advance(state, obs)?;
    if a.has("write") {
        disk::replace(path, &serde_json::to_vec_pretty(&transition.state)?)?;
    }
    Ok(json!(transition))
}

fn review(a: &Args) -> Result<Value> {
    let value = read_json(a.get("review")?)?;
    let rows = if value.is_object() {
        value.get("findings").ok_or("missing findings")?
    } else {
        &value
    };
    let max = a.opt("max-findings").unwrap_or("2").parse()?;
    Ok(triage::triage(serde_json::from_value(rows.clone())?, max)?)
}

fn parse(key: (&str, &str), tokens: impl Iterator<Item = OsString>) -> Result<Args> {
    let schema = match key {
        ("brief", "lint") => "kind",
        ("onboard", "") => "project !apply !rust-first engineering-dir fplint-dir backup-dir",
        ("ambition", "scan") => "project",
        ("ambition", "advance") => "state observation !write",
        ("triage", "") => "review max-findings",
        ("memory", "record") => {
            "state-dir event project model effort role failure-class verified-bugs paranoia-cut steps wall-secs outcome"
        }
        ("memory", "query") => "state-dir project model effort role failure-class outcome",
        ("memory", "compress" | "panel") => "state-dir",
        ("pin", "verify" | "run") => "pins tool",
        (command, action) => return Err(format!("unknown command {command} {action}").into()),
    };
    let tail = match key {
        ("brief", "lint") => Tail::Files,
        ("pin", "run") => Tail::Forwarded,
        _ => Tail::None,
    };
    Args::parse(tokens, schema, tail)
}

pub fn run(mut tokens: impl Iterator<Item = OsString>) -> Result<u8> {
    let command = args::text(
        tokens
            .next()
            .ok_or("expected brief, onboard, ambition, memory, triage or pin")?,
    )?;
    if matches!(command.as_str(), "-h" | "--help") {
        io::stdout().lock().write_all(HELP.as_bytes())?;
        return Ok(0);
    }
    let action = if matches!(command.as_str(), "brief" | "ambition" | "memory" | "pin") {
        args::text(tokens.next().ok_or("missing subcommand")?)?
    } else {
        String::new()
    };
    let key = (command.as_str(), action.as_str());
    let a = parse(key, tokens)?;
    let (value, code) = match key {
        ("brief", _) => inspect::brief(&a)?,
        ("onboard", _) => (onboard::run(&a)?, 0),
        ("ambition", "scan") => (inspect::scan(&a)?, 0),
        ("ambition", "advance") => (advance(&a)?, 0),
        ("memory", sub) => (memory::run(sub, &a)?, 0),
        ("pin", "run") => pin::run(&a)?,
        ("pin", "verify") => (pin::verify(&a)?, 0),
        _ => (review(&a)?, 0),
    };
    let mut out = io::stdout().lock();
    if a.has("json") {
        serde_json::to_writer(&mut out, &value)?;
    } else {
        serde_json::to_writer_pretty(&mut out, &value)?;
    }
    writeln!(out)?;
    Ok(code)
}

const HELP:&str="scalens-v2 supports --json on every command.

brief lint --kind KIND FILE...
  Kinds: t3-delegate, t3-review, ambition-wave, bridge-job, codex-cell, docs-only.
  Exit 0 for clean, 1 for findings, 2 for input errors. Writable paths use the current directory.
onboard --project DIR [--apply] [--rust-first] [--engineering-dir DIR] [--fplint-dir DIR] [--backup-dir DIR]
  Preview changes by default. The fplint kit supplies AGENTS.md and clippy.toml.
ambition scan --project DIR
ambition advance --state FILE --observation FILE [--write]
  A missing state starts at Baseline. Observations require baseline, observed, unit,
  repro_cmd, input_sha256 and quality_floor_passed. Set direction to higher for throughput.
memory record --state-dir DIR --event FILE
  Or pass --project --model --effort --role --outcome plus optional --failure-class,
  --verified-bugs, --paranoia-cut, --steps and --wall-secs, each with a value.
memory query --state-dir DIR [--project P] [--model M] [--effort E] [--role R] [--failure-class C] [--outcome O]
memory compress --state-dir DIR
memory panel --state-dir DIR
pin verify --pins FILE [--tool NAME]
pin run --pins FILE --tool NAME [-- args...]
  Run the verified absolute path and emit a JSON receipt. Preserve the tool's
  exit code (clamped to 0–255). A signal or gate error returns 2.
triage --review FILE [--max-findings N]
  Supply an array or an object containing findings. Default discretionary cap is 2.
  Credible P0 findings and discretionary findings scoring at least 0.8 survive the cap.
";

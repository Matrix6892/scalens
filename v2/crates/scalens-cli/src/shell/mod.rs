mod admit;
mod ambition;
mod args;
mod attempt;
mod close_checked;
mod compiler;
mod disk;
mod gate;
mod inbox;
mod inspect;
mod memory;
mod mutate;
mod onboard;
mod output_contract;
mod packet;
mod pin;
use args::{Args, Tail};
use scalens_core::domain::triage;
use serde_json::Value;
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
};

type Error = Box<dyn std::error::Error>;
type Result<T> = std::result::Result<T, Error>;

fn read_json(file: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn review(a: &Args) -> Result<Value> {
    let mut value = read_json(a.get("review")?)?;
    let mut rows = if let Some(obj) = value.as_object_mut() {
        obj.remove("findings").or_else(|| obj.remove("defects")).ok_or("missing findings")?
    } else { value };
    if let Some(items) = rows.as_array_mut() {
        for (i, item) in items.iter_mut().enumerate() {
            if let Some(obj) = item.as_object_mut() && !obj.contains_key("id") {
                obj.insert("id".into(), serde_json::json!(format!("F-{:02}", i + 1)));
            }
        }
    }
    Ok(serde_json::to_value(triage::triage(serde_json::from_value(rows)?, a.opt("max-findings").unwrap_or("2").parse()?)?)?)
}

fn parse(key: (&str, &str), tokens: impl Iterator<Item = OsString>) -> Result<Args> {
    let schema = match key {
        ("brief", "lint") => "kind privacy-terms !allow-network-ip",
        ("brief", "compile") => "model coordinator release effort task-class domain registry state-dir base-brief kind max-tokens out privacy-terms !allow-network-ip",
        ("tool", "suggest") => "state-dir verdicts-dir registry",
        ("rule", "audit") => "state-dir registry new-release",
        ("admit", "") => "model coordinator effort role data-class active-slots slot-cap free-qa-headroom pins tools scratch-dir depth",
        ("inbox", "register") => "state-dir thread-id environment-id",
        ("inbox", "emit") => return Args::parse(tokens, &format!("state-dir project model effort role outcome summary !novel !record-ledger {}", memory::TELEMETRY), Tail::None),
        ("inbox", "list") => "state-dir",
        ("inbox", "drain") => "state-dir registry !apply",
        ("onboard", "") => "project profile !apply !rust-first engineering-dir fplint-dir backup-dir",
        ("ambition", "scan") => "project",
        ("ambition", "advance") => "state observation receipt !write",
        ("triage", "") => "review max-findings",
        ("memory", "record") => return Args::parse(tokens, &format!("state-dir event project model effort role outcome attempt-id {}", memory::TELEMETRY), Tail::None),
        ("memory", "query") => "state-dir project model coordinator effort role failure-class outcome campaign-id block-reason",
        ("memory", "compress" | "panel") => "state-dir",
        ("attempt", "start") => "state-dir packet project task-class worktree profile",
        ("attempt", "close-checked") => "state-dir attempt-id profile output receipt outcome verified-bugs paranoia-cut campaign-id wave-id incident-id",
        ("attempt", "recover" | "status") => "state-dir attempt-id",
        ("attempt", "finish") => return Args::parse(tokens, &format!("state-dir attempt-id outcome receipt telemetry-event {}", memory::TELEMETRY), Tail::None),
        ("report", "synthesize" | "coverage") => "state-dir project format out",
        ("packet", "check") => "",
        ("gate", "qualify-output") => "contract sample out",
        ("gate", "run") => "pins packet tool criterion metric-from baseline out",
        ("gate", "verify-fix") => "pins tool before-dir after-dir mutant-dir out",
        ("gate", "mutate-check") => "manifest pins tool source-dir scratch-dir out expect-failure-contains",
        ("pin", "verify" | "run") => "pins tool",
        (command, action) => return Err(format!("unknown command {command} {action}").into()),
    };
    let tail = match key {
        ("brief", "lint") | ("packet", "check") => Tail::Files,
        ("pin", "run") | ("gate", "run" | "verify-fix" | "mutate-check") => Tail::Forwarded,
        _ => Tail::None,
    };
    Args::parse(tokens, schema, tail)
}

fn takes_value(flag: &str) -> bool {
    flag.starts_with("--")
        && !matches!(
            flag,
            "--json"
                | "--apply"
                | "--rust-first"
                | "--write"
                | "--novel"
                | "--record-ledger"
                | "--allow-network-ip"
                | "--build-digest"
                | "--help"
        )
}

fn informational(args: &[OsString]) -> Result<bool> {
    if matches!(args, [flag] if flag == "--build-digest") {
        let value = serde_json::json!({"source_sha256": env!("SCALENS_CLI_SOURCE_SHA256")});
        writeln!(io::stdout().lock(), "{value}")?;
        return Ok(true);
    }
    let mut skip_value = false;
    for token in args.iter().take_while(|t| *t != "--") {
        if skip_value {
            skip_value = false;
            if token.to_str().is_some_and(|s| s.starts_with("--")) {
                return Ok(false);
            }
            continue;
        }
        if token == "-h" || token == "--help" {
            io::stdout().lock().write_all(HELP.as_bytes())?;
            return Ok(true);
        }
        skip_value = token.to_str().is_some_and(takes_value);
    }
    Ok(false)
}

fn dispatch(key: (&str, &str), a: &Args) -> Result<(Value, u8)> {
    Ok(match key {
        ("brief", "lint") => inspect::brief(a)?,
        ("brief", "compile") => compiler::compile(a)?,
        ("tool", "suggest") => (compiler::tool(a)?, 0),
        ("rule", "audit") => (compiler::audit(a)?, 0),
        ("admit", _) => admit::run(a)?,
        ("inbox", sub) => (inbox::run(sub, a)?, 0),
        ("onboard", _) => (onboard::run(a)?, 0),
        ("ambition", "scan") => (inspect::scan(a)?, 0),
        ("ambition", "advance") => (ambition::advance(a)?, 0),
        ("memory", sub) => (memory::run(sub, a)?, 0),
        ("attempt", sub) => attempt::run(sub, a)?,
        ("pin", "run") => pin::run(a)?,
        ("pin", "verify") => (pin::verify(a)?, 0),
        ("packet", "check") => (packet::check(a)?, 0),
        ("gate", "run") => gate::run(a)?,
        ("gate", "verify-fix") => gate::verify_fix(a)?,
        ("gate", "mutate-check") => gate::mutate_check(a)?,
        _ => (review(a)?, 0),
    })
}

pub fn run(tokens: impl Iterator<Item = OsString>) -> Result<u8> {
    let list: Vec<_> = tokens.collect();
    if informational(&list)? {
        return Ok(0);
    }
    let mut tokens = list.into_iter();
    let command = args::text(tokens.next().ok_or("expected a command; see --help")?)?;
    let action = if matches!(
        command.as_str(),
        "brief" | "ambition" | "memory" | "pin" | "packet" | "gate" | "attempt" | "report" | "tool" | "rule" | "inbox"
    ) {
        args::text(tokens.next().ok_or("missing subcommand")?)?
    } else {
        String::new()
    };
    let key = (command.as_str(), action.as_str());
    let a = parse(key, tokens)?;
    if key.0 == "report" {
        memory::write_report(key.1, &a)?;
        return Ok(0);
    }
    if key == ("gate", "qualify-output") {
        return output_contract::run(&a);
    }
    if key == ("attempt", "close-checked") {
        return attempt::run_close_checked(&a);
    }
    let (value, code) = dispatch(key, &a)?;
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

--build-digest prints the compiled CLI source SHA-256 as JSON.
brief lint --kind KIND [--privacy-terms FILE] [--allow-network-ip] FILE...
  Kinds: t3-delegate, t3-review, ambition-wave, bridge-job, codex-cell, docs-only, fast-fleet, public-only.
  Exit 0 for clean, 1 for findings, 2 for input errors. Writable paths use the current directory.
brief compile --model M [--coordinator C] [--release R] [--effort E] [--task-class T]
  [--domain D] [--registry DIR] [--state-dir DIR] [--base-brief FILE] [--kind K] [--max-tokens N]
  [--privacy-terms FILE] [--allow-network-ip] [--out FILE]
tool suggest --state-dir DIR [--verdicts-dir DIR] [--registry DIR]
rule audit --state-dir DIR [--registry DIR] [--new-release MODEL:RELEASE]
admit --model M [--coordinator C] [--effort E] [--role R] [--data-class public|private]
  [--active-slots N] [--slot-cap N] [--free-qa-headroom N] [--pins FILE] [--tools T1,T2]
  [--scratch-dir DIR] [--depth N]
inbox register --state-dir DIR --thread-id ID [--environment-id ENV]
inbox emit --state-dir DIR --project P --model M --effort E --role R --outcome O
  [--summary TEXT] [--novel] [--record-ledger] [telemetry options]
inbox list --state-dir DIR
inbox drain --state-dir DIR [--registry DIR] [--apply]
onboard --project DIR [--profile standard|ironclad] [--apply] [--rust-first]
  [--engineering-dir DIR] [--fplint-dir DIR] [--backup-dir DIR]
  Preview changes by default. The fplint kit supplies AGENTS.md and clippy.toml.
  Ironclad adds a verification checklist and starter mutants.json.
ambition scan --project DIR
ambition advance --state FILE (--receipt FILE | --observation FILE) [--write]
  A missing state starts at Baseline. Observations require baseline, observed, unit,
  repro_cmd, input_sha256 and quality_floor_passed. Set direction to higher for throughput.
memory record --state-dir DIR --event FILE
  Or pass --project --model --effort --role --outcome plus optional --failure-class,
  --verified-bugs, --paranoia-cut, --steps, --wall-secs, --attempt-id, --task-class, --coordinator,
  --rework-count, --pending-questions, --multiplier, --fplint-clean true|false and --end-to-end-verified true|false.
memory query --state-dir DIR [--project P] [--model M] [--coordinator C] [--effort E] [--role R] [--failure-class C] [--outcome O]
memory compress --state-dir DIR
memory panel --state-dir DIR
attempt start --state-dir DIR --packet FILE --project P [--task-class C] [--worktree PATH] [--profile FILE]
attempt recover --state-dir DIR --attempt-id ID
attempt finish --state-dir DIR --attempt-id ID --outcome OUTCOME [--receipt FILE] [--telemetry-event FILE]
  Accepts --telemetry-event FILE (full Event JSON) or the telemetry options above except --attempt-id.
  Outcomes: verified, falsified_honest, rework, blocked, crashed, failed.
  Profile-bound verified and falsified_honest outcomes require close-checked.
attempt close-checked --state-dir DIR --attempt-id ID --profile FILE --output FILE
  [--receipt FILE] [--outcome verified|falsified_honest] [--verified-bugs N] [--paranoia-cut M]
  [--campaign-id C] [--wave-id W] [--incident-id I]
  Default outcome is verified, which requires a passing receipt.
  Exit 0 for qualified output, 1 for FC-4 quarantine, 2 for input or state errors.
attempt status --state-dir DIR [--attempt-id ID]
report synthesize --state-dir DIR [--project P] [--format json|md] [--out FILE]
report coverage --state-dir DIR [--project P] [--format json|md] [--out FILE]
pin verify --pins FILE [--tool NAME]
pin run --pins FILE --tool NAME [-- args...]
  Run the verified absolute path and emit a JSON receipt. Preserve the tool's
  exit code (clamped to 0–255). A signal or gate error returns 2.
packet check FILE...
gate qualify-output --contract FILE --sample FILE [--out FILE]
  Exit 0 for qualified output, 1 for FC-4, 2 for input errors.
gate run --pins FILE --packet FILE --tool NAME --criterion ID
  [--metric-from wall_ms|json:/pointer] [--baseline FLOAT] [--out FILE] [-- args...]
gate verify-fix --pins FILE --tool NAME --before-dir DIR --after-dir DIR
  [--mutant-dir DIR] [--out FILE] [-- args...]
gate mutate-check --manifest FILE --pins FILE --tool NAME --source-dir DIR
  [--expect-failure-contains TEXT] [--scratch-dir DIR] [--out FILE] [-- args...]
  Run a clean control and each version 1 variant in separate source copies.
  Exit 0 for full coverage, 1 for a failed control or missed variant, 2 for invalid inputs or tool errors.
triage --review FILE [--max-findings N]
  Supply an array or an object containing findings/defects (also accepts TRACE-5 evidence/quote/location). Default cap is 2.
  Credible P0 findings and discretionary findings scoring at least 0.8 survive the cap.
";

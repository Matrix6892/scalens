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

// Options marked ! are switches; @ expands the shared telemetry fields.
const COMMANDS: &[(&str, &str, &str)] = &[
    ("brief lint", "kind privacy-terms !allow-network-ip", "--kind docs-only brief.md"),
    ("brief compile", "model coordinator release effort task-class domain registry state-dir base-brief kind max-tokens out privacy-terms !allow-network-ip", "--model worker"),
    ("tool suggest", "state-dir verdicts-dir registry", ""),
    ("rule audit", "state-dir registry new-release", ""),
    ("admit", "model coordinator effort role data-class active-slots slot-cap free-qa-headroom pins tools scratch-dir depth fleet-policy utc-ts", "--model worker"),
    ("inbox register", "state-dir thread-id environment-id", "--thread-id coordinator"),
    ("inbox emit", "state-dir project model effort role outcome summary !novel !record-ledger fplint-scopes @", "--project demo --model worker --role reviewer --effort high --outcome failed"),
    ("inbox list", "state-dir", ""),
    ("inbox drain", "state-dir registry !apply", ""),
    ("onboard", "project profile !apply !rust-first engineering-dir fplint-dir backup-dir", "--project ."),
    ("ambition scan", "project", "--project ."),
    ("ambition advance", "state observation receipt !write", "--state ambition.json --observation observation.json"),
    ("triage", "review max-findings", "--review review.json"),
    ("memory record", "state-dir event project model effort role outcome attempt-id fplint-scopes @", "--event event.json"),
    ("memory query", "state-dir project model coordinator effort role failure-class outcome campaign-id block-reason", "--project demo"),
    ("memory compress", "state-dir", ""),
    ("memory panel", "state-dir", ""),
    ("attempt start", "state-dir packet project task-class worktree profile recipe", "--recipe recipe.json --packet packet.json"),
    ("attempt close-checked", "state-dir attempt-id profile output receipt outcome verified-bugs paranoia-cut campaign-id wave-id incident-id fplint-scopes fplint-clean !emit-inbox", "--attempt-id demo --output output.json --outcome falsified_honest --emit-inbox"),
    ("attempt recover", "state-dir attempt-id", "--attempt-id demo"),
    ("attempt status", "state-dir attempt-id", ""),
    ("attempt finish", "state-dir attempt-id outcome receipt telemetry-event @", "--attempt-id demo --outcome failed"),
    ("report synthesize", "state-dir project format out", "--format md"),
    ("report coverage", "state-dir project format out", ""),
    ("packet check", "", "packet.json"),
    ("gate qualify-output", "contract sample out", "--contract contract.json --sample output.json"),
    ("gate run", "pins packet tool criterion metric-from baseline output out", "--pins pins.json --packet packet.json --tool checker --criterion example --output output.json"),
    ("gate verify-fix", "pins tool before-dir after-dir mutant-dir out", "--pins pins.json --tool checker --before-dir before --after-dir after"),
    ("gate mutate-check", "manifest pins tool source-dir scratch-dir out expect-failure-contains", "--manifest mutants.json --pins pins.json --tool checker --source-dir src"),
    ("pin verify", "pins tool", "--pins pins.json"),
    ("pin run", "pins tool", "--pins pins.json --tool checker"),
];

fn schema(key: (&str, &str)) -> Result<(&'static str, String, Tail, &'static str)> {
    let name = if key.1.is_empty() { key.0.to_owned() } else { format!("{} {}", key.0, key.1) };
    let &(name, options, example) = COMMANDS.iter().find(|(n, ..)| *n == name)
        .ok_or_else(|| format!("unknown command {name}"))?;
    let tail = match key {
        ("brief", "lint") | ("packet", "check") => Tail::Files,
        ("pin", "run") | ("gate", "run" | "verify-fix" | "mutate-check") => Tail::Forwarded,
        _ => Tail::None,
    };
    Ok((name, options.replace('@', memory::TELEMETRY), tail, example))
}

fn help(key: Option<(&str, &str)>) -> Result<()> {
    let mut out = io::stdout().lock();
    if let Some(key) = key {
        let (name, options, tail, example) = schema(key)?;
        let suffix = match tail { Tail::None => "", Tail::Files => " FILE...", Tail::Forwarded => " [-- args...]" };
        writeln!(out, "Usage: scalens-v2 {name} [options]{suffix}\n\nOptions:")?;
        let flags: Vec<_> = options.split_whitespace().map(|flag| match flag.strip_prefix('!') {
            Some(flag) => format!("--{flag}"),
            None => format!("--{flag} VALUE"),
        }).collect();
        for row in flags.chunks(6) { writeln!(out, "  {}", row.join("  "))?; }
        writeln!(out, "  --json  -h, --help\nExample: scalens-v2 {name} {example}")?;
        if key == ("attempt", "close-checked") {
            writeln!(out, "Uses the frozen recipe when --profile is omitted. Outcomes: verified (default), falsified_honest.")?;
        }
        let exit = match key {
            ("attempt", "close-checked") => "0 qualified (verified requires a passing receipt), 1 FC-4 quarantine, 2 input or state error",
            ("gate", "qualify-output") => "0 qualified, 1 FC-4, 2 input error",
            ("admit", _) => "0 admitted, 1 blocked, 2 input error",
            ("pin", "run") => "tool exit code, 2 on signal or gate error",
            ("gate", _) | ("brief", _) | ("packet", _) => "0 success, 1 failed check, 2 input error",
            _ => "0 success, 2 input or state error",
        };
        writeln!(out, "Exit: {exit}.")?;
    } else {
        writeln!(out, "scalens-v2 supports --json on every command.\n--build-digest prints the compiled CLI source SHA-256 as JSON.\nUse COMMAND --help for options and exit codes.\nState defaults to SCALENS_CANONICAL_STATE_DIR, then XDG_STATE_HOME/scalens-v2 or HOME/.local/state/scalens-v2.")?;
        for (name, _, example) in COMMANDS { writeln!(out, "  {name} {example}")?; }
    }
    out.flush()?;
    Ok(())
}

fn takes_value(flag: &str, options: &str) -> bool {
    flag.strip_prefix("--").is_some_and(|key| {
        !options.split_whitespace().any(|flag| flag.strip_prefix('!') == Some(key))
    }) && !matches!(
            flag,
            "--json"
                | "--build-digest"
                | "--help"
        )
}

fn informational(args: &[OsString], key: Option<(&str, &str)>) -> Result<bool> {
    if key.is_none() && matches!(args, [flag] if flag == "--build-digest") {
        let value = serde_json::json!({"source_sha256": env!("SCALENS_CLI_SOURCE_SHA256")});
        writeln!(io::stdout().lock(), "{value}")?;
        return Ok(true);
    }
    let options = key.and_then(|key| schema(key).ok()).map(|(_, options, ..)| options).unwrap_or_default();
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
            help(key)?;
            return Ok(true);
        }
        skip_value = token.to_str().is_some_and(|flag| takes_value(flag, &options));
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
    let mut tokens = tokens.peekable();
    if matches!(tokens.peek().and_then(|arg| arg.to_str()), Some("-h" | "--help" | "--build-digest"))
        && informational(&tokens.by_ref().collect::<Vec<_>>(), None)?
    {
        return Ok(0);
    }
    let command = args::text(tokens.next().ok_or("expected a command; see --help")?)?;
    let action = if matches!(
        command.as_str(),
        "brief" | "ambition" | "memory" | "pin" | "packet" | "gate" | "attempt" | "report" | "tool" | "rule" | "inbox"
    ) {
        args::text(tokens.next().ok_or("missing subcommand")?)?
    } else {
        String::new()
    };
    if matches!(action.as_str(), "-h" | "--help") {
        help(None)?;
        return Ok(0);
    }
    let key = (command.as_str(), action.as_str());
    let list: Vec<_> = tokens.collect();
    if informational(&list, Some(key))? { return Ok(0); }
    let (_, options, tail, _) = schema(key)?;
    let a = Args::parse(list.into_iter(), &options, tail)?;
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
    write_stdout(&a, &value)?;
    Ok(code)
}

fn write_stdout(args: &Args, value: &Value) -> Result<()> {
    let mut out = io::stdout().lock();
    if args.has("json") {
        serde_json::to_writer(&mut out, value)?;
    } else {
        serde_json::to_writer_pretty(&mut out, value)?;
    }
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

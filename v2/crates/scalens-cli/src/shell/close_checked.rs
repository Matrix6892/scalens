use super::{Result, args::Args, attempt, disk, output_contract};
use scalens_core::domain::{
    attempt::{
        AttemptRecord,
        profile::{CloseChecked, CloseTelemetry, CompiledTaskProfile, close_checked, parse_profile},
    },
    ledger::Event,
    output_contract::{CompiledOutputContract, QualificationVerdict},
};
use std::{
    fs::{self, Permissions},
    io::{self, ErrorKind, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
};
use serde_json::Value;
use tempfile::NamedTempFile;

pub(super) fn load_profile(file: &str) -> Result<(CompiledTaskProfile, CompiledOutputContract)> {
    let path = Path::new(file);
    let bytes = disk::read_regular(path)?.ok_or("missing task profile")?;
    let profile = parse_profile(&bytes)?;
    let contract_path = disk::parent(path).join(profile.output_contract_path());
    let contract = output_contract::load_contract(&contract_path)?;
    profile.check_contract(&contract)?;
    Ok((profile, contract))
}

pub(super) fn prepare(
    args: &Args,
    record: AttemptRecord,
) -> Result<(AttemptRecord, Event, QualificationVerdict)> {
    let (profile, contract) = load_profile(args.get("profile")?)?;
    let verdict = output_contract::qualify_file(&contract, Path::new(args.get("output")?))?;
    let receipt = args
        .opt("receipt")
        .map(|file| -> Result<_> {
            let bytes = disk::read_regular(Path::new(file))?.ok_or("missing gate receipt")?;
            Ok(serde_json::from_slice(&bytes)?)
        })
        .transpose()?;
    let input = CloseChecked {
        requested_outcome: args.opt("outcome").unwrap_or("verified").parse()?,
        receipt,
        finished_unix_ms: attempt::now()?,
        telemetry: CloseTelemetry {
            verified_bugs: args.opt("verified-bugs").map(str::parse).transpose()?,
            paranoia_cut: args.opt("paranoia-cut").map(str::parse).transpose()?,
            campaign_id: args.opt("campaign-id").map(str::to_owned),
            wave_id: args.opt("wave-id").map(str::to_owned),
            incident_id: args.opt("incident-id").map(str::to_owned),
        },
    };
    let (record, event) = close_checked(record, &profile, &contract, &verdict, input)?;
    Ok((record, event, verdict))
}

pub(super) fn check_ledger_writable(state: &Path) -> Result<()> {
    let events = state.join("events.jsonl");
    disk::check_path(&events)?;
    match fs::symlink_metadata(&events) {
        Ok(meta) if !meta.is_file() => return Err("events.jsonl must be a regular file".into()),
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let _probe = tempfile::Builder::new().prefix(".scalens-probe-").tempfile_in(state)?;
    Ok(())
}

pub(super) fn stage_intent(dir: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let mut staged = tempfile::Builder::new()
        .prefix(".scalens-tmp-")
        .permissions(Permissions::from_mode(0o666))
        .tempfile_in(dir)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    Ok(staged)
}

pub(super) fn write_stdout(args: &Args, value: &Value) -> Result<()> {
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

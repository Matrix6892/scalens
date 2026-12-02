use super::{Result, args::Args, attempt, disk, memory, output_contract};
use scalens_core::domain::{
    attempt::{
        AttemptRecord,
        profile::{CloseChecked, CloseTelemetry, CompiledTaskProfile, close_checked, parse_profile, parse_recipe},
    },
    ledger::Event,
    types::ProfileDigest,
    output_contract::{CompiledOutputContract, QualificationVerdict},
};
use std::{fs, io::ErrorKind, path::{Path, PathBuf}};

pub(super) fn load_profile(file: &str) -> Result<(CompiledTaskProfile, CompiledOutputContract)> {
    let path = Path::new(file);
    let bytes = disk::read_regular(path)?.ok_or("missing task profile")?;
    let profile = parse_profile(&bytes)?;
    let contract_path = disk::parent(path).join(profile.output_contract_path());
    let contract = output_contract::load_contract(&contract_path)?;
    profile.check_contract(&contract)?;
    Ok((profile, contract))
}

pub(super) fn recipe_path(dir: &Path, digest: &ProfileDigest) -> PathBuf {
    dir.join(".recipes").join(format!("{digest}.json"))
}

pub(super) fn load_recipe(path: &Path) -> Result<(CompiledTaskProfile, CompiledOutputContract, Vec<u8>)> {
    Ok(parse_recipe(&disk::read_regular(path)?.ok_or("missing task recipe")?)?)
}

pub(super) fn prepare(
    dir: &Path,
    args: &Args,
    record: AttemptRecord,
) -> Result<(AttemptRecord, Event, QualificationVerdict)> {
    let (profile, contract) = if let Some(file) = args.opt("profile") {
        load_profile(file)?
    } else {
        let digest = record.profile_sha256.as_ref().ok_or("attempt has no recipe binding")?;
        let path = recipe_path(dir, digest);
        let bytes = disk::read_regular(&path)?.ok_or("missing frozen task recipe")?;
        let (profile, contract, canonical) = parse_recipe(&bytes)?;
        if bytes != canonical {
            return Err("frozen task recipe differs from canonical bytes".into());
        }
        (profile, contract)
    };
    let incident_id = args.opt("incident-id").map(str::to_owned)
        .or_else(|| args.has("emit-inbox").then(|| inbox_id(&record)));
    let verdict = output_contract::qualify_file(&contract, Path::new(args.get("output")?))?;
    let input = CloseChecked {
        requested_outcome: args.opt("outcome").unwrap_or("verified").parse()?,
        receipt: attempt::receipt(args)?,
        finished_unix_ms: attempt::now()?,
        telemetry: CloseTelemetry {
            verified_bugs: args.opt("verified-bugs").map(str::parse).transpose()?,
            paranoia_cut: args.opt("paranoia-cut").map(str::parse).transpose()?,
            campaign_id: args.opt("campaign-id").map(str::to_owned),
            wave_id: args.opt("wave-id").map(str::to_owned),
            incident_id,
            fplint_clean: args.opt("fplint-clean").map(str::parse).transpose()?,
            fplint_scopes: memory::scopes(args)?,
        },
    };
    let (record, event) = close_checked(record, &profile, &contract, &verdict, input)?;
    Ok((record, event, verdict))
}

fn inbox_id(record: &AttemptRecord) -> String {
    let key = format!("{}\0{}", record.project, record.attempt_id);
    format!("attempt-{}", scalens_core::domain::receipt::sha256(key.as_bytes()))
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

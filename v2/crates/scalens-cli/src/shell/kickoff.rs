use super::{
    Result,
    args::{Args, Tail},
    attempt, disk, inspect,
    memory::Ledger,
};
use scalens_core::domain::{
    attempt::{self as journal, AttemptRecord, Start},
    kickoff::{self, Baseline, Coverage, Mode, Receipt, Scan},
    report::coverage,
    types::{AttemptId, InputDigest},
};
use serde_json::Value;
use std::{ffi::OsString, fs, io::ErrorKind, path::Path};

#[derive(Clone)]
pub(super) struct Request {
    pub project: String,
    pub mode: Mode,
    pub coordinator: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub attempt_id: Option<AttemptId>,
    pub open_attempt: bool,
}

pub fn run(args: &Args) -> Result<Value> {
    let mode = match args.opt("mode").unwrap_or("ambition") {
        "standard" => Mode::Standard,
        "ambition" => Mode::Ambition,
        _ => return Err("expected --mode ambition or standard".into()),
    };
    let state = disk::state_root_opt(args.opt("state-dir"))?;
    let request = Request {
        project: args.get("project")?.into(),
        mode,
        coordinator: args.opt("coordinator").map(str::to_owned),
        model: args.opt("model").map(str::to_owned),
        effort: args.opt("effort").map(str::to_owned),
        attempt_id: args.opt("attempt-id").map(str::parse).transpose()?,
        open_attempt: args.has("open-attempt"),
    };
    Ok(serde_json::to_value(execute(&request, Some(&state))?)?)
}

pub(super) fn read_only(error: &super::Error) -> bool {
    error.downcast_ref::<std::io::Error>().is_some_and(|io| {
        matches!(
            io.kind(),
            ErrorKind::PermissionDenied
                | ErrorKind::ReadOnlyFilesystem
                | ErrorKind::NotADirectory
                | ErrorKind::StorageFull
                | ErrorKind::QuotaExceeded
        )
    })
}

fn close_command(state: &Path, id: &AttemptId, coordinator: Option<&str>) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\"'\"'"));
    let coordinator =
        coordinator.map_or_else(String::new, |c| format!(" --coordinator {}", quote(c)));
    format!(
        "scalens-v3 attempt finish --state-dir {} --attempt-id {id}{coordinator} --outcome OUTCOME",
        quote(&state.to_string_lossy())
    )
}

// A state directory inside the project can otherwise change the baseline when a journal is written.
fn journal_files(project: &Path, state: &Path) -> Result<usize> {
    let Ok(relative) = state.strip_prefix(project) else {
        return Ok(0);
    };
    if relative
        .iter()
        .any(|part| matches!(part.to_str(), Some(".git" | "target" | "node_modules")))
    {
        return Ok(0);
    }
    let mut count = 0;
    for name in ["attempts", "hooks"] {
        let dir = state.join(name);
        if !fs::symlink_metadata(&dir).is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let file = entry.file_name();
            if entry.file_type()?.is_file()
                && file.to_str().is_some_and(|name| {
                    name.ends_with(".json")
                        || name == "dispatch-log.jsonl"
                        || (name.starts_with(".scalens-tmp-") && name.ends_with(".tmp"))
                })
            {
                count += 1;
            }
        }
    }
    Ok(count)
}

fn baseline(project: &Path, name: &str, state: Option<&Path>) -> Result<Baseline> {
    let raw = project.to_str().ok_or("expected UTF-8 project path")?;
    let scan_args = Args::parse(
        ["--project", raw].into_iter().map(OsString::from),
        "project",
        Tail::None,
    )?;
    let mut scan: Scan = serde_json::from_value(inspect::scan(&scan_args)?)?;
    let rows = if let Some(state) = state {
        scan.files = scan.files.saturating_sub(journal_files(project, state)?);
        Ledger::load(state)?.rows
    } else {
        Vec::new()
    };
    let report = coverage::analyze(&rows, Some(name));
    let report: Coverage = serde_json::from_value(serde_json::to_value(report)?)?;
    Ok(Baseline::new(name, scan.into(), report.into())?)
}

// State is locked by the caller, in the same order as attempt start and finish.
fn open_record(state: &Path, project_root: &str, request: &Request, receipt: &Receipt) -> Result<()> {
    let dir = state.join("attempts");
    let path = dir.join(format!("{}.json", receipt.attempt_id));
    if let Some(bytes) = disk::read_unshared_regular(&path)? {
        let record: AttemptRecord = serde_json::from_slice(&bytes)?;
        if record.worktree.as_deref() != Some(project_root) {
            return Err("attempt_id is already bound to a different project root".into());
        }
        if record.attempt_id != receipt.attempt_id
            || record.input_sha256 != receipt.baseline.input_sha256
        {
            return Err("attempt_id is already bound to a different kickoff baseline".into());
        }
        return Ok(());
    }
    let packet = kickoff::packet(
        receipt.attempt_id.clone(),
        receipt.baseline.input_sha256.clone(),
        request.model.as_deref(),
        request.effort.as_deref(),
    )?
    .compile()?;
    let record = journal::start(
        packet,
        Start {
            project: receipt.project.clone(),
            task_class: Some(request.mode.task_class().into()),
            worktree: Some(project_root.into()),
            started_unix_ms: attempt::now()?,
            profile_sha256: None,
        },
    )?;
    disk::mkdir(&dir)?;
    disk::replace(&path, &serde_json::to_vec(&record)?)
}

fn state_lock(state: Option<&Path>, open: bool) -> Result<(Option<fs::File>, bool)> {
    let Some(state) = state else {
        return Ok((None, false));
    };
    if open && let Err(error) = disk::mkdir(state) {
        return if read_only(&error) {
            Ok((None, false))
        } else {
            Err(error)
        };
    }
    if !state.is_dir() {
        return Ok((None, false));
    }
    match disk::lock(state) {
        Ok(lock) => Ok((Some(lock), open)),
        Err(error) if read_only(&error) => Ok((None, false)),
        Err(error) => Err(error),
    }
}

fn receipt(request: &Request, name: &str, project_root: &str, baseline: Baseline) -> Result<Receipt> {
    let attempt_id = match request.attempt_id.clone() {
        Some(id) => id,
        None => {
            let digest =
                InputDigest::hash(&serde_json::to_vec(&(project_root, &baseline.input_sha256))?);
            format!("{}-{}", request.mode.task_class(), &digest.as_str()[..24]).parse()?
        }
    };
    let receipt_line = format!(
        "[Scalens v3.2 · {}]",
        baseline.receipt_fields(&attempt_id, " · ", "")
    );
    Ok(Receipt {
        version: 1,
        mode: request.mode,
        project: name.into(),
        attempt_id,
        attempt_opened: false,
        admission: request
            .model
            .as_deref()
            .map(|model| kickoff::admission(model, request.effort.as_deref())),
        baseline,
        receipt_line,
        close_command: None,
        stage0_directive: kickoff::DIRECTIVE,
    })
}

pub(super) fn execute(request: &Request, state: Option<&Path>) -> Result<Receipt> {
    let (_lock, can_open) = state_lock(state, request.open_attempt)?;
    execute_locked(request, state, can_open)
}

pub(super) fn project_name(project: &Path) -> Result<String> {
    project
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| "expected a named UTF-8 project".into())
}

// The hook already holds the state lock across deduplication, kickoff and marker publication.
pub(super) fn execute_locked(
    request: &Request,
    state: Option<&Path>,
    can_open: bool,
) -> Result<Receipt> {
    let project = fs::canonicalize(&request.project)?;
    let name = project_name(&project)?;
    let project_root = project.to_str().ok_or("expected UTF-8 project path")?;
    if request
        .model
        .as_deref()
        .is_some_and(|model| model.trim().is_empty())
    {
        return Err("empty --model".into());
    }
    let baseline = baseline(&project, &name, state)?;
    let mut receipt = receipt(request, &name, project_root, baseline)?;
    if let Some(state) = state
        && can_open
    {
        match open_record(state, project_root, request, &receipt) {
            Ok(()) => {
                receipt.attempt_opened = true;
                receipt.close_command = Some(close_command(
                    state,
                    &receipt.attempt_id,
                    request.coordinator.as_deref(),
                ));
            }
            Err(error) if read_only(&error) => (),
            Err(error) => return Err(error),
        }
    }
    Ok(receipt)
}

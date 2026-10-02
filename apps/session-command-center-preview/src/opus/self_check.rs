//! Controller-run self-check (`scalens.self-check.v1`), stage 1.
//!
//! A prepared packet may freeze a small Cargo recipe in
//! `execution_binding.self_check`. After a turn's output passed every
//! post-output check, the controller runs that recipe in the retained worktree
//! under `sandbox-exec`: no network, writes only to the worktree, the
//! recognized retained-worktree target (or a fresh invocation target), scratch and each step's short
//! `HOME`, and no reads of protected or credential paths. The model never
//! chooses or runs the recipe and gets no Bash through it.
//!
//! The result is mechanical evidence beside the delivery. A failed step never
//! turns the delivery into an error, and `passed` only means the recipe built
//! and its tests passed; it is never acceptance. Stage 1 parses
//! `correction: "auto_once"`, but preparation refuses it: the automatic
//! mechanical correction turn is a later stage.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::claude;
use super::error::BridgeError;
use super::policy::literal_relative_path;
use super::process;
use super::workplace;

pub const CONTRACT: &str = "scalens.self-check.v1";
/// The only launcher. Without it the recipe never runs.
pub const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
pub const MAX_STEPS: usize = 4;
pub const MAX_STEP_TIMEOUT_SECONDS: u64 = 900;
pub const MAX_STEP_OUTPUT_BYTES: u64 = 1024 * 1024;
/// The inline tail of one step's output; the full output stays in its log.
pub const OUTPUT_TAIL_BYTES: usize = 16 * 1024;
const MAX_STEP_ARGS: usize = 32;
const MAX_ARG_CHARS: usize = 200;
const MAX_STEP_ID_CHARS: usize = 40;
const SELF_CHECK_FIELDS: &[&str] = &["schema_version", "steps", "correction"];
const STEP_FIELDS: &[&str] = &[
    "id",
    "subcommand",
    "args",
    "working_directory",
    "timeout_seconds",
    "output_limit_bytes",
];
/// Options the controller owns, or that would select another program,
/// manifest, target directory or configuration than the frozen recipe.
const OWNED_LONG_OPTIONS: &[&str] = &[
    "locked",
    "offline",
    "frozen",
    "check",
    "config",
    "target-dir",
    "manifest-path",
    "codegen",
];
/// `-Z` and `-C` select unstable configuration or codegen, including another
/// linker. They are refused anywhere in a short-option cluster.
const OWNED_SHORT_OPTIONS: &[char] = &['Z', 'C'];
/// Chosen, revisable bounds of the sandbox probe before the first step.
const SANDBOX_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
const SANDBOX_PROBE_OUTPUT_LIMIT_BYTES: usize = 64 * 1024;
const SANDBOX_PROBE_PROGRAM: &str = "/usr/bin/true";
/// Per-user macOS temporary and cache directories. The linker toolchain
/// writes there regardless of `TMPDIR`.
const DARWIN_USER_DIRECTORIES: &str = "/private/var/folders";
/// Longest absolute `HOME` a step gets. Bridge tests create the provider
/// scratch under `HOME`, and that scratch must stay within
/// [`claude::NATIVE_TMPDIR_BUDGET_BYTES`]; a home in the evidence tree is far
/// longer.
pub const STEP_HOME_MAX_BYTES: usize = 24;
/// Short step homes live directly under this root, resolved (`/private/tmp`
/// on macOS), with a short random name.
const STEP_HOME_ROOT: &str = "/tmp";
const STEP_HOME_PREFIX: &str = "sc";
const STEP_HOME_RANDOM_CHARS: usize = 4;
const NOTE: &str = "Worker-side mechanical evidence: the frozen recipe ran in the retained worktree under the controller's sandbox. passed means it built and its tests passed; it is not acceptance, and Root's own gate still decides.";

/// The Cargo subcommands a recipe may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoSubcommand {
    Fmt,
    Check,
    Clippy,
    Test,
}

impl CargoSubcommand {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fmt => "fmt",
            Self::Check => "check",
            Self::Clippy => "clippy",
            Self::Test => "test",
        }
    }

    /// The flags the controller adds: `fmt` only checks, and every other
    /// subcommand resolves the committed lock offline.
    pub const fn controller_flags(self) -> &'static [&'static str] {
        match self {
            Self::Fmt => &["--check"],
            Self::Check | Self::Clippy | Self::Test => &["--locked", "--offline"],
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "fmt" => Some(Self::Fmt),
            "check" => Some(Self::Check),
            "clippy" => Some(Self::Clippy),
            "test" => Some(Self::Test),
            _ => None,
        }
    }
}

/// What follows a failed recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Correction {
    None,
    /// One mechanical correction turn. Parsed, but refused at preparation
    /// until stage 2 implements it.
    AutoOnce,
}

impl Correction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AutoOnce => "auto_once",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "auto_once" => Some(Self::AutoOnce),
            _ => None,
        }
    }
}

/// One frozen recipe step. The program is always `cargo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfCheckStep {
    pub id: String,
    pub subcommand: CargoSubcommand,
    pub args: Vec<String>,
    /// Repository-relative, `.` for the worktree root.
    pub working_directory: String,
    pub timeout_seconds: u64,
    pub output_limit_bytes: u64,
}

impl SelfCheckStep {
    /// The logical command line: `cargo`, the subcommand, the controller's
    /// flags, then the frozen arguments. The sandbox launcher is not part of it.
    pub fn argv(&self) -> Vec<String> {
        ["cargo", self.subcommand.as_str()]
            .into_iter()
            .chain(self.subcommand.controller_flags().iter().copied())
            .map(str::to_owned)
            .chain(self.args.iter().cloned())
            .collect()
    }
}

/// The frozen recipe of one prepared delegation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfCheckSpec {
    pub steps: Vec<SelfCheckStep>,
    pub correction: Correction,
}

impl SelfCheckSpec {
    /// Strictly parse `execution_binding.self_check`.
    ///
    /// A working directory inside a protected read path is contradictory: the
    /// recipe could not read it.
    pub fn parse(value: &Value, protected_read_paths: &[String]) -> Result<Self, String> {
        let map = value.as_object().ok_or("must be an object")?;
        exact_fields(map, SELF_CHECK_FIELDS, "self_check")?;
        if map["schema_version"].as_u64() != Some(1) {
            return Err("schema_version must be the integer 1".to_owned());
        }
        let correction = map["correction"]
            .as_str()
            .and_then(Correction::parse)
            .ok_or("correction must be none or auto_once")?;
        let items = map["steps"]
            .as_array()
            .filter(|items| (1..=MAX_STEPS).contains(&items.len()))
            .ok_or_else(|| format!("steps must be a list of 1 to {MAX_STEPS} steps"))?;
        let mut steps = Vec::with_capacity(items.len());
        let mut ids = BTreeSet::new();
        for item in items {
            let step = parse_step(item, protected_read_paths)?;
            if !ids.insert(step.id.clone()) {
                return Err(format!("steps has a duplicate id {}", step.id));
            }
            steps.push(step);
        }
        Ok(Self { steps, correction })
    }

    /// The exact bound specification, for evidence.
    pub fn to_json(&self) -> Value {
        json!({
            "schema_version": 1,
            "steps": self.steps.iter().map(|step| json!({
                "id": step.id,
                "subcommand": step.subcommand.as_str(),
                "args": step.args,
                "working_directory": step.working_directory,
                "timeout_seconds": step.timeout_seconds,
                "output_limit_bytes": step.output_limit_bytes,
            })).collect::<Vec<_>>(),
            "correction": self.correction.as_str(),
        })
    }

    /// The recipe as one prompt line.
    pub fn describe(&self) -> String {
        self.steps
            .iter()
            .map(|step| format!("{} (in {})", step.argv().join(" "), step.working_directory))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn exact_fields(map: &Map<String, Value>, fields: &[&str], name: &str) -> Result<(), String> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    if actual != fields.iter().copied().collect::<BTreeSet<_>>() {
        return Err(format!(
            "{name} must have exactly the fields {}",
            fields.join(", ")
        ));
    }
    Ok(())
}

fn parse_step(value: &Value, protected_read_paths: &[String]) -> Result<SelfCheckStep, String> {
    let map = value.as_object().ok_or("steps entries must be objects")?;
    exact_fields(map, STEP_FIELDS, "each step")?;
    let id = map["id"]
        .as_str()
        .filter(|id| valid_step_id(id))
        .ok_or_else(|| {
            format!(
                "step id must be 1 to {MAX_STEP_ID_CHARS} lowercase ASCII letters, digits or hyphens, starting with a letter or digit"
            )
        })?
        .to_owned();
    let subcommand = map["subcommand"]
        .as_str()
        .and_then(CargoSubcommand::parse)
        .ok_or_else(|| format!("step {id} subcommand must be fmt, check, clippy or test"))?;
    let args = parse_args(&map["args"], &id)?;
    let working_directory = map["working_directory"]
        .as_str()
        .filter(|path| *path == "." || literal_relative_path(path))
        .ok_or_else(|| format!("step {id} working_directory must be . or a literal relative path"))?
        .to_owned();
    if working_directory != "."
        && let Some(protected) = protected_read_paths
            .iter()
            .find(|protected| Path::new(&working_directory).starts_with(protected))
    {
        return Err(format!(
            "step {id} working_directory {working_directory} is inside protected read path {protected}"
        ));
    }
    let timeout_seconds = map["timeout_seconds"]
        .as_u64()
        .filter(|value| (1..=MAX_STEP_TIMEOUT_SECONDS).contains(value))
        .ok_or_else(|| {
            format!(
                "step {id} timeout_seconds must be an integer from 1 to {MAX_STEP_TIMEOUT_SECONDS}"
            )
        })?;
    let output_limit_bytes = map["output_limit_bytes"]
        .as_u64()
        .filter(|value| (1..=MAX_STEP_OUTPUT_BYTES).contains(value))
        .ok_or_else(|| {
            format!(
                "step {id} output_limit_bytes must be an integer from 1 to {MAX_STEP_OUTPUT_BYTES}"
            )
        })?;
    Ok(SelfCheckStep {
        id,
        subcommand,
        args,
        working_directory,
        timeout_seconds,
        output_limit_bytes,
    })
}

fn valid_step_id(id: &str) -> bool {
    (1..=MAX_STEP_ID_CHARS).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn parse_args(value: &Value, id: &str) -> Result<Vec<String>, String> {
    let items = value
        .as_array()
        .filter(|items| items.len() <= MAX_STEP_ARGS)
        .ok_or_else(|| {
            format!("step {id} args must be a list of at most {MAX_STEP_ARGS} strings")
        })?;
    let mut args = Vec::with_capacity(items.len());
    for item in items {
        let arg = item
            .as_str()
            .filter(|arg| {
                (1..=MAX_ARG_CHARS).contains(&arg.chars().count())
                    && !arg.chars().any(char::is_control)
            })
            .ok_or_else(|| {
                format!("step {id} args entries must be 1 to {MAX_ARG_CHARS} characters without control characters")
            })?;
        if owned_option(arg) {
            return Err(format!(
                "step {id} argument {arg} is owned by the controller or selects another program, manifest, target or configuration"
            ));
        }
        args.push(arg.to_owned());
    }
    Ok(args)
}

fn owned_option(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        return OWNED_LONG_OPTIONS.iter().any(|owned| {
            long.strip_prefix(owned)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
        });
    }
    arg.strip_prefix('-')
        .is_some_and(|short| short.chars().any(|c| OWNED_SHORT_OPTIONS.contains(&c)))
}

/// The `sandbox-exec` profile of one recipe.
///
/// Everything is allowed except any network operation, any write outside
/// `writable`, the per-user macOS temporary directories and `/dev/null`, and
/// any read or write under `denied`. Later rules win, so the order below is
/// the policy, and an empty `denied` emits no rule at all: an unfiltered deny
/// would refuse every read. Every path must be absolute and representable as
/// a literal string; a quote, a backslash or a control character is refused
/// rather than escaped.
pub fn sandbox_profile(writable: &[PathBuf], denied: &[PathBuf]) -> Result<String, String> {
    let mut allowed = writable
        .iter()
        .map(|path| sbpl_string(path).map(|path| format!("(subpath {path})")))
        .collect::<Result<Vec<_>, _>>()?;
    allowed.push(format!("(subpath \"{DARWIN_USER_DIRECTORIES}\")"));
    allowed.push("(literal \"/dev/null\")".to_owned());
    let mut rules = vec![
        "(version 1)".to_owned(),
        "(allow default)".to_owned(),
        "(deny network*)".to_owned(),
        "(deny file-write*)".to_owned(),
        sbpl_rule("allow file-write*", &allowed),
    ];
    if !denied.is_empty() {
        let denied = denied
            .iter()
            .map(|path| sbpl_string(path).map(|path| format!("(subpath {path})")))
            .collect::<Result<Vec<_>, _>>()?;
        rules.push(sbpl_rule("deny file-read* file-write*", &denied));
    }
    Ok(rules.join("\n") + "\n")
}

fn sbpl_rule(head: &str, filters: &[String]) -> String {
    let filters = filters
        .iter()
        .map(|filter| format!("\n    {filter}"))
        .collect::<String>();
    format!("({head}{filters})")
}

fn sbpl_string(path: &Path) -> Result<String, String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("sandbox path {} is not UTF-8", path.display()))?;
    if !path.is_absolute() {
        return Err(format!("sandbox path {text:?} is not absolute"));
    }
    if text
        .chars()
        .any(|c| c == '"' || c == '\\' || c.is_control())
    {
        return Err(format!(
            "sandbox path {text:?} contains a quote, backslash or control character"
        ));
    }
    Ok(format!("\"{text}\""))
}

/// The environment of one step: the sanitized probe environment with a
/// minimal `PATH`, the step's short `HOME`, `TMPDIR` in the step scratch, the
/// controller-selected target directory and offline Cargo. `CARGO_HOME` and
/// `RUSTUP_HOME` keep pointing at the bridge's toolchain, which the sandbox
/// leaves read-only.
pub fn step_environment(
    base: &BTreeMap<String, String>,
    cargo: &Path,
    target: &Path,
    home: &Path,
    tmp: &Path,
) -> BTreeMap<String, String> {
    let mut environment = base.clone();
    let bridge_home = base.get("HOME").map(PathBuf::from);
    for (key, default) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        if environment.contains_key(key) {
            continue;
        }
        if let Some(directory) = bridge_home
            .as_ref()
            .map(|home| home.join(default))
            .filter(|directory| directory.is_dir())
        {
            environment.insert(key.to_owned(), directory.to_string_lossy().into_owned());
        }
    }
    let path = cargo
        .parent()
        .map(|directory| directory.to_string_lossy().into_owned())
        .into_iter()
        .chain(["/usr/bin".to_owned(), "/bin".to_owned()])
        .collect::<Vec<_>>()
        .join(":");
    for (key, value) in [
        ("PATH", path),
        ("HOME", home.to_string_lossy().into_owned()),
        ("TMPDIR", tmp.to_string_lossy().into_owned()),
        ("CARGO_TARGET_DIR", target.to_string_lossy().into_owned()),
        ("CARGO_NET_OFFLINE", "true".to_owned()),
        ("CARGO_TERM_COLOR", "never".to_owned()),
    ] {
        environment.insert(key.to_owned(), value);
    }
    environment
}

/// Where one recipe runs and what it must never read.
#[derive(Clone, Copy, Debug)]
pub struct Placement<'a> {
    pub state_dir: &'a Path,
    pub invocation_id: Uuid,
    /// The retained isolated worktree root.
    pub worktree: &'a Path,
    /// Resolved protected read paths of the bound workplace.
    pub read_denied_paths: &'a [String],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    NotRun,
}

impl Status {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::NotRun => "not_run",
        }
    }
}

#[derive(Clone, Debug)]
struct StepReport {
    id: String,
    argv: Vec<String>,
    working_directory: String,
    status: Status,
    failure: Option<&'static str>,
    exit_code: Option<i32>,
    duration_ms: Option<u64>,
    truncated: bool,
    output_bytes: Option<usize>,
    output_tail: Option<String>,
    evidence_path: Option<String>,
}

impl StepReport {
    fn not_run(step: &SelfCheckStep) -> Self {
        Self {
            id: step.id.clone(),
            argv: step.argv(),
            working_directory: step.working_directory.clone(),
            status: Status::NotRun,
            failure: None,
            exit_code: None,
            duration_ms: None,
            truncated: false,
            output_bytes: None,
            output_tail: None,
            evidence_path: None,
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "status": self.status.as_str(),
            "failure": self.failure,
            "argv": self.argv,
            "working_directory": self.working_directory,
            "exit_code": self.exit_code,
            "duration_ms": self.duration_ms,
            "truncated": self.truncated,
            "output_bytes": self.output_bytes,
            "output_tail": self.output_tail,
            "evidence_path": self.evidence_path,
        })
    }
}

/// The observed result of one bound recipe.
#[derive(Clone, Debug)]
pub struct Report {
    status: Status,
    reason: Option<&'static str>,
    detail: Option<String>,
    failed_step: Option<String>,
    correction: Correction,
    steps: Vec<StepReport>,
    evidence_dir: Option<String>,
    profile_path: Option<String>,
    worktree_unchanged: Option<bool>,
    worktree_diff_sha256_after: Option<String>,
    cleanup_error: Option<String>,
}

impl Report {
    fn pending(spec: &SelfCheckSpec) -> Self {
        Self {
            status: Status::NotRun,
            reason: None,
            detail: None,
            failed_step: None,
            correction: spec.correction,
            steps: spec.steps.iter().map(StepReport::not_run).collect(),
            evidence_dir: None,
            profile_path: None,
            worktree_unchanged: None,
            worktree_diff_sha256_after: None,
            cleanup_error: None,
        }
    }

    /// A recipe that did not run at all, with its reason.
    pub fn not_run(spec: &SelfCheckSpec, reason: &'static str, detail: impl Into<String>) -> Self {
        let mut report = Self::pending(spec);
        report.reason = Some(reason);
        report.detail = Some(detail.into());
        report
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// Whether any step was launched, so the worktree may have changed.
    pub fn ran_any_step(&self) -> bool {
        self.steps.iter().any(|step| step.status != Status::NotRun)
    }

    /// The first cause stays: a later failure never replaces an earlier one.
    fn fail(&mut self, reason: &'static str, step: Option<&str>, detail: String) {
        if self.status == Status::Failed {
            return;
        }
        self.status = Status::Failed;
        self.reason = Some(reason);
        self.failed_step = step.map(str::to_owned);
        self.detail = Some(detail);
    }

    /// Compare the worktree diff after the recipe with the delivered diff. A
    /// recipe that changed the delivered tree no longer checked it.
    pub fn observe_worktree(&mut self, before: &str, after: Result<String, BridgeError>) {
        match after {
            Ok(after) if after == before => self.worktree_unchanged = Some(true),
            Ok(after) => {
                self.worktree_unchanged = Some(false);
                self.worktree_diff_sha256_after = Some(after);
                self.fail(
                    "recipe_changed_worktree",
                    None,
                    "The recipe changed the retained worktree, so the reported diff is not the tree it checked.".to_owned(),
                );
            }
            Err(error) => self.fail(
                "worktree_reinspection_failed",
                None,
                format!(
                    "The worktree could not be inspected after the recipe: {}: {}",
                    error.code, error.message
                ),
            ),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "schema_version": 1,
            "contract": CONTRACT,
            "status": self.status.as_str(),
            "reason": self.reason,
            "detail": self.detail,
            "failed_step": self.failed_step,
            "correction": self.correction.as_str(),
            "mechanical_correction_turns": 0,
            "sandbox": {
                "launcher": SANDBOX_EXEC,
                "network": "denied",
                "profile_path": self.profile_path,
            },
            "evidence_dir": self.evidence_dir,
            "steps": self.steps.iter().map(StepReport::to_json).collect::<Vec<_>>(),
            "worktree_unchanged": self.worktree_unchanged,
            "worktree_diff_sha256_after": self.worktree_diff_sha256_after,
            "cleanup_error": self.cleanup_error,
            "note": NOTE,
        })
    }
}

/// Run the recipe in the retained worktree, in order, stopping at the first
/// failed step. Every outcome, including a recipe that could not start, is a
/// report and never an error.
pub fn run(
    spec: &SelfCheckSpec,
    placement: &Placement<'_>,
    environment: &BTreeMap<String, String>,
) -> Report {
    run_with_launcher(Path::new(SANDBOX_EXEC), spec, placement, environment)
}

fn run_with_launcher(
    launcher: &Path,
    spec: &SelfCheckSpec,
    placement: &Placement<'_>,
    environment: &BTreeMap<String, String>,
) -> Report {
    if !launcher.is_file() {
        return Report::not_run(
            spec,
            "sandbox_unavailable",
            format!(
                "{} is absent; the recipe never runs unsandboxed.",
                launcher.display()
            ),
        );
    }
    let Some(cargo) = workplace::find_executable("cargo", environment) else {
        return Report::not_run(
            spec,
            "cargo_unavailable",
            "cargo is not on the bridge PATH.",
        );
    };
    let worktree = match placement.worktree.canonicalize() {
        Ok(worktree) => worktree,
        Err(cause) => {
            return Report::not_run(
                spec,
                "worktree_unavailable",
                format!(
                    "The retained worktree {} cannot be resolved: {cause}",
                    placement.worktree.display()
                ),
            );
        }
    };
    let layout = match Layout::create(
        placement.state_dir,
        placement.invocation_id,
        &spec.steps,
        &worktree,
        placement.read_denied_paths,
    ) {
        Ok(layout) => layout,
        Err(cause) => return Report::not_run(spec, "evidence_unavailable", cause),
    };
    let mut report = Report::pending(spec);
    report.evidence_dir = Some(layout.root.to_string_lossy().into_owned());
    run_steps(
        launcher,
        &cargo,
        spec,
        placement,
        environment,
        &worktree,
        &layout,
        &mut report,
    );
    if let Err(cause) = layout.cleanup() {
        report.cleanup_error = Some(cause);
    }
    report
}

#[allow(clippy::too_many_arguments)]
fn run_steps(
    launcher: &Path,
    cargo: &Path,
    spec: &SelfCheckSpec,
    placement: &Placement<'_>,
    environment: &BTreeMap<String, String>,
    worktree: &Path,
    layout: &Layout,
    report: &mut Report,
) {
    let denied = placement
        .read_denied_paths
        .iter()
        .cloned()
        .chain(claude::credential_paths())
        .map(PathBuf::from)
        .map(|path| path.canonicalize().unwrap_or(path))
        .collect::<Vec<_>>();
    let writable = [
        worktree.to_path_buf(),
        layout.target.clone(),
        layout.scratch.clone(),
    ]
    .into_iter()
    .chain(
        layout
            .homes
            .iter()
            .map(|(_, home)| home.path().to_path_buf()),
    )
    .collect::<Vec<_>>();
    let profile = match sandbox_profile(&writable, &denied) {
        Ok(profile) => profile,
        Err(cause) => {
            report.reason = Some("sandbox_profile_invalid");
            report.detail = Some(cause);
            return;
        }
    };
    let profile_path = layout.root.join("sandbox.sb");
    if let Err(cause) = write_private(&profile_path, profile.as_bytes()) {
        report.reason = Some("evidence_unavailable");
        report.detail = Some(format!("The sandbox profile cannot be recorded: {cause}"));
        return;
    }
    report.profile_path = Some(profile_path.to_string_lossy().into_owned());
    if let Err(cause) = probe_sandbox(launcher, &profile, worktree, environment) {
        report.reason = Some("sandbox_unavailable");
        report.detail = Some(cause);
        return;
    }
    for (index, step) in spec.steps.iter().enumerate() {
        let (outcome, evidence_error) = run_step(
            launcher,
            cargo,
            &profile,
            step,
            worktree,
            layout,
            environment,
        );
        let failure = outcome.failure;
        let exit_code = outcome.exit_code;
        report.steps[index] = outcome;
        if let Some(failure) = failure {
            let (reason, detail) = match failure {
                "exit_status" => (
                    "step_failed",
                    format!(
                        "Step {} exited with {}.",
                        step.id,
                        exit_code
                            .map_or_else(|| "no exit code".to_owned(), |code| code.to_string())
                    ),
                ),
                "timeout" => (
                    "step_timeout",
                    format!(
                        "Step {} did not finish within {} seconds.",
                        step.id, step.timeout_seconds
                    ),
                ),
                "output_limit" => (
                    "step_output_limit",
                    format!(
                        "Step {} exceeded its {} byte output limit.",
                        step.id, step.output_limit_bytes
                    ),
                ),
                "working_directory_unavailable" => (
                    "working_directory_unavailable",
                    format!(
                        "Step {} working directory {} is not a plain directory inside the worktree.",
                        step.id, step.working_directory
                    ),
                ),
                _ => (
                    "step_runner_failed",
                    format!("Step {} could not be run to completion.", step.id),
                ),
            };
            report.fail(reason, Some(&step.id), detail);
            return;
        }
        if let Some(cause) = evidence_error {
            report.fail(
                "evidence_unrecorded",
                Some(&step.id),
                format!(
                    "The full output of step {} cannot be recorded: {cause}",
                    step.id
                ),
            );
            return;
        }
    }
    report.status = Status::Passed;
}

/// Apply the profile to a trivial program first, so a launcher that cannot
/// sandbox here is `sandbox_unavailable` instead of a failure of the code.
fn probe_sandbox(
    launcher: &Path,
    profile: &str,
    worktree: &Path,
    environment: &BTreeMap<String, String>,
) -> Result<(), String> {
    let args = ["-p", profile, SANDBOX_PROBE_PROGRAM].map(str::to_owned);
    let run = process::run_bounded_process_retaining(
        launcher,
        &args,
        worktree,
        SANDBOX_PROBE_TIMEOUT,
        environment,
        SANDBOX_PROBE_OUTPUT_LIMIT_BYTES,
    );
    match (run.failure, run.result.exit_code) {
        (None, Some(0)) => Ok(()),
        (Some(error), _) => Err(format!(
            "The sandbox probe did not complete: {}: {}",
            error.code, error.message
        )),
        (None, exit_code) => Err(format!(
            "{} could not apply the profile (exit {exit_code:?}): {}",
            launcher.display(),
            run.result
                .stderr
                .trim()
                .chars()
                .take(2_000)
                .collect::<String>()
        )),
    }
}

/// One step. The report and, separately, a failure to record its full output.
fn run_step(
    launcher: &Path,
    cargo: &Path,
    profile: &str,
    step: &SelfCheckStep,
    worktree: &Path,
    layout: &Layout,
    environment: &BTreeMap<String, String>,
) -> (StepReport, Option<String>) {
    let mut report = StepReport::not_run(step);
    let prepared = step_directory(worktree, &step.working_directory).and_then(|directory| {
        layout
            .step_scratch(&step.id)
            .map(|(home, tmp)| (directory, home, tmp))
    });
    let (directory, home, tmp) = match prepared {
        Ok(prepared) => prepared,
        Err(cause) => {
            report.status = Status::Failed;
            report.failure = Some("working_directory_unavailable");
            report.output_tail = Some(cause);
            return (report, None);
        }
    };
    let environment = step_environment(environment, cargo, &layout.target, &home, &tmp);
    let args = ["-p".to_owned(), profile.to_owned()]
        .into_iter()
        .chain([cargo.to_string_lossy().into_owned()])
        .chain(step.argv().into_iter().skip(1))
        .collect::<Vec<_>>();
    let started = Instant::now();
    let run = process::run_bounded_process_retaining(
        launcher,
        &args,
        &directory,
        Duration::from_secs(step.timeout_seconds),
        &environment,
        usize::try_from(step.output_limit_bytes).unwrap_or(usize::MAX),
    );
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let failure = match run.failure.as_ref().map(|error| error.code.as_str()) {
        None if run.result.exit_code == Some(0) => None,
        None => Some("exit_status"),
        Some("claude_timeout") => Some("timeout"),
        Some("claude_output_too_large") => Some("output_limit"),
        Some(_) => Some("runner_failed"),
    };
    let mut body = format!(
        "--- stdout ---\n{}\n--- stderr ---\n{}",
        run.result.stdout, run.result.stderr
    );
    // The runner's own codes and messages name its first use, so the cause is
    // stated here in terms of this step's bounds.
    if let Some(error) = &run.failure {
        let cause = match failure {
            Some("timeout") => format!(
                "the step did not finish within {} seconds; its process group was killed",
                step.timeout_seconds
            ),
            Some("output_limit") => format!(
                "the step exceeded its {} byte output limit; its process group was killed",
                step.output_limit_bytes
            ),
            _ => error.message.clone(),
        };
        body.push_str(&format!(
            "\n--- controller ---\n{} ({}): {cause}\n",
            failure.unwrap_or("runner_failed"),
            error.code
        ));
    }
    let header = format!(
        "# {CONTRACT} step {}\n# argv: {}\n# working_directory: {}\n# exit_code: {:?}\n# failure: {}\n# duration_ms: {duration_ms}\n",
        step.id,
        step.argv().join(" "),
        step.working_directory,
        run.result.exit_code,
        failure.unwrap_or("none"),
    );
    let log = layout.root.join(format!("{}.log", step.id));
    let evidence_error = match write_private(&log, format!("{header}{body}").as_bytes()) {
        Ok(()) => {
            report.evidence_path = Some(log.to_string_lossy().into_owned());
            None
        }
        Err(cause) => Some(cause),
    };
    report.status = if failure.is_some() {
        Status::Failed
    } else {
        Status::Passed
    };
    report.failure = failure;
    report.exit_code = run.result.exit_code;
    report.duration_ms = Some(duration_ms);
    report.truncated = failure == Some("output_limit");
    report.output_bytes = Some(run.result.stdout.len() + run.result.stderr.len());
    report.output_tail = Some(tail(&body, OUTPUT_TAIL_BYTES).to_owned());
    (report, evidence_error)
}

/// A plain directory inside the worktree: no symlink component, no escape.
fn step_directory(worktree: &Path, relative: &str) -> Result<PathBuf, String> {
    let candidate = if relative == "." {
        worktree.to_path_buf()
    } else {
        worktree.join(relative)
    };
    let resolved = candidate
        .canonicalize()
        .map_err(|cause| format!("The working directory {relative} cannot be resolved: {cause}"))?;
    if resolved != candidate || !resolved.is_dir() {
        return Err(format!(
            "The working directory {relative} is not a plain directory inside the worktree."
        ));
    }
    Ok(resolved)
}

/// At most the last `limit` bytes of `text`, starting on a character boundary.
fn tail(text: &str, limit: usize) -> &str {
    let mut start = text.len().saturating_sub(limit);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// `STATE/self-check/<invocation>/`: the private evidence of one recipe run.
/// Evidence and scratch are per invocation. Only a controller-owned target of
/// a recognized bridge worktree may be reused, under its stable build lease.
struct Layout {
    root: PathBuf,
    target: PathBuf,
    scratch: PathBuf,
    /// One fresh short `HOME` per step ID, outside the evidence tree.
    homes: Vec<(String, tempfile::TempDir)>,
    cache: Option<crate::storage::SelfCheckCache>,
}

impl Layout {
    fn create(
        state_dir: &Path,
        invocation_id: Uuid,
        steps: &[SelfCheckStep],
        worktree: &Path,
        read_denied_paths: &[String],
    ) -> Result<Self, String> {
        let unavailable =
            |cause: String| format!("The self-check evidence directory is unavailable: {cause}");
        // Created first, so any later refusal drops and removes them.
        let homes = steps
            .iter()
            .map(|step| step_home().map(|home| (step.id.clone(), home)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|cause| format!("The self-check step HOME is unavailable: {cause}"))?;
        let base = state_dir.join("self-check");
        fs::create_dir_all(&base).map_err(|cause| unavailable(cause.to_string()))?;
        let metadata =
            fs::symlink_metadata(&base).map_err(|cause| unavailable(cause.to_string()))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(unavailable(format!(
                "{} is not a plain directory",
                base.display()
            )));
        }
        fs::set_permissions(&base, fs::Permissions::from_mode(0o700))
            .map_err(|cause| unavailable(cause.to_string()))?;
        // An invocation that already has self-check evidence is refused, never
        // mixed with another run.
        let root = base.join(invocation_id.to_string());
        private_directory(&root).map_err(unavailable)?;
        let root = root
            .canonicalize()
            .map_err(|cause| unavailable(cause.to_string()))?;
        let managed_target = worktree.join("target");
        // Controller setup must not touch a protected path before the sandbox
        // runs. A protected descendant also prevents adoption of its parent.
        let protected = read_denied_paths
            .iter()
            .cloned()
            .chain(claude::credential_paths())
            .map(PathBuf::from)
            .map(|path| path.canonicalize().unwrap_or(path))
            .any(|path| managed_target.starts_with(&path) || path.starts_with(&managed_target));
        let cache = if protected {
            None
        } else {
            crate::storage::self_check_cache(state_dir, worktree)
        };
        let target = cache
            .as_ref()
            .map_or_else(|| root.join("target"), |cache| cache.target.clone());
        let scratch = root.join("scratch");
        if cache.is_none() {
            private_directory(&target).map_err(unavailable)?;
        }
        private_directory(&scratch).map_err(unavailable)?;
        Ok(Self {
            root,
            target,
            scratch,
            homes,
            cache,
        })
    }

    /// `HOME` and `TMPDIR` of one step.
    fn step_scratch(&self, id: &str) -> Result<(PathBuf, PathBuf), String> {
        let home = self
            .homes
            .iter()
            .find(|(step, _)| step == id)
            .map(|(_, home)| home.path().to_path_buf())
            .ok_or_else(|| format!("No HOME was prepared for step {id}."))?;
        let scratch = self.scratch.join(id);
        let tmp = scratch.join("tmp");
        private_directory(&scratch)?;
        private_directory(&tmp)?;
        Ok((home, tmp))
    }

    /// Scratch and step homes are never reused. The managed target remains for
    /// normal storage admission; ephemeral targets go with this invocation.
    fn cleanup(self) -> Result<(), String> {
        let homes = self.homes.iter().map(|(_, home)| home.path());
        for directory in self
            .cache
            .is_none()
            .then_some(self.target.as_path())
            .into_iter()
            .chain([self.scratch.as_path()])
            .chain(homes)
        {
            match fs::remove_dir_all(directory) {
                Ok(()) => {}
                Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
                Err(cause) => return Err(format!("{}: {cause}", directory.display())),
            }
        }
        Ok(())
    }
}

/// A fresh 0700 `HOME` for one step, at most [`STEP_HOME_MAX_BYTES`] long.
/// Its handle removes it if the recipe never reaches cleanup.
fn step_home() -> Result<tempfile::TempDir, String> {
    let root = Path::new(STEP_HOME_ROOT)
        .canonicalize()
        .map_err(|cause| format!("{STEP_HOME_ROOT}: {cause}"))?;
    let home = tempfile::Builder::new()
        .prefix(STEP_HOME_PREFIX)
        .rand_bytes(STEP_HOME_RANDOM_CHARS)
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(&root)
        .map_err(|cause| cause.to_string())?;
    if home.path().as_os_str().len() > STEP_HOME_MAX_BYTES {
        return Err(format!(
            "{} exceeds the {STEP_HOME_MAX_BYTES} byte step HOME budget",
            home.path().display()
        ));
    }
    Ok(home)
}

fn private_directory(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(|cause| format!("{}: {cause}", path.display()))
}

/// A new 0600 file, never following a symlink or replacing existing content.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .map_err(|cause| format!("{}: {cause}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: &str, subcommand: &str, args: Value) -> Value {
        json!({
            "id": id,
            "subcommand": subcommand,
            "args": args,
            "working_directory": ".",
            "timeout_seconds": 60,
            "output_limit_bytes": 65536,
        })
    }

    fn recipe(steps: Vec<Value>, correction: &str) -> Value {
        json!({ "schema_version": 1, "steps": steps, "correction": correction })
    }

    #[test]
    fn a_frozen_recipe_parses_and_adds_only_the_controller_flags() {
        let spec = SelfCheckSpec::parse(
            &recipe(
                vec![
                    step("fmt", "fmt", json!([])),
                    step(
                        "clippy",
                        "clippy",
                        json!(["--all-targets", "--", "-D", "warnings"]),
                    ),
                    step("test", "test", json!(["--lib"])),
                ],
                "none",
            ),
            &[],
        )
        .expect("valid recipe");
        assert_eq!(spec.correction, Correction::None);
        assert_eq!(spec.steps[0].argv(), ["cargo", "fmt", "--check"]);
        assert_eq!(
            spec.steps[1].argv(),
            [
                "cargo",
                "clippy",
                "--locked",
                "--offline",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );
        assert_eq!(
            spec.steps[2].argv(),
            ["cargo", "test", "--locked", "--offline", "--lib"]
        );
        assert_eq!(
            SelfCheckSpec::parse(&spec.to_json(), &[]).expect("round trip"),
            spec
        );
    }

    #[test]
    fn contradictions_and_unknown_shapes_are_refused() {
        let refused =
            |value: Value| SelfCheckSpec::parse(&value, &["gate".to_owned()]).unwrap_err();
        assert!(refused(Value::Null).contains("object"));
        let mut extra = recipe(vec![step("a", "check", json!([]))], "none");
        extra["program"] = json!("bash");
        assert!(refused(extra).contains("exactly the fields"));
        let mut program = step("a", "check", json!([]));
        program["program"] = json!("bash");
        assert!(refused(recipe(vec![program], "none")).contains("exactly the fields"));
        assert!(refused(recipe(vec![step("a", "run", json!([]))], "none")).contains("subcommand"));
        assert!(refused(recipe(vec![], "none")).contains("1 to 4"));
        assert!(
            refused(recipe(
                (0..5)
                    .map(|index| step(&format!("s{index}"), "check", json!([])))
                    .collect(),
                "none"
            ))
            .contains("1 to 4")
        );
        assert!(
            refused(recipe(
                vec![step("a", "check", json!([])), step("a", "test", json!([]))],
                "none"
            ))
            .contains("duplicate")
        );
        assert!(
            refused(recipe(vec![step("a", "check", json!([]))], "twice")).contains("correction")
        );
        for arg in [
            "--locked",
            "--offline",
            "--frozen",
            "--config=build.rustc-wrapper=\"/bin/sh\"",
            "--config",
            "--target-dir=/tmp/elsewhere",
            "--manifest-path",
            "-Zunstable-options",
            "-Clinker=/bin/sh",
            "-qC",
            "--codegen",
        ] {
            assert!(
                refused(recipe(vec![step("a", "clippy", json!([arg]))], "none"))
                    .contains("owned by the controller"),
                "{arg}"
            );
        }
        let mut slow = step("a", "test", json!([]));
        slow["timeout_seconds"] = json!(901);
        assert!(refused(recipe(vec![slow], "none")).contains("timeout_seconds"));
        let mut loud = step("a", "test", json!([]));
        loud["output_limit_bytes"] = json!(MAX_STEP_OUTPUT_BYTES + 1);
        assert!(refused(recipe(vec![loud], "none")).contains("output_limit_bytes"));
        let mut hidden = step("a", "test", json!([]));
        hidden["working_directory"] = json!("gate/crate");
        assert!(refused(recipe(vec![hidden], "none")).contains("protected read path"));
        let mut escaping = step("a", "test", json!([]));
        escaping["working_directory"] = json!("../outside");
        assert!(refused(recipe(vec![escaping], "none")).contains("working_directory"));
        assert!(refused(recipe(vec![step("../log", "test", json!([]))], "none")).contains("id"));
    }

    #[test]
    fn auto_once_is_parsed_for_the_later_stage() {
        let spec = SelfCheckSpec::parse(
            &recipe(vec![step("a", "check", json!([]))], "auto_once"),
            &[],
        )
        .expect("auto_once parses");
        assert_eq!(spec.correction, Correction::AutoOnce);
    }

    #[test]
    fn the_profile_denies_network_and_writes_outside_its_quoted_paths() {
        let profile = sandbox_profile(
            &[
                PathBuf::from("/state/worktrees/a b"),
                PathBuf::from("/state/self-check/i/target"),
                PathBuf::from("/state/self-check/i/scratch"),
            ],
            &[
                PathBuf::from("/state/worktrees/a b/gate/private.rs"),
                PathBuf::from("/Users/u/.ssh"),
            ],
        )
        .expect("profile");
        assert_eq!(
            profile,
            "(version 1)\n\
             (allow default)\n\
             (deny network*)\n\
             (deny file-write*)\n\
             (allow file-write*\n    \
             (subpath \"/state/worktrees/a b\")\n    \
             (subpath \"/state/self-check/i/target\")\n    \
             (subpath \"/state/self-check/i/scratch\")\n    \
             (subpath \"/private/var/folders\")\n    \
             (literal \"/dev/null\"))\n\
             (deny file-read* file-write*\n    \
             (subpath \"/state/worktrees/a b/gate/private.rs\")\n    \
             (subpath \"/Users/u/.ssh\"))\n"
        );
    }

    #[test]
    fn an_empty_deny_list_emits_no_unfiltered_deny() {
        let profile = sandbox_profile(&[PathBuf::from("/w")], &[]).expect("profile");
        assert!(!profile.contains("file-read"), "{profile}");
        assert!(profile.ends_with("(literal \"/dev/null\"))\n"), "{profile}");
    }

    #[test]
    fn unrepresentable_sandbox_paths_are_refused_not_escaped() {
        for path in ["/w/a\"b", "/w/a\nb", "/w/a\\b", "relative/path", "/w/\u{7}"] {
            assert!(
                sandbox_profile(&[PathBuf::from(path)], &[]).is_err(),
                "{path:?} was accepted as writable"
            );
            assert!(
                sandbox_profile(&[PathBuf::from("/w")], &[PathBuf::from(path)]).is_err(),
                "{path:?} was accepted as denied"
            );
        }
    }

    #[test]
    fn the_step_environment_is_minimal_offline_and_keeps_the_toolchain() {
        let toolchain = tempfile::tempdir().expect("home");
        fs::create_dir(toolchain.path().join(".cargo")).expect("cargo home");
        let base = BTreeMap::from([
            (
                "HOME".to_owned(),
                toolchain.path().to_string_lossy().into_owned(),
            ),
            (
                "PATH".to_owned(),
                "/opt/tools/bin:/usr/local/bin:/usr/bin".to_owned(),
            ),
            ("TMPDIR".to_owned(), "/private/var/folders/x/T".to_owned()),
            ("CARGO_CACHE_RUSTC_INFO".to_owned(), "0".to_owned()),
        ]);
        let environment = step_environment(
            &base,
            Path::new("/opt/tools/bin/cargo"),
            Path::new("/state/self-check/i/target"),
            Path::new("/private/tmp/scAb12"),
            Path::new("/state/self-check/i/scratch/check/tmp"),
        );
        assert_eq!(environment["PATH"], "/opt/tools/bin:/usr/bin:/bin");
        assert_eq!(environment["HOME"], "/private/tmp/scAb12");
        assert_eq!(
            environment["TMPDIR"],
            "/state/self-check/i/scratch/check/tmp"
        );
        assert_eq!(
            environment["CARGO_TARGET_DIR"],
            "/state/self-check/i/target"
        );
        assert_eq!(environment["CARGO_NET_OFFLINE"], "true");
        assert_eq!(environment["CARGO_CACHE_RUSTC_INFO"], "0");
        assert_eq!(
            environment["CARGO_HOME"],
            toolchain.path().join(".cargo").to_string_lossy()
        );
        assert!(
            !environment.contains_key("RUSTUP_HOME"),
            "an absent toolchain directory was invented"
        );
        let explicit = step_environment(
            &BTreeMap::from([("CARGO_HOME".to_owned(), "/toolchain/cargo".to_owned())]),
            Path::new("/opt/tools/bin/cargo"),
            Path::new("/t"),
            Path::new("/h"),
            Path::new("/h/tmp"),
        );
        assert_eq!(explicit["CARGO_HOME"], "/toolchain/cargo");
    }

    #[test]
    fn the_tail_is_bounded_and_starts_on_a_character() {
        let text = format!("{}{}", "é".repeat(10), "x".repeat(5));
        let cut = tail(&text, 8);
        assert!(cut.len() <= 8);
        assert_eq!(cut, "éxxxxx");
        assert_eq!(tail("short", 16), "short");
    }

    /// The step mechanics without the sandbox. A test launcher stands in for
    /// `sandbox-exec`, which production never does because its launcher is
    /// fixed: it drops the profile arguments and runs the rest.
    const PASS_THROUGH: &str = "#!/bin/sh\nshift 2\nexec \"$@\"\n";

    struct Bench {
        _root: tempfile::TempDir,
        launcher: PathBuf,
        worktree: PathBuf,
        state: PathBuf,
    }

    /// A tiny locked crate with `library` as its source, and `launcher`.
    fn bench(launcher: &str, library: &str) -> Bench {
        let root = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
            .or_else(|_| tempfile::tempdir())
            .expect("tempdir");
        let launcher_path = root.path().join("launcher");
        fs::write(&launcher_path, launcher).expect("launcher");
        fs::set_permissions(&launcher_path, fs::Permissions::from_mode(0o700)).expect("mode");
        let worktree = root.path().join("worktree");
        fs::create_dir_all(worktree.join("src")).expect("crate");
        fs::write(
            worktree.join("Cargo.toml"),
            "[package]\nname = \"self-check-unit\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        fs::write(worktree.join("src/lib.rs"), library).expect("source");
        let locked =
            std::process::Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
                .args(["generate-lockfile", "--offline", "--manifest-path"])
                .arg(worktree.join("Cargo.toml"))
                .output()
                .expect("cargo generate-lockfile");
        assert!(locked.status.success(), "{locked:?}");
        let state = root.path().join("state");
        fs::create_dir(&state).expect("state");
        Bench {
            _root: root,
            launcher: launcher_path,
            worktree,
            state,
        }
    }

    fn run_bench(bench: &Bench, steps: Vec<Value>, invocation: Uuid) -> Value {
        let environment = workplace::probe_environment();
        assert!(
            workplace::find_executable("cargo", &environment).is_some(),
            "cargo must be on PATH for the self-check runner test"
        );
        let spec = SelfCheckSpec::parse(&recipe(steps, "none"), &[]).expect("recipe");
        run_with_launcher(
            &bench.launcher,
            &spec,
            &Placement {
                state_dir: &bench.state,
                invocation_id: invocation,
                worktree: &bench.worktree,
                read_denied_paths: &[],
            },
            &environment,
        )
        .to_json()
    }

    /// A real isolated Git worktree and its existing controller journal link.
    /// The ordinary Bench deliberately remains an arbitrary Placement and
    /// continues exercising the ephemeral fallback.
    fn managed_bench() -> Bench {
        let mut bench = bench(PASS_THROUGH, "pub fn answer() -> u32 { 42 }\n");
        let source = bench.worktree.clone();
        fs::write(source.join(".gitignore"), "target/\n").expect("ignore cache");
        for args in [
            vec!["init", "--quiet"],
            vec!["add", "."],
            vec![
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "--quiet",
                "-m",
                "fixture",
            ],
        ] {
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(&source)
                .args(args)
                .output()
                .expect("fixture Git");
            assert!(output.status.success(), "{output:?}");
        }
        let id = Uuid::new_v4().to_string();
        let isolated = crate::opus::worktree::create_isolated_worktree(&source, &bench.state, &id)
            .expect("isolated fixture");
        let event = json!({
            "event": "worktree_created", "delegationId": id, "sessionId": "cache-fixture",
            "timestamp": "2026-10-02T10:00:00Z", "path": isolated.path, "cwd": isolated.cwd,
            "sourceRoot": isolated.source_root, "sourceCwd": isolated.source_cwd,
            "baselineCommit": isolated.baseline_commit, "gitCommonDir": isolated.git_common_dir,
        });
        fs::write(bench.state.join("events.jsonl"), format!("{event}\n")).expect("provenance");
        bench.worktree = PathBuf::from(isolated.path);
        bench
    }

    #[test]
    fn managed_cache_reuses_artifacts_and_cargo_invalidates_changed_source() {
        let bench = managed_bench();
        let before =
            crate::opus::worktree::capture_git_source_epoch(&bench.worktree).expect("epoch");
        let first = run_bench(
            &bench,
            vec![step("check", "check", json!(["-v"]))],
            Uuid::new_v4(),
        );
        assert_eq!(first["status"], "passed", "{first:#}");
        let target = bench.worktree.join("target");
        assert!(crate::storage::has_cargo_marker(&target));
        let second = run_bench(
            &bench,
            vec![step("check", "check", json!(["-v"]))],
            Uuid::new_v4(),
        );
        assert_eq!(second["status"], "passed", "{second:#}");
        assert!(
            second["steps"][0]["output_tail"]
                .as_str()
                .expect("output")
                .contains("Fresh self-check-unit"),
            "{second:#}"
        );
        assert_ne!(first["evidence_dir"], second["evidence_dir"]);
        assert_eq!(
            before,
            crate::opus::worktree::capture_git_source_epoch(&bench.worktree).expect("epoch")
        );
        for report in [&first, &second] {
            let evidence = PathBuf::from(report["evidence_dir"].as_str().expect("evidence"));
            assert!(!evidence.join("scratch").exists());
            assert!(!evidence.join("target").exists());
            assert!(evidence.join("sandbox.sb").is_file());
        }
        fs::write(
            bench.worktree.join("src/lib.rs"),
            "pub fn answer() -> u32 { \"wrong type\" }\n",
        )
        .expect("changed source");
        let changed = run_bench(
            &bench,
            vec![step("check", "check", json!([]))],
            Uuid::new_v4(),
        );
        assert_eq!(changed["status"], "failed", "{changed:#}");
        assert!(
            changed["steps"][0]["output_tail"]
                .as_str()
                .expect("output")
                .contains("E0308")
        );
        assert!(
            target.is_dir(),
            "a failed check discarded the managed cache"
        );

        let source = bench
            ._root
            .path()
            .join("worktree")
            .canonicalize()
            .expect("source");
        let budget = crate::storage::CacheBudget {
            cache_bytes: u64::MAX,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        };
        let plan = crate::storage::plan(&bench.state, Some(&source), budget).expect("accounting");
        assert!(
            plan.entries.iter().any(|entry| entry.path == target
                && entry.in_scope
                && entry.measured_bytes.is_some_and(|bytes| bytes > 0)),
            "{plan:?}"
        );
        assert!(
            crate::storage::enforce(&bench.state, Some(&source), budget)
                .expect("warm retention")
                .removed
                .is_empty()
        );
        assert!(target.is_dir());
    }

    #[test]
    fn busy_managed_cache_falls_back_without_writing_or_releasing_the_holder() {
        let bench = managed_bench();
        let held =
            crate::storage::self_check_cache(&bench.state, &bench.worktree).expect("managed cache");
        let sentinel = held.target.join("sentinel");
        fs::write(&sentinel, "keep").expect("sentinel");
        let report = run_bench(
            &bench,
            vec![step("check", "check", json!([]))],
            Uuid::new_v4(),
        );
        assert_eq!(report["status"], "passed", "{report:#}");
        assert!(
            !held.target.join("debug").exists(),
            "contending recipe used the busy target"
        );
        assert_eq!(fs::read_to_string(&sentinel).expect("preserved"), "keep");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        assert!(crate::storage::worktree_collector_lease(&bench.state, &bench.worktree).is_err());
        drop(held);
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_some());
    }

    #[test]
    fn unsafe_or_unattributed_targets_are_preserved_and_use_fresh_output() {
        let bench = managed_bench();
        let target = bench.worktree.join("target");
        fs::create_dir(&target).expect("unknown target");
        fs::write(target.join("keep"), "unknown bytes").expect("unknown bytes");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        let report = run_bench(
            &bench,
            vec![step("check", "check", json!([]))],
            Uuid::new_v4(),
        );
        assert_eq!(report["status"], "passed", "{report:#}");
        assert_eq!(
            fs::read_to_string(target.join("keep")).expect("preserved"),
            "unknown bytes"
        );
        assert!(
            !target.join("CACHEDIR.TAG").exists(),
            "unknown directory was adopted"
        );

        // A symlink is never followed, even when its destination is tagged.
        let foreign = bench._root.path().join("foreign-target");
        fs::rename(&target, &foreign).expect("move fixture unknown target");
        fs::write(
            foreign.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .expect("foreign marker");
        std::os::unix::fs::symlink(&foreign, &target).expect("symlink");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        fs::remove_file(&target).expect("fixture symlink");
        fs::remove_file(bench.state.join("events.jsonl")).expect("remove fixture provenance");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        assert!(!target.exists(), "missing provenance initialized a cache");
        let source = bench._root.path().join("worktree");
        assert!(
            crate::storage::self_check_cache(&bench.state, &source).is_none(),
            "source checkout became a managed cache"
        );
    }

    #[test]
    fn conflicting_or_foreign_git_ownership_cannot_initialize_a_cache() {
        let bench = managed_bench();
        let event_path = bench.state.join("events.jsonl");
        let mut event: Value =
            serde_json::from_str(fs::read_to_string(&event_path).expect("event").trim())
                .expect("event JSON");
        let foreign = bench._root.path().join("foreign-source");
        fs::create_dir(&foreign).expect("foreign source");
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&foreign)
            .args(["init", "--quiet"])
            .output()
            .expect("foreign Git");
        assert!(output.status.success());
        event["sourceRoot"] = json!(foreign);
        event["sourceCwd"] = json!(foreign);
        fs::write(&event_path, format!("{event}\n")).expect("foreign attribution");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        assert!(!bench.worktree.join("target").exists());
        fs::write(&event_path, "{not complete JSON\n").expect("corrupt provenance");
        assert!(crate::storage::self_check_cache(&bench.state, &bench.worktree).is_none());
        assert!(!bench.worktree.join("target").exists());
    }

    #[test]
    fn protected_target_or_descendant_uses_ephemeral_output_and_preserves_private_bytes() {
        let bench = managed_bench();
        let cache =
            crate::storage::self_check_cache(&bench.state, &bench.worktree).expect("managed cache");
        let target = cache.target.clone();
        drop(cache);
        let private = target.join("private");
        fs::write(&private, "Root-only").expect("protected bytes");
        let environment = workplace::probe_environment();
        let spec = SelfCheckSpec::parse(
            &recipe(vec![step("check", "check", json!([]))], "none"),
            &[],
        )
        .expect("recipe");
        for protected in [&target, &private] {
            let report = run_with_launcher(
                &bench.launcher,
                &spec,
                &Placement {
                    state_dir: &bench.state,
                    invocation_id: Uuid::new_v4(),
                    worktree: &bench.worktree,
                    read_denied_paths: &[protected.display().to_string()],
                },
                &environment,
            )
            .to_json();
            assert_eq!(report["status"], "passed", "{report:#}");
            assert_eq!(
                fs::read_to_string(&private).expect("preserved bytes"),
                "Root-only"
            );
            assert!(
                !target.join("debug").exists(),
                "recipe wrote under a protected target"
            );
        }
    }

    #[test]
    fn managed_cache_is_counted_and_only_normal_terminal_collection_removes_it() {
        let bench = managed_bench();
        let cache =
            crate::storage::self_check_cache(&bench.state, &bench.worktree).expect("managed cache");
        fs::write(cache.target.join("artifact"), [7u8; 512]).expect("cache payload");
        let id = "11111111-1111-4111-8111-111111111111";
        fs::create_dir(bench.state.join("jobs")).expect("jobs");
        fs::write(
            bench.state.join("jobs").join(format!("{id}.json")),
            json!({
                "schema": 1, "job_id": id, "request_digest": format!("digest-{id}"),
                "status": "completed", "created_at": "2026-10-02T10:00:00Z",
                "result": { "worktree": { "path": bench.worktree } },
            })
            .to_string(),
        )
        .expect("terminal job");
        let source = bench._root.path().join("worktree");
        let pressure = crate::storage::CacheBudget {
            cache_bytes: 0,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        };
        let active =
            crate::storage::enforce(&bench.state, Some(&source), pressure).expect("active plan");
        assert!(
            active.removed.is_empty(),
            "collection bypassed the live lease"
        );
        assert!(
            active.entries.iter().any(|entry| entry.path == cache.target
                && entry.class == crate::storage::CacheClass::ActiveExecution
                && entry.measured_bytes.is_some_and(|bytes| bytes >= 512)),
            "{active:?}"
        );
        let target = cache.target.clone();
        drop(cache);
        let collected = crate::storage::enforce(&bench.state, Some(&source), pressure)
            .expect("terminal collection");
        assert!(
            collected.removed.iter().any(|entry| entry.path == target),
            "{collected:?}"
        );
        assert!(!target.exists());
        assert!(bench.worktree.join("src/lib.rs").is_file());
        assert!(source.join("src/lib.rs").is_file());
    }

    /// A compile error fails the first step, keeps its full output in a
    /// private log and never runs the next step.
    #[test]
    fn a_failed_step_keeps_its_output_and_stops_the_recipe() {
        let bench = bench(
            PASS_THROUGH,
            "pub fn broken() -> u32 {\n    \"not a number\"\n}\n",
        );
        let invocation = Uuid::new_v4();
        let report = run_bench(
            &bench,
            vec![
                step("check", "check", json!([])),
                step("test", "test", json!([])),
            ],
            invocation,
        );
        assert_eq!(report["status"], "failed", "{report:#}");
        assert_eq!(report["reason"], "step_failed");
        assert_eq!(report["failed_step"], "check");
        let check = &report["steps"][0];
        assert_eq!(check["status"], "failed");
        assert_eq!(check["failure"], "exit_status");
        assert_eq!(check["exit_code"], 101);
        assert_eq!(check["truncated"], false);
        assert!(
            check["output_tail"]
                .as_str()
                .expect("tail")
                .contains("E0308")
        );
        let log = PathBuf::from(check["evidence_path"].as_str().expect("log"));
        assert!(log.starts_with(bench.state.canonicalize().expect("state")));
        assert_eq!(
            fs::metadata(&log).expect("log").permissions().mode() & 0o777,
            0o600
        );
        assert!(fs::read_to_string(&log).expect("log").contains("E0308"));
        assert_eq!(report["steps"][1]["status"], "not_run");
        assert_eq!(report["steps"][1]["evidence_path"], Value::Null);
        let evidence = bench.state.join("self-check").join(invocation.to_string());
        assert!(
            !evidence.join("target").exists(),
            "the build cache was kept"
        );
        assert!(!evidence.join("scratch").exists(), "the scratch was kept");
        assert!(
            !bench.worktree.join("target").exists(),
            "the build wrote into the worktree"
        );
        // One invocation owns one evidence directory; a second run under the
        // same identity is refused instead of mixed with the first.
        let repeated = run_bench(&bench, vec![step("check", "check", json!([]))], invocation);
        assert_eq!(repeated["status"], "not_run");
        assert_eq!(repeated["reason"], "evidence_unavailable");
    }

    /// Each step gets its own short `HOME`: bridge tests create the provider
    /// scratch there, which Claude Code keeps only within its native temp
    /// budget. The profile allows writes there like the step scratch, and the
    /// home is gone after the recipe.
    #[test]
    fn each_step_gets_a_short_writable_home_that_is_removed_afterwards() {
        let bench = bench(
            "#!/bin/sh\nshift 2\nif [ \"$1\" = /usr/bin/true ]; then exec \"$@\"; fi\nmkdir \"$HOME/.scl-a1b2c3\" || exit 3\nprintf 'step-home=%s\\n' \"$HOME\"\nexec \"$@\"\n",
            "",
        );
        let report = run_bench(
            &bench,
            vec![
                step("check", "check", json!([])),
                step("recheck", "check", json!([])),
            ],
            Uuid::new_v4(),
        );
        assert_eq!(report["status"], "passed", "{report:#}");
        let profile =
            fs::read_to_string(report["sandbox"]["profile_path"].as_str().expect("profile"))
                .expect("recorded profile");
        let writable = profile
            .split("(deny file-read* file-write*")
            .next()
            .expect("allow rules");
        let homes = report["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .map(|step| {
                let tail = step["output_tail"].as_str().expect("tail");
                tail.lines()
                    .find_map(|line| line.strip_prefix("step-home="))
                    .expect("the step reported its HOME")
                    .to_owned()
            })
            .collect::<Vec<_>>();
        assert_ne!(homes[0], homes[1], "two steps shared one HOME");
        for home in &homes {
            assert!(home.len() <= STEP_HOME_MAX_BYTES, "{home} is too long");
            assert!(
                claude::native_tmpdir_is_honored(&Path::new(home).join(".scl-a1b2c3")),
                "a provider scratch under {home} exceeds the native temp budget"
            );
            assert!(
                writable.contains(&format!("(subpath \"{home}\")")),
                "the profile does not allow writes to {home}: {profile}"
            );
            assert!(!Path::new(home).exists(), "{home} was kept");
        }
    }

    /// The runner's time and output bounds are the step's own. Each keeps the
    /// output retained before its bound, and neither is reported as an
    /// ordinary exit status.
    #[test]
    fn a_timeout_and_an_overflow_keep_what_they_retained() {
        let slow = bench(
            "#!/bin/sh\nshift 2\nif [ \"$1\" = /usr/bin/true ]; then exec \"$@\"; fi\nprintf 'started\\n'\nexec /bin/sleep 30\n",
            "",
        );
        let mut timed = step("check", "check", json!([]));
        timed["timeout_seconds"] = json!(1);
        let started = Instant::now();
        let report = run_bench(&slow, vec![timed], Uuid::new_v4());
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the bound was not enforced"
        );
        assert_eq!(report["status"], "failed", "{report:#}");
        assert_eq!(report["reason"], "step_timeout");
        assert_eq!(report["steps"][0]["failure"], "timeout");
        assert_eq!(report["steps"][0]["truncated"], false);
        assert!(
            report["steps"][0]["output_tail"]
                .as_str()
                .expect("tail")
                .contains("started")
        );
        let log = fs::read_to_string(report["steps"][0]["evidence_path"].as_str().expect("log"))
            .expect("log");
        assert!(log.contains("timeout (claude_timeout): the step did not finish within 1 seconds"));

        let loud = bench(
            "#!/bin/sh\nshift 2\nif [ \"$1\" = /usr/bin/true ]; then exec \"$@\"; fi\nexec /usr/bin/yes overflow\n",
            "",
        );
        let mut bounded = step("test", "test", json!([]));
        bounded["output_limit_bytes"] = json!(4096);
        let report = run_bench(&loud, vec![bounded], Uuid::new_v4());
        assert_eq!(report["status"], "failed", "{report:#}");
        assert_eq!(report["reason"], "step_output_limit");
        let overflowed = &report["steps"][0];
        assert_eq!(overflowed["failure"], "output_limit");
        assert_eq!(overflowed["truncated"], true);
        assert!(overflowed["output_bytes"].as_u64().expect("bytes") <= 4096);
        assert!(
            overflowed["output_tail"]
                .as_str()
                .expect("tail")
                .contains("overflow")
        );
    }
}

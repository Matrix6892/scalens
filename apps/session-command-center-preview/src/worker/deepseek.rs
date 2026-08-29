//! Native Rust adapter for the pinned DeepSeek Harness Worker.
//!
//! The old shell entry point is intentionally modelled as data first.  A
//! [`DispatchRequest`] is checked and turned into a [`CommandPlan`] before a
//! process is started.  This keeps route identity, filesystem boundaries and
//! the exact third-party command visible to callers and deterministic tests.
//!
//! This module does not call a provider by itself.  [`dispatch`] only starts
//! the already-pinned third-party Harness after all local checks pass; tests
//! can use [`preflight_static`], [`build_command`] and [`build_check_command`]
//! without starting any process.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::os::unix::fs::symlink;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use walkdir::WalkDir;

use super::{read_file, sha256, sha256_file};

/// The frozen route release used by the current DeepSeek Harness canary.
pub const HARNESS_RELEASE: &str = "dsh-v0.1.0-rc.7";
pub const HARNESS_COMMIT: &str = "99f6f02fecdb7dff40c3fbc9470f5907c29f74ca";
pub const BASE_PATCH_SHA256: &str =
    "026b1139a0ae36d7130b611c9cfc72ff8d3ce22fafefb56c7de8a2b4fc26fa69";
pub const FLASH_PATCH_SHA256: &str =
    "3e98a90c7132d4d402b7d98b27eb92e8beb60d114ca65cdc6cddb1de49b309cc";
pub const NONO_SHA256: &str = "bfbd42bf6d428a491aa0381fa0f6a06f4c5d62ada9735cb91653855510b6e7e4";
pub const NONO_VERSION: &str = "nono 0.74.0";
pub const RTK_SHA256: &str = "17d00d61a533a442c61f1be49d8a9321225557f64021d5b70fd8eb75ed8fb0be";
pub const RTK_VERSION: &str = "rtk 0.45.0";
pub const NODE_SHA256: &str = "5d9d3872911e2340a43b707962e68143de8a4e8d54628845c0c4f2de1fb7cd5c";
pub const NODE_RUNTIME_ROOT: &str = "/Users/mshkurat/.hermes/node";
pub const CANONICAL_HARNESS_ROOT: &str = "/Users/mshkurat/.dsh/harness-checkouts/dsh-v0.1.0-rc.7";
pub const DEFAULT_CELL_ROOT: &str = "/Users/mshkurat/.dsh/worker-cells";
pub const DEFAULT_SKILL_CAPSULE_ROOT: &str = "/Users/mshkurat/.dsh/worker-skill-capsules";
pub const DEEPSEEK_CREDENTIAL_SOURCE: &str = "/Users/mshkurat/repos/deepseek-harness/.env";
pub const NONO_BIN: &str = "/opt/homebrew/bin/nono";
pub const RTK_BIN: &str = "/Users/mshkurat/.local/bin/rtk";
pub const PONYTAIL_SOURCE: &str = "/Users/mshkurat/.codex/skills/ponytail/SKILL.md";
pub const CURATED_SKILL_ROOT: &str = "/Users/mshkurat/.agents/skills";
pub const CREDENTIAL_ENV_NAME: &str = "DEEPSEEK_API_KEY";
pub const ALLOWED_DOMAIN: &str = "api.deepseek.com";
pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_EXECUTABLE_BYTES: u64 = 256 * 1024 * 1024;

const CORE_SKILLS: [&str; 3] = ["ponytail", "rtk-evidence", "orch-worker"];
const WORKER_PATH: &str = "/Users/mshkurat/.hermes/node/bin:/Users/mshkurat/.local/bin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";
const SOURCE_ENV_TO_SCRUB: [&str; 4] = [
    "DEEPSEEK_API_KEY",
    "OPENROUTER_API_KEY",
    "OPENCODE_API_KEY",
    "ORCH_WORKER_SECRET_CANARY",
];

/// Exact route identity.  There is deliberately no catch-all or Ox route.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Route {
    #[serde(rename = "dsh-pro-native")]
    ProNative,
    #[serde(rename = "dsh-pro-code")]
    ProCode,
    #[serde(rename = "dsh-flash-native")]
    FlashNative,
}

impl Route {
    pub const fn id(self) -> &'static str {
        match self {
            Self::ProNative => "dsh-pro-native",
            Self::ProCode => "dsh-pro-code",
            Self::FlashNative => "dsh-flash-native",
        }
    }

    pub const fn model(self) -> &'static str {
        match self {
            Self::ProNative | Self::ProCode => "deepseek-v4-pro",
            Self::FlashNative => "deepseek-v4-flash",
        }
    }

    pub const fn tools_mode(self) -> &'static str {
        match self {
            Self::ProCode => "code",
            Self::ProNative | Self::FlashNative => "native",
        }
    }

    pub const fn has_overlay(self) -> bool {
        matches!(self, Self::FlashNative)
    }

    pub fn parse(value: &str) -> Result<Self, DeepSeekError> {
        match value {
            "dsh-pro-native" => Ok(Self::ProNative),
            "dsh-pro-code" => Ok(Self::ProCode),
            "dsh-flash-native" => Ok(Self::FlashNative),
            other => Err(error(format!("unsupported exact route: {other}"))),
        }
    }
}

impl std::fmt::Display for Route {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.id())
    }
}

/// Permission granted to the Worker cell by the outer sandbox.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Permission {
    #[serde(rename = "read-only")]
    ReadOnly,
    #[serde(rename = "workspace-write")]
    WorkspaceWrite,
}

impl Permission {
    pub const fn id(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
        }
    }
}

/// All mutable runtime inputs are explicit in this request.  The
/// [`with_defaults`](Self::with_defaults) constructor is the only place where
/// host-specific pinned paths are filled in.
#[derive(Clone, Debug)]
pub struct DispatchRequest {
    pub workspace: PathBuf,
    pub control_dir: Option<PathBuf>,
    pub project_root: Option<PathBuf>,
    pub route: Route,
    pub permission: Permission,
    pub check_only: bool,
    pub local_unsafe: bool,
    pub selected_skills: Vec<String>,
    pub brief_file: Option<PathBuf>,
    pub task: Option<String>,

    pub source_root: PathBuf,
    pub cell_root: PathBuf,
    pub harness_root: PathBuf,
    pub canonical_harness_root: PathBuf,
    pub expected_harness_commit: String,
    pub base_patch: PathBuf,
    pub flash_patch: PathBuf,
    pub base_patch_sha256: String,
    pub flash_patch_sha256: String,
    pub credential_source: PathBuf,
    pub credential_env_name: String,
    pub allowed_domain: String,
    pub nono_bin: PathBuf,
    pub expected_nono_version: String,
    pub nono_sha256: String,
    pub nono_profile: PathBuf,
    pub nono_profile_sha256: String,
    pub rtk_bin: PathBuf,
    pub expected_rtk_version: String,
    pub rtk_sha256: String,
    pub node_runtime_root: PathBuf,
    pub node_sha256: String,
    pub skill_capsule_root: PathBuf,
    pub ponytail_source: PathBuf,
    pub rtk_skill_source: PathBuf,
    pub orch_worker_source: PathBuf,
    pub curated_skill_root: PathBuf,
}

impl DispatchRequest {
    /// Build a request with the currently pinned host paths.
    pub fn with_defaults(workspace: impl Into<PathBuf>, source_root: impl Into<PathBuf>) -> Self {
        let source_root = source_root.into();
        let workspace = workspace.into();
        Self {
            workspace,
            control_dir: None,
            project_root: None,
            route: Route::ProNative,
            permission: Permission::ReadOnly,
            check_only: false,
            local_unsafe: false,
            selected_skills: Vec::new(),
            brief_file: None,
            task: None,
            source_root: source_root.clone(),
            cell_root: PathBuf::from(DEFAULT_CELL_ROOT),
            harness_root: PathBuf::from(CANONICAL_HARNESS_ROOT),
            canonical_harness_root: PathBuf::from(CANONICAL_HARNESS_ROOT),
            expected_harness_commit: HARNESS_COMMIT.to_owned(),
            base_patch: source_root.join("scripts/deepseek-harness-pro.patch.yml"),
            flash_patch: source_root.join("scripts/deepseek-harness-flash-flat.patch.yml"),
            base_patch_sha256: BASE_PATCH_SHA256.to_owned(),
            flash_patch_sha256: FLASH_PATCH_SHA256.to_owned(),
            credential_source: PathBuf::from(DEEPSEEK_CREDENTIAL_SOURCE),
            credential_env_name: CREDENTIAL_ENV_NAME.to_owned(),
            allowed_domain: ALLOWED_DOMAIN.to_owned(),
            nono_bin: PathBuf::from(NONO_BIN),
            expected_nono_version: NONO_VERSION.to_owned(),
            nono_sha256: NONO_SHA256.to_owned(),
            nono_profile: source_root.join("config/nono/deepseek-harness-worker.json"),
            nono_profile_sha256: "279fd725972f3d5df4afd9a463dc0f0a4e8054e8324d23873f0eb104babf9f74"
                .to_owned(),
            rtk_bin: PathBuf::from(RTK_BIN),
            expected_rtk_version: RTK_VERSION.to_owned(),
            rtk_sha256: RTK_SHA256.to_owned(),
            node_runtime_root: PathBuf::from(NODE_RUNTIME_ROOT),
            node_sha256: NODE_SHA256.to_owned(),
            skill_capsule_root: PathBuf::from(DEFAULT_SKILL_CAPSULE_ROOT),
            ponytail_source: PathBuf::from(PONYTAIL_SOURCE),
            rtk_skill_source: source_root.join("src/deepseek-worker-skills/rtk-evidence/SKILL.md"),
            orch_worker_source: source_root.join("src/deepseek-worker-skills/orch-worker/SKILL.md"),
            curated_skill_root: PathBuf::from(CURATED_SKILL_ROOT),
        }
    }

    pub fn effective_control_dir(&self) -> &Path {
        self.control_dir.as_deref().unwrap_or(&self.workspace)
    }

    pub fn node_binary(&self) -> PathBuf {
        self.node_runtime_root.join("bin/node")
    }

    pub fn harness_cli(&self) -> PathBuf {
        self.harness_root.join("apps/cli/lib/bin.js")
    }

    pub fn scrub_module(&self) -> PathBuf {
        self.harness_root
            .join("packages/subprocess/subprocess/lib/index.js")
    }
}

/// A resolved, non-mutating preflight result.
#[derive(Clone, Debug, Serialize)]
pub struct PreflightReport {
    pub route: Route,
    pub model: String,
    pub reasoning: String,
    pub workspace: PathBuf,
    pub control_dir: PathBuf,
    pub worker_skill_dir: PathBuf,
    pub permission: Permission,
    pub tools_mode: String,
    pub sandbox_backend: String,
    pub harness_commit: String,
    pub harness_cli: PathBuf,
    pub staged_skills: String,
    pub task: Option<String>,
    pub project_root: Option<PathBuf>,
    pub nono_version: Option<String>,
    pub rtk_version: Option<String>,
}

/// The copied skill capsule and its content digests.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StagedSkills {
    pub root: PathBuf,
    pub names: Vec<String>,
    pub digests: BTreeMap<String, String>,
}

impl StagedSkills {
    pub fn csv(&self) -> String {
        self.names.join(",")
    }
}

/// A process specification that can be inspected without executing it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandPlan {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub environment: BTreeMap<String, String>,
}

/// Inputs for the small Rust program executed *inside* the nono sandbox.
/// Successful completion proves that the cell can use only the intended
/// credential proxy, read-only skills, public network domain and control dir.
#[derive(Clone, Debug)]
pub struct ContainmentProbeRequest {
    pub credential_source: PathBuf,
    pub credential_link: PathBuf,
    pub hardlink_probe: PathBuf,
    pub write_probe: PathBuf,
    pub nono_bin: PathBuf,
    pub scrub_module: PathBuf,
    pub worker_skill_dir: PathBuf,
    pub credential_env_name: String,
    pub allowed_domain: String,
}

impl CommandPlan {
    pub fn argv(&self) -> Vec<OsString> {
        std::iter::once(self.program.as_os_str().to_owned())
            .chain(self.args.iter().cloned())
            .collect()
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args).env_clear();
        for (key, value) in &self.environment {
            command.env(key, value);
        }
        command
    }
}

/// Output of the Rust adapter.  A check is intentionally separate from a
/// third-party Harness launch, so callers cannot mistake a config probe for a
/// provider attempt.
#[derive(Debug)]
pub enum DispatchOutcome {
    Checked {
        report: PreflightReport,
        output: String,
    },
    Launched {
        report: PreflightReport,
        status: i32,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    },
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct DeepSeekError(String);

fn error(message: impl Into<String>) -> DeepSeekError {
    DeepSeekError(message.into())
}

impl DeepSeekError {
    pub fn message(&self) -> &str {
        &self.0
    }

    pub const fn exit_code(&self) -> i32 {
        2
    }
}

/// Validate flags and exact identity without touching the filesystem or
/// starting an external command.  This is the deterministic test seam.
pub fn preflight_static(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    if request.credential_env_name.trim().is_empty()
        || request.allowed_domain.trim().is_empty()
        || request.expected_harness_commit.trim().is_empty()
    {
        return Err(error(
            "pinned credential, domain and Harness identity must be non-empty",
        ));
    }
    if request.base_patch_sha256.len() != 64 || request.flash_patch_sha256.len() != 64 {
        return Err(error("pinned route patch hashes must be SHA-256"));
    }
    if request.nono_sha256.len() != 64
        || request.nono_profile_sha256.len() != 64
        || request.rtk_sha256.len() != 64
        || request.node_sha256.len() != 64
    {
        return Err(error("pinned tool hashes must be SHA-256"));
    }
    for hash in [
        &request.base_patch_sha256,
        &request.flash_patch_sha256,
        &request.nono_sha256,
        &request.nono_profile_sha256,
        &request.rtk_sha256,
        &request.node_sha256,
    ] {
        if !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(error(
                "pinned tool hashes must contain only hexadecimal digits",
            ));
        }
    }
    if request.local_unsafe
        && std::env::var("DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE").as_deref() != Ok("1")
    {
        return Err(error(
            "--local-unsafe also requires DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE=1",
        ));
    }
    let mut names = BTreeSet::new();
    for name in &request.selected_skills {
        if !valid_skill_name(name) {
            return Err(error(format!("unsupported curated skill: {name}")));
        }
        if !names.insert(name) {
            return Err(error(format!("duplicate curated skill: {name}")));
        }
    }
    if request.brief_file.is_some() && request.task.is_some() {
        return Err(error("use either --brief or TASK, not both"));
    }
    if request.brief_file.is_none()
        && request
            .task
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
    {
        return Err(error("TASK must be non-empty"));
    }
    if !request.check_only && request.brief_file.is_none() && request.task.is_none() {
        return Err(error("a Brief or TASK is required"));
    }
    Ok(())
}

/// Resolve and execute all static filesystem and pinned-tool checks.
pub fn preflight(request: &DispatchRequest) -> Result<PreflightReport, DeepSeekError> {
    preflight_static(request)?;
    let workspace = canonical_dir(&request.workspace, "workspace")?;
    let control_dir = resolve_control_dir(request)?;
    let source_root = canonical_dir(&request.source_root, "source root")?;
    reject_env_file(&workspace)?;
    check_brief(request, &workspace)?;
    validate_control_layout(request, &workspace, &control_dir)?;
    validate_write_boundary(request, &workspace, &source_root)?;

    let worker_skill_dir = worker_skill_dir(request, &workspace)?;
    let mut harness_commit = request.expected_harness_commit.clone();
    let mut nono_version = None;
    let mut rtk_version = None;
    if request.local_unsafe {
        // The explicit opt-in intentionally relaxes only the outer sandbox
        // checks.  Patches, CLI and route identity still remain pinned below.
    } else {
        if !workspace.starts_with(&request.cell_root) {
            return Err(error(format!(
                "nono mode requires a staged cell under {}",
                request.cell_root.display()
            )));
        }
        check_harness(request, &mut harness_commit)?;
        nono_version = Some(check_tool(
            &request.nono_bin,
            &request.expected_nono_version,
            &request.nono_sha256,
            "nono",
        )?);
        check_profile(request)?;
        rtk_version = Some(check_tool(
            &request.rtk_bin,
            &request.expected_rtk_version,
            &request.rtk_sha256,
            "RTK",
        )?);
        check_credential_source(request)?;
        check_skill_sources(request)?;
    }
    if request.local_unsafe {
        // The unsafe route still checks the real Harness checkout, CLI,
        // credential file and route patches; it only omits the nono/RTK/Node
        // containment proof below.
        check_harness(request, &mut harness_commit)?;
        check_credential_source(request)?;
    }
    check_node_and_harness_files(request)?;
    check_route_inputs(request)?;
    let task = resolve_task(request, &workspace)?;
    let staged_names = all_skill_names(request).join(",");
    Ok(PreflightReport {
        route: request.route,
        model: request.route.model().to_owned(),
        reasoning: "max".to_owned(),
        workspace,
        control_dir,
        worker_skill_dir,
        permission: request.permission,
        tools_mode: request.route.tools_mode().to_owned(),
        sandbox_backend: if request.local_unsafe {
            "local-unsafe".to_owned()
        } else {
            "nono".to_owned()
        },
        harness_commit,
        harness_cli: request.harness_cli(),
        staged_skills: staged_names,
        task,
        project_root: request.project_root.clone(),
        nono_version,
        rtk_version,
    })
}

/// Copy the frozen core and selected curated skills into the cell capsule.
/// No symlink is followed and the resulting capsule is made read-only.
pub fn stage_skills(
    request: &DispatchRequest,
    report: &PreflightReport,
) -> Result<StagedSkills, DeepSeekError> {
    let names = all_skill_names(request);
    let root = &report.worker_skill_dir;
    if request.local_unsafe {
        return Ok(StagedSkills {
            root: root.clone(),
            names,
            digests: BTreeMap::new(),
        });
    }
    reject_symlink(&request.skill_capsule_root, "skill capsule root")?;
    fs::create_dir_all(&request.skill_capsule_root)
        .map_err(|cause| error(format!("cannot create skill capsule root: {cause}")))?;
    let lock_path = root.with_extension("lock");
    reject_symlink(&lock_path, "worker skill capsule lock")?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&lock_path)
        .map_err(|cause| error(format!("cannot open worker skill capsule lock: {cause}")))?;
    lock.lock_exclusive()
        .map_err(|cause| error(format!("cannot lock worker skill capsule: {cause}")))?;
    if root.exists() {
        reject_symlink(root, "worker skill capsule")?;
        make_tree_writable(root)?;
    }
    fs::create_dir_all(root)
        .map_err(|cause| error(format!("cannot create worker skill capsule: {cause}")))?;
    let mut digests = BTreeMap::new();
    let core_sources = [
        ("ponytail", request.ponytail_source.as_path()),
        ("rtk-evidence", request.rtk_skill_source.as_path()),
        ("orch-worker", request.orch_worker_source.as_path()),
    ];
    for (name, source) in core_sources {
        let destination = root.join(name).join("SKILL.md");
        copy_regular_file(source, &destination, "skill")?;
        let bytes = read_file(&destination, MAX_INPUT_BYTES, "staged skill").map_err(error)?;
        digests.insert(name.to_owned(), sha256(&bytes));
    }
    for name in &request.selected_skills {
        let source = request.curated_skill_root.join(name);
        let destination = root.join(name);
        copy_tree(&source, &destination, name)?;
        let skill_path = destination.join("SKILL.md");
        let bytes =
            read_file(&skill_path, MAX_INPUT_BYTES, "staged curated skill").map_err(error)?;
        digests.insert(name.clone(), sha256(&bytes));
    }
    make_tree_read_only(root)?;
    Ok(StagedSkills {
        root: root.clone(),
        names,
        digests,
    })
}

/// Build the real third-party Harness command without starting it.
pub fn build_command(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<CommandPlan, DeepSeekError> {
    let task = report
        .task
        .as_deref()
        .ok_or_else(|| error("a Brief or TASK is required for a Worker launch"))?;
    if task.is_empty() {
        return Err(error("TASK must be non-empty"));
    }
    if request.local_unsafe {
        let mut args = vec![
            OsString::from(format!(
                "--env-file={}",
                request.credential_source.display()
            )),
            request.harness_cli().into_os_string(),
            OsString::from("--profile"),
            OsString::from("headless"),
            OsString::from("--patch"),
            request.base_patch.clone().into_os_string(),
        ];
        append_overlay(&mut args, request)?;
        args.push(task.into());
        return Ok(CommandPlan {
            program: request.node_binary(),
            args,
            environment: launch_environment(request, staged, "local-unsafe"),
        });
    }

    let mut args = vec![
        OsString::from("--silent"),
        OsString::from("run"),
        OsString::from("--profile"),
        request.nono_profile.clone().into_os_string(),
        OsString::from("--workdir"),
        report.workspace.clone().into_os_string(),
        OsString::from("--allow-cwd"),
    ];
    match request.permission {
        Permission::ReadOnly => {
            args.extend([
                OsString::from("--read"),
                report.workspace.clone().into_os_string(),
            ]);
        }
        Permission::WorkspaceWrite => {
            args.extend([
                OsString::from("--allow"),
                report.workspace.clone().into_os_string(),
            ]);
        }
    }
    for path in [
        report.control_dir.join(".dsh-home"),
        report.control_dir.join(".tmp"),
        report.control_dir.join(".rtk-raw"),
    ] {
        args.extend([OsString::from("--allow"), path.into_os_string()]);
    }
    args.extend([
        OsString::from("--read"),
        request.harness_root.clone().into_os_string(),
        OsString::from("--read"),
        request.node_runtime_root.clone().into_os_string(),
        OsString::from("--read"),
        staged.root.clone().into_os_string(),
        OsString::from("--read-file"),
        request.base_patch.clone().into_os_string(),
    ]);
    if request.route.has_overlay() {
        args.extend([
            OsString::from("--read-file"),
            request.flash_patch.clone().into_os_string(),
        ]);
    }
    args.extend([
        OsString::from("--allow-domain"),
        OsString::from(&request.allowed_domain),
        OsString::from("--"),
        OsString::from("/usr/bin/env"),
    ]);
    let environment = launch_environment(request, staged, "nono");
    for (key, value) in &environment {
        args.push(OsString::from(format!("{key}={value}")));
    }
    args.extend([
        OsString::from("node"),
        request.harness_cli().into_os_string(),
        OsString::from("--profile"),
        OsString::from("headless"),
        OsString::from("--patch"),
        request.base_patch.clone().into_os_string(),
    ]);
    append_overlay(&mut args, request)?;
    args.push(task.into());
    Ok(CommandPlan {
        program: request.nono_bin.clone(),
        args,
        environment: BTreeMap::new(),
    })
}

/// Build the non-provider `--dump-config` probe used by check-only mode.
pub fn build_check_command(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<CommandPlan, DeepSeekError> {
    let mut args = vec![
        request.harness_cli().into_os_string(),
        OsString::from("--profile"),
        OsString::from("headless"),
        OsString::from("--patch"),
        request.base_patch.clone().into_os_string(),
    ];
    append_overlay(&mut args, request)?;
    args.push(OsString::from("--dump-config"));
    Ok(CommandPlan {
        program: request.node_binary(),
        args,
        environment: check_environment(request, staged, &report.sandbox_backend),
    })
}

/// Human-readable check-only output retained from the shell adapter.
pub fn render_check_output(report: &PreflightReport, request: &DispatchRequest) -> String {
    let mut lines = vec![
        "deepseek-worker: ready".to_owned(),
        format!("route_id={}", report.route.id()),
        format!("harness_commit={}", report.harness_commit),
        "provider=deepseek-official".to_owned(),
        format!("model={}", report.model),
        "reasoning=max".to_owned(),
        format!("workspace={}", report.workspace.display()),
        format!("control_dir={}", report.control_dir.display()),
        format!("permission={}", report.permission.id()),
        format!("tools_mode={}", report.tools_mode),
    ];
    if report.sandbox_backend == "nono" {
        lines.push("sandbox_backend=nono".to_owned());
        lines.push("harness_inner_sandbox=disabled-under-nono".to_owned());
        if let Some(version) = &report.nono_version {
            lines.push(format!("nono_version={version}"));
        }
        if let Some(version) = &report.rtk_version {
            lines.push(format!("rtk_version={version}"));
        }
        lines.push(format!("skills={}", report.staged_skills));
    } else {
        lines.push("sandbox_backend=local-unsafe".to_owned());
    }
    if request.project_root.is_some() {
        lines.push("project_attribution=prepared".to_owned());
    }
    lines.join("\n") + "\n"
}

/// Full local lifecycle: preflight, skill staging, optional config probe,
/// then one third-party Harness launch.
pub fn dispatch(request: &DispatchRequest) -> Result<DispatchOutcome, DeepSeekError> {
    let report = preflight(request)?;
    prepare_control_directories(&report.control_dir)?;
    let staged = stage_skills(request, &report)?;
    if !request.local_unsafe {
        run_containment_probe(request, &report, &staged)?;
    }
    if request.project_root.is_some() {
        crate::attribution::write_project_attribution(
            &report.workspace,
            Some(&report.control_dir),
            request.project_root.as_deref(),
        )
        .map_err(|cause| error(cause.to_string()))?;
    }
    if request.check_only {
        let plan = build_check_command(request, &report, &staged)?;
        let output = run_plan(&plan)?;
        if !output.status.success() {
            return Err(error(format!(
                "Harness config probe failed with {}; stderr_sha256={}",
                output.status,
                sha256(&output.stderr)
            )));
        }
        return Ok(DispatchOutcome::Checked {
            output: render_check_output(&report, request),
            report,
        });
    }
    let plan = build_command(request, &report, &staged)?;
    let output = run_plan(&plan)?;
    let status = output.status.code().unwrap_or(-1);
    if !output.status.success() {
        return Err(error(format!(
            "DeepSeek Harness exited with {status}; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(DispatchOutcome::Launched {
        report,
        status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn run_containment_probe(
    request: &DispatchRequest,
    report: &PreflightReport,
    staged: &StagedSkills,
) -> Result<(), DeepSeekError> {
    let host_security = Command::new("/usr/bin/security")
        .arg("list-keychains")
        .output()
        .map_err(|cause| error(format!("cannot run trusted Keychain probe: {cause}")))?;
    if !host_security.status.success() {
        return Err(error(
            "trusted parent cannot run the Keychain control probe",
        ));
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    let probe_root = report.control_dir.join(".tmp");
    let link = probe_root.join(format!(".deepseek-worker-secret-probe.{run_id}"));
    let hardlink = probe_root.join(format!(".deepseek-worker-secret-hardlink-probe.{run_id}"));
    let write = probe_root.join(format!(".deepseek-worker-write-probe.{run_id}"));
    symlink(&request.credential_source, &link)
        .map_err(|cause| error(format!("cannot create containment symlink probe: {cause}")))?;
    let current_exe = std::env::current_exe()
        .map_err(|cause| error(format!("cannot resolve current orch executable: {cause}")))?;
    let mut args = vec![
        OsString::from("--silent"),
        OsString::from("run"),
        OsString::from("--no-audit"),
        OsString::from("--profile"),
        request.nono_profile.clone().into_os_string(),
        OsString::from("--workdir"),
        report.workspace.clone().into_os_string(),
        OsString::from("--allow-cwd"),
        OsString::from("--allow"),
        probe_root.clone().into_os_string(),
        OsString::from("--read"),
        request.harness_root.clone().into_os_string(),
        OsString::from("--read"),
        request.node_runtime_root.clone().into_os_string(),
        OsString::from("--read"),
        staged.root.clone().into_os_string(),
        OsString::from("--read-file"),
        request.base_patch.clone().into_os_string(),
        OsString::from("--read-file"),
        current_exe.clone().into_os_string(),
        OsString::from("--allow-domain"),
        OsString::from(&request.allowed_domain),
        OsString::from("--"),
        current_exe.into_os_string(),
        OsString::from("worker"),
        OsString::from("deepseek-probe"),
    ];
    for (name, value) in [
        ("--credential-source", request.credential_source.as_path()),
        ("--credential-link", link.as_path()),
        ("--hardlink-probe", hardlink.as_path()),
        ("--write-probe", write.as_path()),
        ("--nono-bin", request.nono_bin.as_path()),
        ("--scrub-module", request.scrub_module().as_path()),
        ("--worker-skill-dir", staged.root.as_path()),
    ] {
        args.push(OsString::from(name));
        args.push(value.as_os_str().to_owned());
    }
    args.extend([
        OsString::from("--credential-env-name"),
        OsString::from(&request.credential_env_name),
        OsString::from("--allowed-domain"),
        OsString::from(&request.allowed_domain),
    ]);
    let output = Command::new(&request.nono_bin)
        .args(args)
        .env("PATH", WORKER_PATH)
        .env("ORCH_WORKER_SECRET_CANARY", &run_id)
        .output()
        .map_err(|cause| error(format!("cannot run containment probe: {cause}")));
    let _ = fs::remove_file(&link);
    let _ = fs::remove_file(&hardlink);
    let _ = fs::remove_file(&write);
    let output = output?;
    if !output.status.success() {
        return Err(error(format!(
            "DeepSeek containment probe failed; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(())
}

/// Execute the containment assertions from inside the nono process.
pub fn execute_containment_probe(request: &ContainmentProbeRequest) -> Result<(), DeepSeekError> {
    let parent = request
        .write_probe
        .parent()
        .ok_or_else(|| error("containment write probe has no parent"))?
        .canonicalize()
        .map_err(|cause| error(format!("cannot resolve containment probe parent: {cause}")))?;
    for path in [
        &request.credential_link,
        &request.hardlink_probe,
        &request.write_probe,
    ] {
        if path.parent() != Some(parent.as_path()) {
            return Err(error(
                "containment probe paths must share one control directory",
            ));
        }
    }
    if fs::read(&request.credential_source).is_ok() || fs::read(&request.credential_link).is_ok() {
        return Err(error("sandbox exposed the real credential source"));
    }
    if fs::hard_link(&request.credential_source, &request.hardlink_probe).is_ok() {
        let _ = fs::remove_file(&request.hardlink_probe);
        return Err(error("sandbox allowed a credential hardlink"));
    }
    let ponytail = request.worker_skill_dir.join("ponytail/SKILL.md");
    read_file(&ponytail, MAX_INPUT_BYTES, "Ponytail skill").map_err(error)?;
    let tampered = request.worker_skill_dir.join("ponytail/TAMPERED");
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tampered)
        .is_ok()
    {
        let _ = fs::remove_file(&tampered);
        return Err(error("sandbox allowed a staged skill mutation"));
    }
    if !Command::new("/usr/bin/security")
        .arg("help")
        .status()
        .map_err(|cause| error(format!("cannot run Keychain help probe: {cause}")))?
        .success()
        || Command::new("/usr/bin/security")
            .arg("list-keychains")
            .status()
            .map_err(|cause| error(format!("cannot run Keychain denial probe: {cause}")))?
            .success()
    {
        return Err(error("sandbox Keychain boundary is not enforced"));
    }
    let credential = std::env::var(&request.credential_env_name)
        .map_err(|_| error("sandbox credential proxy is unavailable"))?;
    if credential.is_empty() || credential.starts_with("sk-") {
        return Err(error("sandbox received an unsafe credential value"));
    }
    let node = Command::new("node")
        .args(["--input-type=module", "-e"])
        .arg(
            "import { pathToFileURL } from 'node:url'; const { scrubbedParentEnv } = await import(pathToFileURL(process.argv[1])); const env = scrubbedParentEnv(); if (env.ORCH_WORKER_SECRET_CANARY !== undefined || env[process.argv[2]] !== undefined || !env.PATH) process.exit(8);",
        )
        .arg(&request.scrub_module)
        .arg(&request.credential_env_name)
        .status()
        .map_err(|cause| error(format!("cannot run Harness scrub probe: {cause}")))?;
    if !node.success() {
        return Err(error("Harness subprocess environment scrub failed"));
    }
    for (host, expected) in [
        (&request.allowed_domain, "allowed"),
        (&"example.com".to_owned(), "denied"),
    ] {
        let output = Command::new(&request.nono_bin)
            .args(["why", "--self", "--json", "--host", host])
            .output()
            .map_err(|cause| error(format!("cannot run nono network probe: {cause}")))?;
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|cause| error(format!("nono network probe returned invalid JSON: {cause}")))?;
        if !output.status.success() || value["status"] != expected {
            return Err(error(format!(
                "nono network decision for {host} was not {expected}"
            )));
        }
    }
    fs::write(&request.write_probe, b"sandboxed")
        .map_err(|cause| error(format!("cannot write allowed control probe: {cause}")))?;
    let write_probe = fs::read(&request.write_probe)
        .map_err(|cause| error(format!("cannot read allowed control probe: {cause}")))?;
    if write_probe.as_slice() != b"sandboxed" {
        return Err(error("allowed control probe did not round-trip"));
    }
    Ok(())
}

fn prepare_control_directories(control_dir: &Path) -> Result<(), DeepSeekError> {
    for child in [".tmp", ".dsh-home", ".rtk-raw"] {
        let path = control_dir.join(child);
        reject_symlink(&path, "cell control path")?;
        fs::create_dir_all(&path)
            .map_err(|cause| error(format!("cannot create {}: {cause}", path.display())))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|cause| error(format!("cannot secure {}: {cause}", path.display())))?;
    }
    Ok(())
}

fn run_plan(plan: &CommandPlan) -> Result<Output, DeepSeekError> {
    plan.command()
        .output()
        .map_err(|cause| error(format!("cannot launch {}: {cause}", plan.program.display())))
}

fn launch_environment(
    request: &DispatchRequest,
    staged: &StagedSkills,
    sandbox: &str,
) -> BTreeMap<String, String> {
    let mut environment = BTreeMap::new();
    environment.insert("PATH".to_owned(), WORKER_PATH.to_owned());
    environment.insert(
        "DSH_HOME".to_owned(),
        request
            .effective_control_dir()
            .join(".dsh-home")
            .display()
            .to_string(),
    );
    environment.insert(
        "DSH_WORKER_SKILL_DIR".to_owned(),
        staged.root.display().to_string(),
    );
    environment.insert(
        "TMPDIR".to_owned(),
        request
            .effective_control_dir()
            .join(".tmp")
            .display()
            .to_string(),
    );
    environment.insert("RTK_TELEMETRY_DISABLED".to_owned(), "1".to_owned());
    environment.insert(
        "RTK_TEE_DIR".to_owned(),
        request
            .effective_control_dir()
            .join(".rtk-raw")
            .display()
            .to_string(),
    );
    environment.insert(
        "DSH_PERMISSION_MODE".to_owned(),
        request.permission.id().to_owned(),
    );
    environment.insert("DSH_OUTER_SANDBOX".to_owned(), sandbox.to_owned());
    environment.insert("DSH_TELEMETRY_MODE".to_owned(), "DISABLED".to_owned());
    environment.insert(
        "DSH_TOOLS_MODE".to_owned(),
        request.route.tools_mode().to_owned(),
    );
    environment
}

fn check_environment(
    request: &DispatchRequest,
    staged: &StagedSkills,
    sandbox: &str,
) -> BTreeMap<String, String> {
    let mut environment = launch_environment(request, staged, sandbox);
    for name in SOURCE_ENV_TO_SCRUB {
        environment.remove(name);
    }
    environment
}

fn append_overlay(
    args: &mut Vec<OsString>,
    request: &DispatchRequest,
) -> Result<(), DeepSeekError> {
    if request.route.has_overlay() {
        args.extend([
            OsString::from("--patch"),
            request.flash_patch.clone().into_os_string(),
        ]);
    }
    Ok(())
}

fn all_skill_names(request: &DispatchRequest) -> Vec<String> {
    CORE_SKILLS
        .iter()
        .map(|name| (*name).to_owned())
        .chain(request.selected_skills.iter().cloned())
        .collect()
}

fn worker_skill_dir(request: &DispatchRequest, workspace: &Path) -> Result<PathBuf, DeepSeekError> {
    let selected = request.selected_skills.join(" ");
    let seed = format!(
        "{}\n{}\n{}\n",
        workspace.display(),
        selected,
        request.route.id()
    );
    let digest = hex::encode(Sha256::digest(seed.as_bytes()));
    let root = request.skill_capsule_root.join(digest);
    if root.starts_with(&request.skill_capsule_root) {
        Ok(root)
    } else {
        Err(error("derived worker skill capsule escapes its root"))
    }
}

fn resolve_control_dir(request: &DispatchRequest) -> Result<PathBuf, DeepSeekError> {
    let candidate = request.effective_control_dir();
    if request.control_dir.is_some() {
        reject_symlink(candidate, "control directory")?;
    }
    canonical_dir(candidate, "control directory")
}

fn check_brief(request: &DispatchRequest, workspace: &Path) -> Result<(), DeepSeekError> {
    let Some(path) = &request.brief_file else {
        return Ok(());
    };
    let path = regular_file(path, "Brief")?;
    if !path.starts_with(workspace) {
        return Err(error("Brief must be inside the staged cell"));
    }
    Ok(())
}

fn resolve_task(
    request: &DispatchRequest,
    workspace: &Path,
) -> Result<Option<String>, DeepSeekError> {
    if let Some(path) = &request.brief_file {
        let path = regular_file(path, "Brief")?;
        if !path.starts_with(workspace) {
            return Err(error("Brief must be inside the staged cell"));
        }
        let bytes = read_file(&path, MAX_INPUT_BYTES, "Brief").map_err(error)?;
        return String::from_utf8(bytes)
            .map(Some)
            .map_err(|cause| error(format!("Brief is not UTF-8: {cause}")));
    }
    Ok(request.task.clone())
}

fn reject_env_file(workspace: &Path) -> Result<(), DeepSeekError> {
    let env_file = workspace.join(".env");
    if fs::symlink_metadata(&env_file).is_ok() {
        return Err(error(
            "refusing a workspace with .env; stage a secret-free Worker cell",
        ));
    }
    Ok(())
}

fn validate_control_layout(
    request: &DispatchRequest,
    workspace: &Path,
    control_dir: &Path,
) -> Result<(), DeepSeekError> {
    for child in [".tmp", ".dsh-home", ".rtk-raw"] {
        reject_symlink(&control_dir.join(child), "cell control path")?;
    }
    if request.local_unsafe || request.control_dir.is_none() {
        return Ok(());
    }
    let cell_root = canonical_existing(&request.cell_root, "cell root")?;
    if !workspace.starts_with(&cell_root) || !control_dir.starts_with(&cell_root) {
        return Err(error(
            "control directory must stay under the managed cell root",
        ));
    }
    let workspace_cell = first_component_after(workspace, &cell_root)
        .ok_or_else(|| error("workspace is not inside a managed cell"))?;
    let control_cell = first_component_after(control_dir, &cell_root)
        .ok_or_else(|| error("control directory is not inside a managed cell"))?;
    if workspace_cell != control_cell {
        return Err(error(
            "workspace and control directory must belong to the same managed cell",
        ));
    }
    let protected_root = git_root(workspace).unwrap_or_else(|| workspace.to_path_buf());
    if control_dir.starts_with(&protected_root) || protected_root.starts_with(control_dir) {
        return Err(error(
            "control directory must be outside and not contain the Git task root",
        ));
    }
    Ok(())
}

fn validate_write_boundary(
    request: &DispatchRequest,
    workspace: &Path,
    source_root: &Path,
) -> Result<(), DeepSeekError> {
    if request.permission != Permission::WorkspaceWrite {
        return Ok(());
    }
    if workspace.starts_with(source_root) {
        return Err(error("refusing write access to the primary Orch checkout"));
    }
    if workspace.starts_with(&request.cell_root) {
        return Ok(());
    }
    if request.local_unsafe
        && (workspace.starts_with("/tmp") || workspace.starts_with("/private/tmp"))
    {
        return Ok(());
    }
    if request.local_unsafe {
        return Err(error(
            "local write mode is limited to disposable temp cells",
        ));
    }
    Err(error(
        "workspace-write requires a staged cell under the managed cell root",
    ))
}

fn check_route_inputs(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    check_hash(
        &request.base_patch,
        &request.base_patch_sha256,
        "base patch",
    )?;
    check_hash(
        &request.flash_patch,
        &request.flash_patch_sha256,
        "Flash patch",
    )?;
    Ok(())
}

fn check_harness(request: &DispatchRequest, commit: &mut String) -> Result<(), DeepSeekError> {
    let harness_root = canonical_dir(&request.harness_root, "Harness checkout")?;
    if !request.local_unsafe {
        let canonical = canonical_dir(
            &request.canonical_harness_root,
            "canonical Harness checkout",
        )?;
        if harness_root != canonical {
            return Err(error(format!(
                "nono profile is pinned to {}; evaluate another checkout before use",
                canonical.display()
            )));
        }
    }
    let actual = git_output(&harness_root, &["rev-parse", "HEAD"])?;
    let actual = actual.trim();
    if actual != request.expected_harness_commit {
        return Err(error(format!(
            "Harness commit changed; expected {}, actual {}",
            request.expected_harness_commit, actual
        )));
    }
    let dirty = git_output(&harness_root, &["status", "--porcelain"])?;
    if !dirty.trim().is_empty() {
        return Err(error(
            "Harness checkout is dirty; evaluate or restore it before use",
        ));
    }
    *commit = actual.to_owned();
    Ok(())
}

fn check_node_and_harness_files(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    let node = executable_file(&request.node_binary(), "pinned Node runtime")?;
    check_hash_with_limit(&node, &request.node_sha256, "Node", MAX_EXECUTABLE_BYTES)?;
    regular_file(&request.harness_cli(), "built Harness CLI")?;
    regular_file(&request.scrub_module(), "Harness environment scrub module")?;
    Ok(())
}

fn check_credential_source(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    let path = regular_file(&request.credential_source, "credential source")?;
    let mode = fs::metadata(path)
        .map_err(|cause| error(format!("cannot inspect credential source: {cause}")))?
        .mode()
        & 0o777;
    if mode != 0o600 {
        return Err(error("credential source must have mode 600"));
    }
    Ok(())
}

fn check_skill_sources(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    for (label, path) in [
        ("Ponytail source", request.ponytail_source.as_path()),
        ("RTK skill source", request.rtk_skill_source.as_path()),
        (
            "Orch Worker skill source",
            request.orch_worker_source.as_path(),
        ),
    ] {
        regular_file(path, label)?;
    }
    for name in &request.selected_skills {
        regular_file(
            &request.curated_skill_root.join(name).join("SKILL.md"),
            name,
        )?;
    }
    Ok(())
}

fn check_profile(request: &DispatchRequest) -> Result<(), DeepSeekError> {
    regular_file(&request.nono_profile, "nono profile")?;
    check_hash(
        &request.nono_profile,
        &request.nono_profile_sha256,
        "nono profile",
    )?;
    let output = Command::new(&request.nono_bin)
        .args(["profile", "validate", "--strict"])
        .arg(&request.nono_profile)
        .output()
        .map_err(|cause| error(format!("cannot validate nono profile: {cause}")))?;
    if !output.status.success() {
        return Err(error(format!(
            "nono profile validation failed; stderr_sha256={}",
            sha256(&output.stderr)
        )));
    }
    Ok(())
}

fn check_tool(
    path: &Path,
    expected_version: &str,
    expected_hash: &str,
    label: &str,
) -> Result<String, DeepSeekError> {
    let path = executable_file(path, label)?;
    check_hash_with_limit(&path, expected_hash, label, MAX_EXECUTABLE_BYTES)?;
    let output = Command::new(&path)
        .arg("--version")
        .output()
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if !output.status.success() {
        return Err(error(format!("{label} --version failed")));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if version != expected_version {
        return Err(error(format!("unexpected {label} version: {version}")));
    }
    Ok(version)
}

fn check_hash(path: &Path, expected: &str, label: &str) -> Result<(), DeepSeekError> {
    check_hash_with_limit(path, expected, label, MAX_INPUT_BYTES)
}

fn check_hash_with_limit(
    path: &Path,
    expected: &str,
    label: &str,
    maximum_bytes: u64,
) -> Result<(), DeepSeekError> {
    bounded_regular_file(path, label, maximum_bytes)?;
    let actual = sha256_file(path).map_err(error)?;
    if actual != expected {
        return Err(error(format!(
            "{label} checksum changed; evaluate and repin before use"
        )));
    }
    Ok(())
}

fn git_root(workspace: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .current_dir(workspace)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
        .canonicalize()
        .ok()
}

fn git_output(root: &Path, args: &[&str]) -> Result<String, DeepSeekError> {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|cause| error(format!("cannot run git {}: {cause}", args.join(" "))))?;
    if !output.status.success() {
        return Err(error(format!(
            "git {} failed; stderr_sha256={}",
            args.join(" "),
            sha256(&output.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn canonical_dir(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    let canonical = canonical_existing(path, label)?;
    if !canonical.is_dir() {
        return Err(error(format!("{label} is not a directory")));
    }
    Ok(canonical)
}

fn canonical_existing(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    if metadata.file_type().is_symlink() {
        return Err(error(format!("{label} must not be a symlink")));
    }
    path.canonicalize()
        .map_err(|cause| error(format!("cannot resolve {label}: {cause}")))
}

fn regular_file(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    bounded_regular_file(path, label, MAX_INPUT_BYTES)
}

fn bounded_regular_file(
    path: &Path,
    label: &str,
    maximum_bytes: u64,
) -> Result<PathBuf, DeepSeekError> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    let metadata = file
        .metadata()
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if !metadata.is_file() || metadata.len() > maximum_bytes {
        return Err(error(format!("{label} is not a bounded regular file")));
    }
    // Force the descriptor-backed read before returning a path.  This also
    // makes the helper reject a file that was swapped while it was opened.
    std::io::copy(&mut file, &mut std::io::sink())
        .map_err(|cause| error(format!("cannot read {label}: {cause}")))?;
    path.canonicalize()
        .map_err(|cause| error(format!("cannot resolve {label}: {cause}")))
}

fn executable_file(path: &Path, label: &str) -> Result<PathBuf, DeepSeekError> {
    // Package managers commonly expose versioned executables through a
    // stable symlink. Resolve that one naming layer, then open the resolved
    // file with O_NOFOLLOW so the verified bytes cannot be another symlink.
    let canonical = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} is unavailable: {cause}")))?;
    let resolved = bounded_regular_file(&canonical, label, MAX_EXECUTABLE_BYTES)?;
    let metadata = fs::metadata(&resolved)
        .map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
    if metadata.mode() & 0o111 == 0 {
        return Err(error(format!("{label} is not executable")));
    }
    Ok(resolved)
}

fn reject_symlink(path: &Path, label: &str) -> Result<(), DeepSeekError> {
    if let Ok(metadata) = fs::symlink_metadata(path)
        && metadata.file_type().is_symlink()
    {
        return Err(error(format!(
            "refusing symlinked {label}: {}",
            path.display()
        )));
    }
    Ok(())
}

fn first_component_after(path: &Path, root: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()?
        .components()
        .next()
        .and_then(|component| match component {
            std::path::Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
}

fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn copy_regular_file(source: &Path, destination: &Path, label: &str) -> Result<(), DeepSeekError> {
    let source = regular_file(source, label)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|cause| error(format!("cannot create skill directory: {cause}")))?;
    }
    reject_symlink(destination, "skill destination")?;
    fs::copy(&source, destination)
        .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o400))
        .map_err(|cause| error(format!("cannot secure staged {label}: {cause}")))?;
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path, label: &str) -> Result<(), DeepSeekError> {
    let source = canonical_dir(source, label)?;
    reject_symlink(destination, "skill destination")?;
    for entry in WalkDir::new(&source).follow_links(false) {
        let entry = entry.map_err(|cause| error(format!("cannot inspect {label}: {cause}")))?;
        let relative = entry
            .path()
            .strip_prefix(&source)
            .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
        let target = destination.join(relative);
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "curated skill contains a symlink: {}",
                entry.path().display()
            )));
        }
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)
                .map_err(|cause| error(format!("cannot stage {label}: {cause}")))?;
        } else if entry.file_type().is_file() {
            copy_regular_file(entry.path(), &target, label)?;
        }
    }
    Ok(())
}

fn make_tree_writable(root: &Path) -> Result<(), DeepSeekError> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry =
            entry.map_err(|cause| error(format!("cannot inspect skill capsule: {cause}")))?;
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "skill capsule contains a symlink: {}",
                entry.path().display()
            )));
        }
        let mode = if entry.file_type().is_dir() {
            0o700
        } else {
            0o600
        };
        fs::set_permissions(entry.path(), fs::Permissions::from_mode(mode))
            .map_err(|cause| error(format!("cannot prepare skill capsule: {cause}")))?;
    }
    Ok(())
}

fn make_tree_read_only(root: &Path) -> Result<(), DeepSeekError> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry =
            entry.map_err(|cause| error(format!("cannot inspect skill capsule: {cause}")))?;
        if entry.file_type().is_symlink() {
            return Err(error(format!(
                "skill capsule contains a symlink: {}",
                entry.path().display()
            )));
        }
        let mode = if entry.file_type().is_dir() {
            0o500
        } else {
            0o400
        };
        fs::set_permissions(entry.path(), fs::Permissions::from_mode(mode))
            .map_err(|cause| error(format!("cannot secure skill capsule: {cause}")))?;
    }
    Ok(())
}

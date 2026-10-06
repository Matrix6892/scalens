//! A bounded admission and pruning budget for Scalens Cargo build caches.
//!
//! This is an admission and pruning checkpoint that runs once, before a new
//! durable job is dispatched. It is deliberately **not** a continuous hard
//! quota of an already running process: nothing here watches, throttles or
//! interrupts a build that has already started.
//!
//! Only two things are ever removed: the exact relative Cargo target locations
//! of a bridge-owned worktree whose durable job is terminal. Worktrees, source
//! trees, `.git`, receipts, Git registrations and the source checkout's own
//! target are never removed by this module. Worktree retention is independent
//! of the disposable-cache lifecycle.
//!
//! Every unknown stays visible. An unreadable size is reported as unknown and
//! blocks, never as zero, and a directory without Cargo's exact cache marker is
//! preserved instead of being guessed to be a cache.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::held_lock::HeldLock;
use fs2::FileExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::opus::error::BridgeError;
use crate::opus::jobs;
use crate::opus::profile::StoredEvent;

pub mod cells;

type Result<T> = std::result::Result<T, BridgeError>;

pub const DEFAULT_CACHE_BUDGET_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub const DEFAULT_DISK_RESERVE_BYTES: u64 = 12 * 1024 * 1024 * 1024;
pub const DEFAULT_JOB_HEADROOM_BYTES: u64 = 1024 * 1024 * 1024;

/// Exactly Cargo's cache directory tag signature.
///
/// A directory whose `CACHEDIR.TAG` is missing or different is not a Cargo
/// cache as far as this module is concerned. Existing markers are only read;
/// controller self-check may initialize one in a newly created empty target.
const CARGO_MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// The only relative locations a Scalens Cargo cache is looked for.
///
/// An arbitrary directory named `target` somewhere else is never a candidate.
const TARGET_LOCATIONS: [&str; 2] = ["target", "apps/session-command-center-preview/target"];

/// The controller lease, deliberately beside the state directory rather than
/// inside any cache.
///
/// A lock file inside `target` is unlinked by the very deletion it is supposed
/// to guard, and a new lock can then be taken on the recreated path while the
/// old, still locked inode lives on. This file is never a deletion candidate,
/// so its identity cannot change underneath a holder.
const LEASE_FILE: &str = "execution.lease";

/// A journal longer than this is not read to the end, so its ownership evidence
/// is reported as incomplete instead of silently partial.
const MAX_EVENT_BYTES: u64 = 64 * 1024 * 1024;

/// The explicit budget a caller applies. Root's tests and CLI pass their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheBudget {
    pub cache_bytes: u64,
    pub disk_reserve_bytes: u64,
    pub job_headroom_bytes: u64,
}

impl Default for CacheBudget {
    fn default() -> Self {
        Self {
            cache_bytes: DEFAULT_CACHE_BUDGET_BYTES,
            disk_reserve_bytes: DEFAULT_DISK_RESERVE_BYTES,
            job_headroom_bytes: DEFAULT_JOB_HEADROOM_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Admit,
    Block,
}

impl Admission {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admit => "admit",
            Self::Block => "block",
        }
    }
}

/// Why a measured cache is or is not a removal candidate.
///
/// `UnknownMarker` and `UnknownBytes` are two different unknowns and are kept
/// apart on purpose: the first is an unknown *identity*, which is preserved,
/// the second is an unknown *size*, which also blocks accounting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheClass {
    Prunable,
    ActiveJob,
    ActiveExecution,
    ActiveBuild,
    Unregistered,
    UnknownOwner,
    UnknownMarker,
    UnknownBytes,
    SymlinkRefused,
    ProtectedSourceRoot,
    OtherProject,
}

impl CacheClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Prunable => "prunable",
            Self::ActiveJob => "active_job",
            Self::ActiveExecution => "active_execution",
            Self::ActiveBuild => "active_build",
            Self::Unregistered => "unregistered",
            Self::UnknownOwner => "unknown_owner",
            Self::UnknownMarker => "unknown_marker",
            Self::UnknownBytes => "unknown_bytes",
            Self::SymlinkRefused => "symlink_refused",
            Self::ProtectedSourceRoot => "protected_source_root",
            Self::OtherProject => "other_project",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheEntry {
    pub path: PathBuf,
    pub class: CacheClass,
    pub reason: String,
    /// `None` is an unreadable size, never a zero-sized cache.
    pub measured_bytes: Option<u64>,
    pub newest_modified: Option<SystemTime>,
    /// Whether this cache counts against this request's project budget.
    pub in_scope: bool,
}

/// What one removal actually consumed, as measured immediately before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal {
    pub path: PathBuf,
    pub measured_bytes: u64,
}

/// Which project this request's cache budget applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceScope {
    Project,
    NoProject,
    Unresolved,
}

impl SourceScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::NoProject => "no_project",
            Self::Unresolved => "unresolved",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Binding {
    Project(PathBuf),
    NoProject,
    Unresolved(String),
}

/// The complete, structured accounting a caller acts on.
#[derive(Clone, Debug)]
pub struct CachePlan {
    pub budget: CacheBudget,
    pub source_scope: SourceScope,
    pub source_root: Option<PathBuf>,
    pub measured_cache_bytes: u64,
    pub free_disk_bytes: Option<u64>,
    pub free_disk_bytes_after: Option<u64>,
    pub entries: Vec<CacheEntry>,
    pub unknown_cache_paths: Vec<PathBuf>,
    pub removed: Vec<Removal>,
    pub decision: Admission,
    pub block_reasons: Vec<String>,
    pub unmet_cache_bytes: u64,
    pub unmet_disk_bytes: u64,
    pub root_action: Option<String>,
}

impl CachePlan {
    pub fn to_json(&self) -> Value {
        json!({
            "schema": 1,
            "kind": "admission_pruning_checkpoint",
            "note": "An admission and pruning budget checked before one new job is dispatched. This is not a continuous hard quota of an already running process.",
            "decision": self.decision.as_str(),
            "block_reasons": self.block_reasons,
            "source_scope": self.source_scope.as_str(),
            "source_root": self.source_root.as_deref().map(text),
            "budget": {
                "cache_bytes": self.budget.cache_bytes,
                "disk_reserve_bytes": self.budget.disk_reserve_bytes,
                "job_headroom_bytes": self.budget.job_headroom_bytes,
            },
            "measured_cache_bytes": self.measured_cache_bytes,
            "free_disk_bytes": self.free_disk_bytes,
            "free_disk_bytes_after": self.free_disk_bytes_after,
            "unmet_cache_bytes": self.unmet_cache_bytes,
            "unmet_disk_bytes": self.unmet_disk_bytes,
            "unknown_cache_paths": self.unknown_cache_paths.iter().map(|path| text(path)).collect::<Vec<_>>(),
            "entries": self.entries.iter().map(|entry| json!({
                "path": text(&entry.path),
                "class": entry.class.as_str(),
                "reason": entry.reason,
                "measured_bytes": entry.measured_bytes,
                "in_scope": entry.in_scope,
            })).collect::<Vec<_>>(),
            "removed": self.removed.iter().map(|removal| json!({
                "path": text(&removal.path),
                "measured_bytes": removal.measured_bytes,
            })).collect::<Vec<_>>(),
            "removed_bytes_note": "Summed file bytes are a conservative estimate of the cache size, not exact physically reclaimed disk space. Compare free_disk_bytes with free_disk_bytes_after for the observed effect.",
            "root_action": self.root_action,
        })
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub(crate) fn io(message: impl std::fmt::Display) -> BridgeError {
    BridgeError::internal(message.to_string())
}

/// Hold the shared side of the controller execution lease.
///
/// Root wraps the actual provider execution with this, so a synchronous
/// delegation and a durable job both hold it for as long as either may be
/// writing into a cache. Many executions hold it at once. The collector takes
/// the exclusive side and therefore cannot run while any execution is live.
///
/// The returned file is the guard: the lease lasts exactly as long as it is
/// alive. It is never a deletion candidate, so unlinking a cache cannot leave
/// two holders on two different inodes of the same path.
pub fn execution_lease(state_dir: &Path) -> Result<HeldLock> {
    let file = open_lease(state_dir, true)?;
    FileExt::try_lock_shared(&file).map_err(|cause| {
        BridgeError::new(
            "execution_lease_unavailable",
            format!("The build-cache collector currently owns the state directory: {cause}"),
            "Retry the execution once the collector has released the lease. Never delete caches to make room for it.",
        )
    })?;
    Ok(HeldLock::new(file))
}

/// One session owner across synchronous calls, durable jobs and processes.
///
/// The stable lock file also holds a synced unfinished invocation. OS unlock
/// after owner death does not prove its children stopped, so a nonempty marker
/// refuses resumption. Only the owner that finishes all work may clear it;
/// dropping the guard, including panic unwinding, never clears uncertainty.
pub(crate) fn session_execution_lease(
    state_dir: &Path,
    session_id: Uuid,
    invocation_id: Uuid,
) -> Result<HeldLock> {
    let unavailable = |cause: String| {
        BridgeError::new(
            "session_execution_lock_unavailable",
            cause,
            "Inspect the session lease with Root. Unknown locking state never permits execution.",
        )
    };
    let state = fs::canonicalize(state_dir).map_err(|cause| unavailable(cause.to_string()))?;
    let digest = hex::encode(Sha256::digest(session_id.as_bytes()));
    let path = state.join("leases").join(format!("session-{digest}.lease"));
    let file = open_scoped_lease(&path, true)
        .map_err(|cause| unavailable(cause.to_string()))?
        .ok_or_else(|| unavailable("Cannot create the session lease".into()))?;
    let metadata = file
        .metadata()
        .map_err(|cause| unavailable(cause.to_string()))?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(unavailable(
            "Session lease is not a singly linked regular file".into(),
        ));
    }
    match FileExt::try_lock_exclusive(&file) {
        Ok(()) => {}
        Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => {
            return Err(BridgeError::new(
                "session_execution_in_progress",
                format!("Session {session_id} already has an execution owner."),
                "Wait for its execution and cleanup to finish. Do not submit a second request for this session.",
            ));
        }
        Err(cause) => return Err(unavailable(cause.to_string())),
    }
    let guard = HeldLock::new(file);
    if guard
        .file()
        .metadata()
        .map_err(|cause| unavailable(cause.to_string()))?
        .len()
        != 0
    {
        return Err(BridgeError::new(
            "session_execution_unresolved",
            format!(
                "Session {session_id} has an unfinished invocation; child cleanup is unproven."
            ),
            "Root must investigate the prior owner and its children. Never delete the lease or retry this session automatically.",
        ));
    }
    let marker = serde_json::to_vec(&json!({
        "contract": "scalens.session-execution.v1",
        "session_id": session_id,
        "invocation_id": invocation_id,
        "owner_pid": std::process::id(),
    }))
    .map_err(|cause| unavailable(cause.to_string()))?;
    let mut file = guard.file();
    file.write_all(&marker)
        .and_then(|()| file.sync_all())
        .and_then(|()| File::open(path.parent().expect("lease parent"))?.sync_all())
        .and_then(|()| File::open(&state)?.sync_all())
        .map_err(|cause| unavailable(cause.to_string()))?;
    Ok(guard)
}

/// Clear only after provider cleanup, history, evidence and self-check return.
pub(crate) fn finish_session_execution(guard: &HeldLock) -> Result<()> {
    guard
        .file()
        .set_len(0)
        .and_then(|()| guard.file().sync_all())
        .map_err(|cause| {
            BridgeError::new(
                "session_execution_unresolved",
                format!("Session completion could not be persisted: {cause}"),
                "Root must inspect the session lease; do not repeat the invocation.",
            )
        })
}

/// An execution holds this shared lease from before using one worktree until
/// all provider and worktree work has returned.
pub fn worktree_execution_lease(state_dir: &Path, worktree: &Path) -> Result<HeldLock> {
    let file = open_worktree_lease(state_dir, worktree, true)?
        .ok_or_else(|| io("Cannot create the worktree lease"))?;
    FileExt::try_lock_shared(&file).map_err(|cause| {
        BridgeError::new(
            "execution_lease_unavailable",
            format!("The build-cache collector owns this worktree lease: {cause}"),
            "Retry after the collector releases the worktree lease.",
        )
    })?;
    Ok(HeldLock::new(file))
}

/// Try to exclude executions from one worktree while its cache is rechecked
/// and removed. The lease file survives cache deletion.
pub fn worktree_collector_lease(state_dir: &Path, worktree: &Path) -> Result<HeldLock> {
    let file = open_worktree_lease(state_dir, worktree, true)?
        .ok_or_else(|| io("Cannot create the worktree lease"))?;
    FileExt::try_lock_exclusive(&file).map_err(|cause| {
        BridgeError::new(
            "execution_in_progress",
            format!("An execution holds this worktree lease: {cause}"),
            "Let this worktree's execution finish before collecting its cache.",
        )
    })?;
    Ok(HeldLock::new(file))
}

/// A controller-only self-check target. Its leases outlive the whole recipe;
/// the exclusive build lease is separate from Cargo's own locks inside target.
pub(crate) struct SelfCheckCache {
    pub(crate) target: PathBuf,
    _controller: HeldLock,
    _worktree: HeldLock,
    _build: HeldLock,
}

/// Reuse only an ignored target of a durably attributed bridge worktree.
/// Uncertain ownership, unsafe paths, budget pressure or contention preserves
/// everything and lets the caller use its existing fresh invocation target.
pub(crate) fn self_check_cache(state_dir: &Path, worktree: &Path) -> Option<SelfCheckCache> {
    let state = fs::canonicalize(state_dir).ok()?;
    let canonical = fs::canonicalize(worktree).ok()?;
    if canonical != worktree || !bridge_worktrees(&state).contains(&canonical) {
        return None;
    }
    let Attribution::Known(source) = ownership(&state).ok()?.of(&canonical) else {
        return None;
    };
    if source == canonical {
        return None;
    }
    let root = crate::trusted_git::command(&canonical)
        .ok()?
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !root.status.success()
        || fs::canonicalize(String::from_utf8(root.stdout).ok()?.trim()).ok()? != canonical
    {
        return None;
    }
    // Journal attribution alone must not adopt a directory from another Git
    // owner that happens to be placed under the bridge's worktree parent.
    let common = |root: &Path| {
        let output = crate::trusted_git::command(root)
            .ok()?
            .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .output()
            .ok()?;
        output.status.success().then_some(())?;
        fs::canonicalize(String::from_utf8(output.stdout).ok()?.trim()).ok()
    };
    if common(&source)? != common(&canonical)? {
        return None;
    }
    // A target that is source content would change the delivered diff. Never
    // add an ignore rule or use a source/acceptance checkout's own cache here.
    let ignored = crate::trusted_git::command(&canonical)
        .ok()?
        .args(["check-ignore", "--quiet", "--", "target/"])
        .output()
        .ok()?;
    if !ignored.status.success() {
        return None;
    }
    let controller = execution_lease(&state).ok()?;
    let worktree_lease = worktree_execution_lease(&state, &canonical).ok()?;
    let build_path = worktree_lease_path(&state, &canonical)
        .ok()?
        .with_extension("self-check.lease");
    let build = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(build_path)
        .ok()?;
    FileExt::try_lock_exclusive(&build).ok()?;
    let build = HeldLock::new(build);
    // No enforcement or deletion here: normal job admission owns collection.
    if plan(&state, Some(&source), CacheBudget::default())
        .ok()?
        .decision
        != Admission::Admit
    {
        return None;
    }
    let target = canonical.join(TARGET_LOCATIONS[0]);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            let marker = fs::symlink_metadata(target.join("CACHEDIR.TAG")).ok()?;
            if !marker.is_file() || marker.file_type().is_symlink() || !has_cargo_marker(&target) {
                return None;
            }
        }
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
            fs::DirBuilder::new().mode(0o700).create(&target).ok()?;
            let mut marker = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(target.join("CACHEDIR.TAG"))
                .ok()?;
            writeln!(
                marker,
                "{CARGO_MARKER}\n# controller self-check Cargo cache"
            )
            .ok()?;
            marker.sync_all().ok()?;
        }
        _ => return None,
    }
    Some(SelfCheckCache {
        target,
        _controller: controller,
        _worktree: worktree_lease,
        _build: build,
    })
}

fn worktree_lease_path(state_dir: &Path, worktree: &Path) -> Result<PathBuf> {
    let canonical = match fs::canonicalize(worktree) {
        Ok(path) => path,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
            let parent = worktree
                .parent()
                .ok_or_else(|| io("Missing worktree parent"))?;
            fs::canonicalize(parent).map_err(io)?.join(
                worktree
                    .file_name()
                    .ok_or_else(|| io("Missing worktree name"))?,
            )
        }
        Err(cause) => return Err(io(format!("Worktree path cannot be resolved: {cause}"))),
    };
    let digest = hex::encode(Sha256::digest(canonical.as_os_str().as_encoded_bytes()));
    Ok(canonical_state(state_dir)
        .join("leases")
        .join(format!("{digest}.lease")))
}

fn open_worktree_lease(state_dir: &Path, worktree: &Path, create: bool) -> Result<Option<File>> {
    let path = worktree_lease_path(state_dir, worktree)?;
    open_scoped_lease(&path, create)
}

fn open_scoped_lease(path: &Path, create: bool) -> Result<Option<File>> {
    let directory = path.parent().ok_or_else(|| io("Missing lease directory"))?;
    if create {
        fs::create_dir_all(directory).map_err(io)?;
    }
    match fs::symlink_metadata(directory) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
        Err(cause) if !create && cause.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(_) => return Err(io("Lease directory is not a plain directory")),
        Err(cause) => return Err(io(cause)),
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path);
    match file {
        Ok(file) => Ok(Some(file)),
        Err(cause) if !create && cause.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(cause) => Err(io(format!(
            "{} cannot be inspected: {cause}",
            path.display()
        ))),
    }
}

fn worktree_execution_active(state_dir: &Path, worktree: &Path) -> Result<bool> {
    let Some(file) = open_worktree_lease(state_dir, worktree, false)? else {
        return Ok(false);
    };
    match FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(false),
        Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => Ok(true),
        Err(cause) => Err(io(format!("Worktree lease cannot be inspected: {cause}"))),
    }
}

/// The collector side. Held across the whole ownership and activity recheck and
/// across every removal, in addition to `jobs/submit.lock`.
fn collector_lease(state_dir: &Path) -> Result<HeldLock> {
    let file = open_lease(state_dir, true)?;
    FileExt::try_lock_exclusive(&file).map_err(|cause| {
        BridgeError::new(
            "execution_in_progress",
            format!("A provider execution holds the lease: {cause}"),
            "Let the execution finish. Caches stay until no execution can be writing into them.",
        )
    })?;
    Ok(HeldLock::new(file))
}

fn open_lease(state_dir: &Path, create: bool) -> Result<File> {
    let path = state_dir.join(LEASE_FILE);
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .mode(0o600)
        // A lease reached through a symlink is somebody else's lock.
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)
        .map_err(io)
}

/// Whether a provider execution may be live, without creating or changing
/// anything: [`plan`] must leave the state directory exactly as it found it.
///
/// An absent lease is explicit absence. A lease that cannot be inspected is
/// unknown, and unknown counts as live.
fn execution_active(state_dir: &Path) -> Option<bool> {
    match fs::symlink_metadata(state_dir.join(LEASE_FILE)) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
        Ok(_) => match open_lease(state_dir, false) {
            Ok(file) => match FileExt::try_lock_exclusive(&file) {
                Ok(()) => Some(false),
                Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => Some(true),
                Err(_) => None,
            },
            Err(_) => None,
        },
    }
}

/// Read the profile journal without touching it.
///
/// `ProfileStore::read_events` initializes the state directory first, which
/// creates and re-modes it. A read-only plan must not do that, so the same file
/// is read directly here through the same [`StoredEvent`] contract.
///
/// The flag reports whether the journal was read completely. A missing file is
/// explicit absence and is complete. Anything unreadable, oversized or
/// unparseable is incomplete, and incomplete evidence never grants a deletion.
fn read_events(state: &Path) -> (Vec<StoredEvent>, bool) {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(state.join("events.jsonl"))
    {
        Ok(file) => file,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), true),
        Err(_) => return (Vec::new(), false),
    };
    let mut reader = BufReader::new(file.take(MAX_EVENT_BYTES));
    let mut events = Vec::new();
    let mut consumed: u64 = 0;
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(read) => consumed = consumed.saturating_add(read as u64),
            Err(_) => return (events, false),
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<StoredEvent>(trimmed) {
            Ok(event) => events.push(event),
            // A line this reader cannot understand is unknown ownership, not an
            // absent record.
            Err(_) => return (events, false),
        }
    }
    (events, consumed < MAX_EVENT_BYTES)
}

/// Read-only accounting. Nothing is removed, no lock is taken and no file,
/// directory or mode in the state directory is created or changed.
pub fn plan(
    state_dir: &Path,
    source_root: Option<&Path>,
    budget: CacheBudget,
) -> Result<CachePlan> {
    build(state_dir, &binding(source_root), budget)
}

/// Apply the budget: prune the oldest eligible inactive caches only until the
/// budget, its headroom and the free-disk requirement are satisfied.
///
/// This takes the same `jobs/submit.lock` a durable submission takes, so an
/// applying CLI cleanup and a durable admission never run at the same time.
pub fn enforce(
    state_dir: &Path,
    source_root: Option<&Path>,
    budget: CacheBudget,
) -> Result<CachePlan> {
    let _lock = jobs::submit_lock(state_dir)?;
    enforce_locked(state_dir, &binding(source_root), budget)
}

pub(crate) fn binding(source_root: Option<&Path>) -> Binding {
    match source_root {
        Some(root) => binding_for(root),
        None => Binding::NoProject,
    }
}

fn binding_for(candidate: &Path) -> Binding {
    match project_root(candidate) {
        Some(root) => Binding::Project(root),
        // An absent project directory is an unknown scope, never an empty one.
        None => Binding::Unresolved(format!(
            "{} does not exist, so this request's project cache scope is unknown",
            candidate.display()
        )),
    }
}

/// Which checkout a bridge worktree cache belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Attribution {
    Known(PathBuf),
    /// No evidence, unresolvable evidence, or evidence that disagrees. None of
    /// these ever grants a deletion.
    Unknown(String),
}

/// What the durable job records and the profile journal jointly say about the
/// bridge worktrees under one state directory.
struct Ownership {
    active_worktrees: BTreeSet<PathBuf>,
    unresolved_active: Option<String>,
    registered: BTreeSet<PathBuf>,
    attribution: BTreeMap<PathBuf, Attribution>,
}

impl Ownership {
    fn of(&self, worktree: &Path) -> Attribution {
        self.attribution.get(worktree).cloned().unwrap_or_else(|| {
            Attribution::Unknown(
                "no durable record names the checkout this cache belongs to".to_owned(),
            )
        })
    }
}

fn active_worktree_path(state: &Path, candidate: &Path) -> Result<PathBuf> {
    let path = fs::canonicalize(candidate).map_err(io)?;
    if path.parent() != Some(state.join("worktrees").as_path()) {
        return Err(io("Open job worktree is not a bridge worktree"));
    }
    Ok(path)
}

/// Resolve registration, activity and source attribution together.
///
/// A durable job record names both the worktree it used and the checkout it ran
/// against; the journal names the same pair for a worktree it created. Both
/// halves are read here so the path can never be used without its source.
fn ownership(state: &Path) -> Result<Ownership> {
    let records = jobs::records(state)?;
    let (events, journal_complete) = read_events(state);

    let mut sources: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    let mut delegation_path: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut session_paths: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for event in &events {
        if let StoredEvent::WorktreeCreated(created) = event {
            let path = canonical_or_owned(Path::new(&created.path));
            sources
                .entry(path.clone())
                .or_default()
                .insert(created.source_root.clone());
            delegation_path.insert(created.delegation_id.clone(), path.clone());
            session_paths
                .entry(created.session_id.clone())
                .or_default()
                .insert(path);
        }
    }

    let mut registered = BTreeSet::new();
    let mut active_worktrees = BTreeSet::new();
    let mut unresolved_active = None;
    for record in records.iter().filter(|record| record.terminal) {
        let mut paths = Vec::new();
        if let Some(path) = &record.worktree {
            paths.push(canonical_or_owned(Path::new(path)));
        }
        if let Some(delegation) = &record.delegation
            && let Some(path) = delegation_path.get(delegation)
        {
            paths.push(path.clone());
        }
        for path in paths {
            let recorded = sources.entry(path.clone()).or_default();
            // The record's own source travels with the record's own path.
            for source in &record.sources {
                recorded.insert(source.clone());
            }
            registered.insert(path);
        }
    }

    for record in records.iter().filter(|record| !record.terminal) {
        if !journal_complete {
            unresolved_active = Some(
                "the profile journal is incomplete while a durable job is open, so every worktree cache stays protected".to_owned(),
            );
            break;
        }
        let mut paths = BTreeSet::new();
        if let Some(path) = &record.worktree {
            match active_worktree_path(state, Path::new(path)) {
                Ok(path) => {
                    paths.insert(path);
                }
                Err(_) => {
                    unresolved_active = Some(format!(
                        "an open durable job names an unresolvable worktree {path}, so every worktree cache stays protected"
                    ));
                }
            }
        }
        if let Some(delegation) = &record.delegation
            && let Some(path) = delegation_path.get(delegation)
        {
            match active_worktree_path(state, path) {
                Ok(path) => {
                    paths.insert(path);
                }
                Err(_) => {
                    unresolved_active = Some(format!(
                        "an open durable job's delegation {delegation} names an unresolvable worktree, so every worktree cache stays protected"
                    ));
                }
            }
        }
        if let Some(session) = &record.session
            && let Some(recorded) = session_paths.get(session)
        {
            for path in recorded {
                match active_worktree_path(state, path) {
                    Ok(path) => {
                        paths.insert(path);
                    }
                    Err(_) => {
                        unresolved_active = Some(format!(
                            "an open durable job's session {session} names an unresolvable worktree, so every worktree cache stays protected"
                        ));
                    }
                }
            }
        }
        // A job with readable arguments and no session creates a new worktree
        // under a fresh delegation ID, so it can never write into an existing
        // one. Anything else must resolve.
        if paths.is_empty() && !record.fresh {
            unresolved_active = Some(
                "an open job's worktree cannot be resolved, so every worktree cache stays protected".to_owned(),
            );
        }
        active_worktrees.extend(paths);
    }

    let attribution = sources
        .into_iter()
        .map(|(path, recorded)| (path, attribute(&recorded, journal_complete)))
        .collect();
    Ok(Ownership {
        active_worktrees,
        unresolved_active,
        registered,
        attribution,
    })
}

/// One checkout, proven by every piece of evidence there is, or nothing.
fn attribute(sources: &BTreeSet<String>, journal_complete: bool) -> Attribution {
    if !journal_complete {
        return Attribution::Unknown(
            "the profile journal could not be read completely, so ownership is unknown".to_owned(),
        );
    }
    if sources.is_empty() {
        return Attribution::Unknown(
            "no durable record names the checkout this cache belongs to".to_owned(),
        );
    }
    let mut roots = BTreeSet::new();
    for source in sources {
        let Some(root) = project_root(Path::new(source)) else {
            return Attribution::Unknown(format!(
                "the recorded checkout {source} cannot be resolved, so ownership is unknown"
            ));
        };
        roots.insert(root);
    }
    let mut roots = roots.into_iter();
    match (roots.next(), roots.next()) {
        (Some(root), None) => Attribution::Known(root),
        _ => Attribution::Unknown(
            "the durable records disagree about which checkout this cache belongs to".to_owned(),
        ),
    }
}

/// The checkout a working directory belongs to, so a cache is never looked for
/// in a subdirectory while the real target sits at the repository root.
pub(crate) fn project_root(candidate: &Path) -> Option<PathBuf> {
    let start = fs::canonicalize(candidate).ok()?;
    let mut current = Some(start.as_path());
    while let Some(directory) = current {
        if directory.join(".git").exists() {
            return Some(directory.to_path_buf());
        }
        current = directory.parent();
    }
    Some(start)
}

/// Admit one new durable job, or refuse it before anything is dispatched.
///
/// The caller must already hold `jobs/submit.lock`; `jobs::start` does. The
/// seam is crate-private for exactly that reason: taking the same advisory lock
/// twice in one process would report the state as busy.
pub(crate) fn admit_new_job(state_dir: &Path, arguments: &Value) -> Result<CachePlan> {
    let plan = enforce_locked(
        state_dir,
        &request_binding(state_dir, arguments),
        CacheBudget::default(),
    )?;
    if plan.decision == Admission::Admit {
        return Ok(plan);
    }
    Err(BridgeError::with_detail_values(
        "cache_budget_exceeded",
        format!(
            "Build-cache admission refused: {}.",
            plan.block_reasons.join(", ")
        ),
        "Read the reported cache plan, release the space it names, then resubmit the same request key. No job, worker or provider call was created.",
        [("cache_plan", plan.to_json())],
    ))
}

/// What one session recorded as its own source.
enum SessionSource {
    Project(String),
    NoProject,
    Unknown(String),
}

/// The source a resumed session already recorded, read without mutating the
/// journal.
fn session_source(state_dir: &Path, session: &str) -> Option<SessionSource> {
    let (events, complete) = read_events(&canonical_state(state_dir));
    if !complete {
        return Some(SessionSource::Unknown(
            "the profile journal could not be read completely, so this session's project cache scope is unknown".to_owned(),
        ));
    }
    let mut recorded = None;
    for event in &events {
        match event {
            StoredEvent::Delegation(delegation) if delegation.session_id == session => {
                recorded = delegation
                    .worktree
                    .as_ref()
                    .map(|worktree| SessionSource::Project(worktree.source_root.clone()))
                    .or_else(|| {
                        delegation
                            .source_cwd
                            .clone()
                            .map(SessionSource::Project)
                            .or_else(|| {
                                (delegation.filesystem_access == "none")
                                    .then_some(SessionSource::NoProject)
                            })
                    })
                    .or(recorded);
            }
            StoredEvent::WorktreeCreated(created) if created.session_id == session => {
                recorded = Some(SessionSource::Project(created.source_root.clone()));
            }
            _ => {}
        }
    }
    recorded
}

/// The source of the CURRENT request, never of an arbitrary historic job.
fn request_binding(state_dir: &Path, arguments: &Value) -> Binding {
    if let Some(session) = arguments.get("session_id").and_then(Value::as_str) {
        // A resumed request keeps the source its own session recorded.
        match session_source(state_dir, session) {
            Some(SessionSource::Project(recorded)) => return binding_for(Path::new(&recorded)),
            Some(SessionSource::NoProject) => return Binding::NoProject,
            Some(SessionSource::Unknown(reason)) => return Binding::Unresolved(reason),
            // Nothing is recorded for this session. The delegation seam rejects
            // an unknown session with its own error, so fall through instead of
            // masking it with a cache refusal.
            None => {}
        }
    }
    if let Some(cwd) = arguments.get("cwd").and_then(Value::as_str) {
        return binding_for(Path::new(cwd));
    }
    // The delegation default: no session and no explicit access is no filesystem.
    let access = arguments
        .get("filesystem_access")
        .and_then(Value::as_str)
        .unwrap_or("none");
    if access == "none" {
        Binding::NoProject
    } else {
        Binding::Unresolved(format!(
            "{access} access was requested without a cwd, so this request's project cache scope is unknown"
        ))
    }
}

fn enforce_locked(state_dir: &Path, binding: &Binding, budget: CacheBudget) -> Result<CachePlan> {
    let before = build(state_dir, binding, budget)?;
    if before.decision == Admission::Admit {
        return Ok(before);
    }
    // An unknown filesystem state blocks cleanup as well as admission: a plan
    // that cannot account for every in-scope byte must not delete anything.
    if before.free_disk_bytes.is_none() || !before.blocking_unknowns().is_empty() {
        return Ok(before);
    }

    let state = canonical_state(state_dir);
    let mut candidates: Vec<CacheEntry> = before
        .entries
        .iter()
        .filter(|entry| entry.class == CacheClass::Prunable)
        .cloned()
        .collect();
    candidates.sort_by(|left, right| {
        (left.newest_modified, &left.path).cmp(&(right.newest_modified, &right.path))
    });

    let mut removed = Vec::new();
    // Prefer the controller lease. When another execution owns it, take each
    // candidate's stable worktree lease across its recheck and removal.
    let controller = collector_lease(&state);
    if controller.is_ok()
        || controller
            .as_ref()
            .is_err_and(|e| e.code == "execution_in_progress")
    {
        let mut measured = before.measured_cache_bytes;
        for candidate in candidates {
            let worktree = candidate
                .path
                .strip_prefix(state.join("worktrees"))
                .ok()
                .and_then(|path| path.components().next())
                .map(|name| state.join("worktrees").join(name.as_os_str()));
            let _worktree_lease = if controller.is_err() {
                let Some(worktree) = worktree.as_deref() else {
                    continue;
                };
                match worktree_collector_lease(&state, worktree) {
                    Ok(lease) => Some(lease),
                    Err(_) => continue,
                }
            } else {
                None
            };
            // Actual free space, re-read before each decision. Logical file
            // bytes are not physically reclaimed space once cloning, hardlinks
            // or other host activity are involved, so the loop never runs on a
            // projection.
            let free = free_space(&state, before.source_root.as_deref());
            if free.is_none() || satisfied(measured, free, budget) {
                break;
            }
            let Some(bytes) = candidate.measured_bytes else {
                continue;
            };
            // Identity, ownership and activity are proven again immediately
            // before removal, under the lease.
            let Ok(_build_locks) = recheck(&state, &candidate.path, before.source_root.as_deref())
            else {
                continue;
            };
            fs::remove_dir_all(&candidate.path).map_err(io)?;
            measured = measured.saturating_sub(bytes);
            removed.push(Removal {
                path: candidate.path.clone(),
                measured_bytes: bytes,
            });
        }
    }

    // Re-measure the real filesystem after cleanup instead of trusting the
    // projection: summed file bytes are not exact reclaimed disk space.
    let mut after = build(state_dir, binding, budget)?;
    after.free_disk_bytes_after = after.free_disk_bytes;
    after.free_disk_bytes = before.free_disk_bytes;
    after.removed = removed;
    Ok(after)
}

/// Re-prove that one candidate is still exactly what the plan classified.
///
/// Containment, symlink safety, the Cargo marker, the registration, the
/// recorded checkout and durable activity are all read again from the live
/// filesystem. The caller holds the collector lease across this and the
/// removal that follows.
fn recheck(
    state: &Path,
    path: &Path,
    root: Option<&Path>,
) -> std::result::Result<Vec<File>, String> {
    let worktrees = state.join("worktrees");
    let canonical = fs::canonicalize(path).map_err(|cause| cause.to_string())?;
    if canonical != path || !canonical.starts_with(&worktrees) {
        return Err("containment changed".to_owned());
    }
    let metadata = fs::symlink_metadata(&canonical).map_err(|cause| cause.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("no longer a plain directory".to_owned());
    }
    if !has_cargo_marker(&canonical) {
        return Err("the Cargo marker is no longer exact".to_owned());
    }
    let worktree = canonical
        .ancestors()
        .find(|ancestor| ancestor.parent() == Some(worktrees.as_path()))
        .ok_or_else(|| "the cache is not inside a bridge worktree".to_owned())?
        .to_path_buf();
    let ownership = ownership(state).map_err(|error| error.to_string())?;
    if ownership.unresolved_active.is_some() || ownership.active_worktrees.contains(&worktree) {
        return Err("a durable job claims this worktree or its location is unknown".to_owned());
    }
    if !ownership.registered.contains(&worktree) {
        return Err("no terminal durable job registers this worktree any more".to_owned());
    }
    match (root, ownership.of(&worktree)) {
        (Some(root), Attribution::Known(owner)) if owner == root => {}
        // Ownership that is unknown, disputed or foreign is never authority to
        // delete, however wide the shared state directory is.
        _ => return Err("the recorded checkout no longer matches this request".to_owned()),
    }
    hold_build_locks(&canonical)
}

pub(crate) fn satisfied(measured: u64, free: Option<u64>, budget: CacheBudget) -> bool {
    measured.saturating_add(budget.job_headroom_bytes) <= budget.cache_bytes
        && free.is_some_and(|free| {
            free >= budget
                .disk_reserve_bytes
                .saturating_add(budget.job_headroom_bytes)
        })
}

fn canonical_state(state_dir: &Path) -> PathBuf {
    fs::canonicalize(state_dir).unwrap_or_else(|_| state_dir.to_path_buf())
}

impl CachePlan {
    /// In-scope paths whose size could not be read at all.
    pub(crate) fn blocking_unknowns(&self) -> Vec<&CacheEntry> {
        self.entries
            .iter()
            // Ownership/activity classification must never hide an unreadable
            // size. Symlinks are deliberately not followed or charged here;
            // known foreign projects have in_scope=false.
            .filter(|entry| {
                entry.in_scope
                    && entry.measured_bytes.is_none()
                    && entry.class != CacheClass::SymlinkRefused
            })
            .collect()
    }
}

pub(crate) struct Probe {
    pub(crate) path: PathBuf,
    pub(crate) symlink: bool,
    pub(crate) marker: bool,
    pub(crate) bytes: Option<u64>,
    pub(crate) newest: Option<SystemTime>,
}

/// Measure one exact relative target location under one canonical root.
///
/// Returns `None` when the location simply does not exist: an absent cache is
/// a known zero, not an unknown.
pub(crate) fn probe(root: &Path, location: &str) -> Option<Probe> {
    let lexical = root.join(location);
    fs::symlink_metadata(&lexical).ok()?;
    // A symlinked root or any symlinked component makes the canonical path
    // differ from the lexical one. Both are refused rather than followed.
    let canonical = fs::canonicalize(&lexical).ok();
    if canonical.as_deref() != Some(lexical.as_path()) {
        return Some(Probe {
            path: lexical,
            symlink: true,
            marker: false,
            bytes: None,
            newest: None,
        });
    }
    let marker = has_cargo_marker(&lexical);
    let (bytes, newest) = measure(&lexical);
    Some(Probe {
        path: lexical,
        symlink: false,
        marker,
        bytes,
        newest,
    })
}

pub(crate) fn has_cargo_marker(path: &Path) -> bool {
    fs::read_to_string(path.join("CACHEDIR.TAG"))
        .is_ok_and(|content| content.lines().next().map(str::trim) == Some(CARGO_MARKER))
}

/// Apparent size of a tree, never following a symlink.
///
/// An unreadable entry makes the whole measurement unknown instead of a
/// silently smaller number.
fn measure(path: &Path) -> (Option<u64>, Option<SystemTime>) {
    let mut total: u64 = 0;
    let mut newest: Option<SystemTime> = None;
    for entry in WalkDir::new(path).follow_links(false) {
        let Ok(entry) = entry else {
            return (None, newest);
        };
        let Ok(metadata) = entry.metadata() else {
            return (None, newest);
        };
        if !metadata.is_file() {
            continue;
        }
        total = total.saturating_add(metadata.len());
        // Files only: a directory timestamp changes when a sibling is removed,
        // which would make "oldest cache" mean "least recently touched by us".
        if let Ok(modified) = metadata.modified() {
            newest = Some(newest.map_or(modified, |current| current.max(modified)));
        }
    }
    (Some(total), newest)
}

/// A supplementary observation: Cargo holds an exclusive lock on
/// `<target>/<profile>/.cargo-lock` for the whole build, so failing to take it
/// is evidence that a build is in progress right now.
///
/// This proves nothing about a future actor. The lock lives inside the very
/// directory that is about to be removed, so unlinking it lets a later build
/// create a fresh file on the same path and hold a lock on a different inode.
/// Exclusion of the next execution is the controller lease's job, not this
/// one's; this check only avoids interrupting a build already under way.
pub(crate) fn hold_build_locks(target: &Path) -> std::result::Result<Vec<File>, String> {
    let entries = fs::read_dir(target).map_err(|cause| cause.to_string())?;
    let mut held = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|cause| cause.to_string())?;
        // Only a profile directory can hold a build lock. A file next to it is
        // not an unreadable lock.
        if !entry
            .file_type()
            .map_err(|cause| cause.to_string())?
            .is_dir()
        {
            continue;
        }
        let lock = entry.path().join(".cargo-lock");
        match OpenOptions::new().read(true).write(true).open(&lock) {
            Ok(file) => {
                if file.try_lock_exclusive().is_err() {
                    return Err(format!("a Cargo build holds {}", lock.display()));
                }
                held.push(file);
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => continue,
            Err(cause) => return Err(format!("{} is unreadable: {cause}", lock.display())),
        }
    }
    Ok(held)
}

fn build(state_dir: &Path, binding: &Binding, budget: CacheBudget) -> Result<CachePlan> {
    let state = canonical_state(state_dir);
    let (scope, root) = match binding {
        Binding::Project(root) => (SourceScope::Project, Some(root.clone())),
        Binding::NoProject => (SourceScope::NoProject, None),
        Binding::Unresolved(_) => (SourceScope::Unresolved, None),
    };

    let ownership = ownership(&state)?;
    let execution_live = execution_active(&state);
    let worktrees = bridge_worktrees(&state);
    let mut lease_activity = BTreeMap::new();
    let mut lease_error = None;
    for worktree in &worktrees {
        match worktree_execution_active(&state, worktree) {
            Ok(active) => {
                lease_activity.insert(worktree.clone(), active);
            }
            Err(error) => {
                lease_error = Some(format!(
                    "a worktree lease cannot be inspected, so every worktree cache stays protected: {error}"
                ))
            }
        }
    }
    // ponytail: a global-only holder has no worktree identity; preserve all
    // caches until a live scoped lease exists. Mixed old/new bridge processes
    // cannot be distinguished here, so Root retires old processes on rollout.
    let global_only_execution =
        execution_live == Some(true) && !lease_activity.values().any(|active| *active);
    if execution_live.is_none() {
        lease_error = Some(
            "the controller lease cannot be inspected, so every worktree cache stays protected"
                .to_owned(),
        );
    }

    let mut entries = Vec::new();
    if let Some(root) = &root {
        for location in TARGET_LOCATIONS {
            let Some(probe) = probe(root, location) else {
                continue;
            };
            let (class, reason) = classify_protected(&probe);
            entries.push(entry(probe, class, reason, true));
        }
    }
    for worktree in worktrees {
        let attribution = ownership.of(&worktree);
        // A shared subscription state directory is not deletion authority. Only
        // a cache whose own durable evidence names THIS checkout is in scope.
        let foreign = match (&root, &attribution) {
            (None, _) => Some(
                "this request bounds no project, so no worktree cache is in its scope".to_owned(),
            ),
            (Some(root), Attribution::Known(owner)) if owner != root => Some(format!(
                "recorded against another checkout at {}, so it is neither measured nor removed",
                owner.display()
            )),
            _ => None,
        };
        let unattributed = match &attribution {
            Attribution::Unknown(reason) => Some(reason.clone()),
            Attribution::Known(_) => None,
        };
        for location in TARGET_LOCATIONS {
            let Some(probe) = probe(&worktree, location) else {
                continue;
            };
            if let Some(reason) = &foreign {
                entries.push(CacheEntry {
                    path: probe.path,
                    class: CacheClass::OtherProject,
                    reason: reason.clone(),
                    measured_bytes: None,
                    newest_modified: None,
                    in_scope: false,
                });
                continue;
            }
            let (class, reason) = classify_worktree(
                &probe,
                unattributed.as_deref(),
                ownership.registered.contains(&worktree),
                ownership.unresolved_active.as_deref(),
                ownership.active_worktrees.contains(&worktree),
                lease_error.as_deref(),
                global_only_execution || lease_activity.get(&worktree).copied().unwrap_or(false),
            );
            entries.push(entry(probe, class, reason, true));
        }
    }

    let measured_cache_bytes = entries
        .iter()
        .filter(|entry| entry.in_scope)
        .filter_map(|entry| entry.measured_bytes)
        .fold(0u64, u64::saturating_add);
    let unknown_cache_paths = entries
        .iter()
        .filter(|entry| {
            entry.in_scope
                && matches!(
                    entry.class,
                    CacheClass::UnknownBytes | CacheClass::UnknownMarker | CacheClass::UnknownOwner
                )
        })
        .map(|entry| entry.path.clone())
        .collect::<Vec<_>>();
    let free_disk_bytes = free_space(&state, root.as_deref());

    let mut plan = CachePlan {
        budget,
        source_scope: scope,
        source_root: root.clone(),
        measured_cache_bytes,
        free_disk_bytes,
        free_disk_bytes_after: None,
        entries,
        unknown_cache_paths,
        removed: Vec::new(),
        decision: Admission::Admit,
        block_reasons: Vec::new(),
        unmet_cache_bytes: measured_cache_bytes
            .saturating_add(budget.job_headroom_bytes)
            .saturating_sub(budget.cache_bytes),
        unmet_disk_bytes: match free_disk_bytes {
            Some(free) => budget
                .disk_reserve_bytes
                .saturating_add(budget.job_headroom_bytes)
                .saturating_sub(free),
            None => 0,
        },
        root_action: None,
    };
    decide(&mut plan, binding);
    Ok(plan)
}

pub(crate) fn entry(probe: Probe, class: CacheClass, reason: String, in_scope: bool) -> CacheEntry {
    CacheEntry {
        path: probe.path,
        class,
        reason,
        measured_bytes: probe.bytes,
        newest_modified: probe.newest,
        in_scope,
    }
}

fn classify_protected(probe: &Probe) -> (CacheClass, String) {
    if probe.symlink {
        return (
            CacheClass::SymlinkRefused,
            "a symlinked path is never followed or removed".to_owned(),
        );
    }
    if !probe.marker {
        return (
            CacheClass::UnknownMarker,
            "no exact Cargo cache marker, so the identity is unknown and the path is preserved"
                .to_owned(),
        );
    }
    if probe.bytes.is_none() {
        return (
            CacheClass::UnknownBytes,
            "the size could not be read, so it is reported as unknown instead of zero".to_owned(),
        );
    }
    (
        CacheClass::ProtectedSourceRoot,
        "the source checkout's own cache is measured but never removed automatically because another host build may own it".to_owned(),
    )
}

fn classify_worktree(
    probe: &Probe,
    unattributed: Option<&str>,
    registered: bool,
    unresolved_active: Option<&str>,
    active_job: bool,
    lease_error: Option<&str>,
    execution_live: bool,
) -> (CacheClass, String) {
    if probe.symlink {
        return (
            CacheClass::SymlinkRefused,
            "a symlinked path is never followed or removed".to_owned(),
        );
    }
    if !probe.marker {
        return (
            CacheClass::UnknownMarker,
            "no exact Cargo cache marker, so the identity is unknown and the path is preserved"
                .to_owned(),
        );
    }
    if let Some(reason) = unresolved_active {
        return (CacheClass::ActiveJob, reason.to_owned());
    }
    if let Some(reason) = lease_error {
        return (CacheClass::ActiveExecution, reason.to_owned());
    }
    if let Some(reason) = unattributed {
        return (CacheClass::UnknownOwner, reason.to_owned());
    }
    if !registered {
        return (
            CacheClass::Unregistered,
            "no terminal durable job registers this worktree, so its activity cannot be proven"
                .to_owned(),
        );
    }
    if active_job {
        return (
            CacheClass::ActiveJob,
            "a queued or running durable job uses this worktree, so its cache stays protected"
                .to_owned(),
        );
    }
    if execution_live {
        return (
            CacheClass::ActiveExecution,
            "a provider execution holds this worktree's lease or has no worktree identity"
                .to_owned(),
        );
    }
    if probe.bytes.is_none() {
        return (
            CacheClass::UnknownBytes,
            "the size could not be read, so it is reported as unknown instead of zero".to_owned(),
        );
    }
    if let Err(cause) = hold_build_locks(&probe.path) {
        return (
            CacheClass::ActiveBuild,
            format!("an in-progress Cargo build was observed: {cause}"),
        );
    }
    (
        CacheClass::Prunable,
        "this checkout's own registered terminal job left a disposable Cargo cache with an exact marker, and no lease, job or build claims it".to_owned(),
    )
}

/// Bridge-owned worktrees, refusing a symlinked worktree root outright.
fn bridge_worktrees(state: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(state.join("worktrees")) else {
        return Vec::new();
    };
    let mut roots = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() || fs::canonicalize(&path).ok().as_deref() != Some(path.as_path()) {
            continue;
        }
        roots.push(path);
    }
    roots.sort();
    roots
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The smaller of the free space on the state volume and the project volume.
/// An unreadable probe is unknown, which blocks, and is never read as zero.
pub(crate) fn free_space(state: &Path, root: Option<&Path>) -> Option<u64> {
    let mut free = fs2::available_space(state).ok()?;
    if let Some(root) = root {
        free = free.min(fs2::available_space(root).ok()?);
    }
    Some(free)
}

pub(crate) fn decide(plan: &mut CachePlan, binding: &Binding) {
    if let Binding::Unresolved(reason) = binding {
        plan.block_reasons.push(reason.clone());
    }
    let unknown_sizes: Vec<String> = plan
        .blocking_unknowns()
        .iter()
        .map(|unknown| format!("{} has an unknown size", unknown.path.display()))
        .collect();
    plan.block_reasons.extend(unknown_sizes);
    if plan.free_disk_bytes.is_none() {
        plan.block_reasons
            .push("free disk space is unknown".to_owned());
    }
    if plan.unmet_cache_bytes > 0 {
        plan.block_reasons.push(format!(
            "the measured cache exceeds the budget and its headroom by {} bytes",
            plan.unmet_cache_bytes
        ));
    }
    if plan.unmet_disk_bytes > 0 {
        plan.block_reasons.push(format!(
            "free disk is {} bytes below the reserve and its headroom",
            plan.unmet_disk_bytes
        ));
    }
    plan.decision = if plan.block_reasons.is_empty() {
        Admission::Admit
    } else {
        Admission::Block
    };

    // A concrete Root-owned action, only when the source checkout's own cache
    // is what still prevents admission after every eligible prune.
    let prunable: u64 = plan
        .entries
        .iter()
        .filter(|entry| entry.class == CacheClass::Prunable)
        .filter_map(|entry| entry.measured_bytes)
        .fold(0, u64::saturating_add);
    let protected: Vec<&CacheEntry> = plan
        .entries
        .iter()
        .filter(|entry| entry.class == CacheClass::ProtectedSourceRoot)
        .collect();
    let residual = plan.unmet_cache_bytes.saturating_sub(prunable);
    let protected_bytes = protected
        .iter()
        .filter_map(|entry| entry.measured_bytes)
        .fold(0u64, u64::saturating_add);
    if residual > 0 && protected_bytes >= residual {
        let paths = protected
            .iter()
            .map(|entry| entry.path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" and ");
        plan.root_action = Some(format!(
            "Root-owned action: run cargo clean for {paths} to release about {protected_bytes} measured bytes. The bridge never cleans the source checkout automatically because another host build may own it."
        ));
    }
}

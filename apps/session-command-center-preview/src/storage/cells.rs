//! The same bounded admission and pruning checkpoint, applied to Worker cells.
//!
//! The parent module accounts for the Cargo caches of bridge worktrees. This
//! one accounts for the Cargo caches of the DeepSeek and Luna Worker cells,
//! with the same budget, the same measurement, the same oldest-first pruning
//! and the same rule that an unknown is preserved rather than guessed.
//!
//! # Where the trust lives
//!
//! A Worker can write inside its own cell. Some legacy DeepSeek layouts make
//! the cell root itself writable, so *anything* inside a cell can be forged: a
//! directory shape, a lifecycle record, a Cargo marker. None of it is evidence.
//!
//! The controller therefore keeps the lock and the lifecycle record of every
//! cell in [`CELL_ANCHOR_DIR`] at the **store** root, one directory above the
//! cell and outside every surface any adapter grants to a Worker. Every dispatch
//! inside the store holds its cell's anchored lock, but only a dispatch that
//! proved its own boundary writes an anchored record, and only such a record can
//! make a cache collectable. A cell with no record, or with a malformed, still
//! running, foreign or unmanaged-invalidated one, is report-only: it is measured
//! and reported, and it is never touched. One successful new dispatch is not a
//! recovery.
//!
//! # What is removed
//!
//! Only the *contents* of a proven disposable Cargo cache, never the build
//! directory itself, so the cell stays openable and reusable afterwards.
//! Sources, scratch results, receipts, sessions and the cell root survive every
//! collection.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Utc;
use fs2::FileExt;
use serde_json::{Value, json};

use crate::opus::error::BridgeError;

use super::{
    Admission, Binding, CacheBudget, CacheClass, CacheEntry, CachePlan, Probe, Removal,
    SourceScope, binding, decide, entry, free_space, has_cargo_marker, hold_build_locks, io, probe,
    project_root, satisfied,
};

type Result<T> = std::result::Result<T, BridgeError>;

/// The controller-owned anchor of one cell store.
///
/// It holds the per-cell lock and lifecycle record of every cell, one level
/// above the cells themselves. No adapter ever grants a Worker a surface here,
/// which is exactly why a claim found inside a cell proves nothing and a record
/// found here does.
pub const CELL_ANCHOR_DIR: &str = ".orch-cells";
/// The per-cell activity lock the dispatch and the collector both take. It sits
/// in the anchor, outside every deleted cache and outside every surface the
/// Worker itself may write.
pub const CELL_ACTIVITY_LOCK: &str = ".orch-cell.lock";
/// Serializes collectors against each other at the store level. It does not
/// replace the per-cell lock: a lock only the collector takes would coordinate
/// nothing with an actual dispatch.
pub const CELL_STORE_LOCK: &str = ".orch-cells.lock";
/// The controller lifecycle record of one cell, inside that cell's anchor.
pub const CELL_STATE_FILE: &str = ".orch-cell-state.json";

/// The build settings pushed into the actual Worker compiler subprocesses.
///
/// Debug information and incremental artifacts are what make a Worker target
/// tree grow by gigabytes. Only the `dev` and `test` profiles are touched, so
/// release semantics stay exactly as they are, and no target directory is
/// redirected here.
pub const SMALL_BUILD_ENV: [(&str, &str); 3] = [
    ("CARGO_INCREMENTAL", "0"),
    ("CARGO_PROFILE_DEV_DEBUG", "0"),
    ("CARGO_PROFILE_TEST_DEBUG", "0"),
];

/// Owner of a Luna isolated-write cell.
pub const OWNER_LUNA: &str = "luna";
/// Owner of a DeepSeek Harness cell.
pub const OWNER_DEEPSEEK: &str = "deepseek";

const STATE_SCHEMA: u64 = 2;
const STATE_TEMPORARY: &str = ".orch-cell-state.json.tmp";
const MAX_STATE_BYTES: u64 = 64 * 1024;

/// The known lifecycle states of one cell, shared by every writer and reader.
///
/// Exactly the three states `scalens.cell-lifecycle.v1` defines, spelled once so
/// a state this controller writes can never be a state it then reads back as
/// unknown. Any other spelling in a record is unknown, and an unknown grants
/// nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lifecycle {
    /// A dispatch owns this cell right now.
    Running,
    /// The dispatch that opened the record left no live work behind. The only
    /// state under which a cache may ever be collected.
    Terminal,
    /// An unmanaged dispatch ran in this cell: known, preserved evidence that
    /// whatever cleanup qualification existed before is invalid. It is not a
    /// malformed record and not a running one, and it is never a recovery.
    ReportOnlyUnmanaged,
}

impl Lifecycle {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Terminal => "terminal",
            Self::ReportOnlyUnmanaged => "report_only_unmanaged_dispatch",
        }
    }

    fn parse(state: &str) -> Option<Self> {
        [Self::Running, Self::Terminal, Self::ReportOnlyUnmanaged]
            .into_iter()
            .find(|known| known.as_str() == state)
    }
}

/// Cargo's own directory name. A directory with this name is reported even when
/// it carries no marker, so an unknown build location stays visible.
const BUILD_DIR: &str = "target";
/// Cargo's own cache tag file. It is the *only* evidence that makes a build
/// location outside [`BUILD_DIR`] discoverable at all.
const CACHE_TAG: &str = "CACHEDIR.TAG";

/// One admission request for one cell store.
///
/// `cell_root` is the cell this request runs in. It is never a removal
/// candidate, which is what excludes a simultaneous or resumed run in the same
/// cell. `source_root` is the checkout whose cache budget applies: a cell
/// recorded against another checkout is neither measured nor removed.
#[derive(Clone, Debug)]
pub struct CellAdmission {
    pub store_root: PathBuf,
    pub cell_root: Option<PathBuf>,
    pub source_root: Option<PathBuf>,
    pub budget: CacheBudget,
}

/// The held activity of one cell.
///
/// The guard owns the lock for as long as it is alive, and it carries the
/// session identity of this exact dispatch. Lifecycle records are written
/// through it into the controller anchor, so the persistent state cannot be
/// rewritten by anyone between taking the activity and collecting the cache.
#[derive(Debug)]
pub struct CellActivity {
    cell_root: PathBuf,
    anchor: PathBuf,
    session: String,
    // The lock is released when this guard is dropped.
    _lock: File,
}

impl Drop for CellActivity {
    fn drop(&mut self) {
        // Closing only this descriptor can leave flock held by a concurrent
        // fork until its child reaches exec. Release this completed dispatch's
        // lease explicitly; never unlink the shared lock inode.
        let _ = FileExt::unlock(&self._lock);
    }
}

fn unavailable(message: String) -> BridgeError {
    BridgeError::new(
        "cell_activity_unavailable",
        message,
        "Let the running dispatch in this cell finish. The activity lock is never replaced, truncated or unlinked to make room.",
    )
}

/// The cell cannot take part in the automatic cache lifecycle. The dispatch may
/// still run: its cache simply stays report-only.
fn not_adoptable(message: impl std::fmt::Display) -> BridgeError {
    BridgeError::new(
        "cell_state_not_adoptable",
        format!("this cell's cache stays report-only: {message}"),
        "Nothing is removed for this cell. An explicit verified Root recovery, not another successful dispatch, is what can change its state.",
    )
}

/// Take the activity of one cell for the whole life of a dispatch.
///
/// A cell that is already in use is refused. The lock file lives in the
/// controller anchor, is opened, never truncated and never unlinked, so neither
/// a Worker inside the cell nor the collection of a cache can change its
/// identity underneath a holder.
pub fn hold_activity(cell_root: &Path) -> Result<CellActivity> {
    let root = fs::canonicalize(cell_root).map_err(|cause| {
        unavailable(format!(
            "{} cannot be resolved: {cause}",
            cell_root.display()
        ))
    })?;
    if !real_directory(&root) {
        return Err(unavailable(format!(
            "{} is not a cell directory",
            root.display()
        )));
    }
    let anchor = anchor_of(&root)?;
    ensure_anchor(&anchor)?;
    let lock = open_lock(&anchor.join(CELL_ACTIVITY_LOCK), true)?;
    FileExt::try_lock_exclusive(&lock).map_err(|cause| {
        unavailable(format!(
            "another dispatch already holds the activity of {}: {cause}",
            root.display()
        ))
    })?;
    Ok(CellActivity {
        cell_root: root,
        anchor,
        session: session_id(),
        _lock: lock,
    })
}

/// Record that this dispatch owns the cell from now on.
///
/// Only an adapter that has proven its own boundary calls this, and the record
/// it writes is the only thing that can ever make a cache collectable.
///
/// Every state this controller cannot prove is refused: an unreadable or
/// malformed anchor, an anchor of another cell, a record that is still running,
/// a record of another owner or another checkout, and any build content that
/// already existed before this controller had ever recorded the cell. A foreign
/// record is left byte for byte as it was.
///
/// Nothing is published until the whole start has succeeded. An initialization
/// that fails leaves no running ownership behind, leaves a previous terminal
/// record with its own usage byte for byte as it was, and undoes exactly the
/// markers this attempt created, so the very same cell starts normally once the
/// cause is repaired.
pub fn record_started(
    activity: &CellActivity,
    source_root: Option<&Path>,
    owner: &str,
) -> Result<()> {
    let root = activity.cell_root.as_path();
    if !matches!(owner, OWNER_LUNA | OWNER_DEEPSEEK) {
        return Err(not_adoptable("unknown controller owner"));
    }
    let source = match source_root {
        Some(path) => Some(project_root(path).ok_or_else(|| {
            not_adoptable(format!(
                "the checkout {} cannot be resolved, so its cells cannot be attributed",
                path.display()
            ))
        })?),
        None => None,
    };
    // One reading of the cell's build surfaces serves both the emptiness proof
    // below and the initialization that follows it.
    let discovered = discover(root);
    if let Some(unreadable) = discovered.unreadable.first() {
        return Err(not_adoptable(format!(
            "{} cannot be read, so this cell's build content is unknown",
            unreadable.display()
        )));
    }
    match read_record(&activity.anchor, root) {
        Record::Malformed(reason) => return Err(not_adoptable(reason)),
        Record::Present(previous) => {
            match previous.state {
                Lifecycle::Terminal => (),
                Lifecycle::Running => {
                    return Err(not_adoptable(format!(
                        "the previous {} lifecycle never recorded a terminal state, so the cell stays protected",
                        previous.owner
                    )));
                }
                // Known invalidation evidence, named as such: the cell is not
                // unknown and not running, and this start is refused because an
                // unmanaged dispatch has already written inside it.
                Lifecycle::ReportOnlyUnmanaged => {
                    return Err(not_adoptable(format!(
                        "an unmanaged dispatch invalidated the cleanup qualification of this {} cell, so no managed start continues it",
                        previous.owner
                    )));
                }
            }
            if previous.owner != owner {
                return Err(not_adoptable(format!(
                    "the existing record belongs to {}, and no owner adopts another owner's cell",
                    previous.owner
                )));
            }
            if previous.source_root != source {
                return Err(not_adoptable(
                    "the existing record names another checkout, and a foreign record is never overwritten to confer ownership",
                ));
            }
        }
        Record::Absent => {
            // A cell this controller has never recorded may enter the lifecycle
            // only while it is genuinely empty. Any existing build content -
            // marked, unmarked, or a link - was produced by something else, and
            // adopting it here is exactly the legacy adoption this refuses. A
            // lone Cargo marker is content too, and never an empty directory.
            for found in &discovered.caches {
                if !is_empty_directory(found) {
                    return Err(not_adoptable(format!(
                        "{} already held build content before this controller recorded the cell",
                        found.display()
                    )));
                }
            }
        }
    }
    // Cargo may not write its cache tag when the sandbox required the target
    // directory to exist beforehand. Initialize only genuinely empty build
    // surfaces, and do it *before* any ownership is published: a failure here
    // must manufacture no running state and must not overwrite the previous
    // terminal record or its usage. Preexisting content is never marked or
    // adopted. The activity lease spans the whole transition.
    // Resolve every fallible record input before creating markers, so an
    // identity-read failure cannot bypass the initialization rollback.
    let identity = cell_identity(root).map_err(io)?;
    let created = initialize_markers(&discovered.caches)?;
    write_record(
        &activity.anchor,
        &json!({
            "schema_version": STATE_SCHEMA,
            "cell_root": root.display().to_string(),
            "cell_identity": identity,
            "owner": owner,
            "source_root": source.as_deref().map(|path| path.display().to_string()),
            "state": Lifecycle::Running.as_str(),
            "session": activity.session,
            "started_at": Utc::now().to_rfc3339(),
            "finished_at": Value::Null,
            "usage": Value::Null,
        }),
    )
    .map_err(|cause| rolled_back(created, cause))
}

/// Give every genuinely empty build surface Cargo's own cache tag, and report
/// the markers this attempt created so a later failure can undo them.
///
/// A surface that already holds anything keeps whatever it holds: this writes a
/// marker, it never rewrites or replaces one, so a marker still proves nothing
/// about who owns the content beside it.
fn initialize_markers(caches: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut created = Vec::new();
    for path in caches {
        if !is_empty_directory(path) {
            continue;
        }
        let marker = path.join(CACHE_TAG);
        let opened = OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&marker);
        let failure = match opened {
            Ok(mut tag) => {
                created.push(marker.clone());
                match writeln!(tag, "{}", super::CARGO_MARKER) {
                    Ok(()) => continue,
                    Err(cause) => cause,
                }
            }
            Err(cause) => cause,
        };
        return Err(rolled_back(
            created,
            not_adoptable(format!(
                "{} could not be initialized: {failure}",
                marker.display()
            )),
        ));
    }
    Ok(created)
}

/// Undo exactly what this attempt created, and never hide a partial rollback.
///
/// Only the markers this call wrote are removed. Preexisting content, a running
/// record and a foreign record are never touched to recover, and a rollback that
/// itself fails is reported on the original failure instead of being swallowed.
fn rolled_back(created: Vec<PathBuf>, cause: BridgeError) -> BridgeError {
    let retained: Vec<String> = created
        .iter()
        .filter_map(|marker| {
            fs::remove_file(marker)
                .err()
                .map(|failure| format!("{} ({failure})", marker.display()))
        })
        .collect();
    if retained.is_empty() {
        return cause;
    }
    let mut cause = cause;
    cause.message = format!(
        "{}. This attempt could not remove the markers it created: {}",
        cause.message,
        retained.join(", ")
    );
    cause
}

/// Record that this dispatch left no live work in the cell.
///
/// Only the dispatch that started the running record may end it. A record left
/// running by a crashed process keeps a different session identity, so it stays
/// protected however often its advisory lock is taken and released afterwards.
///
/// `usage` is written exactly as the caller observed it. A caller that cannot
/// observe what an attempt consumed reports that as unknown, never as zero.
pub fn record_terminal(activity: &CellActivity, usage: &Value) -> Result<()> {
    let current = match read_record(&activity.anchor, &activity.cell_root) {
        Record::Present(current) => current,
        Record::Absent => {
            return Err(not_adoptable(
                "no controller record was started for this cell",
            ));
        }
        Record::Malformed(reason) => return Err(not_adoptable(reason)),
    };
    if current.state == Lifecycle::ReportOnlyUnmanaged {
        return Err(not_adoptable(
            "an unmanaged dispatch invalidated this cell's cleanup qualification, so no dispatch turns it terminal",
        ));
    }
    if current.session != activity.session || current.state != Lifecycle::Running {
        return Err(not_adoptable(
            "the persistent state was not started by this dispatch, so it is not turned terminal",
        ));
    }
    write_record(
        &activity.anchor,
        &json!({
            "schema_version": STATE_SCHEMA,
            "cell_root": activity.cell_root.display().to_string(),
            "cell_identity": cell_identity(&activity.cell_root).map_err(io)?,
            "owner": current.owner,
            "source_root": current.source_root.as_deref().map(|path| path.display().to_string()),
            "state": Lifecycle::Terminal.as_str(),
            "session": current.session,
            "started_at": current.started_at,
            "finished_at": Utc::now().to_rfc3339(),
            "usage": usage.clone(),
        }),
    )
}

/// An uncontained/legacy dispatch invalidates a previous cleanup qualification.
/// Preserve its prior usage and provenance, but never inherit terminal authority
/// after an actor with broader writable surfaces has run in the cell.
///
/// Every known state is invalidated, including a state a previous unmanaged
/// dispatch already wrote: the evidence then names *this* activity, while the
/// usage, identity and provenance of the managed lifecycle it replaced are
/// carried over byte for byte. An absent record has no qualification to
/// invalidate, and a malformed one is preexisting unknown content, so both are
/// left exactly as they are rather than rewritten into a state this controller
/// would then appear to own.
pub fn record_unmanaged(activity: &CellActivity) -> Result<()> {
    match read_record(&activity.anchor, &activity.cell_root) {
        Record::Absent | Record::Malformed(_) => return Ok(()),
        Record::Present(_) => (),
    }
    let bytes = read_state(&activity.anchor.join(CELL_STATE_FILE))
        .map_err(io)?
        .ok_or_else(|| not_adoptable("controller record disappeared"))?;
    let mut record: Value = serde_json::from_slice(&bytes).map_err(io)?;
    record["state"] = json!(Lifecycle::ReportOnlyUnmanaged.as_str());
    record["cleanup_invalidation"] = json!({"session":activity.session,
        "reason":"dispatch boundary was not proven", "at":Utc::now().to_rfc3339()});
    write_record(&activity.anchor, &record)
}

/// Read-only accounting for one cell store. Nothing is created, removed or
/// rewritten and no cell or store lease is taken, so a plan can be taken while
/// any dispatch is live. Classification does briefly take the Cargo build locks
/// that already exist inside a candidate, which is how an in-progress build is
/// observed at all: such a lock is opened and released, never created.
pub fn plan(request: &CellAdmission) -> Result<CachePlan> {
    let store = store_root(&request.store_root)?;
    build(&store, request)
}

/// Apply the budget to one cell store, then admit or refuse this request.
///
/// The caller is expected to hold the activity of its own cell already: the
/// admission is what may delete another cell's cache, and the gap between
/// admitting and becoming active is exactly where a cache would otherwise be
/// collected out from under a starting dispatch.
pub fn admit(request: &CellAdmission) -> Result<CachePlan> {
    let store = store_root(&request.store_root)?;
    let plan = enforce(&store, request)?;
    if plan.decision == Admission::Admit {
        return Ok(plan);
    }
    Err(BridgeError::with_detail_values(
        "cache_budget_exceeded",
        format!(
            "Worker cell cache admission refused: {}.",
            plan.block_reasons.join(", ")
        ),
        "Read the reported cache plan and release the space it names. No cell was staged, no subprocess was started and no provider was reached.",
        [("cache_plan", plan.to_json())],
    ))
}

// ------------------------------------------------------------- the collector --

fn enforce(store: &Path, request: &CellAdmission) -> Result<CachePlan> {
    let before = build(store, request)?;
    if before.decision == Admission::Admit {
        return Ok(before);
    }
    // An unknown filesystem state blocks cleanup as well as admission: a plan
    // that cannot account for every in-scope byte must not delete anything.
    if before.free_disk_bytes.is_none() || !before.blocking_unknowns().is_empty() {
        return Ok(before);
    }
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
    // One collector at a time per store. Another collector holding this lock is
    // a reason to skip collection, never a reason to delete anyway.
    if let Ok(_collector) = store_lease(store) {
        let mut measured = before.measured_cache_bytes;
        for candidate in candidates {
            // Actual free space, re-read before each decision. Summed file
            // bytes are not physically reclaimed space once cloning or
            // hardlinks are involved, so the loop never runs on a projection.
            let free = free_space(store, before.source_root.as_deref());
            if free.is_none() || satisfied(measured, free, request.budget) {
                break;
            }
            let Some(bytes) = candidate.measured_bytes else {
                continue;
            };
            // The cell's own activity lock is taken FIRST, and identity,
            // ownership and lifecycle are proven again underneath it, so a
            // dispatch that starts and crashes after the plan was built cannot
            // leave a running record while this collector acts on a stale one.
            let Ok(_guards) = recheck(store, &candidate.path, request) else {
                continue;
            };
            empty_cache(&candidate.path)?;
            measured = measured.saturating_sub(bytes);
            removed.push(Removal {
                path: candidate.path.clone(),
                measured_bytes: bytes,
            });
        }
    }

    // Re-measure the real filesystem instead of trusting the projection.
    let mut after = build(store, request)?;
    after.free_disk_bytes_after = after.free_disk_bytes;
    after.free_disk_bytes = before.free_disk_bytes;
    after.removed = removed;
    Ok(after)
}

/// Re-prove one candidate under the very lock a dispatch takes.
///
/// The lock comes first and the authoritative record is read underneath it, so
/// the state cannot change between the proof and the collection. The returned
/// guards stay alive across the removal.
fn recheck(
    store: &Path,
    path: &Path,
    request: &CellAdmission,
) -> std::result::Result<Vec<File>, String> {
    let canonical = fs::canonicalize(path).map_err(|cause| cause.to_string())?;
    if canonical != path || !canonical.starts_with(store) {
        return Err("containment changed".to_owned());
    }
    let cell = canonical
        .ancestors()
        .find(|ancestor| ancestor.parent() == Some(store))
        .ok_or_else(|| "the cache is not inside a cell of this store".to_owned())?
        .to_path_buf();
    if request.cell_root.as_deref().map(canonical_or_owned) == Some(cell.clone()) {
        return Err("this request's own cell is never collected".to_owned());
    }
    // Nothing below is trusted until this lock is held.
    let anchor = anchor_of(&cell).map_err(|cause| cause.to_string())?;
    let activity =
        open_lock(&anchor.join(CELL_ACTIVITY_LOCK), false).map_err(|cause| cause.to_string())?;
    FileExt::try_lock_exclusive(&activity)
        .map_err(|cause| format!("a dispatch holds this cell's activity: {cause}"))?;
    let mut guards = vec![activity];

    let Record::Present(record) = read_record(&anchor, &cell) else {
        return Err("the controller record disappeared or became unreadable".to_owned());
    };
    if record.state != Lifecycle::Terminal {
        return Err(format!(
            "the cell lifecycle is {} instead of terminal",
            record.state.as_str()
        ));
    }
    let source = request.source_root.as_deref().and_then(project_root);
    if record.source_root.is_none() || record.source_root != source {
        return Err("the recorded checkout no longer matches this request".to_owned());
    }
    let metadata = fs::symlink_metadata(&canonical).map_err(|cause| cause.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("no longer a plain directory".to_owned());
    }
    if !has_cargo_marker(&canonical) {
        return Err("the Cargo marker is no longer exact".to_owned());
    }
    guards.extend(hold_build_locks(&canonical)?);
    Ok(guards)
}

/// Remove the generated payload and keep the build directory itself.
///
/// A retained cell must stay openable and reusable: its adapter resolves the
/// declared build surface when it opens the cell, and a missing directory would
/// refuse the next dispatch. Nothing outside this directory is touched, and no
/// link is ever followed.
///
/// A cache directory named [`BUILD_DIR`] is found again by that name, so it is
/// emptied completely. Any other managed cache is discoverable *only* by the
/// exact Cargo marker it already carries, and removing that marker would delete
/// the directory from the accounting instead of emptying it: its own preexisting
/// marker is therefore left exactly as it is. It is never rewritten, and never
/// created where there was none, so this confers no ownership on anything.
fn empty_cache(path: &Path) -> Result<()> {
    let named_build_dir = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy() == BUILD_DIR);
    for entry in fs::read_dir(path).map_err(io)? {
        let entry = entry.map_err(io)?;
        if !named_build_dir && entry.file_name() == CACHE_TAG {
            continue;
        }
        let kind = entry.file_type().map_err(io)?;
        if kind.is_dir() {
            fs::remove_dir_all(entry.path()).map_err(io)?;
        } else {
            fs::remove_file(entry.path()).map_err(io)?;
        }
    }
    Ok(())
}

// -------------------------------------------------------------- the accounting --

fn build(store: &Path, request: &CellAdmission) -> Result<CachePlan> {
    let bound = binding(request.source_root.as_deref());
    let (scope, root) = match &bound {
        Binding::Project(root) => (SourceScope::Project, Some(root.clone())),
        Binding::NoProject => (SourceScope::NoProject, None),
        Binding::Unresolved(_) => (SourceScope::Unresolved, None),
    };
    let own = request.cell_root.as_deref().map(canonical_or_owned);

    let mut entries = Vec::new();
    for cell in cells_in(store)? {
        let Ok(anchor) = anchor_of(&cell) else {
            continue;
        };
        let record = read_record(&anchor, &cell);
        // A shared cell store is not deletion authority. Only a cell whose own
        // controller record names THIS checkout is in this request's scope.
        let foreign = match (&root, record.attribution()) {
            (None, _) => {
                Some("this request bounds no project, so no cell cache is in its scope".to_owned())
            }
            (Some(project), Some(owner)) if owner != *project => Some(format!(
                "recorded against another checkout at {}, so it is neither measured nor removed",
                owner.display()
            )),
            _ => None,
        };
        let own_cell = own.as_deref() == Some(cell.as_path());
        let live = activity_live(&anchor);
        let discovered = discover(&cell);
        // A subtree that cannot be read is a named unknown of this exact path.
        // It weighs an unknown number of bytes rather than zero, which blocks
        // admission and collection, and it never aborts the accounting of the
        // whole store with one generic permission error.
        for path in discovered.unreadable {
            entries.push(match &foreign {
                Some(reason) => CacheEntry {
                    path,
                    class: CacheClass::OtherProject,
                    reason: reason.clone(),
                    measured_bytes: None,
                    newest_modified: None,
                    in_scope: false,
                },
                None => CacheEntry {
                    path,
                    class: CacheClass::UnknownBytes,
                    reason:
                        "this subtree could not be read, so its size is unknown instead of zero"
                            .to_owned(),
                    measured_bytes: None,
                    newest_modified: None,
                    in_scope: true,
                },
            });
        }
        for found in discovered.caches {
            let Ok(location) = found.strip_prefix(&cell) else {
                continue;
            };
            let Some(found) = probe(&cell, &location.to_string_lossy()) else {
                continue;
            };
            if let Some(reason) = &foreign {
                entries.push(CacheEntry {
                    path: found.path,
                    class: CacheClass::OtherProject,
                    reason: reason.clone(),
                    measured_bytes: None,
                    newest_modified: None,
                    in_scope: false,
                });
                continue;
            }
            let (class, reason) = classify(&found, &record, own_cell, live);
            entries.push(entry(found, class, reason, true));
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
    let free_disk_bytes = free_space(store, root.as_deref());

    let mut plan = CachePlan {
        budget: request.budget,
        source_scope: scope,
        source_root: root,
        measured_cache_bytes,
        free_disk_bytes,
        free_disk_bytes_after: None,
        entries,
        unknown_cache_paths,
        removed: Vec::new(),
        decision: Admission::Admit,
        block_reasons: Vec::new(),
        unmet_cache_bytes: measured_cache_bytes
            .saturating_add(request.budget.job_headroom_bytes)
            .saturating_sub(request.budget.cache_bytes),
        unmet_disk_bytes: match free_disk_bytes {
            Some(free) => request
                .budget
                .disk_reserve_bytes
                .saturating_add(request.budget.job_headroom_bytes)
                .saturating_sub(free),
            None => 0,
        },
        root_action: None,
    };
    decide(&mut plan, &bound);
    Ok(plan)
}

fn classify(found: &Probe, record: &Record, own_cell: bool, live: bool) -> (CacheClass, String) {
    if found.symlink {
        return (
            CacheClass::SymlinkRefused,
            "a symlinked path is never followed or removed".to_owned(),
        );
    }
    if !found.marker {
        return (
            CacheClass::UnknownMarker,
            "no exact Cargo cache marker, so the identity is unknown and the path is preserved"
                .to_owned(),
        );
    }
    if own_cell {
        return (
            CacheClass::ActiveExecution,
            "this request runs in this very cell, so its cache is never a candidate".to_owned(),
        );
    }
    if live {
        return (
            CacheClass::ActiveExecution,
            "a dispatch holds this cell's activity lock, so its cache stays untouched".to_owned(),
        );
    }
    match record {
        Record::Absent => {
            return (
                CacheClass::Unregistered,
                "no controller anchor records this cell, so the cache is reported and preserved"
                    .to_owned(),
            );
        }
        Record::Malformed(reason) => return (CacheClass::UnknownOwner, reason.clone()),
        Record::Present(state) => match state.state {
            Lifecycle::Running => {
                return (
                    CacheClass::ActiveJob,
                    "the controller lifecycle of this cell is still running, so it stays protected until an explicit verified recovery"
                        .to_owned(),
                );
            }
            // Known evidence, not an unknown record and not a running one: the
            // cache is measured and reported under the named invalidation, and
            // it leaves the lifecycle that could ever make it collectable.
            Lifecycle::ReportOnlyUnmanaged => {
                return (
                    CacheClass::Unregistered,
                    "an unmanaged dispatch invalidated this cell's cleanup qualification, so the cache is measured, reported and preserved until an explicit verified recovery"
                        .to_owned(),
                );
            }
            Lifecycle::Terminal => {
                if state.source_root.is_none() {
                    return (
                        CacheClass::UnknownOwner,
                        "the record names no checkout, so ownership is unknown and the cache is preserved"
                            .to_owned(),
                    );
                }
            }
        },
    }
    if found.bytes.is_none() {
        return (
            CacheClass::UnknownBytes,
            "the size could not be read, so it is reported as unknown instead of zero".to_owned(),
        );
    }
    if let Err(cause) = hold_build_locks(&found.path) {
        return (
            CacheClass::ActiveBuild,
            format!("an in-progress Cargo build was observed: {cause}"),
        );
    }
    (
        CacheClass::Prunable,
        "this checkout's own cell has a controller anchor with a terminal lifecycle, and no request, dispatch or build claims its disposable Cargo cache"
            .to_owned(),
    )
}

/// What one cell holds: its build locations, and whatever could not be read.
struct Discovered {
    caches: Vec<PathBuf>,
    /// Exact paths whose content is unknown. An unknown is named and reported,
    /// never resolved into an empty directory or a zero-byte cache.
    unreadable: Vec<PathBuf>,
}

/// Every build location of one cell, wherever the adapter actually put it.
///
/// A DeepSeek workspace is any strict descendant of its cell, so no fixed
/// relative list can account for it. The walk reports a directory that carries
/// Cargo's exact marker, and any directory named `target` even without one, so
/// an unknown build location stays visible instead of silently weighing
/// nothing. It never descends into a reported directory, which is what keeps a
/// nested target from being counted twice, never follows a link, and skips
/// Git object data. Hidden workspaces and dependency subtrees are not assumed
/// empty: a subtree that cannot be read is reported by name as an unknown, so
/// it blocks admission and collection instead of weighing zero or aborting the
/// accounting of every other cell in the store.
fn discover(cell: &Path) -> Discovered {
    let mut caches = Vec::new();
    let mut unreadable = Vec::new();
    let mut pending = vec![cell.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            unreadable.push(directory);
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                unreadable.push(directory.clone());
                continue;
            };
            let name = entry.file_name();
            if name == ".git" {
                continue;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                unreadable.push(path);
                continue;
            };
            if kind.is_symlink() {
                // Reported so it is visible, never followed and never removed.
                if name == BUILD_DIR {
                    caches.push(path);
                }
                continue;
            }
            if !kind.is_dir() {
                continue;
            }
            if name == BUILD_DIR || has_cargo_marker(&path) {
                caches.push(path);
                continue;
            }
            pending.push(path);
        }
    }
    caches.sort();
    unreadable.sort();
    unreadable.dedup();
    Discovered { caches, unreadable }
}

/// Whether a discovered build location is a plain, genuinely empty directory.
///
/// A link is never followed to answer this: a build surface that points
/// somewhere else is not an empty one, and it is not adopted.
fn is_empty_directory(path: &Path) -> bool {
    real_directory(path) && fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

/// Cells of one store, refusing a symlinked cell root and the anchor itself.
fn cells_in(store: &Path) -> Result<Vec<PathBuf>> {
    let entries = fs::read_dir(store).map_err(io)?;
    let mut roots = Vec::new();
    for entry in entries {
        let entry = entry.map_err(io)?;
        let path = entry.path();
        if entry.file_name() == CELL_ANCHOR_DIR {
            continue;
        }
        if real_directory(&path) && fs::canonicalize(&path).ok().as_deref() == Some(path.as_path())
        {
            roots.push(path);
        }
    }
    roots.sort();
    Ok(roots)
}

fn real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

// Anchors must resolve to their exact lexical location. Never create through a
// symlinked parent; both store-level and per-cell directories are checked.
fn plain_anchor(anchor: &Path) -> bool {
    [anchor.parent(), Some(anchor)]
        .into_iter()
        .flatten()
        .all(|path| match fs::symlink_metadata(path) {
            Ok(metadata) => {
                metadata.is_dir()
                    && !metadata.file_type().is_symlink()
                    && fs::canonicalize(path).ok().as_deref() == Some(path)
            }
            Err(cause) => cause.kind() == std::io::ErrorKind::NotFound,
        })
}

fn ensure_plain_directory(path: &Path) -> Result<()> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(cause) if cause.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(cause) => return Err(io(cause)),
    }
    if !real_directory(path) || fs::canonicalize(path).ok().as_deref() != Some(path) {
        return Err(not_adoptable("controller anchor is not a plain directory"));
    }
    Ok(())
}

fn ensure_anchor(anchor: &Path) -> Result<()> {
    ensure_plain_directory(
        anchor
            .parent()
            .ok_or_else(|| not_adoptable("missing store anchor"))?,
    )?;
    ensure_plain_directory(anchor)
}

fn cell_identity(cell: &Path) -> std::result::Result<Value, String> {
    let metadata = fs::symlink_metadata(cell).map_err(|cause| cause.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("cell is no longer a plain directory".to_owned());
    }
    let created = metadata
        .created()
        .map_err(|cause| cause.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|cause| cause.to_string())?;
    Ok(json!({"device": metadata.dev(), "inode": metadata.ino(),
        "created_ns": created.as_nanos().to_string()}))
}

/// The controller anchor of one cell: one directory above the cell, where no
/// adapter grants a Worker any surface.
fn anchor_of(cell: &Path) -> Result<PathBuf> {
    let (Some(store), Some(name)) = (cell.parent(), cell.file_name()) else {
        return Err(unavailable(format!(
            "{} has no cell store to anchor it in",
            cell.display()
        )));
    };
    if name == CELL_ANCHOR_DIR {
        return Err(unavailable(
            "the controller anchor directory is not a cell".to_owned(),
        ));
    }
    Ok(store.join(CELL_ANCHOR_DIR).join(name))
}

fn store_root(path: &Path) -> Result<PathBuf> {
    let root = fs::canonicalize(path).map_err(|cause| {
        BridgeError::new(
            "cell_store_unavailable",
            format!(
                "the Worker cell store {} cannot be resolved: {cause}",
                path.display()
            ),
            "Create the managed cell store, or pass the store this dispatch actually uses. Nothing is measured or removed until the store is a real directory.",
        )
    })?;
    if !real_directory(&root) {
        return Err(BridgeError::new(
            "cell_store_unavailable",
            format!("{} is not a directory", root.display()),
            "Pass the managed cell store directory this dispatch actually uses.",
        ));
    }
    Ok(root)
}

// ------------------------------------------------------------------- the state --

/// What the controller anchor of one cell says.
enum Record {
    Absent,
    /// Unreadable, oversized, bound to another cell, or not the exact record
    /// shape. Unknown, and an unknown never grants a deletion.
    Malformed(String),
    Present(State),
}

struct State {
    owner: String,
    source_root: Option<PathBuf>,
    state: Lifecycle,
    session: String,
    started_at: Value,
}

impl Record {
    /// The checkout this cell is proven to belong to, or nothing.
    ///
    /// This is provenance, not permission: a state that forbids collection still
    /// names the checkout whose budget these bytes are accounted against.
    fn attribution(&self) -> Option<&Path> {
        match self {
            Self::Present(state) => state.source_root.as_deref(),
            _ => None,
        }
    }
}

fn read_record(anchor: &Path, cell: &Path) -> Record {
    if !plain_anchor(anchor) {
        return Record::Malformed("controller anchor is symlinked or unreadable".to_owned());
    }
    let bytes = match read_state(&anchor.join(CELL_STATE_FILE)) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Record::Absent,
        Err(reason) => return Record::Malformed(reason),
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return Record::Malformed(
            "the controller record is not readable JSON, so ownership is unknown".to_owned(),
        );
    };
    if value["schema_version"] != json!(STATE_SCHEMA) {
        return Record::Malformed(
            "the controller record has an unknown schema, so ownership is unknown".to_owned(),
        );
    }
    let (Some(owner), Some(state), Some(session), Some(recorded_cell)) = (
        value["owner"].as_str(),
        value["state"].as_str(),
        value["session"].as_str(),
        value["cell_root"].as_str(),
    ) else {
        return Record::Malformed(
            "the controller record is incomplete, so ownership is unknown".to_owned(),
        );
    };
    // An anchor names the exact cell it was written for. A cell replaced under
    // a retained anchor is unknown, not inherited.
    if Path::new(recorded_cell) != cell {
        return Record::Malformed(
            "the controller record was written for another cell, so ownership is unknown"
                .to_owned(),
        );
    }
    if !matches!(owner, OWNER_LUNA | OWNER_DEEPSEEK)
        || cell_identity(cell).ok().as_ref() != Some(&value["cell_identity"])
    {
        return Record::Malformed("unknown owner or replaced cell incarnation".to_owned());
    }
    let Some(lifecycle) = Lifecycle::parse(state) else {
        return Record::Malformed(format!(
            "the controller record names the unknown state {state}, so ownership is unknown"
        ));
    };
    let source_root = match &value["source_root"] {
        Value::Null => None,
        Value::String(recorded) => Some(PathBuf::from(recorded)),
        _ => {
            return Record::Malformed(
                "the controller record names no readable checkout, so ownership is unknown"
                    .to_owned(),
            );
        }
    };
    Record::Present(State {
        owner: owner.to_owned(),
        source_root,
        state: lifecycle,
        session: session.to_owned(),
        started_at: value["started_at"].clone(),
    })
}

fn read_state(path: &Path) -> std::result::Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(cause) => return Err(format!("the controller record is unreadable: {cause}")),
        Ok(metadata) => {
            if !metadata.file_type().is_file() || metadata.len() > MAX_STATE_BYTES {
                return Err(
                    "the controller record is not a bounded regular file, so ownership is unknown"
                        .to_owned(),
                );
            }
        }
    }
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| format!("the controller record is unreadable: {cause}"))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|cause| format!("the controller record is unreadable: {cause}"))?;
    Ok(Some(bytes))
}

/// Replace the record atomically, through a temporary file in the anchor. The
/// caller holds the cell's activity, so there is exactly one writer.
fn write_record(anchor: &Path, value: &Value) -> Result<()> {
    if !plain_anchor(anchor) {
        return Err(not_adoptable(
            "controller anchor is symlinked or unreadable",
        ));
    }
    let temporary = anchor.join(STATE_TEMPORARY);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .map_err(io)?;
    let mut bytes = serde_json::to_vec_pretty(value).map_err(io)?;
    bytes.push(b'\n');
    std::io::Write::write_all(&mut file, &bytes).map_err(io)?;
    file.sync_all().map_err(io)?;
    drop(file);
    fs::rename(&temporary, anchor.join(CELL_STATE_FILE)).map_err(io)
}

// ------------------------------------------------------------------- the locks --

fn open_lock(path: &Path, create: bool) -> Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .mode(0o600)
        // A lock reached through a symlink is somebody else's lock.
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(io)
}

fn store_lease(store: &Path) -> Result<File> {
    let anchor = store.join(CELL_ANCHOR_DIR);
    ensure_plain_directory(&anchor)?;
    let file = open_lock(&anchor.join(CELL_STORE_LOCK), true)?;
    FileExt::try_lock_exclusive(&file).map_err(|cause| {
        BridgeError::new(
            "cell_collector_busy",
            format!("another collector owns this cell store: {cause}"),
            "Retry once the other collector has finished. Caches are never removed without this serialization.",
        )
    })?;
    Ok(file)
}

/// Whether a dispatch may be live in this cell, without creating or changing
/// anything: [`plan`] must leave the store exactly as it found it.
///
/// An absent lock is explicit absence. A lock that cannot be inspected is
/// unknown, and unknown counts as live.
fn activity_live(anchor: &Path) -> bool {
    let path = anchor.join(CELL_ACTIVITY_LOCK);
    match fs::symlink_metadata(&path) {
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => true,
        Ok(_) => match open_lock(&path, false) {
            Ok(file) => FileExt::try_lock_exclusive(&file).is_err(),
            Err(_) => true,
        },
    }
}

fn session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{}-{nanos}", std::process::id())
}

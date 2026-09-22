//! Recovery of a failed cell start, and truthful accounting through unreadable
//! surfaces and eviction.
//!
//! Every fixture is a real directory tree in a temporary cell store this test
//! wrote itself, and every assertion goes through the public storage, cell and
//! durable job API - including the actual Luna consumer that opens a cell again
//! after a failed start and after a collection. No host cache is read or
//! removed, no provider is reached and no CLI is executed.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::storage::cells::{
    self, CELL_ANCHOR_DIR, CELL_STATE_FILE, CellAdmission, OWNER_LUNA,
};
use session_command_center_preview::storage::{self, CacheBudget};
use session_command_center_preview::worker::luna;
use tempfile::TempDir;

/// Exactly Cargo's own cache tag. A directory without it is never a cache.
const MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";
const MARKER_BYTES: u64 = MARKER.len() as u64;
const CORRUPT_JOB: &str = "66666666-6666-4666-8666-666666666666";

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    TempDir::new().expect("temporary directory")
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).expect("canonical path")
}

/// A checkout the cells can be attributed to.
fn checkout(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir_all(path.join(".git")).expect("git directory");
    fs::write(path.join(".git").join("HEAD"), b"ref: refs/heads/main\n").expect("git head");
    fs::create_dir_all(path.join("src")).expect("source directory");
    fs::write(path.join("src").join("keep.rs"), b"// source\n").expect("source file");
    canonical(&path)
}

/// A cell with exactly the four surfaces a Luna cell declares, all empty, as a
/// sandbox that had to create them beforehand leaves them.
fn luna_cell(store: &Path, name: &str) -> PathBuf {
    let cell = store.join(name);
    for surface in ["src", "target", "scratch", "tmp"] {
        fs::create_dir_all(cell.join(surface)).expect("cell surface");
    }
    canonical(&cell)
}

/// A Cargo cache with the exact marker and a payload, as one build leaves it.
fn cargo_cache(target: &Path, payload: usize) -> u64 {
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(target.join("CACHEDIR.TAG"), MARKER).expect("marker");
    fs::write(
        target.join("debug").join("artifact.bin"),
        vec![7u8; payload],
    )
    .expect("payload");
    payload as u64 + MARKER_BYTES
}

/// What a later build writes into a retained cache directory: Cargo tags a
/// directory it creates itself, never one that already exists, so a rebuild
/// adds no marker of its own.
fn rebuild(target: &Path, payload: usize) {
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(
        target.join("debug").join("artifact.bin"),
        vec![7u8; payload],
    )
    .expect("payload");
}

/// One complete controller lifecycle in a fresh cell, exactly as an adapter
/// runs it: take the activity, record the start, build, record the end.
fn terminal_cell(store: &Path, name: &str, source: &Path, payload: usize) -> PathBuf {
    let cell = luna_cell(store, name);
    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(source), OWNER_LUNA).expect("started record");
    cargo_cache(&cell.join("target"), payload);
    cells::record_terminal(&activity, &json!({"total_tokens": 17})).expect("terminal record");
    cell
}

fn admission(store: &Path, source: &Path, cache_bytes: u64) -> CellAdmission {
    CellAdmission {
        store_root: store.to_path_buf(),
        cell_root: None,
        source_root: Some(source.to_path_buf()),
        budget: CacheBudget {
            cache_bytes,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    }
}

/// The controller anchor of one cell: one directory above the cell itself.
fn record_of(cell: &Path) -> PathBuf {
    cell.parent()
        .expect("cell store")
        .join(CELL_ANCHOR_DIR)
        .join(cell.file_name().expect("cell name"))
        .join(CELL_STATE_FILE)
}

fn state_of(cell: &Path) -> Value {
    serde_json::from_slice(&fs::read(record_of(cell)).expect("controller record")).expect("json")
}

fn entry_of(document: &Value, path: &Path) -> Value {
    document["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|entry| entry["path"] == json!(path.to_string_lossy()))
        .unwrap_or_else(|| panic!("{} is not reported at all", path.display()))
        .clone()
}

fn removed(document: &Value) -> Vec<String> {
    document["removed"]
        .as_array()
        .expect("removed")
        .iter()
        .map(|removal| removal["path"].as_str().expect("path").to_owned())
        .collect()
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).expect("permissions");
}

fn is_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .expect("readable directory")
        .next()
        .is_none()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

// ------------------------------------------------- a start that cannot finish --

/// An initialization that fails before any dispatch leaves no ownership at all:
/// no record is invented, nothing is marked, and the very same cell starts for
/// real once the cause is repaired.
#[test]
fn a_failed_first_initialization_manufactures_no_running_ownership() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "fresh");
    let build = cell.join("target");
    // The sandbox created the build surface, and it cannot be written into.
    set_mode(&build, 0o555);

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a start that cannot initialize its surface is refused");

    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(
        refused.message.contains(&text(&build.join("CACHEDIR.TAG"))),
        "the refusal names the exact path it could not initialize: {}",
        refused.message
    );
    assert!(
        !record_of(&cell).exists(),
        "a failed start invented a running record"
    );
    assert!(
        is_empty(&build),
        "a failed start left its own marker behind"
    );
    assert_eq!(
        entry_of(
            &cells::plan(&admission(&store, &source, 0))
                .expect("plan")
                .to_json(),
            &build
        )["class"],
        json!("unknown_marker"),
        "an uninitialized surface is unknown, never an adopted cache"
    );
    // Nothing was started, so this dispatch has nothing to close either.
    let closing = cells::record_terminal(&activity, &json!({"cost": "unknown"}))
        .expect_err("a lifecycle that never started is not closed");
    assert_eq!(closing.code, "cell_state_not_adoptable");
    assert!(!record_of(&cell).exists());
    drop(activity);

    // The cause is repaired and the next actual start owns the cell.
    set_mode(&build, 0o755);
    let next = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&next, Some(&source), OWNER_LUNA).expect("a repaired cell starts");
    assert_eq!(state_of(&cell)["state"], json!("running"));
    assert_eq!(
        fs::read_to_string(build.join("CACHEDIR.TAG")).expect("marker"),
        MARKER
    );
    cargo_cache(&build, 4096);
    cells::record_terminal(&next, &json!({"total_tokens": 41})).expect("terminal record");
    drop(next);

    // The actual next consumer opens the cell, and its cache is collectable.
    let project = luna::TargetProject::open(&source).expect("target project");
    luna::WritableCell::open_for_target(&project, &cell).expect("the cell still opens");
    let collected = cells::admit(&admission(&store, &source, 0))
        .expect("the collection meets the budget")
        .to_json();
    assert_eq!(removed(&collected), vec![text(&build)]);
    assert_eq!(state_of(&cell)["usage"], json!({"total_tokens": 41}));
}

/// A failed resumed start keeps the previous terminal record byte for byte,
/// including the usage that record already carried, and the repaired cell is
/// adopted again afterwards.
#[test]
fn a_failed_resumed_initialization_preserves_the_previous_terminal_record_and_usage() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "resumed", &source, 2048);
    let build = cell.join("target");

    // The collector emptied the cache, and the surface can no longer be written.
    let collected = cells::admit(&admission(&store, &source, 0))
        .expect("the collection meets the budget")
        .to_json();
    assert_eq!(removed(&collected), vec![text(&build)]);
    set_mode(&build, 0o555);
    let before = fs::read(record_of(&cell)).expect("controller record");

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a start that cannot initialize its surface is refused");

    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert_eq!(
        fs::read(record_of(&cell)).expect("controller record"),
        before,
        "a failed start rewrote the previous terminal record"
    );
    let state = state_of(&cell);
    assert_eq!(state["state"], json!("terminal"));
    assert_eq!(state["usage"], json!({"total_tokens": 17}));
    // A start that failed owns nothing, so it cannot close the earlier one.
    let closing = cells::record_terminal(&activity, &json!({"cost": "unknown"}))
        .expect_err("a lifecycle this dispatch never opened is not closed");
    assert_eq!(closing.code, "cell_state_not_adoptable");
    assert_eq!(
        fs::read(record_of(&cell)).expect("controller record"),
        before
    );
    drop(activity);

    // Repaired, the same cell is adopted again and records its own usage.
    set_mode(&build, 0o755);
    let resumed = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&resumed, Some(&source), OWNER_LUNA).expect("a repaired cell resumes");
    cargo_cache(&build, 4096);
    cells::record_terminal(&resumed, &json!({"total_tokens": 23})).expect("terminal record");
    drop(resumed);

    assert_eq!(state_of(&cell)["usage"], json!({"total_tokens": 23}));
    let project = luna::TargetProject::open(&source).expect("target project");
    luna::WritableCell::open_for_target(&project, &cell).expect("the cell still opens");
    assert_eq!(
        entry_of(
            &cells::plan(&admission(&store, &source, 0))
                .expect("plan")
                .to_json(),
            &build
        )["class"],
        json!("prunable"),
        "the resumed lifecycle is the one the collector reads"
    );
}

/// One unwritable surface refuses the whole start, and the marker this attempt
/// already wrote into another surface is removed again. Anything the attempt did
/// not create is left exactly as it was, so the repaired cell is genuinely empty
/// and genuinely startable.
#[test]
fn a_partial_initialization_rolls_back_only_the_markers_it_created() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "partial");
    let build = cell.join("target");
    // A second build surface the adapter created deeper inside the same cell.
    let nested = cell.join("workspaces").join("alpha").join("target");
    fs::create_dir_all(&nested).expect("nested build surface");
    fs::write(cell.join("scratch").join("result.json"), b"{}\n").expect("earlier result");
    set_mode(&nested, 0o555);

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("one unwritable surface refuses the whole start");

    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(!record_of(&cell).exists(), "a partial start owns the cell");
    assert!(
        is_empty(&build),
        "the marker written into the first surface was not rolled back"
    );
    assert!(is_empty(&nested));
    assert!(
        cell.join("scratch").join("result.json").exists(),
        "a rollback removed content this attempt never created"
    );
    drop(activity);

    set_mode(&nested, 0o755);
    let next = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&next, Some(&source), OWNER_LUNA)
        .expect("a rolled back attempt leaves the cell startable");
    for surface in [&build, &nested] {
        assert_eq!(
            fs::read_to_string(surface.join("CACHEDIR.TAG")).expect("marker"),
            MARKER
        );
    }
    cells::record_terminal(&next, &json!({"total_tokens": 5})).expect("terminal record");
    assert_eq!(state_of(&cell)["state"], json!("terminal"));
}

// ------------------------------------------------------- unknowns and eviction --

/// An unreadable subtree is reported by name as an unknown number of bytes. It
/// blocks the admission and the collection of the whole store instead of
/// weighing zero or aborting the plan, and resolving it restores both.
#[test]
fn an_unreadable_subtree_is_a_named_unknown_that_blocks_admission_and_collection() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let mine = terminal_cell(&store, "mine", &source, 0);
    let other = terminal_cell(&store, "other", &source, 8192);
    let sealed = mine.join("scratch");
    fs::write(sealed.join("result.json"), b"{}\n").expect("earlier result");
    set_mode(&sealed, 0o000);
    let mut request = admission(&store, &source, 1024);
    request.cell_root = Some(mine.clone());

    let document = cells::plan(&request)
        .expect("an unreadable subtree does not abort the plan")
        .to_json();

    let entry = entry_of(&document, &sealed);
    assert_eq!(entry["class"], json!("unknown_bytes"));
    assert_eq!(
        entry["measured_bytes"],
        Value::Null,
        "unknown is never zero"
    );
    assert_eq!(entry["in_scope"], json!(true));
    assert!(
        document["unknown_cache_paths"]
            .as_array()
            .expect("unknown paths")
            .contains(&json!(text(&sealed)))
    );
    assert_eq!(document["decision"], json!("block"));
    assert!(
        document["block_reasons"]
            .as_array()
            .expect("block reasons")
            .iter()
            .any(|reason| reason
                .as_str()
                .is_some_and(|text| text.contains("unknown size"))),
        "the unknown is not the reason the request is blocked: {}",
        document["block_reasons"]
    );

    let refusal = cells::admit(&request).expect_err("an unknown blocks the admission");
    assert_eq!(refusal.code, "cache_budget_exceeded");
    let refused_plan = refusal.details.expect("the refusal carries its plan")["cache_plan"].clone();
    assert_eq!(
        removed(&refused_plan),
        Vec::<String>::new(),
        "an unknown must block the collection as well as the admission"
    );
    assert!(
        other
            .join("target")
            .join("debug")
            .join("artifact.bin")
            .exists(),
        "another cell's cache was collected on unaccounted bytes"
    );

    // The unknown is resolved, and the same request collects normally again.
    set_mode(&sealed, 0o700);
    let admitted = cells::admit(&request)
        .expect("a readable store admits")
        .to_json();
    assert_eq!(removed(&admitted), vec![text(&other.join("target"))]);
    assert!(sealed.join("result.json").exists());
}

/// A managed cache the build put outside `target` is discoverable only by the
/// exact Cargo marker it carries, so a collection that removed that marker would
/// delete it from the accounting instead of emptying it. It stays measured after
/// the cleanup and after the next build writes into it again.
#[test]
fn a_managed_cache_outside_the_build_directory_stays_measured_across_cleanup_and_rebuild() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "workspace");
    let managed = cell.join("workspaces").join("alpha").join("build-cache");

    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(&source), OWNER_LUNA).expect("started record");
    let built = cargo_cache(&managed, 8192);
    cells::record_terminal(&activity, &json!({"total_tokens": 17})).expect("terminal record");
    drop(activity);

    let before = cells::plan(&admission(&store, &source, 0))
        .expect("plan")
        .to_json();
    assert_eq!(entry_of(&before, &managed)["measured_bytes"], json!(built));

    // The retained marker is the only thing this cache still weighs afterwards,
    // so the budget it has to meet is the marker, not zero.
    let collected = cells::admit(&admission(&store, &source, MARKER_BYTES))
        .expect("the collection meets the budget")
        .to_json();
    assert!(removed(&collected).contains(&text(&managed)));
    assert!(
        !managed.join("debug").join("artifact.bin").exists(),
        "the disposable payload is collected"
    );
    // A directory named `target` is found again by its name, so it is emptied
    // completely, exactly as it was before.
    assert!(
        is_empty(&cell.join("target")),
        "a build directory keeps nothing"
    );

    let after = cells::plan(&admission(&store, &source, 0))
        .expect("plan")
        .to_json();
    let entry = entry_of(&after, &managed);
    assert_eq!(entry["class"], json!("prunable"));
    assert_eq!(entry["measured_bytes"], json!(MARKER_BYTES));

    // The next build writes into the retained directory without tagging it
    // again. Its bytes must be measured, not invisible.
    rebuild(&managed, 4096);
    let rebuilt = cells::plan(&admission(&store, &source, 0))
        .expect("plan")
        .to_json();
    assert_eq!(
        entry_of(&rebuilt, &managed)["measured_bytes"],
        json!(4096 + MARKER_BYTES)
    );
    assert_eq!(
        rebuilt["measured_cache_bytes"],
        json!(4096 + MARKER_BYTES),
        "a rebuilt managed cache disappeared from the accounting"
    );
}

/// A marker is content, never an empty build surface: a legacy directory that
/// holds nothing but Cargo's tag and has no controller record is still never
/// adopted, and its own marker is never rewritten.
#[test]
fn a_marker_only_legacy_target_is_still_never_adopted() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "legacy");
    let target = cell.join("target");
    fs::write(target.join("CACHEDIR.TAG"), MARKER).expect("legacy marker");
    let marker = fs::read(target.join("CACHEDIR.TAG")).expect("marker bytes");

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a marker alone is not an empty build surface");

    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(
        refused.message.contains("already held build content"),
        "{}",
        refused.message
    );
    assert!(!record_of(&cell).exists(), "no record is invented");
    drop(activity);

    let document = cells::plan(&admission(&store, &source, 0))
        .expect("plan")
        .to_json();
    assert_eq!(entry_of(&document, &target)["class"], json!("unregistered"));
    let refusal = cells::admit(&admission(&store, &source, 0))
        .expect_err("an unregistered legacy cache cannot satisfy the budget");
    assert_eq!(refusal.code, "cache_budget_exceeded");
    assert_eq!(
        fs::read(target.join("CACHEDIR.TAG")).expect("marker bytes"),
        marker,
        "the legacy marker was rewritten"
    );
}

// ------------------------------------------------------- the durable job seam --

/// A durable job file whose name is a job identifier but whose content cannot be
/// read names its exact local path in every consumer that hits it, and it is
/// left exactly as it is: nothing repairs, deletes, adopts or retries it, and the
/// submission it blocks stays refused.
#[test]
fn a_corrupted_durable_job_names_its_path_and_still_refuses_submission() {
    let host = temporary();
    let state = host.path().join("state");
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let source = checkout(host.path(), "checkout");
    let corrupt = directory.join(format!("{CORRUPT_JOB}.json"));
    fs::write(&corrupt, b"{ not json").expect("corrupt job record");
    let before = fs::read(&corrupt).expect("corrupt bytes");
    let named = text(&corrupt);

    let accounting = storage::plan(&state, Some(&source), CacheBudget::default())
        .expect_err("a corrupt durable record cannot be accounted");
    assert!(
        accounting.message.contains(&named),
        "the accounting failure does not name the job file: {}",
        accounting.message
    );

    let retrieval = jobs::get(&state, CORRUPT_JOB).expect_err("a corrupt record is not retrieved");
    assert!(
        retrieval.message.contains(&named),
        "the retrieval failure does not name the job file: {}",
        retrieval.message
    );

    let refused = jobs::start(
        &state,
        "cell-release-recovery",
        json!({
            "task": "bounded work",
            "model": "claude-opus-5-5",
            "cwd": text(&source),
            "filesystem_access": "isolated-worktree",
        }),
    )
    .expect_err("a corrupt durable record refuses the submission");
    assert!(
        refused.message.contains(&named),
        "the refused submission does not name the job file: {}",
        refused.message
    );

    assert_eq!(
        fs::read(&corrupt).expect("corrupt bytes"),
        before,
        "the corrupt record was repaired or rewritten"
    );
    let written: Vec<String> = fs::read_dir(&directory)
        .expect("job directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert_eq!(
        written,
        vec![format!("{CORRUPT_JOB}.json")],
        "a refused submission wrote a job or a key index"
    );
}

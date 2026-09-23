//! The Worker cell build-cache lifecycle and its actual adapter consumers.
//!
//! Every case here runs on a synthetic filesystem: a temporary cell store, a
//! temporary checkout and Cargo caches this test wrote itself. No host cache is
//! read or removed, no provider is reached and no CLI is executed.

use std::fs::{self, File};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use session_command_center_preview::routing;
use session_command_center_preview::storage::CacheBudget;
use session_command_center_preview::storage::cells::{
    self, CELL_ACTIVITY_LOCK, CELL_ANCHOR_DIR, CELL_STATE_FILE, CELL_STORE_LOCK, CellAdmission,
    OWNER_DEEPSEEK, OWNER_LUNA, SMALL_BUILD_ENV,
};
use session_command_center_preview::worker::deepseek;
use session_command_center_preview::worker::luna;
use tempfile::TempDir;

/// Exactly Cargo's own cache tag. A directory without it is never a cache.
const MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";
const MARKER_BYTES: u64 = MARKER.len() as u64;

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

/// A cell with exactly the four surfaces a Luna cell declares.
fn luna_cell(store: &Path, name: &str) -> PathBuf {
    let cell = store.join(name);
    for surface in ["src", "target", "scratch", "tmp"] {
        fs::create_dir_all(cell.join(surface)).expect("cell surface");
    }
    fs::write(cell.join("src").join("lib.rs"), b"// worker source\n").expect("cell source");
    fs::write(cell.join("scratch").join("result.json"), b"{}\n").expect("cell result");
    canonical(&cell)
}

/// A Cargo cache with the exact marker, a payload of the requested size and a
/// controlled modification time, so prune order is a property of the fixture.
fn cargo_cache(target: &Path, payload: usize, age_seconds: u64) -> u64 {
    fs::create_dir_all(target.join("debug")).expect("cache directory");
    fs::write(target.join("CACHEDIR.TAG"), MARKER).expect("marker");
    fs::write(
        target.join("debug").join("artifact.bin"),
        vec![7u8; payload],
    )
    .expect("payload");
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 - age_seconds);
    for file in [
        target.join("CACHEDIR.TAG"),
        target.join("debug").join("artifact.bin"),
    ] {
        File::options()
            .write(true)
            .open(&file)
            .expect("open for stamp")
            .set_modified(stamp)
            .expect("stamp");
    }
    payload as u64 + MARKER_BYTES
}

/// One complete controller lifecycle in a fresh cell, exactly as an adapter
/// runs it: take the activity, record the start, build, record the end.
fn terminal_cell(store: &Path, name: &str, source: &Path, payload: usize, age: u64) -> PathBuf {
    let cell = luna_cell(store, name);
    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(source), OWNER_LUNA).expect("started record");
    cargo_cache(&cell.join("target"), payload, age);
    cells::record_terminal(&activity, &json!({"total_tokens": 33})).expect("terminal record");
    cell
}

fn budget(cache_bytes: u64) -> CacheBudget {
    CacheBudget {
        cache_bytes,
        disk_reserve_bytes: 0,
        job_headroom_bytes: 0,
    }
}

fn generous() -> CacheBudget {
    budget(1024 * 1024 * 1024 * 1024)
}

fn admission(store: &Path, source: &Path, budget: CacheBudget) -> CellAdmission {
    CellAdmission {
        store_root: store.to_path_buf(),
        cell_root: None,
        source_root: Some(source.to_path_buf()),
        budget,
    }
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

fn cache_of(cell: &Path) -> PathBuf {
    cell.join("target")
}

fn payload_of(cell: &Path) -> PathBuf {
    cache_of(cell).join("debug").join("artifact.bin")
}

/// The controller anchor of one cell: one directory above the cell itself, so
/// no adapter grants a Worker any surface that reaches it.
fn anchor_of(cell: &Path) -> PathBuf {
    cell.parent()
        .expect("cell store")
        .join(CELL_ANCHOR_DIR)
        .join(cell.file_name().expect("cell name"))
}

fn is_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .expect("readable directory")
        .next()
        .is_none()
}

// ----------------------------------------------------- retention and eviction --

/// A useful warm cache below the budget is kept, and the cell it belongs to is
/// reused by the next dispatch instead of being refused.
#[test]
fn a_warm_cache_under_the_budget_is_kept_and_its_cell_is_reused() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "warm", &source, 8192, 900);

    let plan = cells::admit(&admission(&store, &source, generous())).expect("admitted");
    let document = plan.to_json();

    assert_eq!(document["decision"], json!("admit"));
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists(), "the warm cache must survive");
    assert_eq!(
        entry_of(&document, &cache_of(cell.as_path()))["class"],
        json!("prunable")
    );

    // The same cell serves the next dispatch: its own terminal record is what
    // makes a second run of this checkout legitimate.
    let activity = cells::hold_activity(&cell).expect("activity");
    cells::record_started(&activity, Some(&source), OWNER_LUNA).expect("warm reuse");
    assert!(
        payload_of(&cell).exists(),
        "reuse must not discard the warm cache"
    );
}

/// Under pressure exactly the oldest eligible cache goes, and the collector
/// stops as soon as the budget is met. A wrong implementation that sorts the
/// other way, or that empties the store, fails here.
#[test]
fn only_the_oldest_eligible_cache_goes_and_only_until_the_budget_is_met() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let old = terminal_cell(&store, "old", &source, 8192, 9000);
    let middle = terminal_cell(&store, "middle", &source, 4096, 5000);
    let new = terminal_cell(&store, "new", &source, 2048, 100);

    let plan = cells::admit(&admission(&store, &source, budget(6500))).expect("admitted");
    let document = plan.to_json();

    assert_eq!(
        removed(&document),
        vec![cache_of(old.as_path()).to_string_lossy().into_owned()],
        "only the oldest eligible cache is removed"
    );
    // The generated payload goes, the build surface itself stays, so the cell
    // is still the shape its adapter opens.
    assert!(!payload_of(&old).exists(), "the payload is collected");
    assert!(cache_of(&old).is_dir() && is_empty(&cache_of(&old)));
    assert!(
        payload_of(&middle).exists(),
        "a newer cache is not collected"
    );
    assert!(payload_of(&new).exists(), "a newer cache is not collected");

    // Source, results and the lifecycle record of the collected cell survive
    // the collection of its disposable cache.
    assert!(old.join("src").join("lib.rs").exists());
    assert!(old.join("scratch").join("result.json").exists());
    assert!(anchor_of(&old).join(CELL_STATE_FILE).exists());
}

/// A live dispatch keeps its cache, and so does the cell the request itself
/// runs in. Both are the same simultaneous-use protection seen from two sides.
#[test]
fn an_active_cell_and_the_requesting_cell_are_never_collected() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let live = terminal_cell(&store, "live", &source, 8192, 9000);
    let mine = terminal_cell(&store, "mine", &source, 8192, 8000);

    let held = cells::hold_activity(&live).expect("a live dispatch");
    let mut request = admission(&store, &source, budget(1024));
    request.cell_root = Some(mine.clone());
    let document = cells::admit(&request)
        .expect_err("the budget cannot be met without touching a protected cell")
        .details
        .expect("the refusal carries its plan")["cache_plan"]
        .clone();

    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&live).exists());
    assert!(payload_of(&mine).exists());
    assert_eq!(
        entry_of(&document, &cache_of(live.as_path()))["class"],
        json!("active_execution")
    );
    assert_eq!(
        entry_of(&document, &cache_of(mine.as_path()))["class"],
        json!("active_execution")
    );
    drop(held);
}

// ----------------------------------------------------------- unknown and legacy --

/// A crashed run leaves a running record. Releasing its advisory lock proves
/// nothing, so the cache stays protected and no later dispatch can close the
/// record it did not open.
#[test]
fn a_crashed_lifecycle_stays_protected_and_never_turns_terminal() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "crashed");
    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(&source), OWNER_LUNA).expect("started record");
    cargo_cache(&cache_of(&cell), 8192, 9000);
    // The process disappears without recording a terminal state.
    drop(activity);

    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("a protected cache cannot satisfy the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists());
    assert_eq!(
        entry_of(&document, &cache_of(cell.as_path()))["class"],
        json!("active_job")
    );

    // A new dispatch may neither adopt nor close the crashed lifecycle.
    let next = cells::hold_activity(&cell).expect("the lock itself is free again");
    let refused = cells::record_terminal(&next, &json!({"cost": "unknown"}))
        .expect_err("a crashed record is not closed by a later dispatch");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    let adoption = cells::record_started(&next, Some(&source), OWNER_LUNA)
        .expect_err("a running record is not adopted");
    assert_eq!(adoption.code, "cell_state_not_adoptable");
    assert_eq!(state_of(&cell)["state"], json!("running"));
}

/// A cache that was already there before this controller ever recorded the cell
/// is legacy. One successful new dispatch is not a recovery.
#[test]
fn a_legacy_cache_without_a_record_is_reported_and_preserved() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "legacy");
    cargo_cache(&cache_of(&cell), 8192, 9000);

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a preexisting cache is never adopted");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(
        !anchor_of(&cell).join(CELL_STATE_FILE).exists(),
        "no record is invented"
    );
    drop(activity);

    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("the legacy cache still counts against the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists());
    assert_eq!(
        entry_of(&document, &cache_of(cell.as_path()))["class"],
        json!("unregistered")
    );
}

/// An unreadable record is an unknown owner, and an unknown never grants a
/// deletion.
#[test]
fn a_malformed_record_is_unknown_ownership_and_preserved() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "malformed", &source, 8192, 9000);
    fs::write(anchor_of(&cell).join(CELL_STATE_FILE), b"{not json").expect("damaged record");

    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("an unknown cache cannot be collected to meet the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists());
    assert_eq!(
        entry_of(&document, &cache_of(cell.as_path()))["class"],
        json!("unknown_owner")
    );

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a malformed record is never adopted");
    assert_eq!(refused.code, "cell_state_not_adoptable");
}

/// A cell recorded against another checkout is neither measured nor removed,
/// and its record is never overwritten to confer ownership on this request.
#[test]
fn a_foreign_record_is_neither_measured_nor_overwritten() {
    let host = temporary();
    let store = canonical(host.path());
    let mine = checkout(host.path(), "mine");
    let theirs = checkout(host.path(), "theirs");
    let foreign = terminal_cell(&store, "foreign", &theirs, 8192, 9000);
    let record = anchor_of(&foreign).join(CELL_STATE_FILE);
    let before = fs::read(&record).expect("foreign record");

    let document = cells::plan(&admission(&store, &mine, budget(1024)))
        .expect("plan")
        .to_json();
    let entry = entry_of(&document, &cache_of(foreign.as_path()));
    assert_eq!(entry["class"], json!("other_project"));
    assert_eq!(entry["in_scope"], json!(false));
    assert_eq!(document["measured_cache_bytes"], json!(0));

    // Even a request that is over budget cannot take a foreign cache.
    let refusal = cells::admit(&admission(&store, &mine, budget(0)));
    assert!(refusal.is_err() || payload_of(&foreign).exists());
    assert!(payload_of(&foreign).exists());

    let activity = cells::hold_activity(&foreign).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&mine), OWNER_LUNA)
        .expect_err("a foreign record is never overwritten");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert_eq!(
        fs::read(&record).expect("foreign record"),
        before,
        "the foreign record must stay byte for byte as it was"
    );
}

/// A symlinked cache is reported and never followed, so nothing outside the
/// cell is ever removed through it.
#[test]
fn a_symlinked_cache_is_reported_and_never_followed() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let outside = host.path().join("outside-cache");
    cargo_cache(&outside, 8192, 9000);

    let cell = store.join("linked");
    for surface in ["src", "scratch", "tmp"] {
        fs::create_dir_all(cell.join(surface)).expect("cell surface");
    }
    symlink(&outside, cell.join("target")).expect("symlinked build surface");

    // A cache reached through a link is never measured either, so a request
    // that would have been blocked by its size is admitted without touching it.
    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect("a link is neither measured nor followed")
        .to_json();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert_eq!(
        entry_of(&document, &cell.join("target"))["class"],
        json!("symlink_refused")
    );
    assert!(
        outside.join("debug").join("artifact.bin").exists(),
        "the linked cache outside the cell survives"
    );
}

/// A build surface that points somewhere else is not an empty build surface. A
/// fresh cell whose target is a link is never adopted, whatever the link leads
/// to, so the lifecycle never gains authority over a path outside the cell.
#[test]
fn a_linked_build_surface_is_not_an_empty_one() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let elsewhere = host.path().join("empty-elsewhere");
    fs::create_dir_all(&elsewhere).expect("an empty directory outside the cell");

    let cell = store.join("linked-empty");
    fs::create_dir_all(cell.join("src")).expect("cell surface");
    symlink(&elsewhere, cell.join("target")).expect("linked build surface");
    let cell = canonical(&cell);

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("a linked build surface is never adopted");

    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(!anchor_of(&cell).join(CELL_STATE_FILE).exists());
    assert!(
        fs::symlink_metadata(cell.join("target"))
            .expect("the link")
            .file_type()
            .is_symlink(),
        "the link itself is left exactly as it was"
    );
}

/// A record written inside a cell is a claim, not evidence. A legacy DeepSeek
/// layout makes the cell root itself writable, so the only record that counts is
/// the controller's own one, outside every cell.
#[test]
fn a_forged_record_inside_a_cell_grants_no_deletion_authority() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = store.join("legacy-dsh");
    fs::create_dir_all(cell.join("workspace")).expect("legacy workspace");
    let cell = canonical(&cell);
    let cache = cell.join("workspace").join("target");
    cargo_cache(&cache, 8192, 9000);
    // Byte for byte the record a proven dispatch would have written, placed
    // where anything inside the cell can write it.
    fs::write(
        cell.join(CELL_STATE_FILE),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "cell_root": cell.display().to_string(),
            "owner": OWNER_DEEPSEEK,
            "source_root": source.display().to_string(),
            "state": "terminal",
            "session": "1-1",
            "started_at": "2026-09-09T18:00:00Z",
            "finished_at": "2026-09-09T18:30:00Z",
            "usage": {"cost": "unknown"},
        }))
        .expect("forged record bytes"),
    )
    .expect("forged record");

    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("a forged claim cannot make a cache collectable")
        .details
        .expect("plan")["cache_plan"]
        .clone();

    assert_eq!(removed(&document), Vec::<String>::new());
    assert_eq!(
        entry_of(&document, &cache)["class"],
        json!("unregistered"),
        "a claim inside the cell must not register it"
    );
    assert!(cache.join("debug").join("artifact.bin").exists());
}

/// New empty means empty. A build surface that already holds content this
/// controller never produced is not adopted just because it carries no Cargo
/// marker: an unmarked payload is unknown, and unknowns are preserved.
#[test]
fn a_nonempty_unmarked_build_surface_is_never_taken_for_a_new_cell() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "dirty");
    let stale = cache_of(&cell).join("debug").join("stale.bin");
    fs::create_dir_all(cache_of(&cell).join("debug")).expect("build directory");
    fs::write(&stale, vec![1u8; 4096]).expect("preexisting build content");

    let activity = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("preexisting build content is never adopted");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(
        !anchor_of(&cell).join(CELL_STATE_FILE).exists(),
        "no ownership is recorded for content this controller never produced"
    );
    drop(activity);

    // It is still measured and reported, and it is never removed.
    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("the unknown content still counts against the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert_eq!(
        entry_of(&document, &cache_of(&cell))["class"],
        json!("unknown_marker")
    );
    assert!(stale.exists());
}

/// Retention has to leave a usable cell behind: the disposable payload goes, the
/// build surface stays, and the actual Luna consumer opens the cell again.
#[test]
fn a_collected_cell_still_opens_and_serves_the_next_dispatch() {
    let host = temporary();
    let store = canonical(host.path());
    let project = checkout(host.path(), "project");
    let cell = terminal_cell(&store, "reused", &project, 8192, 9000);

    let document = cells::admit(&admission(&store, &project, budget(0)))
        .expect("the collection satisfies the budget")
        .to_json();
    assert_eq!(
        removed(&document),
        vec![cache_of(cell.as_path()).to_string_lossy().into_owned()]
    );

    let bound = luna::TargetProject::open(&project).expect("target project");
    let reopened =
        luna::WritableCell::open_for_target(&bound, &cell).expect("a collected cell still opens");
    let build = reopened.build();
    assert!(build.is_dir(), "the build surface is preserved");
    assert!(is_empty(&build), "its payload is not");
    assert!(cell.join("src").join("lib.rs").exists());
    assert!(cell.join("scratch").join("result.json").exists());

    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(&project), OWNER_LUNA)
        .expect("a collected cell is reusable");
}

/// A DeepSeek cell puts its workspace wherever the task was named, so no fixed
/// relative list can account for it. Every build location is measured where it
/// actually is, a nested one is not counted twice, and a link is neither
/// measured nor followed.
#[test]
fn every_build_location_is_measured_wherever_the_adapter_put_it() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let outside = host.path().join("outside-cache");
    let outside_bytes = cargo_cache(&outside, 16384, 9000);

    let cell = store.join("legacy");
    let task = cell.join("worktrees").join("task");
    fs::create_dir_all(&task).expect("task worktree");
    let cell = canonical(&cell);
    let task = canonical(&task);
    let cache = task.join("target");
    let direct = cargo_cache(&cache, 8192, 9000);
    let nested = cargo_cache(&cache.join("wasm32").join("target"), 4096, 9000);
    symlink(&outside, cell.join("target")).expect("linked build surface");

    let document = cells::plan(&admission(&store, &source, generous()))
        .expect("plan")
        .to_json();

    assert_eq!(
        document["measured_cache_bytes"],
        json!(direct + nested),
        "the deep cache is measured once, with everything under it"
    );
    assert_eq!(entry_of(&document, &cache)["class"], json!("unregistered"));
    assert_eq!(
        entry_of(&document, &cell.join("target"))["class"],
        json!("symlink_refused")
    );
    assert!(
        !document["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .any(|entry| entry["path"]
                == json!(cache.join("wasm32").join("target").to_string_lossy())),
        "a target inside a measured target is not a second entry"
    );

    // Because it is measured, it can block; because it is unregistered, it is
    // never collected to unblock anything.
    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("an unregistered cache still counts against the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(cache.join("debug").join("artifact.bin").exists());
    assert_eq!(
        fs::metadata(outside.join("debug").join("artifact.bin"))
            .expect("linked payload")
            .len()
            + MARKER_BYTES,
        outside_bytes,
        "nothing was reached through the link"
    );
}

// ---------------------------------------------------------- admission and locks --

/// A refused admission names its budget in a stable public code, carries the
/// plan Root reads, and removes nothing.
#[test]
fn a_refused_admission_names_the_budget_and_removes_nothing() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "warm", &source, 8192, 900);

    let refusal = cells::admit(&CellAdmission {
        store_root: store.clone(),
        cell_root: Some(cell.clone()),
        source_root: Some(source.clone()),
        budget: CacheBudget {
            cache_bytes: 8 * 1024 * 1024 * 1024,
            disk_reserve_bytes: u64::MAX,
            job_headroom_bytes: 0,
        },
    })
    .expect_err("an unreachable disk reserve refuses the request");

    assert_eq!(refusal.code, "cache_budget_exceeded");
    let document = refusal.details.expect("plan")["cache_plan"].clone();
    assert_eq!(document["decision"], json!("block"));
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(
        payload_of(&cell).exists(),
        "nothing is deleted to make room"
    );
}

/// A second dispatch in the same cell is refused. The lock it could not take is
/// never replaced, truncated or unlinked to make room for it.
#[test]
fn a_second_dispatch_in_the_same_cell_is_refused_and_keeps_the_lock() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "busy", &source, 4096, 900);
    let lock = anchor_of(&cell).join(CELL_ACTIVITY_LOCK);

    let held = cells::hold_activity(&cell).expect("first dispatch");
    let identity = fs::metadata(&lock).expect("lock").ino();
    let refused = cells::hold_activity(&cell).expect_err("a same-cell run is refused");

    assert_eq!(refused.code, "cell_activity_unavailable");
    assert_eq!(
        fs::metadata(&lock).expect("lock").ino(),
        identity,
        "the lock identity must not change under its holder"
    );
    assert_eq!(state_of(&cell)["state"], json!("terminal"));
    drop(held);
}

/// A cache is only ever collected under the very lock a dispatch takes, held
/// from before the re-validation until after the removal. A cell whose lock the
/// collector cannot take keeps its cache even when the plan called it prunable.
#[test]
fn a_cache_is_only_collected_under_the_lock_a_dispatch_would_take() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "unlockable", &source, 8192, 9000);
    // Whatever removed it, the exclusion a dispatch relies on is not available,
    // so this collector does not act. The next dispatch restores the lock.
    fs::remove_file(anchor_of(&cell).join(CELL_ACTIVITY_LOCK)).expect("remove the lock");

    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("nothing is removed without the lock, so the budget stays unmet")
        .details
        .expect("plan")["cache_plan"]
        .clone();

    // The plan still calls it collectable: only the locked recheck stops it.
    assert_eq!(
        entry_of(&document, &cache_of(&cell))["class"],
        json!("prunable")
    );
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists());
}

/// A terminal record that cannot be written leaves the persistent state
/// non-terminal, and a non-terminal cell keeps its cache.
#[test]
fn a_failed_terminal_record_leaves_the_state_nonterminal_and_the_cache_protected() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = luna_cell(&store, "unwritable");
    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(&source), OWNER_LUNA).expect("started record");
    cargo_cache(&cache_of(&cell), 8192, 9000);

    let anchor = anchor_of(&cell);
    let restore = fs::metadata(&anchor).expect("anchor").permissions().mode();
    fs::set_permissions(&anchor, fs::Permissions::from_mode(0o555)).expect("read-only anchor");
    let failure = cells::record_terminal(&activity, &json!({"total_tokens": 33}))
        .expect_err("the record cannot be written");
    fs::set_permissions(&anchor, fs::Permissions::from_mode(restore)).expect("restore");
    drop(activity);

    assert!(!failure.to_string().is_empty());
    assert_eq!(
        state_of(&cell)["state"],
        json!("running"),
        "an unrecorded ending stays non-terminal"
    );
    let document = cells::admit(&admission(&store, &source, budget(1024)))
        .expect_err("the protected cache cannot satisfy the budget")
        .details
        .expect("plan")["cache_plan"]
        .clone();
    assert_eq!(removed(&document), Vec::<String>::new());
    assert!(payload_of(&cell).exists());
}

/// Every lock and record this lifecycle relies on lives outside the directories
/// it deletes and outside every surface any Worker may write, which is the whole
/// cell: a DeepSeek legacy layout makes the cell root itself writable.
#[test]
fn the_locks_live_outside_every_deleted_and_worker_writable_path() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "collected", &source, 8192, 9000);

    let document = cells::admit(&admission(&store, &source, budget(0)))
        .expect("the collection satisfies the budget")
        .to_json();
    assert_eq!(
        removed(&document),
        vec![cache_of(cell.as_path()).to_string_lossy().into_owned()]
    );
    assert!(
        !payload_of(&cell).exists(),
        "the disposable payload is gone"
    );

    let anchor = anchor_of(&cell);
    for path in [
        anchor.join(CELL_ACTIVITY_LOCK),
        anchor.join(CELL_STATE_FILE),
        store.join(CELL_ANCHOR_DIR).join(CELL_STORE_LOCK),
    ] {
        assert!(
            path.exists(),
            "{} must survive the collection",
            path.display()
        );
        assert!(
            !path.starts_with(&cell),
            "{} must not live inside any cell a Worker writes",
            path.display()
        );
        assert!(
            path.starts_with(&store),
            "{} escapes the store",
            path.display()
        );
    }
}

fn state_of(cell: &Path) -> Value {
    serde_json::from_slice(&fs::read(anchor_of(cell).join(CELL_STATE_FILE)).expect("record"))
        .expect("record json")
}

// --------------------------------------------------------- the actual adapters --

/// The DeepSeek check plan carries the lightweight build settings into the
/// actual Harness subprocess, and exports no shared target directory.  Every
/// DSH route is retired, so no launch plan is built at all.
#[test]
fn the_deepseek_command_plans_carry_the_small_build_settings() {
    let request = deepseek_request();
    let report = deepseek_report(&request);
    let staged = deepseek::StagedSkills {
        root: PathBuf::from("/Users/mshkurat/.dsh/worker-skill-capsules/test-capsule"),
        names: vec!["ponytail".to_owned()],
        digests: std::collections::BTreeMap::new(),
    };

    let mut local = request.clone();
    local.local_unsafe = true;
    for launch in [&request, &local] {
        let refused = deepseek::build_command(launch, &report, &staged).expect_err("retired");
        assert!(refused.message().contains("retired for new dispatch"));
    }
    let probe = deepseek::build_check_command(&request, &report, &staged).expect("check plan");
    for (key, value) in SMALL_BUILD_ENV {
        assert_eq!(probe.environment.get(key), Some(&value.to_owned()));
    }
    // The permitted control paths stay exactly where they were, and no
    // shared target directory is exported.
    assert_eq!(
        probe.environment.get("TMPDIR"),
        Some(&report.control_dir.join(".tmp").display().to_string())
    );
    assert!(!probe.environment.contains_key("CARGO_TARGET_DIR"));
}

/// The Luna write plan injects the same settings into the Worker and every
/// process it starts, without disturbing the cell's own build and temp paths.
#[test]
fn the_luna_write_plan_carries_the_small_build_settings() {
    let host = temporary();
    let project = checkout(host.path(), "project");
    let cell = luna_cell(host.path(), "luna-cell");
    let bound = luna::TargetProject::open(&project).expect("target project");
    let cell = luna::WritableCell::open_for_target(&bound, &cell).expect("bounded cell");
    let request = luna_request(host.path(), &cell, true);

    let plan = luna::plan_isolated_write(&request).expect("write plan");
    let rendered = plan
        .args
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let environment = plan
        .environment
        .iter()
        .cloned()
        .collect::<std::collections::BTreeMap<_, _>>();
    for (key, value) in SMALL_BUILD_ENV {
        assert_eq!(environment.get(key), Some(&value.to_owned()));
        assert!(
            rendered.contains(&format!("shell_environment_policy.set.{key}=\"{value}\"")),
            "{key} never reaches the actual subprocess environment"
        );
    }
    assert_eq!(
        environment["CARGO_TARGET_DIR"],
        cell.build().display().to_string(),
        "the cell keeps its own build directory"
    );
    assert_eq!(environment["TMPDIR"], cell.temp().display().to_string());
    assert_eq!(cell.target_project(), Some(project.as_path()));
}

/// A refused budget stops the Luna dispatch before the CLI is attested and
/// before a single material input is read, and the refusal keeps its receipt.
#[test]
fn a_blocked_luna_admission_reaches_no_cli_and_no_material_input() {
    let host = temporary();
    let project = checkout(host.path(), "project");
    let cell = luna_cell(host.path(), "blocked-cell");
    let bound = luna::TargetProject::open(&project).expect("target project");
    let cell = luna::WritableCell::open_for_target(&bound, &cell).expect("bounded cell");
    // Neither the frozen inputs nor the qualification exist: a dispatch that
    // did not stop at the budget would fail with one of those instead.
    let request = luna_request(host.path(), &cell, false);

    let failure = luna::dispatch_isolated_write_with_budget(
        &request,
        CacheBudget {
            cache_bytes: 0,
            disk_reserve_bytes: u64::MAX,
            job_headroom_bytes: 0,
        },
    )
    .expect_err("the budget refuses this dispatch");

    assert!(
        failure.to_string().contains("cache_budget_exceeded"),
        "the refusal must name the budget, not a later failure: {failure}"
    );
    let receipt: Value =
        serde_json::from_slice(&fs::read(&request.dispatch.receipt).expect("failure receipt"))
            .expect("receipt json");
    assert_eq!(receipt["status"], json!("failed"));
    assert!(
        receipt["error"]
            .as_str()
            .is_some_and(|text| text.contains("cache_budget_exceeded"))
    );
    assert_eq!(receipt["cache_lifecycle"]["adopted"], json!(true));
    // Nothing was staged into the cell, and the refused dispatch closed its own
    // lifecycle instead of leaving the cell stuck in a running state.
    assert!(!cell.build().join("debug").exists());
    assert_eq!(state_of(cell.root())["state"], json!("terminal"));
}

/// The historical exact beta request, with every pinned artifact a
/// qualification would have supplied.  It and the V4 identities are retired
/// and may not start a dispatch at all.
fn deepseek_request() -> deepseek::DispatchRequest {
    let mut request = deepseek::DispatchRequest::with_defaults(
        "/Users/mshkurat/.dsh/worker-cells/test/workspace",
        "/Users/mshkurat/repos/scalens",
    );
    request.route = deepseek::Route::FlashBeta;
    request.control_dir = Some(PathBuf::from(
        "/Users/mshkurat/.dsh/worker-cells/test/control",
    ));
    request.task = Some("inspect the bounded packet".to_owned());
    request.harness_qualification = Some(deepseek::HarnessRecord {
        release: "dsh-v0.1.0-rc.8".to_owned(),
        commit: "0f6ac3c1d4f8e2a7b6c5d4e3f2a1b0c9d8e7f6a5".to_owned(),
        dirty: false,
        qualified_routes: vec![routing::EXACT_BETA_ROUTE_ID.to_owned()],
    });
    request.expected_harness_commit = "0f6ac3c1d4f8e2a7b6c5d4e3f2a1b0c9d8e7f6a5".to_owned();
    request.beta_patch = Some(PathBuf::from(
        "/Users/mshkurat/repos/scalens/scripts/deepseek-harness-beta-flat.patch.yml",
    ));
    request.beta_patch_sha256 = Some("c".repeat(64));
    request
}

fn deepseek_report(request: &deepseek::DispatchRequest) -> deepseek::PreflightReport {
    deepseek::PreflightReport {
        route: request.route,
        model: request.route.model().to_owned(),
        reasoning: "max".to_owned(),
        workspace: PathBuf::from("/Users/mshkurat/.dsh/worker-cells/test/workspace"),
        control_dir: PathBuf::from("/Users/mshkurat/.dsh/worker-cells/test/control"),
        worker_skill_dir: PathBuf::from("/Users/mshkurat/.dsh/worker-skill-capsules/test-capsule"),
        permission: request.permission,
        tools_mode: request.route.tools_mode().to_owned(),
        sandbox_backend: "nono".to_owned(),
        harness_commit: deepseek::HARNESS_COMMIT.to_owned(),
        harness_cli: request.harness_cli(),
        staged_skills: "ponytail,rtk-evidence,orch-worker".to_owned(),
        task: request.task.clone(),
        project_root: None,
        nono_version: Some(deepseek::NONO_VERSION.to_owned()),
        rtk_version: Some(deepseek::RTK_VERSION.to_owned()),
    }
}

/// One isolated write request. `qualified` decides whether the frozen inputs
/// and the write qualification exist at all.
fn luna_request(
    root: &Path,
    cell: &luna::WritableCell,
    qualified: bool,
) -> luna::IsolatedWriteRequest {
    let inputs = root.join("inputs");
    fs::create_dir_all(&inputs).expect("inputs");
    if qualified {
        for (name, body) in [
            ("packet.json", "{}"),
            ("gate.json", "{}"),
            ("schema.json", "{}"),
            ("context.md", "frozen context"),
            ("prompt.md", "frozen prompt"),
            ("skill.md", "frozen skill"),
        ] {
            fs::write(inputs.join(name), body).expect("input");
        }
    }
    luna::IsolatedWriteRequest {
        dispatch: luna::DispatchRequest {
            packet: inputs.join("packet.json"),
            context: inputs.join("context.md"),
            skills: vec![inputs.join("skill.md")],
            gate_bundle: inputs.join("gate.json"),
            prompt: inputs.join("prompt.md"),
            output_schema: inputs.join("schema.json"),
            parent_packet_digest: "a".repeat(64),
            receipt: cell.scratch().join("receipt.json"),
            route: luna::LunaRoute::from_manifest(
                &serde_json::from_slice(include_bytes!(
                    "../../../plugins/scalens/assets/capability-profiles.json"
                ))
                .expect("shipped manifest"),
                luna::DEFAULT_WRITE_ROUTE,
            )
            .expect("isolated-write route"),
            timeout: Duration::from_secs(120),
            sessions_root: root.join("sessions"),
            codex_binary: root.join("no-such-codex"),
            harness_state: root.join("harness-state"),
        },
        cell: cell.clone(),
        permission_profile: "worker-cell".to_owned(),
        qualification: qualified.then(|| luna::WriteQualification {
            observed_at: "2026-09-09T18:30:00Z".to_owned(),
            codex_version: "9.1.2".to_owned(),
            probe_receipt_sha256: "b".repeat(64),
            exec_permission_selector: luna::exec_permission_selector("worker-cell"),
            expected_sandbox_policy: Some(cell.expected_containment()),
        }),
    }
}

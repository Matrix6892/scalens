//! The typed cell lifecycle of `scalens.cell-lifecycle.v1`, seen through its
//! real consumers.
//!
//! The contract defines exactly three known states: `running`, `terminal` and
//! `report_only_unmanaged_dispatch`. The last one is known, preserved evidence
//! that a cleanup qualification is invalid - not a malformed record and not a
//! running one - so the writer, the reader, the next managed start and the
//! collector must all agree on it. A reader that only knows two of the three
//! silently drops the repeat invalidation and reports a known state as unknown,
//! which is exactly what the cases below detect.
//!
//! Every fixture is a real directory tree in a temporary cell store this test
//! wrote itself, and every assertion goes through the public cell API and the
//! actual Luna consumer that opens a cell again. No host cache is read or
//! removed, no provider is reached and no CLI is executed.

use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, FixedOffset};
use serde_json::{Value, json};
use session_command_center_preview::storage::CacheBudget;
use session_command_center_preview::storage::cells::{
    self, CELL_ANCHOR_DIR, CELL_STATE_FILE, CellAdmission, OWNER_LUNA,
};
use session_command_center_preview::worker::luna;
use tempfile::TempDir;

/// Exactly Cargo's own cache tag. A directory without it is never a cache.
const MARKER: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";
const MARKER_BYTES: u64 = MARKER.len() as u64;
/// The exact spelling the controller writes for an invalidated cell.
const UNMANAGED: &str = "report_only_unmanaged_dispatch";

/// What one managed dispatch observed, so a lost or invented usage is visible.
/// An unobservable cost is recorded as unknown, never as zero.
fn usage() -> Value {
    json!({"total_tokens": 17, "cost": "unknown"})
}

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
fn cargo_cache(target: &Path, payload: usize, age_seconds: u64) {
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
}

/// The apparent size of such a cache: its payload plus its marker.
fn measured(payload: usize) -> u64 {
    payload as u64 + MARKER_BYTES
}

/// One complete managed lifecycle in a fresh cell, exactly as an adapter runs
/// it: take the activity, record the start, build, record the observed usage.
fn terminal_cell(store: &Path, name: &str, source: &Path, payload: usize, age: u64) -> PathBuf {
    let cell = luna_cell(store, name);
    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_started(&activity, Some(source), OWNER_LUNA).expect("started record");
    cargo_cache(&cache_of(&cell), payload, age);
    cells::record_terminal(&activity, &usage()).expect("terminal record");
    cell
}

/// One dispatch that could not prove its own boundary, as an adapter records it.
fn unmanaged_dispatch(cell: &Path) {
    let activity = cells::hold_activity(cell).expect("cell activity");
    cells::record_unmanaged(&activity).expect("recorded invalidation");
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

fn cache_of(cell: &Path) -> PathBuf {
    cell.join("target")
}

fn payload_of(cell: &Path) -> PathBuf {
    cache_of(cell).join("debug").join("artifact.bin")
}

/// The controller record of one cell, in the anchor one directory above it.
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

fn reason_of(entry: &Value) -> String {
    entry["reason"].as_str().expect("reason").to_owned()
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

/// An independent reading of a recorded timestamp: the record keeps the same
/// RFC 3339 format the rest of this controller writes.
fn moment(value: &Value) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(value.as_str().expect("a recorded timestamp"))
        .expect("an RFC 3339 timestamp")
}

/// The plan a refused admission carries with it.
fn refused_plan(store: &Path, source: &Path, budget: CacheBudget) -> Value {
    cells::admit(&admission(store, source, budget))
        .expect_err("a preserved cache cannot satisfy the budget")
        .details
        .expect("the refusal carries its plan")["cache_plan"]
        .clone()
}

// ------------------------------------------------------- the known invalidation --

/// A repeat unmanaged dispatch records *its own* activity and keeps everything
/// the managed lifecycle it replaced had observed. Then the next managed start,
/// the next close, the plan and the collector all name the invalidation instead
/// of calling the state unknown or running.
#[test]
fn a_repeat_unmanaged_dispatch_records_this_activity_and_preserves_usage_and_identity() {
    const PAYLOAD: usize = 8192;
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "invalidated", &source, PAYLOAD, 9000);
    let terminal = state_of(&cell);
    assert_eq!(terminal["state"], json!("terminal"));

    unmanaged_dispatch(&cell);
    let first = state_of(&cell);
    assert_eq!(first["state"], json!(UNMANAGED));
    assert_eq!(first["usage"], usage(), "the observed usage was lost");

    // The second unmanaged dispatch runs under a fresh activity. Its evidence
    // must name that activity, which a reader that treats the state it just
    // wrote as unknown cannot do: it returns silently and leaves the first
    // session here. Everything the managed lifecycle recorded is carried over.
    unmanaged_dispatch(&cell);
    let second = state_of(&cell);
    assert_eq!(second["state"], json!(UNMANAGED));
    assert_ne!(
        second["cleanup_invalidation"]["session"], first["cleanup_invalidation"]["session"],
        "the repeat invalidation did not record its own activity"
    );
    assert!(
        moment(&second["cleanup_invalidation"]["at"])
            >= moment(&first["cleanup_invalidation"]["at"]),
        "the repeat invalidation is older than the one it replaced"
    );
    for field in [
        "schema_version",
        "cell_root",
        "cell_identity",
        "owner",
        "source_root",
        "session",
        "started_at",
        "finished_at",
        "usage",
    ] {
        assert_eq!(
            second[field], terminal[field],
            "{field} was not preserved across the repeat invalidation"
        );
    }

    // The next managed start is refused by name: the cell is neither unknown nor
    // running, and no successful dispatch recovers it.
    let next = cells::hold_activity(&cell).expect("cell activity");
    let refused = cells::record_started(&next, Some(&source), OWNER_LUNA)
        .expect_err("an invalidated cell is never continued");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    assert!(
        refused.message.contains("unmanaged"),
        "the refusal must name the invalidation: {}",
        refused.message
    );
    assert!(
        !refused.message.contains("unknown state") && !refused.message.contains("running"),
        "known evidence was reported as unknown or as running: {}",
        refused.message
    );
    let closing = cells::record_terminal(&next, &json!({"total_tokens": 99}))
        .expect_err("an invalidated cell is never turned terminal");
    assert_eq!(closing.code, "cell_state_not_adoptable");
    drop(next);
    assert_eq!(state_of(&cell), second, "a refusal rewrote the evidence");

    // The read-only plan measures the actual bytes under the named invalidation.
    let document = cells::plan(&admission(&store, &source, generous()))
        .expect("plan")
        .to_json();
    let reported = entry_of(&document, &cache_of(&cell));
    assert_eq!(reported["class"], json!("unregistered"));
    assert_eq!(reported["in_scope"], json!(true));
    assert_eq!(reported["measured_bytes"], json!(measured(PAYLOAD)));
    assert!(
        reason_of(&reported).contains("unmanaged"),
        "the plan must name the invalidation: {}",
        reason_of(&reported)
    );

    // Under pressure the collector still refuses it, and the refusal accounts
    // for the bytes that are really there.
    let refusal = refused_plan(&store, &source, budget(1024));
    assert_eq!(removed(&refusal), Vec::<String>::new());
    assert_eq!(
        refusal["measured_cache_bytes"],
        json!(measured(PAYLOAD)),
        "preserved bytes must stay accounted for"
    );
    assert!(
        reason_of(&entry_of(&refusal, &cache_of(&cell))).contains("unmanaged"),
        "the refusal must name the invalidation"
    );
    assert!(
        payload_of(&cell).exists(),
        "a preserved cache was collected"
    );
    assert_eq!(
        state_of(&cell),
        second,
        "the collector rewrote the evidence"
    );

    // The next real consumer still opens the cell after every refusal.
    let project = luna::TargetProject::open(&source).expect("target project");
    luna::WritableCell::open_for_target(&project, &cell).expect("the cell still opens");
}

/// A state one character away from the known invalidation is still unknown, and
/// preexisting unknown content is never rewritten into a state this controller
/// would then appear to own.
#[test]
fn a_state_outside_the_contract_stays_unknown_and_its_record_is_left_untouched() {
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "unknown", &source, 8192, 9000);
    let record = record_of(&cell);
    let mut forged = state_of(&cell);
    forged["state"] = json!("report_only_unmanaged_dispatch_v9");
    fs::write(&record, serde_json::to_vec_pretty(&forged).expect("json")).expect("forged record");
    let before = fs::read(&record).expect("record bytes");

    let activity = cells::hold_activity(&cell).expect("cell activity");
    cells::record_unmanaged(&activity).expect("an unknown record is reported, not repaired");
    let refused = cells::record_started(&activity, Some(&source), OWNER_LUNA)
        .expect_err("an unknown record is never adopted");
    assert_eq!(refused.code, "cell_state_not_adoptable");
    drop(activity);
    assert_eq!(
        fs::read(&record).expect("record bytes"),
        before,
        "preexisting unknown content was rewritten"
    );

    let refusal = refused_plan(&store, &source, budget(1024));
    assert_eq!(removed(&refusal), Vec::<String>::new());
    assert_eq!(
        entry_of(&refusal, &cache_of(&cell))["class"],
        json!("unknown_owner")
    );
    assert!(payload_of(&cell).exists(), "an unknown cache was collected");
}

/// The invalidation narrows collection to exactly the invalidated cell: an
/// eligible terminal sibling is still collected in the same store, and both
/// cells stay openable afterwards.
#[test]
fn a_terminal_sibling_is_still_collected_while_the_invalidated_cell_is_preserved() {
    const PAYLOAD: usize = 8192;
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let collectable = terminal_cell(&store, "collectable", &source, PAYLOAD, 9000);
    let invalidated = terminal_cell(&store, "invalidated", &source, PAYLOAD, 8000);
    unmanaged_dispatch(&invalidated);

    // A budget one eligible cache short: the collector must take the eligible
    // one and stop, instead of either touching the preserved cell or giving up.
    let document = cells::admit(&admission(&store, &source, budget(measured(PAYLOAD) + 1)))
        .expect("the eligible collection meets the budget")
        .to_json();

    assert_eq!(
        removed(&document),
        vec![cache_of(&collectable).to_string_lossy().into_owned()],
        "exactly the eligible cache is collected"
    );
    assert!(
        !payload_of(&collectable).exists(),
        "the payload is collected"
    );
    assert!(cache_of(&collectable).is_dir() && is_empty(&cache_of(&collectable)));
    assert!(
        payload_of(&invalidated).exists(),
        "the invalidated cache was collected"
    );
    assert_eq!(
        entry_of(&document, &cache_of(&invalidated))["class"],
        json!("unregistered")
    );
    assert_eq!(state_of(&invalidated)["state"], json!(UNMANAGED));
    assert_eq!(state_of(&invalidated)["usage"], usage());

    // Both cells remain the shape the next dispatch opens.
    let project = luna::TargetProject::open(&source).expect("target project");
    luna::WritableCell::open_for_target(&project, &collectable)
        .expect("the collected cell still opens");
    luna::WritableCell::open_for_target(&project, &invalidated)
        .expect("the preserved cell still opens");
}

/// An invalidation that cannot be written reports that failure instead of
/// claiming it happened, keeps the evidence that is already there byte for byte,
/// and leaves the cell usable for the next consumer.
#[test]
fn a_failed_repeat_invalidation_reports_it_and_preserves_the_recorded_evidence() {
    const PAYLOAD: usize = 8192;
    let host = temporary();
    let store = canonical(host.path());
    let source = checkout(host.path(), "checkout");
    let cell = terminal_cell(&store, "unwritable", &source, PAYLOAD, 9000);
    unmanaged_dispatch(&cell);
    let record = record_of(&cell);
    let before = fs::read(&record).expect("record bytes");
    let anchor = record.parent().expect("cell anchor").to_path_buf();

    // The anchor becomes unwritable between the two invalidations, so the
    // atomic replacement fails before it can publish anything.
    set_mode(&anchor, 0o500);
    let activity = cells::hold_activity(&cell).expect("cell activity");
    let failure = cells::record_unmanaged(&activity)
        .expect_err("an invalidation that cannot be written is never reported as written");
    drop(activity);
    set_mode(&anchor, 0o700);

    assert!(!failure.message.is_empty(), "the failure must name itself");
    assert_eq!(
        fs::read(&record).expect("record bytes"),
        before,
        "a failed write damaged the recorded evidence"
    );

    // The consumers still see the invalidation that really is recorded, and the
    // cache it protects is still there.
    let refusal = refused_plan(&store, &source, budget(1024));
    assert_eq!(removed(&refusal), Vec::<String>::new());
    assert_eq!(
        entry_of(&refusal, &cache_of(&cell))["class"],
        json!("unregistered")
    );
    assert_eq!(refusal["measured_cache_bytes"], json!(measured(PAYLOAD)));
    assert!(
        payload_of(&cell).exists(),
        "a preserved cache was collected"
    );
    let project = luna::TargetProject::open(&source).expect("target project");
    luna::WritableCell::open_for_target(&project, &cell).expect("the cell still opens");
}

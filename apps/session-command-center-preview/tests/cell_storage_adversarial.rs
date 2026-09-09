use serde_json::json;
use session_command_center_preview::{
    storage::{
        CacheBudget,
        cells::{self, CellAdmission},
    },
    worker::luna::WritableCell,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
struct Fixture {
    _tmp: tempfile::TempDir,
    store: PathBuf,
    source: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let store = tmp.path().join("cells");
        let source = tmp.path().join("project");
        fs::create_dir(&store).unwrap();
        fs::create_dir(&source).unwrap();
        Self {
            _tmp: tmp,
            store: fs::canonicalize(store).unwrap(),
            source: fs::canonicalize(source).unwrap(),
        }
    }
    fn request(&self) -> CellAdmission {
        CellAdmission {
            store_root: self.store.clone(),
            cell_root: None,
            source_root: Some(self.source.clone()),
            budget: CacheBudget {
                cache_bytes: 1,
                disk_reserve_bytes: 0,
                job_headroom_bytes: 0,
            },
        }
    }
    fn cache(&self, path: &Path) {
        fs::create_dir_all(path).unwrap();
        fs::write(
            path.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .unwrap();
        fs::write(path.join("artifact"), [1u8; 2048]).unwrap();
    }
}
#[test]
fn writable_root_cannot_manufacture_collection_authority() {
    let f = Fixture::new();
    let cell = f.store.join("legacy-root");
    f.cache(&cell.join("workspace/target"));
    fs::write(cell.join(cells::CELL_STATE_FILE),serde_json::to_vec(&json!({"schema_version":1,"owner":"deepseek","source_root":f.source,"state":"terminal","session":"worker-invented","started_at":"2026-09-09T00:00:00Z","finished_at":"2026-09-09T00:00:01Z","usage":{}})).unwrap()).unwrap();
    let _ = cells::admit(&f.request());
    assert!(
        cell.join("workspace/target/artifact").exists(),
        "worker-forged lifecycle granted deletion authority"
    );
}
#[test]
fn nonempty_unmarked_target_cannot_be_adopted_then_deleted() {
    let f = Fixture::new();
    let c = WritableCell::create_bridge_cell(&f.store, "legacy").unwrap();
    let target = c.root().join("target");
    fs::write(target.join("unknown-payload"), "retained").unwrap();
    let a = cells::hold_activity(c.root()).unwrap();
    let started = cells::record_started(&a, Some(&f.source), "luna");
    if started.is_ok() {
        f.cache(&target);
        cells::record_terminal(&a, &json!({})).unwrap();
    }
    drop(a);
    let _ = cells::admit(&f.request());
    assert!(
        target.join("unknown-payload").exists(),
        "later Cargo marker laundered preexisting unknown content"
    );
    assert!(started.is_err(), "unknown nonempty cache was adopted");
}
#[test]
fn retained_luna_cell_can_be_opened_after_cache_eviction() {
    let f = Fixture::new();
    let c = WritableCell::create_bridge_cell(&f.store, "reusable").unwrap();
    let a = cells::hold_activity(c.root()).unwrap();
    cells::record_started(&a, Some(&f.source), "luna").unwrap();
    f.cache(&c.root().join("target"));
    cells::record_terminal(&a, &json!({})).unwrap();
    drop(a);
    cells::admit(&f.request()).unwrap();
    assert!(
        WritableCell::open(c.root()).is_ok(),
        "cleanup broke the retained cell's actual open consumer"
    );
}
#[test]
fn alternate_workspace_cache_is_accounted_report_only() {
    let f = Fixture::new();
    let target = f.store.join("legacy/worktrees/task/target");
    f.cache(&target);
    let p = cells::plan(&f.request()).unwrap();
    assert!(
        p.measured_cache_bytes >= 2048,
        "valid alternate DSH workspace disappeared from accounting"
    );
    let _ = cells::admit(&f.request());
    assert!(target.join("artifact").exists());
}

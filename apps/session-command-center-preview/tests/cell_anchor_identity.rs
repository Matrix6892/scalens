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
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};
fn cache(p: &Path) {
    fs::create_dir_all(p).unwrap();
    fs::write(
        p.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();
    fs::write(p.join("artifact"), [1u8; 2048]).unwrap();
}
fn setup() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(t.path()).unwrap();
    let store = root.join("cells");
    let source = root.join("project");
    fs::create_dir(&store).unwrap();
    fs::create_dir(&source).unwrap();
    let c = WritableCell::create_bridge_cell(&store, "one").unwrap();
    let a = cells::hold_activity(c.root()).unwrap();
    cells::record_started(&a, Some(&source), "luna").unwrap();
    cache(&c.root().join("target"));
    cells::record_terminal(&a, &json!({})).unwrap();
    drop(a);
    (t, store, source, c.root().to_path_buf())
}
fn req(store: PathBuf, source: PathBuf) -> CellAdmission {
    CellAdmission {
        store_root: store,
        cell_root: None,
        source_root: Some(source),
        budget: CacheBudget {
            cache_bytes: 1,
            disk_reserve_bytes: 0,
            job_headroom_bytes: 0,
        },
    }
}
#[test]
fn symlinked_anchor_does_not_grant_cleanup() {
    let (t, store, source, c) = setup();
    let anchor = store.join(cells::CELL_ANCHOR_DIR);
    let outside = t.path().join("outside");
    fs::rename(&anchor, &outside).unwrap();
    symlink(&outside, &anchor).unwrap();
    let _ = cells::admit(&req(store, source));
    assert!(
        c.join("target/artifact").exists(),
        "symlinked authority was trusted"
    );
}
#[test]
fn recreated_cell_does_not_inherit_same_path_authority() {
    let (t, store, source, c) = setup();
    fs::rename(&c, t.path().join("preserved-old-cell")).unwrap();
    fs::create_dir(&c).unwrap();
    cache(&c.join("target"));
    let _ = cells::admit(&req(store, source));
    assert!(
        c.join("target/artifact").exists(),
        "replacement inherited old terminal ownership"
    );
}
#[test]
fn hidden_workspace_is_not_zero() {
    let (t, store, source, _) = setup();
    let target = store.join("legacy/.worktrees/task/target");
    cache(&target);
    let report = cells::plan(&req(store, source)).unwrap();
    assert!(
        report.entries.iter().any(|e| e.path == target),
        "hidden supported workspace omitted"
    );
    drop(t);
}
#[test]
fn unreadable_subtree_does_not_admit_as_empty() {
    let (_t, store, source, c) = setup();
    let hidden = c.join("unreadable");
    cache(&hidden.join("target"));
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o000)).unwrap();
    let mut r = req(store, source);
    r.budget.cache_bytes = 100_000;
    let p = cells::plan(&r);
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        p.is_err() || p.unwrap().to_json()["decision"] == "block",
        "unreadable subtree silently counted as zero"
    );
}

#[test]
fn unreadable_target_blocks_even_when_ownership_or_marker_is_unknown() {
    let (_t, store, source, cell) = setup();
    let target = cell.join("target");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).unwrap();
    let mut request = req(store, source);
    request.budget.cache_bytes = 100_000;
    let result = cells::plan(&request);
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        result.is_err() || result.unwrap().to_json()["decision"] == "block",
        "unknown target size cannot count as zero merely because marker or owner is also unknown"
    );
}

#[test]
fn unmanaged_dispatch_revokes_previous_terminal_authority_and_preserves_usage() {
    let (_t, store, source, cell) = setup();
    let record = store
        .join(cells::CELL_ANCHOR_DIR)
        .join("one")
        .join(cells::CELL_STATE_FILE);
    let before: serde_json::Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    let activity = cells::hold_activity(&cell).unwrap();
    cells::record_unmanaged(&activity).unwrap();
    drop(activity);
    let _ = cells::admit(&req(store, source));
    assert!(cell.join("target/artifact").exists());
    let after: serde_json::Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
    assert_eq!(before["usage"], after["usage"]);
    assert_eq!(after["state"], "report_only_unmanaged_dispatch");
}

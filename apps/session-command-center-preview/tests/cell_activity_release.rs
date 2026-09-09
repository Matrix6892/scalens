use session_command_center_preview::{storage::cells, worker::luna::WritableCell};
unsafe extern "C" {
    fn fork() -> i32;
    fn pause() -> i32;
    fn kill(pid: i32, signal: i32) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
}
#[test]
fn dropping_parent_activity_releases_it_even_during_child_pre_exec_window() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().canonicalize().unwrap();
    let cell = WritableCell::create_bridge_cell(&store, "lease").unwrap();
    let activity = cells::hold_activity(cell.root()).unwrap();
    // Model the fork-to-exec interval without running Rust or touching shared
    // state in the child. The copied descriptor must not extend the parent's
    // completed dispatch lease. Cleanup occurs before any assertion.
    let pid = unsafe { fork() };
    assert!(pid >= 0, "fork failed");
    if pid == 0 {
        loop {
            unsafe {
                pause();
            }
        }
    }
    drop(activity);
    let reopened = cells::hold_activity(cell.root());
    unsafe {
        kill(pid, 9);
        waitpid(pid, std::ptr::null_mut(), 0);
    }
    assert!(
        reopened.is_ok(),
        "a child-held copied descriptor retained completed activity: {reopened:?}"
    );
}

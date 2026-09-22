use serde_json::{Value, json};
use session_command_center_preview::{
    opus::{
        mcp::{McpServer, handle_request},
        profile::{DelegationInput, WorktreeCreatedEvent, WorktreeCreatedInput},
        worktree::{
            WorktreeSnapshot, create_isolated_worktree, inspect_isolated_worktree,
            remove_isolated_worktree,
        },
    },
    storage,
};
use std::{fs, io::Write, os::unix::fs::PermissionsExt, path::Path, process::Command};

struct Fixture {
    _temp: tempfile::TempDir,
    server: McpServer,
    owner: WorktreeCreatedEvent,
    reviewed: WorktreeSnapshot,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let source = root.join("source");
        let state = root.join("state");
        fs::create_dir(&source).unwrap();
        let git = |args: &[&str]| {
            let o = Command::new("git")
                .current_dir(&source)
                .args(args)
                .output()
                .unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        };
        git(&["init", "--quiet"]);
        fs::write(source.join("source.txt"), "keep exact bytes").unwrap();
        git(&["add", "."]);
        git(&[
            "-c",
            "user.name=FSM test",
            "-c",
            "user.email=test@invalid",
            "commit",
            "-qm",
            "fixture",
        ]);
        let id = "ad007213-66cd-400e-bbe0-51c26e2ff100";
        let w = create_isolated_worktree(&source, &state, id).unwrap();
        let mut server = McpServer::with_options(state.clone(), false, false, "fsm-test");
        server.initialize().unwrap();
        let owner = server
            .profile_store
            .append_worktree_created(WorktreeCreatedInput {
                delegation_id: id.into(),
                session_id: id.into(),
                path: w.path.clone(),
                cwd: w.cwd.clone(),
                source_root: w.source_root,
                source_cwd: w.source_cwd,
                baseline_commit: w.baseline_commit.clone(),
                git_common_dir: w.git_common_dir,
                ..Default::default()
            })
            .unwrap();
        let reviewed = inspect_isolated_worktree(
            Path::new(&w.path),
            Path::new(&w.cwd),
            &state,
            &w.baseline_commit,
        )
        .unwrap();
        Self {
            _temp: temp,
            server,
            owner,
            reviewed,
        }
    }
    fn finalize(&mut self, digest: &str) -> Value {
        let response=handle_request(&mut self.server,json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"finalize_opus_worktree","arguments":{"delegation_id":self.owner.delegation_id,"reviewed_diff_sha256":digest}}})).unwrap();
        serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }
    fn begin(&self) {
        self.server
            .profile_store
            .begin_worktree_finalization(&self.owner, self.reviewed.clone())
            .unwrap();
    }
    fn remove_fixture(&self) {
        remove_isolated_worktree(
            Path::new(&self.owner.path),
            Path::new(&self.owner.cwd),
            &self.server.profile_store.state_dir,
            &self.owner.baseline_commit,
            &self.reviewed.diff_sha256,
        )
        .unwrap();
    }
    fn reopen(&mut self) {
        self.server = McpServer::with_options(
            self.server.profile_store.state_dir.clone(),
            false,
            false,
            "reopened",
        );
        self.server.initialize().unwrap();
    }
}

#[test]
fn failed_intent_append_has_no_removal_effect() {
    let mut f = Fixture::new();
    let events = f.server.profile_store.events_path.clone();
    fs::set_permissions(&events, fs::Permissions::from_mode(0o400)).unwrap();
    // Do not falsely pass this failure-path check under a privileged user.
    if fs::OpenOptions::new().append(true).open(&events).is_ok() {
        fs::set_permissions(&events, fs::Permissions::from_mode(0o600)).unwrap();
        return;
    }
    let result = f.finalize(&f.reviewed.diff_sha256.clone());
    fs::set_permissions(&events, fs::Permissions::from_mode(0o600)).unwrap();
    assert_ne!(result["ok"], true);
    assert_eq!(
        fs::read(Path::new(&f.owner.path).join("source.txt")).unwrap(),
        b"keep exact bytes"
    );
    assert!(
        f.server
            .profile_store
            .finalization_intent(&f.owner)
            .unwrap()
            .is_none()
    );
}

#[test]
fn completion_failure_reconciles_same_intent_after_reopen() {
    let mut f = Fixture::new();
    f.begin();
    f.remove_fixture();
    let events = f.server.profile_store.events_path.clone();
    fs::set_permissions(&events, fs::Permissions::from_mode(0o400)).unwrap();
    if fs::OpenOptions::new().append(true).open(&events).is_err() {
        assert!(
            f.server
                .profile_store
                .append_worktree_finalized(&f.owner.delegation_id, &f.reviewed.diff_sha256)
                .is_err()
        );
    }
    fs::set_permissions(&events, fs::Permissions::from_mode(0o600)).unwrap();
    f.reopen();
    assert!(
        f.server
            .profile_store
            .find_session_context(&f.owner.session_id)
            .unwrap()
            .finalizing
    );
    assert_ne!(f.finalize(&"0".repeat(64))["ok"], true);
    let result = f.finalize(&f.reviewed.diff_sha256.clone());
    assert_eq!(result["ok"], true);
    assert!(
        f.server
            .profile_store
            .find_worktree_for_delegation(&f.owner.delegation_id)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        fs::read(Path::new(&f.owner.source_root).join("source.txt")).unwrap(),
        b"keep exact bytes"
    );
}

#[test]
fn missing_worktree_without_intent_never_becomes_finalized() {
    let mut f = Fixture::new();
    f.remove_fixture();
    assert_ne!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
    assert!(
        f.server
            .profile_store
            .find_worktree_for_delegation(&f.owner.delegation_id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn changed_review_and_live_execution_refuse_before_intent() {
    let mut f = Fixture::new();
    let lease = storage::execution_lease(&f.server.profile_store.state_dir).unwrap();
    assert_ne!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
    drop(lease);
    assert!(
        f.server
            .profile_store
            .finalization_intent(&f.owner)
            .unwrap()
            .is_none()
    );
    fs::write(
        Path::new(&f.owner.path).join("source.txt"),
        "changed after review",
    )
    .unwrap();
    assert_ne!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
    assert!(
        f.server
            .profile_store
            .finalization_intent(&f.owner)
            .unwrap()
            .is_none()
    );
}

#[test]
fn retained_registration_and_torn_journal_are_not_completion_evidence() {
    let mut f = Fixture::new();
    f.begin();
    fs::remove_dir_all(&f.owner.path).unwrap();
    assert_ne!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
    assert!(
        f.server
            .profile_store
            .find_session_context(&f.owner.session_id)
            .unwrap()
            .finalizing
    );
    let mut g = Fixture::new();
    g.begin();
    g.remove_fixture();
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&g.server.profile_store.events_path)
        .unwrap();
    file.write_all(b"{\"event\":\"worktree_final").unwrap();
    drop(file);
    let before = fs::read(&g.server.profile_store.events_path).unwrap();
    assert_ne!(g.finalize(&g.reviewed.diff_sha256.clone())["ok"], true);
    assert_eq!(
        before,
        fs::read(&g.server.profile_store.events_path).unwrap()
    );
}

#[test]
fn pending_intent_survives_real_journal_compaction() {
    let mut f = Fixture::new();
    f.begin();
    let template = f
        .server
        .profile_store
        .append_delegation(DelegationInput {
            task_fingerprint: "padding".repeat(400),
            ..Default::default()
        })
        .unwrap();
    let line = format!(
        "{}\n",
        serde_json::to_string(
            &session_command_center_preview::opus::profile::StoredEvent::Delegation(template)
        )
        .unwrap()
    );
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&f.server.profile_store.events_path)
        .unwrap();
    for _ in 0..2100 {
        file.write_all(line.as_bytes()).unwrap();
    }
    drop(file);
    let before = fs::metadata(&f.server.profile_store.events_path)
        .unwrap()
        .len();
    f.server
        .profile_store
        .append_delegation(DelegationInput::default())
        .unwrap();
    assert!(
        fs::metadata(&f.server.profile_store.events_path)
            .unwrap()
            .len()
            < before
    );
    f.reopen();
    assert!(
        f.server
            .profile_store
            .find_session_context(&f.owner.session_id)
            .unwrap()
            .finalizing
    );
    assert!(
        f.server
            .profile_store
            .finalization_intent(&f.owner)
            .unwrap()
            .is_some()
    );
    assert_eq!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
}

#[test]
fn finalization_never_prunes_another_worktree_registration() {
    let mut f = Fixture::new();
    let other = f._temp.path().join("unrelated");
    let output = Command::new("git")
        .current_dir(&f.owner.source_root)
        .args(["worktree", "add", "--detach"])
        .arg(&other)
        .arg("HEAD")
        .output()
        .unwrap();
    assert!(output.status.success());
    fs::remove_dir_all(&other).unwrap();
    assert_eq!(f.finalize(&f.reviewed.diff_sha256.clone())["ok"], true);
    let output = Command::new("git")
        .current_dir(&f.owner.source_root)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains(other.to_str().unwrap())
    );
}

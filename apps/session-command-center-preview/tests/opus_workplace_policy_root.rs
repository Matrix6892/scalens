use serde_json::json;
use session_command_center_preview::opus::claude::{
    ClaudeRequest, build_claude_settings, enabled_claude_tools,
};

#[test]
fn root_edit_only_removes_the_executable_tool_and_preserves_exact_writes() {
    let request: ClaudeRequest = serde_json::from_value(json!({
        "model":"claude-opus-5-5", "prompt":"root fixture", "cwd":"/fixture/cell",
        "sessionId":"11111111-1111-4111-8111-111111111111", "resumeSession":false,
        "effort":"xhigh", "filesystemAccess":"isolated-worktree", "workflow":"none",
        "fanout":"none", "webEnabled":false,"timeoutSeconds":30,
        "worktreeRoot":"/fixture/cell", "sourceRoot":"/fixture/primary",
        "gitCommonDir":"/fixture/primary/.git", "heavyExecution":false,
        "protectedPaths":["/fixture/cell/.skills/SKILL.md"],
        "preparedWritablePaths":["/fixture/cell/src/assigned.rs"],
        "executionPolicy":"edit_only_v1",
        "readDeniedPaths":["/fixture/cell/tests/private_gate.rs"]
    }))
    .unwrap();
    assert_eq!(
        enabled_claude_tools(&request),
        ["Read", "Glob", "Grep", "Edit", "Write"]
    );
    let settings = build_claude_settings(&request);
    let allows = settings["permissions"]["allow"].as_array().unwrap();
    assert!(
        !allows
            .iter()
            .any(|rule| rule.as_str().unwrap().starts_with("Bash"))
    );
    assert!(allows.contains(&json!("Edit(//fixture/cell/src/assigned.rs)")));
    assert!(!allows.contains(&json!("Edit(//fixture/cell/**)")));
    let deny_read = settings["sandbox"]["filesystem"]["denyRead"]
        .as_array()
        .unwrap();
    assert!(deny_read.contains(&json!("/fixture/cell/tests/private_gate.rs")));
    assert!(deny_read.contains(&json!("/fixture/primary")));
    assert_eq!(settings["sandbox"]["failIfUnavailable"], true);
    let mut understanding = request;
    understanding.prepared_writable_paths = Some(vec![]);
    assert_eq!(
        enabled_claude_tools(&understanding),
        ["Read", "Glob", "Grep"]
    );
}

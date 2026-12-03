use super::{
    InputDigest, Result, Value, cli, fs, hook, hook_output, json, kickoff, start_hook, tempdir,
    tool,
};
use std::{
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn trigger(project: &Path, conversation: &str) -> Value {
    json!({"cwd": project, "conversationId": conversation, "lastUserInput": "$scalens ambitious"})
}

fn stop(p: &Path, conversation: &str) -> Result<Value> {
    hook(
        p,
        "stop",
        &["--enforce-close"],
        &json!({
            "conversationId": conversation, "fullyIdle": true, "terminationReason": "NO_TOOL_CALL"
        }),
    )
}

fn start_wave(p: &Path, id: &str, project: &str, extra: &[&str]) -> Result<Value> {
    let packet = kickoff::packet(id.parse()?, InputDigest::hash(b"wave"), None, None)?;
    fs::write(p.join("wave.json"), serde_json::to_vec(&packet)?)?;
    let mut args = vec![
        "attempt",
        "start",
        "--state-dir",
        "state",
        "--packet",
        "wave.json",
        "--project",
        project,
        "--task-class",
        "wave",
    ];
    args.extend_from_slice(extra);
    cli(p, &args, 0)
}

#[test]
fn qa02_stop_matches_absolute_project_with_an_external_worker_worktree() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let project = p.join("fixture");
    let alias = p.join("alias");
    let worker = p.join("worker");
    fs::create_dir(&project)?;
    fs::create_dir(&worker)?;
    symlink(&project, &alias)?;
    hook(p, "pre-invocation", &[], &trigger(&alias, "conv"))?;
    let marker: Value = serde_json::from_slice(&fs::read(p.join("state/hooks/conv.json"))?)?;
    assert_eq!(marker["project"], "fixture");
    assert_eq!(marker["project_root"], json!(project.canonicalize()?));
    let stage0 = p
        .join("state/attempts")
        .join(format!("{}.json", marker["attempt_id"].as_str().unwrap()));
    let stage0: Value = serde_json::from_slice(&fs::read(stage0)?)?;
    assert_eq!(stage0["worktree"], marker["project_root"]);
    start_wave(
        p,
        "absolute-wave",
        alias.to_str().unwrap(),
        &["--worktree", worker.to_str().unwrap()],
    )?;
    let result = stop(p, "conv")?;
    assert_eq!(result["decision"], "continue");
    assert!(result["reason"].as_str().unwrap().contains("absolute-wave"));
    Ok(())
}

#[test]
fn qa09_stop_hydrates_the_legacy_marker_from_stage0_and_workspace() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let project = p.join("fixture");
    fs::create_dir(&project)?;
    hook(p, "pre-invocation", &[], &trigger(&project, "conv"))?;
    let path = p.join("state/hooks/conv.json");
    let marker: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let id = marker["attempt_id"].as_str().unwrap();
    fs::write(
        path,
        serde_json::to_vec(&json!({
            "last_input_sha256": marker["last_input_sha256"], "attempt_id": id
        }))?,
    )?;
    let stage0 = p.join("state/attempts").join(format!("{id}.json"));
    let mut record: Value = serde_json::from_slice(&fs::read(&stage0)?)?;
    record["worktree"] = Value::Null;
    record["started_unix_ms"] = json!(2);
    fs::write(stage0, serde_json::to_vec(&record)?)?;
    let mut stale = start_wave(p, "old-wave", "fixture", &[])?;
    stale["started_unix_ms"] = json!(1);
    fs::write(
        p.join("state/attempts/old-wave.json"),
        serde_json::to_vec(&stale)?,
    )?;
    assert_eq!(stop(p, "conv")?, json!({"decision": "allow"}));

    start_wave(p, "new-wave", "fixture", &[])?;
    assert!(
        stop(p, "conv")?["reason"]
            .as_str()
            .unwrap()
            .contains("new-wave")
    );
    fs::remove_file(p.join("state/attempts/new-wave.json"))?;
    start_wave(p, "absolute-wave", project.to_str().unwrap(), &[])?;
    let input = json!({"conversationId": "conv", "fullyIdle": true,
        "terminationReason": "NO_TOOL_CALL", "workspacePaths": [project]});
    let result = hook(p, "stop", &["--enforce-close"], &input)?;
    assert!(result["reason"].as_str().unwrap().contains("absolute-wave"));
    Ok(())
}

#[test]
fn qa10_same_name_kickoff_projects_remain_independent() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let a = p.join("dir_a/fixture");
    let b = p.join("dir_b/fixture");
    fs::create_dir_all(&a)?;
    fs::create_dir_all(&b)?;
    hook(p, "pre-invocation", &[], &trigger(&a, "conv-a"))?;
    hook(p, "pre-invocation", &[], &trigger(&b, "conv-b"))?;
    let receipt = cli(
        p,
        &[
            "kickoff",
            "--project",
            "./dir_b/fixture",
            "--mode",
            "standard",
            "--state-dir",
            "state",
            "--open-attempt",
        ],
        0,
    )?;
    let id = receipt["attempt_id"].as_str().unwrap();
    let record: Value = serde_json::from_slice(&fs::read(
        p.join("state/attempts").join(format!("{id}.json")),
    )?)?;
    assert_eq!(record["worktree"], json!(b.canonicalize()?));
    assert_eq!(stop(p, "conv-a")?, json!({"decision": "allow"}));
    assert!(stop(p, "conv-b")?["reason"].as_str().unwrap().contains(id));
    Ok(())
}

#[test]
fn qa14_standard_kickoff_ids_are_bound_to_canonical_project_roots() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let a = p.join("dir_a/fixture");
    let b = p.join("dir_b/fixture");
    fs::create_dir_all(&a)?;
    fs::create_dir_all(&b)?;
    hook(p, "pre-invocation", &[], &trigger(&a, "conv-a"))?;
    hook(p, "pre-invocation", &[], &trigger(&b, "conv-b"))?;

    let args = |project| {
        [
            "kickoff",
            "--project",
            project,
            "--mode",
            "standard",
            "--state-dir",
            "state",
            "--open-attempt",
        ]
    };
    let receipt_a = cli(p, &args("dir_a/fixture"), 0)?;
    let receipt_b = cli(p, &args("dir_b/fixture"), 0)?;
    assert_eq!(receipt_a["input_sha256"], receipt_b["input_sha256"]);
    assert_eq!(receipt_a["attempt_opened"], true);
    assert_eq!(receipt_b["attempt_opened"], true);
    let id_a = receipt_a["attempt_id"].as_str().unwrap();
    let id_b = receipt_b["attempt_id"].as_str().unwrap();
    assert_ne!(id_a, id_b);
    symlink(&a, p.join("alias"))?;
    assert_eq!(cli(p, &args("alias"), 0)?, receipt_a);

    // The two baselines still match, so the project root must reject explicit reuse.
    let path_a = p.join("state/attempts").join(format!("{id_a}.json"));
    let original_a = fs::read(&path_a)?;
    let mut reuse = args("dir_b/fixture").to_vec();
    reuse.extend(["--attempt-id", id_a]);
    cli(p, &reuse, 2)?;
    assert_eq!(fs::read(&path_a)?, original_a);

    cli(
        p,
        &[
            "attempt",
            "finish",
            "--state-dir",
            "state",
            "--attempt-id",
            id_a,
            "--outcome",
            "falsified_honest",
        ],
        0,
    )?;
    assert_eq!(stop(p, "conv-a")?, json!({"decision": "allow"}));
    let result = stop(p, "conv-b")?;
    assert_eq!(result["decision"], "continue");
    assert!(result["reason"].as_str().unwrap().contains(id_b));
    Ok(())
}

#[test]
fn qa11_pre_tool_rejects_hardlinked_policy_and_privacy_terms() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("state"))?;
    let input = tool(
        "delegate_task",
        json!({"task": "Check the public fixture.", "target": {"model": "deepseek/test"}}),
    );
    let allow = json!({"decision": "allow"});
    for (name, bytes) in [
        ("hook-policy.json", r#"{"deny_providers":[]}"#),
        ("privacy-terms.txt", "unrelated-term"),
    ] {
        let path = p.join("state").join(name);
        let alias = p.join(name);
        fs::write(&path, bytes)?;
        assert_eq!(hook(p, "pre-tool", &[], &input)?, allow);
        fs::hard_link(&path, &alias)?;
        assert_eq!(hook(p, "pre-tool", &[], &input)?["decision"], "deny");
        fs::remove_file(path)?;
    }
    Ok(())
}

#[test]
fn qa11_hook_state_refuses_hardlinked_wave_and_session() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    hook(p, "pre-invocation", &[], &trigger(p, "conv"))?;
    start_wave(p, "shared-wave", p.to_str().unwrap(), &[])?;
    let wave_alias = p.join("wave-alias");
    fs::hard_link(p.join("state/attempts/shared-wave.json"), &wave_alias)?;
    assert_eq!(stop(p, "conv")?, json!({"decision": "allow"}));
    fs::remove_file(wave_alias)?;
    assert!(
        stop(p, "conv")?["reason"]
            .as_str()
            .unwrap()
            .contains("shared-wave")
    );

    let marker = p.join("state/hooks/conv.json");
    let alias = p.join("marker-alias");
    fs::hard_link(&marker, &alias)?;
    let before = fs::read(&marker)?;
    let normal = json!({"conversationId": "conv", "lastUserInput": "Continue the work."});
    assert_eq!(hook(p, "pre-invocation", &[], &normal)?, json!({}));
    assert_eq!(fs::read(&marker)?, before);
    assert_eq!(fs::read(&alias)?, before);
    assert_eq!(fs::metadata(&marker)?.nlink(), 2);
    assert_eq!(fs::metadata(&marker)?.ino(), fs::metadata(&alias)?.ino());
    assert_eq!(stop(p, "conv")?, json!({"decision": "allow"}));
    Ok(())
}

#[test]
fn qa12_ordinary_prompt_clears_digest_then_runs_without_locking_or_rewriting() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let trigger = trigger(p, "conv");
    let first = hook(p, "pre-invocation", &[], &trigger)?;
    assert!(first.get("injectSteps").is_some());
    assert_eq!(hook(p, "pre-invocation", &[], &trigger)?, json!({}));

    let normal = json!({"conversationId": "conv", "lastUserInput": "Continue the work."});
    assert_eq!(hook(p, "pre-invocation", &[], &normal)?, json!({}));
    let marker = p.join("state/hooks/conv.json");
    let cleared = fs::read(&marker)?;
    let session: Value = serde_json::from_slice(&cleared)?;
    assert!(session.get("last_input_sha256").is_none());
    let inode = fs::metadata(&marker)?.ino();

    let lock = fs::File::open(p.join("state"))?;
    lock.lock()?;
    let next = json!({"conversationId": "conv", "lastUserInput": "Keep going."});
    let mut child = start_hook(p, "pre-invocation", &[], &next)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err("ordinary prompt waited on the state lock".into());
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(hook_output(child)?, json!({}));
    assert_eq!(fs::metadata(&marker)?.ino(), inode);
    assert_eq!(fs::read(&marker)?, cleared);
    drop(lock);

    assert!(
        hook(p, "pre-invocation", &[], &trigger)?
            .get("injectSteps")
            .is_some()
    );
    let restarted: Value = serde_json::from_slice(&fs::read(&marker)?)?;
    assert_ne!(restarted["attempt_id"], session["attempt_id"]);
    Ok(())
}

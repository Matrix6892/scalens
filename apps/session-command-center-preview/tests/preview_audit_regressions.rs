use session_command_center_preview::{
    ClosureDraft, CodexAdapter, DeepSeekHarnessAdapter, ProjectRef, RawHistoryHandle, Registry,
    SessionSourceAdapter,
};
use std::{fs, path::Path};
use tempfile::tempdir;

fn write_codex(path: &Path, id: &str, cwd: &str, body: &str) {
    fs::write(
        path,
        format!(
            "{}\n{body}\n",
            serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}})
        ),
    )
    .unwrap();
}

#[test]
fn fresh_phrase_search_keeps_history_unreviewed_source_exact_and_closure_durable() {
    let dir = tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    fs::create_dir(&sessions).unwrap();
    let source = sessions.join("neutral.jsonl");
    write_codex(
        &source,
        "neutral-id",
        "/project",
        &format!(
            "{}\n{}",
            serde_json::json!({"type":"event_msg","payload":{"type":"user_message","message":"Review retry behavior"}}),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"The cobalt lantern avoids duplicate attempts."}]}})
        ),
    );
    let original = fs::read(&source).unwrap();
    let records = CodexAdapter::new(&sessions)
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    assert_eq!(
        records[0].title.as_deref(),
        Some("First request: Review retry behavior")
    );
    let id = records[0].stable_id.clone();
    let db = dir.path().join("registry.sqlite");
    let mut registry = Registry::open(&db).unwrap();
    registry.import(&records).unwrap();
    assert!(registry.search("cobalt lantern").unwrap().is_empty());
    let results = registry
        .search_with_history("cobalt lantern", false)
        .unwrap();
    assert!(results.warnings.is_empty());
    assert_eq!(results.hits.len(), 1);
    assert!(results.hits[0].provider_history);
    assert_eq!(
        results.hits[0].session.raw_history,
        RawHistoryHandle::OnDisk(source.clone())
    );
    assert!(registry.load_closure(&id).unwrap().is_none());
    let mut draft = ClosureDraft::new(id.clone(), None);
    draft.goal = "Understand retries".into();
    draft.outcome = "Keep reviewed amber checkpoint".into();
    draft.next_safe_action = "Verify a repeated request".into();
    draft.reviewed = true;
    registry.save_closure(&draft.receipt().unwrap()).unwrap();
    drop(registry);
    let restarted = Registry::open(db).unwrap();
    assert_eq!(
        restarted.search("amber checkpoint").unwrap()[0]
            .session
            .stable_id,
        id
    );
    assert!(restarted.load_closure(&id).unwrap().unwrap().reviewed);
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn native_title_index_overrides_first_request_only_for_its_exact_session_id() {
    let dir = tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    fs::create_dir(&sessions).unwrap();
    fs::write(dir.path().join("session_index.jsonl"), "{\"id\":\"native-1\",\"thread_name\":\"Real provider title\"}\n{\"id\":\"foreign\",\"thread_name\":\"Do not guess\"}\n").unwrap();
    write_codex(
        &sessions.join("one.jsonl"),
        "native-1",
        "/project",
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"First question"}}"#,
    );
    write_codex(&sessions.join("two.jsonl"), "native-2", "/project", "");
    let records = CodexAdapter::new(&sessions)
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    assert_eq!(
        records
            .iter()
            .find(|r| r.locator.native_id() == "native-1")
            .unwrap()
            .title
            .as_deref(),
        Some("Real provider title")
    );
    assert!(
        records
            .iter()
            .find(|r| r.locator.native_id() == "native-2")
            .unwrap()
            .title
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn project_aliases_discover_same_sessions_without_changing_locator_or_source() {
    let dir = tempdir().unwrap();
    let physical = dir.path().join("physical");
    let alias = dir.path().join("alias");
    fs::create_dir(&physical).unwrap();
    std::os::unix::fs::symlink(&physical, &alias).unwrap();
    let sessions = dir.path().join("codex");
    fs::create_dir(&sessions).unwrap();
    write_codex(
        &sessions.join("one.jsonl"),
        "exact-native",
        alias.to_str().unwrap(),
        "",
    );
    let dsh = dir.path().join("dsh/cell");
    fs::create_dir_all(&dsh).unwrap();
    let raw = format!(
        "{}\n",
        serde_json::json!({"type":"session","id":"worker-native","cwd":alias})
    );
    fs::write(
        dsh.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();
    let opened = ProjectRef::new("project", physical.to_str().unwrap());
    let aliased = ProjectRef::new("project", alias.to_str().unwrap());
    for adapter in [
        &CodexAdapter::new(&sessions) as &dyn SessionSourceAdapter,
        &DeepSeekHarnessAdapter::new(dir.path().join("dsh")),
    ] {
        let through_physical = adapter.discover(&opened).unwrap();
        let through_alias = adapter.discover(&aliased).unwrap();
        assert_eq!(through_physical.len(), 1);
        assert_eq!(through_alias.len(), 1);
        assert_eq!(through_physical[0].locator, through_alias[0].locator);
        assert_eq!(
            through_physical[0].raw_history,
            through_alias[0].raw_history
        );
        let mut registry = Registry::open(
            dir.path()
                .join(format!("{}.sqlite", through_alias[0].locator.provider())),
        )
        .unwrap();
        registry.import(&through_physical).unwrap();
        registry.import(&through_alias).unwrap();
        assert_eq!(registry.list().unwrap().len(), 1);
    }
}

#[test]
fn compressed_history_search_is_bounded_and_reports_partial_coverage() {
    let dir = tempdir().unwrap();
    let session = dir.path().join("dsh/session");
    fs::create_dir_all(&session).unwrap();
    let raw = format!(
        "{}\n{}\n{}\n",
        serde_json::json!({"type":"session","id":"dsh-id","cwd":"/project"}),
        serde_json::json!({"type":"assistant/message","data":{"content":[{"type":"text","text":"Violet key mechanism"}]}}),
        " ".repeat(9 * 1024 * 1024)
    );
    fs::write(
        session.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();
    let records = DeepSeekHarnessAdapter::new(dir.path().join("dsh"))
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&records).unwrap();
    let results = registry.search_with_history("violet key", false).unwrap();
    assert_eq!(results.hits.len(), 1);
    assert!(results.hits[0].provider_history);
    assert!(
        results
            .warnings
            .iter()
            .any(|warning| warning.contains("partial"))
    );
}

#[test]
fn injected_context_is_not_a_request_title_and_current_agent_message_is_searchable() {
    let dir = tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    fs::create_dir(&sessions).unwrap();
    let body = [
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /project\nInjected context"}]}}),
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Recover the prior decision"}]}}),
        serde_json::json!({"type":"response_item","payload":{"type":"agent_message","author":"assistant","content":[{"type":"output_text","text":"Remember the silver compass"}]}}),
    ].map(|value| value.to_string()).join("\n");
    write_codex(&sessions.join("one.jsonl"), "neutral", "/project", &body);
    let records = CodexAdapter::new(sessions)
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    assert_eq!(
        records[0].title.as_deref(),
        Some("First request: Recover the prior decision")
    );
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&records).unwrap();
    assert_eq!(
        registry
            .search_with_history("silver compass", false)
            .unwrap()
            .hits
            .len(),
        1
    );
}

#[test]
fn failed_decoders_cannot_bypass_the_total_history_search_budget() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("dsh");
    for number in 0..10 {
        let session = root.join(number.to_string());
        fs::create_dir_all(&session).unwrap();
        let raw = format!(
            "{}\n",
            serde_json::json!({"type":"session","id":number.to_string(),"cwd":"/project"})
        );
        fs::write(
            session.join("session.jsonl.zstd"),
            zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
        )
        .unwrap();
    }
    let records = DeepSeekHarnessAdapter::new(root)
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&records).unwrap();
    for record in records {
        if let RawHistoryHandle::OnDisk(path) = record.raw_history {
            fs::write(path, b"invalid zstd frame").unwrap();
        }
    }
    let results = registry.search_with_history("any phrase", false).unwrap();
    assert!(results.hits.is_empty());
    assert_eq!(
        results
            .warnings
            .iter()
            .filter(|warning| warning.starts_with("Could not search source"))
            .count(),
        8
    );
    assert!(
        results
            .warnings
            .iter()
            .any(|warning| warning.contains("64 MiB budget"))
    );
}

#[test]
fn deepseek_title_and_message_text_use_attested_events_and_ignore_tool_results() {
    let dir = tempdir().unwrap();
    let session = dir.path().join("session");
    fs::create_dir(&session).unwrap();
    let raw = [
        serde_json::json!({"type":"session","id":"native-dsh","cwd":"/project"}),
        serde_json::json!({"type":"session/title","data":{"title":"Native worker title"}}),
        serde_json::json!({"type":"assistant/message","data":{"message":{"content":[{"type":"text","text":"The reviewed blue hinge"}]}}}),
        serde_json::json!({"type":"tool/result","data":{"message":{"content":[{"type":"text","text":"The misleading red hinge"}]}}}),
    ].map(|value| value.to_string()).join("\n");
    fs::write(
        session.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();
    let records = DeepSeekHarnessAdapter::new(dir.path())
        .discover(&ProjectRef::new("project", "/project"))
        .unwrap();
    assert_eq!(records[0].title.as_deref(), Some("Native worker title"));
    let mut registry = Registry::open(dir.path().join("registry.sqlite")).unwrap();
    registry.import(&records).unwrap();
    assert_eq!(
        registry
            .search_with_history("blue hinge", false)
            .unwrap()
            .hits
            .len(),
        1
    );
    assert!(
        registry
            .search_with_history("red hinge", false)
            .unwrap()
            .hits
            .is_empty()
    );
}

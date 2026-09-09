use crate::refresh::{FileStamp, file_stamp};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use walkdir::WalkDir;

use crate::{
    AdapterError, CapabilityManifest, CapabilitySupport, ExecutionState, NativeLocator,
    PreservationState, ProjectRef, RawHistoryHandle, SessionOperation, SessionRecord,
    SessionSourceAdapter, TokenUsage, stable_session_id,
};

const PROVIDER: &str = "codex";

#[derive(Clone)]
pub struct CodexAdapter {
    root: PathBuf,
    manifest: CapabilityManifest,
    cache: Arc<Mutex<BTreeMap<PathBuf, CachedSession>>>,
    #[cfg(test)]
    source_reads: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    after_source_read: crate::refresh::ReadHook,
    #[cfg(test)]
    before_source_stamp: crate::refresh::ReadHook,
}

#[derive(Clone)]
struct CachedSession {
    stamp: Option<FileStamp>,
    header: Result<Header, String>,
    parsed: Option<Parsed>,
    fallback_attempted: bool,
}

impl CodexAdapter {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cache: Arc::default(),
            #[cfg(test)]
            source_reads: Arc::default(),
            #[cfg(test)]
            after_source_read: Arc::default(),
            #[cfg(test)]
            before_source_stamp: Arc::default(),
            manifest: CapabilityManifest::new(BTreeMap::from([
                (SessionOperation::Discover, CapabilitySupport::Proven),
                (SessionOperation::Read, CapabilitySupport::Proven),
                (SessionOperation::Open, CapabilitySupport::Proven),
                (SessionOperation::Resume, CapabilitySupport::Unsupported),
                (SessionOperation::Fork, CapabilitySupport::Unsupported),
                (SessionOperation::Archive, CapabilitySupport::Unsupported),
                (SessionOperation::Delete, CapabilitySupport::Unsupported),
            ])),
        }
    }

    fn session_files(&self) -> Vec<PathBuf> {
        WalkDir::new(&self.root)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry.file_type().is_file()
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "jsonl")
            })
            .map(|entry| entry.path().to_path_buf())
            .collect()
    }

    fn titles(&self) -> BTreeMap<String, String> {
        // Codex's exported title index binds thread_name to the native id.
        let mut titles = BTreeMap::new();
        let Some(parent) = self.root.parent() else {
            return titles;
        };
        let Ok(mut file) = fs::File::open(parent.join("session_index.jsonl")) else {
            return titles;
        };
        use std::io::{Read, Seek, SeekFrom};
        const TITLE_INDEX_LIMIT: u64 = 4 * 1024 * 1024;
        if let Ok(metadata) = file.metadata()
            && metadata.len() > TITLE_INDEX_LIMIT
        {
            // The index is append-only: keep the newest bindings. A partial
            // first row is rejected by the same strict JSON parser below.
            let _ = file.seek(SeekFrom::End(-(TITLE_INDEX_LIMIT as i64)));
        }
        for line in BufReader::new(file.take(4 * 1024 * 1024))
            .lines()
            .map_while(Result::ok)
        {
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if let (Some(id), Some(title)) = (
                value.get("id").and_then(Value::as_str),
                value.get("thread_name").and_then(Value::as_str),
            ) && !title.trim().is_empty()
            {
                titles.insert(id.to_owned(), title.chars().take(500).collect());
            }
        }
        titles
    }

    fn locate(&self, locator: &NativeLocator) -> Option<PathBuf> {
        self.session_files()
            .into_iter()
            .find(|path| read_header(path).is_ok_and(|header| header.id == locator.native_id()))
    }
}

impl SessionSourceAdapter for CodexAdapter {
    fn capabilities(&self) -> &CapabilityManifest {
        &self.manifest
    }

    fn discover(&self, project: &ProjectRef) -> Result<Vec<SessionRecord>, AdapterError> {
        if self.root.exists() {
            fs::read_dir(&self.root).map_err(|error| {
                AdapterError::unknown(
                    SessionOperation::Discover,
                    format!("cannot read source root {}: {error}", self.root.display()),
                )
            })?;
        }
        let titles = self.titles();
        let paths = self.session_files();
        let present: BTreeSet<_> = paths.iter().cloned().collect();
        let mut cache = self.cache.lock().map_err(|_| {
            AdapterError::unknown(
                SessionOperation::Discover,
                "Codex metadata cache was interrupted",
            )
        })?;
        cache.retain(|path, _| present.contains(path));
        let mut records = Vec::new();
        for path in paths {
            #[cfg(test)]
            if let Some(hook) = self.before_source_stamp.lock().unwrap().take() {
                hook();
            }
            let stamp = file_stamp(&path);
            #[cfg(unix)]
            if stamp.is_none() {
                cache.remove(&path);
                return Err(AdapterError::unknown(
                    SessionOperation::Discover,
                    format!(
                        "source identity unavailable after discovery; refresh again: {}",
                        path.display()
                    ),
                ));
            }
            let mut entry = match cache
                .get(&path)
                .filter(|entry| stamp.is_some() && entry.stamp == stamp)
            {
                Some(entry) => entry.clone(),
                None => {
                    #[cfg(test)]
                    self.source_reads
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let header = read_header(&path);
                    #[cfg(test)]
                    if let Some(hook) = self.after_source_read.lock().unwrap().take() {
                        hook();
                    }
                    CachedSession {
                        stamp: stamp.clone(),
                        header,
                        parsed: None,
                        fallback_attempted: false,
                    }
                }
            };
            let fallback_id = path.to_string_lossy();
            let record = match entry.header.clone() {
                Ok(mut header) if project.matches_root(&header.cwd) => {
                    if let Some(title) = titles.get(&header.id) {
                        header.title = Some(title.clone());
                    }
                    if entry.parsed.is_none()
                        || (header.title.is_none() && !entry.fallback_attempted)
                    {
                        #[cfg(test)]
                        self.source_reads
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        entry.fallback_attempted = header.title.is_none();
                        entry.parsed = Some(parse_file(&path, header.clone()));
                    }
                    let mut parsed = entry.parsed.clone().expect("parsed above");
                    // Title index and project aliases are re-read/re-resolved
                    // independently of cached transcript metadata.
                    if let Parsed::Known(cached_header, _) = &mut parsed {
                        cached_header.title = header.title;
                    }
                    Some(materialize(parsed, &fallback_id, project.clone(), &path))
                }
                Ok(_) => None,
                Err(attention) => Some(materialize(
                    Parsed::unknown(attention),
                    &fallback_id,
                    ProjectRef::new("unassigned", ""),
                    &path,
                )),
            };
            let final_stamp = file_stamp(&path);
            if stamp.is_some() && final_stamp != stamp {
                cache.remove(&path);
                return Err(AdapterError::unknown(
                    SessionOperation::Discover,
                    format!(
                        "source changed during discovery; refresh again: {}",
                        path.display()
                    ),
                ));
            }
            if let Some(record) = record {
                records.push(record);
            }
            let cacheable =
                entry.header.is_ok() && !matches!(entry.parsed, Some(Parsed::Unknown(_)));
            if cacheable && stamp.is_some() && final_stamp == stamp {
                cache.insert(path, entry);
            } else {
                cache.remove(&path);
            }
        }
        Ok(records)
    }

    fn read(&self, locator: &NativeLocator) -> Result<SessionRecord, AdapterError> {
        if locator.provider() != PROVIDER {
            return Err(AdapterError::unknown(
                SessionOperation::Read,
                "provider mismatch",
            ));
        }
        let path = self.locate(locator).ok_or_else(|| {
            AdapterError::unknown(
                SessionOperation::Read,
                "session not found under adapter root",
            )
        })?;
        let header = read_header(&path)
            .map_err(|error| AdapterError::unknown(SessionOperation::Read, error))?;
        let parsed = parse_file(&path, header);
        let project = match &parsed {
            Parsed::Known(header, _) => ProjectRef::new(PROVIDER, &header.cwd),
            Parsed::Unknown(_) => ProjectRef::new(PROVIDER, ""),
        };
        Ok(materialize(parsed, locator.native_id(), project, &path))
    }

    fn open(&self, locator: &NativeLocator) -> Result<(), AdapterError> {
        let path = self.locate(locator).ok_or_else(|| {
            AdapterError::unknown(
                SessionOperation::Open,
                "session not found under adapter root",
            )
        })?;
        let root = self
            .root
            .canonicalize()
            .map_err(|error| AdapterError::unknown(SessionOperation::Open, error.to_string()))?;
        let path = path
            .canonicalize()
            .map_err(|error| AdapterError::unknown(SessionOperation::Open, error.to_string()))?;
        if !path.starts_with(root) {
            return Err(AdapterError::unknown(
                SessionOperation::Open,
                "session source escapes adapter root",
            ));
        }
        let status = Command::new("open")
            .arg("-R")
            .arg(path)
            .status()
            .map_err(|error| AdapterError::unknown(SessionOperation::Open, error.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(AdapterError::unknown(
                SessionOperation::Open,
                format!("Finder reveal exited with {status}"),
            ))
        }
    }
}

#[derive(Clone)]
struct Header {
    id: String,
    cwd: String,
    parent: Option<String>,
    title: Option<String>,
}

#[derive(Clone, Default)]
struct Meta {
    model: Option<String>,
    first_request: Option<String>,
    usage: Option<TokenUsage>,
    execution: Option<ExecutionState>,
}

#[derive(Clone)]
enum Parsed {
    Known(Header, Meta),
    Unknown(String),
}

impl Parsed {
    fn unknown(message: impl Into<String>) -> Self {
        Self::Unknown(message.into())
    }
}

fn read_header(path: &Path) -> Result<Header, String> {
    let file = fs::File::open(path).map_err(|error| format!("unreadable session: {error}"))?;
    let mut reader = BufReader::new(file);
    let mut first = String::new();
    reader
        .read_line(&mut first)
        .map_err(|error| format!("unreadable session header: {error}"))?;
    if first.is_empty() {
        return Err("session header missing (schema drift)".into());
    }
    let value: Value = match serde_json::from_str::<Value>(&first) {
        Ok(value) if value.get("type").and_then(Value::as_str) == Some("session_meta") => value,
        _ => return Err("session header invalid (schema drift)".into()),
    };
    let payload = &value["payload"];
    let Some(id) = payload
        .get("id")
        .or_else(|| payload.get("session_id"))
        .and_then(Value::as_str)
    else {
        return Err("session id missing (schema drift)".into());
    };
    let Some(cwd) = payload.get("cwd").and_then(Value::as_str) else {
        return Err("session cwd missing (schema drift)".into());
    };
    Ok(Header {
        title: payload
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.trim().is_empty())
            .map(ToOwned::to_owned),
        id: id.to_owned(),
        cwd: cwd.to_owned(),
        parent: payload
            .get("forked_from_id")
            .or_else(|| payload.get("parent_thread_id"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

fn parse_file(path: &Path, header: Header) -> Parsed {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) => return Parsed::unknown(format!("unreadable session: {error}")),
    };
    let mut meta = Meta::default();
    for line in BufReader::new(file).lines().skip(1) {
        let Ok(line) = line else {
            return Parsed::unknown("unreadable session body");
        };
        if !line.contains("turn_context")
            && !line.contains("task_started")
            && !line.contains("task_complete")
            && !line.contains("turn_aborted")
            && !line.contains("token_count")
            && !(header.title.is_none()
                && meta.first_request.is_none()
                && (line.contains("user_message") || line.contains("response_item")))
        {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match value.get("type").and_then(Value::as_str) {
            Some("turn_context") => {
                if let Some(model) = value.pointer("/payload/model").and_then(Value::as_str) {
                    meta.model = Some(model.to_owned());
                }
            }
            Some("response_item")
                if header.title.is_none()
                    && meta.first_request.is_none()
                    && value.pointer("/payload/type").and_then(Value::as_str)
                        == Some("message")
                    && value.pointer("/payload/role").and_then(Value::as_str) == Some("user") =>
            {
                if let Some(content) = value.pointer("/payload/content").and_then(Value::as_array) {
                    meta.first_request = content
                        .iter()
                        .filter_map(|item| item.get("text").and_then(Value::as_str))
                        .find_map(request_label);
                }
            }
            Some("event_msg") => match value.pointer("/payload/type").and_then(Value::as_str) {
                Some("user_message") if header.title.is_none() && meta.first_request.is_none() => {
                    meta.first_request = value
                        .pointer("/payload/message")
                        .and_then(Value::as_str)
                        .and_then(request_label);
                }
                Some("task_started") => meta.execution = Some(ExecutionState::Running),
                Some("task_complete") => meta.execution = Some(ExecutionState::Completed),
                Some("turn_aborted") => meta.execution = Some(ExecutionState::Interrupted),
                Some("token_count") => {
                    if let Some(usage) = value.pointer("/payload/info/total_token_usage") {
                        meta.usage = Some(TokenUsage {
                            input_tokens: usage.get("input_tokens").and_then(Value::as_u64),
                            cached_input_tokens: usage
                                .get("cached_input_tokens")
                                .and_then(Value::as_u64),
                            output_tokens: usage.get("output_tokens").and_then(Value::as_u64),
                            reasoning_tokens: usage
                                .get("reasoning_output_tokens")
                                .and_then(Value::as_u64),
                        });
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    Parsed::Known(header, meta)
}

fn request_label(message: &str) -> Option<String> {
    let message = message.trim();
    if [
        "# AGENTS.md instructions for",
        "<environment_context>",
        "<user_instructions>",
        "<permissions instructions>",
        "<INSTRUCTIONS>",
        "<recommended_plugins>",
    ]
    .iter()
    .any(|prefix| message.starts_with(prefix))
    {
        return None;
    }
    let request = message.split_whitespace().collect::<Vec<_>>().join(" ");
    if request.is_empty() {
        return None;
    }
    let shortened: String = request.chars().take(120).collect();
    Some(format!(
        "First request: {shortened}{}",
        if request.chars().count() > 120 {
            "…"
        } else {
            ""
        }
    ))
}

fn materialize(
    parsed: Parsed,
    fallback_id: &str,
    project: ProjectRef,
    path: &Path,
) -> SessionRecord {
    match parsed {
        Parsed::Known(header, meta) => {
            let locator = NativeLocator::new(PROVIDER, header.id);
            SessionRecord {
                stable_id: stable_session_id(&locator),
                locator,
                project,
                title: header.title.or(meta.first_request),
                workstream: None,
                run: None,
                parent: header
                    .parent
                    .map(|parent| stable_session_id(&NativeLocator::new(PROVIDER, parent))),
                execution: meta.execution.unwrap_or(ExecutionState::Unknown),
                preservation: PreservationState::ProviderOnly,
                model: meta.model,
                usage: meta.usage,
                raw_history: RawHistoryHandle::OnDisk(path.to_path_buf()),
                attention: None,
            }
        }
        Parsed::Unknown(attention) => {
            let locator = NativeLocator::new(PROVIDER, fallback_id);
            SessionRecord {
                stable_id: stable_session_id(&locator),
                locator,
                project,
                title: None,
                workstream: None,
                run: None,
                parent: None,
                execution: ExecutionState::Unknown,
                preservation: PreservationState::ProviderOnly,
                model: None,
                usage: None,
                raw_history: RawHistoryHandle::OnDisk(path.to_path_buf()),
                attention: Some(attention),
            }
        }
    }
}

#[cfg(all(test, unix))]
mod cache_tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use tempfile::tempdir;

    fn write_session(path: &Path, id: &str, cwd: &str, model: &str) {
        let lines = [
            serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}}),
            serde_json::json!({"type":"event_msg","payload":{"type":"user_message","message":"Actual user request"}}),
            serde_json::json!({"type":"turn_context","payload":{"model":model}}),
        ];
        fs::write(path, lines.map(|value| value.to_string()).join("\n")).unwrap();
    }

    #[test]
    fn metadata_cache_rejects_source_removed_after_enumeration_before_initial_stamp() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("one.jsonl");
        write_session(&path, "one", "/project", "model");
        let adapter = CodexAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        adapter.discover(&project).unwrap();
        let removed = path.clone();
        *adapter.before_source_stamp.lock().unwrap() =
            Some(Box::new(move || fs::remove_file(removed).unwrap()));
        let error = adapter.discover(&project).unwrap_err();
        assert!(error.detail.contains("source identity unavailable"));
        assert!(adapter.cache.lock().unwrap().is_empty());
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            2,
            "missing initial identity is rejected before source reads"
        );
        write_session(&path, "one", "/project", "model");
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
    }

    #[test]
    fn metadata_cache_rejects_header_body_replacement_before_publishing_a_known_session() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("one.jsonl");
        write_session(&path, "first", "/project", "model-aa");
        let replacement = path.clone();
        let adapter = CodexAdapter::new(dir.path());
        *adapter.after_source_read.lock().unwrap() = Some(Box::new(move || {
            write_session(&replacement, "other", "/foreign", "model-bb")
        }));
        let project = ProjectRef::new("project", "/project");
        let error = adapter.discover(&project).unwrap_err();
        assert!(error.detail.contains("source changed during discovery"));
        assert!(adapter.cache.lock().unwrap().is_empty());
        assert!(adapter.discover(&project).unwrap().is_empty());
    }

    #[test]
    fn metadata_cache_never_retains_transient_header_or_body_failures() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("one.jsonl");
        fs::write(&path, "invalid header").unwrap();
        let adapter = CodexAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 2);
        assert!(adapter.cache.lock().unwrap().is_empty());
        write_session(&path, "one", "/project", "model");
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(b"\n\xff");
        fs::write(&path, bytes).unwrap();
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 6);
        assert!(adapter.cache.lock().unwrap().is_empty());
        write_session(&path, "one", "/project", "model");
        assert!(adapter.discover(&project).unwrap()[0].attention.is_none());
    }

    #[test]
    fn metadata_cache_reuses_unchanged_files_and_invalidates_restored_mtime_rewrite() {
        let dir = tempdir().unwrap();
        let one = dir.path().join("one.jsonl");
        write_session(&one, "one", "/project", "model-aa");
        write_session(&dir.path().join("two.jsonl"), "two", "/project", "model-aa");
        let adapter = CodexAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        let first = adapter.discover(&project).unwrap();
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 4);
        assert_eq!(adapter.clone().discover(&project).unwrap(), first);
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            4,
            "unchanged refresh must not reopen either transcript"
        );
        let old = fs::metadata(&one).unwrap();
        write_session(&one, "one", "/project", "model-bb");
        fs::File::options()
            .write(true)
            .open(&one)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(old.modified().unwrap()))
            .unwrap();
        assert_eq!(fs::metadata(&one).unwrap().len(), old.len());
        assert_eq!(
            fs::metadata(&one).unwrap().modified().unwrap(),
            old.modified().unwrap()
        );
        let changed = adapter.discover(&project).unwrap();
        assert_eq!(
            changed
                .iter()
                .find(|record| record.locator.native_id() == "one")
                .unwrap()
                .model
                .as_deref(),
            Some("model-bb")
        );
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            6,
            "only the changed source is read again"
        );
    }

    #[test]
    fn metadata_cache_tracks_title_index_without_rereading_unchanged_transcript() {
        let dir = tempdir().unwrap();
        let sessions = dir.path().join("sessions");
        fs::create_dir(&sessions).unwrap();
        write_session(&sessions.join("one.jsonl"), "one", "/project", "model");
        let index = dir.path().join("session_index.jsonl");
        let write_title = |title: &str| {
            fs::write(
                &index,
                serde_json::json!({"id":"one","thread_name":title}).to_string(),
            )
            .unwrap()
        };
        write_title("First native title");
        let adapter = CodexAdapter::new(&sessions);
        let project = ProjectRef::new("project", "/project");
        assert_eq!(
            adapter.discover(&project).unwrap()[0].title.as_deref(),
            Some("First native title")
        );
        write_title("Other native title");
        assert_eq!(
            adapter.clone().discover(&project).unwrap()[0]
                .title
                .as_deref(),
            Some("Other native title")
        );
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 2);
        fs::remove_file(index).unwrap();
        assert_eq!(
            adapter.discover(&project).unwrap()[0].title.as_deref(),
            Some("First request: Actual user request")
        );
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            3,
            "missing title re-reads only the fallback text once"
        );
        adapter.discover(&project).unwrap();
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn metadata_cache_rechecks_alias_identity_and_evicts_removed_replaced_and_added_sources() {
        let dir = tempdir().unwrap();
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        let alias = dir.path().join("alias");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        std::os::unix::fs::symlink(&first, &alias).unwrap();
        let sessions = dir.path().join("sessions");
        fs::create_dir(&sessions).unwrap();
        let source = sessions.join("one.jsonl");
        write_session(&source, "old", alias.to_str().unwrap(), "model");
        let adapter = CodexAdapter::new(&sessions);
        let project = ProjectRef::new("project", first.to_str().unwrap());
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
        fs::remove_file(&alias).unwrap();
        std::os::unix::fs::symlink(&second, &alias).unwrap();
        assert!(adapter.discover(&project).unwrap().is_empty());
        let project = ProjectRef::new("project", second.to_str().unwrap());
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            2,
            "membership is recomputed without reparsing"
        );
        let replacement = dir.path().join("replacement");
        write_session(&replacement, "new", alias.to_str().unwrap(), "model");
        fs::rename(replacement, &source).unwrap();
        assert_eq!(
            adapter.discover(&project).unwrap()[0].locator.native_id(),
            "new"
        );
        write_session(
            &sessions.join("two.jsonl"),
            "two",
            alias.to_str().unwrap(),
            "model",
        );
        assert_eq!(adapter.discover(&project).unwrap().len(), 2);
        fs::remove_file(source).unwrap();
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
        assert_eq!(adapter.cache.lock().unwrap().len(), 1);
    }
}

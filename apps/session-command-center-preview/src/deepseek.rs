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

const PROVIDER: &str = "deepseek-harness";
const RECEIPT_FILE: &str = ".session-command-center-project.json";

#[derive(Clone)]
pub struct DeepSeekHarnessAdapter {
    root: PathBuf,
    manifest: CapabilityManifest,
    cache: Arc<Mutex<BTreeMap<PathBuf, (FileStamp, Parsed)>>>,
    #[cfg(test)]
    source_reads: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    after_source_read: crate::refresh::ReadHook,
    #[cfg(test)]
    before_source_stamp: crate::refresh::ReadHook,
}

impl DeepSeekHarnessAdapter {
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
                entry.file_type().is_file() && entry.file_name() == "session.jsonl.zstd"
            })
            .map(|entry| entry.path().to_path_buf())
            .collect()
    }

    fn locate(&self, locator: &NativeLocator) -> Option<PathBuf> {
        self.session_files().into_iter().find(|path| {
            fs::read(path)
                .ok()
                .and_then(|bytes| parse_header(&bytes).ok())
                .is_some_and(|header| header.id == locator.native_id())
                || path
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name == locator.native_id())
        })
    }
}

impl SessionSourceAdapter for DeepSeekHarnessAdapter {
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
        let paths = self.session_files();
        let present: BTreeSet<_> = paths.iter().cloned().collect();
        let mut cache = self.cache.lock().map_err(|_| {
            AdapterError::unknown(
                SessionOperation::Discover,
                "DeepSeek metadata cache was interrupted",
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
            let parsed = match cache
                .get(&path)
                .filter(|(cached_stamp, _)| Some(cached_stamp) == stamp.as_ref())
            {
                Some((_, parsed)) => parsed.clone(),
                None => {
                    #[cfg(test)]
                    self.source_reads
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let bytes = fs::read(&path);
                    #[cfg(test)]
                    if let Some(hook) = self.after_source_read.lock().unwrap().take() {
                        hook();
                    }
                    let parsed = bytes.map_or_else(
                        |error| Parsed::unknown(format!("unreadable session: {error}")),
                        |bytes| parse(&bytes),
                    );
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
                    if matches!(parsed, Parsed::Known(_, _))
                        && let Some(stamp) = stamp
                        && final_stamp.as_ref() == Some(&stamp)
                    {
                        cache.insert(path.clone(), (stamp, parsed.clone()));
                    } else {
                        cache.remove(&path);
                    }
                    parsed
                }
            };
            let (record_project, workstream) = match &parsed {
                Parsed::Known(header, _) if project.matches_root(&header.cwd) => {
                    (project.clone(), None)
                }
                Parsed::Known(_, _) => {
                    let Some(workstream) = receipt_workstream(&self.root, &path, project) else {
                        continue;
                    };
                    (project.clone(), Some(workstream))
                }
                Parsed::Unknown(_) => (ProjectRef::new("unassigned", ""), None),
            };
            if let Some(expected) = cache.get(&path).map(|(stamp, _)| stamp)
                && file_stamp(&path).as_ref() != Some(expected)
            {
                cache.remove(&path);
                return Err(AdapterError::unknown(
                    SessionOperation::Discover,
                    format!(
                        "source changed during discovery; refresh again: {}",
                        path.display()
                    ),
                ));
            }
            let fallback_id = path.to_string_lossy();
            records.push(materialize(
                parsed,
                &fallback_id,
                record_project,
                workstream,
                &path,
            ));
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
        let bytes = fs::read(&path)
            .map_err(|error| AdapterError::unknown(SessionOperation::Read, error.to_string()))?;
        let parsed = parse(&bytes);
        let project = match &parsed {
            Parsed::Known(header, _) => ProjectRef::new(PROVIDER, &header.cwd),
            Parsed::Unknown(_) => ProjectRef::new(PROVIDER, ""),
        };
        let dir_name = path
            .parent()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| locator.native_id().to_owned());
        Ok(materialize(parsed, &dir_name, project, None, &path))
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

#[derive(Clone, serde::Deserialize)]
struct Header {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    cwd: String,
    #[serde(default, rename = "parentSession")]
    parent_session: Option<String>,
}

/// The trusted-parent attribution sidecar written by the worker connector.
/// Strict parse: `schema_version` must be the integer 1 and both strings must
/// be present as strings; unknown extra keys are ignored, but missing,
/// malformed, wrong-version or foreign values fail closed.
#[derive(serde::Deserialize)]
struct ProjectReceipt {
    schema_version: u64,
    project_root: String,
    workstream: String,
}

/// Resolves the nearest trusted receipt for an isolated Harness session.
fn receipt_workstream(
    adapter_root: &Path,
    session_path: &Path,
    opened: &ProjectRef,
) -> Option<String> {
    let root = adapter_root.canonicalize().ok()?;
    let session = session_path.canonicalize().ok()?;
    if !session.starts_with(&root) {
        return None;
    }
    let mut directory = session.parent()?.to_path_buf();
    loop {
        let receipt_path = directory.join(RECEIPT_FILE);
        match fs::read(&receipt_path) {
            Ok(bytes) => {
                let receipt: ProjectReceipt = serde_json::from_slice(&bytes).ok()?;
                if receipt.schema_version != 1 || !opened.matches_root(&receipt.project_root) {
                    return None;
                }
                return Some(receipt.workstream);
            }
            Err(_) if receipt_path.exists() => return None,
            Err(_) => {}
        }
        if directory == root {
            return None;
        }
        directory = directory.parent()?.to_path_buf();
    }
}

#[derive(Clone, Default)]
struct Meta {
    title: Option<String>,
    model: Option<String>,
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

fn parse(bytes: &[u8]) -> Parsed {
    let decoder = match zstd::stream::read::Decoder::new(bytes) {
        Ok(decoder) => decoder,
        Err(_) => return Parsed::unknown("corrupt zstd payload"),
    };
    let mut lines = BufReader::new(decoder).lines();
    let first = match lines.next() {
        Some(Ok(first)) => first,
        Some(Err(_)) => return Parsed::unknown("corrupt zstd payload"),
        None => return Parsed::unknown("session header missing (schema drift)"),
    };
    let header: Header = match serde_json::from_str::<Header>(&first) {
        Ok(header) if header.kind == "session" => header,
        _ => return Parsed::unknown("session header invalid (schema drift)"),
    };
    let mut meta = Meta::default();
    for line in lines {
        let Ok(line) = line else {
            return Parsed::unknown("corrupt zstd payload");
        };
        if !line.contains("request/header")
            && !line.contains("assistant/message")
            && !line.contains("turn/end")
            && !line.contains("session/title")
        {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match value.get("type").and_then(Value::as_str) {
            Some("session/title") => {
                meta.title = value
                    .pointer("/data/title")
                    .and_then(Value::as_str)
                    .filter(|title| !title.trim().is_empty())
                    .map(|title| title.chars().take(500).collect());
            }
            Some("request/header") if meta.model.is_none() => {
                let config = value.pointer("/data/header/config");
                if let Some(model) = config
                    .and_then(|item| item.get("model"))
                    .and_then(Value::as_str)
                {
                    let effort = config
                        .and_then(|item| item.get("reasoningEffort"))
                        .and_then(Value::as_str);
                    meta.model = Some(
                        effort
                            .map_or_else(|| model.to_owned(), |value| format!("{model} ({value})")),
                    );
                }
            }
            Some("assistant/message") => {
                let usage = meta.usage.get_or_insert_with(TokenUsage::default);
                if let Some(data) = value.pointer("/data/usage") {
                    add(&mut usage.input_tokens, data.get("inputTokens"));
                    add(&mut usage.cached_input_tokens, data.get("cacheReadTokens"));
                    add(&mut usage.output_tokens, data.get("outputTokens"));
                    add(&mut usage.reasoning_tokens, data.get("reasoningTokens"));
                }
            }
            Some("turn/end") => match value.pointer("/data/reason/kind").and_then(Value::as_str) {
                Some("completed") => meta.execution = Some(ExecutionState::Completed),
                Some("interrupted") => meta.execution = Some(ExecutionState::Interrupted),
                _ => {}
            },
            _ => {}
        }
    }
    Parsed::Known(header, meta)
}

fn parse_header(bytes: &[u8]) -> Result<Header, ()> {
    let decoder = zstd::stream::read::Decoder::new(bytes).map_err(|_| ())?;
    let mut lines = BufReader::new(decoder).lines();
    let first = lines.next().ok_or(())?.map_err(|_| ())?;
    let header = serde_json::from_str::<Header>(&first).map_err(|_| ())?;
    (header.kind == "session").then_some(header).ok_or(())
}

fn add(target: &mut Option<u64>, value: Option<&Value>) {
    if let Some(value) = value.and_then(Value::as_u64) {
        *target = Some(target.unwrap_or(0).saturating_add(value));
    }
}

fn materialize(
    parsed: Parsed,
    fallback_id: &str,
    project: ProjectRef,
    workstream: Option<String>,
    path: &Path,
) -> SessionRecord {
    match parsed {
        Parsed::Known(header, meta) => {
            let locator = NativeLocator::new(PROVIDER, header.id);
            SessionRecord {
                stable_id: stable_session_id(&locator),
                locator,
                project,
                title: meta.title,
                workstream,
                run: None,
                parent: header
                    .parent_session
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

    fn write_session(path: &Path, id: &str, cwd: &str, title: &str) {
        let raw = [
            serde_json::json!({"type":"session","id":id,"cwd":cwd}),
            serde_json::json!({"type":"session/title","data":{"title":title}}),
        ]
        .map(|value| value.to_string())
        .join("\n");
        fs::write(path, zstd::stream::encode_all(raw.as_bytes(), 1).unwrap()).unwrap();
    }

    #[test]
    fn metadata_cache_rejects_source_removed_after_enumeration_before_initial_stamp() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session.jsonl.zstd");
        write_session(&path, "one", "/project", "Native title");
        let adapter = DeepSeekHarnessAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        adapter.discover(&project).unwrap();
        let removed = path.clone();
        *adapter.before_source_stamp.lock().unwrap() =
            Some(Box::new(move || fs::remove_file(removed).unwrap()));
        assert!(
            adapter
                .discover(&project)
                .unwrap_err()
                .detail
                .contains("source identity unavailable")
        );
        assert!(adapter.cache.lock().unwrap().is_empty());
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            1,
            "missing initial identity is rejected before source reads"
        );
        write_session(&path, "one", "/project", "Native title");
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
    }

    #[test]
    fn metadata_cache_rejects_replaced_source_before_publishing_a_known_session() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session.jsonl.zstd");
        write_session(&path, "one", "/project", "Original title");
        let replacement = path.clone();
        let adapter = DeepSeekHarnessAdapter::new(dir.path());
        *adapter.after_source_read.lock().unwrap() = Some(Box::new(move || {
            write_session(&replacement, "other", "/foreign", "Foreign title")
        }));
        let project = ProjectRef::new("project", "/project");
        assert!(
            adapter
                .discover(&project)
                .unwrap_err()
                .detail
                .contains("source changed during discovery")
        );
        assert!(adapter.cache.lock().unwrap().is_empty());
        assert!(adapter.discover(&project).unwrap().is_empty());
    }

    #[test]
    fn metadata_cache_retries_failed_decoders_and_recovers_without_a_stale_entry() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session.jsonl.zstd");
        fs::write(&path, "corrupt zstd").unwrap();
        let adapter = DeepSeekHarnessAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert!(adapter.discover(&project).unwrap()[0].attention.is_some());
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 2);
        assert!(adapter.cache.lock().unwrap().is_empty());
        write_session(&path, "one", "/project", "Recovered");
        assert_eq!(
            adapter.discover(&project).unwrap()[0].title.as_deref(),
            Some("Recovered")
        );
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn metadata_cache_skips_decoding_unchanged_files_and_refreshes_changed_added_removed_sources() {
        let dir = tempdir().unwrap();
        let session = dir.path().join("one");
        fs::create_dir(&session).unwrap();
        let path = session.join("session.jsonl.zstd");
        write_session(&path, "one", "/project", "Original title");
        let adapter = DeepSeekHarnessAdapter::new(dir.path());
        let project = ProjectRef::new("project", "/project");
        let first = adapter.discover(&project).unwrap();
        assert_eq!(adapter.clone().discover(&project).unwrap(), first);
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            1,
            "unchanged compressed transcript is not reopened or decoded"
        );
        write_session(&path, "one", "/project", "Updated title");
        assert_eq!(
            adapter.discover(&project).unwrap()[0].title.as_deref(),
            Some("Updated title")
        );
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 2);
        let added = dir.path().join("two");
        fs::create_dir(&added).unwrap();
        write_session(
            &added.join("session.jsonl.zstd"),
            "two",
            "/project",
            "Second title",
        );
        assert_eq!(adapter.discover(&project).unwrap().len(), 2);
        assert_eq!(adapter.source_reads.load(Ordering::Relaxed), 3);
        fs::remove_file(path).unwrap();
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
        assert_eq!(adapter.cache.lock().unwrap().len(), 1);
    }

    #[test]
    fn metadata_cache_rechecks_attribution_receipt_bytes_nearest_receipt_and_project_alias() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("store");
        let session = root.join("cell/one");
        fs::create_dir_all(&session).unwrap();
        write_session(
            &session.join("session.jsonl.zstd"),
            "one",
            "/isolated-worker",
            "Worker title",
        );
        let physical = dir.path().join("physical");
        let other = dir.path().join("other");
        let alias = dir.path().join("alias");
        fs::create_dir(&physical).unwrap();
        fs::create_dir(&other).unwrap();
        std::os::unix::fs::symlink(&physical, &alias).unwrap();
        let receipt = root.join(RECEIPT_FILE);
        let write_receipt = |path: &Path, workstream: &str| {
            fs::write(path, serde_json::json!({"schema_version":1,"project_root":alias,"workstream":workstream}).to_string()).unwrap()
        };
        write_receipt(&receipt, "Initial workstream");
        let adapter = DeepSeekHarnessAdapter::new(&root);
        let project = ProjectRef::new("project", physical.to_str().unwrap());
        assert_eq!(
            adapter.discover(&project).unwrap()[0].workstream.as_deref(),
            Some("Initial workstream")
        );
        write_receipt(&receipt, "Changed workstream");
        assert_eq!(
            adapter.discover(&project).unwrap()[0].workstream.as_deref(),
            Some("Changed workstream")
        );
        let nearer = session.join(RECEIPT_FILE);
        write_receipt(&nearer, "Nearest workstream");
        assert_eq!(
            adapter.discover(&project).unwrap()[0].workstream.as_deref(),
            Some("Nearest workstream")
        );
        fs::write(&nearer, "invalid receipt").unwrap();
        assert!(adapter.discover(&project).unwrap().is_empty());
        fs::remove_file(&nearer).unwrap();
        assert_eq!(adapter.discover(&project).unwrap().len(), 1);
        fs::remove_file(&alias).unwrap();
        std::os::unix::fs::symlink(&other, &alias).unwrap();
        assert!(adapter.discover(&project).unwrap().is_empty());
        assert_eq!(
            adapter.source_reads.load(Ordering::Relaxed),
            1,
            "receipt/alias validation never relies on cached membership"
        );
    }
}

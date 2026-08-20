use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use walkdir::WalkDir;

use crate::{
    AdapterError, CapabilityManifest, CapabilitySupport, ExecutionState, NativeLocator,
    PreservationState, ProjectRef, RawHistoryHandle, SessionOperation, SessionRecord,
    SessionSourceAdapter, TokenUsage, stable_session_id,
};

const PROVIDER: &str = "codex";

pub struct CodexAdapter {
    root: PathBuf,
    manifest: CapabilityManifest,
}

impl CodexAdapter {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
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
        let mut records = Vec::new();
        for path in self.session_files() {
            let fallback_id = path.to_string_lossy();
            match read_header(&path) {
                Ok(header) if header.cwd == project.canonical_root() => {
                    let parsed = parse_file(&path, header);
                    records.push(materialize(parsed, &fallback_id, project.clone(), &path));
                }
                Ok(_) => {}
                Err(attention) => records.push(materialize(
                    Parsed::unknown(attention),
                    &fallback_id,
                    ProjectRef::new("unassigned", ""),
                    &path,
                )),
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

struct Header {
    id: String,
    cwd: String,
    parent: Option<String>,
}

#[derive(Default)]
struct Meta {
    model: Option<String>,
    usage: Option<TokenUsage>,
    execution: Option<ExecutionState>,
}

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
            Some("event_msg") => match value.pointer("/payload/type").and_then(Value::as_str) {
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
                title: None,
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

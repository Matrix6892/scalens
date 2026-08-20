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

const PROVIDER: &str = "deepseek-harness";
const RECEIPT_FILE: &str = ".session-command-center-project.json";

pub struct DeepSeekHarnessAdapter {
    root: PathBuf,
    manifest: CapabilityManifest,
}

impl DeepSeekHarnessAdapter {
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
        let mut records = Vec::new();
        for path in self.session_files() {
            let parsed = fs::read(&path).map_or_else(
                |error| Parsed::unknown(format!("unreadable session: {error}")),
                |bytes| parse(&bytes),
            );
            let (record_project, workstream) = match &parsed {
                Parsed::Known(header, _) if header.cwd == project.canonical_root() => (
                    ProjectRef::new(
                        Path::new(&header.cwd)
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| PROVIDER.into()),
                        &header.cwd,
                    ),
                    None,
                ),
                Parsed::Known(_, _) => {
                    let Some(workstream) = receipt_workstream(&self.root, &path, project) else {
                        continue;
                    };
                    (project.clone(), Some(workstream))
                }
                Parsed::Unknown(_) => (ProjectRef::new("unassigned", ""), None),
            };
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

#[derive(serde::Deserialize)]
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
                if receipt.schema_version != 1 || receipt.project_root != opened.canonical_root() {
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
        {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match value.get("type").and_then(Value::as_str) {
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
                title: None,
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

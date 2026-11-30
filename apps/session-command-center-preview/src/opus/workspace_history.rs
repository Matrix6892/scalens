//! Explicit, finite raw workspace history pilot. Contents are observations,
//! not proof of authorship or an atomic filesystem snapshot. No Git state is written.
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use chrono::{DateTime, Duration, Utc};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{error::BridgeError, evidence, worktree};
use crate::storage::CacheBudget;

pub const CONTRACT: &str = "scalens.workspace-history-pilot.v1";
const MANIFEST_CAP: u64 = 8 * 1024 * 1024;
const RECORD_CAP: u64 = 64 * 1024;
const MAX_FILES: usize = 100_000;
type Result<T> = std::result::Result<T, BridgeError>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryPolicy {
    pub contract: String,
    pub max_raw_bytes_per_side: u64,
    pub max_session_storage_bytes: u64,
    pub max_invocations: u8,
    pub expires_at: String,
}

impl HistoryPolicy {
    pub fn parse(value: &Value, prepared_at: &str) -> Result<Self> {
        let policy: Self = serde_json::from_value(value.clone())
            .map_err(|cause| failure("workspace_history_policy_invalid", cause))?;
        policy.validate()?;
        let prepared = timestamp(prepared_at)?;
        let expiry = timestamp(&policy.expires_at)?;
        if expiry <= prepared || expiry > prepared + Duration::days(7) {
            return Err(failure(
                "workspace_history_policy_invalid",
                "expiry must be after prepared_at and at most seven days later",
            ));
        }
        Ok(policy)
    }

    fn validate(&self) -> Result<()> {
        if self.contract != CONTRACT
            || self.max_raw_bytes_per_side == 0
            || self.max_raw_bytes_per_side > 256 * 1024 * 1024
            || self.max_session_storage_bytes == 0
            || self.max_session_storage_bytes > 2 * 1024 * 1024 * 1024
            || !(1..=4).contains(&self.max_invocations)
        {
            return Err(failure(
                "workspace_history_policy_invalid",
                "unsupported contract or finite pilot limits",
            ));
        }
        timestamp(&self.expires_at)?;
        Ok(())
    }

    fn reservation(&self) -> u64 {
        2 * (self.max_raw_bytes_per_side + MANIFEST_CAP) + 3 * RECORD_CAP
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryBinding {
    pub owner_delegation_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub phase: String,
    pub prepared_delegation_digest: String,
    pub baseline_commit: String,
}

impl HistoryBinding {
    fn validate(&self) -> Result<()> {
        if [
            &self.owner_delegation_id,
            &self.session_id,
            &self.invocation_id,
        ]
        .iter()
        .any(|id| Uuid::parse_str(id).is_err())
            || !matches!(self.phase.as_str(), "execution" | "correction")
            || !hex_digest(&self.prepared_delegation_digest, 64)
            || !(hex_digest(&self.baseline_commit, 40) || hex_digest(&self.baseline_commit, 64))
        {
            return Err(failure(
                "workspace_history_binding_invalid",
                "invalid owner, session, invocation, phase or digest",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    contract: String,
    binding: HistoryBinding,
    policy: HistoryPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Regular,
    Symlink,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    kind: EntryKind,
    mode: u32,
    bytes: u64,
    sha256: String,
    blob: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    contract: String,
    binding: HistoryBinding,
    policy: HistoryPolicy,
    side: String,
    entries: Vec<Entry>,
    raw_bytes: u64,
    capture_micros: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Terminal {
    contract: String,
    binding: HistoryBinding,
    state: String,
    before_sha256: Option<String>,
    after_sha256: Option<String>,
    error: Option<Value>,
}

pub struct HistoryCapture {
    state: PathBuf,
    directory: PathBuf,
    worktree: worktree::IsolatedWorktree,
    pending: Pending,
    budget: CacheBudget,
    before: Option<String>,
    terminal: Option<Terminal>,
    failure: Option<BridgeError>,
    publication_failure: Option<BridgeError>,
}

impl HistoryCapture {
    /// Caller holds the existing controller, managed-worktree and session leases.
    /// Expiry/quota/capture failures become immutable diagnostic unavailability;
    /// they never alter the provider outcome or authorize another provider call.
    pub fn begin(
        state: &Path,
        isolated: &worktree::IsolatedWorktree,
        binding: HistoryBinding,
        policy: HistoryPolicy,
        now: DateTime<Utc>,
        budget: CacheBudget,
    ) -> Result<Self> {
        binding.validate()?;
        policy.validate()?;
        if binding.owner_delegation_id != isolated.workspace_id
            || binding.baseline_commit != isolated.baseline_commit
        {
            return Err(failure(
                "workspace_history_binding_mismatch",
                "history owner/baseline differs from the retained worktree",
            ));
        }
        worktree::assert_managed_worktree_path(Path::new(&isolated.path), state)?;
        validate_workspace(isolated)?;
        let directory = state
            .join("invocations")
            .join(&binding.invocation_id)
            .join("workspace-history");
        let parent = open_directory(directory.parent().expect("invocation parent"))?;
        let _admission = admission_lock(state)?;
        let pending = Pending {
            contract: CONTRACT.into(),
            binding,
            policy,
        };
        let capture = Self {
            state: state.to_owned(),
            directory,
            worktree: isolated.clone(),
            pending,
            budget,
            before: None,
            terminal: None,
            failure: None,
            publication_failure: None,
        };
        if timestamp(&capture.pending.policy.expires_at)? <= now {
            return Err(failure(
                "workspace_history_expired",
                "frozen pilot retention has expired; new captures are blocked",
            ));
        }
        capture.admit(true)?;
        create_directory_at(&parent, "workspace-history")?;
        parent.sync_all().map_err(io_failure)?;
        capture.publish_record("pending.json", &capture.pending)?;
        Ok(capture)
    }

    pub fn capture_before(&mut self) {
        self.capture_before_with(|_| {});
    }

    fn capture_before_with(&mut self, between: impl FnMut(&Path)) {
        if self.terminal.is_some() || self.before.is_some() {
            return;
        }
        match self.capture_side("before", between) {
            Ok(digest) => self.before = Some(digest),
            Err(error) => {
                self.failure = Some(error.clone());
                if let Err(publication) = self.mark_unavailable(&error) {
                    self.publication_failure = Some(publication);
                }
            }
        }
    }

    /// Called exactly after provider return on both Ok and Err, before selfcheck.
    pub fn finish_after(&mut self) -> Value {
        if let Some(error) = self.failure.as_ref() {
            return self.error_handle(error);
        }
        if self.terminal.is_none() {
            let result = self
                .before
                .clone()
                .ok_or_else(|| failure("workspace_history_pending", "before capture is absent"))
                .and_then(|before| {
                    self.capture_side("after", |_| {})
                        .map(|after| (before, after))
                });
            match result {
                Ok((before, after)) => {
                    let terminal = Terminal {
                        contract: CONTRACT.into(),
                        binding: self.pending.binding.clone(),
                        state: "ready".into(),
                        before_sha256: Some(before),
                        after_sha256: Some(after),
                        error: None,
                    };
                    if let Err(error) = self.publish_record("terminal.json", &terminal) {
                        return self.error_handle(&error);
                    }
                    self.terminal = Some(terminal);
                }
                Err(error) => {
                    self.failure = Some(error.clone());
                    if let Err(publication) = self.mark_unavailable(&error) {
                        self.publication_failure = Some(publication);
                        return self.error_handle(&error);
                    }
                }
            }
        }
        self.handle()
    }

    pub fn handle(&self) -> Value {
        json!({ "contract": CONTRACT, "binding": self.pending.binding,
            "state": self.terminal.as_ref().map_or("pending", |record| record.state.as_str()),
            "directory": self.directory, "terminal": self.directory.join("terminal.json"),
            "error": self.terminal.as_ref().and_then(|record| record.error.as_ref()) })
    }

    fn error_handle(&self, error: &BridgeError) -> Value {
        let mut handle = self.handle();
        handle["state"] = json!("unavailable");
        handle["error"] = error.as_json();
        if let Some(publication) = self.publication_failure.as_ref() {
            handle["publication_error"] = publication.as_json();
        }
        handle
    }

    fn mark_unavailable(&mut self, error: &BridgeError) -> Result<()> {
        let terminal = Terminal {
            contract: CONTRACT.into(),
            binding: self.pending.binding.clone(),
            state: "unavailable".into(),
            before_sha256: self.before.clone(),
            after_sha256: None,
            error: Some(error.as_json()),
        };
        self.publish_record("terminal.json", &terminal)?;
        self.terminal = Some(terminal);
        Ok(())
    }

    fn admit(&self, candidate: bool) -> Result<()> {
        let root = open_directory(&self.state.join("invocations"))?;
        let mut session_bytes = if candidate {
            self.pending.policy.reservation()
        } else {
            0
        };
        let mut session_calls = u8::from(candidate);
        let mut remaining = session_bytes;
        for name in directory_names(&root, MAX_FILES)? {
            let id = name.into_string().map_err(|_| {
                failure("workspace_history_corrupt", "non-UTF8 invocation directory")
            })?;
            if Uuid::parse_str(&id).is_err() {
                return Err(failure(
                    "workspace_history_corrupt",
                    "non-UUID invocation directory",
                ));
            }
            let directory = self
                .state
                .join("invocations")
                .join(&id)
                .join("workspace-history");
            let parent = open_directory(directory.parent().expect("parent"))?;
            if metadata_at(&parent, "workspace-history")?.is_none() {
                continue;
            }
            let pending: Pending = read_record(&directory.join("pending.json"), RECORD_CAP)?;
            validate_pending(&pending)?;
            if pending.binding.invocation_id != id {
                return Err(failure(
                    "workspace_history_binding_mismatch",
                    "reservation invocation differs from its path",
                ));
            }
            let used = directory_costs(&directory)?.1;
            let terminal =
                optional_record::<Terminal>(&directory.join("terminal.json"), RECORD_CAP)?;
            if let Some(terminal) = &terminal {
                validate_terminal(terminal, &pending.binding)?;
            }
            let reserved = if terminal.is_none() {
                pending.policy.reservation().saturating_sub(used)
            } else {
                0
            };
            remaining = remaining.checked_add(reserved).ok_or_else(quota_overflow)?;
            if pending.binding.session_id == self.pending.binding.session_id {
                if pending.policy != self.pending.policy
                    || pending.binding.owner_delegation_id
                        != self.pending.binding.owner_delegation_id
                    || pending.binding.prepared_delegation_digest
                        != self.pending.binding.prepared_delegation_digest
                    || pending.binding.baseline_commit != self.pending.binding.baseline_commit
                {
                    return Err(failure(
                        "workspace_history_binding_mismatch",
                        "session history changed its owner or frozen policy",
                    ));
                }
                session_calls = session_calls.checked_add(1).ok_or_else(quota_overflow)?;
                session_bytes = session_bytes
                    .checked_add(used)
                    .and_then(|sum| sum.checked_add(reserved))
                    .ok_or_else(quota_overflow)?;
            }
        }
        if session_calls > self.pending.policy.max_invocations
            || session_bytes > self.pending.policy.max_session_storage_bytes
        {
            return Err(failure(
                "workspace_history_quota",
                "frozen session invocation/storage budget is exhausted",
            ));
        }
        self.disk_headroom(remaining)
    }

    fn disk_headroom(&self, additional: u64) -> Result<()> {
        let needed = self
            .budget
            .disk_reserve_bytes
            .checked_add(self.budget.job_headroom_bytes)
            .and_then(|sum| sum.checked_add(additional))
            .ok_or_else(quota_overflow)?;
        let free = crate::storage::free_space(&self.state, Some(Path::new(&self.worktree.path)))
            .ok_or_else(|| {
                failure(
                    "workspace_history_quota",
                    "disk free-space observation is unavailable",
                )
            })?;
        if free < needed {
            return Err(failure(
                "workspace_history_quota",
                "capture would consume the disk reserve or headroom",
            ));
        }
        Ok(())
    }

    fn publish_record(&self, name: &str, record: &impl Serialize) -> Result<()> {
        let directory = open_directory(&self.directory)?;
        let bytes = serde_json::to_vec_pretty(&serde_json::to_value(record).map_err(io_failure)?)
            .map_err(io_failure)?;
        if bytes.len() as u64 > RECORD_CAP {
            return Err(failure(
                "workspace_history_quota",
                "controller record exceeds its metadata reservation",
            ));
        }
        self.disk_headroom(publication_allocation(
            bytes.len() as u64,
            allocation_unit(&directory)?,
        )?)?;
        publish(&self.directory, name, record)
    }

    fn capture_side(&self, side: &str, mut between: impl FnMut(&Path)) -> Result<String> {
        let started = Instant::now();
        let root_path = Path::new(&self.worktree.path);
        worktree::assert_managed_worktree_path(root_path, &self.state)?;
        validate_workspace(&self.worktree)?;
        self.admit(false)?;
        let root = open_directory(root_path)?;
        let initial_root = identity(&root.metadata().map_err(io_failure)?);
        let paths = enumerate(root_path)?;
        let private = open_directory(&self.directory)?;
        let unit = allocation_unit(&private)?;
        self.disk_headroom(unit)?;
        create_directory_at(&private, side)?;
        private.sync_all().map_err(io_failure)?;
        let side_path = self.directory.join(side);
        let output = open_directory(&side_path)?;
        let mut entries = Vec::new();
        let mut raw_bytes = 0u64;
        let mut identities = Vec::new();
        let mut blob_allocation = 0u64;
        for (index, path) in paths.iter().enumerate() {
            let (entry, bytes, stamp) = read_source(
                &root,
                root_path,
                path,
                index,
                self.pending
                    .policy
                    .max_raw_bytes_per_side
                    .saturating_sub(raw_bytes),
            )?;
            raw_bytes = raw_bytes
                .checked_add(entry.bytes)
                .ok_or_else(quota_overflow)?;
            if let Some(name) = &entry.blob {
                let charged = blob_allocation
                    .checked_add(charged_metadata(&output.metadata().map_err(io_failure)?)?)
                    .ok_or_else(quota_overflow)?;
                let allocation = rounded_allocation(entry.bytes, unit)?
                    .checked_add(unit)
                    .ok_or_else(quota_overflow)?;
                check_side_allocation(
                    charged,
                    allocation,
                    self.pending.policy.max_raw_bytes_per_side,
                )?;
                self.disk_headroom(allocation)?;
                let mut file = create_file_at(&output, name)?;
                file.write_all(&bytes)
                    .and_then(|()| file.sync_all())
                    .map_err(io_failure)?;
                blob_allocation = blob_allocation
                    .checked_add(rounded_allocation(
                        charged_metadata(&file.metadata().map_err(io_failure)?)?,
                        unit,
                    )?)
                    .ok_or_else(quota_overflow)?;
                let charged = blob_allocation
                    .checked_add(charged_metadata(&output.metadata().map_err(io_failure)?)?)
                    .ok_or_else(quota_overflow)?;
                check_side_allocation(charged, 0, self.pending.policy.max_raw_bytes_per_side)?;
            }
            entries.push(entry);
            identities.push(stamp);
        }
        between(root_path);
        if paths != enumerate(root_path)?
            || initial_root != identity(&open_directory(root_path)?.metadata().map_err(io_failure)?)
        {
            return Err(torn());
        }
        let mut checked_bytes = 0u64;
        for (index, path) in paths.iter().enumerate() {
            let (entry, _, stamp) = read_source(
                &root,
                root_path,
                path,
                index,
                self.pending
                    .policy
                    .max_raw_bytes_per_side
                    .saturating_sub(checked_bytes),
            )?;
            checked_bytes += entry.bytes;
            if entry != entries[index] || stamp != identities[index] {
                return Err(torn());
            }
        }
        output.sync_all().map_err(io_failure)?;
        let manifest = Manifest {
            contract: CONTRACT.into(),
            binding: self.pending.binding.clone(),
            policy: self.pending.policy.clone(),
            side: side.into(),
            entries,
            raw_bytes,
            capture_micros: started.elapsed().as_micros().try_into().unwrap_or(u64::MAX),
        };
        let bytes =
            serde_json::to_vec_pretty(&serde_json::to_value(&manifest).map_err(io_failure)?)
                .map_err(io_failure)?;
        if bytes.len() as u64 > MANIFEST_CAP {
            return Err(failure(
                "workspace_history_quota",
                "manifest exceeds the bounded metadata reservation",
            ));
        }
        let allocation = publication_allocation(bytes.len() as u64, unit)?;
        let charged = blob_allocation
            .checked_add(charged_metadata(&output.metadata().map_err(io_failure)?)?)
            .ok_or_else(quota_overflow)?;
        check_side_allocation(
            charged,
            allocation,
            self.pending.policy.max_raw_bytes_per_side,
        )?;
        self.disk_headroom(allocation)?;
        publish(&side_path, "manifest.json", &manifest)?;
        check_side_allocation(
            directory_costs(&side_path)?.1,
            0,
            self.pending.policy.max_raw_bytes_per_side,
        )?;
        Ok(hash(&bytes))
    }
}

/// No current workspace, HEAD, index or provider access occurs here. Rehashes
/// all exact blobs before returning any delta; historical expiry never erases data.
pub fn read_delta(state: &Path, expected: &HistoryBinding) -> Result<Value> {
    expected.validate()?;
    let directory = state
        .join("invocations")
        .join(&expected.invocation_id)
        .join("workspace-history");
    let pending: Pending = read_record(&directory.join("pending.json"), RECORD_CAP)?;
    validate_pending(&pending)?;
    if &pending.binding != expected {
        return Err(failure(
            "workspace_history_binding_mismatch",
            "saved history differs from the expected binding",
        ));
    }
    let terminal: Terminal = optional_record(&directory.join("terminal.json"), RECORD_CAP)?
        .ok_or_else(|| {
            failure(
                "workspace_history_pending",
                "capture has no terminal record; a crash is never reconstructed from live files",
            )
        })?;
    validate_terminal(&terminal, expected)?;
    if terminal.state != "ready" {
        return Err(BridgeError::with_detail_values(
            "workspace_history_unavailable",
            "The immutable capture is unavailable.",
            "Inspect its diagnostic; history never substitutes current files or HEAD.",
            [("cause", terminal.error.unwrap_or(Value::Null))],
        ));
    }
    let (before, before_cost) = read_side(
        &directory,
        "before",
        &pending,
        terminal.before_sha256.as_deref().expect("validated"),
    )?;
    let (after, after_cost) = read_side(
        &directory,
        "after",
        &pending,
        terminal.after_sha256.as_deref().expect("validated"),
    )?;
    let mut paths: BTreeMap<String, (Option<Value>, Option<Value>)> = BTreeMap::new();
    for (path, value) in before {
        paths.entry(path).or_default().0 = Some(value);
    }
    for (path, value) in after {
        paths.entry(path).or_default().1 = Some(value);
    }
    let changes: Vec<_> = paths
        .into_iter()
        .filter(|(_, (before, after))| before != after)
        .map(|(path, (before, after))| json!({"path":path,"before":before,"after":after}))
        .collect();
    let (logical, charged) = directory_costs(&directory)?;
    Ok(
        json!({"schema_version":1,"contract":CONTRACT,"binding":expected,"state":"ready","changes":changes,
        "capture_cost":{"before":before_cost,"after":after_cost,"stored_bytes":logical,"quota_storage_bytes":charged},
        "scope":"Git tracked and nonignored untracked paths; raw observations do not prove authorship or atomicity against arbitrary external editors"}),
    )
}

fn read_side(
    directory: &Path,
    side: &str,
    pending: &Pending,
    digest: &str,
) -> Result<(BTreeMap<String, Value>, Value)> {
    let side_path = directory.join(side);
    check_side_allocation(
        directory_costs(&side_path)?.1,
        0,
        pending.policy.max_raw_bytes_per_side,
    )?;
    let bytes = read_bytes(&side_path.join("manifest.json"), MANIFEST_CAP)?;
    if hash(&bytes) != digest {
        return Err(failure(
            "workspace_history_corrupt",
            "manifest digest does not match the terminal record",
        ));
    }
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(io_failure)?;
    if manifest.contract != CONTRACT
        || manifest.binding != pending.binding
        || manifest.policy != pending.policy
        || manifest.side != side
        || manifest.entries.len() > MAX_FILES
    {
        return Err(failure(
            "workspace_history_binding_mismatch",
            "manifest contract, binding, policy or side differs",
        ));
    }
    let mut result = BTreeMap::new();
    let mut raw = 0u64;
    let mut previous: Option<&str> = None;
    for (index, entry) in manifest.entries.iter().enumerate() {
        worktree::safe_relative(&entry.path)?;
        if previous.is_some_and(|path| path >= entry.path.as_str()) || entry.mode > 0o777 {
            return Err(failure(
                "workspace_history_corrupt",
                "manifest paths or modes are invalid",
            ));
        }
        previous = Some(&entry.path);
        if entry.kind == EntryKind::Missing {
            if entry.blob.is_some()
                || entry.bytes != 0
                || entry.mode != 0
                || entry.sha256 != hash(&[])
            {
                return Err(failure(
                    "workspace_history_corrupt",
                    "invalid missing-path entry",
                ));
            }
            continue;
        }
        let name = format!("{index:06}.raw");
        if entry.blob.as_deref() != Some(name.as_str()) {
            return Err(failure(
                "workspace_history_corrupt",
                "invalid numbered blob reference",
            ));
        }
        raw = raw.checked_add(entry.bytes).ok_or_else(quota_overflow)?;
        if raw > pending.policy.max_raw_bytes_per_side {
            return Err(failure(
                "workspace_history_quota",
                "historical raw bytes exceed the sealed side limit",
            ));
        }
        let content = read_bytes(&side_path.join(name), entry.bytes)?;
        if content.len() as u64 != entry.bytes || hash(&content) != entry.sha256 {
            return Err(failure(
                "workspace_history_corrupt",
                "historical blob length or digest differs",
            ));
        }
        result.insert(entry.path.clone(), json!({"kind":entry.kind,"mode":entry.mode,"bytes":entry.bytes,"sha256":entry.sha256,"content_hex":hex::encode(content)}));
    }
    if raw != manifest.raw_bytes {
        return Err(failure(
            "workspace_history_corrupt",
            "manifest raw-byte accounting differs",
        ));
    }
    Ok((
        result,
        json!({"raw_bytes":raw,"capture_micros":manifest.capture_micros}),
    ))
}

fn validate_pending(pending: &Pending) -> Result<()> {
    if pending.contract != CONTRACT {
        return Err(failure(
            "workspace_history_corrupt",
            "unsupported pending contract",
        ));
    }
    pending.binding.validate()?;
    pending.policy.validate()
}

fn validate_terminal(terminal: &Terminal, expected: &HistoryBinding) -> Result<()> {
    if terminal.contract != CONTRACT || &terminal.binding != expected {
        return Err(failure(
            "workspace_history_binding_mismatch",
            "terminal binding differs",
        ));
    }
    let valid = match terminal.state.as_str() {
        "ready" => {
            terminal.error.is_none()
                && terminal
                    .before_sha256
                    .as_deref()
                    .is_some_and(|v| hex_digest(v, 64))
                && terminal
                    .after_sha256
                    .as_deref()
                    .is_some_and(|v| hex_digest(v, 64))
        }
        "unavailable" => terminal.error.is_some() && terminal.after_sha256.is_none(),
        _ => false,
    };
    if !valid {
        return Err(failure(
            "workspace_history_corrupt",
            "malformed terminal state",
        ));
    }
    Ok(())
}

fn enumerate(root: &Path) -> Result<Vec<String>> {
    if worktree::git_path_list(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        Some(32 * 1024 * 1024),
    )?
    .len()
        > 10_000
    {
        return Err(failure(
            "workspace_history_quota",
            "too many nonignored untracked paths",
        ));
    }
    let mut paths = worktree::git_path_list(
        root,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
        Some(32 * 1024 * 1024),
    )?;
    paths.sort();
    paths.dedup();
    if paths.len() > MAX_FILES {
        return Err(failure(
            "workspace_history_quota",
            "too many enumerated paths",
        ));
    }
    for path in &paths {
        worktree::safe_relative(path)?;
    }
    Ok(paths)
}

fn read_source(
    root: &File,
    root_path: &Path,
    path: &str,
    index: usize,
    remaining: u64,
) -> Result<(Entry, Vec<u8>, Option<Vec<i128>>)> {
    let missing = || {
        (
            Entry {
                path: path.into(),
                kind: EntryKind::Missing,
                mode: 0,
                bytes: 0,
                sha256: hash(&[]),
                blob: None,
            },
            Vec::new(),
            None,
        )
    };
    let Some((parent, name)) = source_parent_at(root, Path::new(path))? else {
        return Ok(missing());
    };
    let Some(metadata) = metadata_at(&parent, &name)? else {
        return Ok(missing());
    };
    let stamp = metadata.identity();
    let (kind, bytes) = if metadata.is_symlink() {
        let bytes = read_link_at(&parent, &name)?;
        validate_link(root, root_path, path, &bytes)?;
        (EntryKind::Symlink, bytes)
    } else if metadata.is_file() {
        let mut file = open_at(
            &parent,
            &name,
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK,
        )?;
        if !file.metadata().map_err(io_failure)?.is_file()
            || identity(&file.metadata().map_err(io_failure)?) != stamp
        {
            return Err(torn());
        }
        if metadata.len() > remaining {
            return Err(failure(
                "workspace_history_quota",
                "raw side budget is exhausted",
            ));
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(remaining.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(io_failure)?;
        if identity(&file.metadata().map_err(io_failure)?) != stamp {
            return Err(torn());
        }
        (EntryKind::Regular, bytes)
    } else {
        return Err(failure(
            "workspace_history_unsupported",
            "directory, submodule or special file cannot form complete raw history",
        ));
    };
    if bytes.len() as u64 > remaining {
        return Err(failure(
            "workspace_history_quota",
            "raw side budget is exhausted",
        ));
    }
    if metadata_at(&parent, &name)?
        .as_ref()
        .map(FileFacts::identity)
        != Some(stamp.clone())
    {
        return Err(torn());
    }
    Ok((
        Entry {
            path: path.into(),
            kind,
            mode: metadata.mode() & 0o777,
            bytes: bytes.len() as u64,
            sha256: hash(&bytes),
            blob: Some(format!("{index:06}.raw")),
        },
        bytes,
        Some(stamp),
    ))
}

// Every directory component is opened relative to the preceding descriptor.
// O_NOFOLLOW prevents ancestor replacement from reading an outside file.
fn open_directory(path: &Path) -> Result<File> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir().map_err(io_failure)?.join(path)
    };
    let mut directory = File::open("/").map_err(io_failure)?;
    for component in absolute.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                directory = open_at(
                    &directory,
                    name,
                    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
                )?;
            }
            _ => {
                return Err(failure(
                    "workspace_history_unsafe_path",
                    "directory contains a non-normal component",
                ));
            }
        }
    }
    Ok(directory)
}

fn parent_at(root: &File, path: &Path) -> Result<(File, OsString)> {
    let mut directory = root.try_clone().map_err(io_failure)?;
    let mut parts = path.components().peekable();
    while let Some(component) = parts.next() {
        let Component::Normal(name) = component else {
            return Err(failure(
                "workspace_history_unsafe_path",
                "non-normal relative path",
            ));
        };
        if parts.peek().is_none() {
            return Ok((directory, name.to_owned()));
        }
        directory = open_at(
            &directory,
            name,
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
        )?;
    }
    Err(failure(
        "workspace_history_unsafe_path",
        "empty relative path",
    ))
}

fn source_parent_at(root: &File, path: &Path) -> Result<Option<(File, OsString)>> {
    let mut directory = root.try_clone().map_err(io_failure)?;
    let mut parts = path.components().peekable();
    while let Some(component) = parts.next() {
        let Component::Normal(name) = component else {
            return Err(failure(
                "workspace_history_unsafe_path",
                "non-normal relative path",
            ));
        };
        if parts.peek().is_none() {
            return Ok(Some((directory, name.to_owned())));
        }
        let Some(metadata) = metadata_at(&directory, name)? else {
            return Ok(None);
        };
        if !metadata.is_dir() {
            return Err(failure(
                "workspace_history_unsafe_path",
                "source ancestor is not a plain directory",
            ));
        }
        directory = open_at(
            &directory,
            name,
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
        )?;
    }
    Err(failure(
        "workspace_history_unsafe_path",
        "empty relative path",
    ))
}

fn validate_workspace(isolated: &worktree::IsolatedWorktree) -> Result<()> {
    let root = Path::new(&isolated.path);
    if root.file_name().and_then(|name| name.to_str()) != Some(isolated.workspace_id.as_str()) {
        return Err(failure(
            "workspace_history_binding_mismatch",
            "managed workspace path differs from its retained owner",
        ));
    }
    let inspect = |arguments: &[&str]| -> Result<String> {
        let output = crate::trusted_git::command(root)
            .map_err(io_failure)?
            .args(arguments)
            .output()
            .map_err(io_failure)?;
        if !output.status.success() || output.stdout.len() > RECORD_CAP as usize {
            return Err(failure(
                "workspace_history_unavailable",
                "trusted managed Git identity inspection failed",
            ));
        }
        String::from_utf8(output.stdout)
            .map(|value| value.trim().to_owned())
            .map_err(io_failure)
    };
    let top = inspect(&["rev-parse", "--show-toplevel"])?;
    let common = inspect(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    if Path::new(&top) != root
        || Path::new(&common).canonicalize().map_err(io_failure)?
            != Path::new(&isolated.git_common_dir)
                .canonicalize()
                .map_err(io_failure)?
        || inspect(&["rev-parse", "HEAD"])? != isolated.baseline_commit
    {
        return Err(failure(
            "workspace_history_binding_mismatch",
            "retained workspace Git root/common directory/baseline differs",
        ));
    }
    Ok(())
}

fn open_at(parent: &File, name: impl AsRef<OsStr>, flags: i32) -> Result<File> {
    let name = CString::new(name.as_ref().as_bytes()).map_err(io_failure)?;
    let descriptor = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_CLOEXEC,
            0o600,
        )
    };
    if descriptor < 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

fn create_file_at(parent: &File, name: &str) -> Result<File> {
    open_at(
        parent,
        name,
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW,
    )
}

struct FileFacts(libc::stat);
impl FileFacts {
    #[allow(clippy::unnecessary_cast, reason = "macOS uses a narrower mode_t")]
    fn mode(&self) -> u32 {
        self.0.st_mode as u32
    }
    fn len(&self) -> u64 {
        self.0.st_size as u64
    }
    fn is_file(&self) -> bool {
        self.0.st_mode & libc::S_IFMT == libc::S_IFREG
    }
    fn is_dir(&self) -> bool {
        self.0.st_mode & libc::S_IFMT == libc::S_IFDIR
    }
    fn is_symlink(&self) -> bool {
        self.0.st_mode & libc::S_IFMT == libc::S_IFLNK
    }
    fn identity(&self) -> Vec<i128> {
        let stat = &self.0;
        vec![
            stat.st_dev as i128,
            stat.st_ino as i128,
            stat.st_mode as i128,
            stat.st_size as i128,
            stat.st_mtime as i128,
            stat.st_mtime_nsec as i128,
            stat.st_ctime as i128,
            stat.st_ctime_nsec as i128,
        ]
    }
    fn charged(&self) -> Result<u64> {
        let blocks = u64::try_from(self.0.st_blocks).map_err(io_failure)?;
        Ok(self
            .len()
            .max(blocks.checked_mul(512).ok_or_else(quota_overflow)?))
    }
}

fn metadata_at(parent: &File, name: impl AsRef<OsStr>) -> Result<Option<FileFacts>> {
    let name = CString::new(name.as_ref().as_bytes()).map_err(io_failure)?;
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            metadata.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } < 0
    {
        let error = std::io::Error::last_os_error();
        return if error.kind() == std::io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(io_failure(error))
        };
    }
    let metadata = unsafe { metadata.assume_init() };
    if metadata.st_size < 0 {
        return Err(io_failure("negative file size"));
    }
    Ok(Some(FileFacts(metadata)))
}

fn read_link_at(parent: &File, name: impl AsRef<OsStr>) -> Result<Vec<u8>> {
    let name = CString::new(name.as_ref().as_bytes()).map_err(io_failure)?;
    let mut size = 256;
    loop {
        let mut bytes = vec![0u8; size];
        let count = unsafe {
            libc::readlinkat(
                parent.as_raw_fd(),
                name.as_ptr(),
                bytes.as_mut_ptr().cast(),
                bytes.len(),
            )
        };
        if count < 0 {
            return Err(io_failure(std::io::Error::last_os_error()));
        }
        if (count as usize) < bytes.len() {
            bytes.truncate(count as usize);
            return Ok(bytes);
        }
        size *= 2;
        if size > 1024 * 1024 {
            return Err(failure(
                "workspace_history_quota",
                "symlink target exceeds read bound",
            ));
        }
    }
}

fn validate_link(root: &File, root_path: &Path, path: &str, target: &[u8]) -> Result<()> {
    let mut candidate = resolve_target(
        root_path,
        Path::new(path).parent().unwrap_or(Path::new("")),
        target,
    )?;
    for _ in 0..40 {
        let mut prefix = PathBuf::new();
        let parts: Vec<_> = candidate
            .components()
            .map(|part| part.as_os_str().to_owned())
            .collect();
        let mut redirected = false;
        for (index, part) in parts.iter().enumerate() {
            prefix.push(part);
            let (parent, name) = parent_at(root, &prefix)?;
            let Some(meta) = metadata_at(&parent, &name)? else {
                return Ok(());
            };
            if meta.is_symlink() {
                candidate = resolve_target(
                    root_path,
                    prefix.parent().unwrap_or(Path::new("")),
                    &read_link_at(&parent, &name)?,
                )?;
                for tail in &parts[index + 1..] {
                    candidate.push(tail);
                }
                redirected = true;
                break;
            }
        }
        if !redirected {
            return Ok(());
        }
    }
    Err(failure(
        "workspace_history_unsafe_symlink",
        "symlink cycle or excessive chain",
    ))
}

fn resolve_target(root: &Path, parent: &Path, target: &[u8]) -> Result<PathBuf> {
    let target = PathBuf::from(OsString::from_vec(target.to_vec()));
    let joined = if target.is_absolute() {
        target
            .strip_prefix(root)
            .map_err(|_| {
                failure(
                    "workspace_history_unsafe_symlink",
                    "target leaves managed root",
                )
            })?
            .to_owned()
    } else {
        parent.join(target)
    };
    let mut normalized = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::Normal(name) => normalized.push(name),
            Component::CurDir => {}
            Component::ParentDir if normalized.pop() => {}
            _ => {
                return Err(failure(
                    "workspace_history_unsafe_symlink",
                    "target leaves managed root",
                ));
            }
        }
    }
    Ok(normalized)
}

fn identity(metadata: &fs::Metadata) -> Vec<i128> {
    vec![
        metadata.dev() as i128,
        metadata.ino() as i128,
        metadata.mode() as i128,
        metadata.len() as i128,
        metadata.mtime() as i128,
        metadata.mtime_nsec() as i128,
        metadata.ctime() as i128,
        metadata.ctime_nsec() as i128,
    ]
}

fn read_bytes(path: &Path, maximum: u64) -> Result<Vec<u8>> {
    let parent = open_directory(path.parent().ok_or_else(|| io_failure("missing parent"))?)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io_failure("invalid file name"))?;
    let mut file = open_at(
        &parent,
        name,
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK,
    )?;
    let before = file.metadata().map_err(io_failure)?;
    if !before.is_file() || before.len() > maximum {
        return Err(failure(
            "workspace_history_corrupt",
            "historical file is not regular or exceeds its bound",
        ));
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(maximum.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io_failure)?;
    if bytes.len() as u64 > maximum
        || identity(&before) != identity(&file.metadata().map_err(io_failure)?)
        || metadata_at(&parent, name)?
            .as_ref()
            .map(FileFacts::identity)
            != Some(identity(&before))
    {
        return Err(torn());
    }
    Ok(bytes)
}

fn read_record<T: serde::de::DeserializeOwned>(path: &Path, maximum: u64) -> Result<T> {
    serde_json::from_slice(&read_bytes(path, maximum)?)
        .map_err(|error| failure("workspace_history_corrupt", error))
}

fn optional_record<T: serde::de::DeserializeOwned>(path: &Path, maximum: u64) -> Result<Option<T>> {
    let parent = open_directory(path.parent().ok_or_else(|| io_failure("missing parent"))?)?;
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| io_failure("invalid file name"))?;
    if metadata_at(&parent, name)?.is_none() {
        return Ok(None);
    }
    read_record(path, maximum).map(Some)
}

fn publish(directory: &Path, name: &str, record: &impl Serialize) -> Result<()> {
    let directory = open_directory(directory)?;
    let value = serde_json::to_value(record).map_err(io_failure)?;
    evidence::write_new_at(&directory, name, &value).map_err(io_failure)
}

fn directory_costs(path: &Path) -> Result<(u64, u64)> {
    let directory = open_directory(path)?;
    directory_costs_at(&directory, 0, &mut 0)
}

fn directory_costs_at(directory: &File, depth: usize, count: &mut usize) -> Result<(u64, u64)> {
    if depth > 3 {
        return Err(failure(
            "workspace_history_corrupt",
            "unexpected nested private history directory",
        ));
    }
    let mut logical = 0u64;
    let unit = allocation_unit(directory)?;
    let mut charged = charged_metadata(&directory.metadata().map_err(io_failure)?)?;
    for name in directory_names(directory, 2 * MAX_FILES + 10)? {
        *count += 1;
        if *count > 2 * MAX_FILES + 10 {
            return Err(failure(
                "workspace_history_quota",
                "history file enumeration exceeds its bound",
            ));
        }
        let kind = metadata_at(directory, &name)?.ok_or_else(torn)?;
        let (bytes, allocation) = if kind.is_file() {
            // Keep the same per-file allocation floor as capture, including
            // empty files whose native length and allocated blocks are both zero.
            (kind.len(), rounded_allocation(kind.charged()?, unit)?)
        } else if kind.is_dir() {
            directory_costs_at(
                &open_at(
                    directory,
                    &name,
                    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
                )?,
                depth + 1,
                count,
            )?
        } else {
            return Err(failure(
                "workspace_history_corrupt",
                "private history has a symlink or special file",
            ));
        };
        logical = logical.checked_add(bytes).ok_or_else(quota_overflow)?;
        charged = charged.checked_add(allocation).ok_or_else(quota_overflow)?;
    }
    Ok((logical, charged))
}

fn charged_metadata(metadata: &fs::Metadata) -> Result<u64> {
    Ok(metadata.len().max(
        metadata
            .blocks()
            .checked_mul(512)
            .ok_or_else(quota_overflow)?,
    ))
}

fn allocation_unit(directory: &File) -> Result<u64> {
    let mut facts = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::fstatvfs(directory.as_raw_fd(), facts.as_mut_ptr()) } < 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    let facts = unsafe { facts.assume_init() };
    let unit = facts.f_frsize;
    if unit == 0 {
        return Err(failure(
            "workspace_history_quota",
            "native filesystem allocation unit is unknown",
        ));
    }
    Ok(unit)
}

fn rounded_allocation(bytes: u64, unit: u64) -> Result<u64> {
    if unit == 0 {
        return Err(failure(
            "workspace_history_quota",
            "native filesystem allocation unit is unknown",
        ));
    }
    bytes
        .max(1)
        .checked_add(unit - 1)
        .and_then(|value| (value / unit).checked_mul(unit))
        .ok_or_else(quota_overflow)
}

fn publication_allocation(bytes: u64, unit: u64) -> Result<u64> {
    rounded_allocation(bytes, unit)?
        .checked_add(unit.checked_mul(2).ok_or_else(quota_overflow)?)
        .ok_or_else(quota_overflow)
}

fn check_side_allocation(charged: u64, additional: u64, raw_cap: u64) -> Result<()> {
    let limit = raw_cap
        .checked_add(MANIFEST_CAP)
        .ok_or_else(quota_overflow)?;
    if charged.checked_add(additional).ok_or_else(quota_overflow)? > limit {
        return Err(failure(
            "workspace_history_quota",
            "allocated side bytes exceed the raw ceiling plus fixed 8 MiB metadata allowance",
        ));
    }
    Ok(())
}

fn admission_lock(state: &Path) -> Result<File> {
    // ponytail: O(all invocation history), briefly serialized admission; use a
    // bounded registry only if pilot scanning measurably becomes expensive.
    let leases = state.join("leases");
    fs::create_dir_all(&leases).map_err(io_failure)?;
    let directory = open_directory(&leases)?;
    let file = open_at(
        &directory,
        "workspace-history.lease",
        libc::O_RDWR | libc::O_CREAT | libc::O_NOFOLLOW,
    )?;
    if !file.metadata().map_err(io_failure)?.is_file() {
        return Err(io_failure("admission lease is not regular"));
    }
    file.try_lock_exclusive()
        .map_err(|cause| failure("workspace_history_admission_busy", cause))?;
    Ok(file)
}

fn create_directory_at(parent: &File, name: &str) -> Result<()> {
    let name = CString::new(name).map_err(io_failure)?;
    if unsafe { libc::mkdirat(parent.as_raw_fd(), name.as_ptr(), 0o700) } < 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    Ok(())
}

fn directory_names(directory: &File, maximum: usize) -> Result<Vec<OsString>> {
    let fd = unsafe { libc::dup(directory.as_raw_fd()) };
    if fd < 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    let stream = unsafe { libc::fdopendir(fd) };
    if stream.is_null() {
        unsafe {
            libc::close(fd);
        }
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    let result = (|| {
        let mut names = Vec::new();
        loop {
            #[cfg(target_os = "macos")]
            let errno = unsafe { libc::__error() };
            #[cfg(not(target_os = "macos"))]
            let errno = unsafe { libc::__errno_location() };
            unsafe {
                *errno = 0;
            }
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                if unsafe { *errno } != 0 {
                    return Err(io_failure(std::io::Error::last_os_error()));
                }
                break;
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) }.to_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            if names.len() >= maximum {
                return Err(failure(
                    "workspace_history_quota",
                    "directory enumeration exceeds its bound",
                ));
            }
            names.push(OsString::from_vec(name.to_vec()));
        }
        names.sort();
        Ok(names)
    })();
    unsafe {
        libc::closedir(stream);
    }
    result
}

fn timestamp(value: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|cause| failure("workspace_history_policy_invalid", cause))
}
fn hex_digest(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
fn torn() -> BridgeError {
    failure(
        "workspace_history_changed_during_capture",
        "path set, raw content or file identity changed during capture",
    )
}
fn quota_overflow() -> BridgeError {
    failure("workspace_history_quota", "byte accounting overflow")
}
fn io_failure(cause: impl std::fmt::Display) -> BridgeError {
    failure("workspace_history_unavailable", cause)
}
fn failure(code: &str, cause: impl std::fmt::Display) -> BridgeError {
    BridgeError::new(
        code,
        cause.to_string(),
        "Keep the provider outcome and existing Root gates; inspect this capture diagnostic. History never falls back to current files or HEAD.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_allocation_boundary_is_exact_and_overflow_refuses() {
        let temp = tempfile::tempdir().unwrap();
        let root = open_directory(&temp.path().canonicalize().unwrap()).unwrap();
        let unit = allocation_unit(&root).unwrap();
        let limit = MANIFEST_CAP + 64;
        assert!(check_side_allocation(limit - unit, unit, 64).is_ok());
        assert_eq!(
            check_side_allocation(limit - unit, unit + 1, 64)
                .unwrap_err()
                .code,
            "workspace_history_quota"
        );
        assert_eq!(rounded_allocation(0, unit).unwrap(), unit);
        assert_eq!(rounded_allocation(1, unit).unwrap(), unit);
        assert!(check_side_allocation(u64::MAX, 1, 64).is_err());
        assert!(rounded_allocation(u64::MAX, unit).is_err());
        assert!(rounded_allocation(0, 0).is_err());
    }

    #[test]
    fn saved_empty_entry_retains_the_native_floor_and_exact_boundary() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let directory = open_directory(&path).unwrap();
        let unit = allocation_unit(&directory).unwrap();
        let mut file = create_file_at(&directory, "empty").unwrap();
        file.write_all(&[]).unwrap();
        file.sync_all().unwrap();
        directory.sync_all().unwrap();
        let (logical, charged) = directory_costs(&path).unwrap();
        assert_eq!(logical, 0);
        let directory_bytes = charged_metadata(&directory.metadata().unwrap()).unwrap();
        assert!(charged >= directory_bytes + unit);
        assert_eq!(
            charged,
            directory_bytes
                + rounded_allocation(charged_metadata(&file.metadata().unwrap()).unwrap(), unit)
                    .unwrap()
        );
        // The saved-file floor must survive exactly at the existing side bound.
        let limit = MANIFEST_CAP + 64;
        assert!(check_side_allocation(limit - unit, charged - directory_bytes, 64).is_ok());
        assert_eq!(
            check_side_allocation(limit - unit + 1, charged - directory_bytes, 64)
                .unwrap_err()
                .code,
            "workspace_history_quota"
        );
    }

    fn git(root: &Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn deterministic_torn_capture_and_ancestor_replacement_never_publish_ready() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let source = root.join("source");
        let state = root.join("state");
        fs::create_dir_all(source.join("nested")).unwrap();
        fs::write(source.join("nested/file"), b"exact original").unwrap();
        git(&source, &["init", "--quiet"]);
        git(&source, &["add", "."]);
        git(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@invalid",
                "commit",
                "--quiet",
                "-m",
                "fixture",
            ],
        );
        let isolated =
            worktree::create_isolated_worktree(&source, &state, &Uuid::new_v4().to_string())
                .unwrap();
        let id = Uuid::new_v4();
        evidence::TaskEvidence::create(&state, id, serde_json::Map::new()).unwrap();
        let binding = HistoryBinding {
            owner_delegation_id: isolated.workspace_id.clone(),
            session_id: Uuid::new_v4().to_string(),
            invocation_id: id.to_string(),
            phase: "execution".into(),
            prepared_delegation_digest: "a".repeat(64),
            baseline_commit: isolated.baseline_commit.clone(),
        };
        let policy = HistoryPolicy {
            contract: CONTRACT.into(),
            max_raw_bytes_per_side: 64,
            max_session_storage_bytes: 64 * 1024 * 1024,
            max_invocations: 4,
            expires_at: (Utc::now() + Duration::days(1)).to_rfc3339(),
        };
        let mut capture = HistoryCapture::begin(
            &state,
            &isolated,
            binding.clone(),
            policy,
            Utc::now(),
            CacheBudget {
                cache_bytes: 0,
                disk_reserve_bytes: 0,
                job_headroom_bytes: 0,
            },
        )
        .unwrap();
        capture.capture_before_with(|tree| {
            fs::write(tree.join("nested/file"), b"later overwrite").unwrap();
            fs::write(
                state
                    .join("invocations")
                    .join(id.to_string())
                    .join("workspace-history/terminal.json"),
                b"occupied entry",
            )
            .unwrap();
        });
        let diagnostic = capture.finish_after();
        assert_eq!(diagnostic["state"], "unavailable");
        assert_eq!(
            diagnostic["error"]["code"],
            "workspace_history_changed_during_capture"
        );
        assert_eq!(
            diagnostic["publication_error"]["code"],
            "workspace_history_unavailable"
        );
        assert!(!capture.directory.join("before/manifest.json").exists());
        assert!(read_delta(&state, &binding).is_err());
        let tree = Path::new(&isolated.path);
        fs::rename(tree.join("nested"), tree.join("old-nested")).unwrap();
        let outside = root.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("file"), b"outside bytes must never be read").unwrap();
        std::os::unix::fs::symlink(&outside, tree.join("nested")).unwrap();
        let descriptor = open_directory(tree).unwrap();
        assert_eq!(
            read_source(&descriptor, tree, "nested/file", 0, 64)
                .unwrap_err()
                .code,
            "workspace_history_unsafe_path"
        );
    }

    #[test]
    fn historical_open_excludes_ancestor_and_final_replacement_with_outside_symlinks() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let inside = root.join("inside");
        let outside = root.join("outside");
        fs::create_dir(&inside).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(inside.join("blob"), b"saved").unwrap();
        fs::write(outside.join("blob"), b"outside").unwrap();
        assert_eq!(read_bytes(&inside.join("blob"), 5).unwrap(), b"saved");
        fs::rename(&inside, root.join("retained")).unwrap();
        std::os::unix::fs::symlink(&outside, &inside).unwrap();
        assert!(read_bytes(&inside.join("blob"), 7).is_err());
        let retained = root.join("retained/blob");
        fs::remove_file(&retained).unwrap();
        std::os::unix::fs::symlink(outside.join("blob"), &retained).unwrap();
        assert!(read_bytes(&retained, 7).is_err());
    }
}

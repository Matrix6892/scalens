//! Durable, hash-chained P00 checkpoint owned entirely by Rust.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use fs2::FileExt;
use regex::Regex;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::brief;

const INITIAL_STATE: &str = "snapshot_bound";
const STATES: &[&str] = &[
    "snapshot_bound",
    "understanding_bound",
    "attempt_1_bound",
    "gates_1_passed",
    "critic_1_bound",
    "accepted",
    "repair_planned",
    "attempt_2_bound",
    "gates_2_passed",
];

#[derive(Debug, Error)]
#[error("{0}")]
pub struct CheckpointError(String);

pub type Result<T> = std::result::Result<T, CheckpointError>;

fn error(message: impl Into<String>) -> CheckpointError {
    CheckpointError(message.into())
}

#[derive(Clone, Debug)]
pub struct Checkpoint {
    path: PathBuf,
}

impl Checkpoint {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn init(&self, run_id: &str, route_manifest: &Path, epoch_receipt: &Path) -> Result<()> {
        let path = checkpoint_path(&self.path, false)?;
        if path.exists() {
            return Err(error("checkpoint already exists"));
        }
        if run_id.trim().is_empty() {
            return Err(error("run_id must be a non-empty string"));
        }
        let _lock = CheckpointLock::acquire(&path)?;
        if path.exists() {
            return Err(error("checkpoint already exists"));
        }
        let route = evidence_record(route_manifest)?;
        let epoch = evidence_record(epoch_receipt)?;
        let evidence = BTreeMap::from([
            ("epoch_receipt".to_owned(), epoch.clone()),
            ("route_manifest".to_owned(), route.clone()),
        ]);
        let entry = new_entry(0, None, None, INITIAL_STATE, run_id, evidence, None, 0)?;
        let document = json!({
            "schema_version": 1,
            "run_id": run_id,
            "state": INITIAL_STATE,
            "repair_count": 0,
            "active_artifact_epoch": Value::Null,
            "route_manifest": route,
            "epoch_receipt": epoch,
            "history": [entry],
        });
        validate_document(&document, true)?;
        atomic_write(&path, &document, false)
    }

    pub fn advance(
        &self,
        target: &str,
        evidence: &[(String, PathBuf)],
        artifact_epoch: Option<&str>,
    ) -> Result<()> {
        if !STATES.contains(&target) {
            return Err(error(format!("unknown target state: {target}")));
        }
        let path = checkpoint_path(&self.path, true)?;
        let _lock = CheckpointLock::acquire(&path)?;
        let document = validate_document(&load(&path)?, true)?;
        let current = document["state"].as_str().expect("validated");
        if !legal_edges(current).contains(&target) {
            return Err(error(format!("illegal transition: {current} -> {target}")));
        }
        let active = document["active_artifact_epoch"].as_str();
        let artifact = if artifact_required(target) {
            let artifact = artifact_epoch
                .ok_or_else(|| error("artifact_epoch must be a lowercase SHA-256 digest"))?;
            require_digest(artifact, "artifact_epoch")?;
            Some(artifact.to_owned())
        } else if target == "repair_planned" {
            if artifact_epoch.is_some() {
                return Err(error(
                    "repair_planned takes the active artifact epoch implicitly",
                ));
            }
            active.map(str::to_owned)
        } else {
            if artifact_epoch.is_some() {
                return Err(error(format!("{target} must not bind an artifact epoch")));
            }
            None
        };
        let next_active = if target == "attempt_1_bound" {
            if active.is_some() {
                return Err(error("first attempt cannot replace an active artifact"));
            }
            artifact.clone()
        } else if target == "attempt_2_bound" {
            if document["repair_count"].as_u64() != Some(1) || artifact.as_deref() == active {
                return Err(error("repair attempt must bind one new artifact epoch"));
            }
            artifact.clone()
        } else {
            if (artifact_required(target) || target == "repair_planned")
                && artifact.as_deref() != active
            {
                return Err(error("transition binds a stale artifact epoch"));
            }
            active.map(str::to_owned)
        };
        let mut repair_count = document["repair_count"].as_u64().expect("validated");
        if target == "repair_planned" {
            if repair_count != 0 {
                return Err(error("only one repair may be planned"));
            }
            repair_count = 1;
        }
        let evidence = parse_evidence(evidence)?;
        let expected = expected_evidence(target);
        if evidence.keys().map(String::as_str).collect::<BTreeSet<_>>() != expected {
            return Err(error(format!(
                "{target} evidence must be exactly {:?}",
                expected.into_iter().collect::<Vec<_>>()
            )));
        }
        let mut history = document["history"].as_array().expect("validated").clone();
        let previous = history
            .last()
            .and_then(|entry| entry["entry_digest"].as_str())
            .expect("validated")
            .to_owned();
        history.push(new_entry(
            history.len() as u64,
            Some(&previous),
            Some(current),
            target,
            document["run_id"].as_str().expect("validated"),
            evidence,
            artifact.as_deref(),
            repair_count,
        )?);
        let updated = json!({
            "schema_version": 1,
            "run_id": document["run_id"],
            "state": target,
            "repair_count": repair_count,
            "active_artifact_epoch": next_active,
            "route_manifest": document["route_manifest"],
            "epoch_receipt": document["epoch_receipt"],
            "history": history,
        });
        validate_document(&updated, true)?;
        atomic_write(&path, &updated, true)
    }

    pub fn verify(&self) -> Result<Value> {
        let path = checkpoint_path(&self.path, true)?;
        let document = validate_document(&load(&path)?, true)?;
        let history = document["history"].as_array().expect("validated");
        Ok(json!({
            "valid": true,
            "state": document["state"],
            "repair_count": document["repair_count"],
            "active_artifact_epoch": document["active_artifact_epoch"],
            "sequence": history.len() - 1,
            "last_entry_digest": history.last().expect("history")["entry_digest"],
        }))
    }

    pub fn status_bytes(&self) -> Result<Vec<u8>> {
        let path = checkpoint_path(&self.path, true)?;
        read_bytes(&path)
    }
}

fn checkpoint_path(path: &Path, must_exist: bool) -> Result<PathBuf> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|source| error(format!("cannot resolve current directory: {source}")))?
            .join(path)
    };
    let parent = path
        .parent()
        .ok_or_else(|| error("checkpoint parent must be a directory"))?
        .canonicalize()
        .map_err(|source| error(format!("checkpoint parent is unavailable: {source}")))?;
    if !parent.is_dir() {
        return Err(error("checkpoint parent must be a directory"));
    }
    let resolved = parent.join(
        path.file_name()
            .ok_or_else(|| error("checkpoint path has no file name"))?,
    );
    match fs::symlink_metadata(&resolved) {
        Ok(metadata) => {
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(error("checkpoint must be a regular non-symlink file"));
            }
            if metadata.nlink() != 1 {
                return Err(error("checkpoint must not have hardlink aliases"));
            }
        }
        Err(source) if source.kind() == std::io::ErrorKind::NotFound && !must_exist => {}
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return Err(error("checkpoint does not exist"));
        }
        Err(source) => return Err(error(format!("cannot inspect checkpoint: {source}"))),
    }
    Ok(resolved)
}

fn evidence_record(path: &Path) -> Result<Value> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!(
            "evidence must not be a symlink: {}",
            path.display()
        )));
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| error(format!("evidence does not exist: {}", path.display())))?;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&canonical)
        .map_err(|source| {
            error(format!(
                "cannot open evidence: {}: {source}",
                canonical.display()
            ))
        })?;
    let before = file
        .metadata()
        .map_err(|source| error(format!("cannot inspect evidence: {source}")))?;
    if !before.is_file() || before.file_type().is_symlink() {
        return Err(error(format!(
            "evidence must be a regular file: {}",
            canonical.display()
        )));
    }
    let mut hasher = Sha256::new();
    let mut byte_count = 0_u64;
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|source| error(format!("cannot hash evidence: {source}")))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        byte_count += count as u64;
    }
    let after = file
        .metadata()
        .map_err(|source| error(format!("cannot recheck evidence: {source}")))?;
    let identity = |metadata: &fs::Metadata| {
        (
            metadata.dev(),
            metadata.ino(),
            metadata.size(),
            metadata.mtime(),
            metadata.mtime_nsec(),
        )
    };
    if identity(&before) != identity(&after) || byte_count != after.size() {
        return Err(error(format!(
            "evidence changed while hashing: {}",
            canonical.display()
        )));
    }
    Ok(json!({
        "path": canonical.to_string_lossy(),
        "sha256": hex::encode(hasher.finalize()),
        "byte_count": byte_count,
    }))
}

fn parse_evidence(values: &[(String, PathBuf)]) -> Result<BTreeMap<String, Value>> {
    if values.is_empty() {
        return Err(error("at least one evidence file is required"));
    }
    let label = Regex::new(r"^[A-Za-z][A-Za-z0-9_.-]*$").expect("static regex");
    let mut evidence = BTreeMap::new();
    for (name, path) in values {
        if !label.is_match(name) {
            return Err(error(format!("invalid evidence name: {name:?}")));
        }
        if evidence
            .insert(name.clone(), evidence_record(path)?)
            .is_some()
        {
            return Err(error(format!("duplicate evidence name: {name}")));
        }
    }
    Ok(evidence)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|source| error(format!("cannot read checkpoint: {source}")))?;
    let metadata = file
        .metadata()
        .map_err(|source| error(format!("cannot inspect checkpoint: {source}")))?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(error("checkpoint must be a regular file without aliases"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|source| error(format!("cannot read checkpoint: {source}")))?;
    Ok(bytes)
}

fn load(path: &Path) -> Result<Value> {
    let bytes = read_bytes(path)?;
    let mut deserializer = serde_json::Deserializer::from_slice(&bytes);
    let value = NoDuplicateValue::deserialize(&mut deserializer)
        .map_err(|source| error(format!("checkpoint is not valid JSON: {source}")))?;
    deserializer
        .end()
        .map_err(|source| error(format!("checkpoint is not valid JSON: {source}")))?;
    Ok(value.0)
}

struct NoDuplicateValue(Value);

impl<'de> Deserialize<'de> for NoDuplicateValue {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(NoDuplicateVisitor)
    }
}

struct NoDuplicateVisitor;

impl<'de> Visitor<'de> for NoDuplicateVisitor {
    type Value = NoDuplicateValue;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JSON without duplicate object keys")
    }

    fn visit_bool<E>(self, value: bool) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(json!(value)))
    }

    fn visit_u64<E>(self, value: u64) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(json!(value)))
    }

    fn visit_f64<E>(self, value: f64) -> std::result::Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .map(NoDuplicateValue)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }

    fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(Value::String(value)))
    }

    fn visit_none<E>(self) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(Value::Null))
    }

    fn visit_unit<E>(self) -> std::result::Result<Self::Value, E> {
        Ok(NoDuplicateValue(Value::Null))
    }

    fn visit_seq<A>(self, mut sequence: A) -> std::result::Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element::<NoDuplicateValue>()? {
            values.push(value.0);
        }
        Ok(NoDuplicateValue(Value::Array(values)))
    }

    fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(serde::de::Error::custom(format!(
                    "duplicate JSON key: {key:?}"
                )));
            }
            let value = map.next_value::<NoDuplicateValue>()?;
            values.insert(key, value.0);
        }
        Ok(NoDuplicateValue(Value::Object(values)))
    }
}

fn require_digest(value: &str, field: &str) -> Result<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(error(format!("{field} must be a lowercase SHA-256 digest")));
    }
    Ok(())
}

fn validate_evidence(name: &str, record: &Value, rehash: bool) -> Result<()> {
    let record = record
        .as_object()
        .ok_or_else(|| error(format!("evidence {name:?} has unknown or missing fields")))?;
    if record.keys().map(String::as_str).collect::<BTreeSet<_>>()
        != ["path", "sha256", "byte_count"].into_iter().collect()
    {
        return Err(error(format!(
            "evidence {name:?} has unknown or missing fields"
        )));
    }
    let path = record["path"]
        .as_str()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| error(format!("evidence {name:?} path must be non-empty")))?;
    require_digest(
        record["sha256"].as_str().unwrap_or_default(),
        &format!("evidence {name:?} sha256"),
    )?;
    if record["byte_count"].as_u64().is_none() {
        return Err(error(format!("evidence {name:?} byte_count is invalid")));
    }
    let supplied = Path::new(path);
    if !supplied.is_absolute()
        || supplied.components().any(|part| {
            matches!(
                part,
                std::path::Component::CurDir | std::path::Component::ParentDir
            )
        })
    {
        return Err(error(format!("evidence {name:?} path is not canonical")));
    }
    if rehash && evidence_record(supplied)? != Value::Object(record.clone()) {
        return Err(error(format!("evidence {name:?} no longer matches")));
    }
    Ok(())
}

fn validate_document(document: &Value, rehash: bool) -> Result<Value> {
    let top = document
        .as_object()
        .ok_or_else(|| error("checkpoint has unknown or missing top-level fields"))?;
    let expected = [
        "schema_version",
        "run_id",
        "state",
        "repair_count",
        "active_artifact_epoch",
        "route_manifest",
        "epoch_receipt",
        "history",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    if top.keys().map(String::as_str).collect::<BTreeSet<_>>() != expected {
        return Err(error("checkpoint has unknown or missing top-level fields"));
    }
    let run_id = top["run_id"]
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| error("run_id must be a non-empty string"))?;
    if top["schema_version"].as_u64() != Some(1) {
        return Err(error("schema_version must be 1"));
    }
    validate_evidence("route_manifest", &top["route_manifest"], rehash)?;
    validate_evidence("epoch_receipt", &top["epoch_receipt"], rehash)?;
    let history = top["history"]
        .as_array()
        .filter(|history| !history.is_empty())
        .ok_or_else(|| error("history must be a non-empty list"))?;
    let mut current: Option<&str> = None;
    let mut active_epoch: Option<&str> = None;
    let mut repair_count = 0_u64;
    let mut previous_digest: Option<&str> = None;
    let mut used_paths = BTreeSet::new();
    for (sequence, entry) in history.iter().enumerate() {
        let entry = entry.as_object().ok_or_else(|| {
            error(format!(
                "history entry {sequence} has unknown or missing fields"
            ))
        })?;
        let expected_fields = [
            "sequence",
            "previous_entry_digest",
            "from_state",
            "to_state",
            "state",
            "run_id",
            "evidence",
            "artifact_epoch",
            "repair_count",
            "entry_digest",
        ]
        .into_iter()
        .collect::<BTreeSet<_>>();
        if entry.keys().map(String::as_str).collect::<BTreeSet<_>>() != expected_fields {
            return Err(error(format!(
                "history entry {sequence} has unknown or missing fields"
            )));
        }
        if entry["sequence"].as_u64() != Some(sequence as u64) {
            return Err(error(format!(
                "history entry {sequence} has invalid sequence"
            )));
        }
        if entry["run_id"] != run_id {
            return Err(error(format!(
                "history entry {sequence} has invalid run_id"
            )));
        }
        if entry["previous_entry_digest"].as_str() != previous_digest
            && !(previous_digest.is_none() && entry["previous_entry_digest"].is_null())
        {
            return Err(error(format!(
                "history entry {sequence} breaks the hash chain"
            )));
        }
        if entry["from_state"].as_str() != current
            && !(current.is_none() && entry["from_state"].is_null())
        {
            return Err(error(format!(
                "history entry {sequence} has invalid from_state"
            )));
        }
        let target = entry["to_state"].as_str().unwrap_or_default();
        if entry["state"] != target {
            return Err(error(format!(
                "history entry {sequence} state does not match to_state"
            )));
        }
        if (sequence == 0 && target != INITIAL_STATE)
            || (sequence > 0 && !legal_edges(current.expect("later entry")).contains(&target))
        {
            return Err(error(if sequence == 0 {
                "first history entry must bind the snapshot".to_owned()
            } else {
                format!(
                    "illegal transition: {} -> {target}",
                    current.unwrap_or_default()
                )
            }));
        }
        let evidence = entry["evidence"]
            .as_object()
            .filter(|evidence| !evidence.is_empty())
            .ok_or_else(|| error(format!("history entry {sequence} requires evidence")))?;
        if evidence.keys().map(String::as_str).collect::<BTreeSet<_>>() != expected_evidence(target)
        {
            return Err(error(format!(
                "{target} evidence must be exactly {:?}",
                expected_evidence(target).into_iter().collect::<Vec<_>>()
            )));
        }
        if sequence == 0
            && (evidence["route_manifest"] != top["route_manifest"]
                || evidence["epoch_receipt"] != top["epoch_receipt"])
        {
            return Err(error(
                "initial history does not match bound source evidence",
            ));
        }
        for (name, record) in evidence {
            validate_evidence(name, record, rehash)?;
            let path = record["path"].as_str().expect("validated");
            if !used_paths.insert(path) {
                return Err(error(format!(
                    "evidence path is reused by another role: {path}"
                )));
            }
        }
        let entry_epoch = entry["artifact_epoch"].as_str();
        if artifact_required(target) || target == "repair_planned" {
            require_digest(
                entry_epoch.unwrap_or_default(),
                &format!("history entry {sequence} artifact_epoch"),
            )?;
        } else if !entry["artifact_epoch"].is_null() {
            return Err(error(format!(
                "history entry {sequence} must not bind an artifact epoch"
            )));
        }
        if target == "attempt_1_bound" {
            if active_epoch.is_some() {
                return Err(error("first attempt cannot replace an active artifact"));
            }
            active_epoch = entry_epoch;
        } else if target == "attempt_2_bound" {
            if repair_count != 1 || entry_epoch == active_epoch {
                return Err(error("repair attempt must bind one new artifact epoch"));
            }
            active_epoch = entry_epoch;
        } else if (artifact_required(target) || target == "repair_planned")
            && entry_epoch != active_epoch
        {
            return Err(error(format!(
                "history entry {sequence} binds a stale artifact epoch"
            )));
        }
        if target == "repair_planned" {
            if repair_count != 0 {
                return Err(error("only one repair may be planned"));
            }
            repair_count = 1;
        }
        if entry["repair_count"].as_u64() != Some(repair_count) {
            return Err(error(format!(
                "history entry {sequence} has invalid repair_count"
            )));
        }
        let actual_digest = entry["entry_digest"].as_str().unwrap_or_default();
        require_digest(
            actual_digest,
            &format!("history entry {sequence} entry_digest"),
        )?;
        if actual_digest != entry_digest(&Value::Object(entry.clone()))? {
            return Err(error(format!("history entry {sequence} digest mismatch")));
        }
        previous_digest = Some(actual_digest);
        current = Some(target);
    }
    if top["state"].as_str() != current {
        return Err(error("top-level state does not match history"));
    }
    if top["repair_count"].as_u64() != Some(repair_count) {
        return Err(error("top-level repair_count does not match history"));
    }
    if top["active_artifact_epoch"].as_str() != active_epoch
        && !(active_epoch.is_none() && top["active_artifact_epoch"].is_null())
    {
        return Err(error(
            "top-level active_artifact_epoch does not match history",
        ));
    }
    Ok(document.clone())
}

fn entry_digest(entry: &Value) -> Result<String> {
    let mut unsigned = entry.as_object().expect("entry object").clone();
    unsigned.remove("entry_digest");
    brief::digest(&Value::Object(unsigned)).map_err(|source| error(source.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn new_entry(
    sequence: u64,
    previous_digest: Option<&str>,
    from_state: Option<&str>,
    target: &str,
    run_id: &str,
    evidence: BTreeMap<String, Value>,
    artifact_epoch: Option<&str>,
    repair_count: u64,
) -> Result<Value> {
    let mut entry = json!({
        "sequence": sequence,
        "previous_entry_digest": previous_digest,
        "from_state": from_state,
        "to_state": target,
        "state": target,
        "run_id": run_id,
        "evidence": evidence,
        "artifact_epoch": artifact_epoch,
        "repair_count": repair_count,
    });
    entry["entry_digest"] = Value::String(entry_digest(&entry)?);
    Ok(entry)
}

fn legal_edges(state: &str) -> BTreeSet<&'static str> {
    match state {
        "snapshot_bound" => ["understanding_bound"].into_iter().collect(),
        "understanding_bound" => ["attempt_1_bound"].into_iter().collect(),
        "attempt_1_bound" => ["gates_1_passed"].into_iter().collect(),
        "gates_1_passed" => ["critic_1_bound"].into_iter().collect(),
        "critic_1_bound" => ["accepted", "repair_planned"].into_iter().collect(),
        "repair_planned" => ["attempt_2_bound"].into_iter().collect(),
        "attempt_2_bound" => ["gates_2_passed"].into_iter().collect(),
        "gates_2_passed" => ["accepted"].into_iter().collect(),
        _ => BTreeSet::new(),
    }
}

fn artifact_required(state: &str) -> bool {
    matches!(
        state,
        "attempt_1_bound"
            | "gates_1_passed"
            | "critic_1_bound"
            | "accepted"
            | "attempt_2_bound"
            | "gates_2_passed"
    )
}

fn expected_evidence(state: &str) -> BTreeSet<&'static str> {
    match state {
        "snapshot_bound" => ["route_manifest", "epoch_receipt"].into_iter().collect(),
        "understanding_bound" => ["understanding_receipt", "identity_receipt"]
            .into_iter()
            .collect(),
        "attempt_1_bound" | "attempt_2_bound" => ["attempt_receipt", "artifact_receipt"]
            .into_iter()
            .collect(),
        "gates_1_passed" | "gates_2_passed" => ["gate_bundle"].into_iter().collect(),
        "critic_1_bound" => ["critic_receipt"].into_iter().collect(),
        "accepted" => ["sol_acceptance"].into_iter().collect(),
        "repair_planned" => ["sol_repair_authorization"].into_iter().collect(),
        _ => BTreeSet::new(),
    }
}

fn document_bytes(document: &Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(document)
        .map_err(|source| error(format!("cannot serialize checkpoint: {source}")))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn atomic_write(path: &Path, document: &Value, replace: bool) -> Result<()> {
    let parent = path.parent().expect("validated parent");
    let mut temporary = NamedTempFile::new_in(parent)
        .map_err(|source| error(format!("cannot create checkpoint temp file: {source}")))?;
    temporary
        .write_all(&document_bytes(document)?)
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|source| error(format!("cannot write checkpoint: {source}")))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|source| error(format!("cannot set checkpoint permissions: {source}")))?;
    match fs::symlink_metadata(path) {
        Ok(_) if !replace => return Err(error("checkpoint appeared before initialization")),
        Ok(metadata) if !metadata.is_file() || metadata.nlink() != 1 => {
            return Err(error("checkpoint became an alias before replacement"));
        }
        Ok(_) => {}
        Err(source) if source.kind() == std::io::ErrorKind::NotFound && replace => {
            return Err(error("checkpoint disappeared before replacement"));
        }
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => return Err(error(format!("cannot inspect checkpoint: {source}"))),
    }
    temporary
        .persist(path)
        .map_err(|source| error(format!("cannot replace checkpoint: {}", source.error)))?;
    File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|source| {
            error(format!(
                "checkpoint committed; directory fsync failed: {source}"
            ))
        })?;
    Ok(())
}

struct CheckpointLock(File);

impl CheckpointLock {
    fn acquire(checkpoint: &Path) -> Result<Self> {
        let name = checkpoint
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| error("checkpoint name is invalid"))?;
        let path = checkpoint
            .parent()
            .expect("validated parent")
            .join(format!(".{name}.lock"));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|source| error(format!("cannot open checkpoint lock: {source}")))?;
        let metadata = file
            .metadata()
            .map_err(|source| error(format!("cannot inspect checkpoint lock: {source}")))?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(error(
                "checkpoint lock must be a regular file without aliases",
            ));
        }
        FileExt::lock_exclusive(&file)
            .map_err(|source| error(format!("cannot lock checkpoint: {source}")))?;
        Ok(Self(file))
    }
}

impl Drop for CheckpointLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

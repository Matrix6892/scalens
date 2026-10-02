//! Experience observations for the delegation learning cycle.
//!
//! One SQLite store (`experience.sqlite3`) under the learning state root holds
//! validated observation records. This slice records and queries; it never
//! aggregates, ranks or routes, so `policy_effect` is always `"none"`.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::DateTime;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde_json::{Map, Value, json};

use crate::brief::{canonical_json, digest};

use super::{LearningCycle, LearningError, Result, store};

mod capsule;
mod capture;
mod card;
mod preparation;
pub use capsule::{compile_experience_capsule, render_capsule_text};
pub use capture::{CaptureSource, Judgment};
pub use card::{CARD_DEFAULT_BYTES, CardRequest};

const DB_NAME: &str = "experience.sqlite3";
/// `SCEX` in ASCII.
const APPLICATION_ID: i64 = 0x5343_4558;
const SCHEMA_VERSION: i64 = 1;
const MAX_INPUT_BYTES: usize = 64 * 1024;
const MAX_SHORT: usize = 200;
const MAX_LONG: usize = 2000;
const MAX_ACTORS: usize = 16;

const DDL: &str = "CREATE TABLE experiences (
    experience_id TEXT PRIMARY KEY,
    record_digest TEXT NOT NULL,
    project TEXT NOT NULL,
    task_family TEXT NOT NULL,
    direction_digest TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX experiences_direction
    ON experiences (project, task_family, direction_digest, experience_id);";

const SELECT_ANY: &str = "SELECT payload FROM experiences \
    WHERE project = ?1 AND task_family = ?2 ORDER BY experience_id ASC LIMIT ?3";
const SELECT_DIRECTION: &str = "SELECT payload FROM experiences \
    WHERE project = ?1 AND task_family = ?2 AND direction_digest = ?3 \
    ORDER BY experience_id ASC LIMIT ?4";

impl LearningCycle {
    /// Records one observation. Returns a receipt; `inserted` is false when the
    /// identical record already exists.
    pub fn record_experience(&self, event: &Value) -> Result<Value> {
        let record = validate_record(event)?;

        let locked = store::lock(&self.root, true)?;
        let path = database_path(&self.root);
        let mut connection = open(&path, true)?;
        if let StoreState::Uninitialized = inspect(&connection)? {
            initialize(&mut connection)?;
        }
        let transaction = connection.transaction()?;
        let inserted = insert(&transaction, &record)?;
        transaction.commit()?;
        drop(connection);
        drop(locked);

        Ok(json!({
            "schema_version": SCHEMA_VERSION,
            "experience_id": record.experience_id,
            "record_digest": record.record_digest,
            "direction_digest": record.direction_digest,
            "inserted": inserted,
            "policy_effect": "none",
        }))
    }

    /// Returns relevant history for one project and task family, optionally
    /// narrowed to an exact direction. Never comparable evidence.
    pub fn query_experiences(&self, query: &Value) -> Result<Value> {
        let request = validate_query(query)?;

        let locked = match store::lock(&self.root, false) {
            Ok(locked) => locked,
            Err(LearningError::MissingState(_)) => return Ok(query_result(Vec::new(), false)),
            Err(error) => return Err(error),
        };
        let path = database_path(&self.root);
        match fs::symlink_metadata(&path) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(query_result(Vec::new(), false));
            }
            Err(source) => {
                return Err(LearningError::Io {
                    action: "inspect experience store",
                    path,
                    source,
                });
            }
        }
        let connection = open(&path, false)?;
        if let StoreState::Uninitialized = inspect(&connection)? {
            return Ok(query_result(Vec::new(), false));
        }

        let fetch = (request.limit + 1) as i64;
        let payloads = match &request.direction_digest {
            Some(direction_digest) => select(
                &connection,
                SELECT_DIRECTION,
                params![
                    request.project,
                    request.task_family,
                    direction_digest,
                    fetch
                ],
            )?,
            None => select(
                &connection,
                SELECT_ANY,
                params![request.project, request.task_family, fetch],
            )?,
        };
        drop(connection);
        drop(locked);

        let truncated = payloads.len() as u64 > request.limit;
        let mut records = Vec::new();
        for payload in payloads.into_iter().take(request.limit as usize) {
            records.push(serde_json::from_str(&payload).map_err(|error| {
                contract(format!(
                    "stored experience payload is not valid JSON: {error}"
                ))
            })?);
        }
        Ok(query_result(records, truncated))
    }

    /// Records one observation built from a machine record.
    ///
    /// `source_ref` is the evidence reference that names that record. Under the
    /// store lock and in one transaction, the rows that already cite it are
    /// found and handed to `build`, which returns the event to record. A source
    /// that already has a row is refused unless `prior` names one of those rows:
    /// a second capture of the same record is a correction, never a silent
    /// duplicate. A first capture cannot correct a row of another source.
    /// Returns the receipt and the recorded event.
    fn record_captured(
        &self,
        source_ref: &str,
        prior: Option<&str>,
        build: impl FnOnce(&[String]) -> Result<Value>,
    ) -> Result<(Value, Value)> {
        let locked = store::lock(&self.root, true)?;
        let path = database_path(&self.root);
        let mut connection = open(&path, true)?;
        if let StoreState::Uninitialized = inspect(&connection)? {
            initialize(&mut connection)?;
        }
        let transaction = connection.transaction()?;
        let existing = citing(&transaction, source_ref)?;
        match (existing.last(), prior) {
            (None, None) => {}
            (None, Some(prior)) => {
                return Err(contract(format!(
                    "{source_ref} has no captured rows; --prior {prior} must name a row of \
                     the same source"
                )));
            }
            (Some(latest), None) => {
                return Err(contract(format!(
                    "{source_ref} is already captured as {}; record a correction with \
                     --prior {latest}",
                    existing.join(", ")
                )));
            }
            (Some(_), Some(prior)) if existing.iter().any(|id| id == prior) => {}
            (Some(_), Some(prior)) => {
                return Err(contract(format!(
                    "{source_ref} is already captured as {}; a correction's --prior must be \
                     one of those rows, not {prior}",
                    existing.join(", ")
                )));
            }
        }
        let event = build(&existing)?;
        let record = validate_record(&event)?;
        if !insert(&transaction, &record)? {
            return Err(contract(format!(
                "experience {} already exists",
                record.experience_id
            )));
        }
        transaction.commit()?;
        drop(connection);
        drop(locked);

        let receipt = json!({
            "schema_version": SCHEMA_VERSION,
            "experience_id": record.experience_id,
            "record_digest": record.record_digest,
            "direction_digest": record.direction_digest,
            "inserted": true,
            "policy_effect": "none",
        });
        Ok((receipt, event))
    }
}

/// Every stored observation, validated, in experience-ID order. A missing
/// state root, a missing file or an empty store is no observation; nothing is
/// created and nothing is written.
fn load_all(root: &Path) -> Result<Vec<Value>> {
    let checked_root = match store::validate_root(root, false) {
        Ok(root) => root,
        Err(LearningError::MissingState(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let path = database_path(&checked_root);
    match fs::symlink_metadata(&path) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(LearningError::Io {
                action: "inspect experience store",
                path,
                source,
            });
        }
    }
    let locked = store::lock(&checked_root, false)?;
    let connection = open(&path, false)?;
    if let StoreState::Uninitialized = inspect(&connection)? {
        return Ok(Vec::new());
    }
    let payloads = select(
        &connection,
        "SELECT payload FROM experiences ORDER BY experience_id ASC",
        [],
    )?;
    drop(connection);
    drop(locked);
    let mut records = Vec::with_capacity(payloads.len());
    for payload in payloads {
        let record: Value = serde_json::from_str(&payload).map_err(|error| {
            contract(format!(
                "stored experience payload is not valid JSON: {error}"
            ))
        })?;
        validate_record(&record)?;
        records.push(record);
    }
    Ok(records)
}

/// Identifiers of the rows whose `evidence_refs` hold `reference` exactly.
fn citing(transaction: &Transaction<'_>, reference: &str) -> Result<Vec<String>> {
    let mut statement = transaction.prepare(
        "SELECT experience_id, payload FROM experiences \
         WHERE instr(payload, ?1) > 0 ORDER BY recorded_at ASC, experience_id ASC",
    )?;
    let rows = statement.query_map(params![reference], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut ids = Vec::new();
    for row in rows {
        let (id, payload) = row?;
        let value: Value = serde_json::from_str(&payload).map_err(|error| {
            contract(format!(
                "stored experience payload is not valid JSON: {error}"
            ))
        })?;
        let cites = value["evidence_refs"]
            .as_array()
            .is_some_and(|refs| refs.iter().any(|item| item.as_str() == Some(reference)));
        if cites {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn query_result(records: Vec<Value>, truncated: bool) -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "records": records,
        "truncated": truncated,
        "policy_effect": "none",
        "match_basis": "relevant_history_not_comparable_evidence",
    })
}

// ---------------------------------------------------------------- storage ---

struct Record {
    experience_id: String,
    project: String,
    task_family: String,
    recorded_at: String,
    prior_experience_id: Option<String>,
    direction_digest: String,
    record_digest: String,
    payload: String,
}

enum StoreState {
    Ready,
    Uninitialized,
}

fn database_path(root: &Path) -> PathBuf {
    root.join(DB_NAME)
}

/// The store and every rollback-journal companion must be a regular file.
fn reject_symlinks(path: &Path) -> Result<()> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut name = OsString::from(path.as_os_str());
        name.push(suffix);
        let candidate = PathBuf::from(name);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(contract(format!(
                    "experience store must not be a symlink: {}",
                    candidate.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(source) => {
                return Err(LearningError::Io {
                    action: "inspect experience store",
                    path: candidate,
                    source,
                });
            }
        }
    }
    Ok(())
}

fn open(path: &Path, create: bool) -> Result<Connection> {
    reject_symlinks(path)?;
    let readonly_flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    // Inspect an existing file without write access before changing permissions
    // or allowing SQLite recovery to modify an unrelated/future database.
    if create
        && path.try_exists().map_err(|source| LearningError::Io {
            action: "inspect experience store existence",
            path: path.to_path_buf(),
            source,
        })?
    {
        inspect(&Connection::open_with_flags(path, readonly_flags)?)?;
    }
    let mut flags = readonly_flags;
    if create {
        flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    }
    let connection = Connection::open_with_flags(path, flags)?;
    if create {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|source| {
            LearningError::Io {
                action: "set experience store permissions",
                path: path.to_path_buf(),
                source,
            }
        })?;
    }
    Ok(connection)
}

/// Reads the header before any DDL or PRAGMA write. An unknown application or
/// schema version is an error; the file is never repaired, deleted or mutated.
fn inspect(connection: &Connection) -> Result<StoreState> {
    let application: i64 = connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    let user_version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if application == APPLICATION_ID && user_version == SCHEMA_VERSION {
        return Ok(StoreState::Ready);
    }
    if application == 0 && user_version == 0 {
        let objects: i64 =
            connection.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))?;
        if objects == 0 {
            return Ok(StoreState::Uninitialized);
        }
    }
    Err(contract(format!(
        "experience store is not a SCEX schema {SCHEMA_VERSION} database \
         (application_id={application}, user_version={user_version})"
    )))
}

fn initialize(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(DDL)?;
    transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
    transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    transaction.commit()?;
    Ok(())
}

fn insert(transaction: &Transaction<'_>, record: &Record) -> Result<bool> {
    let existing: Option<String> = transaction
        .query_row(
            "SELECT payload FROM experiences WHERE experience_id = ?1",
            params![record.experience_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(payload) = existing {
        if payload == record.payload {
            return Ok(false);
        }
        return Err(contract(format!(
            "experience {} already exists with a different record",
            record.experience_id
        )));
    }
    if let Some(prior) = &record.prior_experience_id {
        let project: Option<String> = transaction
            .query_row(
                "SELECT project FROM experiences WHERE experience_id = ?1",
                params![prior],
                |row| row.get(0),
            )
            .optional()?;
        match project {
            Some(project) if project == record.project => {}
            Some(_) => {
                return Err(contract(format!(
                    "prior experience {prior} belongs to another project"
                )));
            }
            None => return Err(contract(format!("prior experience {prior} does not exist"))),
        }
    }
    transaction.execute(
        "INSERT INTO experiences \
         (experience_id, record_digest, project, task_family, direction_digest, recorded_at, payload) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            record.experience_id,
            record.record_digest,
            record.project,
            record.task_family,
            record.direction_digest,
            record.recorded_at,
            record.payload,
        ],
    )?;
    Ok(true)
}

fn select<P: rusqlite::Params>(
    connection: &Connection,
    sql: &str,
    parameters: P,
) -> Result<Vec<String>> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map(parameters, |row| row.get::<_, String>(0))?;
    let mut payloads = Vec::new();
    for row in rows {
        payloads.push(row?);
    }
    Ok(payloads)
}

// ------------------------------------------------------------- validation ---

/// Reads exactly the declared fields of one object and rejects the rest.
struct Reader {
    path: String,
    map: Map<String, Value>,
}

impl Reader {
    fn new(value: &Value, path: &str) -> Result<Self> {
        let map = value
            .as_object()
            .ok_or_else(|| contract(format!("{path} must be a JSON object")))?;
        Ok(Self {
            path: path.to_owned(),
            map: map.clone(),
        })
    }

    fn take(&mut self, name: &str) -> Result<Value> {
        self.map
            .remove(name)
            .ok_or_else(|| contract(format!("{}.{name} is required", self.path)))
    }

    /// A field older records do not carry.
    fn take_optional(&mut self, name: &str) -> Option<Value> {
        self.map.remove(name)
    }

    fn finish(self) -> Result<()> {
        match self.map.keys().next() {
            Some(name) => Err(contract(format!(
                "{}.{name} is not a known field",
                self.path
            ))),
            None => Ok(()),
        }
    }
}

fn contract(message: impl Into<String>) -> LearningError {
    LearningError::Contract(message.into())
}

fn text(value: &Value, path: &str, max: usize) -> Result<String> {
    let text = value
        .as_str()
        .ok_or_else(|| contract(format!("{path} must be a string")))?;
    if text.is_empty() {
        return Err(contract(format!("{path} must not be empty")));
    }
    if text.len() > max {
        return Err(contract(format!("{path} must not exceed {max} bytes")));
    }
    if text.contains('\0') {
        return Err(contract(format!("{path} must not contain a NUL byte")));
    }
    Ok(text.to_owned())
}

fn optional_text(value: &Value, path: &str, max: usize) -> Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(text(value, path, max)?))
}

fn hex_digest(value: &Value, path: &str) -> Result<()> {
    let text = text(value, path, MAX_SHORT)?;
    let hex = text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !hex {
        return Err(contract(format!(
            "{path} must be a lowercase hex SHA-256 digest"
        )));
    }
    Ok(())
}

/// Unobserved cost stays `null`; it never becomes zero.
fn optional_money(value: &Value, path: &str) -> Result<()> {
    if value.is_null() {
        return Ok(());
    }
    let amount = value
        .as_f64()
        .ok_or_else(|| contract(format!("{path} must be null or a number")))?;
    if !amount.is_finite() || amount < 0.0 {
        return Err(contract(format!(
            "{path} must be a finite non-negative amount"
        )));
    }
    Ok(())
}

fn optional_millis(value: &Value, path: &str) -> Result<()> {
    if value.is_null() || value.as_u64().is_some() {
        return Ok(());
    }
    Err(contract(format!(
        "{path} must be null or a non-negative integer"
    )))
}

fn validate_list(
    value: &Value,
    path: &str,
    min: usize,
    max: usize,
    max_bytes: usize,
) -> Result<()> {
    let items = value
        .as_array()
        .ok_or_else(|| contract(format!("{path} must be an array")))?;
    if items.len() < min || items.len() > max {
        return Err(contract(format!("{path} must hold {min}..={max} entries")));
    }
    for (index, item) in items.iter().enumerate() {
        text(item, &format!("{path}[{index}]"), max_bytes)?;
    }
    Ok(())
}

/// `"unknown"` is a valid identity; an observed value is never replaced by the
/// requested one.
fn validate_actor(value: &Value, path: &str) -> Result<()> {
    let mut reader = Reader::new(value, path)?;
    for name in [
        "role",
        "manufacturer",
        "provider",
        "model_requested",
        "model_observed",
        "effort_requested",
        "effort_observed",
        "harness",
        "harness_version",
    ] {
        text(&reader.take(name)?, &format!("{path}.{name}"), MAX_SHORT)?;
    }
    reader.finish()
}

/// Digest of the whole direction object: requested and observed identities plus
/// setter order all take part, so any difference is a different direction.
fn validate_direction(value: &Value, path: &str) -> Result<String> {
    let mut reader = Reader::new(value, path)?;
    let setters = reader.take("setters")?;
    let executor = reader.take("executor")?;
    let reviewers = reader.take("reviewers")?;
    reader.finish()?;

    let list = setters
        .as_array()
        .ok_or_else(|| contract(format!("{path}.setters must be an array")))?;
    if list.is_empty() {
        return Err(contract(format!("{path}.setters must not be empty")));
    }
    if list.len() > MAX_ACTORS {
        return Err(contract(format!(
            "{path}.setters must not exceed {MAX_ACTORS} actors"
        )));
    }
    for (index, actor) in list.iter().enumerate() {
        validate_actor(actor, &format!("{path}.setters[{index}]"))?;
    }
    validate_actor(&executor, &format!("{path}.executor"))?;
    let list = reviewers
        .as_array()
        .ok_or_else(|| contract(format!("{path}.reviewers must be an array")))?;
    if list.len() > MAX_ACTORS {
        return Err(contract(format!(
            "{path}.reviewers must not exceed {MAX_ACTORS} actors"
        )));
    }
    for (index, actor) in list.iter().enumerate() {
        validate_actor(actor, &format!("{path}.reviewers[{index}]"))?;
    }
    Ok(digest(value)?)
}

fn validate_outcome(value: &Value, path: &str) -> Result<()> {
    let mut reader = Reader::new(value, path)?;
    let status = text(
        &reader.take("status")?,
        &format!("{path}.status"),
        MAX_SHORT,
    )?;
    if !matches!(
        status.as_str(),
        "accepted" | "revised" | "failed" | "abandoned"
    ) {
        return Err(contract(format!(
            "{path}.status must be accepted, revised, failed or abandoned"
        )));
    }
    let cause = text(&reader.take("cause")?, &format!("{path}.cause"), MAX_SHORT)?;
    if !matches!(
        cause.as_str(),
        "worker" | "brief" | "source" | "validator" | "environment" | "unknown"
    ) {
        return Err(contract(format!(
            "{path}.cause must be worker, brief, source, validator, environment or unknown"
        )));
    }
    text(
        &reader.take("summary")?,
        &format!("{path}.summary"),
        MAX_LONG,
    )?;
    reader.finish()
}

/// The harness a Worker receipt observed, copied into the row unchanged:
/// family, release, executable digest and whether that release was first
/// seen on that dispatch.  Optional, so rows recorded before the observed
/// harness existed stay valid.
fn validate_harness_observed(value: &Value, path: &str) -> Result<()> {
    let mut reader = Reader::new(value, path)?;
    let family = text(
        &reader.take("family")?,
        &format!("{path}.family"),
        MAX_SHORT,
    )?;
    if !crate::harness::FAMILIES.contains(&family.as_str()) {
        return Err(contract(format!(
            "{path}.family {family} is not a harness family"
        )));
    }
    text(
        &reader.take("release")?,
        &format!("{path}.release"),
        MAX_SHORT,
    )?;
    hex_digest(&reader.take("sha256")?, &format!("{path}.sha256"))?;
    if !reader.take("first_observation")?.is_boolean() {
        return Err(contract(format!(
            "{path}.first_observation must be a boolean"
        )));
    }
    reader.finish()
}

fn validate_cost(value: &Value, path: &str) -> Result<()> {
    let mut reader = Reader::new(value, path)?;
    optional_money(
        &reader.take("reported_usd")?,
        &format!("{path}.reported_usd"),
    )?;
    optional_money(
        &reader.take("estimated_usd")?,
        &format!("{path}.estimated_usd"),
    )?;
    optional_millis(&reader.take("wall_ms")?, &format!("{path}.wall_ms"))?;
    optional_millis(
        &reader.take("root_review_ms")?,
        &format!("{path}.root_review_ms"),
    )?;
    reader.finish()
}

fn validate_record(event: &Value) -> Result<Record> {
    let payload = canonical_json(event)?;
    if payload.len() > MAX_INPUT_BYTES {
        return Err(contract(format!(
            "experience record exceeds {MAX_INPUT_BYTES} canonical bytes"
        )));
    }

    let mut reader = Reader::new(event, "experience")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(contract(format!(
            "experience.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    let experience_id = text(
        &reader.take("experience_id")?,
        "experience.experience_id",
        MAX_SHORT,
    )?;
    let recorded_at = text(
        &reader.take("recorded_at")?,
        "experience.recorded_at",
        MAX_SHORT,
    )?;
    DateTime::parse_from_rfc3339(&recorded_at).map_err(|error| {
        contract(format!(
            "experience.recorded_at must be an RFC 3339 timestamp: {error}"
        ))
    })?;
    let project = text(&reader.take("project")?, "experience.project", MAX_SHORT)?;
    let task_family = text(
        &reader.take("task_family")?,
        "experience.task_family",
        MAX_SHORT,
    )?;
    hex_digest(
        &reader.take("task_contract_digest")?,
        "experience.task_contract_digest",
    )?;
    hex_digest(&reader.take("brief_digest")?, "experience.brief_digest")?;
    let direction_digest = validate_direction(&reader.take("direction")?, "experience.direction")?;
    let prior_experience_id = optional_text(
        &reader.take("prior_experience_id")?,
        "experience.prior_experience_id",
        MAX_SHORT,
    )?;
    if prior_experience_id.as_deref() == Some(experience_id.as_str()) {
        return Err(contract(
            "experience.prior_experience_id must not equal experience_id".to_owned(),
        ));
    }
    text(
        &reader.take("intervention")?,
        "experience.intervention",
        MAX_LONG,
    )?;
    optional_text(
        &reader.take("prediction")?,
        "experience.prediction",
        MAX_LONG,
    )?;
    validate_outcome(&reader.take("outcome")?, "experience.outcome")?;
    validate_cost(&reader.take("cost")?, "experience.cost")?;
    validate_list(
        &reader.take("evidence_refs")?,
        "experience.evidence_refs",
        1,
        32,
        MAX_LONG,
    )?;
    validate_list(&reader.take("tags")?, "experience.tags", 0, 16, MAX_SHORT)?;
    if let Some(observed) = reader.take_optional("harness_observed") {
        validate_harness_observed(&observed, "experience.harness_observed")?;
    }
    reader.finish()?;

    Ok(Record {
        experience_id,
        project,
        task_family,
        recorded_at,
        prior_experience_id,
        direction_digest,
        record_digest: digest(event)?,
        payload,
    })
}

struct QueryRequest {
    project: String,
    task_family: String,
    direction_digest: Option<String>,
    limit: u64,
}

fn validate_query(query: &Value) -> Result<QueryRequest> {
    let mut reader = Reader::new(query, "query")?;
    let project = text(&reader.take("project")?, "query.project", MAX_SHORT)?;
    let task_family = text(&reader.take("task_family")?, "query.task_family", MAX_SHORT)?;
    let direction = reader.take("direction")?;
    let limit = reader.take("limit")?;
    reader.finish()?;

    let direction_digest = if direction.is_null() {
        None
    } else {
        Some(validate_direction(&direction, "query.direction")?)
    };
    let limit = limit
        .as_u64()
        .filter(|value| (1..=100).contains(value))
        .ok_or_else(|| contract("query.limit must be an integer in 1..=100".to_owned()))?;

    Ok(QueryRequest {
        project,
        task_family,
        direction_digest,
        limit,
    })
}

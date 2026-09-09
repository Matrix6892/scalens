use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    ExecutionState, NativeLocator, PreservationState, ProjectRef, RawHistoryHandle, SessionRecord,
    StableSessionId, TokenUsage,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionClosureReceipt {
    pub session_id: StableSessionId,
    pub goal: String,
    pub outcome: String,
    pub accepted_decisions: Vec<String>,
    pub unresolved_work: Vec<String>,
    pub artifacts: Vec<String>,
    pub dependencies: Vec<String>,
    pub next_safe_action: String,
    pub reviewed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub session: SessionRecord,
    /// The query matched unreviewed provider bytes; this is not accepted memory.
    pub provider_history: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotBinding {
    pub digest: String,
    pub size_bytes: u64,
}

pub struct Registry {
    connection: Connection,
    path: PathBuf,
}

impl Registry {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("create registry directory")?;
        }
        let connection = Connection::open(path).context("open registry")?;
        connection
            .execute_batch(
                "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS sessions (
               id TEXT PRIMARY KEY,
               provider TEXT NOT NULL,
               native_id TEXT NOT NULL,
               project_namespace TEXT NOT NULL,
               project_root TEXT NOT NULL,
               title TEXT,
               workstream TEXT,
               run TEXT,
               parent TEXT,
               execution TEXT NOT NULL,
               preservation TEXT NOT NULL,
               model TEXT,
               input_tokens INTEGER,
               cached_input_tokens INTEGER,
               output_tokens INTEGER,
               reasoning_tokens INTEGER,
               raw_kind TEXT NOT NULL,
               raw_value TEXT NOT NULL,
               attention TEXT,
               archived INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS closures (
               session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
               goal TEXT NOT NULL,
               outcome TEXT NOT NULL,
               accepted_decisions TEXT NOT NULL,
               unresolved_work TEXT NOT NULL,
               artifacts TEXT NOT NULL,
               dependencies TEXT NOT NULL,
               next_safe_action TEXT NOT NULL,
               reviewed INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS operations (
               name TEXT PRIMARY KEY,
               completed INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS session_snapshots (
               session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
               digest TEXT NOT NULL,
               size_bytes INTEGER NOT NULL
             );
             CREATE VIRTUAL TABLE IF NOT EXISTS session_search
               USING fts5(session_id UNINDEXED, document);",
            )
            .context("initialize registry schema")?;
        Ok(Self {
            connection,
            path: path.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn import(&mut self, records: &[SessionRecord]) -> Result<()> {
        let transaction = self.connection.transaction().context("start import")?;
        for record in records {
            let (raw_kind, raw_value) = match &record.raw_history {
                RawHistoryHandle::OnDisk(path) => ("provider", path.to_string_lossy().into_owned()),
                RawHistoryHandle::Snapshot(digest) => ("snapshot", digest.clone()),
            };
            let usage = record.usage.unwrap_or_default();
            let (input_tokens, input_overflow) = sql_token_count(usage.input_tokens);
            let (cached_input_tokens, cached_overflow) = sql_token_count(usage.cached_input_tokens);
            let (output_tokens, output_overflow) = sql_token_count(usage.output_tokens);
            let (reasoning_tokens, reasoning_overflow) = sql_token_count(usage.reasoning_tokens);
            let token_overflow =
                input_overflow || cached_overflow || output_overflow || reasoning_overflow;
            let attention = match (&record.attention, token_overflow) {
                (Some(existing), true) => Some(format!(
                    "{existing}; token count exceeds local storage range"
                )),
                (None, true) => Some("token count exceeds local storage range".to_owned()),
                (existing, false) => existing.clone(),
            };
            transaction.execute(
                "INSERT INTO sessions (
                   id, provider, native_id, project_namespace, project_root, title,
                   workstream, run, parent, execution, preservation, model,
                   input_tokens, cached_input_tokens, output_tokens, reasoning_tokens,
                   raw_kind, raw_value, attention
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
                 ON CONFLICT(id) DO UPDATE SET
                   provider=excluded.provider, native_id=excluded.native_id,
                   project_namespace=excluded.project_namespace, project_root=excluded.project_root,
                   title=excluded.title, workstream=excluded.workstream, run=excluded.run,
                   parent=excluded.parent, execution=excluded.execution,
                   preservation=CASE
                     WHEN EXISTS (SELECT 1 FROM session_snapshots x WHERE x.session_id=excluded.id)
                     THEN 'snapshotted' ELSE excluded.preservation END,
                   model=excluded.model,
                   input_tokens=excluded.input_tokens, cached_input_tokens=excluded.cached_input_tokens,
                   output_tokens=excluded.output_tokens, reasoning_tokens=excluded.reasoning_tokens,
                   raw_kind=excluded.raw_kind, raw_value=excluded.raw_value,
                   attention=excluded.attention",
                params![
                    record.stable_id.as_str(), record.locator.provider(), record.locator.native_id(),
                    record.project.namespace(), record.project.canonical_root(), record.title,
                    record.workstream, record.run, record.parent.as_ref().map(StableSessionId::as_str),
                    execution_string(record.execution), preservation_string(record.preservation),
                    record.model, input_tokens, cached_input_tokens, output_tokens,
                    reasoning_tokens, raw_kind, raw_value, attention,
                ],
            )?;
            rebuild_search(&transaction, record.stable_id.as_str())?;
        }
        transaction.commit().context("commit import")
    }

    pub fn list(&self) -> Result<Vec<SessionRecord>> {
        self.list_where(false)
    }

    pub fn list_archived(&self) -> Result<Vec<SessionRecord>> {
        self.list_where(true)
    }

    fn list_where(&self, archived: bool) -> Result<Vec<SessionRecord>> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT {SESSION_COLUMNS} FROM sessions WHERE archived=?1 ORDER BY id"
        ))?;
        let rows = statement.query_map([archived as i64], row_to_record)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .context("read sessions")
    }

    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
        self.search_where(query, false)
    }

    pub fn search_archived(&self, query: &str) -> Result<Vec<SearchHit>> {
        self.search_where(query, true)
    }

    /// Explicit, bounded raw-history search. No transcript bytes enter SQLite
    /// or a Closure. Call off the UI thread; warnings expose incomplete coverage.
    pub fn search_with_history(&self, query: &str, archived: bool) -> Result<SearchResults> {
        let mut hits = self.search_where(query, archived)?;
        let mut warnings = Vec::new();
        if query.trim().is_empty() {
            return Ok(SearchResults { hits, warnings });
        }
        let mut remaining = crate::history::SEARCH_LIMIT;
        for session in self.list_where(archived)? {
            let RawHistoryHandle::OnDisk(path) = &session.raw_history else {
                continue;
            };
            if session.project.canonical_root().is_empty() {
                continue;
            }
            if remaining == 0 {
                warnings.push("Raw history search stopped at its 64 MiB budget; some sessions were not searched".into());
                break;
            }
            let allowance = remaining.min(crate::history::FILE_LIMIT);
            match crate::history::search(path, session.locator.provider(), query, allowance) {
                Ok(scan) => {
                    remaining = remaining.saturating_sub(scan.bytes);
                    if scan.truncated {
                        warnings.push(format!(
                            "Raw history is partial (8 MiB per session limit): {}",
                            path.display()
                        ));
                    }
                    if scan.matched {
                        if let Some(hit) = hits
                            .iter_mut()
                            .find(|hit| hit.session.stable_id == session.stable_id)
                        {
                            hit.provider_history = true;
                        } else {
                            hits.push(SearchHit {
                                session,
                                provider_history: true,
                            });
                        }
                    }
                }
                Err(error) => {
                    // A decoder may fail after consuming the full allowance.
                    // Failed sources cannot bypass the cumulative query budget.
                    remaining = remaining.saturating_sub(allowance);
                    warnings.push(format!(
                        "Could not search source {}: {error}",
                        path.display()
                    ));
                }
            }
        }
        Ok(SearchResults { hits, warnings })
    }

    fn search_where(&self, query: &str, archived: bool) -> Result<Vec<SearchHit>> {
        if query.trim().is_empty() {
            return Ok(self
                .list_where(archived)?
                .into_iter()
                .map(|session| SearchHit {
                    session,
                    provider_history: false,
                })
                .collect());
        }
        let query = fts_query(query);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut statement = self.connection.prepare(&format!(
            "SELECT {SESSION_COLUMNS_PREFIXED} FROM session_search f
             JOIN sessions s ON s.id=f.session_id
             WHERE session_search MATCH ?1 AND s.archived=?2 ORDER BY rank"
        ))?;
        let rows = statement.query_map(params![query, archived as i64], |row| {
            row_to_record(row).map(|session| SearchHit {
                session,
                provider_history: false,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .context("search sessions")
    }

    pub fn save_closure(&mut self, receipt: &SessionClosureReceipt) -> Result<()> {
        if !receipt.reviewed {
            bail!("closure receipt must be reviewed before it becomes project memory")
        }
        if receipt.goal.trim().is_empty() {
            bail!("closure goal must not be blank")
        }
        if receipt.outcome.trim().is_empty() {
            bail!("closure outcome must not be blank")
        }
        if receipt.next_safe_action.trim().is_empty() {
            bail!("closure next safe action must not be blank")
        }
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO closures (
               session_id, goal, outcome, accepted_decisions, unresolved_work,
               artifacts, dependencies, next_safe_action, reviewed
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,1)
             ON CONFLICT(session_id) DO UPDATE SET goal=excluded.goal, outcome=excluded.outcome,
               accepted_decisions=excluded.accepted_decisions,
               unresolved_work=excluded.unresolved_work, artifacts=excluded.artifacts,
               dependencies=excluded.dependencies, next_safe_action=excluded.next_safe_action,
               reviewed=1",
            params![
                receipt.session_id.as_str(),
                receipt.goal,
                receipt.outcome,
                serde_json::to_string(&receipt.accepted_decisions)?,
                serde_json::to_string(&receipt.unresolved_work)?,
                serde_json::to_string(&receipt.artifacts)?,
                serde_json::to_string(&receipt.dependencies)?,
                receipt.next_safe_action,
            ],
        )?;
        rebuild_search(&transaction, receipt.session_id.as_str())?;
        transaction.commit().context("save closure")
    }

    pub fn load_closure(
        &self,
        session_id: &StableSessionId,
    ) -> Result<Option<SessionClosureReceipt>> {
        let stored = self
            .connection
            .query_row(
                "SELECT goal,outcome,accepted_decisions,unresolved_work,artifacts,
                        dependencies,next_safe_action,reviewed
                 FROM closures WHERE session_id=?1",
                [session_id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()
            .context("read closure")?;
        let Some((goal, outcome, decisions, unresolved, artifacts, dependencies, next, reviewed)) =
            stored
        else {
            return Ok(None);
        };
        Ok(Some(SessionClosureReceipt {
            session_id: session_id.clone(),
            goal,
            outcome,
            accepted_decisions: serde_json::from_str(&decisions)
                .context("parse accepted decisions")?,
            unresolved_work: serde_json::from_str(&unresolved).context("parse unresolved work")?,
            artifacts: serde_json::from_str(&artifacts).context("parse artifacts")?,
            dependencies: serde_json::from_str(&dependencies).context("parse dependencies")?,
            next_safe_action: next,
            reviewed: reviewed != 0,
        }))
    }

    pub fn archive_with_snapshot(
        &mut self,
        session_id: &StableSessionId,
        digest: &str,
        size_bytes: u64,
    ) -> Result<()> {
        let size_bytes = i64::try_from(size_bytes).context("snapshot exceeds SQLite INTEGER")?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO session_snapshots(session_id,digest,size_bytes) VALUES (?1,?2,?3)
             ON CONFLICT(session_id) DO UPDATE SET digest=excluded.digest,size_bytes=excluded.size_bytes",
            params![session_id.as_str(), digest, size_bytes],
        )?;
        let changed = transaction.execute(
            "UPDATE sessions SET archived=1,preservation='snapshotted' WHERE id=?1",
            [session_id.as_str()],
        )?;
        if changed == 0 {
            bail!("session not found")
        }
        transaction.commit().context("archive with snapshot")
    }

    pub fn unarchive(&self, session_id: &StableSessionId) -> Result<()> {
        self.set_archived(session_id, false)
    }

    pub fn snapshot_binding(
        &self,
        session_id: &StableSessionId,
    ) -> Result<Option<SnapshotBinding>> {
        self.connection
            .query_row(
                "SELECT digest,size_bytes FROM session_snapshots WHERE session_id=?1",
                [session_id.as_str()],
                |row| {
                    let size_bytes: i64 = row.get(1)?;
                    Ok(SnapshotBinding {
                        digest: row.get(0)?,
                        size_bytes: u64::try_from(size_bytes).unwrap_or_default(),
                    })
                },
            )
            .optional()
            .context("read snapshot binding")
    }

    pub fn remove_snapshot_binding(&mut self, session_id: &StableSessionId) -> Result<()> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "DELETE FROM session_snapshots WHERE session_id=?1",
            [session_id.as_str()],
        )?;
        transaction.execute(
            "UPDATE sessions SET preservation='provider_only' WHERE id=?1 AND archived=0",
            [session_id.as_str()],
        )?;
        transaction.commit().context("remove snapshot binding")
    }

    fn set_archived(&self, session_id: &StableSessionId, archived: bool) -> Result<()> {
        let changed = self.connection.execute(
            "UPDATE sessions SET archived=?1 WHERE id=?2",
            params![archived as i64, session_id.as_str()],
        )?;
        if changed == 0 {
            bail!("session not found")
        }
        Ok(())
    }

    pub fn start_operation(&self, name: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO operations(name,completed) VALUES (?1,0)
             ON CONFLICT(name) DO UPDATE SET completed=0",
            [name],
        )?;
        Ok(())
    }

    pub fn complete_operation(&self, name: &str) -> Result<()> {
        self.connection
            .execute("UPDATE operations SET completed=1 WHERE name=?1", [name])?;
        Ok(())
    }

    pub fn pending_operations(&self) -> Result<Vec<String>> {
        let mut statement = self
            .connection
            .prepare("SELECT name FROM operations WHERE completed=0 ORDER BY name")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .context("read pending operations")
    }
}

const SESSION_COLUMNS: &str = "id,provider,native_id,project_namespace,project_root,title,
workstream,run,parent,execution,preservation,model,input_tokens,cached_input_tokens,
output_tokens,reasoning_tokens,raw_kind,raw_value,attention";
const SESSION_COLUMNS_PREFIXED: &str =
    "s.id,s.provider,s.native_id,s.project_namespace,s.project_root,s.title,
s.workstream,s.run,s.parent,s.execution,s.preservation,s.model,s.input_tokens,s.cached_input_tokens,
s.output_tokens,s.reasoning_tokens,s.raw_kind,s.raw_value,s.attention";

fn rebuild_search(connection: &Connection, session_id: &str) -> rusqlite::Result<()> {
    let document: Option<String> = connection
        .query_row(
            "SELECT concat_ws(' ',s.title,s.provider,s.native_id,s.project_namespace,s.project_root,
                    s.workstream,s.run,s.parent,s.execution,s.model,c.goal,c.outcome,c.accepted_decisions,c.unresolved_work,
                    c.artifacts,c.dependencies,c.next_safe_action)
             FROM sessions s LEFT JOIN closures c ON c.session_id=s.id WHERE s.id=?1",
            [session_id],
            |row| row.get(0),
        )
        .optional()?;
    connection.execute(
        "DELETE FROM session_search WHERE session_id=?1",
        [session_id],
    )?;
    if let Some(document) = document {
        connection.execute(
            "INSERT INTO session_search(session_id,document) VALUES (?1,?2)",
            params![session_id, document],
        )?;
    }
    Ok(())
}

fn row_to_record(row: &Row<'_>) -> rusqlite::Result<SessionRecord> {
    let id: String = row.get(0)?;
    let provider: String = row.get(1)?;
    let native_id: String = row.get(2)?;
    let project_namespace: String = row.get(3)?;
    let project_root: String = row.get(4)?;
    let parent: Option<String> = row.get(8)?;
    let input_tokens = token_count_from_sql(row.get::<_, Option<i64>>(12)?);
    let cached_input_tokens = token_count_from_sql(row.get::<_, Option<i64>>(13)?);
    let output_tokens = token_count_from_sql(row.get::<_, Option<i64>>(14)?);
    let reasoning_tokens = token_count_from_sql(row.get::<_, Option<i64>>(15)?);
    let raw_kind: String = row.get(16)?;
    let raw_value: String = row.get(17)?;
    let usage = if input_tokens.is_none()
        && cached_input_tokens.is_none()
        && output_tokens.is_none()
        && reasoning_tokens.is_none()
    {
        None
    } else {
        Some(TokenUsage {
            input_tokens,
            cached_input_tokens,
            output_tokens,
            reasoning_tokens,
        })
    };
    Ok(SessionRecord {
        stable_id: StableSessionId(id),
        locator: NativeLocator::new(provider, native_id),
        project: ProjectRef::new(project_namespace, project_root),
        title: row.get(5)?,
        workstream: row.get(6)?,
        run: row.get(7)?,
        parent: parent.map(StableSessionId),
        execution: execution_from_string(&row.get::<_, String>(9)?),
        preservation: preservation_from_string(&row.get::<_, String>(10)?),
        model: row.get(11)?,
        usage,
        raw_history: if raw_kind == "snapshot" {
            RawHistoryHandle::Snapshot(raw_value)
        } else {
            RawHistoryHandle::OnDisk(PathBuf::from(raw_value))
        },
        attention: row.get(18)?,
    })
}

fn fts_query(query: &str) -> String {
    query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{}\"*", term.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn sql_token_count(value: Option<u64>) -> (Option<i64>, bool) {
    match value {
        Some(value) => match i64::try_from(value) {
            Ok(value) => (Some(value), false),
            Err(_) => (None, true),
        },
        None => (None, false),
    }
}

fn token_count_from_sql(value: Option<i64>) -> Option<u64> {
    value.and_then(|value| u64::try_from(value).ok())
}

fn execution_string(state: ExecutionState) -> &'static str {
    match state {
        ExecutionState::Running => "running",
        ExecutionState::Interrupted => "interrupted",
        ExecutionState::Completed => "completed",
        ExecutionState::Unknown => "unknown",
    }
}

fn execution_from_string(value: &str) -> ExecutionState {
    match value {
        "running" => ExecutionState::Running,
        "interrupted" => ExecutionState::Interrupted,
        "completed" => ExecutionState::Completed,
        _ => ExecutionState::Unknown,
    }
}

fn preservation_string(state: PreservationState) -> &'static str {
    match state {
        PreservationState::ProviderOnly => "provider_only",
        PreservationState::Snapshotted => "snapshotted",
        PreservationState::RegistryArchived => "registry_archived",
        PreservationState::Unknown => "unknown",
    }
}

fn preservation_from_string(value: &str) -> PreservationState {
    match value {
        "provider_only" => PreservationState::ProviderOnly,
        "snapshotted" => PreservationState::Snapshotted,
        "registry_archived" => PreservationState::RegistryArchived,
        _ => PreservationState::Unknown,
    }
}

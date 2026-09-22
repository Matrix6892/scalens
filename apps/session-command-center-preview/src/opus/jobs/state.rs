//! The frozen durable job state machine: `scalens.durable-job-state.v1`.
//!
//! Every durable state change of a job goes through [`Record::apply`], and every
//! persisted job observation goes through [`Record::read`]. Both live here so no
//! caller can write a status string on its own: the stored value is private, and
//! the only way to move a job is an event the contract allows.
//!
//! Wire compatibility is part of the contract. Schema 1, the state strings
//! `queued`, `running`, `completed`, `failed` and `interrupted`, the existing
//! timestamp format and every field of an existing record stay exactly as they
//! are. A historic record written before a later optional field was added is
//! still a valid record, and extra metadata this reader does not know is
//! preserved instead of being dropped.
//!
//! Completed means the bridge delivered a result, not that Root accepted it.

use super::{now, read};
use crate::opus::error::BridgeError;
use serde_json::{Map, Value, json};
use std::path::Path;

type Result<T> = std::result::Result<T, BridgeError>;

/// The one record schema this owner writes and reads.
const SCHEMA: u64 = 1;

/// What an interrupted record says. The exact sentence is part of the wire
/// contract of a record whose worker was lost.
const OWNER_LOST: &str =
    "Worker exited without a terminal receipt. Execution is not automatically repeated.";

/// The durable states of one job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Queued,
    Running,
    Completed,
    Failed,
    Interrupted,
}

impl Status {
    /// Read a stored status. An unknown string is not a state.
    pub(super) fn parse(value: &Value) -> Option<Self> {
        match value.as_str()? {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "interrupted" => Some(Self::Interrupted),
            _ => None,
        }
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }

    /// A job that no longer owns a worker.
    pub(super) fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Interrupted)
    }

    /// A terminal job that carries a failure for Root to review.
    pub(super) fn failure(self) -> bool {
        matches!(self, Self::Failed | Self::Interrupted)
    }
}

/// The state changes the contract allows, and the only writers of `status`.
pub(super) enum Event {
    /// A worker claimed the job under the worker lease it already holds.
    Claimed { worker_pid: u32 },
    /// The worker could not be launched. This happens before any provider call,
    /// so the refusal is durable and no cost was observed.
    LaunchFailed(Value),
    /// The worker returned the delegation result object.
    Completed(Map<String, Value>),
    /// The worker failed or panicked after it was launched. The recorded error
    /// keeps whatever usage the attempt already observed.
    Failed(Value),
    /// Capturing the worker lease proved the job has no owner any more. Silence
    /// on the heartbeat alone never proves this.
    OwnerLost,
}

impl Event {
    /// The state this event leads to, or `None` when the contract forbids it
    /// from this state. Every terminal rewind and every repeat of an already
    /// executed transition lands here.
    fn target(&self, from: Status) -> Option<Status> {
        Some(match (from, self) {
            (Status::Queued, Self::Claimed { .. }) => Status::Running,
            (Status::Queued, Self::LaunchFailed(_)) => Status::Failed,
            (Status::Running, Self::Completed(_)) => Status::Completed,
            (Status::Running, Self::Failed(_)) => Status::Failed,
            (Status::Running, Self::OwnerLost) => Status::Interrupted,
            _ => return None,
        })
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Claimed { .. } => "be claimed by a worker",
            Self::LaunchFailed(_) => "record a worker launch failure",
            Self::Completed(_) => "record a delegation result",
            Self::Failed(_) => "record a worker failure",
            Self::OwnerLost => "be interrupted",
        }
    }
}

/// One durable job record as it is stored, with its state already validated.
///
/// The stored value stays private: reading it is free, but the status can only
/// move through [`Record::apply`].
pub(super) struct Record {
    id: String,
    status: Status,
    value: Value,
}

/// A record that exists but cannot be read as this contract.
///
/// The exact local file is named, and the record itself is left alone: nothing
/// here deletes, repairs, adopts or retries it, and the caller that hit it keeps
/// refusing the work it was asked to admit.
fn invalid(path: &Path, problem: &str) -> BridgeError {
    BridgeError::with_detail_values(
        "job_record_invalid",
        format!("{} {problem}.", path.display()),
        "Inspect this exact durable record. The bridge never repairs, rewrites or retries one.",
        [("record", json!(path.display().to_string()))],
    )
}

impl Record {
    /// Создание нового запроса: no record yet, so the job starts queued with a
    /// durable identity before anything is launched.
    pub(super) fn queued(id: &str, fields: Map<String, Value>) -> Self {
        let mut value = Value::Object(fields);
        let map = value.as_object_mut().expect("record object");
        map.extend(
            json!({
                "schema": SCHEMA,
                "job_id": id,
                "status": Status::Queued.as_str(),
                "created_at": now(),
            })
            .as_object()
            .expect("identity object")
            .clone(),
        );
        Self {
            id: id.to_owned(),
            status: Status::Queued,
            value,
        }
    }

    /// Read the record of `id`, refusing anything this contract cannot read.
    ///
    /// Refused: a shape that is not a job object, an unknown schema, a record
    /// that carries another job identity than the one asked for, an unknown
    /// state string, and a completed record without its result object. A refusal
    /// never mutates the file and never panics.
    pub(super) fn read(path: &Path, id: &str) -> Result<Self> {
        let value = read(path)?;
        let Some(object) = value.as_object() else {
            return Err(invalid(path, "is not a durable job object"));
        };
        if object.get("schema") != Some(&json!(SCHEMA)) {
            return Err(invalid(
                path,
                "does not declare durable job schema 1, so its meaning is unknown",
            ));
        }
        if object.get("job_id").and_then(Value::as_str) != Some(id) {
            return Err(invalid(
                path,
                &format!("records another job identity than the requested {id}"),
            ));
        }
        let Some(status) = object.get("status").and_then(Status::parse) else {
            return Err(invalid(path, "carries an unknown job state"));
        };
        // A completed record without its result object would publish a delivery
        // that does not exist. It is refused, not repaired and not reclassified.
        if status == Status::Completed && !object.get("result").is_some_and(Value::is_object) {
            return Err(invalid(path, "is completed without a result object"));
        }
        Ok(Self {
            id: id.to_owned(),
            status,
            value,
        })
    }

    pub(super) fn status(&self) -> Status {
        self.status
    }

    /// The stored record, for reading and for persisting it unchanged.
    pub(super) fn value(&self) -> &Value {
        &self.value
    }

    /// Apply one contract event, or refuse it without touching the record.
    ///
    /// Only the fields the event itself carries are written. Everything else the
    /// record already holds, including metadata this reader does not know, stays
    /// exactly as it was.
    pub(super) fn apply(&mut self, event: Event) -> Result<()> {
        let Some(target) = event.target(self.status) else {
            return Err(BridgeError::with_detail_values(
                "job_transition_refused",
                format!(
                    "Job {} is {} and cannot {}.",
                    self.id,
                    self.status.as_str(),
                    event.name()
                ),
                "Retrieve the durable job instead. A terminal job is never rewound and its execution is never repeated.",
                [
                    ("job_id", json!(self.id)),
                    ("status", json!(self.status.as_str())),
                ],
            ));
        };
        let map = self.value.as_object_mut().expect("validated record object");
        match event {
            Event::Claimed { worker_pid } => {
                map.insert("started_at".into(), json!(now()));
                map.insert("worker_pid".into(), json!(worker_pid));
            }
            // A launch failure happens before the external call, so it records
            // no finish time and no observed cost: unobserved is not zero.
            Event::LaunchFailed(error) => {
                map.insert("error".into(), error);
            }
            Event::Completed(result) => {
                map.insert("finished_at".into(), json!(now()));
                map.insert("result".into(), Value::Object(result));
            }
            // A failure after the external call keeps the error exactly as the
            // attempt reported it, including the usage it already observed.
            Event::Failed(error) => {
                map.insert("finished_at".into(), json!(now()));
                map.insert("error".into(), error);
            }
            // The worker is gone, not finished: there is no finish time to
            // claim, and the work is not dispatched again.
            Event::OwnerLost => {
                map.insert("error".into(), json!(OWNER_LOST));
            }
        }
        map.insert("status".into(), json!(target.as_str()));
        self.status = target;
        Ok(())
    }

    /// Store Root's review of this job's failure.
    ///
    /// The failure review is its own lifecycle beside the job: it records
    /// attribution and prevention evidence and never moves the job's state.
    pub(super) fn set_review(&mut self, review: Value) {
        self.value
            .as_object_mut()
            .expect("validated record object")
            .insert("review".into(), review);
    }

    /// The record as a caller outside the bridge may see it: everything the
    /// record holds except the submitted arguments.
    pub(super) fn into_public(mut self) -> Value {
        self.value
            .as_object_mut()
            .expect("validated record object")
            .remove("arguments");
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "11111111-1111-4111-8111-111111111111";

    const STATES: [&str; 5] = ["queued", "running", "completed", "failed", "interrupted"];
    const EVENTS: [&str; 5] = [
        "claimed",
        "launch_failed",
        "completed",
        "failed",
        "owner_lost",
    ];

    /// The transition table of `scalens.durable-job-state.v1`, written out as
    /// the contract states it. Every pair that is not listed here is refused,
    /// including every rewind of a terminal job.
    const ALLOWED: [(&str, &str, &str); 5] = [
        ("queued", "claimed", "running"),
        ("queued", "launch_failed", "failed"),
        ("running", "completed", "completed"),
        ("running", "failed", "failed"),
        ("running", "owner_lost", "interrupted"),
    ];

    fn fixture(status: &str) -> Record {
        let value = json!({
            "schema": SCHEMA,
            "job_id": JOB,
            "status": status,
            "created_at": "2026-09-09T10:00:00Z",
            "arguments": {"task": "fixture"},
        });
        Record {
            id: JOB.to_owned(),
            status: Status::parse(&value["status"]).expect("fixture status"),
            value,
        }
    }

    fn event(label: &str) -> Event {
        match label {
            "claimed" => Event::Claimed { worker_pid: 4242 },
            "launch_failed" => Event::LaunchFailed(json!("worker launch failed")),
            "completed" => Event::Completed(Map::from_iter([("ok".to_owned(), json!(true))])),
            "failed" => Event::Failed(json!({"code": "claude_request_failed"})),
            "owner_lost" => Event::OwnerLost,
            other => panic!("unknown event {other}"),
        }
    }

    #[test]
    fn metadata_cannot_replace_new_job_identity_or_state() {
        let record = Record::queued(
            "authoritative-job",
            json!({"schema": 99, "job_id": "foreign", "status": "completed", "created_at": "foreign", "custom": "retained"})
                .as_object().unwrap().clone(),
        );
        assert_eq!(record.value()["job_id"], "authoritative-job");
        assert_eq!(record.value()["schema"], 1);
        assert_eq!(record.value()["status"], "queued");
        assert_ne!(record.value()["created_at"], "foreign");
        assert_eq!(record.value()["custom"], "retained");
    }

    #[test]
    fn only_the_contract_transitions_move_a_job() {
        for from in STATES {
            for label in EVENTS {
                let expected = ALLOWED
                    .iter()
                    .find(|(state, event, _)| *state == from && *event == label)
                    .map(|(_, _, target)| *target);
                let mut record = fixture(from);
                let before = record.value().clone();
                let result = record.apply(event(label));
                match expected {
                    Some(target) => {
                        result.unwrap_or_else(|error| panic!("{from} + {label}: {error}"));
                        assert_eq!(record.status().as_str(), target, "{from} + {label}");
                        assert_eq!(record.value()["status"], json!(target), "{from} + {label}");
                    }
                    None => {
                        let error = result.expect_err(&format!("{from} + {label} must be refused"));
                        assert_eq!(error.code, "job_transition_refused", "{from} + {label}");
                        assert_eq!(
                            record.status().as_str(),
                            from,
                            "a refused event moved {from} + {label}"
                        );
                        assert_eq!(
                            record.value(),
                            &before,
                            "a refused event wrote to the record: {from} + {label}"
                        );
                    }
                }
            }
        }
    }

    /// Each event writes exactly the evidence it carries. A launch failure
    /// happens before the external call and a lost owner never finished, so
    /// neither claims a finish time.
    #[test]
    fn each_event_records_its_own_evidence() {
        let mut claimed = fixture("queued");
        claimed.apply(event("claimed")).expect("claim");
        assert_eq!(claimed.value()["worker_pid"], json!(4242));
        assert!(claimed.value()["started_at"].is_string());
        assert!(claimed.value().get("finished_at").is_none());

        let mut launch_failed = fixture("queued");
        launch_failed.apply(event("launch_failed")).expect("launch");
        assert_eq!(
            launch_failed.value()["error"],
            json!("worker launch failed")
        );
        assert!(launch_failed.value().get("finished_at").is_none());

        let mut completed = fixture("running");
        completed.apply(event("completed")).expect("completed");
        assert_eq!(completed.value()["result"], json!({"ok": true}));
        assert!(completed.value()["finished_at"].is_string());

        let mut failed = fixture("running");
        failed.apply(event("failed")).expect("failed");
        assert_eq!(
            failed.value()["error"],
            json!({"code": "claude_request_failed"})
        );
        assert!(failed.value()["finished_at"].is_string());

        let mut interrupted = fixture("running");
        interrupted.apply(event("owner_lost")).expect("owner lost");
        assert_eq!(interrupted.value()["error"], json!(OWNER_LOST));
        assert!(
            interrupted.value().get("finished_at").is_none(),
            "a lost worker reported a finish time"
        );
        // The submitted work and every other field survive every transition.
        assert_eq!(interrupted.value()["arguments"], json!({"task": "fixture"}));
    }
}

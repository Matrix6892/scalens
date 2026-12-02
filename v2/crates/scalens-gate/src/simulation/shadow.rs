mod telemetry;

use super::{Sandbox, equal, require};
use crate::{Result, at, digest, fixtures, set_field};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, io::ErrorKind};

#[derive(Default)]
pub(super) struct Shadow {
    attempts: BTreeMap<String, Value>,
    inbox: BTreeMap<String, (String, bool)>,
    ledger: Vec<Value>,
    stage: usize,
    coordinator: bool,
}

impl Shadow {
    #[allow(
        clippy::too_many_lines,
        reason = "each attempt verb maps to one shadow transition"
    )]
    pub(super) fn attempt(&mut self, s: &Sandbox, op: u64, id: &str, step: u64) -> Result<()> {
        match op {
            0 => {
                let code = if self.attempts.contains_key(id) { 2 } else { 0 };
                let row = s.start(id, code)?;
                if code == 0 {
                    self.attempts
                        .insert(id.into(), telemetry::started(id, &row));
                }
            }
            1 => {
                let entry = self
                    .attempts
                    .get_mut(id)
                    .filter(|row| at(row, "/status") != "completed");
                let response = s.state(
                    "attempt",
                    "recover",
                    &["--attempt-id", id],
                    if entry.is_some() { 0 } else { 2 },
                )?;
                if let Some(row) = entry {
                    equal(
                        at(&response, "/auto_redispatch"),
                        &json!(false),
                        "auto_redispatch",
                    )?;
                    set_field(row, "status", json!("ambiguous"));
                    set_field(row, "outcome", json!("pending_reconciliation"));
                }
            }
            2 => {
                let entry = self
                    .attempts
                    .get_mut(id)
                    .filter(|row| at(row, "/status") != "completed");
                if let Some(row) = entry {
                    self.ledger.push(telemetry::finish(s, id, step, row)?);
                } else {
                    s.finish(id, false, 2)?;
                }
            }
            _ => {
                let entry = self.attempts.get(id);
                let row = s.state(
                    "attempt",
                    "status",
                    &["--attempt-id", id],
                    if entry.is_some() { 0 } else { 2 },
                )?;
                if let Some(expected) = entry {
                    equal(&row, expected, "attempt.status")?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn inbox(&mut self, s: &Sandbox, op: u64, id: &str, project: &str) -> Result<()> {
        match op {
            4 => {
                let route = s.state("inbox", "register", &["--thread-id", "thread-1"], 0)?;
                equal(at(&route, "/thread_id"), &json!("thread-1"), "coordinator")?;
                self.coordinator = true;
            }
            5 => match self.inbox.get(id) {
                Some((owner, _)) if owner != project => {
                    s.emit(id, project, 2)?;
                }
                Some(_) => {
                    s.emit(id, project, 0)?;
                }
                None => {
                    s.emit(id, project, 0)?;
                    self.inbox.insert(id.into(), (project.into(), false));
                    self.ledger.push(telemetry::event(project, Some(id)));
                }
            },
            6 => {
                let response = s.state("inbox", "list", &[], 0)?;
                let ids: Vec<_> = self
                    .inbox
                    .iter()
                    .filter(|(_, (_, done))| !done)
                    .map(|(id, _)| id)
                    .collect();
                let actual: Vec<_> = at(&response, "/incidents")
                    .as_array()
                    .ok_or("missing incidents")?
                    .iter()
                    .map(|v| at(v, "/event/incident_id"))
                    .collect();
                equal(&json!(actual), &json!(ids), "pending incidents")?;
            }
            _ => {
                s.state("inbox", "drain", &["--apply"], 0)?;
                for (_, done) in self.inbox.values_mut() {
                    *done = true;
                }
            }
        }
        Ok(())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "each report or memory action has its expected response"
    )]
    pub(super) fn other(&mut self, s: &Sandbox, op: u64, project: &str) -> Result<()> {
        match op {
            8 => {
                s.state(
                    "memory",
                    "record",
                    &[
                        "--project",
                        project,
                        "--model",
                        "sol",
                        "--effort",
                        "high",
                        "--role",
                        "author",
                        "--outcome",
                        "verified",
                    ],
                    0,
                )?;
                self.ledger.push(telemetry::event(project, None));
            }
            9 => {
                let response = s.state("memory", "query", &["--project", project], 0)?;
                let count = self
                    .ledger
                    .iter()
                    .filter(|r| at(r, "/project") == project)
                    .count();
                equal(
                    &json!(at(&response, "/events").as_array().map(Vec::len)),
                    &json!(count),
                    "project ledger count",
                )?;
            }
            10 => {
                s.json("observation", &fixtures::observation(fixtures::HASH, 1.0))?;
                let result = s.command_value(
                    &[
                        "ambition",
                        "advance",
                        "--state",
                        "ambition.json",
                        "--observation",
                        "observation",
                        "--write",
                    ],
                    0,
                )?;
                self.stage = (self.stage + 1).min(4);
                let expected =
                    ["Baseline", "R1_10x", "R2_100x", "R3_1000x", "Closed"].get(self.stage);
                equal(
                    at(&result, "/state/stage"),
                    &json!(expected),
                    "ambition stage",
                )?;
            }
            _ => {
                let result = s.state("brief", "compile", &["--model", "synthetic"], 0)?;
                let markdown = at(&result, "/compiled_markdown")
                    .as_str()
                    .ok_or("missing markdown")?;
                equal(
                    at(&result, "/brief_sha256"),
                    &json!(digest(markdown.as_bytes())),
                    "compiled brief digest",
                )?;
            }
        }
        Ok(())
    }

    fn check_attempts_and_ledger(&self, s: &Sandbox) -> Result<()> {
        let rows = s.ledger()?;
        equal(
            &json!(rows.len()),
            &json!(self.ledger.len()),
            "ledger row count",
        )?;
        for (index, (actual, expected)) in rows.iter().zip(&self.ledger).enumerate() {
            equal(actual, expected, &format!("events.jsonl row {index}"))?;
        }
        inventory(
            s,
            "state/attempts",
            self.attempts.keys().map(|id| format!("{id}.json")),
            false,
        )?;
        for (id, expected) in &self.attempts {
            let row = s.read_json(&format!("state/attempts/{id}.json"))?;
            equal(&row, expected, &format!("attempt {id} journal"))?;
            if at(expected, "/status") == "completed" {
                require(
                    at(&row, "/wall_secs")
                        .as_f64()
                        .is_some_and(|wall| wall.is_finite() && wall >= 0.0),
                    || row.clone(),
                )?;
            }
        }
        Ok(())
    }

    fn check_inbox(&self, s: &Sandbox) -> Result<()> {
        let folders = [
            ("pending", !self.inbox.is_empty()),
            ("processed", self.inbox.values().any(|(_, done)| *done)),
        ];
        inventory(
            s,
            "state/inbox",
            folders
                .into_iter()
                .filter(|&(_, exists)| exists)
                .map(|(name, _)| name.to_owned()),
            true,
        )?;
        for (place, processed) in [("pending", false), ("processed", true)] {
            inventory(
                s,
                &format!("state/inbox/{place}"),
                self.inbox
                    .iter()
                    .filter(|(_, (_, done))| *done == processed)
                    .map(|(id, _)| format!("{id}.json")),
                false,
            )?;
        }
        for (id, (project, done)) in &self.inbox {
            let place = if *done { "processed" } else { "pending" };
            let row = s.read_json(&format!("state/inbox/{place}/{id}.json"))?;
            equal(
                &row,
                &json!({"event":telemetry::event(project, Some(id)),"summary":null,"novel":false,"record_ledger":true}),
                &format!("inbox/{place}/{id}.json"),
            )?;
        }
        Ok(())
    }

    pub(super) fn check(&self, s: &Sandbox) -> Result<()> {
        self.check_attempts_and_ledger(s)?;
        self.check_inbox(s)?;
        if self.stage > 0 {
            let stage = ["Baseline", "R1_10x", "R2_100x", "R3_1000x", "Closed"].get(self.stage);
            equal(
                at(&s.read_json("ambition.json")?, "/stage"),
                &json!(stage),
                "stored ambition stage",
            )?;
        }
        if self.coordinator {
            equal(
                at(&s.read_json("state/coordinator.json")?, "/thread_id"),
                &json!("thread-1"),
                "stored route",
            )?;
        }
        Ok(())
    }
}

fn inventory(
    s: &Sandbox,
    dir: &str,
    expected: impl Iterator<Item = String>,
    directories: bool,
) -> Result<()> {
    let mut expected: Vec<_> = expected.collect();
    let mut actual = Vec::new();
    match fs::read_dir(s.path().join(dir)) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                let kind = entry.file_type()?;
                require(
                    if directories {
                        kind.is_dir()
                    } else {
                        kind.is_file()
                    },
                    || json!({"unexpected_entry":entry.path()}),
                )?;
                actual.push(
                    entry
                        .file_name()
                        .into_string()
                        .map_err(|_| "non-UTF-8 durable entry")?,
                );
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    expected.sort_unstable();
    actual.sort_unstable();
    equal(&json!(actual), &json!(expected), dir)
}

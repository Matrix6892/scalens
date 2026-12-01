use super::{Sandbox, equal, require};
use crate::{Result, at, digest, fixtures};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Phase {
    Started,
    Ambiguous,
    Completed,
}

impl Phase {
    fn text(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Ambiguous => "ambiguous",
            Self::Completed => "completed",
        }
    }
}

#[derive(Default)]
pub(super) struct Shadow {
    attempts: BTreeMap<String, (Phase, Value)>,
    inbox: BTreeMap<String, (String, bool)>,
    ledger: Vec<(String, Option<String>, Option<String>)>,
    stage: usize,
    coordinator: bool,
}

impl Shadow {
    #[allow(
        clippy::too_many_lines,
        reason = "each attempt verb maps to one shadow transition"
    )]
    pub(super) fn attempt(&mut self, s: &Sandbox, op: u64, id: &str) -> Result<()> {
        match op {
            0 => {
                let code = if self.attempts.contains_key(id) { 2 } else { 0 };
                let row = s.start(id, code)?;
                if code == 0 {
                    self.attempts.insert(
                        id.into(),
                        (Phase::Started, at(&row, "/packet_sha256").clone()),
                    );
                }
            }
            1 => {
                let entry = self
                    .attempts
                    .get_mut(id)
                    .filter(|(phase, _)| !matches!(phase, Phase::Completed));
                let response = s.state(
                    "attempt",
                    "recover",
                    &["--attempt-id", id],
                    if entry.is_some() { 0 } else { 2 },
                )?;
                if let Some((phase, _)) = entry {
                    equal(
                        at(&response, "/auto_redispatch"),
                        &json!(false),
                        "auto_redispatch",
                    )?;
                    *phase = Phase::Ambiguous;
                }
            }
            2 => {
                let entry = self
                    .attempts
                    .get_mut(id)
                    .filter(|(phase, _)| !matches!(phase, Phase::Completed));
                if let Some((phase, packet)) = entry {
                    let sealed = s.receipt(id, &json!({"packet_sha256":packet}))?;
                    let done = s.finish(id, true, 0)?;
                    equal(
                        at(&done, "/receipt_sha256"),
                        at(&sealed, "/receipt_sha256"),
                        "receipt_sha256",
                    )?;
                    self.ledger.push(("alpha".into(), Some(id.into()), None));
                    *phase = Phase::Completed;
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
                if let Some((phase, _)) = entry {
                    equal(at(&row, "/status"), &json!(phase.text()), "attempt.status")?;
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
                    self.ledger.push((project.into(), None, Some(id.into())));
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
                self.ledger.push((project.into(), None, None));
            }
            9 => {
                let response = s.state("memory", "query", &["--project", project], 0)?;
                let count = self.ledger.iter().filter(|r| r.0 == project).count();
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

    #[allow(
        clippy::too_many_lines,
        reason = "compare all durable views to the shadow at the same step"
    )]
    pub(super) fn check(&self, s: &Sandbox) -> Result<()> {
        let rows = s.ledger()?;
        let actual: Vec<_> = rows
            .iter()
            .map(|r| {
                json!([
                    at(r, "/project"),
                    at(r, "/attempt_id"),
                    at(r, "/incident_id")
                ])
            })
            .collect();
        equal(
            &json!(actual),
            &json!(self.ledger),
            "ordered ledger identity",
        )?;
        for (id, (phase, packet)) in &self.attempts {
            let row = s.read_json(&format!("state/attempts/{id}.json"))?;
            equal(at(&row, "/status"), &json!(phase.text()), id)?;
            equal(at(&row, "/packet_sha256"), packet, "packet digest")?;
            if matches!(phase, Phase::Completed) {
                equal(at(&row, "/outcome"), &json!("verified"), "terminal outcome")?;
                require(
                    at(&row, "/receipt_sha256")
                        .as_str()
                        .is_some_and(|x| x.len() == 64),
                    || row.clone(),
                )?;
            }
        }
        for (id, (project, done)) in &self.inbox {
            let (place, absent) = if *done {
                ("processed", "pending")
            } else {
                ("pending", "processed")
            };
            let row = s.read_json(&format!("state/inbox/{place}/{id}.json"))?;
            equal(
                at(&row, "/event/project"),
                &json!(project),
                "incident owner",
            )?;
            require(
                s.read(&format!("state/inbox/{absent}/{id}.json"))?
                    .is_none(),
                || json!({"duplicate_incident":id}),
            )?;
        }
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

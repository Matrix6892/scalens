use super::Edge;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Location {
    Pending,
    Processed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Payload {
    Memory,
    Inbox,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Inbox {
    files: [Option<(usize, Location, bool)>; 2],
    ledger: Vec<(usize, usize, Payload)>,
    crashed: bool,
}

impl Inbox {
    fn ledger_payload(&self, project: usize, id: usize) -> Option<Payload> {
        self.ledger.iter().find_map(|&(owner, incident, payload)| {
            (project == owner && id == incident).then_some(payload)
        })
    }

    fn emit(&self, id: usize, project: usize, record: bool) -> Edge<Self> {
        let mut next = self.clone();
        let payload = self.ledger_payload(project, id);
        let action = if record && payload == Some(Payload::Memory) {
            "reject_ledger_conflict"
        } else {
            match self.files.get(id).copied().flatten() {
                None => {
                    if let Some(slot) = next.files.get_mut(id) {
                        *slot = Some((project, Location::Pending, record));
                    }
                    "emit_intent"
                }
                Some((owner, _, logged)) if owner != project || logged != record => {
                    "reject_conflict"
                }
                Some(_) => {
                    if record && payload.is_none() {
                        next.ledger.push((project, id, Payload::Inbox));
                    }
                    "retry_emit"
                }
            }
        };
        (format!("{action}({id},{project},{record})"), next)
    }

    fn memory_record(&self, id: usize, project: usize, payload: Payload) -> Option<Edge<Self>> {
        let file = self.files.get(id).copied().flatten();
        let bound = file.is_some_and(|(owner, _, record)| owner == project && record);
        // A matching ledger-first event is symmetric across projects. Use project 0
        // as its representative and model retries for both owners.
        if !bound && (file.is_some() || (project != 0 && payload == Payload::Inbox)) {
            return None;
        }
        let prior = self.ledger_payload(project, id);
        let mut next = self.clone();
        let action = if bound && payload != Payload::Inbox {
            "reject_memory_conflict"
        } else if bound && prior == Some(payload) {
            "retry_memory"
        } else if prior.is_none() {
            next.ledger.push((project, id, payload));
            "memory_record"
        } else {
            // Only inbox-bound retries are in scope for the exactly-once model.
            return None;
        };
        Some((format!("{action}({id},{project},{payload:?})"), next))
    }

    pub(super) fn edges(&self) -> Vec<Edge<Self>> {
        let mut edges = Vec::new();
        if self.crashed {
            let mut next = self.clone();
            next.crashed = false;
            edges.push(("restart".into(), next));
            return edges;
        }
        for (id, file) in self.files.into_iter().enumerate() {
            for project in 0..2 {
                for payload in [Payload::Memory, Payload::Inbox] {
                    edges.extend(self.memory_record(id, project, payload));
                }
                for record in [false, true] {
                    edges.push(self.emit(id, project, record));
                }
            }
            if let Some((owner, Location::Pending, record)) = file {
                let mut next = self.clone();
                let action = if record && next.ledger_payload(owner, id).is_none() {
                    next.ledger.push((owner, id, Payload::Inbox));
                    "drain_append"
                } else {
                    if let Some(slot) = next.files.get_mut(id) {
                        *slot = Some((owner, Location::Processed, record));
                    }
                    "drain_move"
                };
                edges.push((format!("{action}({id})"), next));
                let mut crashed = self.clone();
                crashed.crashed = true;
                edges.push((format!("crash({id})"), crashed));
            }
        }
        edges
    }

    pub(super) fn invariant(&self, action: &str, next: &Self) -> Result<(), &'static str> {
        if (action.starts_with("reject_") || action.starts_with("retry_memory(")) && self != next {
            return Err("rejected or idempotent operation modified inbox state");
        }
        if let Some((verb, args)) = action.split_once('(')
            && verb != "reject_ledger_conflict"
            && args.ends_with(",true)")
            && self.ledger.iter().any(|&(project, id, payload)| {
                payload == Payload::Memory && args == format!("{id},{project},true)")
            })
        {
            return Err("recorded emission failed to reject the ledger-first conflict");
        }
        if !next.ledger.starts_with(&self.ledger) {
            return Err("inbox changed the durable ledger prefix");
        }
        if !action.starts_with("memory_record(")
            && next
                .ledger
                .iter()
                .skip(self.ledger.len())
                .any(|&(project, id, payload)| {
                    payload != Payload::Inbox
                        || !next.files.get(id).is_some_and(|file| {
                            file.is_some_and(|(owner, _, record)| owner == project && record)
                        })
                })
        {
            return Err("inbox appended a ledger row without a matching recorded intent");
        }
        for (before, file) in self.files.iter().zip(next.files) {
            if let Some((prior_owner, _, prior_record)) = *before
                && !file.is_some_and(|(owner, _, record)| {
                    owner == prior_owner && record == prior_record
                })
            {
                return Err("stored incident vanished or payload changed");
            }
        }
        next.ledger_invariant()
    }

    fn ledger_invariant(&self) -> Result<(), &'static str> {
        for (id, file) in self.files.into_iter().enumerate() {
            for project in 0..2 {
                let mut entries = self
                    .ledger
                    .iter()
                    .filter(|&&(owner, incident, _)| owner == project && incident == id);
                let logged = entries.next().map(|&(_, _, payload)| payload);
                let recorded = file.filter(|&(owner, _, record)| owner == project && record);
                if entries.next().is_some() {
                    return Err("duplicate modeled ledger row");
                }
                if logged == Some(Payload::Memory) && recorded.is_some() {
                    return Err("ledger-first conflict left a recorded inbox file");
                }
                if matches!(recorded, Some((_, Location::Processed, _)))
                    && logged != Some(Payload::Inbox)
                {
                    return Err("processed incident lost required ledger row");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Inbox, Payload};

    #[test]
    fn recorded_incidents_admit_identical_events_in_either_order() {
        let empty = Inbox::default();
        let (_, conflict) = empty.memory_record(0, 0, Payload::Memory).expect("memory first");
        assert_eq!(conflict.emit(0, 0, true), ("reject_ledger_conflict(0,0,true)".into(), conflict));

        let (_, identical) = empty.memory_record(0, 0, Payload::Inbox).expect("memory first");
        let (_, queued) = identical.emit(0, 0, true);
        assert_eq!(queued.ledger, identical.ledger);
        let (_, pending_intent) = empty.emit(0, 0, true);
        let (_, recorded) = pending_intent.memory_record(0, 0, Payload::Inbox).expect("memory after intent");
        assert_eq!(recorded, queued);
        let (_, second_pending) = queued.emit(1, 0, true);
        let (_, both) = second_pending.emit(1, 0, true);
        for (payload, action) in [
            (Payload::Memory, "reject_memory_conflict(0,0,Memory)"),
            (Payload::Inbox, "retry_memory(0,0,Inbox)"),
        ] {
            assert_eq!(both.memory_record(0, 0, payload), Some((action.into(), both.clone())));
        }
        let find_move = |state: &Inbox, action: &str| {
            state.edges().into_iter().find(|(verb, _)| verb == action).expect("incident can drain").1
        };
        let drained = find_move(&find_move(&both, "drain_move(0)"), "drain_move(1)");
        assert_eq!(drained.ledger.len(), 2);
        assert_eq!(drained.ledger, both.ledger);
    }
}

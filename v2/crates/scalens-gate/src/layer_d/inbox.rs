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
                if file.is_none() && self.ledger_payload(project, id).is_none() {
                    let mut next = self.clone();
                    next.ledger.push((project, id, Payload::Memory));
                    edges.push((format!("memory_record({id},{project})"), next));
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
        if action.starts_with("reject_") && self != next {
            return Err("conflicting payload modified inbox state");
        }
        if let Some((verb, args)) = action.split_once('(')
            && verb != "reject_ledger_conflict"
            && self.ledger.iter().any(|&(project, id, payload)| {
                payload == Payload::Memory && args == format!("{id},{project},true)")
            })
        {
            return Err("recorded emission failed to reject the ledger-first conflict");
        }
        if !next.ledger.starts_with(&self.ledger) {
            return Err("inbox changed the durable ledger prefix");
        }
        for (id, (before, file)) in self.files.iter().zip(next.files).enumerate() {
            if let Some((prior_owner, _, prior_record)) = *before
                && !file.is_some_and(|(owner, _, record)| {
                    owner == prior_owner && record == prior_record
                })
            {
                return Err("stored incident vanished or payload changed");
            }
            for project in 0..2 {
                let mut entries = next
                    .ledger
                    .iter()
                    .filter(|&&(owner, incident, _)| owner == project && incident == id);
                let logged = entries.next().map(|&(_, _, payload)| payload);
                let recorded = file.filter(|&(owner, _, record)| owner == project && record);
                if entries.next().is_some()
                    || (logged == Some(Payload::Inbox) && recorded.is_none())
                {
                    return Err("duplicate or unbound inbox ledger row");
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

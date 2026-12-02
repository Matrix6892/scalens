use crate::{Checks, at};
use serde_json::json;
mod bfs;
mod inbox;
use bfs::{Edge, bfs};
use inbox::Inbox;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Record {
    Missing,
    Started,
    Ambiguous,
    Quarantined,
    Completed { receipt: bool },
}

impl Record {
    fn terminal(self) -> bool {
        matches!(self, Self::Quarantined | Self::Completed { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Intent {
    id: usize,
    offset: usize,
    terminal: Record,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Attempts {
    records: [Record; 2],
    ledger: Vec<usize>,
    wal: Option<Intent>,
    crashed: bool,
}

impl Attempts {
    #[allow(
        clippy::indexing_slicing,
        clippy::too_many_lines,
        reason = "the WAL id is produced only by enumerating the fixed attempt array"
    )]
    fn edges(&self) -> Vec<Edge<Self>> {
        let mut edges = Vec::new();
        let mut emit = |label: String, next: Self| edges.push((label, next));
        if let Some(intent) = self.wal {
            let mut next = self.clone();
            if self.crashed {
                next.crashed = false;
                emit("replay".into(), next);
                return edges;
            }
            next.crashed = true;
            emit("crash".into(), next);
            let mut next = self.clone();
            if next.ledger.len() == intent.offset {
                next.ledger.push(intent.id);
                emit("append_ledger".into(), next);
            } else if next.records[intent.id] != intent.terminal {
                next.records[intent.id] = intent.terminal;
                emit("write_record".into(), next);
            } else {
                next.wal = None;
                emit("remove_intent".into(), next);
            }
            return edges;
        }
        for (id, record) in self.records.into_iter().enumerate() {
            let mut next = self.clone();
            match record {
                Record::Missing => {
                    next.records[id] = Record::Started;
                    emit(format!("start({id})"), next);
                }
                Record::Started | Record::Ambiguous => {
                    next.records[id] = Record::Ambiguous;
                    emit(format!("recover({id})"), next);
                    for (outcome, terminal) in [
                        ("verified", Record::Completed { receipt: true }),
                        ("blocked", Record::Quarantined),
                    ] {
                        let mut next = self.clone();
                        next.wal = Some(Intent {
                            id,
                            offset: self.ledger.len(),
                            terminal,
                        });
                        emit(format!("prepare_intent({id},{outcome})"), next);
                    }
                    emit(format!("reject_no_receipt({id})"), self.clone());
                }
                Record::Quarantined | Record::Completed { .. } => {
                    emit(format!("reject_terminal({id})"), self.clone())
                }
            }
        }
        edges
    }

    #[allow(
        clippy::indexing_slicing,
        reason = "model checks both entries of a fixed two-attempt array"
    )]
    fn invariant(&self, _: &str, next: &Self) -> Result<(), &'static str> {
        for id in 0..2 {
            let count = next.ledger.iter().filter(|&&row| row == id).count();
            if count > 1 || (next.records[id].terminal() && count != 1) {
                return Err("terminal journal and exactly-once append diverged");
            }
            if count == 1 && !next.records[id].terminal() && next.wal.is_none_or(|i| i.id != id) {
                return Err("ledger row has neither terminal journal nor pending intent");
            }
            if self.records[id].terminal() && self.records[id] != next.records[id] {
                return Err("terminal record changed");
            }
            if next.records[id] == (Record::Completed { receipt: false }) {
                return Err("verified record lacks receipt digest");
            }
        }
        if !next.ledger.starts_with(&self.ledger) {
            return Err("ledger prefix changed");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Ambition {
    stage: u8,
    frozen: Option<(u8, u8)>,
    applied: [bool; 4],
}

impl Ambition {
    #[allow(
        clippy::indexing_slicing,
        reason = "each of the two inputs has one passing and one holding receipt"
    )]
    fn edges(&self) -> Vec<Edge<Self>> {
        let mut edges = Vec::new();
        for input in 0..2 {
            for reference in 0..2 {
                for passes in [false, true] {
                    let mut next = self.clone();
                    let action = match self.frozen {
                        Some((prior, _)) if input != prior => {
                            next.frozen = Some((input, reference));
                            next.stage = 0;
                            "observation_drift"
                        }
                        Some((_, prior)) if reference != prior => "reject_reference",
                        _ => {
                            next.frozen = Some((input, reference));
                            next.stage = (next.stage + u8::from(passes)).min(4);
                            "observation_advance"
                        }
                    };
                    edges.push((format!("{action}({input},{reference},{passes})"), next));
                }
            }
            for passes in [false, true] {
                let index = 2 * usize::from(input) + usize::from(passes);
                let mut next = self.clone();
                let action = if self.applied[index] {
                    "duplicate_receipt"
                } else if self.frozen.is_some_and(|f| f != (input, 0)) {
                    "reject_receipt_drift"
                } else {
                    next.frozen = Some((input, 0));
                    next.stage = (next.stage + u8::from(passes)).min(4);
                    next.applied[index] = true;
                    if passes {
                        "advance_receipt"
                    } else {
                        "hold_receipt"
                    }
                };
                edges.push((format!("{action}({input},{passes})"), next));
            }
        }
        edges
    }

    fn invariant(&self, action: &str, next: &Self) -> Result<(), &'static str> {
        if next.stage > self.stage + 1 || next.stage > 4 {
            return Err("stage skipped");
        }
        if self
            .frozen
            .zip(next.frozen)
            .is_some_and(|((i, r), (j, s))| i == j && (r != s || next.stage < self.stage))
        {
            return Err("fixed input lost its reference or stage");
        }
        let advance = action.starts_with("advance_receipt");
        let applied = advance || action.starts_with("hold_receipt");
        let marks = self.applied.iter().zip(&next.applied);
        if marks.clone().any(|(&before, &after)| before && !after)
            || marks.filter(|&(&before, &after)| !before && after).count() != usize::from(applied)
            || ((action.starts_with("duplicate_receipt")
                || action.starts_with("reject_receipt_drift"))
                && self != next)
        {
            return Err("receipt history was lost, skipped, or applied twice");
        }
        if applied && next.stage != (self.stage + u8::from(advance)).min(4) {
            return Err("receipt failed to hold or advance exactly one stage");
        }
        if action.starts_with("observation_drift") && next.stage != 0 {
            return Err("input drift retained previous stage");
        }
        Ok(())
    }
}

pub fn run() -> Checks {
    let attempt = bfs(
        Attempts {
            records: [Record::Missing; 2],
            ledger: Vec::new(),
            wal: None,
            crashed: false,
        },
        Attempts::edges,
        Attempts::invariant,
    );
    let inbox = bfs(Inbox::default(), Inbox::edges, Inbox::invariant);
    let ambition = bfs(Ambition::default(), Ambition::edges, Ambition::invariant);
    let mut checks = Checks::default();
    for (name, result) in [
        ("attempt_wal", &attempt),
        ("inbox", &inbox),
        ("ambition", &ambition),
    ] {
        checks.check(at(result, "/violation").is_null(), name, || result.clone());
    }
    checks.details =
        json!({"method":"exhaustive_bfs","attempt_wal":attempt,"inbox":inbox,"ambition":ambition});
    checks
}

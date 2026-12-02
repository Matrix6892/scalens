use crate::at;
use crate::{
    Checks, Context, Result,
    simulation::{faults, schedule},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

enum Fault {
    Crash(u8),
    Corruption(&'static str, bool),
    Symlink(u8),
    Permissions(bool),
    Clock,
    Race(bool),
}

pub(crate) struct Faults {
    remaining: Vec<Fault>,
    counts: BTreeMap<&'static str, u32>,
}

impl Faults {
    fn new() -> Self {
        use Fault::*;
        let mut remaining = vec![
            Crash(0),
            Crash(1),
            Crash(2),
            Permissions(false),
            Permissions(true),
            Clock,
            Race(false),
            Race(true),
        ];
        for file in faults::corruptible() {
            remaining.extend([Corruption(file, true), Corruption(file, false)]);
        }
        remaining.extend((0..4).map(Symlink));
        Self {
            remaining,
            counts: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> u64 {
        u64::try_from(self.remaining.len()).unwrap_or(0)
    }

    pub fn run(&mut self, index: usize, step: u64, context: &Context, checks: &mut Checks) {
        use Fault::*;
        let (kind, name, result) = match self.remaining.swap_remove(index) {
            Crash(cut) => (
                "crash_snapshots",
                format!("crash cut {cut}"),
                crate::simulation::replay::replay(context, cut, "test-1"),
            ),
            Corruption(file, truncate) => (
                if truncate {
                    "truncations"
                } else {
                    "single_byte_corruptions"
                },
                format!(
                    "{} {file}",
                    if truncate { "truncate" } else { "change byte" }
                ),
                faults::corruption(context, file, truncate),
            ),
            Symlink(kind) => (
                "symlink_substitutions",
                format!("symlink case {kind}"),
                faults::symlink_state(context, kind),
            ),
            Permissions(dir) => (
                "permission_faults",
                format!("permissions {}", if dir { "0500" } else { "0400" }),
                faults::permissions(context, dir),
            ),
            Clock => (
                "reverse_clock",
                "reverse clock".into(),
                faults::reverse_clock(context),
            ),
            Race(inbox) => (
                "four_way_races",
                if inbox { "inbox emit" } else { "attempt start" }.into(),
                faults::race(context, inbox),
            ),
        };
        *self.counts.entry(kind).or_default() += if kind == "crash_snapshots" { 2 } else { 1 };
        checks.check(result.is_ok(), "dst.boundary", || {
            let detail = result
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();
            json!({"step":step, "fault":name, "seed":context.seed,
                "reproducer":format!("--layer c --seed {} --cases {}", context.seed, context.cases),
                "error":serde_json::from_str::<Value>(&detail).unwrap_or_else(|_|json!(detail))})
        });
    }
}

pub fn run(context: &Context) -> Result<Checks> {
    let mut checks = Checks::default();
    let mut faults = Faults::new();
    let initial_faults = faults.len();
    let (simulated_steps, operations) = schedule::exercise(context, &mut checks, &mut faults)?;
    let first = checks
        .failures
        .first()
        .and_then(|f| at(f, "/counterexample/step").as_u64());
    let fault_steps = initial_faults - faults.len();
    checks.details = json!({"seed":context.seed,"scheduled_steps":simulated_steps,
        "fault_steps":fault_steps,"steps":simulated_steps + fault_steps,"operation_counts":operations,
        "configured_steps":u64::from(context.cases) + initial_faults,
        "injected_faults":faults.counts,"first_failing_step":first});
    Ok(checks)
}

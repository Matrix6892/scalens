use super::{Sandbox, Scheduler, shadow::Shadow};
use crate::{Checks, Context, Result, layer_c::Faults};
use serde_json::json;
use std::collections::BTreeMap;

#[allow(
    clippy::too_many_lines,
    reason = "one seeded operation loop and first-failure prefix"
)]
pub fn exercise(
    context: &Context,
    checks: &mut Checks,
    faults: &mut Faults,
) -> Result<(u64, BTreeMap<&'static str, u32>)> {
    let s = Sandbox::new(context)?;
    let mut shadow = Shadow::default();
    let mut scheduler = Scheduler(context.seed);
    let mut counts = BTreeMap::new();
    let mut simulated_steps = 0;
    let operations = [
        "attempt start",
        "attempt recover",
        "attempt finish",
        "attempt status",
        "inbox register",
        "inbox emit",
        "inbox list",
        "inbox drain",
        "memory record",
        "memory query",
        "ambition advance",
        "brief compile",
    ];
    let total = u64::from(context.cases) + faults.len();
    for step in 1..=total {
        let next = scheduler.next(total + 1 - step);
        if next < faults.len() {
            // Each fault branch has its own durable checkpoint so a failed
            // recovery cannot invalidate the rest of the schedule.
            faults.run(usize::try_from(next)?, step, context, checks);
            continue;
        }
        simulated_steps += 1;
        let op = scheduler.next(12);
        let operation = *operations
            .get(usize::try_from(op)?)
            .ok_or("unknown simulated operation")?;
        *counts.entry(operation).or_default() += 1;
        let index = scheduler.next(8);
        let id = format!("a{index}");
        let project = if scheduler.next(2) == 0 {
            "alpha"
        } else {
            "beta"
        };
        let change = match op {
            0..=3 => shadow.attempt(&s, op, &id, step),
            4..=7 => shadow.inbox(&s, op, &id, project),
            _ => shadow.other(&s, op, project),
        };
        let result = change.and_then(|()| shadow.check(&s));
        checks.check(result.is_ok(), "dst.shadow", || {
            json!({"step":step,"seed":context.seed,"operation":operation,
                "reproducer":format!("--layer c --seed {} --cases {}", context.seed, context.cases),
                "id":id,"project":project,"error":result.as_ref().err().map(|e| e.to_string())})
        });
        if result.is_err() {
            break;
        }
    }
    Ok((simulated_steps, counts))
}

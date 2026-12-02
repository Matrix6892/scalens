use super::{Sandbox, equal, require};
use crate::{Context, Result, at};
use serde_json::json;

const WAL: &str = "state/attempts/.finish.json.pending";
const ATTEMPT: &str = "state/attempts/a.json";
const LEDGER: &str = "state/events.jsonl";

pub fn replay(context: &Context, cut: u8, incident: &str) -> Result<()> {
    let clean = Sandbox::new(context)?;
    let recovered = Sandbox::new(context)?;
    let started = clean.start("a", 0)?;
    clean.receipt("a", &started)?;
    let done = clean.finish("a", true, 0)?;
    let finished = clean.ledger()?.pop().ok_or("missing clean finish event")?;
    if cut == 2 {
        // Replay can keep an identical terminal journal without rewriting it.
        recovered.write(
            ATTEMPT,
            &clean.read(ATTEMPT)?.ok_or("missing clean journal")?,
        )?;
    } else {
        recovered.json(ATTEMPT, &started)?;
    }
    if cut > 0 {
        recovered.write(LEDGER, &clean.read(LEDGER)?.ok_or("missing clean ledger")?)?;
    }
    recovered.json(WAL, &json!([done, finished, 0]))?;
    for _ in 0..2 {
        let query = recovered.state("memory", "query", &[], 0)?;
        equal(
            at(&query, "/events"),
            &json!([finished]),
            "attempt replay ledger",
        )?;
        equal(
            &recovered.read_json(ATTEMPT)?,
            &done,
            "attempt replay record",
        )?;
        require(
            recovered.read(WAL)?.is_none(),
            || json!({"pending_finish":"remained after replay"}),
        )?;
    }

    replay_inbox(&clean, &recovered, cut, incident)
}

fn replay_inbox(clean: &Sandbox, recovered: &Sandbox, cut: u8, incident: &str) -> Result<()> {
    clean.emit(incident, "alpha", 0)?;
    let queue = format!("state/inbox/pending/{incident}.json");
    let processed = format!("state/inbox/processed/{incident}.json");
    recovered.write(&queue, &clean.read(&queue)?.ok_or("missing clean intent")?)?;
    if cut > 0 {
        recovered.write(LEDGER, &clean.read(LEDGER)?.ok_or("missing clean ledger")?)?;
    }
    clean.state("inbox", "drain", &["--apply"], 0)?;
    for _ in 0..2 {
        recovered.state("inbox", "drain", &["--apply"], 0)?;
        for file in [ATTEMPT, LEDGER, &queue, &processed] {
            require(
                clean.read(file)? == recovered.read(file)?,
                || json!({"crash_cut":cut,"different_file":file}),
            )?;
        }
    }
    Ok(())
}

use super::super::Sandbox;
use crate::{Result, at, fixtures, set_field};
use serde_json::{Value, json};

pub(super) fn event(project: &str, incident: Option<&str>) -> Value {
    json!({
        "project":project,"model":"sol","effort":"high","role":"author","outcome":"verified",
        "failure_class":null,"verified_bugs":null,"paranoia_cut":null,"steps":null,"wall_secs":null,
        "attempt_id":null,"task_class":null,"rework_count":null,"pending_questions":null,
        "fplint_clean":null,"end_to_end_verified":null,"multiplier":null,"ts":null,
        "campaign_id":null,"wave_id":null,"incident_id":incident,"protocol_version":null,
        "sop_sha256":null,"block_reason":null,"activated_gates":null,"eligible_failure_classes":null,
        "fplint_policy_version":null,"module_fplint":null,"changed_fplint":null,"full_crate_fplint":null,
    })
}

pub(super) fn started(id: &str, reply: &Value) -> Value {
    let mut row = fixtures::attempt();
    for (key, value) in [
        ("attempt_id", json!(id)),
        ("packet_sha256", at(reply, "/packet_sha256").clone()),
        ("started_unix_ms", at(reply, "/started_unix_ms").clone()),
        ("task_class", Value::Null),
        ("worktree", Value::Null),
        ("fplint_clean", Value::Null),
        ("end_to_end_verified", Value::Null),
        ("failure_class", Value::Null),
        ("verified_bugs", Value::Null),
        ("paranoia_cut", Value::Null),
        ("multiplier", Value::Null),
        ("finished_unix_ms", Value::Null),
        ("wall_secs", Value::Null),
        ("outcome", Value::Null),
        ("receipt_sha256", Value::Null),
    ] {
        set_field(&mut row, key, value);
    }
    row
}

fn finish_fields(variant: u16) -> [(&'static str, Value); 10] {
    [
        ("wall-secs", json!(f64::from(variant % 64) / 8.0)),
        ("rework-count", json!(1 + variant % 3)),
        ("pending-questions", json!(1 + variant % 5)),
        ("fplint-clean", json!(variant.is_multiple_of(2))),
        ("end-to-end-verified", json!(variant.is_multiple_of(3))),
        ("verified-bugs", json!(1 + variant % 7)),
        ("paranoia-cut", json!(1 + variant % 4)),
        (
            "task-class",
            json!(if variant.is_multiple_of(2) {
                "review"
            } else {
                "implementation"
            }),
        ),
        (
            "failure-class",
            json!(if variant.is_multiple_of(2) {
                "FC-9"
            } else {
                "FC-8"
            }),
        ),
        ("multiplier", json!(2.5 + f64::from(variant % 9))),
    ]
}

pub(super) fn finish(s: &Sandbox, id: &str, step: u64, journal: &mut Value) -> Result<Value> {
    let receipt = s.receipt(id, journal)?;
    let variant =
        u16::try_from(step % 16)? + u16::from(id.bytes().last().ok_or("empty attempt id")?);
    let fields = finish_fields(variant);
    let mut flags = vec![
        "--attempt-id".into(),
        id.into(),
        "--outcome".into(),
        "verified".into(),
        "--receipt".into(),
        "receipt".into(),
    ];
    for (flag, value) in &fields {
        flags.push(format!("--{flag}"));
        flags.push(
            value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned),
        );
    }
    let flags: Vec<_> = flags.iter().map(String::as_str).collect();
    let reply = s.state("attempt", "finish", &flags, 0)?;
    let mut event = event("alpha", None);
    set_field(&mut event, "attempt_id", json!(id));
    for (flag, value) in fields {
        let key = flag.replace('-', "_");
        set_field(&mut event, &key, value.clone());
        set_field(journal, &key, value);
    }
    set_field(journal, "status", json!("completed"));
    set_field(journal, "outcome", json!("verified"));
    set_field(
        journal,
        "receipt_sha256",
        at(&receipt, "/receipt_sha256").clone(),
    );
    set_field(
        journal,
        "finished_unix_ms",
        json!(
            at(&reply, "/finished_unix_ms")
                .as_u64()
                .ok_or("missing finish timestamp")?
        ),
    );
    Ok(event)
}

//! Pure evaluation of caller-supplied preflight facts; this neither probes nor qualifies a route.
use serde_json::{Map, Value, json};

const KEYS: [&str; 10] = [
    "schema_version",
    "credential",
    "capability",
    "quote_usd_micros",
    "remaining_usd_micros",
    "active_jobs",
    "check_age_seconds",
    "max_parallel",
    "max_age_seconds",
    "same_config",
];

fn u64_field(obj: &Map<String, Value>, key: &str) -> Result<u64, String> {
    match obj.get(key) {
        Some(Value::Number(n)) => n.as_u64().ok_or_else(|| format!("invalid number: {key}")),
        _ => Err(format!("invalid number: {key}")),
    }
}

fn bool_field(obj: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match obj.get(key) {
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(format!("invalid boolean: {key}")),
    }
}

fn enum_field(obj: &Map<String, Value>, key: &str, allowed: &[&str]) -> Result<String, String> {
    match obj.get(key) {
        Some(Value::String(s)) if allowed.contains(&s.as_str()) => Ok(s.clone()),
        _ => Err(format!("invalid value: {key}")),
    }
}

pub fn evaluate(input: &serde_json::Value) -> Result<serde_json::Value, String> {
    let obj = match input.as_object() {
        Some(map) => map,
        None => return Err("input must be an object".to_string()),
    };
    for key in obj.keys() {
        if !KEYS.contains(&key.as_str()) {
            return Err(format!("unknown field: {key}"));
        }
    }
    for key in KEYS {
        if !obj.contains_key(key) {
            return Err(format!("missing field: {key}"));
        }
    }
    if u64_field(obj, "schema_version")? != 1 {
        return Err("unsupported schema_version".to_string());
    }
    let credential = enum_field(obj, "credential", &["valid", "invalid", "unknown"])?;
    let capability = enum_field(obj, "capability", &["supported", "unsupported", "unknown"])?;
    let quote = u64_field(obj, "quote_usd_micros")?;
    let remaining = u64_field(obj, "remaining_usd_micros")?;
    let active = u64_field(obj, "active_jobs")?;
    let check_age = u64_field(obj, "check_age_seconds")?;
    let max_parallel = u64_field(obj, "max_parallel")?;
    let max_age = u64_field(obj, "max_age_seconds")?;
    let same_config = bool_field(obj, "same_config")?;
    if !(1..=35).contains(&max_parallel) {
        return Err("max_parallel out of range".to_string());
    }
    if max_age == 0 {
        return Err("max_age_seconds out of range".to_string());
    }

    let mut reasons: Vec<String> = Vec::new();
    if credential == "invalid" {
        reasons.push("credential_invalid".to_string());
    }
    if credential == "unknown" {
        reasons.push("credential_unknown".to_string());
    }
    if capability == "unsupported" {
        reasons.push("capability_unsupported".to_string());
    }
    if capability == "unknown" {
        reasons.push("capability_unknown".to_string());
    }
    if check_age > max_age || !same_config {
        reasons.push("stale_preflight".to_string());
    }
    if quote > remaining {
        reasons.push("budget_exceeded".to_string());
    }
    if active >= max_parallel {
        reasons.push("capacity_full".to_string());
    }
    reasons.sort();
    reasons.dedup();

    let decision = if reasons.is_empty() {
        "admit"
    } else if reasons.iter().all(|r| r.as_str() == "capacity_full") {
        "wait"
    } else {
        "block"
    };
    Ok(json!({ "decision": decision, "reasons": reasons }))
}

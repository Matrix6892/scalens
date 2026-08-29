//! Frozen adversarial boundary corpus and guarded read-only reporting.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Map, Number, Value, json};
use thiserror::Error;

const FROZEN_IDS: &[&str] = &[
    "helper_not_production",
    "stale_check_after_spend",
    "identity_replaced_by_db_lookup",
    "descendant_holds_pipe",
    "cli_serialization_boundary",
    "claimed_write_without_effect",
    "context_not_physically_delivered",
    "empty_delegation_handoff",
];
const INTEGER_COSTS: &[&str] = &["input_tokens", "output_tokens", "cache_read_tokens"];
const NUMBER_COSTS: &[&str] = &[
    "wall_s",
    "critic_s",
    "rework_s",
    "waiting_s",
    "provider_cost_usd",
];

#[derive(Debug, Error)]
#[error("{0}")]
pub struct CriticError(String);

pub type Result<T> = std::result::Result<T, CriticError>;

fn error(message: impl Into<String>) -> CriticError {
    CriticError(message.into())
}

fn object<'a>(value: &'a Value, name: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| error(format!("{name} must be a JSON object")))
}

fn exact(map: &Map<String, Value>, fields: &[&str], name: &str) -> Result<()> {
    let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = fields.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(error(format!("{name} has unknown or missing fields")));
    }
    Ok(())
}

fn text(value: &Value, field: &str) -> Result<String> {
    value
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(format!("{field} must be a non-empty string")))
}

fn time(value: &Value) -> Result<DateTime<Utc>> {
    let value = text(value, "ts")?;
    if !value.is_ascii()
        || value.contains(' ')
        || (!value.ends_with('Z')
            && !value.contains('+')
            && value.rfind('-').is_none_or(|index| index < 10))
    {
        return Err(error(format!(
            "ts must be RFC3339 like 2026-08-21T09:00:00Z or +05:30: {value:?}"
        )));
    }
    DateTime::parse_from_rfc3339(&value)
        .map(|value| value.with_timezone(&Utc))
        .map_err(|_| error(format!("ts is not parseable RFC3339: {value:?}")))
}

pub fn validate_corpus(value: &Value) -> Result<Value> {
    let corpus = object(value, "corpus")?;
    exact(corpus, &["schema_version", "kind", "defects"], "corpus")?;
    if corpus["schema_version"].as_u64() != Some(1) || corpus["kind"] != "critic_boundary_corpus" {
        return Err(error(
            "corpus must be kind \"critic_boundary_corpus\" at schema_version 1",
        ));
    }
    let defects = corpus["defects"]
        .as_array()
        .filter(|defects| !defects.is_empty())
        .ok_or_else(|| error("corpus.defects must be a non-empty list"))?;
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(defects.len());
    for defect in defects {
        let defect = object(defect, "defect entry")?;
        exact(
            defect,
            &["id", "expected_signal", "falsifier"],
            "defect entry",
        )?;
        let id = text(&defect["id"], "id")?;
        if !FROZEN_IDS.contains(&id.as_str()) {
            return Err(error(format!("unknown defect id: {id:?}")));
        }
        if !seen.insert(id.clone()) {
            return Err(error(format!("duplicate defect id: {id:?}")));
        }
        normalized.push(json!({
            "id": id,
            "expected_signal": text(&defect["expected_signal"], "expected_signal")?,
            "falsifier": text(&defect["falsifier"], "falsifier")?,
        }));
    }
    let missing = FROZEN_IDS
        .iter()
        .filter(|id| !seen.contains(**id))
        .copied()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(error(format!(
            "frozen defect ids missing from corpus: {}",
            missing.join(", ")
        )));
    }
    Ok(json!({
        "schema_version": 1,
        "kind": "critic_boundary_corpus",
        "defects": normalized,
    }))
}

pub fn validate_row(value: &Value) -> Result<Value> {
    let row = object(value, "row")?;
    exact(
        row,
        &[
            "schema_version",
            "defect_id",
            "ts",
            "model",
            "provider",
            "harness",
            "reasoning",
            "outcome",
            "evidence_handle",
            "cost",
        ],
        "row",
    )?;
    if row["schema_version"].as_u64() != Some(1) {
        return Err(error("row schema_version must be 1"));
    }
    let defect_id = text(&row["defect_id"], "defect_id")?;
    if !FROZEN_IDS.contains(&defect_id.as_str()) {
        return Err(error(format!("unknown defect_id: {defect_id:?}")));
    }
    let timestamp = time(&row["ts"])?;
    let outcome = text(&row["outcome"], "outcome")?;
    if !matches!(outcome.as_str(), "accepted" | "rejected") {
        return Err(error("outcome must be one of (\"accepted\", \"rejected\")"));
    }
    let cost = object(&row["cost"], "cost")?;
    let all_costs = INTEGER_COSTS
        .iter()
        .chain(NUMBER_COSTS)
        .copied()
        .collect::<Vec<_>>();
    exact(cost, &all_costs, "cost")?;
    let mut normalized_cost = Map::new();
    for field in INTEGER_COSTS {
        let value = cost[*field]
            .as_u64()
            .ok_or_else(|| error(format!("{field} must be a non-negative integer")))?;
        normalized_cost.insert((*field).into(), json!(value));
    }
    for field in NUMBER_COSTS {
        let value = cost[*field]
            .as_f64()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or_else(|| error(format!("{field} must be a finite non-negative number")))?;
        normalized_cost.insert(
            (*field).into(),
            Value::Number(Number::from_f64(value).expect("finite")),
        );
    }
    Ok(json!({
        "schema_version": 1,
        "defect_id": defect_id,
        "ts": timestamp.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        "model": text(&row["model"], "model")?,
        "provider": text(&row["provider"], "provider")?,
        "harness": text(&row["harness"], "harness")?,
        "reasoning": text(&row["reasoning"], "reasoning")?,
        "outcome": outcome,
        "evidence_handle": text(&row["evidence_handle"], "evidence_handle")?,
        "cost": normalized_cost,
    }))
}

fn cost_totals(rows: &[&Value]) -> Value {
    let mut totals = Map::new();
    for field in INTEGER_COSTS {
        totals.insert(
            (*field).into(),
            json!(
                rows.iter()
                    .filter_map(|row| row["cost"][*field].as_u64())
                    .sum::<u64>()
            ),
        );
    }
    for field in NUMBER_COSTS {
        let mut values = rows
            .iter()
            .filter_map(|row| row["cost"][*field].as_f64())
            .collect::<Vec<_>>();
        values.sort_by(f64::total_cmp);
        let (sum, correction) = values
            .into_iter()
            .fold((0.0, 0.0), |(sum, correction), value| {
                let next = sum + value;
                let adjustment = if sum.abs() >= value.abs() {
                    (sum - next) + value
                } else {
                    (value - next) + sum
                };
                (next, correction + adjustment)
            });
        totals.insert(
            (*field).into(),
            Value::Number(Number::from_f64(sum + correction).expect("finite total")),
        );
    }
    Value::Object(totals)
}

pub fn build_report(corpus: &Value, rows: &[Value], now: DateTime<Utc>) -> Result<Value> {
    let corpus = validate_corpus(corpus)?;
    let rows = rows.iter().map(validate_row).collect::<Result<Vec<_>>>()?;
    let mut families = Vec::new();
    let mut defects = corpus["defects"].as_array().expect("validated").clone();
    defects.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    for defect in defects {
        let family = rows
            .iter()
            .filter(|row| row["defect_id"] == defect["id"])
            .collect::<Vec<_>>();
        families.push(json!({
            "defect_id": defect["id"],
            "expected_signal": defect["expected_signal"],
            "falsifier": defect["falsifier"],
            "rows": family.len(),
            "accepted": family.iter().filter(|row| row["outcome"] == "accepted").count(),
            "rejected": family.iter().filter(|row| row["outcome"] == "rejected").count(),
            "cost_totals": cost_totals(&family),
        }));
    }
    Ok(json!({
        "schema_version": 1,
        "generated_at": now.to_rfc3339_opts(SecondsFormat::Secs, true),
        "rows": rows.len(),
        "cohort_claimed": !rows.is_empty(),
        "empty_state": if rows.is_empty() {
            Value::String("no result rows: no cohort result may be claimed".to_owned())
        } else {
            Value::Null
        },
        "families": families,
        "guards": {"routing_action": "no_change", "gepa": "shadow_only"},
        "mutates_corpus": false,
        "scalar_score": Value::Null,
        "promotion_owner": "sol",
    }))
}

pub fn read_rows(path: &Path) -> Result<Vec<Value>> {
    let bytes = fs::read(path)
        .map_err(|error| CriticError(format!("cannot read rows {}: {error}", path.display())))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|error| CriticError(format!("rows are not UTF-8: {error}")))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(index, line)| {
            serde_json::from_str(line)
                .map_err(|error| CriticError(format!("row {} is invalid JSON: {error}", index + 1)))
        })
        .collect()
}

pub fn read_corpus(path: &Path) -> Result<Value> {
    let bytes = fs::read(path)
        .map_err(|error| CriticError(format!("cannot read corpus {}: {error}", path.display())))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| CriticError(format!("corpus is invalid JSON: {error}")))
}

pub fn family_counts(report: &Value) -> BTreeMap<String, (u64, u64)> {
    report["families"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|family| {
            Some((
                family["defect_id"].as_str()?.to_owned(),
                (family["accepted"].as_u64()?, family["rejected"].as_u64()?),
            ))
        })
        .collect()
}

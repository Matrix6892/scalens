use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{Map, Number, Value, json};

use super::{
    COST_INTEGER_FIELDS, COST_NUMBER_FIELDS, LearningError, MONEY_FIELDS, Result,
    UTILIZATION_FIELDS, contract, parse_timestamp, read_ledger, validate_event_legacy_read,
};

const NAMESPACE_FIELDS: &[&str] = &[
    "deployment_namespace",
    "owner_namespace",
    "project_namespace",
    "policy_namespace",
];
const V2_FIELDS: &[&str] = &[
    "reasoning",
    "harness_release",
    "agent_mode",
    "brief_version",
    "context_digest",
    "skill_digest",
    "understanding_policy",
];

pub fn score_event_log(
    path: &Path,
    now: DateTime<Utc>,
    current_epoch: Option<&str>,
    stale_days: u64,
) -> Result<Value> {
    if stale_days == 0 {
        return Err(contract("stale_days must be positive"));
    }
    let bytes = fs::read(path).map_err(|source| LearningError::Io {
        action: "read delegation event log",
        path: path.to_path_buf(),
        source,
    })?;
    let records = read_ledger(Some(&bytes))?.into_values().collect::<Vec<_>>();
    score_records(&records, now, current_epoch, stale_days)
}

pub fn score_records(
    records: &[Value],
    now: DateTime<Utc>,
    current_epoch: Option<&str>,
    stale_days: u64,
) -> Result<Value> {
    if stale_days == 0 {
        return Err(contract("stale_days must be positive"));
    }
    let normalized = records
        .iter()
        .map(validate_event_legacy_read)
        .collect::<Result<Vec<_>>>()?;
    let records = normalized.as_slice();
    let inferred_epoch = records
        .iter()
        .filter_map(|record| record["toolchain_epoch"].as_str())
        .max();
    let current_epoch = current_epoch.or(inferred_epoch);
    let mut buckets = BTreeMap::<Vec<String>, Vec<&Value>>::new();
    for record in records {
        buckets.entry(family_key(record)).or_default().push(record);
    }
    let mut families = Vec::with_capacity(buckets.len());
    for (key, mut family) in buckets {
        family
            .sort_by_key(|record| parse_timestamp(record["ts"].as_str().unwrap_or_default()).ok());
        let (state, basis) = family_state(&family, now, current_epoch, stale_days)?;
        let accepted = family
            .iter()
            .filter(|record| record["outcome"] != "rejected")
            .count();
        let mut report = Map::new();
        report.insert("cohort".into(), Value::String(key[0].clone()));
        report.insert(
            "evidence_namespace".into(),
            json!({
                "deployment_namespace": key[1],
                "owner_namespace": key[2],
                "project_namespace": key[3],
                "policy_namespace": key[4],
            }),
        );
        for (field, index) in [
            ("provider", 5),
            ("task_family", 6),
            ("model", 7),
            ("harness", 8),
            ("profile", 9),
            ("toolchain_epoch", 10),
        ] {
            report.insert(field.into(), Value::String(key[index].clone()));
        }
        if key[0] == "v2" {
            for (offset, field) in V2_FIELDS.iter().enumerate() {
                report.insert((*field).into(), Value::String(key[11 + offset].clone()));
            }
        }
        let full = family
            .iter()
            .filter(|record| record["gate_covered"] == true && record["critic_covered"] == true)
            .count();
        let escaped = family
            .iter()
            .filter_map(|record| record["escaped_defects"].as_u64())
            .sum::<u64>();
        let most_recent = family
            .iter()
            .filter_map(|record| parse_timestamp(record["ts"].as_str()?).ok())
            .max()
            .expect("validated nonempty family");
        report.extend(Map::from_iter([
            ("attempts".into(), json!(family.len())),
            ("full_coverage_attempts".into(), json!(full)),
            ("accepted".into(), json!(accepted)),
            (
                "accepted_first_pass".into(),
                json!(
                    family
                        .iter()
                        .filter(|record| record["outcome"] == "accepted_first_pass")
                        .count()
                ),
            ),
            (
                "accepted_after_rework".into(),
                json!(
                    family
                        .iter()
                        .filter(|record| record["outcome"] == "accepted_after_rework")
                        .count()
                ),
            ),
            ("rejected".into(), json!(family.len() - accepted)),
            (
                "accepted_ratio".into(),
                Value::Number(
                    Number::from_f64(accepted as f64 / family.len() as f64).expect("finite ratio"),
                ),
            ),
            ("escaped_defects".into(), json!(escaped)),
            ("cost_totals".into(), family_cost(&family)),
            ("money".into(), money_summary(&family)),
            (
                "most_recent_ts".into(),
                Value::String(most_recent.to_rfc3339_opts(SecondsFormat::Secs, true)),
            ),
            ("state".into(), Value::String(state.to_owned())),
            ("basis".into(), Value::String(basis)),
            (
                "routing_recommendation".into(),
                routing_recommendation(state, family.len()),
            ),
        ]));
        families.push(Value::Object(report));
    }
    let generated = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    Ok(json!({
        "schema_version": 2,
        "generated_at": generated,
        "now": generated,
        "current_toolchain_epoch": current_epoch,
        "stale_days": stale_days,
        "mechanism": {
            "mutates_policy": false,
            "mutates_routes": false,
            "mutates_prompts": false,
            "routing_owner": "sol",
            "security_lessons_do_not_change_routing": true,
        },
        "understanding_evidence": understanding_evidence(records),
        "families": families,
        "records": records.len(),
        "migration_records": records.iter().filter(|record| record.get("migrated_from_record_digest").is_some()).count(),
    }))
}

fn family_key(record: &Value) -> Vec<String> {
    let version = record["schema_version"].as_u64().unwrap_or_default();
    let mut key = vec![if version == 1 { "legacy-v1" } else { "v2" }.to_owned()];
    key.extend(NAMESPACE_FIELDS.iter().map(|field| {
        record[*field]
            .as_str()
            .unwrap_or("legacy-unnamespaced")
            .to_owned()
    }));
    key.extend(
        [
            ("provider", "legacy-unspecified"),
            ("task_family", ""),
            ("model", ""),
            ("harness", ""),
            ("profile", ""),
            ("toolchain_epoch", ""),
        ]
        .into_iter()
        .map(|(field, fallback)| record[field].as_str().unwrap_or(fallback).to_owned()),
    );
    if version == 2 {
        key.extend(
            V2_FIELDS
                .iter()
                .map(|field| record[*field].as_str().unwrap_or_default().to_owned()),
        );
    }
    key
}

fn family_state(
    family: &[&Value],
    now: DateTime<Utc>,
    current_epoch: Option<&str>,
    stale_days: u64,
) -> Result<(&'static str, String)> {
    let newest = family.last().expect("nonempty family");
    if current_epoch.is_some() && newest["toolchain_epoch"].as_str() != current_epoch {
        return Ok((
            "stale",
            "toolchain epoch no longer matches the current epoch".to_owned(),
        ));
    }
    let newest_ts = parse_timestamp(newest["ts"].as_str().expect("validated"))?;
    if now - newest_ts > Duration::days(stale_days as i64) {
        return Ok((
            "stale",
            format!("most recent evidence is older than {stale_days} days"),
        ));
    }
    let full = family
        .iter()
        .filter(|record| record["gate_covered"] == true && record["critic_covered"] == true)
        .copied()
        .collect::<Vec<_>>();
    let accepted = family
        .iter()
        .filter(|record| record["outcome"] != "rejected")
        .count();
    let accepted_full = full
        .iter()
        .filter(|record| record["outcome"] != "rejected")
        .count();
    let escaped = family
        .iter()
        .any(|record| record["escaped_defects"].as_u64().unwrap_or_default() > 0);
    let newest_clean =
        newest["escaped_defects"].as_u64() == Some(0) && newest["outcome"] != "rejected";
    if !escaped
        && full.len() >= 5
        && full.len() == family.len()
        && accepted as f64 / family.len() as f64 >= 0.8
        && newest_clean
    {
        return Ok((
            "reliable",
            ">=5 comparable attempts with full gate+critic coverage, >=80% accepted, no escaped defect, most recent evidence: no observed defect under these gates/critic".to_owned(),
        ));
    }
    if newest_clean && full.len() >= 3 && accepted_full * 2 > full.len() {
        return Ok((
            "emerging",
            format!(
                "{} full-coverage attempts, majority accepted, most recent evidence: no observed defect under these gates/critic",
                full.len()
            ),
        ));
    }
    Ok((
        "unproven",
        "fewer than 3 full-coverage attempts, no majority, or a recent escaped defect".to_owned(),
    ))
}

fn routing_recommendation(state: &str, attempts: usize) -> Value {
    let (action, reason) = if attempts < 2 {
        (
            "no_change",
            "fewer than 2 comparable records: one anecdote never changes routing".to_owned(),
        )
    } else if state == "reliable" {
        (
            "consider_reuse",
            "comparable full-coverage evidence is reliable; Root decides whether to reuse"
                .to_owned(),
        )
    } else if state == "emerging" {
        (
            "consider_promotion",
            "comparable evidence is emerging; Root decides whether a bounded promotion earns value"
                .to_owned(),
        )
    } else {
        (
            "no_change",
            format!("family is {state}; no routing change is suggested"),
        )
    };
    json!({
        "action": action,
        "prospective": true,
        "sol_owned": true,
        "versioned": true,
        "reason": reason,
    })
}

/// Money reported per classification, with its evidence coverage.
///
/// A field nobody recorded stays `null`: unknown money is never a zero total,
/// and a partial total is only readable next to the record count behind it.
fn money_summary(family: &[&Value]) -> Value {
    let mut summary = Map::new();
    for field in MONEY_FIELDS {
        let values = family
            .iter()
            .filter_map(|record| record["cost"][*field].as_f64())
            .collect::<Vec<_>>();
        let total = if values.is_empty() {
            Value::Null
        } else {
            Value::Number(Number::from_f64(values.iter().sum::<f64>()).expect("finite money total"))
        };
        let label = if *field == "provider_cost_usd" {
            "unclassified_legacy_provider_cost_usd"
        } else {
            field
        };
        summary.insert(
            label.to_owned(),
            json!({
                "records_with_value": values.len(),
                "records_without_value": family.len() - values.len(),
                "total": total,
            }),
        );
    }
    // Account utilization is a reading of the account before an attempt, not an
    // amount this family consumed. It is reported with the highest reading seen
    // and never with a total.
    for field in UTILIZATION_FIELDS {
        let values = family
            .iter()
            .filter_map(|record| record["cost"][*field].as_f64())
            .collect::<Vec<_>>();
        let maximum = values.iter().copied().fold(None::<f64>, |best, value| {
            Some(best.map_or(value, |best| best.max(value)))
        });
        summary.insert(
            (*field).to_owned(),
            json!({
                "records_with_value": values.len(),
                "records_without_value": family.len() - values.len(),
                "total": Value::Null,
                "total_state": "percentages_are_never_summed",
                "maximum_observed_percent": maximum
                    .and_then(Number::from_f64)
                    .map_or(Value::Null, Value::Number),
            }),
        );
    }
    summary.insert("records".to_owned(), json!(family.len()));
    summary.insert(
        "note".to_owned(),
        Value::String(
            "An observed API charge, a local list-price estimate and the unclassified legacy field are separate measurements and are never summed together. A null total means no record carried that evidence. The utilization fields are preflight readings of the whole account, not this family's consumption, and are never totalled.".to_owned(),
        ),
    );
    Value::Object(summary)
}

fn family_cost(family: &[&Value]) -> Value {
    let mut fields = BTreeSet::new();
    for record in family {
        if let Some(cost) = record["cost"].as_object() {
            fields.extend(cost.keys().cloned());
        }
    }
    let mut totals = Map::new();
    for field in fields {
        // Money stays in its own classified summary, never in a mixed total,
        // and an account utilization percentage is not an amount to add up.
        if MONEY_FIELDS.contains(&field.as_str()) || UTILIZATION_FIELDS.contains(&field.as_str()) {
            continue;
        }
        if COST_INTEGER_FIELDS.contains(&field.as_str()) {
            let total = family
                .iter()
                .filter_map(|record| record["cost"][&field].as_u64())
                .sum::<u64>();
            totals.insert(field, json!(total));
        } else if COST_NUMBER_FIELDS.contains(&field.as_str()) {
            let mut values = family
                .iter()
                .filter_map(|record| record["cost"][&field].as_f64())
                .collect::<Vec<_>>();
            values.sort_by(f64::total_cmp);
            let (sum, compensation) = values.into_iter().fold((0.0, 0.0), |(sum, c), value| {
                let next = sum + value;
                let correction = if sum.abs() >= value.abs() {
                    (sum - next) + value
                } else {
                    (value - next) + sum
                };
                (next, c + correction)
            });
            totals.insert(
                field,
                Value::Number(Number::from_f64(sum + compensation).expect("finite cost")),
            );
        }
    }
    Value::Object(totals)
}

fn understanding_evidence(records: &[Value]) -> Value {
    let statuses = ["aligned", "conflict", "needs_context"];
    let verdicts = ["accept", "rebrief", "stop"];
    let mut matrix = Map::new();
    for status in statuses {
        matrix.insert(
            status.into(),
            json!(
                verdicts
                    .into_iter()
                    .map(|verdict| (verdict, 0_u64))
                    .collect::<BTreeMap<_, _>>()
            ),
        );
    }
    let evidence = records
        .iter()
        .filter(|record| record.get("understanding").is_some())
        .collect::<Vec<_>>();
    let mut route_mismatches = BTreeMap::<Vec<String>, u64>::new();
    let mut cross_route = BTreeMap::<Vec<String>, BTreeSet<String>>::new();
    for record in &evidence {
        let understanding = &record["understanding"];
        if let (Some(status), Some(verdict)) = (
            understanding["initial_status"].as_str(),
            understanding["sol_verdict"].as_str(),
        ) {
            let count = matrix
                .get_mut(status)
                .and_then(Value::as_object_mut)
                .and_then(|row| row.get_mut(verdict))
                .and_then(|value| value.as_u64())
                .unwrap_or_default()
                + 1;
            matrix[status][verdict] = json!(count);
        }
        for category in understanding["mismatch_categories"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let route_key = vec![
                record["model"].as_str().unwrap_or_default().to_owned(),
                record["harness"].as_str().unwrap_or_default().to_owned(),
                record["profile"].as_str().unwrap_or_default().to_owned(),
                understanding["runtime_host_route_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                understanding["task_role"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                category.to_owned(),
            ];
            *route_mismatches.entry(route_key).or_default() += 1;
            let pattern = vec![
                understanding["task_role"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                understanding["packet_digest"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                category.to_owned(),
            ];
            cross_route.entry(pattern).or_default().insert(
                understanding["runtime_host_route_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
        }
    }
    let intent = evidence
        .iter()
        .filter(|record| {
            record["understanding"]["mismatch_categories"]
                .as_array()
                .is_some_and(|categories| {
                    categories.iter().any(|category| {
                        matches!(
                            category.as_str(),
                            Some("goal" | "outcome_vs_artifact" | "intended_use")
                        )
                    })
                })
        })
        .collect::<Vec<_>>();
    json!({
        "records": evidence.len(),
        "initial_status_by_sol_verdict": matrix,
        "false_alignment": evidence.iter().filter(|record| record["understanding"]["initial_status"] == "aligned" && matches!(record["understanding"]["sol_verdict"].as_str(), Some("rebrief" | "stop"))).count(),
        "pre_execution_oracle_mismatches": evidence.iter().filter(|record| {
            record["understanding"]["mismatch_categories"].as_array().is_some_and(|categories| categories.iter().any(|category| matches!(category.as_str(), Some("acceptance" | "evidence"))))
                && matches!(record["understanding"]["sol_verdict"].as_str(), Some("rebrief" | "stop"))
        }).count(),
        "intent_mismatch_downstream": {
            "records": intent.len(),
            "accepted_after_rework": intent.iter().filter(|record| record["outcome"] == "accepted_after_rework").count(),
            "escaped_defects": intent.iter().filter_map(|record| record["escaped_defects"].as_u64()).sum::<u64>(),
        },
        "per_route_model_mismatches": route_mismatches.into_iter().map(|(key, count)| json!({
            "model": key[0], "harness": key[1], "profile": key[2],
            "runtime_host_route_id": key[3], "task_role": key[4],
            "mismatch_category": key[5], "count": count,
        })).collect::<Vec<_>>(),
        "cross_route_candidate_patterns": cross_route.into_iter().filter(|(_, routes)| routes.len() > 1).map(|(key, routes)| json!({
            "task_role": key[0], "packet_digest": key[1],
            "mismatch_category": key[2], "runtime_host_route_ids": routes,
        })).collect::<Vec<_>>(),
        "cost": {
            "records_with_cost": evidence.iter().filter(|record| record.get("cost").is_some()).count(),
            "understanding_s": evidence.iter().filter_map(|record| record["cost"]["understanding_s"].as_f64()).sum::<f64>(),
            "input_tokens": evidence.iter().filter_map(|record| record["cost"]["understanding_input_tokens"].as_u64()).sum::<u64>(),
            "output_tokens": evidence.iter().filter_map(|record| record["cost"]["understanding_output_tokens"].as_u64()).sum::<u64>(),
        },
        "mutates_policy": false,
        "promotion_owner": "sol",
    })
}

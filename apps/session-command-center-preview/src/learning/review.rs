//! Root-adjudicated reviewer records and a routing-neutral scorecard.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;

use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::NamedTempFile;

use crate::models;

use super::{LearningCycle, LearningError, Result};

/// Review-specific refusals are distinct from input and I/O errors at the CLI.
#[derive(Debug, thiserror::Error)]
pub enum ReviewError {
    /// An existing record conflicts, or a stored review is malformed.
    #[error("{0}")]
    Refused(String),
    /// Input validation or an I/O operation failed.
    #[error(transparent)]
    Other(#[from] LearningError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewDocument {
    schema: String,
    review_id: String,
    date: String,
    subject: String,
    ground_truth: String,
    truth_findings: Vec<String>,
    reviewers: Vec<Reviewer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reviewer {
    family: String,
    model: String,
    effort: String,
    harness: String,
    minutes: Option<f64>,
    cost_note: Option<String>,
    findings: Vec<Finding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    id: String,
    matches: Option<String>,
    verdict: String,
}

fn invalid(message: impl Into<String>) -> LearningError {
    LearningError::Contract(message.into())
}

fn require_keys(value: &Value, keys: &[&str], location: &str) -> Result<()> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(format!("{location} must be an object")))?;
    for key in keys {
        if !object.contains_key(*key) {
            return Err(invalid(format!("{location}.{key} is required")));
        }
    }
    Ok(())
}

fn require_type(value: &Value, location: &str, valid: bool, expected: &str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(invalid(format!(
            "{location} must be {expected}; got {value}"
        )))
    }
}

fn parse(bytes: &[u8]) -> Result<ReviewDocument> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| invalid(format!("review JSON: {error}")))?;
    require_keys(
        &value,
        &[
            "schema",
            "review_id",
            "date",
            "subject",
            "ground_truth",
            "truth_findings",
            "reviewers",
        ],
        "review",
    )?;
    for key in ["schema", "review_id", "date", "subject", "ground_truth"] {
        require_type(&value[key], key, value[key].is_string(), "a string")?;
    }
    require_type(
        &value["truth_findings"],
        "truth_findings",
        value["truth_findings"].is_array(),
        "an array",
    )?;
    for truth in value["truth_findings"].as_array().expect("checked array") {
        require_type(truth, "truth_findings ID", truth.is_string(), "a string")?;
    }
    require_type(
        &value["reviewers"],
        "reviewers",
        value["reviewers"].is_array(),
        "an array",
    )?;
    if let Some(reviewers) = value["reviewers"].as_array() {
        for (index, reviewer) in reviewers.iter().enumerate() {
            let location = format!("reviewers[{index}]");
            require_keys(
                reviewer,
                &[
                    "family",
                    "model",
                    "effort",
                    "harness",
                    "minutes",
                    "cost_note",
                    "findings",
                ],
                &location,
            )?;
            for key in ["family", "model", "effort", "harness"] {
                require_type(
                    &reviewer[key],
                    &format!("{location}.{key}"),
                    reviewer[key].is_string(),
                    "a string",
                )?;
            }
            require_type(
                &reviewer["minutes"],
                &format!("{location}.minutes"),
                reviewer["minutes"].is_null() || reviewer["minutes"].is_number(),
                "a number or null",
            )?;
            require_type(
                &reviewer["cost_note"],
                &format!("{location}.cost_note"),
                reviewer["cost_note"].is_null() || reviewer["cost_note"].is_string(),
                "a string or null",
            )?;
            require_type(
                &reviewer["findings"],
                &format!("{location}.findings"),
                reviewer["findings"].is_array(),
                "an array",
            )?;
            if let Some(findings) = reviewer["findings"].as_array() {
                for (finding_index, finding) in findings.iter().enumerate() {
                    require_keys(
                        finding,
                        &["id", "matches", "verdict"],
                        &format!("{location}.findings[{finding_index}]"),
                    )?;
                    for key in ["id", "verdict"] {
                        require_type(
                            &finding[key],
                            &format!("{location}.findings[{finding_index}].{key}"),
                            finding[key].is_string(),
                            "a string",
                        )?;
                    }
                    require_type(
                        &finding["matches"],
                        &format!("{location}.findings[{finding_index}].matches"),
                        finding["matches"].is_null() || finding["matches"].is_string(),
                        "a string or null",
                    )?;
                }
            }
        }
    }
    let review: ReviewDocument =
        serde_json::from_slice(bytes).map_err(|error| invalid(format!("review field: {error}")))?;
    validate(&review)?;
    Ok(review)
}

fn validate(review: &ReviewDocument) -> Result<()> {
    if review.schema != "scalens-review-v1" {
        return Err(invalid("schema must be scalens-review-v1"));
    }
    let id = review.review_id.as_bytes();
    if id.is_empty()
        || id.len() > 80
        || !id[0].is_ascii_lowercase() && !id[0].is_ascii_digit()
        || !id[1..].iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
    {
        return Err(invalid("review_id must match [a-z0-9][a-z0-9._-]{0,79}"));
    }
    let date = review.date.as_bytes();
    if date.len() != 10
        || !date.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 4 | 7) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
        || NaiveDate::parse_from_str(&review.date, "%Y-%m-%d").is_err()
    {
        return Err(invalid("date must be YYYY-MM-DD"));
    }
    if review.subject.chars().count() > 200 {
        return Err(invalid("subject must be at most 200 characters"));
    }
    if review.ground_truth != "root_verified" {
        return Err(invalid("ground_truth must be root_verified"));
    }
    let mut truths = BTreeSet::new();
    for truth in &review.truth_findings {
        if truth.is_empty() || !truths.insert(truth.as_str()) {
            return Err(invalid("truth_findings IDs must be nonempty and unique"));
        }
    }
    if review.reviewers.is_empty() {
        return Err(invalid("reviewers must contain at least one reviewer"));
    }
    let mut identities = BTreeSet::new();
    for reviewer in &review.reviewers {
        if models::registry().family(&reviewer.family).is_none() {
            return Err(invalid(format!(
                "reviewers.family is not in modelFamilies: {}",
                reviewer.family
            )));
        }
        if reviewer.model.trim().is_empty() || reviewer.model != reviewer.model.trim() {
            return Err(invalid("reviewers.model must be an exact ID or unknown"));
        }
        if !matches!(
            reviewer.effort.as_str(),
            "low" | "medium" | "high" | "xhigh" | "max" | "unknown"
        ) {
            return Err(invalid("reviewers.effort is invalid"));
        }
        if !matches!(
            reviewer.harness.as_str(),
            "claude-code" | "codex-cli" | "opencode-cli" | "unknown"
        ) {
            return Err(invalid("reviewers.harness is invalid"));
        }
        if reviewer
            .minutes
            .is_some_and(|minutes| !minutes.is_finite() || minutes < 0.0)
        {
            return Err(invalid("reviewers.minutes must be non-negative or null"));
        }
        if reviewer
            .cost_note
            .as_ref()
            .is_some_and(|note| note.chars().count() > 200)
        {
            return Err(invalid(
                "reviewers.cost_note must be at most 200 characters",
            ));
        }
        if !identities.insert((&reviewer.family, &reviewer.model, &reviewer.effort)) {
            return Err(invalid("reviewers family/model/effort must be unique"));
        }
        let mut confirmed = BTreeSet::new();
        for finding in &reviewer.findings {
            if finding.id.is_empty() {
                return Err(invalid("reviewers.findings.id must be nonempty"));
            }
            match finding.verdict.as_str() {
                "confirmed" => {
                    let Some(id) = finding.matches.as_deref() else {
                        return Err(invalid(
                            "reviewers.findings.matches is required for confirmed",
                        ));
                    };
                    if !truths.contains(id) {
                        return Err(invalid(
                            "reviewers.findings.matches must name a truth_findings ID",
                        ));
                    }
                    if !confirmed.insert(id) {
                        return Err(invalid(
                            "reviewers.findings.matches repeats a confirmed truth ID",
                        ));
                    }
                }
                "false" | "plausible" => {
                    if finding.matches.is_some() {
                        return Err(invalid(
                            "reviewers.findings.matches must be null for false or plausible",
                        ));
                    }
                }
                _ => return Err(invalid("reviewers.findings.verdict is invalid")),
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Totals {
    reviews: usize,
    confirmed: usize,
    false_count: usize,
    plausible: usize,
    missed: usize,
    minutes: Vec<f64>,
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        values[middle - 1] + (values[middle] - values[middle - 1]) / 2.0
    } else {
        values[middle]
    })
}

fn ratio(numerator: usize, denominator: usize) -> Option<f64> {
    (denominator != 0).then(|| numerator as f64 / denominator as f64)
}

impl LearningCycle {
    /// Validate and atomically store one Root-verified review without replacing an existing ID.
    pub fn record_review(&self, path: &Path) -> std::result::Result<Value, ReviewError> {
        let bytes = fs::read(path).map_err(|source| LearningError::Io {
            action: "read review",
            path: path.to_path_buf(),
            source,
        })?;
        let review = parse(&bytes)?;
        let directory = self.root().join("reviews");
        fs::create_dir_all(&directory).map_err(|source| LearningError::Io {
            action: "create review directory",
            path: directory.clone(),
            source,
        })?;
        let target = directory.join(format!("{}.json", review.review_id));
        let existing = || -> Result<Option<Vec<u8>>> {
            match fs::read(&target) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(source) => Err(LearningError::Io {
                    action: "read stored review",
                    path: target.clone(),
                    source,
                }),
            }
        };
        if let Some(saved) = existing()? {
            if saved == bytes {
                return Ok(json!({"review_id": review.review_id, "status": "unchanged"}));
            }
            return Err(ReviewError::Refused(format!(
                "review_id {} already exists with different bytes: {}",
                review.review_id,
                target.display()
            )));
        }
        let mut temporary =
            NamedTempFile::new_in(&directory).map_err(|source| LearningError::Io {
                action: "create temporary review",
                path: directory.clone(),
                source,
            })?;
        temporary
            .write_all(&bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(|source| LearningError::Io {
                action: "write temporary review",
                path: temporary.path().to_path_buf(),
                source,
            })?;
        match temporary.persist_noclobber(&target) {
            Ok(_) => Ok(json!({"review_id": review.review_id, "status": "stored"})),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
                if existing()?.as_deref() == Some(bytes.as_slice()) {
                    Ok(json!({"review_id": review.review_id, "status": "unchanged"}))
                } else {
                    Err(ReviewError::Refused(format!(
                        "review_id {} already exists with different bytes: {}",
                        review.review_id,
                        target.display()
                    )))
                }
            }
            Err(error) => Err(LearningError::Io {
                action: "store review",
                path: target,
                source: error.error,
            }
            .into()),
        }
    }

    /// Aggregate stored reviews by model family and effort without changing a route.
    pub fn review_panel(&self) -> std::result::Result<Value, ReviewError> {
        let directory = self.root().join("reviews");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
                return Ok(
                    json!({"schema": "scalens-review-panel-v1", "reviews": 0, "note": "This view never changes routing.", "rows": []}),
                );
            }
            Err(source) => {
                return Err(LearningError::Io {
                    action: "read review directory",
                    path: directory,
                    source,
                }
                .into());
            }
        };
        let mut totals = BTreeMap::<(String, String), Totals>::new();
        let mut reviews = 0;
        for entry in entries {
            let entry = entry.map_err(|source| LearningError::Io {
                action: "read review directory entry",
                path: directory.clone(),
                source,
            })?;
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let bytes = fs::read(&path).map_err(|source| LearningError::Io {
                action: "read stored review",
                path: path.clone(),
                source,
            })?;
            let review = parse(&bytes).map_err(|error| {
                ReviewError::Refused(format!(
                    "malformed stored review {}: {error}",
                    path.display()
                ))
            })?;
            if path.file_name().and_then(|name| name.to_str())
                != Some(format!("{}.json", review.review_id).as_str())
            {
                return Err(ReviewError::Refused(format!(
                    "malformed stored review {}: review_id does not match file name",
                    path.display()
                )));
            }
            reviews += 1;
            for reviewer in &review.reviewers {
                let row = totals
                    .entry((reviewer.family.clone(), reviewer.effort.clone()))
                    .or_default();
                row.reviews += 1;
                let confirmed = reviewer
                    .findings
                    .iter()
                    .filter(|finding| finding.verdict == "confirmed")
                    .count();
                row.confirmed += confirmed;
                row.false_count += reviewer
                    .findings
                    .iter()
                    .filter(|finding| finding.verdict == "false")
                    .count();
                row.plausible += reviewer
                    .findings
                    .iter()
                    .filter(|finding| finding.verdict == "plausible")
                    .count();
                row.missed += review.truth_findings.len() - confirmed;
                if let Some(minutes) = reviewer.minutes {
                    row.minutes.push(minutes);
                }
            }
        }
        let rows: Vec<Value> = totals
            .into_iter()
            .map(|((family, effort), mut row)| {
                let median_minutes = median(&mut row.minutes);
                json!({
                    "family": family, "effort": effort, "reviews": row.reviews,
                    "confirmed": row.confirmed, "false": row.false_count,
                    "plausible": row.plausible, "missed": row.missed,
                    "recall": ratio(row.confirmed, row.confirmed + row.missed),
                    "precision": ratio(row.confirmed, row.confirmed + row.false_count),
                    "median_minutes": median_minutes,
                })
            })
            .collect();
        Ok(
            json!({"schema": "scalens-review-panel-v1", "reviews": reviews, "note": "This view never changes routing.", "rows": rows}),
        )
    }
}

/// Render the read-only review panel as a Markdown table.
pub fn review_panel_markdown(panel: &Value) -> String {
    fn cell(value: &Value) -> String {
        match value.as_f64() {
            Some(number) => format!("{number:.3}"),
            None => "n/a".to_owned(),
        }
    }
    let mut output = format!(
        "# Review panel: {} reviews\n\nThis view never changes routing.\n\n| Family | Effort | Reviews | Confirmed | False | Plausible | Missed | Recall | Precision | Median minutes |\n| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        panel["reviews"]
    );
    for row in panel["rows"].as_array().into_iter().flatten() {
        output.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row["family"].as_str().unwrap_or_default(),
            row["effort"].as_str().unwrap_or_default(),
            row["reviews"],
            row["confirmed"],
            row["false"],
            row["plausible"],
            row["missed"],
            cell(&row["recall"]),
            cell(&row["precision"]),
            cell(&row["median_minutes"])
        ));
    }
    output
}

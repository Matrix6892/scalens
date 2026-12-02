use super::types::ReceiptDigest;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq, Serialize, Deserialize)]
pub enum Severity {
    P0,
    P1,
    P2,
    P3,
    P4,
}

#[derive(Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    #[serde(alias = "location")]
    pub file_line: Option<String>,
    pub counterexample: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub quote: Option<String>,
    pub repro_cmd: Option<String>,
    pub decision_changed: Option<Impact>,
    pub root_cause: Option<String>,
    pub fix_cost_mins: Option<u64>,
    pub value_score: Option<f64>,
    pub criterion_id: Option<String>,
    pub fixture_hash: Option<String>,
    pub proof_receipt_sha256: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Impact {
    Flag(bool),
    Detail(String),
}

fn concrete(s: &str) -> bool {
    !matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "" | "none"
            | "unknown"
            | "n/a"
            | "false"
            | "no"
            | "tbd"
            | "todo"
            | "fixture"
            | "example"
            | "sample"
            | "test"
            | "placeholder"
            | "mock"
            | "dummy"
    )
}

fn concrete_counterexample(s: &str) -> bool {
    s.trim().chars().count() >= 12 && s.split_whitespace().nth(1).is_some() && concrete(s)
}

fn fixture_key(f: &Finding) -> Option<(String, String)> {
    let id = f.criterion_id.as_deref()?.trim();
    let fixture = f.fixture_hash.as_deref()?.trim();
    (concrete(id) && concrete(fixture)).then(|| (id.to_owned(), fixture.to_ascii_lowercase()))
}

fn cut(f: &Finding) -> Option<&'static str> {
    let proof = f.counterexample.as_deref().or(f.evidence.as_deref()).or(f.quote.as_deref());
    if !proof.is_some_and(concrete_counterexample) {
        return Some("missing_counterexample");
    }
    match &f.decision_changed {
        Some(Impact::Flag(true)) => None,
        Some(Impact::Detail(s)) if concrete(s) => None,
        _ => Some("no_decision_impact"),
    }
}

fn has_proof(f: &Finding) -> bool {
    f.proof_receipt_sha256.as_deref().is_some_and(|d| d.parse::<ReceiptDigest>().is_ok())
}

fn promote_proof(kept: &mut [Finding], target_id: &str, proof: Option<String>, verified: &mut usize) {
    let Some(digest) = proof.filter(|d| d.parse::<ReceiptDigest>().is_ok()) else {
        return;
    };
    if let Some(entry) = kept.iter_mut().find(|item| item.id == target_id)
        && !has_proof(entry)
    {
        entry.proof_receipt_sha256 = Some(digest);
        *verified += 1;
    }
}

fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| has_proof(b).cmp(&has_proof(a)))
            .then_with(|| b.value_score.unwrap_or(0.).total_cmp(&a.value_score.unwrap_or(0.)))
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[derive(Serialize)]
pub struct TriageReport {
    kept: Vec<Finding>,
    cut: Vec<Cut>,
    merged: Vec<Merge>,
    verified_regressions: usize,
    paranoia_cut_count: usize,
    discretionary_cap_count: usize,
}

#[derive(Serialize)]
struct Cut {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    decision: Option<&'static str>,
    reason: &'static str,
}

#[derive(Serialize)]
struct Merge {
    id: String,
    merged_into: String,
}

pub fn triage(mut findings: Vec<Finding>, max: usize) -> Result<TriageReport, String> {
    sort_findings(&mut findings);
    let mut ids = BTreeSet::new();
    let mut groups: BTreeMap<String, String> = BTreeMap::new();
    let mut fixtures: BTreeMap<(String, String), String> = BTreeMap::new();
    let (mut kept, mut cuts, mut merged) = (Vec::new(), Vec::new(), Vec::new());
    let (mut discretionary, mut verified_regressions) = (0, 0);
    for f in findings {
        if f.id.trim().is_empty() || !ids.insert(f.id.clone()) {
            return Err("empty or duplicate finding id".into());
        }
        if let Some(reason) = cut(&f) {
            cuts.push(Cut { id: f.id, decision: Some("PARANOIA_CUT"), reason });
            continue;
        }
        let root = f.root_cause.as_deref().map(str::trim).filter(|s| concrete(s));
        let fixture = fixture_key(&f);
        let duplicate = root
            .and_then(|r| groups.get(r))
            .or_else(|| fixture.as_ref().and_then(|key| fixtures.get(key)))
            .cloned();
        if let Some(id) = duplicate {
            promote_proof(&mut kept, &id, f.proof_receipt_sha256, &mut verified_regressions);
            merged.push(Merge { id: f.id, merged_into: id });
            continue;
        }
        if f.severity != Severity::P0 {
            if discretionary >= max && f.value_score.unwrap_or(0.) < 0.8 {
                cuts.push(Cut { id: f.id, decision: None, reason: "discretionary_cap" });
                continue;
            }
            discretionary += 1;
        }
        if let Some(r) = root {
            groups.insert(r.to_owned(), f.id.clone());
        }
        if let Some(key) = fixture {
            fixtures.insert(key, f.id.clone());
        }
        verified_regressions += usize::from(has_proof(&f));
        kept.push(f);
    }
    let paranoia_cut_count = cuts.iter().filter(|c| c.decision.is_some()).count();
    let discretionary_cap_count = cuts.len() - paranoia_cut_count;
    Ok(TriageReport { kept, cut: cuts, merged, verified_regressions, paranoia_cut_count, discretionary_cap_count })
}

fn de_some_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

fn de_some_findings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<RawFinding>>, D::Error> {
    Vec::<RawFinding>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
struct RawFinding {
    #[serde(default, deserialize_with = "de_some_string")]
    id: Option<String>,
    severity: Severity,
    #[serde(alias = "location")]
    file_line: Option<String>,
    counterexample: Option<String>,
    #[serde(default)]
    evidence: Option<String>,
    #[serde(default)]
    quote: Option<String>,
    repro_cmd: Option<String>,
    decision_changed: Option<Impact>,
    root_cause: Option<String>,
    fix_cost_mins: Option<u64>,
    value_score: Option<f64>,
    criterion_id: Option<String>,
    fixture_hash: Option<String>,
    proof_receipt_sha256: Option<String>,
}

#[derive(Deserialize)]
struct ReviewObject {
    #[serde(default, deserialize_with = "de_some_findings")]
    findings: Option<Vec<RawFinding>>,
    #[serde(default, deserialize_with = "de_some_findings")]
    defects: Option<Vec<RawFinding>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ReviewInput {
    Array(Vec<RawFinding>),
    Object(ReviewObject),
}

pub fn parse_review(bytes: &[u8]) -> Result<Vec<Finding>, String> {
    let raw = match serde_json::from_slice::<ReviewInput>(bytes).map_err(|e| e.to_string())? {
        ReviewInput::Array(rows) => rows,
        ReviewInput::Object(obj) => obj.findings.or(obj.defects).ok_or("missing findings")?,
    };
    Ok(raw
        .into_iter()
        .enumerate()
        .map(|(i, r)| Finding {
            id: r.id.unwrap_or_else(|| format!("F-{:02}", i + 1)),
            severity: r.severity,
            file_line: r.file_line,
            counterexample: r.counterexample,
            evidence: r.evidence,
            quote: r.quote,
            repro_cmd: r.repro_cmd,
            decision_changed: r.decision_changed,
            root_cause: r.root_cause,
            fix_cost_mins: r.fix_cost_mins,
            value_score: r.value_score,
            criterion_id: r.criterion_id,
            fixture_hash: r.fixture_hash,
            proof_receipt_sha256: r.proof_receipt_sha256,
        })
        .collect())
}

pub fn validate_review(bytes: &[u8]) -> Result<(), String> {
    triage(parse_review(bytes)?, 0).map(|_| ())
}

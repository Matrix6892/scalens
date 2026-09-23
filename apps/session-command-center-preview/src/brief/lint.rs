//! Deterministic brief lint: brief-writing lessons that became checks.
//!
//! A versioned, Root-owned rule file ([`RULES_PATH`]) states each lesson as
//! predicates over the brief text. A rule applies to one brief kind or to
//! `any`; every check is a regular expression evaluated over the whole text or
//! over its lines, so the same brief and the same rules always produce the same
//! findings. Lint reads the brief and the rules only: it never rewrites the
//! brief, never dispatches work and never changes a route.
//!
//! A rule may name the advisory cards it replaces (`covers_cards`). A covered
//! card costs no Worker context: `learning experience-prepare` leaves it out of
//! the brief text and reports the rule that checks it instead.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde_json::{Map, Value, json};

use super::{Result, contract, sha256_bytes};

/// The rule file schema this reader understands.
pub const RULES_SCHEMA_VERSION: u64 = 1;
/// The shipped rule file, relative to the repository root.
pub const RULES_PATH: &str = "plugins/scalens/assets/brief-lint-rules.json";
/// The brief kinds a rule may apply to; `any` applies to every kind.
pub const KINDS: [&str; 4] = ["bridge-job", "codex-cell", "opencode-cell", "docs-only"];
pub const ANY: &str = "any";

const MAX_RULES_BYTES: usize = 256 * 1024;
const MAX_BRIEF_BYTES: usize = 1024 * 1024;
const MAX_RULES: usize = 128;
const MAX_CHECKS: usize = 8;
const MAX_TEXT: usize = 600;
const MAX_LIST: usize = 16;
const MAX_ID: usize = 200;
const EXCERPT_CHARS: usize = 120;

const FILE_FIELDS: [&str; 5] = [
    "schema_version",
    "rules_version",
    "owner",
    "description",
    "rules",
];
const RULE_FIELDS: [&str; 7] = [
    "id",
    "applies_to",
    "checks",
    "message",
    "evidence",
    "origin",
    "covers_cards",
];

/// One predicate of a rule.
#[derive(Clone, Debug)]
enum Check {
    /// The whole brief must match.
    Require { pattern: Regex },
    /// No line may match, except a line that also matches `unless`.
    Forbid {
        pattern: Regex,
        unless: Option<Regex>,
    },
    /// Every `value` captured on a line must match `must_match`.
    Value { pattern: Regex, must_match: Regex },
    /// A `token` captured on one line must not appear literally on another
    /// line that matches `conflict_line`.
    Conflict {
        pattern: Regex,
        conflict_line: Regex,
    },
}

impl Check {
    const fn kind(&self) -> &'static str {
        match self {
            Self::Require { .. } => "require",
            Self::Forbid { .. } => "forbid",
            Self::Value { .. } => "value",
            Self::Conflict { .. } => "capture",
        }
    }
}

#[derive(Clone, Debug)]
struct CheckSpec {
    check: Check,
    why: String,
}

/// One Root-owned rule.
#[derive(Clone, Debug)]
pub struct Rule {
    pub id: String,
    pub applies_to: String,
    pub message: String,
    /// Experience IDs of the observations this rule was distilled from.
    pub evidence: Vec<String>,
    /// Where the lesson came from, for a reader without the store.
    pub origin: String,
    pub covers_cards: Vec<String>,
    checks: Vec<CheckSpec>,
}

/// A validated rule file.
#[derive(Clone, Debug)]
pub struct Rules {
    pub rules_version: u64,
    /// SHA-256 of the exact file bytes, so a report names the rules it used.
    pub digest: String,
    pub rules: Vec<Rule>,
}

/// One lint finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: String,
    pub check: usize,
    pub check_kind: &'static str,
    pub line: Option<usize>,
    pub excerpt: Option<String>,
    pub message: String,
    pub why: String,
    pub evidence: Vec<String>,
    pub origin: String,
}

/// The result of linting one brief.
#[derive(Clone, Debug)]
pub struct Report {
    pub rules_version: u64,
    pub rules_digest: String,
    pub kinds: Vec<String>,
    pub applied: Vec<String>,
    pub findings: Vec<Finding>,
}

impl Rules {
    /// Parses and validates a rule file. Every rule is checked, including rules
    /// no kind would select, so a broken rule never waits silently.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_RULES_BYTES {
            return Err(contract(format!(
                "brief lint rules exceed {MAX_RULES_BYTES} bytes"
            )));
        }
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|error| contract(format!("brief lint rules are not JSON: {error}")))?;
        let file = closed(&value, "rules", &FILE_FIELDS, &["description"])?;
        if file["schema_version"].as_u64() != Some(RULES_SCHEMA_VERSION) {
            return Err(contract(format!(
                "rules.schema_version must be {RULES_SCHEMA_VERSION}"
            )));
        }
        let rules_version = file["rules_version"]
            .as_u64()
            .filter(|version| *version >= 1)
            .ok_or_else(|| contract("rules.rules_version must be a positive integer"))?;
        if file["owner"].as_str() != Some("root") {
            return Err(contract(
                "rules.owner must be root: the rule file is Root-owned and never Worker-writable",
            ));
        }
        if let Some(description) = file.get("description") {
            text(description, "rules.description", MAX_TEXT)?;
        }
        let items = file["rules"]
            .as_array()
            .filter(|items| items.len() <= MAX_RULES)
            .ok_or_else(|| {
                contract(format!(
                    "rules.rules must be an array of at most {MAX_RULES}"
                ))
            })?;
        let mut rules = Vec::with_capacity(items.len());
        let mut ids = BTreeSet::new();
        let mut covered: BTreeMap<String, String> = BTreeMap::new();
        for (index, item) in items.iter().enumerate() {
            let rule = parse_rule(item, &format!("rules.rules[{index}]"))?;
            if !ids.insert(rule.id.clone()) {
                return Err(contract(format!("rule id {} is repeated", rule.id)));
            }
            for card in &rule.covers_cards {
                if let Some(other) = covered.insert(card.clone(), rule.id.clone()) {
                    return Err(contract(format!(
                        "card {card} is covered by both rule {other} and rule {}",
                        rule.id
                    )));
                }
            }
            rules.push(rule);
        }
        Ok(Self {
            rules_version,
            digest: sha256_bytes(bytes),
            rules,
        })
    }

    /// Card identifier → the rule that checks it.
    pub fn card_coverage(&self) -> BTreeMap<String, String> {
        self.rules
            .iter()
            .flat_map(|rule| {
                rule.covers_cards
                    .iter()
                    .map(|card| (card.clone(), rule.id.clone()))
            })
            .collect()
    }

    /// Lints one brief for the declared kinds. `kinds` holds brief kinds or
    /// `any`; rules for `any` always apply.
    pub fn lint(&self, brief: &[u8], kinds: &[String]) -> Result<Report> {
        let kinds = normalized_kinds(kinds)?;
        if brief.len() > MAX_BRIEF_BYTES {
            return Err(contract(format!("brief exceeds {MAX_BRIEF_BYTES} bytes")));
        }
        let text = std::str::from_utf8(brief)
            .map_err(|error| contract(format!("brief is not UTF-8: {error}")))?;
        let lines: Vec<&str> = text.lines().collect();
        let mut applied = Vec::new();
        let mut findings = Vec::new();
        for rule in &self.rules {
            if rule.applies_to != ANY && !kinds.contains(&rule.applies_to) {
                continue;
            }
            applied.push(rule.id.clone());
            for (index, spec) in rule.checks.iter().enumerate() {
                for (line, excerpt) in violations(&spec.check, text, &lines) {
                    findings.push(Finding {
                        rule_id: rule.id.clone(),
                        check: index,
                        check_kind: spec.check.kind(),
                        line,
                        excerpt,
                        message: rule.message.clone(),
                        why: spec.why.clone(),
                        evidence: rule.evidence.clone(),
                        origin: rule.origin.clone(),
                    });
                }
            }
        }
        Ok(Report {
            rules_version: self.rules_version,
            rules_digest: self.digest.clone(),
            kinds,
            applied,
            findings,
        })
    }
}

impl Report {
    pub fn clean(&self) -> bool {
        self.findings.is_empty()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "schema_version": RULES_SCHEMA_VERSION,
            "rules_version": self.rules_version,
            "rules_digest": self.rules_digest,
            "kinds": self.kinds,
            "applied_rules": self.applied,
            "clean": self.clean(),
            "findings": self.findings.iter().map(|finding| json!({
                "rule_id": finding.rule_id,
                "check": finding.check,
                "check_kind": finding.check_kind,
                "line": finding.line,
                "excerpt": finding.excerpt,
                "message": finding.message,
                "why": finding.why,
                "evidence": finding.evidence,
                "origin": finding.origin,
            })).collect::<Vec<_>>(),
            "policy_effect": "none",
        })
    }

    /// Compact text for Root: one line when clean; otherwise each fired rule
    /// once with its message and evidence, then one line per violated check.
    pub fn to_text(&self, label: &str) -> String {
        let summary = if self.clean() {
            "clean".to_owned()
        } else {
            format!("{} finding(s)", self.findings.len())
        };
        let mut out = format!(
            "brief lint: {summary} in {label} (kinds {}; rules v{}: {} applied)\n",
            self.kinds.join(","),
            self.rules_version,
            self.applied.len()
        );
        let mut previous: Option<&str> = None;
        for finding in &self.findings {
            if previous != Some(finding.rule_id.as_str()) {
                let evidence = if finding.evidence.is_empty() {
                    format!("none cited yet; origin: {}", finding.origin)
                } else {
                    finding.evidence.join(", ")
                };
                out.push_str(&format!(
                    "- {}: {}\n  evidence: {evidence}\n",
                    finding.rule_id, finding.message
                ));
                previous = Some(finding.rule_id.as_str());
            }
            let place = finding
                .line
                .map_or_else(|| "whole brief".to_owned(), |line| format!("line {line}"));
            match &finding.excerpt {
                Some(excerpt) => out.push_str(&format!(
                    "  [{} #{}] {place}: {} | {excerpt}\n",
                    finding.check_kind, finding.check, finding.why
                )),
                None => out.push_str(&format!(
                    "  [{} #{}] {place}: {}\n",
                    finding.check_kind, finding.check, finding.why
                )),
            }
        }
        out
    }
}

/// A proposed rule for Root to complete and add. The skeleton is deliberately
/// incomplete: an empty `checks` list fails validation until Root writes the
/// predicate, so a candidate can never be pasted in as a working rule.
pub fn rule_candidate(lesson: &str, applies_to: &str, evidence: &str) -> Value {
    let mut slug = String::new();
    for character in lesson.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    let id = if slug.len() >= 3 && slug.as_bytes()[0].is_ascii_lowercase() {
        format!("candidate-{slug}")
    } else {
        format!("candidate-{}", &sha256_bytes(lesson.as_bytes())[..12])
    };
    json!({
        "id": id,
        "applies_to": applies_to,
        "checks": [],
        "message": lesson,
        "evidence": [evidence],
        "origin": format!("learning capture lesson of {evidence}"),
        "covers_cards": [],
    })
}

// ------------------------------------------------------------- evaluation ---

type Violation = (Option<usize>, Option<String>);

fn violations(check: &Check, text: &str, lines: &[&str]) -> Vec<Violation> {
    let mut out = Vec::new();
    match check {
        Check::Require { pattern } => {
            if !pattern.is_match(text) {
                out.push((None, None));
            }
        }
        Check::Forbid { pattern, unless } => {
            for (index, line) in lines.iter().enumerate() {
                if pattern.is_match(line) && !unless.as_ref().is_some_and(|re| re.is_match(line)) {
                    out.push((Some(index + 1), Some(excerpt(line))));
                }
            }
        }
        Check::Value {
            pattern,
            must_match,
        } => {
            for (index, line) in lines.iter().enumerate() {
                let failed = pattern.captures_iter(line).any(|captures| {
                    let value = captures.name("value").map_or("", |value| value.as_str());
                    !must_match.is_match(value)
                });
                if failed {
                    out.push((Some(index + 1), Some(excerpt(line))));
                }
            }
        }
        Check::Conflict {
            pattern,
            conflict_line,
        } => {
            for (index, line) in lines.iter().enumerate() {
                let conflicting = pattern.captures_iter(line).any(|captures| {
                    let Some(token) = captures.name("token").map(|token| token.as_str()) else {
                        return false;
                    };
                    lines.iter().enumerate().any(|(other, candidate)| {
                        other != index
                            && candidate.contains(token)
                            && conflict_line.is_match(candidate)
                    })
                });
                if conflicting {
                    out.push((Some(index + 1), Some(excerpt(line))));
                }
            }
        }
    }
    out
}

/// A report line never carries a control character or an unbounded quote.
fn excerpt(line: &str) -> String {
    let trimmed = line.trim();
    let mut out: String = trimmed
        .chars()
        .take(EXCERPT_CHARS)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    if trimmed.chars().count() > EXCERPT_CHARS {
        out.push('…');
    }
    out
}

fn normalized_kinds(kinds: &[String]) -> Result<Vec<String>> {
    if kinds.is_empty() {
        return Err(contract(format!(
            "at least one --kind is required: {} or {ANY}",
            KINDS.join(", ")
        )));
    }
    let mut out = BTreeSet::new();
    for kind in kinds {
        if kind != ANY && !KINDS.contains(&kind.as_str()) {
            return Err(contract(format!(
                "unknown brief kind {kind}: expected {} or {ANY}",
                KINDS.join(", ")
            )));
        }
        out.insert(kind.clone());
    }
    Ok(out.into_iter().collect())
}

// -------------------------------------------------------------- validation ---

fn closed<'a>(
    value: &'a Value,
    path: &str,
    fields: &[&str],
    optional: &[&str],
) -> Result<&'a Map<String, Value>> {
    let map = value
        .as_object()
        .ok_or_else(|| contract(format!("{path} must be a JSON object")))?;
    if let Some(key) = map.keys().find(|key| !fields.contains(&key.as_str())) {
        return Err(contract(format!("{path}.{key} is not a known field")));
    }
    if let Some(field) = fields
        .iter()
        .find(|field| !optional.contains(field) && !map.contains_key(**field))
    {
        return Err(contract(format!("{path}.{field} is required")));
    }
    Ok(map)
}

fn text(value: &Value, path: &str, max: usize) -> Result<String> {
    let text = value
        .as_str()
        .ok_or_else(|| contract(format!("{path} must be a string")))?;
    if text.trim().is_empty() || text.len() > max || text.contains('\0') {
        return Err(contract(format!(
            "{path} must be a non-empty string of at most {max} bytes"
        )));
    }
    Ok(text.to_owned())
}

fn text_list(value: &Value, path: &str, max_bytes: usize) -> Result<Vec<String>> {
    let items = value
        .as_array()
        .filter(|items| items.len() <= MAX_LIST)
        .ok_or_else(|| contract(format!("{path} must be an array of at most {MAX_LIST}")))?;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let entry = text(item, &format!("{path}[{index}]"), max_bytes)?;
        if out.contains(&entry) {
            return Err(contract(format!("{path} repeats {entry}")));
        }
        out.push(entry);
    }
    Ok(out)
}

fn regex(value: &Value, path: &str) -> Result<Regex> {
    let source = text(value, path, MAX_TEXT)?;
    Regex::new(&source).map_err(|error| contract(format!("{path} is not a valid regex: {error}")))
}

fn card_id_shaped(card: &str) -> bool {
    let tail = card.strip_prefix("card-").unwrap_or_default();
    (3..=80).contains(&tail.len())
        && tail
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn parse_rule(value: &Value, path: &str) -> Result<Rule> {
    let map = closed(value, path, &RULE_FIELDS, &[])?;
    let id = text(&map["id"], &format!("{path}.id"), 64)?;
    let shaped = id.len() >= 3
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !shaped {
        return Err(contract(format!(
            "{path}.id must match ^[a-z][a-z0-9-]{{2,63}}$"
        )));
    }
    let path = format!("{path} (rule {id})");
    let applies_to = text(&map["applies_to"], &format!("{path}.applies_to"), 32)?;
    if applies_to != ANY && !KINDS.contains(&applies_to.as_str()) {
        return Err(contract(format!(
            "{path}.applies_to must be one of {} or {ANY}",
            KINDS.join(", ")
        )));
    }
    let message = text(&map["message"], &format!("{path}.message"), MAX_TEXT)?;
    let origin = text(&map["origin"], &format!("{path}.origin"), MAX_TEXT)?;
    let evidence = text_list(&map["evidence"], &format!("{path}.evidence"), MAX_ID)?;
    let covers_cards = text_list(&map["covers_cards"], &format!("{path}.covers_cards"), 85)?;
    if let Some(card) = covers_cards.iter().find(|card| !card_id_shaped(card)) {
        return Err(contract(format!(
            "{path}.covers_cards entry {card} must match ^card-[a-z0-9-]{{3,80}}$"
        )));
    }
    let checks = map["checks"]
        .as_array()
        .filter(|checks| (1..=MAX_CHECKS).contains(&checks.len()))
        .ok_or_else(|| {
            contract(format!(
                "{path}.checks must hold 1..={MAX_CHECKS} predicates; a rule without a \
                 predicate is only a candidate"
            ))
        })?;
    let mut specs = Vec::with_capacity(checks.len());
    for (index, check) in checks.iter().enumerate() {
        specs.push(parse_check(check, &format!("{path}.checks[{index}]"))?);
    }
    Ok(Rule {
        id,
        applies_to,
        message,
        evidence,
        origin,
        covers_cards,
        checks: specs,
    })
}

fn parse_check(value: &Value, path: &str) -> Result<CheckSpec> {
    let map = value
        .as_object()
        .ok_or_else(|| contract(format!("{path} must be a JSON object")))?;
    let kinds: Vec<&str> = ["require", "forbid", "value", "capture"]
        .into_iter()
        .filter(|kind| map.contains_key(*kind))
        .collect();
    let [kind] = kinds.as_slice() else {
        return Err(contract(format!(
            "{path} must hold exactly one of require, forbid, value or capture"
        )));
    };
    let (fields, optional): (&[&str], &[&str]) = match *kind {
        "require" => (&["require", "why"], &[]),
        "forbid" => (
            &["forbid", "unless_same_line", "why"],
            &["unless_same_line"],
        ),
        "value" => (&["value", "must_match", "why"], &[]),
        _ => (&["capture", "conflict_line", "why"], &[]),
    };
    closed(value, path, fields, optional)?;
    let why = text(&map["why"], &format!("{path}.why"), MAX_TEXT)?;
    let check = match *kind {
        "require" => Check::Require {
            pattern: regex(&map["require"], &format!("{path}.require"))?,
        },
        "forbid" => Check::Forbid {
            pattern: regex(&map["forbid"], &format!("{path}.forbid"))?,
            unless: map
                .get("unless_same_line")
                .map(|unless| regex(unless, &format!("{path}.unless_same_line")))
                .transpose()?,
        },
        "value" => {
            let pattern = regex(&map["value"], &format!("{path}.value"))?;
            if !pattern.capture_names().any(|name| name == Some("value")) {
                return Err(contract(format!(
                    "{path}.value must declare a (?P<value>...) group"
                )));
            }
            Check::Value {
                pattern,
                must_match: regex(&map["must_match"], &format!("{path}.must_match"))?,
            }
        }
        _ => {
            let pattern = regex(&map["capture"], &format!("{path}.capture"))?;
            if !pattern.capture_names().any(|name| name == Some("token")) {
                return Err(contract(format!(
                    "{path}.capture must declare a (?P<token>...) group"
                )));
            }
            Check::Conflict {
                pattern,
                conflict_line: regex(&map["conflict_line"], &format!("{path}.conflict_line"))?,
            }
        }
    };
    Ok(CheckSpec { check, why })
}

//! Advisory experience preparation for one next task.
//!
//! The caller supplies one target and a catalog of cards it has already
//! curated. This slice loads exactly the observation sources those cards name
//! and compiles the existing capsule over them. It reads one existing store,
//! writes nothing, activates nothing and infers no task family, so
//! `policy_effect` stays `"none"`.
//!
//! Catalog schema 2 adds `required_cards`: the caller declares which cards it
//! has already promised to deliver to the worker. The slice still activates
//! nothing and still ranks nothing — it only refuses to hand back a brief that
//! silently drops a card the caller declared. Enforcing a caller-declared
//! delivery is not a policy activation and says nothing about the policy's
//! effectiveness, so `policy_effect` stays `"none"` and `advisory` stays true
//! for schema 2 as well.
//!
//! A card that a Root-owned brief lint rule already checks is left out of the
//! brief text and reported in `lint_excluded`: a checked rule costs no Worker
//! context, and the caller lints the brief before dispatch instead.
//!
use std::collections::BTreeMap;

use super::*;

/// The capsule contract accepts at most 100 history records, so a catalog that
/// names more distinct sources is refused before the store is opened.
const MAX_SOURCES: usize = 100;

/// The advisory catalog: `{schema_version, candidates}`.
const CATALOG_V1: i64 = SCHEMA_VERSION;

/// The catalog with a declared delivery: `{schema_version, required_cards,
/// candidates}`.
const CATALOG_V2: i64 = 2;

/// A declared delivery names at least one and at most 32 distinct cards. The
/// bound matches the capsule candidate limit.
const MAX_REQUIRED_CARDS: usize = 32;

/// Card identity, as used by the capsule compiler and by `required_cards`.
const CARD_ID: &str = "card_id";
const CARD_VERSION: &str = "card_version";

/// Compiled capsule fields consulted after compilation. `selected` decides
/// whether a declared card was actually delivered; `omitted` only supplies the
/// reason for the refusal message and is never required to exist.
const SELECTED: &str = "selected";
const OMITTED: &str = "omitted";
const OMISSION_REASON: &str = "reason";

/// Sources are looked up by identifier inside one project. The task family is
/// deliberately not constrained: a runtime-preflight observation may be the
/// source of a backlog-execution card. The project column is part of the
/// statement, so a record of another project is never returned.
const SELECT_SOURCE: &str =
    "SELECT payload FROM experiences WHERE project = ?1 AND experience_id = ?2";

impl LearningCycle {
    /// Prepares advisory experience for one next task.
    ///
    /// `request` is `{schema_version, target, byte_budget}` and `catalog` is
    /// either `{schema_version: 1, candidates}` or `{schema_version: 2,
    /// required_cards, candidates}`; both are closed. Every candidate is
    /// validated by the capsule compiler before any store access, so a
    /// malformed card is reported even when it could never be selected. The
    /// sources named by the cards are read from the existing store of
    /// `request.target.project` in one read-only snapshot; a missing store, a
    /// missing identifier or an identifier of another project simply yields no
    /// record and the capsule reports the omission. Identical input and store
    /// state yield an identical result.
    ///
    /// A schema 2 catalog additionally declares the cards the caller has
    /// already promised to deliver. Their shape, uniqueness and presence among
    /// the candidates are decided before the store is opened; their actual
    /// delivery is decided after compilation, against `capsule.selected`. A
    /// declared card that the compiler drops — for missing evidence, for a
    /// project, family or direction mismatch, because a later version
    /// superseded the requested one, or because the byte budget ran out —
    /// fails the call with `LearningError::Contract` and no brief is rendered.
    /// Cards are never reordered and no advisory omission is hidden: on
    /// success the capsule, including its own omission report, is returned
    /// exactly as the compiler produced it.
    pub fn prepare_experience(&self, request: &Value, catalog: &Value) -> Result<Value> {
        self.prepare_experience_with_lint(request, catalog, &BTreeMap::new())
    }

    /// Prepares advisory experience, leaving out every card a brief lint rule
    /// already checks.
    ///
    /// `lint_coverage` maps a card identifier to the rule that checks it (the
    /// `covers_cards` of the Root-owned rule file). A covered card is validated
    /// like every other candidate, then left out of compilation and of the
    /// brief text: a checked rule costs no Worker context. A covered declared
    /// card counts as delivered by its check. Every exclusion is reported in
    /// `lint_excluded`, which is absent when nothing was excluded, so an
    /// uncovered catalog produces exactly the result of
    /// [`Self::prepare_experience`]. When every card is covered there is
    /// nothing to compile: `capsule` is null and `brief_text` is empty.
    pub fn prepare_experience_with_lint(
        &self,
        request: &Value,
        catalog: &Value,
        lint_coverage: &BTreeMap<String, String>,
    ) -> Result<Value> {
        let (target, byte_budget) = read_request(request)?;
        let Catalog {
            candidates,
            required,
            required_value,
        } = read_catalog(catalog)?;
        let full_request = json!({
            "schema_version": SCHEMA_VERSION,
            "target": &target,
            "byte_budget": &byte_budget,
            "candidates": &candidates,
        });

        // Target, budget and the structure of every card are decided by the
        // existing compiler against a valid empty history, before the store is
        // touched. An irrelevant but malformed card fails here, not silently.
        compile_experience_capsule(&query_result(Vec::new(), false), &full_request)?;

        // The declared cards are matched against the candidates the compiler
        // has just accepted, still before the store is opened: an unknown
        // identifier or an unknown version is a catalog error, not an omission.
        if let Some(required) = &required {
            check_required_in_candidates(&candidates, required)?;
        }

        // A card that a lint rule checks leaves the brief here, before any
        // source is read, and is reported with the rule that replaced it.
        let (candidates, excluded) = exclude_covered(candidates, lint_coverage);
        let required = required.map(|required| {
            required
                .into_iter()
                .filter(|card| !lint_coverage.contains_key(&card.card_id))
                .collect::<Vec<_>>()
        });
        if candidates.is_empty() {
            let history = query_result(Vec::new(), false);
            let mut result = json!({
                "schema_version": SCHEMA_VERSION,
                "preparation_kind": preparation_kind(required.is_some()),
                "advisory": true,
                "policy_effect": "none",
                "request_digest": digest(request)?,
                "catalog_digest": digest(catalog)?,
                "history_digest": digest(&history)?,
                "capsule": null,
                "brief_text": "",
                "lint_excluded": excluded,
            });
            if let (Some(map), Some(required_value)) = (result.as_object_mut(), required_value) {
                map.insert("required_cards".to_owned(), required_value);
            }
            return Ok(result);
        }
        let capsule_request = json!({
            "schema_version": SCHEMA_VERSION,
            "target": &target,
            "byte_budget": &byte_budget,
            "candidates": &candidates,
        });

        let project = text(&target["project"], "request.target.project", MAX_SHORT)?;
        let ids = source_ids(&candidates)?;
        if ids.len() > MAX_SOURCES {
            return Err(contract(format!(
                "catalog.candidates must not name more than {MAX_SOURCES} distinct \
                 evidence_ids, found {}",
                ids.len()
            )));
        }

        let history = query_result(read_sources(&self.root, &project, &ids)?, false);
        let capsule = compile_experience_capsule(&history, &capsule_request)?;

        // Delivery is decided before the brief exists: a dropped declared card
        // must not reach the caller as a brief that quietly lacks it.
        if let Some(required) = &required {
            check_required_selected(&capsule, required)?;
        }
        let excluded = Value::Array(excluded);

        let brief_text = render_capsule_text(&capsule)?;

        let mut result = json!({
            "schema_version": SCHEMA_VERSION,
            "preparation_kind": preparation_kind(required.is_some()),
            "advisory": true,
            "policy_effect": "none",
            "request_digest": digest(request)?,
            "catalog_digest": digest(catalog)?,
            "history_digest": digest(&history)?,
            "capsule": capsule,
            "brief_text": brief_text,
        });
        // Schema 1 output is exactly what it was; schema 2 only adds the
        // declared delivery back, unchanged.
        if let (Some(map), Some(required_value)) = (result.as_object_mut(), required_value) {
            map.insert("required_cards".to_owned(), required_value);
        }
        if excluded.as_array().is_some_and(|items| !items.is_empty())
            && let Some(map) = result.as_object_mut()
        {
            map.insert("lint_excluded".to_owned(), excluded);
        }
        Ok(result)
    }
}

/// Splits validated candidates into the kept ones and the report of those a
/// lint rule covers, sorted by card and version.
fn exclude_covered(
    candidates: Vec<Value>,
    coverage: &BTreeMap<String, String>,
) -> (Vec<Value>, Vec<Value>) {
    let mut kept = Vec::with_capacity(candidates.len());
    let mut excluded = Vec::new();
    for candidate in candidates {
        let rule = candidate[CARD_ID]
            .as_str()
            .and_then(|card_id| coverage.get(card_id));
        match rule {
            Some(rule) => excluded.push(json!({
                "card_id": candidate[CARD_ID],
                "card_version": candidate[CARD_VERSION],
                "rule_id": rule,
                "reason": "covered_by_brief_lint_rule",
            })),
            None => kept.push(candidate),
        }
    }
    excluded.sort_by(|left, right| {
        left[CARD_ID]
            .as_str()
            .cmp(&right[CARD_ID].as_str())
            .then_with(|| {
                left[CARD_VERSION]
                    .as_u64()
                    .cmp(&right[CARD_VERSION].as_u64())
            })
    });
    (kept, excluded)
}

/// The advisory kind is kept for schema 1 so existing consumers keep matching
/// on it; schema 2 announces that a declared delivery was enforced.
fn preparation_kind(required: bool) -> &'static str {
    if required {
        "required_experience_preparation"
    } else {
        "advisory_experience_preparation"
    }
}

/// Reads the closed preparation request. The meaning of `target` and
/// `byte_budget` belongs to the capsule compiler, which validates both.
fn read_request(request: &Value) -> Result<(Value, Value)> {
    let mut reader = Reader::new(request, "request")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(contract(format!(
            "request.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    let target = reader.take("target")?;
    let byte_budget = reader.take("byte_budget")?;
    reader.finish()?;
    Ok((target, byte_budget))
}

/// One card the caller declared it has already promised to deliver.
struct RequiredCard {
    card_id: String,
    card_version: u64,
}

/// The catalog as accepted. `required` is `None` for schema 1, which keeps the
/// schema 1 path free of any new decision. `required_value` is the caller's own
/// `required_cards` value, echoed back unchanged on success.
struct Catalog {
    candidates: Vec<Value>,
    required: Option<Vec<RequiredCard>>,
    required_value: Option<Value>,
}

/// Reads the closed catalog of either version. Card contents are validated by
/// the compiler; only the declared delivery is validated here, because the
/// compiler does not know about it.
fn read_catalog(catalog: &Value) -> Result<Catalog> {
    let mut reader = Reader::new(catalog, "catalog")?;
    let schema_version = reader.take("schema_version")?.as_i64();
    // `required_cards` is taken only for schema 2, so it stays an unknown field
    // for schema 1 and a required field for schema 2, without an optional read.
    let required_value = if schema_version == Some(CATALOG_V1) {
        None
    } else if schema_version == Some(CATALOG_V2) {
        Some(reader.take("required_cards")?)
    } else {
        return Err(contract(format!(
            "catalog.schema_version must be {CATALOG_V1} or {CATALOG_V2}"
        )));
    };
    let candidates = reader.take("candidates")?;
    reader.finish()?;
    let candidates = match candidates {
        Value::Array(cards) => cards,
        _ => return Err(contract("catalog.candidates must be an array".to_owned())),
    };
    let required = match &required_value {
        Some(value) => Some(read_required_cards(value)?),
        None => None,
    };
    Ok(Catalog {
        candidates,
        required,
        required_value,
    })
}

/// Reads the declared delivery: 1..=32 closed `{card_id, card_version}` entries
/// with distinct identifiers. Shape, types and duplicates are decided here, so
/// they are decided before the store is opened.
fn read_required_cards(value: &Value) -> Result<Vec<RequiredCard>> {
    let entries = value
        .as_array()
        .ok_or_else(|| contract("catalog.required_cards must be an array".to_owned()))?;
    if entries.is_empty() || entries.len() > MAX_REQUIRED_CARDS {
        return Err(contract(format!(
            "catalog.required_cards must hold 1..={MAX_REQUIRED_CARDS} entries, found {}",
            entries.len()
        )));
    }
    let mut required: Vec<RequiredCard> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let path = format!("catalog.required_cards[{index}]");
        let mut reader = Reader::new(entry, &path)?;
        let card_id = text(
            &reader.take(CARD_ID)?,
            &format!("{path}.{CARD_ID}"),
            MAX_SHORT,
        )?;
        let card_version = reader.take(CARD_VERSION)?;
        reader.finish()?;
        // A JSON float, a negative number, a numeric string and zero are all
        // refused: a version is a positive integer.
        let card_version = card_version
            .as_u64()
            .filter(|version| *version >= 1)
            .ok_or_else(|| contract(format!("{path}.{CARD_VERSION} must be a positive integer")))?;
        if let Some(first) = required.iter().position(|card| card.card_id == card_id) {
            return Err(contract(format!(
                "{path}.{CARD_ID} {card_id} duplicates \
                 catalog.required_cards[{first}].{CARD_ID}"
            )));
        }
        required.push(RequiredCard {
            card_id,
            card_version,
        });
    }
    Ok(required)
}

/// Every declared card must be one of the candidates, at exactly the declared
/// version. A caller that asks for a card it did not supply, or for a version
/// it did not supply, is wrong about its own catalog; that is reported before
/// the store is opened and never as an omission.
fn check_required_in_candidates(candidates: &[Value], required: &[RequiredCard]) -> Result<()> {
    for (index, card) in required.iter().enumerate() {
        let path = format!("catalog.required_cards[{index}]");
        // The candidates were accepted by the compiler, so their identity
        // fields are well formed; an entry that still fails to read is simply
        // not a match.
        let mut versions: Vec<u64> = candidates
            .iter()
            .filter(|candidate| candidate[CARD_ID].as_str() == Some(card.card_id.as_str()))
            .filter_map(|candidate| candidate[CARD_VERSION].as_u64())
            .collect();
        if versions.is_empty() {
            return Err(contract(format!(
                "{path}.{CARD_ID} {} is not a card of catalog.candidates",
                card.card_id
            )));
        }
        if !versions.contains(&card.card_version) {
            versions.sort_unstable();
            versions.dedup();
            let offered = versions
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(contract(format!(
                "{path} requires card {} version {}, but catalog.candidates \
                 supplies version {offered}",
                card.card_id, card.card_version
            )));
        }
    }
    Ok(())
}

/// Every declared card must appear in the compiled capsule at exactly the
/// declared version. The first card that does not is reported by identifier,
/// version and the compiler's own omission reason; nothing is rendered.
fn check_required_selected(capsule: &Value, required: &[RequiredCard]) -> Result<()> {
    let selected = capsule[SELECTED]
        .as_array()
        .ok_or_else(|| contract(format!("compiled capsule.{SELECTED} must be an array")))?;
    for (index, card) in required.iter().enumerate() {
        if selected.iter().any(|entry| is_card(entry, card)) {
            continue;
        }
        let reason = omission_reason(capsule, card);
        return Err(contract(format!(
            "catalog.required_cards[{index}] requires card {} version {}, but the \
             compiled capsule did not select it: {reason}",
            card.card_id, card.card_version
        )));
    }
    Ok(())
}

/// Exact identity: the same card at a later version is a different card.
fn is_card(entry: &Value, card: &RequiredCard) -> bool {
    entry[CARD_ID].as_str() == Some(card.card_id.as_str())
        && entry[CARD_VERSION].as_u64() == Some(card.card_version)
}

/// Use the compiler's exact omission for the requested version; do not infer a
/// different reason from another selected version.
fn omission_reason(capsule: &Value, card: &RequiredCard) -> String {
    capsule[OMITTED]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| is_card(entry, card)))
        .and_then(|entry| entry[OMISSION_REASON].as_str())
        .unwrap_or("unknown")
        .to_owned()
}

/// Distinct source identifiers named by the already validated cards, sorted, so
/// the store is read in one fixed order.
fn source_ids(cards: &[Value]) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for (index, card) in cards.iter().enumerate() {
        let path = format!("catalog.candidates[{index}].evidence_ids");
        let list = card["evidence_ids"]
            .as_array()
            .ok_or_else(|| contract(format!("{path} must be an array")))?;
        for (position, id) in list.iter().enumerate() {
            ids.push(text(id, &format!("{path}[{position}]"), MAX_SHORT)?);
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Reads the named sources of one project from an existing store in a single
/// read-only snapshot. A missing state root, a missing file or an empty store
/// yields no record and creates no directory or file. An identifier that is
/// absent or belongs to another project stays absent; the capsule compiler
/// explains it as `evidence_not_in_history`.
fn read_sources(root: &Path, project: &str, ids: &[String]) -> Result<Vec<Value>> {
    // Validate the root without materializing the owner's coordination lock.
    // An existing empty directory must stay empty when there is no database.
    let checked_root = match store::validate_root(root, false) {
        Ok(root) => root,
        Err(LearningError::MissingState(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let path = database_path(&checked_root);
    match fs::symlink_metadata(&path) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(LearningError::Io {
                action: "inspect experience store",
                path,
                source,
            });
        }
    }
    let locked = store::lock(&checked_root, false)?;
    let connection = open(&path, false)?;
    if let StoreState::Uninitialized = inspect(&connection)? {
        return Ok(Vec::new());
    }
    let mut connection = connection;

    // One deferred transaction: every source is read from the same snapshot and
    // no statement writes.
    let transaction = connection.transaction()?;
    let mut statement = transaction.prepare(SELECT_SOURCE)?;
    let mut records = Vec::new();
    for id in ids {
        let payload: Option<String> = statement
            .query_row(params![project, id], |row| row.get(0))
            .optional()?;
        let Some(payload) = payload else {
            continue;
        };
        let record: Value = serde_json::from_str(&payload).map_err(|error| {
            contract(format!(
                "stored experience payload is not valid JSON: {error}"
            ))
        })?;
        // The payload, not the index columns, is what reaches the compiler.
        let validated = validate_record(&record)?;
        if validated.experience_id != *id || validated.project != project {
            return Err(contract(format!(
                "stored experience {id} does not match its index entry"
            )));
        }
        records.push(record);
    }
    drop(statement);
    drop(transaction);
    drop(connection);
    drop(locked);
    Ok(records)
}

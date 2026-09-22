//! Pure advisory selection and presentation, with the store's source validators.
use super::{
    LearningError, MAX_SHORT, Reader, Result, SCHEMA_VERSION, contract, text, validate_direction,
    validate_list, validate_record,
};
use crate::brief::{canonical_json, digest};
use serde_json::{Value, json};

/// Compact advisory capsule (contract of 2026-09-20). The card is a proposal
/// the caller already checked; the compiler validates structure, sources and
/// budget, never the meaning of the advice, and never changes policy.
const CAP_KIND: &str = "advisory_experience_capsule";
const CAP_MATCH_BASIS: &str = "relevant_history_not_comparable_evidence";
const CAP_POLICY_EFFECT: &str = "none";
const CAP_TAG: &str = "advisory-capsule";
const CAP_MAX_RECORDS: usize = 100;
const CAP_MAX_CANDIDATES: usize = 32;
const CAP_MAX_CARD_BYTES: usize = 1024;
/// `card-` plus the 80 tail bytes the pattern allows.
const CAP_MAX_CARD_ID: usize = 85;
const CAP_MAX_CONDITION: usize = 140;
const CAP_MAX_INSTRUCTION: usize = 260;
const CAP_MAX_TAG: usize = 80;
const CAP_MAX_DETAIL: usize = 160;
const CAP_MIN_BUDGET: u64 = 256;
const CAP_MAX_BUDGET: u64 = 65536;

/// One history record reduced to what selection may consult.
struct CapRecord {
    experience_id: String,
    project: String,
    direction_digest: String,
    accepted: bool,
}

/// One candidate occurrence. `value` stays the verbatim input card.
struct CapCard {
    value: Value,
    card_id: String,
    card_version: u64,
    scope_exact: bool,
    project: String,
    task_family: String,
    direction_source: Option<String>,
    evidence_ids: Vec<String>,
    canonical: String,
    bytes: u64,
}

struct CapTarget {
    value: Value,
    project: String,
    task_family: String,
    direction_digest: Option<String>,
}

struct CapOmission {
    scope_exact: bool,
    card_id: String,
    card_version: u64,
    reason: &'static str,
    detail: String,
}

/// Compiles one advisory capsule from a saved `experience-query` result and a
/// request holding caller-checked candidates. Pure: no store, file, network,
/// environment or clock, and no input is mutated.
pub fn compile_experience_capsule(history: &Value, request: &Value) -> Result<Value> {
    let records = cap_history(history)?;
    let (target, byte_budget, cards) = cap_request(request)?;
    cap_reject_conflicting_versions(&cards)?;

    // Version resolution first: every occurrence leaves here either live or
    // explained, so selected and omitted together cover the whole input.
    let mut omissions: Vec<CapOmission> = Vec::new();
    let mut live: Vec<usize> = Vec::new();
    for (index, card) in cards.iter().enumerate() {
        let highest = cards
            .iter()
            .filter(|other| other.card_id == card.card_id)
            .map(|other| other.card_version)
            .max()
            .unwrap_or(card.card_version);
        if card.card_version < highest {
            omissions.push(cap_omission(
                card,
                "superseded_by_higher_version",
                format!(
                    "version {} is superseded by version {highest} of the same card",
                    card.card_version
                ),
            ));
        } else if cards[..index]
            .iter()
            .any(|other| other.card_id == card.card_id && other.card_version == highest)
        {
            omissions.push(cap_omission(
                card,
                "duplicate_identical",
                format!("identical repeat of card version {}", card.card_version),
            ));
        } else {
            live.push(index);
        }
    }

    live.sort_by(|left, right| {
        let (left, right) = (&cards[*left], &cards[*right]);
        cap_scope_rank(left.scope_exact)
            .cmp(&cap_scope_rank(right.scope_exact))
            .then_with(|| left.card_id.cmp(&right.card_id))
    });

    let mut bytes_used: u64 = 0;
    let mut selected: Vec<Value> = Vec::new();
    for index in live {
        let card = &cards[index];
        match cap_skip(card, &target, &records, byte_budget, bytes_used) {
            Some((reason, detail)) => omissions.push(cap_omission(card, reason, detail)),
            None => {
                bytes_used += card.bytes;
                selected.push(card.value.clone());
            }
        }
    }

    // Reordering the candidates must not reorder the explanation.
    omissions.sort_by(|left, right| {
        cap_scope_rank(left.scope_exact)
            .cmp(&cap_scope_rank(right.scope_exact))
            .then_with(|| left.card_id.cmp(&right.card_id))
            .then_with(|| left.card_version.cmp(&right.card_version))
            .then_with(|| left.reason.cmp(right.reason))
            .then_with(|| left.detail.cmp(&right.detail))
    });
    let omitted: Vec<Value> = omissions
        .iter()
        .map(|omission| {
            json!({
                "card_id": omission.card_id,
                "card_version": omission.card_version,
                "reason": omission.reason,
                "detail": omission.detail,
            })
        })
        .collect();

    let selected = Value::Array(selected);
    let selection_digest = digest(&selected)?;

    let mut experience_ids: Vec<&str> = records
        .iter()
        .map(|record| record.experience_id.as_str())
        .collect();
    experience_ids.sort_unstable();
    let mut non_accepted: Vec<&str> = records
        .iter()
        .filter(|record| !record.accepted)
        .map(|record| record.experience_id.as_str())
        .collect();
    non_accepted.sort_unstable();

    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "capsule_kind": CAP_KIND,
        "advisory": true,
        "match_basis": CAP_MATCH_BASIS,
        "policy_effect": CAP_POLICY_EFFECT,
        "target": target.value,
        "target_direction_digest": target.direction_digest,
        "byte_budget": byte_budget,
        "bytes_used": bytes_used,
        "selected": selected,
        "omitted": omitted,
        "history_basis": {
            "record_count": records.len(),
            "truncated": false,
            "experience_ids": experience_ids,
            "non_accepted_experience_ids": non_accepted,
        },
        "selection_digest": selection_digest,
    }))
}

/// Prints one capsule as plain text. It re-checks the contract markers and the
/// required field types, never repeats selection, and never hides an omission.
pub fn render_capsule_text(capsule: &Value) -> Result<String> {
    let mut reader = Reader::new(capsule, "capsule")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(contract(format!(
            "capsule.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    render_marker(
        &reader.take("capsule_kind")?,
        "capsule.capsule_kind",
        CAP_KIND,
    )?;
    if reader.take("advisory")?.as_bool() != Some(true) {
        return Err(contract("capsule.advisory must be true"));
    }
    render_marker(
        &reader.take("match_basis")?,
        "capsule.match_basis",
        CAP_MATCH_BASIS,
    )?;
    render_marker(
        &reader.take("policy_effect")?,
        "capsule.policy_effect",
        CAP_POLICY_EFFECT,
    )?;
    let target = reader.take("target")?;
    let direction_digest = reader.take("target_direction_digest")?;
    let byte_budget = render_int(&reader.take("byte_budget")?, "capsule.byte_budget")?;
    let bytes_used = render_int(&reader.take("bytes_used")?, "capsule.bytes_used")?;
    let selected = reader.take("selected")?;
    let omitted = reader.take("omitted")?;
    let history_basis = reader.take("history_basis")?;
    let selection_digest = render_string(
        &reader.take("selection_digest")?,
        "capsule.selection_digest",
    )?;
    reader.finish()?;

    // The chain itself is not re-validated here: the capsule carries its digest.
    let mut target_reader = Reader::new(&target, "capsule.target")?;
    let project = render_string(&target_reader.take("project")?, "capsule.target.project")?;
    let task_family = render_string(
        &target_reader.take("task_family")?,
        "capsule.target.task_family",
    )?;
    let target_direction = target_reader.take("direction")?;
    if !target_direction.is_null() && !target_direction.is_object() {
        return Err(contract(
            "capsule.target.direction must be an object or null",
        ));
    }
    target_reader.finish()?;

    let direction = match direction_digest.as_str() {
        Some(value) => value.to_owned(),
        None if direction_digest.is_null() => "none".to_owned(),
        None => {
            return Err(contract(
                "capsule.target_direction_digest must be a string or null",
            ));
        }
    };

    let mut basis = Reader::new(&history_basis, "capsule.history_basis")?;
    let record_count = render_int(
        &basis.take("record_count")?,
        "capsule.history_basis.record_count",
    )?;
    if basis.take("truncated")?.as_bool() != Some(false) {
        return Err(contract("capsule.history_basis.truncated must be false"));
    }
    let experience_ids = render_strings(
        &basis.take("experience_ids")?,
        "capsule.history_basis.experience_ids",
    )?;
    let non_accepted = render_strings(
        &basis.take("non_accepted_experience_ids")?,
        "capsule.history_basis.non_accepted_experience_ids",
    )?;
    basis.finish()?;

    let selected_items = selected
        .as_array()
        .ok_or_else(|| contract("capsule.selected must be an array"))?;
    let omitted_items = omitted
        .as_array()
        .ok_or_else(|| contract("capsule.omitted must be an array"))?;

    let mut out = String::new();
    out.push_str(&format!(
        "Подсказки: {} / {}\n\
         Карточки: {bytes_used}/{byte_budget} канонических JSON-байт (без оболочки отчёта).\n\
         Выбор: {}; направление: {direction}\n\
         История: {record_count} записей, {} источников, {} непринятых; без усечения.\n",
        render_inline(&project),
        render_inline(&task_family),
        render_inline(&selection_digest),
        experience_ids.len(),
        non_accepted.len(),
    ));

    out.push_str(&format!("Выбрано: {}\n", selected_items.len()));
    if selected_items.is_empty() {
        out.push_str("  Нет; причины приведены в списке пропусков.\n");
    }
    for (index, card) in selected_items.iter().enumerate() {
        render_card(index, card, &mut out)?;
    }

    out.push_str(&format!("Опущено: {}\n", omitted_items.len()));
    if omitted_items.is_empty() {
        out.push_str("  Нет.\n");
    }
    for (index, omission) in omitted_items.iter().enumerate() {
        render_omission(index, omission, &mut out)?;
    }

    out.push_str(
        "Только советы: match_basis=relevant_history_not_comparable_evidence; \
         policy_effect=none. Применимость и эффективность переноса проверяет оркестратор.\n",
    );
    Ok(out)
}

// -------------------------------------------------------- capsule input ---

fn cap_history(history: &Value) -> Result<Vec<CapRecord>> {
    let mut reader = Reader::new(history, "history")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(contract(format!(
            "history.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    let records = reader.take("records")?;
    let truncated = reader.take("truncated")?;
    let policy_effect = reader.take("policy_effect")?;
    let match_basis = reader.take("match_basis")?;
    reader.finish()?;

    if truncated.as_bool() != Some(false) {
        return Err(contract(
            "history.truncated must be false; a truncated history would present an \
             incomplete source set as complete",
        ));
    }
    if policy_effect.as_str() != Some(CAP_POLICY_EFFECT) {
        return Err(contract(format!(
            "history.policy_effect must be {CAP_POLICY_EFFECT}"
        )));
    }
    if match_basis.as_str() != Some(CAP_MATCH_BASIS) {
        return Err(contract(format!(
            "history.match_basis must be {CAP_MATCH_BASIS}"
        )));
    }

    let items = records
        .as_array()
        .ok_or_else(|| contract("history.records must be an array"))?;
    if items.len() > CAP_MAX_RECORDS {
        return Err(contract(format!(
            "history.records must not exceed {CAP_MAX_RECORDS} entries"
        )));
    }

    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let record = validate_record(item).map_err(|error| match error {
            LearningError::Contract(message) => {
                contract(format!("history.records[{index}]: {message}"))
            }
            other => other,
        })?;
        out.push(CapRecord {
            accepted: item.pointer("/outcome/status").and_then(Value::as_str) == Some("accepted"),
            experience_id: record.experience_id,
            project: record.project,
            direction_digest: record.direction_digest,
        });
    }

    let mut ids: Vec<&str> = out
        .iter()
        .map(|record| record.experience_id.as_str())
        .collect();
    ids.sort_unstable();
    if let Some(pair) = ids.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(contract(format!(
            "history.records repeats experience_id {}",
            pair[0]
        )));
    }
    Ok(out)
}

fn cap_request(request: &Value) -> Result<(CapTarget, u64, Vec<CapCard>)> {
    let mut reader = Reader::new(request, "request")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(contract(format!(
            "request.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    let target = reader.take("target")?;
    let byte_budget = reader.take("byte_budget")?;
    let candidates = reader.take("candidates")?;
    reader.finish()?;

    let mut target_reader = Reader::new(&target, "request.target")?;
    let project = text(
        &target_reader.take("project")?,
        "request.target.project",
        MAX_SHORT,
    )?;
    let task_family = text(
        &target_reader.take("task_family")?,
        "request.target.task_family",
        MAX_SHORT,
    )?;
    let direction = target_reader.take("direction")?;
    target_reader.finish()?;
    let direction_digest = if direction.is_null() {
        None
    } else {
        Some(validate_direction(&direction, "request.target.direction")?)
    };

    let byte_budget = byte_budget
        .as_u64()
        .filter(|value| (CAP_MIN_BUDGET..=CAP_MAX_BUDGET).contains(value))
        .ok_or_else(|| {
            contract(format!(
                "request.byte_budget must be an integer in {CAP_MIN_BUDGET}..={CAP_MAX_BUDGET}"
            ))
        })?;

    let items = candidates
        .as_array()
        .ok_or_else(|| contract("request.candidates must be an array"))?;
    if items.is_empty() || items.len() > CAP_MAX_CANDIDATES {
        return Err(contract(format!(
            "request.candidates must hold 1..={CAP_MAX_CANDIDATES} entries"
        )));
    }
    // Every card is checked, including cards that cannot be selected later.
    let mut cards = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        cards.push(cap_card(item, index)?);
    }

    Ok((
        CapTarget {
            value: target,
            project,
            task_family,
            direction_digest,
        },
        byte_budget,
        cards,
    ))
}

fn cap_card(value: &Value, index: usize) -> Result<CapCard> {
    let canonical = canonical_json(value)?;
    let base = format!("request.candidates[{index}]");
    if canonical.len() > CAP_MAX_CARD_BYTES {
        return Err(contract(format!(
            "{base} must not exceed {CAP_MAX_CARD_BYTES} canonical bytes"
        )));
    }

    let mut reader = Reader::new(value, &base)?;
    let raw_id = reader.take("card_id")?;
    let card_id = cap_card_id(&raw_id, &format!("{base}.card_id"))?;
    // Every later message names the field and the card.
    let path = format!("{base} (card {card_id})");
    reader.path = path.clone();

    let card_version = reader
        .take("card_version")?
        .as_u64()
        .filter(|version| *version > 0)
        .ok_or_else(|| contract(format!("{path}.card_version must be a positive integer")))?;
    let project = text(
        &reader.take("project")?,
        &format!("{path}.project"),
        MAX_SHORT,
    )?;
    let task_family = text(
        &reader.take("task_family")?,
        &format!("{path}.task_family"),
        MAX_SHORT,
    )?;
    let scope = text(&reader.take("scope")?, &format!("{path}.scope"), MAX_SHORT)?;
    let scope_exact = match scope.as_str() {
        "exact_direction" => true,
        "transferable_hypothesis" => false,
        _ => {
            return Err(contract(format!(
                "{path}.scope must be exact_direction or transferable_hypothesis"
            )));
        }
    };
    let raw_source = reader.take("direction_source_experience_id")?;
    text(
        &reader.take("when")?,
        &format!("{path}.when"),
        CAP_MAX_CONDITION,
    )?;
    let instruction = text(
        &reader.take("instruction")?,
        &format!("{path}.instruction"),
        CAP_MAX_INSTRUCTION,
    )?;
    if !instruction.starts_with("Если") {
        return Err(contract(format!(
            "{path}.instruction must start with \"Если\""
        )));
    }
    if !instruction.contains("то") {
        return Err(contract(format!("{path}.instruction must contain \"то\"")));
    }
    text(
        &reader.take("failure_prevented")?,
        &format!("{path}.failure_prevented"),
        CAP_MAX_CONDITION,
    )?;
    let evidence_ids = cap_unique(
        &reader.take("evidence_ids")?,
        &format!("{path}.evidence_ids"),
        1,
        6,
        MAX_SHORT,
    )?;
    let strength = text(
        &reader.take("evidence_strength")?,
        &format!("{path}.evidence_strength"),
        MAX_SHORT,
    )?;
    if !matches!(
        strength.as_str(),
        "observed_single_trial" | "observed_repeated" | "not_tested_hypothesis"
    ) {
        return Err(contract(format!(
            "{path}.evidence_strength must be observed_single_trial, observed_repeated \
             or not_tested_hypothesis"
        )));
    }
    let uncertainty = text(
        &reader.take("uncertainty")?,
        &format!("{path}.uncertainty"),
        CAP_MAX_INSTRUCTION,
    )?;
    if !scope_exact && !uncertainty.contains("гипотеза") {
        return Err(contract(format!(
            "{path}.uncertainty must contain \"гипотеза\" for transferable_hypothesis"
        )));
    }
    let tags = cap_unique(
        &reader.take("tags")?,
        &format!("{path}.tags"),
        2,
        5,
        CAP_MAX_TAG,
    )?;
    if !tags.iter().any(|tag| tag == CAP_TAG) {
        return Err(contract(format!("{path}.tags must include {CAP_TAG}")));
    }

    let direction_source = if scope_exact {
        let source = text(
            &raw_source,
            &format!("{path}.direction_source_experience_id"),
            MAX_SHORT,
        )?;
        if !evidence_ids.contains(&source) {
            return Err(contract(format!(
                "{path}.direction_source_experience_id must be one of evidence_ids"
            )));
        }
        Some(source)
    } else {
        if !raw_source.is_null() {
            return Err(contract(format!(
                "{path}.direction_source_experience_id must be null for \
                 transferable_hypothesis"
            )));
        }
        None
    };
    reader.finish()?;

    Ok(CapCard {
        value: value.clone(),
        card_id,
        card_version,
        scope_exact,
        project,
        task_family,
        direction_source,
        evidence_ids,
        bytes: canonical.len() as u64,
        canonical,
    })
}

fn cap_card_id(value: &Value, path: &str) -> Result<String> {
    let card_id = text(value, path, CAP_MAX_CARD_ID)?;
    let tail = card_id.strip_prefix("card-").unwrap_or_default();
    let shaped = (3..=80).contains(&tail.len())
        && tail
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !shaped {
        return Err(contract(format!(
            "{path} must match ^card-[a-z0-9-]{{3,80}}$"
        )));
    }
    Ok(card_id)
}

fn cap_unique(
    value: &Value,
    path: &str,
    min: usize,
    max: usize,
    max_bytes: usize,
) -> Result<Vec<String>> {
    validate_list(value, path, min, max, max_bytes)?;
    let items: Vec<String> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect();
    let mut sorted = items.clone();
    sorted.sort();
    sorted.dedup();
    if sorted.len() != items.len() {
        return Err(contract(format!("{path} must not repeat a value")));
    }
    Ok(items)
}

// ---------------------------------------------------- capsule selection ---

fn cap_reject_conflicting_versions(cards: &[CapCard]) -> Result<()> {
    // ponytail: O(n^2) over at most 32 candidates; an index is not worth the code.
    for (index, card) in cards.iter().enumerate() {
        for other in &cards[index + 1..] {
            if card.card_id == other.card_id
                && card.card_version == other.card_version
                && card.canonical != other.canonical
            {
                return Err(contract(format!(
                    "card {} version {} appears twice with different content",
                    card.card_id, card.card_version
                )));
            }
        }
    }
    Ok(())
}

fn cap_scope_rank(scope_exact: bool) -> u8 {
    if scope_exact { 0 } else { 1 }
}

/// First applicable skip reason, in the fixed contract order. `None` selects.
fn cap_skip(
    card: &CapCard,
    target: &CapTarget,
    records: &[CapRecord],
    byte_budget: u64,
    bytes_used: u64,
) -> Option<(&'static str, String)> {
    if card.project != target.project {
        return Some((
            "project_mismatch",
            format!("project {} is not the target project", card.project),
        ));
    }
    if card.task_family != target.task_family {
        return Some((
            "task_family_mismatch",
            format!(
                "task_family {} is not the target task family",
                card.task_family
            ),
        ));
    }
    for evidence in &card.evidence_ids {
        // ponytail: linear lookup over at most 100 records per evidence id.
        match records
            .iter()
            .find(|record| &record.experience_id == evidence)
        {
            None => {
                return Some((
                    "evidence_not_in_history",
                    format!("evidence {evidence} is absent from the supplied history"),
                ));
            }
            Some(record) if record.project != card.project => {
                return Some((
                    "evidence_not_in_history",
                    format!("evidence {evidence} belongs to another project"),
                ));
            }
            Some(_) => {}
        }
    }
    if card.scope_exact {
        let source = card.direction_source.as_deref().unwrap_or_default();
        let record = records.iter().find(|record| record.experience_id == source);
        match (&target.direction_digest, record) {
            (None, _) => {
                return Some((
                    "direction_mismatch_exact_scope",
                    "target.direction is null, exact scope needs the same chain".to_owned(),
                ));
            }
            (Some(expected), Some(record)) if &record.direction_digest == expected => {}
            (Some(_), _) => {
                return Some((
                    "direction_mismatch_exact_scope",
                    format!("direction of experience {source} differs from the target direction"),
                ));
            }
        }
    }
    if card.bytes > byte_budget {
        return Some((
            "exceeds_byte_budget",
            format!(
                "card is {} canonical bytes, byte_budget is {byte_budget}",
                card.bytes
            ),
        ));
    }
    let remaining = byte_budget - bytes_used;
    if card.bytes > remaining {
        return Some((
            "exceeds_remaining_budget",
            format!(
                "card is {} canonical bytes, {remaining} bytes remain",
                card.bytes
            ),
        ));
    }
    None
}

fn cap_omission(card: &CapCard, reason: &'static str, detail: String) -> CapOmission {
    CapOmission {
        scope_exact: card.scope_exact,
        card_id: card.card_id.clone(),
        card_version: card.card_version,
        reason,
        detail: cap_detail(detail),
    }
}

/// Keeps `detail` inside the schema bound without splitting a character.
fn cap_detail(detail: String) -> String {
    if detail.len() <= CAP_MAX_DETAIL {
        return detail;
    }
    let mut cut = CAP_MAX_DETAIL;
    while !detail.is_char_boundary(cut) {
        cut -= 1;
    }
    detail[..cut].to_owned()
}

// ----------------------------------------------------- capsule renderer ---

fn render_marker(value: &Value, path: &str, expected: &str) -> Result<()> {
    if value.as_str() != Some(expected) {
        return Err(contract(format!("{path} must be {expected}")));
    }
    Ok(())
}

fn render_string(value: &Value, path: &str) -> Result<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| contract(format!("{path} must be a string")))
}

fn render_int(value: &Value, path: &str) -> Result<u64> {
    value
        .as_u64()
        .ok_or_else(|| contract(format!("{path} must be a non-negative integer")))
}

fn render_strings(value: &Value, path: &str) -> Result<Vec<String>> {
    let items = value
        .as_array()
        .ok_or_else(|| contract(format!("{path} must be an array")))?;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(render_string(item, &format!("{path}[{index}]"))?);
    }
    Ok(out)
}

/// Card text is data, not layout: a control character must not forge a report line.
fn render_inline(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn render_join(values: &[String]) -> String {
    if values.is_empty() {
        return "none".to_owned();
    }
    values
        .iter()
        .map(|value| render_inline(value))
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_card(index: usize, card: &Value, out: &mut String) -> Result<()> {
    let path = format!("capsule.selected[{index}]");
    let mut reader = Reader::new(card, &path)?;
    let card_id = render_string(&reader.take("card_id")?, &format!("{path}.card_id"))?;
    let card_version = render_int(
        &reader.take("card_version")?,
        &format!("{path}.card_version"),
    )?;
    render_string(&reader.take("project")?, &format!("{path}.project"))?;
    render_string(&reader.take("task_family")?, &format!("{path}.task_family"))?;
    let scope = render_string(&reader.take("scope")?, &format!("{path}.scope"))?;
    let source = reader.take("direction_source_experience_id")?;
    let condition = render_string(&reader.take("when")?, &format!("{path}.when"))?;
    let instruction = render_string(&reader.take("instruction")?, &format!("{path}.instruction"))?;
    let prevented = render_string(
        &reader.take("failure_prevented")?,
        &format!("{path}.failure_prevented"),
    )?;
    let evidence = render_strings(
        &reader.take("evidence_ids")?,
        &format!("{path}.evidence_ids"),
    )?;
    let strength = render_string(
        &reader.take("evidence_strength")?,
        &format!("{path}.evidence_strength"),
    )?;
    let uncertainty = render_string(&reader.take("uncertainty")?, &format!("{path}.uncertainty"))?;
    let tags = render_strings(&reader.take("tags")?, &format!("{path}.tags"))?;
    reader.finish()?;

    let source = match source.as_str() {
        Some(value) => value.to_owned(),
        None if source.is_null() => "none".to_owned(),
        None => {
            return Err(contract(format!(
                "{path}.direction_source_experience_id must be a string or null"
            )));
        }
    };

    out.push_str(&format!(
        "  {}. {} v{card_version} ({}, evidence_strength={})\n\
         \x20    Условие: {}\n\
         \x20    {}\n\
         \x20    Предотвращает: {}\n\
         \x20    Ограничение: {}\n\
         \x20    Источники: {} (направление из: {})\n\
         \x20    Теги: {}\n",
        index + 1,
        render_inline(&card_id),
        render_inline(&scope),
        render_inline(&strength),
        render_inline(&condition),
        render_inline(&instruction),
        render_inline(&prevented),
        render_inline(&uncertainty),
        render_join(&evidence),
        render_inline(&source),
        render_join(&tags),
    ));
    Ok(())
}

fn render_omission(index: usize, omission: &Value, out: &mut String) -> Result<()> {
    let path = format!("capsule.omitted[{index}]");
    let mut reader = Reader::new(omission, &path)?;
    let card_id = render_string(&reader.take("card_id")?, &format!("{path}.card_id"))?;
    let card_version = render_int(
        &reader.take("card_version")?,
        &format!("{path}.card_version"),
    )?;
    let reason = render_string(&reader.take("reason")?, &format!("{path}.reason"))?;
    let detail = render_string(&reader.take("detail")?, &format!("{path}.detail"))?;
    reader.finish()?;

    out.push_str(&format!(
        "  - {} v{card_version} {}: {}\n",
        render_inline(&card_id),
        render_inline(&reason),
        render_inline(&detail),
    ));
    Ok(())
}

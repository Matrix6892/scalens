//! Root-facing views over the whole store: the routing card and the ledger.
//!
//! Both read every stored row once, read-only, and group rows by the executor's
//! model family (never by exact version) through the shipped model registry.
//! A row recorded before its family's current release was first observed
//! weighs half in rates and lesson strength; it is never dropped. A row that a
//! later capture corrected (`corrects-prior`) is shown in the ledger as
//! superseded and left out of every count. Output depends only on the store and
//! the build's registry, so two runs over one store are byte-identical.
//!
//! Neither view recommends a route. Counts are evidence; one anecdote never
//! changes routing, and anything the card has no room for stays reachable
//! through `experience-query`.

use std::collections::{BTreeMap, BTreeSet};

use chrono::FixedOffset;

use super::capture::{
    CAPTURE_PREFIX, CORRECTS_PRIOR, HIDDEN_ORACLE_PREFIX, LESSON_PREFIX, SELF_CHECK_PREFIX,
    UNKNOWN, WORK_CLASS_PREFIX, capture_revision, family_name,
};
use super::*;
use crate::models;
use crate::routing::WorkClass;

/// The default card budget in bytes of UTF-8 output.
pub const CARD_DEFAULT_BYTES: usize = 1500;
/// The largest header (two 60-character filters) plus the footer and the
/// omission line fit in this minimum, so a valid budget always yields a card.
const CARD_MIN_BYTES: usize = 512;
const CARD_MAX_BYTES: usize = 65536;
const CURRENT_WEIGHT: u64 = 2;
const OLDER_WEIGHT: u64 = 1;
const CARD_LESSON_CHARS: usize = 90;
const EFFORT_ORDER: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const LEDGER_NOTE_CHARS: usize = 200;
const CARD_FOOTER: &str =
    "Details on demand: scalens learning experience-query --query FILE (project, task_family).\n";

/// Which rows a card summarizes and how large it may be.
#[derive(Clone, Debug)]
pub struct CardRequest {
    pub project: Option<String>,
    pub task_family: Option<String>,
    pub work_class: Option<String>,
    pub max_bytes: usize,
}

/// One stored row reduced to what the views read.
struct Row {
    id: String,
    at: DateTime<FixedOffset>,
    date: String,
    project: String,
    task_family: String,
    status: String,
    cause: String,
    summary: String,
    family: String,
    model_observed: String,
    model_requested: String,
    effort_observed: String,
    effort_requested: String,
    harness: String,
    harness_version: String,
    wall_ms: Option<u64>,
    oracle: Option<String>,
    self_check: Option<String>,
    work_class: Option<String>,
    plain_tags: Vec<String>,
    lessons: Vec<String>,
    prior: Option<String>,
    corrects_prior: bool,
    source_ref: Option<String>,
    capture_revision: Option<u64>,
}

fn field(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or(UNKNOWN)
        .to_owned()
}

fn strip_provider(id: &str) -> String {
    id.rsplit('/').next().unwrap_or(id).to_owned()
}

/// The executor's family: the observed ID first, then the requested one. An ID
/// no family claims stays visible as `other:<id>`.
fn row_family(observed: &str, requested: &str) -> String {
    for id in [observed, requested] {
        if id != UNKNOWN
            && let Some(family) = family_name(id)
        {
            return family.to_owned();
        }
    }
    [observed, requested]
        .into_iter()
        .find(|id| *id != UNKNOWN && !id.is_empty())
        .map_or_else(|| UNKNOWN.to_owned(), |id| format!("other:{id}"))
}

fn rows(records: &[Value]) -> Result<Vec<Row>> {
    let mut rows = Vec::with_capacity(records.len());
    for record in records {
        let recorded_at = field(record, "/recorded_at");
        let at = DateTime::parse_from_rfc3339(&recorded_at).map_err(|error| {
            contract(format!(
                "stored experience recorded_at is not RFC 3339: {error}"
            ))
        })?;
        let tags: Vec<String> = record["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let marker = |prefix: &str| {
            tags.iter()
                .find_map(|tag| tag.strip_prefix(prefix))
                .map(str::to_owned)
        };
        let captured = tags.iter().any(|tag| tag.starts_with(CAPTURE_PREFIX));
        let id = field(record, "/experience_id");
        let mut sources = record["evidence_refs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|reference| {
                captured
                    .then(|| capture_revision(reference, &id))
                    .flatten()
                    .map(|revision| (reference.to_owned(), revision))
            });
        let source = sources.next().filter(|_| sources.next().is_none());
        let summary = field(record, "/outcome/summary");
        let lessons = if captured {
            summary
                .lines()
                .filter_map(|line| line.strip_prefix(LESSON_PREFIX))
                .map(str::to_owned)
                .collect()
        } else {
            Vec::new()
        };
        let model_observed = strip_provider(&field(record, "/direction/executor/model_observed"));
        let model_requested = strip_provider(&field(record, "/direction/executor/model_requested"));
        rows.push(Row {
            id,
            at,
            date: at.format("%Y-%m-%d").to_string(),
            project: field(record, "/project"),
            task_family: field(record, "/task_family"),
            status: field(record, "/outcome/status"),
            cause: field(record, "/outcome/cause"),
            family: row_family(&model_observed, &model_requested),
            model_observed,
            model_requested,
            effort_observed: field(record, "/direction/executor/effort_observed"),
            effort_requested: field(record, "/direction/executor/effort_requested"),
            harness: field(record, "/direction/executor/harness"),
            harness_version: field(record, "/direction/executor/harness_version"),
            wall_ms: record.pointer("/cost/wall_ms").and_then(Value::as_u64),
            oracle: marker(HIDDEN_ORACLE_PREFIX),
            self_check: marker(SELF_CHECK_PREFIX),
            work_class: marker(WORK_CLASS_PREFIX),
            plain_tags: tags
                .iter()
                .filter(|tag| {
                    ![
                        CAPTURE_PREFIX,
                        HIDDEN_ORACLE_PREFIX,
                        SELF_CHECK_PREFIX,
                        WORK_CLASS_PREFIX,
                    ]
                    .iter()
                    .any(|prefix| tag.starts_with(prefix))
                        && tag.as_str() != CORRECTS_PRIOR
                })
                .cloned()
                .collect(),
            corrects_prior: tags.iter().any(|tag| tag == CORRECTS_PRIOR),
            source_ref: source.as_ref().map(|(reference, _)| reference.clone()),
            capture_revision: source.map(|(_, revision)| revision),
            lessons,
            prior: record["prior_experience_id"].as_str().map(str::to_owned),
            summary,
        });
    }
    rows.sort_by(|left, right| left.at.cmp(&right.at).then_with(|| left.id.cmp(&right.id)));
    Ok(rows)
}

/// Only a correction of the same machine source can replace an observation.
/// Sibling corrections still describe one attempt: the highest generated
/// revision is current, even with equal/backdated timestamps or IDs r9/r10.
/// Manual rows and malformed historical correction edges stay independent.
fn replacements(rows: &[Row]) -> BTreeMap<String, String> {
    let by_id: BTreeMap<&str, &Row> = rows.iter().map(|row| (row.id.as_str(), row)).collect();
    let mut eligible = Vec::new();
    let mut latest: BTreeMap<&str, (&Row, u64)> = BTreeMap::new();
    for row in rows {
        let (Some(source), Some(revision)) = (&row.source_ref, row.capture_revision) else {
            continue;
        };
        let valid = revision == 1
            || (row.corrects_prior
                && row
                    .prior
                    .as_deref()
                    .and_then(|prior| by_id.get(prior))
                    .is_some_and(|prior| {
                        prior.source_ref.as_ref() == Some(source)
                            && prior.capture_revision.is_some_and(|prior| prior < revision)
                    }));
        if !valid {
            continue;
        }
        eligible.push(row);
        latest
            .entry(source)
            .and_modify(|current| {
                if revision > current.1 {
                    *current = (row, revision);
                }
            })
            .or_insert((row, revision));
    }
    eligible
        .into_iter()
        .filter_map(|row| {
            let (current, _) = latest.get(row.source_ref.as_deref()?)?;
            (row.id != current.id).then(|| (row.id.clone(), current.id.clone()))
        })
        .collect()
}

/// When each family's current registry release was first observed.
fn epoch_starts(rows: &[&Row]) -> BTreeMap<String, DateTime<FixedOffset>> {
    let registry = models::registry();
    let mut starts: BTreeMap<String, DateTime<FixedOffset>> = BTreeMap::new();
    for row in rows {
        if registry.latest(&row.family) == Some(row.model_observed.as_str()) {
            starts
                .entry(row.family.clone())
                .and_modify(|start| *start = (*start).min(row.at))
                .or_insert(row.at);
        }
    }
    starts
}

fn weight(row: &Row, starts: &BTreeMap<String, DateTime<FixedOffset>>) -> u64 {
    match starts.get(&row.family) {
        Some(start) if row.at >= *start => CURRENT_WEIGHT,
        _ => OLDER_WEIGHT,
    }
}

struct Lesson {
    text: String,
    count: usize,
    weight: u64,
}

#[derive(Default)]
struct EffortStats {
    n: usize,
    accepted: usize,
    walls: Vec<u64>,
}

#[derive(Default)]
struct Stats {
    n: usize,
    current: usize,
    accepted: usize,
    revised: usize,
    failed: usize,
    abandoned: usize,
    weight_total: u64,
    weight_accepted: u64,
    walls: Vec<u64>,
    efforts: BTreeMap<String, EffortStats>,
    oracle_passed: usize,
    oracle_total: usize,
    causes: BTreeMap<String, usize>,
    lessons: BTreeMap<String, Lesson>,
    win_families: BTreeMap<String, usize>,
    win_tags: BTreeMap<String, usize>,
}

impl Stats {
    fn add(&mut self, row: &Row, weight: u64) {
        self.n += 1;
        if weight == CURRENT_WEIGHT {
            self.current += 1;
        }
        self.weight_total += weight;
        match row.status.as_str() {
            "accepted" => {
                self.accepted += 1;
                self.weight_accepted += weight;
                *self
                    .win_families
                    .entry(row.task_family.clone())
                    .or_default() += 1;
                for tag in &row.plain_tags {
                    *self.win_tags.entry(tag.clone()).or_default() += 1;
                }
            }
            "revised" => self.revised += 1,
            "failed" => self.failed += 1,
            _ => self.abandoned += 1,
        }
        if row.status != "accepted" {
            *self.causes.entry(row.cause.clone()).or_default() += 1;
        }
        if let Some(wall) = row.wall_ms {
            self.walls.push(wall);
        }
        let effort = if EFFORT_ORDER.contains(&row.effort_observed.as_str()) {
            Some(row.effort_observed.clone())
        } else if EFFORT_ORDER.contains(&row.effort_requested.as_str()) {
            Some(format!("{}?", row.effort_requested))
        } else {
            None
        };
        if let Some(effort) = effort {
            let stats = self.efforts.entry(effort).or_default();
            stats.n += 1;
            stats.accepted += usize::from(row.status == "accepted");
            if let Some(wall) = row.wall_ms {
                stats.walls.push(wall);
            }
        }
        match row.oracle.as_deref() {
            Some("passed") => {
                self.oracle_passed += 1;
                self.oracle_total += 1;
            }
            Some("failed") => self.oracle_total += 1,
            _ => {}
        }
        for lesson in &row.lessons {
            let key = lesson
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            let entry = self.lessons.entry(key).or_insert_with(|| Lesson {
                text: lesson.clone(),
                count: 0,
                weight: 0,
            });
            entry.count += 1;
            entry.weight += weight;
        }
    }

    fn median_wall(&self) -> Option<u64> {
        median_wall(&self.walls)
    }

    fn weighted_accept_percent(&self) -> u64 {
        if self.weight_total == 0 {
            return 0;
        }
        (self.weight_accepted * 100 + self.weight_total / 2) / self.weight_total
    }

    fn strongest_lessons(&self, limit: usize) -> Vec<&Lesson> {
        let mut lessons: Vec<&Lesson> = self.lessons.values().collect();
        lessons.sort_by(|left, right| {
            right
                .weight
                .cmp(&left.weight)
                .then_with(|| right.count.cmp(&left.count))
                .then_with(|| left.text.cmp(&right.text))
        });
        lessons.truncate(limit);
        lessons
    }
}

fn median_wall(values: &[u64]) -> Option<u64> {
    let mut walls = values.to_vec();
    walls.sort_unstable();
    let middle = walls.len() / 2;
    match walls.len() {
        0 => None,
        length if length % 2 == 1 => Some(walls[middle]),
        _ => Some((walls[middle - 1] + walls[middle]) / 2),
    }
}

fn top(map: &BTreeMap<String, usize>, limit: usize) -> Vec<(&str, usize)> {
    let mut entries: Vec<(&str, usize)> = map
        .iter()
        .map(|(key, count)| (key.as_str(), *count))
        .collect();
    entries.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(right.0)));
    entries.truncate(limit);
    entries
}

fn joined(entries: &[(&str, usize)]) -> String {
    entries
        .iter()
        .map(|(key, count)| format!("{} {count}", inline(key)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Stored text is data, not layout: a control character must not forge a line.
fn inline(value: &str) -> String {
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

fn shortened(value: &str, limit: usize) -> String {
    let value = inline(value);
    if value.chars().count() <= limit {
        return value;
    }
    let mut out: String = value.chars().take(limit).collect();
    out.push('…');
    out
}

/// Families by observation count, then name.
fn aggregate(
    rows: &[&Row],
    starts: &BTreeMap<String, DateTime<FixedOffset>>,
) -> Vec<(String, Stats)> {
    let mut families: BTreeMap<String, Stats> = BTreeMap::new();
    for row in rows {
        families
            .entry(row.family.clone())
            .or_default()
            .add(row, weight(row, starts));
    }
    let mut ordered: Vec<(String, Stats)> = families.into_iter().collect();
    ordered.sort_by(|left, right| right.1.n.cmp(&left.1.n).then_with(|| left.0.cmp(&right.0)));
    ordered
}

fn card_duration(millis: u64) -> String {
    if millis < 120_000 {
        format!("{}s", millis / 1000)
    } else {
        format!("{}m", millis / 60_000)
    }
}

fn card_section(family: &str, stats: &Stats) -> String {
    let median = stats
        .median_wall()
        .map_or_else(|| "n/a".to_owned(), card_duration);
    let oracle = if stats.oracle_total == 0 {
        "n/a".to_owned()
    } else {
        format!("{}/{}", stats.oracle_passed, stats.oracle_total)
    };
    let mut out = format!(
        "{} n={} cur={}: acc {} rev {} fail {} aband {} · w-acc {}% · median {median} · oracle {oracle}\n",
        inline(family),
        stats.n,
        stats.current,
        stats.accepted,
        stats.revised,
        stats.failed,
        stats.abandoned,
        stats.weighted_accept_percent(),
    );
    let efforts = EFFORT_ORDER
        .into_iter()
        .flat_map(|level| [level.to_owned(), format!("{level}?")])
        .filter_map(|level| {
            let stats = stats.efforts.get(&level)?;
            let median = median_wall(&stats.walls).map_or_else(|| "n/a".to_owned(), card_duration);
            Some(format!("{level} {}/{} {median}", stats.accepted, stats.n))
        })
        .collect::<Vec<_>>();
    if !efforts.is_empty() {
        out.push_str(&format!("  effort: {}\n", efforts.join(", ")));
    }
    let causes = top(&stats.causes, 2);
    if !causes.is_empty() {
        out.push_str(&format!("  causes: {}\n", joined(&causes)));
    }
    let lessons = stats.strongest_lessons(2);
    if !lessons.is_empty() {
        let text = lessons
            .iter()
            .map(|lesson| {
                format!(
                    "[{}] {}",
                    lesson.count,
                    shortened(&lesson.text, CARD_LESSON_CHARS)
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        out.push_str(&format!("  lessons: {text}\n"));
    }
    let families = top(&stats.win_families, 3);
    let tags = top(&stats.win_tags, 3);
    if !families.is_empty() {
        let mut hints = format!("  wins: {}", joined(&families));
        if !tags.is_empty() {
            hints.push_str(&format!(" | tags: {}", joined(&tags)));
        }
        hints.push('\n');
        out.push_str(&hints);
    }
    out
}

impl LearningCycle {
    /// The compact routing card. Never longer than `max_bytes`; families that do
    /// not fit are counted, not shown.
    pub fn routing_card(&self, request: &CardRequest) -> Result<String> {
        if !(CARD_MIN_BYTES..=CARD_MAX_BYTES).contains(&request.max_bytes) {
            return Err(contract(format!(
                "--max-bytes must be in {CARD_MIN_BYTES}..={CARD_MAX_BYTES}"
            )));
        }
        if let Some(work_class) = &request.work_class {
            WorkClass::parse(work_class)
                .map_err(|error| contract(format!("--work-class: {error}")))?;
        }
        let all = rows(&load_all(&self.root)?)?;
        let replaced = replacements(&all);
        let live: Vec<&Row> = all
            .iter()
            .filter(|row| !replaced.contains_key(&row.id))
            .collect();
        let starts = epoch_starts(&live);
        let selected: Vec<&Row> = live
            .iter()
            .copied()
            .filter(|row| {
                request
                    .project
                    .as_ref()
                    .is_none_or(|project| &row.project == project)
            })
            .filter(|row| {
                request
                    .task_family
                    .as_ref()
                    .is_none_or(|family| &row.task_family == family)
            })
            .filter(|row| {
                request
                    .work_class
                    .as_ref()
                    .is_none_or(|class| row.work_class.as_ref() == Some(class))
            })
            .collect();
        let families = aggregate(&selected, &starts);

        let any =
            |value: &Option<String>| value.as_deref().map_or_else(|| "any".to_owned(), inline);
        let mut out = format!(
            "Routing card: {} of {} stored rows (project {}, task_family {}, work_class {}). \
             Evidence counts, never a route change; rows before a family's current release weigh half.\n",
            selected.len(),
            all.len(),
            shortened(&any(&request.project), 60),
            shortened(&any(&request.task_family), 60),
            any(&request.work_class),
        );
        if families.is_empty() {
            out.push_str("No observations match.\n");
        }
        let reserve = format!(
            "+{} more families: experience-query only.\n",
            families.len()
        )
        .len();
        if out.len() + CARD_FOOTER.len() + reserve > request.max_bytes {
            return Err(contract(format!(
                "--max-bytes {} cannot hold the card header; use at least {}",
                request.max_bytes,
                out.len() + CARD_FOOTER.len() + reserve
            )));
        }
        let mut omitted = 0;
        for (index, (family, stats)) in families.iter().enumerate() {
            let section = card_section(family, stats);
            let later = families.len() - index - 1;
            let needed =
                out.len() + section.len() + CARD_FOOTER.len() + if later > 0 { reserve } else { 0 };
            if needed > request.max_bytes {
                omitted = families.len() - index;
                break;
            }
            out.push_str(&section);
        }
        if omitted > 0 {
            out.push_str(&format!(
                "+{omitted} more families: experience-query only.\n"
            ));
        }
        out.push_str(CARD_FOOTER);
        debug_assert!(out.len() <= request.max_bytes);
        Ok(out)
    }

    /// The generated human ledger: every stored row and the current
    /// conclusions, in Markdown.
    pub fn ledger_markdown(&self, project: Option<&str>) -> Result<String> {
        let all = rows(&load_all(&self.root)?)?;
        let replacement = replacements(&all);
        let shown: Vec<&Row> = all
            .iter()
            .filter(|row| project.is_none_or(|project| row.project == project))
            .collect();
        let live: Vec<&Row> = all
            .iter()
            .filter(|row| !replacement.contains_key(&row.id))
            .collect();
        let starts = epoch_starts(&live);
        let counted: Vec<&Row> = shown
            .iter()
            .copied()
            .filter(|row| !replacement.contains_key(&row.id))
            .collect();

        let mut out = String::new();
        out.push_str("# Журнал наблюдений за воркерами (сгенерирован)\n\n");
        out.push_str(&format!(
            "Сгенерировано командой `scalens learning ledger --format md` из хранилища опыта: \
             {} строк{}. Не редактировать вручную: источник — SQLite-хранилище, полные записи — \
             `scalens learning experience-query`.\n\n",
            shown.len(),
            project.map_or_else(String::new, |project| format!(", проект {}", cell(project))),
        ));
        out.push_str(
            "Одна строка — одно наблюдение, а не правило. Счётчики — свидетельства: \
             ни журнал, ни карточка не меняют маршрут, и один анекдот не меняет routing.\n\n",
        );
        out.push_str("## Наблюдения\n\n");
        out.push_str(
            "| Дата | ID | Задача | Исполнитель (модель / effort / harness) | Итог | Причина | Время | Скрытый оракул | Самопроверка | Заметки |\n",
        );
        out.push_str("|---|---|---|---|---|---|---|---|---|---|\n");
        for row in &shown {
            let model = if row.model_observed == UNKNOWN {
                format!("unknown (запрошено {})", row.model_requested)
            } else {
                row.model_observed.clone()
            };
            let effort = if row.effort_observed == UNKNOWN {
                format!("{} (запрошено)", row.effort_requested)
            } else {
                row.effort_observed.clone()
            };
            let mut status = status_ru(&row.status).to_owned();
            if let Some(by) = replacement.get(row.id.as_str()) {
                status.push_str(&format!(" (заменено `{by}`)"));
            }
            let notes = if row.lessons.is_empty() {
                row.summary.lines().next().unwrap_or_default().to_owned()
            } else {
                format!("Уроки: {}", row.lessons.join("; "))
            };
            out.push_str(&format!(
                "| {} | `{}` | {} | {} / {} / {} {} | {} | {} | {} | {} | {} | {} |\n",
                row.date,
                cell(&row.id),
                cell(&row.task_family),
                cell(&model),
                cell(&effort),
                cell(&row.harness),
                cell(&row.harness_version),
                status,
                cell(&row.cause),
                row.wall_ms.map_or_else(|| "н/д".to_owned(), duration_ru),
                oracle_ru(row.oracle.as_deref()),
                row.self_check
                    .as_deref()
                    .map_or_else(|| "—".to_owned(), cell),
                cell(&shortened(&notes, LEDGER_NOTE_CHARS)),
            ));
        }
        out.push_str("\n## Текущие выводы (счётчики, не правила)\n\n");
        let families = aggregate(&counted, &starts);
        if families.is_empty() {
            out.push_str("Наблюдений нет.\n");
        }
        for (family, stats) in &families {
            let median = stats
                .median_wall()
                .map_or_else(|| "н/д".to_owned(), duration_ru);
            let oracle = if stats.oracle_total == 0 {
                "н/д".to_owned()
            } else {
                format!("{}/{}", stats.oracle_passed, stats.oracle_total)
            };
            out.push_str(&format!(
                "- **{}**: {} наблюдений (текущий релиз: {}); принято {}, доработано {}, \
                 провалено {}, брошено {}; взвешенная доля принятых {}%; медиана {median}; \
                 скрытый оракул {oracle}",
                cell(family),
                stats.n,
                stats.current,
                stats.accepted,
                stats.revised,
                stats.failed,
                stats.abandoned,
                stats.weighted_accept_percent(),
            ));
            let causes = top(&stats.causes, 3);
            if !causes.is_empty() {
                out.push_str(&format!("; причины неудач: {}", cell(&joined(&causes))));
            }
            let lessons = stats.strongest_lessons(5);
            if !lessons.is_empty() {
                let text = lessons
                    .iter()
                    .map(|lesson| format!("[{}] {}", lesson.count, lesson.text))
                    .collect::<Vec<_>>()
                    .join("; ");
                out.push_str(&format!("; уроки: {}", cell(&text)));
            }
            let wins = top(&stats.win_families, 5);
            if !wins.is_empty() {
                out.push_str(&format!("; удачные задачи: {}", cell(&joined(&wins))));
            }
            out.push_str(".\n");
        }
        Ok(out)
    }

    /// Whether each identifier names a stored row. A missing store holds none.
    pub fn experience_ids_present(&self, ids: &[String]) -> Result<Vec<bool>> {
        let stored: BTreeSet<String> = load_all(&self.root)?
            .iter()
            .filter_map(|record| record["experience_id"].as_str().map(str::to_owned))
            .collect();
        Ok(ids.iter().map(|id| stored.contains(id)).collect())
    }
}

fn status_ru(status: &str) -> &'static str {
    match status {
        "accepted" => "принято",
        "revised" => "доработано",
        "failed" => "провалено",
        _ => "брошено",
    }
}

fn oracle_ru(oracle: Option<&str>) -> &'static str {
    match oracle {
        Some("passed") => "прошёл",
        Some("failed") => "не прошёл",
        Some("none") => "не было",
        _ => "—",
    }
}

fn duration_ru(millis: u64) -> String {
    if millis < 120_000 {
        format!("{} с", millis / 1000)
    } else {
        format!("{} мин", millis / 60_000)
    }
}

/// One Markdown table cell: no pipe and no line break may escape it.
fn cell(value: &str) -> String {
    inline(value).replace('|', "\\|")
}

use super::ledger::Event;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct ToolManifest {
    pub version: u32,
    pub tools: Vec<Tool>,
}

#[derive(Deserialize)]
pub struct Tool {
    pub id: String,
    pub binary: String,
    pub primitives: Vec<String>,
    pub domains: Vec<String>,
    #[serde(default)]
    pub pin_tool: Option<String>,
    pub invoke_hint: String,
}

const PRIMITIVES: &[(&str, &[&str])] = &[
    (
        "confirm_filter",
        &[
            "confirm=\"0\"",
            "confirm=0",
            "confirm == \"0\"",
            "unconfirmed",
            "incomplete candle",
            "partial bar",
            "r[8]",
        ],
    ),
    (
        "hash_provenance",
        &[
            "sha256",
            "input_sha256sums",
            "sha256sum",
            "digest mismatch",
            "path drift",
            "relative path",
        ],
    ),
    (
        "option_math",
        &[
            "quant-shock",
            "quant-okx",
            "option",
            "bsm",
            "put payoff",
            "inverse-vs-usdt",
            "reciprocal",
            "block_bootstrap",
            "expected_value",
        ],
    ),
    (
        "fee_currency_nav",
        &[
            "err-27",
            "settlement currency",
            "fee sensitivity",
            "usd/usdt",
            "btc and usd",
            "nav",
            "multiplier",
            "unit drift",
            "fc-6",
        ],
    ),
    (
        "json_schema_syntax",
        &[
            "json parse",
            "invalid json",
            "yaml",
            "toml",
            "schema mismatch",
            "truncated json",
        ],
    ),
    (
        "file_diff_verify",
        &[
            "byte-identical",
            "diff mismatch",
            "line count",
            "stale copy",
        ],
    ),
    (
        "log_slice_noise",
        &["stdout truncat", "noisy log", "enospc", "fc-25", "pycache"],
    ),
    (
        "rust_fp_lint",
        &[
            "fplint",
            "clippy",
            "unwrap",
            "as_conversions",
            "too_many_lines",
        ],
    ),
];

pub fn outcome_starts(outcome: &str, prefixes: &[&str]) -> bool {
    let outcome = outcome.to_ascii_lowercase();
    prefixes.iter().any(|prefix| outcome.starts_with(prefix))
}

pub fn is_failure(event: &Event) -> bool {
    event.failure_class.is_some()
        || outcome_starts(&event.outcome, &["blocked", "crashed", "rework", "failed"])
}

#[derive(Default)]
pub struct Evidence {
    primitives: BTreeMap<&'static str, Hits>,
}

#[derive(Default)]
struct Hits {
    incidents: BTreeSet<(String, String)>,
    has_p0: bool,
}

impl Evidence {
    fn add(&mut self, source: &str, id: &str, text: &str, p0: bool) {
        let text = text.to_lowercase();
        for (primitive, patterns) in PRIMITIVES {
            if patterns.iter().any(|pattern| text.contains(pattern)) {
                let hits = self.primitives.entry(primitive).or_default();
                hits.incidents.insert((source.into(), id.into()));
                hits.has_p0 |= p0;
            }
        }
    }

    pub fn events(&mut self, events: &[Event]) {
        for (index, event) in events.iter().enumerate() {
            self.event(event, &format!("row:{index}"), None);
        }
    }

    pub fn event(&mut self, event: &Event, fallback_id: &str, summary: Option<&str>) {
        if !is_failure(event) {
            return;
        }
        let source = format!("ledger:{}", event.project);
        let id = event.incident_id.as_deref().or(event.attempt_id.as_deref());
        let identity = id.map_or_else(|| fallback_id.to_owned(), |id| format!("id:{id}"));
        for text in [
            event.failure_class.as_deref(),
            event.task_class.as_deref(),
            event.block_reason.as_deref(),
            Some(&event.outcome),
            summary,
        ]
        .into_iter()
        .flatten()
        {
            self.add(&source, &identity, text, false);
        }
    }

    pub fn verdict(&mut self, source: &str, verdict: &Value) {
        for key in ["p0_bugs", "p1_notes", "findings", "defects"] {
            let Some(items) = verdict.get(key).and_then(Value::as_array) else {
                continue;
            };
            for (index, item) in items.iter().enumerate() {
                let p0 = key == "p0_bugs"
                    || ["severity", "priority"].iter().any(|field| {
                        item.get(field)
                            .and_then(Value::as_str)
                            .is_some_and(|v| v.eq_ignore_ascii_case("p0"))
                    });
                self.defect(source, &format!("{key}:{index}"), item, p0);
            }
        }
    }

    fn defect(&mut self, source: &str, id: &str, item: &Value, p0: bool) {
        match item {
            Value::String(text) => self.add(source, id, text, p0),
            Value::Array(items) => {
                for item in items {
                    self.defect(source, id, item, p0);
                }
            }
            Value::Object(fields) => {
                for (key, value) in fields {
                    self.add(source, id, key, p0);
                    self.defect(source, id, value, p0);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => (),
        }
    }

    pub fn suggest(&self, tools: &[Tool], present: &BTreeSet<&str>) -> Vec<Value> {
        self.primitives.iter().filter_map(|(&primitive, hits)| {
            let incidents = hits.incidents.len();
            let sources: BTreeSet<_> = hits.incidents.iter().map(|(source, _)| source).collect();
            let has_p0 = hits.has_p0;
            if let Some(tool) = tools.iter().find(|t| t.primitives.iter().any(|p| p == primitive)) {
                return Some(json!({"action":"bind_existing", "primitive":primitive,
                    "tool_id":tool.id, "binary":tool.binary, "binary_present":present.contains(tool.binary.as_str()),
                    "invoke_hint":tool.invoke_hint, "incidents":incidents, "has_p0":has_p0, "sources":sources}));
            }
            (has_p0 || (incidents >= 2 && sources.len() >= 2)).then(|| json!({
                "action":"toolsmith_proposal", "primitive":primitive, "incidents":incidents, "has_p0":has_p0,
                "recommended_builder":"gpt-6.2-astra:high / gpt-6-luna:xhigh", "sources":sources,
                "contract":{"requires_positive_and_negative_mutant_test":true, "requires_sha256_pin":true,
                    "delete_prose_rule_after_pin":true}
            }))
        }).collect()
    }
}

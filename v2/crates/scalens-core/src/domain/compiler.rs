use super::ledger::Event;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(try_from = "RawToolManifest")]
pub struct ToolManifest(Vec<Tool>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawToolManifest {
    version: u32,
    tools: Vec<Tool>,
}

impl TryFrom<RawToolManifest> for ToolManifest {
    type Error = &'static str;
    fn try_from(raw: RawToolManifest) -> Result<Self, Self::Error> {
        if raw.version != 1 { return Err("unsupported tools.json version"); }
        let mut ids = BTreeSet::new();
        for tool in &raw.tools {
            if tool.id.trim().is_empty() || !ids.insert(&tool.id) || tool.binary.trim().is_empty() {
                return Err("tool requires a unique nonempty id and a nonempty binary");
            }
        }
        Ok(Self(raw.tools))
    }
}

impl ToolManifest {
    pub fn tools(&self) -> &[Tool] {
        &self.0
    }

    pub fn into_tools(self) -> Vec<Tool> {
        self.0
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub id: String,
    pub binary: String,
    pub primitives: Vec<String>,
    pub domains: Vec<String>,
    #[serde(default)]
    pub pin_tool: Option<String>,
    pub invoke_hint: String,
}

pub struct VerdictDefect {
    pub source: String,
    pub id: String,
    pub text: String,
    pub is_p0: bool,
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ToolSuggestion {
    BindExisting {
        #[serde(flatten)]
        evidence: SuggestionEvidence,
        tool_id: String,
        binary: String,
        binary_present: bool,
        invoke_hint: String,
    },
    ToolsmithProposal {
        #[serde(flatten)]
        evidence: SuggestionEvidence,
        recommended_builder: &'static str,
        contract: ToolContract,
    },
}

#[derive(Serialize)]
pub struct SuggestionEvidence {
    primitive: &'static str,
    incidents: usize,
    has_p0: bool,
    sources: BTreeSet<String>,
}

#[derive(Serialize)]
pub struct ToolContract {
    requires_positive_and_negative_mutant_test: Required,
    requires_sha256_pin: Required,
    delete_prose_rule_after_pin: Required,
}

struct Required;

impl Serialize for Required {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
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
    (
        "rust_ironclad",
        &["ironclad", "compile_fail", "proptest", "exhaustive bfs", "shadow model", "scalens-gate", "try_from"],
    ),
    (
        "mutation_coverage",
        &["mutation_coverage", "mutate-check", "missed variant", "mutant", "fault-injected"],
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
            Some(event.outcome.as_str()),
            summary,
        ]
        .into_iter()
        .flatten()
        {
            self.add(&source, &identity, text, false);
        }
    }

    pub fn verdict(&mut self, defects: &[VerdictDefect]) {
        for defect in defects {
            self.add(&defect.source, &defect.id, &defect.text, defect.is_p0);
        }
    }

    pub fn suggest(&self, tools: &[Tool], present: &BTreeSet<&str>) -> Vec<ToolSuggestion> {
        self.primitives.iter().filter_map(|(&primitive, hits)| {
            let incidents = hits.incidents.len();
            let sources = hits.incidents.iter().map(|(source, _)| source.clone()).collect();
            let evidence = SuggestionEvidence { primitive, incidents, has_p0: hits.has_p0, sources };
            if let Some(tool) = tools.iter().find(|t| t.primitives.iter().any(|p| p == primitive)) {
                return Some(ToolSuggestion::BindExisting { evidence, tool_id: tool.id.clone(),
                    binary: tool.binary.clone(), binary_present: present.contains(tool.binary.as_str()),
                    invoke_hint: tool.invoke_hint.clone() });
            }
            (hits.has_p0 || (incidents >= 2 && evidence.sources.len() >= 2)).then_some(
                ToolSuggestion::ToolsmithProposal { evidence,
                    recommended_builder: "gpt-6.2-astra:high / gpt-6-luna:xhigh",
                    contract: ToolContract { requires_positive_and_negative_mutant_test: Required,
                        requires_sha256_pin: Required, delete_prose_rule_after_pin: Required },
                })
        }).collect()
    }
}

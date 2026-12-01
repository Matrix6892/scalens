use super::compiler::Tool;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

mod audit;
pub use audit::{AuditReport, audit};

#[derive(Deserialize)]
#[serde(try_from = "RawRuleManifest")]
pub struct RuleManifest(Vec<Rule>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRuleManifest {
    version: u32,
    rules: Vec<Rule>,
}

impl TryFrom<RawRuleManifest> for RuleManifest {
    type Error = &'static str;
    fn try_from(raw: RawRuleManifest) -> Result<Self, Self::Error> {
        if raw.version != 1 { return Err("unsupported rules.json version"); }
        let mut ids = BTreeSet::new();
        for rule in &raw.rules {
            if rule.id.trim().is_empty() || !ids.insert(&rule.id) || rule.text.trim().is_empty() {
                return Err("rule requires a unique nonempty id and nonempty text");
            }
        }
        Ok(Self(raw.rules))
    }
}

impl RuleManifest {
    pub fn rules(&self) -> &[Rule] {
        &self.0
    }

    pub fn into_rules(self) -> Vec<Rule> {
        self.0
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    L0,
    L1,
    L2,
    L3,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Active,
    CanaryDue,
    Retired,
    Rollback,
}

#[derive(Default)]
pub struct Scope {
    pub coordinator: Option<String>,
    pub model: Option<String>,
    pub release: Option<String>,
    pub effort: Option<String>,
    pub task_class: Option<String>,
    pub domain: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    layer: Layer,
    coordinator: Option<String>,
    model: Option<String>,
    release: Option<String>,
    effort: Option<String>,
    task_class: Option<String>,
    domain: Option<String>,
    #[serde(default, rename = "max_tokens")]
    _max_tokens: Option<usize>,
    text: String,
    canary_cmd: Option<String>,
    status: Status,
    added_fc: Option<String>,
    created_at: Option<String>,
    #[serde(default)]
    collateral_fcs: Vec<String>,
}

fn exact(selector: Option<&str>, actual: Option<&str>) -> bool {
    selector.is_none_or(|s| actual.is_some_and(|a| s.eq_ignore_ascii_case(a)))
}

fn general(selector: Option<&str>, actual: Option<&str>) -> bool {
    selector.is_some_and(|s| s.eq_ignore_ascii_case("all")) || exact(selector, actual)
}

fn model_match(selector: Option<&str>, actual: Option<&str>) -> bool {
    selector.is_none_or(|s| {
        actual.is_some_and(|a| {
            s.eq_ignore_ascii_case(a)
                || a.rsplit_once('/').is_some_and(|(_, tail)| s.eq_ignore_ascii_case(tail))
        })
    })
}

impl Rule {
    fn applies(&self, requested: &Scope) -> bool {
        let s = self;
        let narrow = [
            (s.coordinator.as_deref(), requested.coordinator.as_deref()),
            (s.release.as_deref(), requested.release.as_deref()),
            (s.effort.as_deref(), requested.effort.as_deref()),
        ]
        .into_iter()
        .all(|(a, b)| exact(a, b))
            && model_match(s.model.as_deref(), requested.model.as_deref());
        self.status == Status::Active
            && narrow
            && match self.layer {
                Layer::L0 | Layer::L2 => {
                    general(s.domain.as_deref(), requested.domain.as_deref())
                        && general(s.task_class.as_deref(), requested.task_class.as_deref())
                }
                Layer::L1 => false,
                Layer::L3 => {
                    exact(s.domain.as_deref(), requested.domain.as_deref())
                        && exact(s.task_class.as_deref(), requested.task_class.as_deref())
                }
            }
    }
}

#[derive(Serialize)]
pub struct Compiled {
    pub compiled_markdown: String,
    brief_sha256: String,
    l2_l3_tokens: usize,
    max_tokens: usize,
    included_tools: Vec<String>,
    included_rules: Vec<String>,
    omitted_over_budget: Vec<String>,
    budget_warning: Option<&'static str>,
}

fn section(markdown: &mut String, title: &str, layer: Layer, rules: &[&Rule]) {
    markdown.push_str(&format!("\n## {title}\n\n"));
    for rule in rules.iter().filter(|r| r.layer == layer) {
        markdown.push_str(&rule.text);
        markdown.push_str("\n\n");
    }
}

fn select_rules<'a>(
    rules: &'a [Rule],
    scope: &Scope,
    max_tokens: usize,
) -> (Vec<&'a Rule>, Vec<String>, usize) {
    let mut l2_l3_tokens = 0;
    let mut included_rules = Vec::new();
    let mut omitted_over_budget = Vec::new();
    let mut selected: Vec<_> = rules.iter().filter(|r| r.applies(scope)).collect();
    selected.sort_by(|a, b| (a.layer, &a.id).cmp(&(b.layer, &b.id)));
    for r in selected {
        let tokens = r
            .text
            .split_whitespace()
            .count()
            .max(r.text.chars().count().div_ceil(4));
        if r.layer != Layer::L0 {
            if tokens > max_tokens - l2_l3_tokens {
                omitted_over_budget.push(r.id.clone());
                continue;
            }
            l2_l3_tokens += tokens;
        }
        included_rules.push(r);
    }
    (included_rules, omitted_over_budget, l2_l3_tokens)
}

fn select_tools<'a>(tools: &'a [Tool], scope: &Scope) -> Vec<&'a Tool> {
    let mut tools: Vec<_> = tools
        .iter()
        .filter(|t| {
            t.domains.is_empty()
                || t.domains
                    .iter()
                    .any(|d| general(Some(d), scope.domain.as_deref()))
        })
        .collect();
    tools.sort_by(|a, b| a.id.cmp(&b.id));
    tools
}

fn render_tools(markdown: &mut String, tools: &[&Tool]) {
    markdown.push_str("\n## L1 Bound Deterministic Tools\n\n");
    for t in tools {
        let pin = t
            .pin_tool
            .as_ref()
            .map_or_else(String::new, |p| format!(" (pin: {p})"));
        markdown.push_str(&format!(
            "- {}: {}{pin}. {}\n",
            t.id, t.binary, t.invoke_hint
        ));
    }
}

pub fn compile(
    tools: &[Tool],
    rules: &[Rule],
    scope: &Scope,
    base: &str,
    budget: usize,
) -> Compiled {
    let max_tokens = budget.min(250);
    let (rules, omitted_over_budget, l2_l3_tokens) = select_rules(rules, scope, max_tokens);
    let tools = select_tools(tools, scope);
    let mut markdown = String::from(base);
    section(&mut markdown, "L0 Safety", Layer::L0, &rules);
    render_tools(&mut markdown, &tools);
    section(&mut markdown, "L2 Task-Class Invariants", Layer::L2, &rules);
    section(&mut markdown, "L3 Model/Pair Overrides", Layer::L3, &rules);
    let budget_warning =
        (!omitted_over_budget.is_empty()).then_some("OVER_TOKEN_BUDGET_CRYSTALLIZE_TO_TOOL");
    Compiled {
        brief_sha256: format!("{:x}", Sha256::digest(markdown.as_bytes())),
        compiled_markdown: markdown,
        l2_l3_tokens,
        max_tokens,
        included_rules: rules.into_iter().map(|r| r.id.clone()).collect(),
        omitted_over_budget,
        included_tools: tools.into_iter().map(|t| t.id.clone()).collect(),
        budget_warning,
    }
}

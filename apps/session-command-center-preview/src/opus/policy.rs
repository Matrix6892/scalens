//! Pure policy used by the subscription Opus adapter.
//!
//! This is intentionally free of process, network, credential, and
//! filesystem operations.  The MCP layer can therefore resolve a request
//! before it starts Claude Code, and tests can exercise the safety rules
//! without spending a provider call.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;
use std::str::FromStr;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::error::BridgeError;

pub const EFFORT_LEVELS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
pub const EFFORT_INPUTS: &[&str] = &["auto", "low", "medium", "high", "xhigh", "max"];
pub const CLAUDE_WORKFLOWS: &[&str] = &[
    "none",
    "code-review",
    "security-review",
    "simplify",
    "verify",
    "dataviz",
    "deep-research",
];
pub const FANOUT_MODES: &[&str] = &["none", "small"];
pub const FILESYSTEM_ACCESS_MODES: &[&str] = &["none", "read-only", "isolated-worktree"];
pub const ALLOWED_SLASH_COMMANDS: &[&str] = &[
    "/code-review",
    "/security-review",
    "/simplify",
    "/verify",
    "/dataviz",
    "/deep-research",
];
pub const OPUS_PASS_TAGS: &[&str] = &["opus-produce", "opus-challenge", "independent-opinion"];
pub const COLLABORATION_CONTROL_TAGS: &[&str] = &[
    "opus-produce",
    "opus-challenge",
    "independent-opinion",
    "sol-opus-fuse",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffortLevel {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl EffortLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

impl fmt::Display for EffortLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EffortLevel {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "xhigh" => Ok(Self::Xhigh),
            "max" => Ok(Self::Max),
            _ => Err(BridgeError::new(
                "invalid_effort",
                format!("Unsupported effort level: {value}."),
                "Use auto, low, medium, high, xhigh, or max.",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffortInput {
    Auto,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl EffortInput {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

impl fmt::Display for EffortInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EffortInput {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "auto" => Ok(Self::Auto),
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "xhigh" => Ok(Self::Xhigh),
            "max" => Ok(Self::Max),
            _ => Err(BridgeError::new(
                "invalid_effort",
                format!("Unsupported effort input: {value}."),
                "Use auto, low, medium, high, xhigh, or max.",
            )),
        }
    }
}

impl From<EffortInput> for Option<EffortLevel> {
    fn from(value: EffortInput) -> Self {
        match value {
            EffortInput::Auto => None,
            EffortInput::Low => Some(EffortLevel::Low),
            EffortInput::Medium => Some(EffortLevel::Medium),
            EffortInput::High => Some(EffortLevel::High),
            EffortInput::Xhigh => Some(EffortLevel::Xhigh),
            EffortInput::Max => Some(EffortLevel::Max),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClaudeWorkflow {
    #[default]
    None,
    CodeReview,
    SecurityReview,
    Simplify,
    Verify,
    Dataviz,
    DeepResearch,
}

impl ClaudeWorkflow {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::CodeReview => "code-review",
            Self::SecurityReview => "security-review",
            Self::Simplify => "simplify",
            Self::Verify => "verify",
            Self::Dataviz => "dataviz",
            Self::DeepResearch => "deep-research",
        }
    }
}

impl fmt::Display for ClaudeWorkflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ClaudeWorkflow {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "none" => Ok(Self::None),
            "code-review" => Ok(Self::CodeReview),
            "security-review" => Ok(Self::SecurityReview),
            "simplify" => Ok(Self::Simplify),
            "verify" => Ok(Self::Verify),
            "dataviz" => Ok(Self::Dataviz),
            "deep-research" => Ok(Self::DeepResearch),
            _ => Err(BridgeError::new(
                "invalid_workflow",
                format!("Unsupported Claude workflow: {value}."),
                "Use one of the allowlisted Claude workflows.",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FanoutMode {
    #[default]
    None,
    Small,
}

impl FanoutMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Small => "small",
        }
    }
}

impl fmt::Display for FanoutMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FanoutMode {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "none" => Ok(Self::None),
            "small" => Ok(Self::Small),
            _ => Err(BridgeError::new(
                "invalid_fanout",
                format!("Unsupported fanout mode: {value}."),
                "Use none or small.",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FilesystemAccess {
    None,
    ReadOnly,
    IsolatedWorktree,
}

impl FilesystemAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::ReadOnly => "read-only",
            Self::IsolatedWorktree => "isolated-worktree",
        }
    }
}

impl fmt::Display for FilesystemAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FilesystemAccess {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "none" => Ok(Self::None),
            "read-only" => Ok(Self::ReadOnly),
            "isolated-worktree" => Ok(Self::IsolatedWorktree),
            _ => Err(BridgeError::new(
                "invalid_filesystem_access",
                format!("Unsupported filesystem access: {value}."),
                "Use none, read-only, or isolated-worktree.",
            )),
        }
    }
}

/// A bound tool policy for prepared execution (`scalens.workplace.v1`).
///
/// Absent means the historical tool policy. `edit_only_v1` offers native
/// Read/Glob/Grep and, only for nonempty prepared writes, Edit/Write.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ExecutionPolicy {
    #[serde(rename = "edit_only_v1")]
    EditOnlyV1,
}

impl ExecutionPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EditOnlyV1 => "edit_only_v1",
        }
    }
}

impl fmt::Display for ExecutionPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExecutionPolicy {
    type Err = BridgeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "edit_only_v1" => Ok(Self::EditOnlyV1),
            _ => Err(BridgeError::new(
                "invalid_execution_policy",
                format!("Unsupported execution policy: {value}."),
                "Use edit_only_v1 or omit execution_policy for the historical policy.",
            )),
        }
    }
}

/// Native tools a workplace may require, in the order they are offered.
pub const WORKPLACE_TOOLS: &[&str] = &["Read", "Glob", "Grep", "Edit", "Write"];
const MAX_REQUIRED_FILES: usize = 64;
const MAX_REQUIRED_TOOLS: usize = 5;
const MAX_CARGO_MANIFESTS: usize = 8;
const MAX_PROTECTED_READ_PATHS: usize = 64;
const MAX_WORKPLACE_PATH_BYTES: usize = 400;
const WORKPLACE_FIELDS: &[&str] = &[
    "schema_version",
    "working_directory",
    "required_files",
    "required_tools",
    "cargo_manifests",
    "protected_read_paths",
    "check_owner",
];

/// The declared mechanical workplace of one prepared delegation.
///
/// Parsing is pure: it proves the specification is well formed and free of
/// contradictions. Whether the actual snapshot satisfies it is decided by
/// `opus::workplace` before each model call. Checks are always Root's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkplaceSpec {
    /// Repository-relative, `.` for the snapshot root.
    pub working_directory: String,
    pub required_files: Vec<String>,
    pub required_tools: Vec<String>,
    pub cargo_manifests: Vec<String>,
    pub protected_read_paths: Vec<String>,
}

impl WorkplaceSpec {
    /// Strictly parse `execution_binding.workplace`.
    ///
    /// A required file, write grant or bound skill that overlaps a protected
    /// read path is contradictory: the worker could not read or write it.
    pub fn parse(
        value: &Value,
        writable_paths: &[String],
        skill_paths: &[String],
    ) -> Result<Self, String> {
        let map = value.as_object().ok_or("must be an object")?;
        let actual = map.keys().map(String::as_str).collect::<BTreeSet<_>>();
        if actual != WORKPLACE_FIELDS.iter().copied().collect::<BTreeSet<_>>() {
            return Err(format!(
                "must have exactly the fields {}",
                WORKPLACE_FIELDS.join(", ")
            ));
        }
        if map["schema_version"].as_u64() != Some(1) {
            return Err("schema_version must be the integer 1".to_owned());
        }
        if map["check_owner"].as_str() != Some("root") {
            return Err("check_owner must be root".to_owned());
        }
        let working_directory = map["working_directory"]
            .as_str()
            .filter(|path| *path == "." || literal_relative_path(path))
            .ok_or("working_directory must be . or a literal relative path")?
            .to_owned();
        let required_files =
            path_list(&map["required_files"], "required_files", MAX_REQUIRED_FILES)?;
        let required_tools =
            unique_strings(&map["required_tools"], "required_tools", MAX_REQUIRED_TOOLS)?;
        if let Some(tool) = required_tools
            .iter()
            .find(|tool| !WORKPLACE_TOOLS.contains(&tool.as_str()))
        {
            return Err(format!(
                "required_tools has an unsupported tool {tool}; use {}",
                WORKPLACE_TOOLS.join(", ")
            ));
        }
        let cargo_manifests = path_list(
            &map["cargo_manifests"],
            "cargo_manifests",
            MAX_CARGO_MANIFESTS,
        )?;
        if let Some(manifest) = cargo_manifests.iter().find(|manifest| {
            Path::new(manifest)
                .file_name()
                .and_then(|name| name.to_str())
                != Some("Cargo.toml")
        }) {
            return Err(format!(
                "cargo_manifests entry {manifest} is not a Cargo.toml path"
            ));
        }
        let protected_read_paths = path_list(
            &map["protected_read_paths"],
            "protected_read_paths",
            MAX_PROTECTED_READ_PATHS,
        )?;
        for (label, paths) in [
            ("required file", required_files.as_slice()),
            ("write grant", writable_paths),
            ("bound skill", skill_paths),
        ] {
            for path in paths {
                if let Some(protected) = protected_read_paths
                    .iter()
                    .find(|protected| paths_overlap(path, protected))
                {
                    return Err(format!(
                        "{label} {path} overlaps protected read path {protected}"
                    ));
                }
            }
        }
        Ok(Self {
            working_directory,
            required_files,
            required_tools,
            cargo_manifests,
            protected_read_paths,
        })
    }

    /// The exact bound specification, for evidence.
    pub fn to_json(&self) -> Value {
        json!({
            "schema_version": 1,
            "working_directory": self.working_directory,
            "required_files": self.required_files,
            "required_tools": self.required_tools,
            "cargo_manifests": self.cargo_manifests,
            "protected_read_paths": self.protected_read_paths,
            "check_owner": "root",
        })
    }
}

/// A literal repository-relative path: no traversal, absolute root, empty or
/// `.` segment, control character or permission-pattern metacharacter.
pub fn literal_relative_path(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_WORKPLACE_PATH_BYTES
        && !value
            .chars()
            .any(|c| c.is_control() || "*?[]{}()\\!".contains(c))
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Component-aware containment in either direction.
fn paths_overlap(left: &str, right: &str) -> bool {
    Path::new(left).starts_with(right) || Path::new(right).starts_with(left)
}

fn unique_strings(value: &Value, name: &str, max: usize) -> Result<Vec<String>, String> {
    let items = value
        .as_array()
        .filter(|items| items.len() <= max)
        .ok_or_else(|| format!("{name} must be a list of at most {max} entries"))?;
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        let item = item
            .as_str()
            .ok_or_else(|| format!("{name} entries must be strings"))?;
        if result.iter().any(|existing| existing == item) {
            return Err(format!("{name} has a duplicate entry {item}"));
        }
        result.push(item.to_owned());
    }
    Ok(result)
}

fn path_list(value: &Value, name: &str, max: usize) -> Result<Vec<String>, String> {
    let paths = unique_strings(value, name, max)?;
    if let Some(path) = paths.iter().find(|path| !literal_relative_path(path)) {
        return Err(format!(
            "{name} entry {path} is not a literal relative path"
        ));
    }
    Ok(paths)
}

/// edit_only_v1 offers no execution, fanout or web tool, so a request that
/// needs one is refused instead of silently losing a selected capability.
pub fn admit_execution_policy(
    policy: ExecutionPolicy,
    workflow: ClaudeWorkflow,
    fanout: FanoutMode,
    web_enabled: bool,
) -> Result<(), BridgeError> {
    match policy {
        ExecutionPolicy::EditOnlyV1
            if workflow != ClaudeWorkflow::None || fanout != FanoutMode::None || web_enabled =>
        {
            Err(BridgeError::with_detail_values(
                "execution_policy_incompatible",
                "edit_only_v1 offers no workflow, fanout or web tool.",
                "Send claude_workflow=none without fanout or public-web tags, or prepare the packet without edit_only_v1.",
                [
                    ("execution_policy", json!(policy.as_str())),
                    ("claude_workflow", json!(workflow.as_str())),
                    ("fanout", json!(fanout.as_str())),
                    ("web_enabled", json!(web_enabled)),
                ],
            ))
        }
        ExecutionPolicy::EditOnlyV1 => Ok(()),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffortContext {
    pub task: String,
    pub context: Option<String>,
    pub acceptance_criteria: Vec<String>,
    pub task_tags: Vec<String>,
    pub workflow: ClaudeWorkflow,
    pub fanout: FanoutMode,
    pub is_revision: bool,
    pub previous_effort: Option<EffortLevel>,
    pub profile_sample_size: usize,
    pub profile_recommendation: Option<String>,
}

fn normalize_task_tag(tag: &str) -> String {
    tag.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(80)
        .collect()
}

/// Normalize free-form tags exactly once at the policy boundary.
pub fn normalized_task_tags(tags: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for tag in tags {
        let tag = normalize_task_tag(tag);
        if !tag.is_empty() && !result.iter().any(|existing| existing == &tag) {
            result.push(tag);
        }
        if result.len() == 12 {
            break;
        }
    }
    result
}

fn selected_pass(tags: &[String]) -> Option<&str> {
    tags.iter()
        .map(String::as_str)
        .find(|tag| OPUS_PASS_TAGS.contains(tag))
}

/// Resolve collaboration tags while keeping the epistemic boundary stable
/// when a Claude session is resumed.
pub fn resolve_collaboration_tags(
    requested_tags: &[String],
    previous_tags: &[String],
) -> Result<Vec<String>, BridgeError> {
    let requested = normalized_task_tags(requested_tags);
    let previous = normalized_task_tags(previous_tags);
    let requested_passes = requested
        .iter()
        .filter(|tag| OPUS_PASS_TAGS.contains(&tag.as_str()))
        .collect::<Vec<_>>();
    if requested_passes.len() > 1 {
        return Err(BridgeError::new(
            "collaboration_tag_conflict",
            "An Opus delegation cannot use multiple pass types at once.",
            "Choose exactly one of opus-produce, opus-challenge, or independent-opinion.",
        ));
    }

    let previous_pass = selected_pass(&previous);
    let requested_pass = selected_pass(&requested);
    if let (Some(previous_pass), Some(requested_pass)) = (previous_pass, requested_pass)
        && previous_pass != requested_pass
    {
        return Err(BridgeError::new(
            "session_collaboration_mismatch",
            format!(
                "A resumed session cannot change its Opus pass from {previous_pass} to {requested_pass}."
            ),
            "Resume with the original pass tag or start a fresh session for a different information boundary.",
        ));
    }

    let mut resolved = Vec::new();
    for tag in previous
        .iter()
        .filter(|tag| COLLABORATION_CONTROL_TAGS.contains(&tag.as_str()))
        .chain(requested.iter())
    {
        if !resolved.iter().any(|existing| existing == tag) {
            resolved.push(tag.clone());
        }
        if resolved.len() == 12 {
            break;
        }
    }
    let resolved_passes = resolved
        .iter()
        .filter(|tag| OPUS_PASS_TAGS.contains(&tag.as_str()))
        .count();
    if resolved_passes > 1 {
        return Err(BridgeError::new(
            "session_collaboration_mismatch",
            "A resumed session cannot combine different Opus pass types.",
            "Keep the original pass tag or start a fresh session.",
        ));
    }
    if resolved.iter().any(|tag| tag == "sol-opus-fuse")
        && !resolved.iter().any(|tag| tag == "independent-opinion")
    {
        return Err(BridgeError::new(
            "collaboration_tag_conflict",
            "sol-opus-fuse requires an epistemically independent Opus pass.",
            "Add independent-opinion and withhold Root's candidate, or remove sol-opus-fuse.",
        ));
    }
    Ok(resolved)
}

const ADAPTIVE_EXECUTION_TAGS: &[&str] = &[
    "public-web",
    "web-research",
    "external-sources",
    "current-sources",
    "independent-sources",
    "gate-first",
    "isolated-worktree",
];

/// Remove generic routing/control tags before looking up behavioural evidence.
pub fn adaptive_evidence_tags(tags: &[String]) -> Vec<String> {
    let normalized = normalized_task_tags(tags);
    let domain = normalized
        .iter()
        .filter(|tag| {
            !COLLABORATION_CONTROL_TAGS.contains(&tag.as_str())
                && !ADAPTIVE_EXECUTION_TAGS.contains(&tag.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    if domain.is_empty() {
        normalized
    } else {
        domain
    }
}

fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn mechanical_hint() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"(?i)(?:\b(?:format|formatting|typo|proofread|extract|extraction|rename|mechanical|whitespace)\b|опечат|формат|извлеч|механическ)")
            .expect("mechanical hint regex is valid")
    })
}

fn routine_hint() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"(?i)(?:\b(?:short|brief|bounded|rewrite|summary|outline)\b|перепиш|кратк|резюме|структур)")
            .expect("routine hint regex is valid")
    })
}

fn complex_hint() -> &'static Regex {
    static VALUE: OnceLock<Regex> = OnceLock::new();
    VALUE.get_or_init(|| {
        Regex::new(r"(?i)(?:\b(?:architecture|security|critical|high[- ]stakes|migration|root cause|adversarial|design system|complex|long synthesis)\b|архитект|безопасност|критич|миграц|первопричин|сложн|длинн.*синтез)")
            .expect("complex hint regex is valid")
    })
}

fn public_web_tag(tag: &str) -> bool {
    matches!(
        tag,
        "public-web"
            | "web-research"
            | "external-sources"
            | "current-sources"
            | "independent-sources"
    )
}

fn raise_effort(level: EffortLevel) -> EffortLevel {
    match level {
        EffortLevel::Low => EffortLevel::Medium,
        EffortLevel::Medium => EffortLevel::High,
        EffortLevel::High => EffortLevel::Xhigh,
        level => level,
    }
}

/// Refuse an effort the Opus bridge must never dispatch.
pub fn validate_effort_input(requested: EffortInput) -> Result<(), BridgeError> {
    if requested == EffortInput::Low {
        return Err(BridgeError::new(
            "effort_not_allowed",
            "Low effort is not allowed for the Opus bridge.",
            "Use medium for light tasks, or choose auto to let the bridge select effort.",
        ));
    }
    Ok(())
}

/// Resolve an explicit effort exactly; `auto` uses task signals and learned advice.
pub fn resolve_effort(
    requested: EffortInput,
    context: &EffortContext,
) -> Result<EffortLevel, BridgeError> {
    validate_effort_input(requested)?;
    if let Some(explicit) = Option::<EffortLevel>::from(requested) {
        return Ok(explicit);
    }
    let combined = [
        context.task.as_str(),
        &context.task_tags.join(" "),
        &context.acceptance_criteria.join(" "),
    ]
    .join("\n");
    let source_size = context.context.as_deref().map(utf16_len).unwrap_or(0);
    let criterion_count = context.acceptance_criteria.len();
    let task_size = utf16_len(&context.task);

    let mut selected = EffortLevel::High;
    let is_mechanical = mechanical_hint().is_match(&combined)
        && task_size <= 400
        && source_size <= 2_000
        && criterion_count <= 3
        && context.workflow == ClaudeWorkflow::None
        && context.fanout == FanoutMode::None;
    let is_routine = routine_hint().is_match(&combined)
        && task_size <= 2_000
        && source_size <= 12_000
        && criterion_count <= 6
        && context.workflow == ClaudeWorkflow::None
        && context.fanout == FanoutMode::None;

    if is_mechanical || is_routine {
        selected = EffortLevel::Medium;
    }

    let complex_workflow = matches!(
        context.workflow,
        ClaudeWorkflow::CodeReview
            | ClaudeWorkflow::SecurityReview
            | ClaudeWorkflow::Simplify
            | ClaudeWorkflow::DeepResearch
    );
    if complex_workflow
        || context.fanout == FanoutMode::Small
        || complex_hint().is_match(&combined)
        || source_size > 40_000
        || criterion_count > 10
    {
        selected = EffortLevel::Xhigh;
    }

    if context.profile_sample_size >= 3
        && context.profile_recommendation.as_deref()
            == Some("prefer_sol_unless_independent_view_is_valuable")
    {
        // Session continuation and learned recommendations cannot authorize max.
        selected = raise_effort(selected);
    }

    Ok(selected)
}

pub fn workflow_needs_project(workflow: ClaudeWorkflow) -> bool {
    matches!(
        workflow,
        ClaudeWorkflow::CodeReview
            | ClaudeWorkflow::SecurityReview
            | ClaudeWorkflow::Simplify
            | ClaudeWorkflow::Verify
    )
}

pub fn workflow_may_write(workflow: ClaudeWorkflow, apply_workflow_fixes: bool) -> bool {
    matches!(workflow, ClaudeWorkflow::Simplify | ClaudeWorkflow::Verify)
        || (workflow == ClaudeWorkflow::CodeReview && apply_workflow_fixes)
}

pub fn workflow_needs_web(workflow: ClaudeWorkflow) -> bool {
    workflow == ClaudeWorkflow::DeepResearch
}

pub fn workflow_needs_fanout(workflow: ClaudeWorkflow) -> bool {
    matches!(
        workflow,
        ClaudeWorkflow::CodeReview | ClaudeWorkflow::DeepResearch
    )
}

pub fn resolve_fanout(requested: FanoutMode, workflow: ClaudeWorkflow) -> FanoutMode {
    if workflow_needs_fanout(workflow) {
        FanoutMode::Small
    } else {
        requested
    }
}

pub fn should_enable_web(workflow: ClaudeWorkflow, task_tags: &[String]) -> bool {
    workflow_needs_web(workflow)
        || normalized_task_tags(task_tags)
            .iter()
            .any(|tag| public_web_tag(tag))
}

pub fn is_heavy_execution(workflow: ClaudeWorkflow, fanout: FanoutMode) -> bool {
    fanout == FanoutMode::Small || workflow_needs_fanout(workflow)
}

pub fn command_for_workflow(
    workflow: ClaudeWorkflow,
    apply_workflow_fixes: bool,
) -> Option<String> {
    match workflow {
        ClaudeWorkflow::None => None,
        ClaudeWorkflow::CodeReview => Some(if apply_workflow_fixes {
            "/code-review --fix".to_owned()
        } else {
            "/code-review".to_owned()
        }),
        ClaudeWorkflow::SecurityReview => Some("/security-review".to_owned()),
        ClaudeWorkflow::Simplify => Some("/simplify".to_owned()),
        ClaudeWorkflow::Verify => Some("/verify".to_owned()),
        ClaudeWorkflow::Dataviz => Some("/dataviz".to_owned()),
        ClaudeWorkflow::DeepResearch => Some("/deep-research".to_owned()),
    }
}

pub fn prompt_for_workflow(
    prompt: &str,
    workflow: ClaudeWorkflow,
    apply_workflow_fixes: bool,
) -> String {
    match command_for_workflow(workflow, apply_workflow_fixes) {
        Some(command) => format!("{command}\n\n{prompt}"),
        None => prompt.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> EffortContext {
        EffortContext {
            task: "Подготовь ответ.".into(),
            ..EffortContext::default()
        }
    }

    #[test]
    fn collaboration_tags_are_exclusive_and_stable() {
        let tags = vec![
            "Russian Writing".into(),
            "Opus Produce".into(),
            "opus-produce".into(),
        ];
        assert_eq!(
            resolve_collaboration_tags(&tags, &[]).unwrap(),
            vec!["russian-writing", "opus-produce"]
        );
        let conflicting = vec!["opus-challenge".into(), "independent-opinion".into()];
        assert_eq!(
            resolve_collaboration_tags(&conflicting, &[])
                .unwrap_err()
                .code,
            "collaboration_tag_conflict"
        );
        assert_eq!(
            resolve_collaboration_tags(&["sol-opus-fuse".into()], &[])
                .unwrap_err()
                .code,
            "collaboration_tag_conflict"
        );
        let resumed = resolve_collaboration_tags(
            &["skill-design".into()],
            &["independent-opinion".into(), "sol-opus-fuse".into()],
        )
        .unwrap();
        assert_eq!(
            resumed,
            vec!["independent-opinion", "sol-opus-fuse", "skill-design"]
        );
    }

    #[test]
    fn effort_is_quality_first() {
        let mut context = base();
        context.task = "Исправь одну опечатку.".into();
        assert_eq!(
            resolve_effort(EffortInput::Auto, &context).unwrap(),
            EffortLevel::Medium
        );

        context.task = "Кратко перепиши ограниченный абзац.".into();
        context.context = Some("Исходный абзац.".into());
        assert_eq!(
            resolve_effort(EffortInput::Auto, &context).unwrap(),
            EffortLevel::Medium
        );

        context.task = "Подготовь ответ.".into();
        context.context = None;
        assert_eq!(
            resolve_effort(EffortInput::Auto, &context).unwrap(),
            EffortLevel::High
        );

        context.task = "Спроектируй критичную архитектуру миграции.".into();
        assert_eq!(
            resolve_effort(EffortInput::Low, &context).unwrap_err().code,
            "effort_not_allowed"
        );

        context.task = "Проведи архитектурный review.".into();
        context.workflow = ClaudeWorkflow::CodeReview;
        assert_eq!(
            resolve_effort(EffortInput::Auto, &context).unwrap(),
            EffortLevel::Xhigh
        );

        context.task = "Исправь сложный архитектурный вывод после неудачи.".into();
        context.is_revision = true;
        context.previous_effort = Some(EffortLevel::Xhigh);
        assert_eq!(
            resolve_effort(EffortInput::Auto, &context).unwrap(),
            EffortLevel::Xhigh
        );
        assert_eq!(
            resolve_effort(EffortInput::Max, &context).unwrap(),
            EffortLevel::Max
        );
    }

    #[test]
    fn workflow_rules_and_prompt_match_legacy_bridge() {
        assert_eq!(
            resolve_fanout(FanoutMode::None, ClaudeWorkflow::DeepResearch),
            FanoutMode::Small
        );
        assert!(should_enable_web(
            ClaudeWorkflow::None,
            &["Public Web".into()]
        ));
        assert!(workflow_may_write(ClaudeWorkflow::Verify, false));
        assert!(!workflow_may_write(ClaudeWorkflow::CodeReview, false));
        assert_eq!(
            prompt_for_workflow("do it", ClaudeWorkflow::CodeReview, true),
            "/code-review --fix\n\ndo it"
        );
    }
}

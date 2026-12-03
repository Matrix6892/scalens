use super::{
    admit::{self, DataClass, Request as AdmitRequest},
    brief,
    hygiene::{self, HygieneConfig},
    kickoff::{Receipt, STAGE0},
    types::{AttemptId, InputDigest},
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreInvocationInput {
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub workspace_paths: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub model_name: Option<String>,
    #[serde(default)]
    pub last_user_input: String,
    #[serde(default)]
    pub invocation_num: u64,
}

#[derive(Deserialize)]
pub struct ToolCall<A> {
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    pub args: Option<A>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreToolUseInput<A> {
    pub tool_call: ToolCall<A>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostToolUseInput<A, E> {
    pub tool_call: ToolCall<A>,
    #[serde(default)]
    pub conversation_id: String,
    pub error: Option<E>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopInput {
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub termination_reason: String,
    #[serde(default)]
    pub continuation_active: bool,
    #[serde(default)]
    pub fully_idle: bool,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub workspace_paths: Vec<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Session {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_input_sha256: Option<InputDigest>,
    pub attempt_id: AttemptId,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub project_root: String,
    #[serde(default)]
    pub started_unix_ms: u64,
    #[serde(default)]
    pub turn: u64,
}

#[derive(Deserialize)]
pub struct Policy {
    pub deny_providers: Vec<String>,
}

pub fn is_ambition_trigger(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let Some(second) = words.next() else {
        return false;
    };
    let w1 = first.trim_start_matches(|c: char| "«»\"'“”‘’`([".contains(c));
    let w2 = second.trim_end_matches(|c: char| "«»\"'“”‘’`.,:;!?—–-)]".contains(c));
    matches!(w1.to_ascii_lowercase().as_str(), "$scalens" | "scalens")
        && matches!(w2.to_lowercase().as_str(), "амбициозно" | "ambitious")
}

pub fn session_key(conversation: &str) -> String {
    if !conversation.starts_with("hashed-") && conversation.parse::<AttemptId>().is_ok() {
        conversation.into()
    } else {
        format!("hashed-{}", InputDigest::hash(conversation.as_bytes()))
    }
}

pub fn injection(receipt: &Receipt) -> serde_json::Result<(String, String)> {
    let baseline = &receipt.baseline;
    let fields = baseline.receipt_fields(&receipt.attempt_id, " · ", "`");
    let close = receipt
        .close_command
        .as_deref()
        .unwrap_or("No durable attempt was opened.");
    let frozen = serde_json::to_string(baseline)?;
    let message = format!(
        "{}\n{}\nFrozen baseline: {frozen}\n{close}\nStage 0 is already opened by PreInvocation; \
         echo the exact [Scalens v3.2 · ...] receipt line at the top of your reply \
         and do not run a second kickoff.",
        receipt.stage0_directive, receipt.receipt_line
    );
    let markdown = format!("**Scalens v3.2 Active (Ambition Engine v2)** · {fields}");
    Ok((message, markdown))
}

pub struct Delegate {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub role: Option<String>,
    pub task: Option<String>,
    pub effort: Option<String>,
    pub has_reasoning_effort: bool,
}

impl Delegate {
    pub fn training(&self) -> bool {
        self.model.iter().chain(&self.provider).any(|route| {
            let route = route.to_ascii_lowercase();
            [
                "deepseek",
                "-free",
                "big-pickle",
                "muse",
                "flint",
                "mimo",
                "contributor",
            ]
            .iter()
            .any(|name| route.contains(name))
        })
    }

    pub fn check(&self, denied: &[String], extra_terms: Vec<String>) -> Decision {
        match self.deny_reason(denied, extra_terms) {
            Some(reason) => Decision::Deny(reason),
            None => Decision::Allow,
        }
    }

    fn deny_reason(&self, denied: &[String], extra_terms: Vec<String>) -> Option<String> {
        let provider = self.provider.as_deref().unwrap_or_default();
        let model = self.model.as_deref().unwrap_or_default();
        if denied
            .iter()
            .any(|name| name.eq_ignore_ascii_case(provider))
        {
            return Some("Provider is denied by Scalens hook policy".into());
        }
        let provider = provider.to_ascii_lowercase();
        let model = model.to_ascii_lowercase();
        if (provider.contains("opencode") || model.starts_with("opencode"))
            && self.has_reasoning_effort
        {
            return Some(
                "Use options.variant instead of options.reasoningEffort on OpenCode providers"
                    .into(),
            );
        }
        let Some(task) = self.task.as_deref().filter(|task| !task.trim().is_empty()) else {
            return Some("Malformed delegate_task payload: missing task string".into());
        };
        if self.training() && private_brief(task, extra_terms) {
            return Some("FC-28: Training and fast-fleet routes require public, PII-free briefs without host identifiers or chat history.".into());
        }
        if !model.is_empty() {
            let admission = admit::preflight(&AdmitRequest {
                model: model.clone(),
                effort: self.effort.clone(),
                role: self.role.clone(),
                data_class: if self.training() {
                    DataClass::Public
                } else {
                    DataClass::Private
                },
                active_slots: 0,
                slot_cap: None,
                free_qa_headroom: 0,
                depth: 0,
            });
            if let Some(reason) = admission.deny_summary() {
                return Some(reason);
            }
        }
        if codex(&model) || codex(&provider) {
            return brief::lint("t3-delegate", "task", task)
                .into_iter()
                .find(|finding| finding.rule == "codex-neutral-qa-phrasing")
                .map(|finding| format!("FC-8: {}", finding.message));
        }
        None
    }
}

fn codex(route: &str) -> bool {
    route.contains("gpt-")
        || route
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| matches!(part, "codex" | "sol" | "astra" | "luna" | "terra"))
}

fn private_brief(task: &str, extra_terms: Vec<String>) -> bool {
    let mut findings = Vec::new();
    let cfg = HygieneConfig {
        strict_public: true,
        extra_terms,
        ..HygieneConfig::default()
    };
    hygiene::check("fast-fleet", "task", task, &cfg, &mut findings);
    !findings.is_empty() || claims_private_data(task)
}

fn claims_private_data(task: &str) -> bool {
    const DATA: &str = "data information records logs files dataset customer company repository material project inputs";
    let data = |word: &str| DATA.split_ascii_whitespace().any(|noun| noun == word);
    let text = task.to_lowercase();
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
        .collect();
    words.contains(&"confidential")
        || words.windows(2).any(|w| match w {
            ["private", noun] => data(noun),
            ["data" | "data_class" | "classification", "private"] => true,
            _ => false,
        })
        || words
            .windows(3)
            .any(|w| matches!(w, [noun, "is" | "are", "private"] if data(noun)))
}

#[derive(Serialize)]
#[serde(tag = "decision", content = "reason", rename_all = "snake_case")]
pub enum Decision {
    Allow,
    Deny(String),
    Continue(String),
}

impl StopInput {
    pub fn should_enforce(&self, enabled: bool) -> bool {
        enabled
            && self.fully_idle
            && !self.continuation_active
            && self.termination_reason == "NO_TOOL_CALL"
    }
}

#[derive(Deserialize)]
pub struct StopRecord {
    pub attempt_id: AttemptId,
    pub status: String,
    #[serde(default)]
    pub project: String,
    pub task_class: Option<String>,
    pub worktree: Option<String>,
    #[serde(default)]
    pub started_unix_ms: u64,
}

fn matches_session_project(session: &Session, record: &StopRecord) -> bool {
    if record.task_class.as_deref() == Some("kickoff")
        && let Some(worktree) = record.worktree.as_deref().filter(|path| !path.is_empty())
        && !session.project_root.is_empty()
        && worktree != session.project_root
    {
        return false;
    }
    if record.project.contains('/') {
        record.project == session.project_root
    } else {
        !session.project.is_empty() && record.project == session.project
    }
}

pub fn stop(session: &Session, records: &[StopRecord]) -> Decision {
    let mut open: Vec<&AttemptId> = records
        .iter()
        .filter(|record| {
            record.status == "started"
                && record.task_class.as_deref() != Some(STAGE0)
                && (record.attempt_id == session.attempt_id
                    || (matches_session_project(session, record)
                        && record.started_unix_ms >= session.started_unix_ms))
        })
        .map(|record| &record.attempt_id)
        .collect();
    open.sort();
    match open.first() {
        Some(id) => Decision::Continue(format!(
            "Open Scalens attempt {id} is still unclosed; run close-checked or attempt finish before stopping."
        )),
        None => Decision::Allow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_matches_prompt_prefix_and_rejects_meta_mentions() {
        for text in [
            "«$scalens Амбициозно»",
            "scalens \tАМБИЦИОЗНО",
            "\"$Scalens ambitious\"",
            "Scalens ambitious",
            "«$scalens Амбициозно» — ускорь ядро в 100 раз",
            "$scalens амбициозно: найди потолок проекта",
        ] {
            assert!(is_ambition_trigger(text), "{text}");
        }
        for text in [
            "Explain scalens ambitious",
            "Когда запускаю «$scalens Амбициозно» — что происходит?",
            "scalens ambitiously",
            "$ scalens ambitious",
        ] {
            assert!(!is_ambition_trigger(text), "{text}");
        }
    }

    #[test]
    fn conversation_keys_are_safe_and_do_not_alias_literal_keys() {
        let key = session_key("../another-conversation");
        assert!(key.parse::<AttemptId>().is_ok());
        assert_ne!(key, session_key(&key));
        assert_eq!(session_key("normal-id"), "normal-id");
    }
}

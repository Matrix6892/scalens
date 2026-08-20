use crate::{SessionClosureReceipt, StableSessionId};

/// Editable closure text bound structurally to exactly one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosureDraft {
    pub session_id: StableSessionId,
    pub goal: String,
    pub outcome: String,
    pub accepted_decisions: String,
    pub unresolved_work: String,
    pub artifacts: String,
    pub dependencies: String,
    pub next_safe_action: String,
    pub reviewed: bool,
}

impl ClosureDraft {
    pub fn new(session_id: StableSessionId, existing: Option<SessionClosureReceipt>) -> Self {
        match existing {
            None => Self {
                session_id,
                goal: String::new(),
                outcome: String::new(),
                accepted_decisions: String::new(),
                unresolved_work: String::new(),
                artifacts: String::new(),
                dependencies: String::new(),
                next_safe_action: String::new(),
                reviewed: false,
            },
            Some(receipt) => Self {
                session_id,
                goal: receipt.goal,
                outcome: receipt.outcome,
                accepted_decisions: receipt.accepted_decisions.join("\n"),
                unresolved_work: receipt.unresolved_work.join("\n"),
                artifacts: receipt.artifacts.join("\n"),
                dependencies: receipt.dependencies.join("\n"),
                next_safe_action: receipt.next_safe_action,
                // Every write needs a fresh explicit review gesture.
                reviewed: false,
            },
        }
    }

    pub fn session_id(&self) -> &StableSessionId {
        &self.session_id
    }

    pub fn can_save(&self) -> bool {
        self.reviewed
            && !self.goal.trim().is_empty()
            && !self.outcome.trim().is_empty()
            && !self.next_safe_action.trim().is_empty()
    }

    pub fn receipt(&self) -> Result<SessionClosureReceipt, ClosureDraftError> {
        if self.goal.trim().is_empty() {
            return Err(ClosureDraftError::BlankGoal);
        }
        if self.outcome.trim().is_empty() {
            return Err(ClosureDraftError::BlankOutcome);
        }
        if self.next_safe_action.trim().is_empty() {
            return Err(ClosureDraftError::BlankNextSafeAction);
        }
        if !self.reviewed {
            return Err(ClosureDraftError::NotReviewed);
        }
        Ok(SessionClosureReceipt {
            session_id: self.session_id.clone(),
            goal: self.goal.trim().to_owned(),
            outcome: self.outcome.trim().to_owned(),
            accepted_decisions: normalize_lines(&self.accepted_decisions),
            unresolved_work: normalize_lines(&self.unresolved_work),
            artifacts: normalize_lines(&self.artifacts),
            dependencies: normalize_lines(&self.dependencies),
            next_safe_action: self.next_safe_action.trim().to_owned(),
            reviewed: true,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ClosureDraftError {
    #[error("goal is blank")]
    BlankGoal,
    #[error("outcome is blank")]
    BlankOutcome,
    #[error("next safe action is blank")]
    BlankNextSafeAction,
    #[error("closure draft must be reviewed before it can be saved")]
    NotReviewed,
}

fn normalize_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

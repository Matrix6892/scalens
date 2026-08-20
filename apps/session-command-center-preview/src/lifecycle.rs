use crate::ExecutionState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestedAction {
    RegistryArchive,
    ForgetFromRegistry,
    MoveToSystemTrash,
    ProviderDelete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionBlocker {
    UnknownState,
    LiveSession,
    MissingClosure,
    SoleKnowledgeOwner,
    HasDescendants,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionActionPreview {
    pub action: RequestedAction,
    pub allowed: bool,
    pub affected_descendants: Vec<String>,
    pub blockers: Vec<ActionBlocker>,
    pub preserved_data: Vec<String>,
    pub expected_residuals: Vec<String>,
}

impl SessionActionPreview {
    pub fn evaluate(
        action: RequestedAction,
        state: ExecutionState,
        has_reviewed_closure: bool,
        sole_knowledge_owner: bool,
        affected_descendants: Vec<String>,
    ) -> Self {
        if action == RequestedAction::RegistryArchive {
            return Self {
                action,
                allowed: true,
                affected_descendants,
                blockers: Vec::new(),
                preserved_data: vec!["provider session".into(), "raw snapshot".into()],
                expected_residuals: vec!["hidden from active registry view".into()],
            };
        }

        let mut blockers = Vec::new();
        if state == ExecutionState::Unknown {
            blockers.push(ActionBlocker::UnknownState);
        }
        if state == ExecutionState::Running {
            blockers.push(ActionBlocker::LiveSession);
        }
        if !has_reviewed_closure {
            blockers.push(ActionBlocker::MissingClosure);
        }
        if sole_knowledge_owner {
            blockers.push(ActionBlocker::SoleKnowledgeOwner);
        }
        if !affected_descendants.is_empty() {
            blockers.push(ActionBlocker::HasDescendants);
        }
        Self {
            action,
            allowed: blockers.is_empty(),
            affected_descendants,
            blockers,
            preserved_data: vec!["immutable raw snapshot".into()],
            expected_residuals: vec!["provider effects disabled in Preview".into()],
        }
    }
}

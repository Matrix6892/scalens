use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui;

use crate::{
    ClosureDraft, ExecutionState, REFRESH_SOURCES_LABEL, RawHistoryHandle, Registry,
    SessionClosureReceipt, SessionRecord, SnapshotStore, SourceRefresher, StableSessionId,
};

pub fn filter_sessions<'a>(records: &'a [SessionRecord], query: &str) -> Vec<&'a SessionRecord> {
    let query = query.trim().to_lowercase();
    records
        .iter()
        .filter(|record| {
            query.is_empty()
                || record.locator.provider().to_lowercase().contains(&query)
                || record.locator.native_id().to_lowercase().contains(&query)
                || record.project.namespace().to_lowercase().contains(&query)
                || record
                    .project
                    .canonical_root()
                    .to_lowercase()
                    .contains(&query)
                || record
                    .title
                    .as_deref()
                    .is_some_and(|value| value.to_lowercase().contains(&query))
                || record
                    .workstream
                    .as_deref()
                    .is_some_and(|value| value.to_lowercase().contains(&query))
                || state_label(record.execution).contains(&query)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenSourceAction {
    pub program: &'static str,
    pub args: Vec<String>,
}

impl OpenSourceAction {
    pub fn reveal(path: &Path) -> Self {
        Self {
            program: "open",
            args: vec!["-R".into(), path.to_string_lossy().into_owned()],
        }
    }

    pub fn execute(&self) -> std::io::Result<()> {
        Command::new(self.program).args(&self.args).spawn()?;
        Ok(())
    }
}

pub struct CommandCenterApp {
    records: Vec<SessionRecord>,
    registry: Option<Registry>,
    snapshots: Option<SnapshotStore>,
    sources: Option<SourceRefresher>,
    query: String,
    selected: Option<usize>,
    closure_draft: Option<ClosureDraft>,
    reviewed_closure: Option<SessionClosureReceipt>,
    unreadable_closure: Option<StableSessionId>,
    show_archived: bool,
    status: String,
}

impl CommandCenterApp {
    pub fn new(records: Vec<SessionRecord>) -> Self {
        Self {
            records,
            registry: None,
            snapshots: None,
            sources: None,
            query: String::new(),
            selected: None,
            closure_draft: None,
            reviewed_closure: None,
            unreadable_closure: None,
            show_archived: false,
            status: "Read-only Preview: provider changes are disabled".into(),
        }
    }

    pub fn with_storage(
        records: Vec<SessionRecord>,
        registry: Registry,
        snapshots: SnapshotStore,
    ) -> Self {
        Self {
            records,
            registry: Some(registry),
            snapshots: Some(snapshots),
            sources: None,
            query: String::new(),
            selected: None,
            closure_draft: None,
            reviewed_closure: None,
            unreadable_closure: None,
            show_archived: false,
            status: "Read-only Preview: only local registry archive/unarchive is enabled".into(),
        }
    }

    pub fn with_sources(
        records: Vec<SessionRecord>,
        registry: Registry,
        snapshots: SnapshotStore,
        sources: SourceRefresher,
    ) -> Self {
        Self {
            records,
            registry: Some(registry),
            snapshots: Some(snapshots),
            sources: Some(sources),
            query: String::new(),
            selected: None,
            closure_draft: None,
            reviewed_closure: None,
            unreadable_closure: None,
            show_archived: false,
            status: "Read-only Preview: only local registry archive/unarchive is enabled".into(),
        }
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    pub fn records(&self) -> &[SessionRecord] {
        &self.records
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn can_refresh(&self) -> bool {
        self.sources.is_some() && self.registry.is_some()
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn closure_draft(&self) -> Option<&ClosureDraft> {
        self.closure_draft.as_ref()
    }

    pub fn select_session(&mut self, index: usize) -> bool {
        let Some(target) = self.records.get(index) else {
            return false;
        };
        if let Some(draft) = &self.closure_draft
            && draft.session_id != target.stable_id
        {
            self.status = format!(
                "A closure draft is in progress for session {}; discard it before changing sessions",
                draft.session_id
            );
            return false;
        }
        let stable_id = target.stable_id.clone();
        self.selected = Some(index);
        self.unreadable_closure = None;
        self.reviewed_closure = match self.registry.as_ref() {
            Some(registry) => match registry.load_closure(&stable_id) {
                Ok(closure) => closure,
                Err(error) => {
                    self.unreadable_closure = Some(stable_id);
                    self.status = format!("Could not read stored closure: {error}");
                    None
                }
            },
            None => None,
        };
        true
    }

    pub fn begin_closure_draft(&mut self, session_id: &StableSessionId) -> bool {
        if self.closure_draft.is_some() || self.unreadable_closure.as_ref() == Some(session_id) {
            self.status = if self.unreadable_closure.as_ref() == Some(session_id) {
                "Closure editing blocked: stored reviewed memory is unreadable".into()
            } else {
                "A closure draft is already in progress".into()
            };
            return false;
        }
        if self
            .selected
            .and_then(|index| self.records.get(index))
            .is_none_or(|record| record.stable_id != *session_id)
        {
            self.status = "Closure editing blocked: select the matching session first".into();
            return false;
        }
        self.closure_draft = Some(ClosureDraft::new(
            session_id.clone(),
            self.reviewed_closure.clone(),
        ));
        self.status = "Closure draft started; review it before saving".into();
        true
    }

    pub fn discard_closure_draft(&mut self) -> bool {
        if self.closure_draft.take().is_none() {
            return false;
        }
        self.status = "Closure draft discarded; nothing was saved".into();
        true
    }

    pub fn save_closure_draft(&mut self) -> bool {
        let receipt = match self.closure_draft.as_ref().map(ClosureDraft::receipt) {
            Some(Ok(receipt)) => receipt,
            Some(Err(error)) => {
                self.status = format!("Closure not saved: {error}");
                return false;
            }
            None => return false,
        };
        let Some(registry) = self.registry.as_mut() else {
            return false;
        };
        match registry.save_closure(&receipt) {
            Ok(()) => {
                self.reviewed_closure = Some(receipt);
                self.closure_draft = None;
                self.status = "Saved reviewed closure; search now finds its decisions".into();
                true
            }
            Err(error) => {
                self.status = format!("Could not save closure: {error}");
                false
            }
        }
    }

    fn draw_closure(&mut self, ui: &mut egui::Ui, session_id: &StableSessionId) {
        ui.separator();
        if self.unreadable_closure.as_ref() == Some(session_id) {
            ui.colored_label(
                egui::Color32::YELLOW,
                "Stored reviewed closure is unreadable; editing is blocked to prevent overwrite.",
            );
            return;
        }
        if let Some(draft) = self.closure_draft.as_mut() {
            if draft.session_id() != session_id {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    format!(
                        "A closure draft belongs to session {}; return there or discard it.",
                        draft.session_id()
                    ),
                );
                if ui.button("Discard draft").clicked() {
                    self.discard_closure_draft();
                }
                return;
            }
            let mut save = false;
            let mut discard = false;
            ui.strong("Closure editor");
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.label("Goal");
                    ui.text_edit_singleline(&mut draft.goal);
                    ui.label("Outcome future work can rely on");
                    ui.text_edit_multiline(&mut draft.outcome);
                    ui.label("Decisions to keep (one per line)");
                    ui.text_edit_multiline(&mut draft.accepted_decisions);
                    ui.label("Still unfinished (one per line)");
                    ui.text_edit_multiline(&mut draft.unresolved_work);
                    ui.label("Useful files or links (one per line)");
                    ui.text_edit_multiline(&mut draft.artifacts);
                    ui.label("Depends on (one per line)");
                    ui.text_edit_multiline(&mut draft.dependencies);
                    ui.label("Next safe action");
                    ui.text_edit_singleline(&mut draft.next_safe_action);
                    ui.checkbox(&mut draft.reviewed, "I reviewed this closure");
                    save = ui
                        .add_enabled(draft.can_save(), egui::Button::new("Save reviewed closure"))
                        .clicked();
                    discard = ui.button("Discard draft").clicked();
                });
            if save {
                self.save_closure_draft();
            } else if discard {
                self.discard_closure_draft();
            }
            return;
        }
        if let Some(closure) = &self.reviewed_closure {
            ui.strong("Reviewed closure");
            ui.label(format!("Goal: {}", closure.goal));
            ui.label(format!(
                "Outcome future work can rely on: {}",
                closure.outcome
            ));
            ui.label(format!(
                "Decisions to keep: {}",
                closure.accepted_decisions.join("; ")
            ));
            ui.label(format!(
                "Still unfinished: {}",
                closure.unresolved_work.join("; ")
            ));
            ui.label(format!(
                "Useful files or links: {}",
                closure.artifacts.join("; ")
            ));
            ui.label(format!("Depends on: {}", closure.dependencies.join("; ")));
            ui.label(format!("Next safe action: {}", closure.next_safe_action));
            if ui.button("Edit reviewed closure").clicked() {
                self.begin_closure_draft(session_id);
            }
        } else if self.registry.is_some() && ui.button("Write reviewed closure").clicked() {
            self.begin_closure_draft(session_id);
        }
    }

    pub fn refresh_sources(&mut self) -> bool {
        let Some(sources) = &self.sources else {
            return false;
        };
        let Some(registry) = self.registry.as_mut() else {
            return false;
        };
        let selected_id = self
            .selected
            .and_then(|index| self.records.get(index))
            .map(|record| record.stable_id.clone());
        let outcome = match sources.refresh(registry) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.status = format!("Refresh sources failed: {error}");
                return true;
            }
        };
        let reloaded = if self.show_archived {
            registry.list_archived()
        } else {
            registry.list()
        };
        self.records = match reloaded {
            Ok(records) => records,
            Err(error) => {
                self.status = format!("Could not reload registry after refresh: {error}");
                return true;
            }
        };
        self.selected = selected_id.and_then(|id| {
            self.records
                .iter()
                .position(|record| record.stable_id == id)
        });
        self.status = if outcome.warnings.is_empty() {
            format!("Refreshed sources: {} sessions", outcome.imported)
        } else {
            format!(
                "Refreshed sources: {} sessions; warnings: {}",
                outcome.imported,
                outcome.warnings.join("; ")
            )
        };
        true
    }

    fn source_path(record: &SessionRecord) -> Option<PathBuf> {
        match &record.raw_history {
            RawHistoryHandle::OnDisk(path) => Some(path.clone()),
            RawHistoryHandle::Snapshot(_) => None,
        }
    }
}

impl eframe::App for CommandCenterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("header").show(ui, |ui| {
            ui.heading("Session Command Center Preview");
            ui.horizontal(|ui| {
                ui.label("Search real Codex and DeepSeek Harness work");
                ui.separator();
                ui.strong("Read-only");
                ui.separator();
                let refresh =
                    ui.add_enabled(self.can_refresh(), egui::Button::new(REFRESH_SOURCES_LABEL));
                if refresh.clicked() {
                    self.refresh_sources();
                }
            });
            ui.text_edit_singleline(&mut self.query);
            ui.label(&self.status);
            if let Some(registry) = self.registry.as_ref()
                && ui
                    .add_enabled(
                        self.closure_draft.is_none(),
                        egui::Checkbox::new(&mut self.show_archived, "Archived"),
                    )
                    .changed()
            {
                self.selected = None;
                self.records = if self.show_archived {
                    registry.list_archived()
                } else {
                    registry.list()
                }
                .unwrap_or_else(|error| {
                    self.status = format!("Could not refresh registry: {error}");
                    Vec::new()
                });
            }
        });

        let registry_matches = self.registry.as_ref().and_then(|registry| {
            (!self.query.trim().is_empty())
                .then(|| {
                    if self.show_archived {
                        registry.search_archived(&self.query).ok()
                    } else {
                        registry.search(&self.query).ok()
                    }
                })
                .flatten()
                .map(|hits| {
                    hits.into_iter()
                        .map(|hit| hit.session.stable_id)
                        .collect::<std::collections::BTreeSet<_>>()
                })
        });
        let visible: Vec<usize> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, record)| match &registry_matches {
                Some(matches) => matches.contains(&record.stable_id),
                None => filter_sessions(std::slice::from_ref(record), &self.query).len() == 1,
            })
            .map(|(index, _)| index)
            .collect();

        egui::Panel::left("sessions")
            .resizable(true)
            .default_size(340.0)
            .show(ui, |ui| {
                ui.label(format!("{} sessions", visible.len()));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for index in visible {
                        let record = &self.records[index];
                        let title = row_label(record);
                        let label = format!(
                            "{}  ·  {}\n{}  ·  {}",
                            title,
                            record.locator.provider(),
                            record.project.namespace(),
                            state_label(record.execution)
                        );
                        if ui
                            .selectable_label(self.selected == Some(index), label)
                            .clicked()
                        {
                            self.select_session(index);
                        }
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(index) = self.selected else {
                ui.heading("Choose a session");
                ui.label("Provider, project, state and lineage stay visible while you search.");
                return;
            };
            let record = &self.records[index];
            let snapshot_binding = self
                .registry
                .as_ref()
                .and_then(|registry| registry.snapshot_binding(&record.stable_id).ok().flatten());
            ui.heading(record.title.as_deref().unwrap_or("Untitled session"));
            egui::Grid::new("details").striped(true).show(ui, |ui| {
                detail(ui, "Provider", record.locator.provider());
                detail(ui, "Native ID", record.locator.native_id());
                detail(ui, "Project", record.project.namespace());
                detail(
                    ui,
                    "Workstream",
                    record.workstream.as_deref().unwrap_or("—"),
                );
                detail(ui, "State", state_label(record.execution));
                detail(
                    ui,
                    "Parent",
                    record.parent.as_ref().map_or("—", |id| id.as_str()),
                );
                detail(ui, "Model", record.model.as_deref().unwrap_or("unknown"));
                if let Some(binding) = &snapshot_binding {
                    detail(ui, "Snapshot digest", &binding.digest);
                    detail(ui, "Snapshot bytes", &binding.size_bytes.to_string());
                }
            });
            if let Some(attention) = &record.attention {
                ui.colored_label(egui::Color32::YELLOW, attention);
            }
            if let Some(path) = Self::source_path(record)
                && ui.button("Reveal source file").clicked()
            {
                self.status = match OpenSourceAction::reveal(&path).execute() {
                    Ok(()) => format!("Revealed {}", path.display()),
                    Err(error) => format!("Could not reveal source: {error}"),
                };
            }
            if let (Some(binding), Some(store)) = (&snapshot_binding, &self.snapshots)
                && ui.button("Export immutable snapshot").clicked()
            {
                self.status = match store.export_default(&binding.digest) {
                    Ok(path) => format!("Exported snapshot to {}", path.display()),
                    Err(error) => format!("Could not export snapshot: {error}"),
                };
            }
            if !self.show_archived
                && Self::source_path(record).is_some_and(|path| path.is_file())
                && let Some(binding) = &snapshot_binding
                && ui.button("Cleanup local snapshot").clicked()
            {
                self.status = match (&self.snapshots, self.registry.as_mut()) {
                    (Some(store), Some(registry)) => store
                        .cleanup(&binding.digest)
                        .and_then(|receipt| {
                            registry.remove_snapshot_binding(&record.stable_id)?;
                            Ok(receipt)
                        })
                        .map_or_else(
                            |error| format!("Snapshot cleanup blocked: {error}"),
                            |receipt| {
                                format!("Cleaned up {} snapshot bytes", receipt.removed_bytes)
                            },
                        ),
                    _ => "Snapshot cleanup blocked: storage unavailable".into(),
                };
            }
            if self.registry.is_some() {
                let label = if self.show_archived {
                    "Unarchive in registry"
                } else {
                    "Archive with immutable snapshot"
                };
                if ui.button(label).clicked() {
                    let stable_id = record.stable_id.clone();
                    let changed = if self.show_archived {
                        if let Some(registry) = &self.registry {
                            match registry.unarchive(&stable_id) {
                                Ok(()) => {
                                    self.status =
                                        "Unarchived in registry; no session was resumed".into();
                                    true
                                }
                                Err(error) => {
                                    self.status = format!("Could not unarchive: {error}");
                                    false
                                }
                            }
                        } else {
                            false
                        }
                    } else {
                        match (&self.snapshots, Self::source_path(record)) {
                            (Some(store), Some(source)) => store
                                .capture(
                                    format!(
                                        "{}:{}",
                                        record.locator.provider(),
                                        record.locator.native_id()
                                    ),
                                    &source,
                                )
                                .and_then(|snapshot| {
                                    let registry = self.registry.as_mut().ok_or_else(|| {
                                        anyhow::anyhow!("registry storage is unavailable")
                                    })?;
                                    registry.archive_with_snapshot(
                                        &stable_id,
                                        &snapshot.digest,
                                        snapshot.size_bytes,
                                    )?;
                                    Ok(snapshot)
                                })
                                .map(|snapshot| {
                                    self.status = format!(
                                        "Archived in registry; snapshot {} bytes ({})",
                                        snapshot.size_bytes, snapshot.digest
                                    );
                                    true
                                })
                                .unwrap_or_else(|error| {
                                    self.status = format!("Archive blocked: {error}");
                                    false
                                }),
                            _ => {
                                self.status =
                                    "Archive blocked: source bytes are unavailable".into();
                                false
                            }
                        }
                    };
                    if changed {
                        self.records.remove(index);
                        self.selected = None;
                        self.reviewed_closure = None;
                        self.unreadable_closure = None;
                    }
                }
            }
            let stable_id = self
                .records
                .get(index)
                .map(|record| record.stable_id.clone());
            if let Some(stable_id) = stable_id {
                self.draw_closure(ui, &stable_id);
            }
        });
    }
}

fn detail(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.strong(label);
    ui.label(value);
    ui.end_row();
}

pub fn state_label(state: ExecutionState) -> &'static str {
    match state {
        ExecutionState::Running => "running",
        ExecutionState::Interrupted => "interrupted",
        ExecutionState::Completed => "completed",
        ExecutionState::Unknown => "unknown",
    }
}

/// Row label: title → workstream → native ID. Never fabricates a title.
pub fn row_label(record: &SessionRecord) -> &str {
    record
        .title
        .as_deref()
        .or(record.workstream.as_deref())
        .unwrap_or(record.locator.native_id())
}

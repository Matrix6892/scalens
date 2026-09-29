use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;

use crate::{
    ClosureDraft, ExecutionState, REFRESH_SOURCES_LABEL, RawHistoryHandle, RefreshOutcome,
    Registry, SearchResults, SessionClosureReceipt, SessionRecord, SnapshotStore, SourceRefresher,
    StableSessionId,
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

type RefreshResult = Result<(Vec<SessionRecord>, RefreshOutcome), String>;
type SearchKey = (String, bool, u64);
type SearchResult = (SearchKey, Result<SearchResults, String>);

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
    loading: Option<Receiver<Result<Box<CommandCenterApp>, String>>>,
    refreshing: Option<Receiver<RefreshResult>>,
    searching: Option<Receiver<SearchResult>>,
    search_results: Option<(SearchKey, SearchResults)>,
    search_attempted: Option<SearchKey>,
    revision: u64,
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
            loading: None,
            refreshing: None,
            searching: None,
            search_results: None,
            search_attempted: None,
            revision: 0,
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
            loading: None,
            refreshing: None,
            searching: None,
            search_results: None,
            search_attempted: None,
            revision: 0,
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
            loading: None,
            refreshing: None,
            searching: None,
            search_results: None,
            search_attempted: None,
            revision: 0,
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
        self.sources.is_some() && self.registry.is_some() && self.refreshing.is_none()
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
                "A closure draft is in progress for session {}; save or discard it before changing sessions",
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
        if self.refreshing.is_some() {
            self.status =
                "Closure draft kept; saving will be available when refresh finishes".into();
            return false;
        }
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
                self.revision += 1;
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
            ui.strong("Closure editor");
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - 100.0).clamp(80.0, 420.0))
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
                });
            // Keep the exit/save controls outside the scrolling fields so a
            // long draft can never hide the way to finish or cancel editing.
            ui.checkbox(&mut draft.reviewed, "I reviewed this closure");
            let save = ui
                .add_enabled(
                    draft.can_save() && self.refreshing.is_none(),
                    egui::Button::new("Save reviewed closure"),
                )
                .clicked();
            let discard = ui.button("Discard draft").clicked();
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
        if self.refreshing.is_some() {
            return false;
        }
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
        self.revision += 1;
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

    /// Return an immediately renderable loading screen; all discovery/storage
    /// initialization runs on its own thread, including startup failures.
    pub fn loading(loader: impl FnOnce() -> anyhow::Result<Self> + Send + 'static) -> Self {
        let mut app = Self::new(Vec::new());
        let (tx, rx) = mpsc::channel();
        app.loading = Some(rx);
        app.status = "Loading project sessions…".into();
        std::thread::spawn(move || {
            let _ = tx.send(loader().map(Box::new).map_err(|error| format!("{error:#}")));
        });
        app
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }
    pub fn is_refreshing(&self) -> bool {
        self.refreshing.is_some()
    }

    pub fn start_refresh_sources(&mut self) -> bool {
        if !self.can_refresh() {
            return false;
        }
        let sources = self.sources.as_ref().unwrap().clone();
        let path = self.registry.as_ref().unwrap().path().to_path_buf();
        let archived = self.show_archived;
        let (tx, rx) = mpsc::channel();
        self.refreshing = Some(rx);
        self.status = "Refreshing sources… You can keep reading or editing your closure.".into();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let mut registry = Registry::open(path)?;
                let outcome = sources.refresh(&mut registry)?;
                let records = if archived {
                    registry.list_archived()?
                } else {
                    registry.list()?
                };
                Ok((records, outcome))
            })();
            let _ = tx.send(result.map_err(|error| format!("{error:#}")));
        });
        true
    }

    /// Nonblocking delivery. Selection is resolved at completion, so a result
    /// cannot restore an old selection or displace an in-progress draft.
    pub fn poll_background(&mut self) {
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(Ok(mut app)) => {
                    app.query = std::mem::take(&mut self.query);
                    *self = *app;
                }
                Ok(Err(error)) => {
                    self.loading = None;
                    self.status = format!("Could not load project: {error}");
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading = None;
                    self.status = "Project loading stopped unexpectedly".into();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.refreshing {
            match rx.try_recv() {
                Ok(Ok((records, outcome))) => {
                    let selected_id = self
                        .selected
                        .and_then(|i| self.records.get(i))
                        .map(|record| record.stable_id.clone());
                    // Imports preserve existing rows. Fail closed if that contract
                    // changes: keep the editor and its original list accessible.
                    if self.closure_draft.as_ref().is_some_and(|draft| {
                        !records
                            .iter()
                            .any(|record| &record.stable_id == draft.session_id())
                    }) {
                        self.status = "Refresh result omitted the session being edited; kept the current list".into();
                    } else {
                        self.records = records;
                        self.selected = selected_id.and_then(|id| {
                            self.records
                                .iter()
                                .position(|record| record.stable_id == id)
                        });
                        self.status = format!(
                            "Refreshed sources: {} sessions{}",
                            outcome.imported,
                            if outcome.warnings.is_empty() {
                                String::new()
                            } else {
                                format!("; warnings: {}", outcome.warnings.join("; "))
                            }
                        );
                    }
                    self.revision += 1;
                    self.refreshing = None;
                }
                Ok(Err(error)) => {
                    self.refreshing = None;
                    self.status = format!("Refresh sources failed: {error}");
                }
                Err(TryRecvError::Disconnected) => {
                    self.refreshing = None;
                    self.status =
                        "Refresh stopped unexpectedly; existing sessions and drafts were kept"
                            .into();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.searching {
            match rx.try_recv() {
                Ok((key, result)) => {
                    self.searching = None;
                    if key == self.search_key() {
                        match result {
                            Ok(results) => self.search_results = Some((key, results)),
                            Err(error) => self.status = format!("Search failed: {error}"),
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.searching = None;
                    self.status = "History search stopped unexpectedly".into();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    fn search_key(&self) -> SearchKey {
        (
            self.query.trim().to_owned(),
            self.show_archived,
            self.revision,
        )
    }

    fn start_search(&mut self) {
        let key = self.search_key();
        if key.0.is_empty()
            || self.searching.is_some()
            || self.search_attempted.as_ref() == Some(&key)
        {
            return;
        }
        let Some(registry) = &self.registry else {
            return;
        };
        let path = registry.path().to_path_buf();
        let (tx, rx) = mpsc::channel();
        self.searching = Some(rx);
        self.search_attempted = Some(key.clone());
        std::thread::spawn(move || {
            let result = Registry::open(path)
                .and_then(|registry| registry.search_with_history(&key.0, key.1))
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send((key, result));
        });
    }

    pub fn archive_selected(&mut self) -> bool {
        if self.closure_draft.is_some() || self.refreshing.is_some() {
            self.status =
                "Archive blocked: save or discard the closure draft and wait for refresh to finish"
                    .into();
            return false;
        }
        let Some(index) = self.selected else {
            return false;
        };
        let Some(record) = self.records.get(index) else {
            return false;
        };
        let stable_id = record.stable_id.clone();
        let result = if self.show_archived {
            self.registry
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("registry unavailable"))
                .and_then(|registry| registry.unarchive(&stable_id))
        } else {
            // Capture and binding belong to one Registry-owned transition: the
            // Preview never publishes bytes it has not yet bound.
            match (self.registry.as_mut(), self.snapshots.as_ref()) {
                (Some(registry), Some(store)) => {
                    registry.archive_with_capture(store, &stable_id).map(|_| ())
                }
                _ => Err(anyhow::anyhow!("local storage is unavailable")),
            }
        };
        match result {
            Ok(()) => {
                self.records.remove(index);
                self.selected = None;
                self.reviewed_closure = None;
                self.unreadable_closure = None;
                self.revision += 1;
                self.status = if self.show_archived {
                    "Unarchived in registry; no session was resumed"
                } else {
                    "Archived in registry with immutable snapshot"
                }
                .into();
                true
            }
            Err(error) => {
                self.status = format!("Archive change blocked: {error:#}");
                false
            }
        }
    }

    fn source_path(record: &SessionRecord) -> Option<PathBuf> {
        match &record.raw_history {
            RawHistoryHandle::OnDisk(path) => Some(path.clone()),
            RawHistoryHandle::Snapshot(_) => None,
        }
    }
}

impl CommandCenterApp {
    pub fn render(&mut self, ui: &mut egui::Ui) {
        self.poll_background();
        if self.loading.is_some() || self.refreshing.is_some() || self.searching.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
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
                    self.start_refresh_sources();
                }
            });
            ui.text_edit_singleline(&mut self.query);
            ui.label(&self.status);
            if let Some(registry) = self.registry.as_ref()
                && ui
                    .add_enabled(
                        self.closure_draft.is_none() && self.refreshing.is_none(),
                        egui::Checkbox::new(&mut self.show_archived, "Archived"),
                    )
                    .changed()
            {
                self.selected = None;
                self.revision += 1;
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

        self.start_search();
        if self.loading.is_some() || self.refreshing.is_some() || self.searching.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let key = self.search_key();
        let current_results = self
            .search_results
            .as_ref()
            .filter(|(stored, _)| stored == &key)
            .map(|(_, results)| results);
        let registry_matches = current_results.map(|results| {
            results
                .hits
                .iter()
                .map(|hit| hit.session.stable_id.clone())
                .collect::<std::collections::BTreeSet<_>>()
        });
        let raw_matches = current_results
            .map(|results| {
                results
                    .hits
                    .iter()
                    .filter(|hit| hit.provider_history)
                    .map(|hit| hit.session.stable_id.clone())
                    .collect::<std::collections::BTreeSet<_>>()
            })
            .unwrap_or_default();
        let search_warnings = current_results
            .map(|results| results.warnings.clone())
            .unwrap_or_default();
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
                if self.searching.is_some() { ui.label("Searching raw history…"); }
                if !self.query.trim().is_empty() { ui.small("History matches are unreviewed source text. Only a reviewed closure becomes project memory."); }
                for warning in search_warnings.iter().take(4) { ui.colored_label(egui::Color32::YELLOW, warning); }
                if search_warnings.len() > 4 { ui.label(format!("{} additional source warnings", search_warnings.len() - 4)); }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for index in visible {
                        let record = &self.records[index];
                        let title = row_label(record);
                        let mut label = format!(
                            "{}  ·  {}\n{}  ·  {}",
                            title,
                            record.locator.provider(),
                            record.project.namespace(),
                            state_label(record.execution)
                        );
                        if raw_matches.contains(&record.stable_id) { label.push_str("\nMatch: raw provider history (unreviewed)"); }
                        else if !self.query.trim().is_empty() { label.push_str("\nMatch: metadata / reviewed closure"); }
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
                if let Some(id) = self
                    .closure_draft
                    .as_ref()
                    .map(|draft| draft.session_id().clone())
                {
                    self.draw_closure(ui, &id);
                }
                return;
            };
            let record = &self.records[index];
            // An unreadable binding hides export and cleanup, so it is named
            // here instead of silently looking like a session without one.
            let (snapshot_binding, unreadable_binding) = match self
                .registry
                .as_ref()
                .map(|registry| registry.snapshot_binding(&record.stable_id))
            {
                Some(Err(error)) => (None, Some(format!("Unreadable snapshot: {error:#}"))),
                Some(Ok(binding)) => (binding, None),
                None => (None, None),
            };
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
            if let Some(unreadable) = &unreadable_binding {
                ui.colored_label(egui::Color32::YELLOW, unreadable);
            }
            if let Some(path) = Self::source_path(record) {
                ui.label(format!("Provider source (unreviewed): {}", path.display()));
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
                && snapshot_binding.is_some()
                && ui
                    .add_enabled(
                        self.refreshing.is_none(),
                        egui::Button::new("Cleanup local snapshot"),
                    )
                    .clicked()
            {
                self.status = match (self.snapshots.as_ref(), self.registry.as_mut()) {
                    (Some(store), Some(registry)) => {
                        match registry.cleanup_snapshot(store, &record.stable_id) {
                            Ok(Some(cleanup)) if cleanup.retained => {
                                "Released this snapshot binding; another session still keeps the bytes"
                                    .into()
                            }
                            Ok(Some(cleanup)) => {
                                format!("Cleaned up {} snapshot bytes", cleanup.removed_bytes)
                            }
                            Ok(None) => "No local snapshot to clean up".into(),
                            Err(error) => format!("Snapshot cleanup stopped: {error:#}"),
                        }
                    }
                    _ => "Snapshot cleanup blocked: storage unavailable".into(),
                };
            }
            if self.registry.is_some() {
                let label = if self.show_archived {
                    "Unarchive in registry"
                } else {
                    "Archive with immutable snapshot"
                };
                if ui
                    .add_enabled(
                        self.closure_draft.is_none() && self.refreshing.is_none(),
                        egui::Button::new(label),
                    )
                    .clicked()
                {
                    self.archive_selected();
                }
                if self.closure_draft.is_some() {
                    ui.small(
                        "Save or discard the closure draft before archiving or changing sessions.",
                    );
                }
            }
            let stable_id = self
                .selected
                .and_then(|selected| self.records.get(selected))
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

impl eframe::App for CommandCenterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    use crate::{NativeLocator, PreservationState, ProjectRef, stable_session_id};
    use std::{fs, time::Instant};
    use tempfile::tempdir;

    fn frame(
        app: &mut CommandCenterApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 1200.0),
                )),
                events,
                ..Default::default()
            },
            |ui| app.render(ui),
        );
        output.textures_delta.clear();
        output
    }

    fn text_position(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_position(shape, label)),
            _ => None,
        }
    }

    fn click(app: &mut CommandCenterApp, ctx: &egui::Context, label: &str) {
        let output = frame(app, ctx, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| text_position(&shape.shape, label))
            .unwrap_or_else(|| panic!("control not rendered: {label}"));
        frame(
            app,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        frame(
            app,
            ctx,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
    }

    fn stored_app(directory: &Path) -> CommandCenterApp {
        let records: Vec<_> = ["one", "two"]
            .into_iter()
            .map(|id| {
                let path = directory.join(format!("{id}.jsonl"));
                fs::write(&path, "preserve exact provider bytes\n").unwrap();
                let locator = NativeLocator::new("codex", id);
                SessionRecord {
                    stable_id: stable_session_id(&locator),
                    locator,
                    project: ProjectRef::new("project", "/project"),
                    title: None,
                    workstream: None,
                    run: None,
                    parent: None,
                    execution: ExecutionState::Completed,
                    preservation: PreservationState::ProviderOnly,
                    model: None,
                    usage: None,
                    raw_history: RawHistoryHandle::OnDisk(path),
                    attention: None,
                }
            })
            .collect();
        let mut registry = Registry::open(directory.join("registry.sqlite")).unwrap();
        registry.import(&records).unwrap();
        CommandCenterApp::with_storage(
            records,
            registry,
            SnapshotStore::new(directory.join("snapshots")).unwrap(),
        )
    }

    #[test]
    fn pointer_archive_event_cannot_trap_draft_and_save_then_archive_remains_usable() {
        let dir = tempdir().unwrap();
        let mut app = stored_app(dir.path());
        let id = app.records[0].stable_id.clone();
        app.select_session(0);
        let ctx = egui::Context::default();
        click(&mut app, &ctx, "Write reviewed closure");
        let draft = app.closure_draft.as_mut().unwrap();
        draft.goal = "Preserve work".into();
        draft.outcome = "Reviewed quartz decision".into();
        draft.next_safe_action = "Read the saved closure".into();
        draft.reviewed = true;
        click(&mut app, &ctx, "Archive with immutable snapshot");
        assert_eq!(app.selected(), Some(0));
        assert_eq!(app.records.len(), 2);
        assert_eq!(
            app.closure_draft.as_ref().unwrap().outcome,
            "Reviewed quartz decision"
        );
        assert!(!app.archive_selected());
        click(&mut app, &ctx, "Save reviewed closure");
        assert!(app.closure_draft.is_none());
        click(&mut app, &ctx, "Archive with immutable snapshot");
        assert_eq!(app.records.len(), 1);
        assert!(app.select_session(0));
        let restarted = Registry::open(dir.path().join("registry.sqlite")).unwrap();
        assert_eq!(
            restarted.search_archived("quartz decision").unwrap()[0]
                .session
                .stable_id,
            id
        );
        assert_eq!(
            fs::read(dir.path().join("one.jsonl")).unwrap(),
            b"preserve exact provider bytes\n"
        );
    }

    #[test]
    fn cleanup_button_releases_one_binding_and_keeps_bytes_the_archive_still_needs() {
        let dir = tempdir().unwrap();
        let mut app = stored_app(dir.path());
        let one = app.records[0].stable_id.clone();
        let two = app.records[1].stable_id.clone();
        let store = SnapshotStore::new(dir.path().join("snapshots")).unwrap();
        // Both transcripts hold the same bytes, so one snapshot backs both
        // bindings: "two" stays archived, "one" is active and still bound.
        let registry = app.registry.as_mut().unwrap();
        let binding = registry.archive_with_capture(&store, &two).unwrap();
        registry.archive_with_capture(&store, &one).unwrap();
        registry.unarchive(&one).unwrap();
        app.records = app.registry.as_ref().unwrap().list().unwrap();
        assert_eq!(app.records.len(), 1);

        app.select_session(0);
        let ctx = egui::Context::default();
        click(&mut app, &ctx, "Cleanup local snapshot");
        assert!(
            app.status()
                .contains("another session still keeps the bytes"),
            "{}",
            app.status()
        );

        let restarted = Registry::open(dir.path().join("registry.sqlite")).unwrap();
        assert_eq!(restarted.snapshot_binding(&one).unwrap(), None);
        assert_eq!(
            restarted.snapshot_binding(&two).unwrap(),
            Some(binding.clone())
        );
        let export = dir.path().join("export.jsonl");
        assert_eq!(
            store.export(&binding.digest, &export).unwrap(),
            b"preserve exact provider bytes\n".len() as u64
        );
        assert_eq!(
            fs::read(&export).unwrap(),
            b"preserve exact provider bytes\n",
            "the archived session still exports its exact bytes"
        );
        assert_eq!(
            fs::read(dir.path().join("one.jsonl")).unwrap(),
            b"preserve exact provider bytes\n"
        );
    }

    #[test]
    fn loading_renders_before_worker_finishes_and_surfaces_errors() {
        let (tx, rx) = mpsc::channel();
        let started = Instant::now();
        let mut app = CommandCenterApp::loading(move || {
            rx.recv().unwrap();
            anyhow::bail!("fixture unavailable")
        });
        assert!(started.elapsed() < Duration::from_millis(100));
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, vec![]);
        assert!(app.is_loading());
        assert!(app.status().contains("Loading"));
        tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.is_loading() && Instant::now() < deadline {
            app.poll_background();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.is_loading());
        assert!(app.status().contains("fixture unavailable"));
    }

    #[test]
    fn loading_delivery_keeps_query_typed_before_discovery_finished() {
        let (tx, rx) = mpsc::channel();
        let mut app = CommandCenterApp::loading(move || {
            rx.recv().unwrap();
            Ok(CommandCenterApp::new(Vec::new()))
        });
        app.query = "find my remembered phrase".into();
        tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while app.is_loading() && Instant::now() < deadline {
            app.poll_background();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.is_loading());
        assert_eq!(app.query, "find my remembered phrase");
    }

    #[test]
    fn refresh_delivery_preserves_current_draft_and_discards_stale_search_result() {
        let dir = tempdir().unwrap();
        let mut app = stored_app(dir.path());
        app.select_session(1);
        let id = app.records[1].stable_id.clone();
        app.begin_closure_draft(&id);
        app.closure_draft.as_mut().unwrap().outcome = "in progress".into();
        let (tx, rx) = mpsc::channel();
        app.refreshing = Some(rx);
        let mut reordered = app.records.clone();
        reordered.reverse();
        tx.send(Ok((
            reordered,
            RefreshOutcome {
                imported: 2,
                warnings: vec![],
            },
        )))
        .unwrap();
        let (search_tx, search_rx) = mpsc::channel();
        app.searching = Some(search_rx);
        search_tx
            .send((
                ("old query".into(), false, 0),
                Ok(SearchResults {
                    hits: vec![],
                    warnings: vec![],
                }),
            ))
            .unwrap();
        app.query = "new query".into();
        app.poll_background();
        assert_eq!(app.selected, Some(0));
        assert_eq!(app.closure_draft.as_ref().unwrap().outcome, "in progress");
        assert!(app.search_results.is_none());
    }

    #[test]
    fn background_refresh_returns_before_database_unlock() {
        let dir = tempdir().unwrap();
        let mut app = stored_app(dir.path());
        app.sources = Some(SourceRefresher::new(
            ProjectRef::new("project", "/project"),
            dir.path().join("missing-codex"),
            dir.path().join("missing-dsh"),
        ));
        app.select_session(0);
        let selected_id = app.records[0].stable_id.clone();
        app.begin_closure_draft(&selected_id);
        let draft = app.closure_draft.as_mut().unwrap();
        draft.goal = "Keep draft".into();
        draft.outcome = "Waiting to save".into();
        draft.next_safe_action = "Finish refresh".into();
        draft.reviewed = true;
        let locker = rusqlite::Connection::open(dir.path().join("registry.sqlite")).unwrap();
        locker.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let (tx, rx) = mpsc::channel();
        let ui = std::thread::spawn(move || {
            assert!(app.start_refresh_sources());
            assert!(!app.save_closure_draft());
            assert_eq!(
                app.closure_draft.as_ref().unwrap().outcome,
                "Waiting to save"
            );
            frame(&mut app, &egui::Context::default(), vec![]);
            assert!(app.is_refreshing());
            assert!(!app.start_refresh_sources());
            tx.send(app).unwrap();
        });
        // The database remains locked until the UI returns. This deadline is
        // a deadlock guard; rendering speed under parallel tests is not the contract.
        let mut app = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("UI must return while the database lock is still held");
        ui.join().unwrap();
        locker.execute_batch("ROLLBACK;").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.is_refreshing() && Instant::now() < deadline {
            app.poll_background();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.is_refreshing());
        assert!(app.status.contains("Refreshed sources"), "{}", app.status);
        assert_eq!(app.records.len(), 2);
    }
}

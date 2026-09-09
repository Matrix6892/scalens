use std::env;
use std::path::{Path, PathBuf};

use session_command_center_preview::{
    CommandCenterApp, NativeLocator, ProjectRef, Registry, SnapshotStore, SourceRefresher,
    stable_session_id,
};

fn main() -> eframe::Result<()> {
    let probe = env::args_os().any(|argument| argument == "--probe");
    if probe {
        match load_app(true) {
            Ok((_, count)) => println!("session-command-center-preview: imported {count} sessions"),
            Err(error) => {
                eprintln!("session-command-center-preview: probe failed: {error:#}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut app = CommandCenterApp::loading(|| load_app(false).map(|(app, _)| app));
    eframe::run_native(
        "Session Command Center Preview",
        eframe::NativeOptions::default(),
        Box::new(move |_| {
            Ok(Box::new(std::mem::replace(
                &mut app,
                CommandCenterApp::new(Vec::new()),
            )))
        }),
    )
}

fn load_app(refresh_inline: bool) -> anyhow::Result<(CommandCenterApp, usize)> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("HOME is unavailable"))?;
    let project_root = env::args_os()
        .skip(1)
        .find(|argument| argument != "--probe")
        .map(PathBuf::from)
        .unwrap_or(env::current_dir()?)
        .canonicalize()?;
    let namespace = project_root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    let project = ProjectRef::new(namespace, project_root.to_string_lossy());
    let codex_root = env_path("SCC_CODEX_ROOT", &home.join(".codex/sessions"));
    let deepseek_root = env_path("SCC_DEEPSEEK_ROOT", &home.join(".dsh"));
    let data_root = env_path(
        "SCC_DATA_DIR",
        &home.join(".local/share/session-command-center-preview"),
    )
    .join("projects")
    .join(stable_session_id(&NativeLocator::new("project", project.canonical_root())).as_str());

    let sources = SourceRefresher::new(project, codex_root, deepseek_root);
    load_project(&data_root, sources, refresh_inline)
}

fn load_project(
    data_root: &Path,
    sources: SourceRefresher,
    refresh_inline: bool,
) -> anyhow::Result<(CommandCenterApp, usize)> {
    let mut registry = Registry::open(data_root.join("registry.sqlite"))?;
    let recovered_operations = registry.pending_operations()?;
    // The probe needs a finished scan. The GUI can show previously imported
    // rows immediately and reconcile them through the same background refresh.
    let outcome = if refresh_inline {
        Some(sources.refresh(&mut registry)?)
    } else {
        None
    };
    let records = registry.list()?;
    let count = records.len();
    let snapshots = SnapshotStore::new(data_root.join("snapshots"))?;
    let mut app = CommandCenterApp::with_sources(records, registry, snapshots, sources);
    if !refresh_inline {
        app.start_refresh_sources();
    }
    if !recovered_operations.is_empty() {
        app.set_status(format!(
            "Recovered interrupted operations before replay: {}",
            recovered_operations.join(", ")
        ));
    } else if let Some(outcome) = outcome
        && !outcome.warnings.is_empty()
    {
        app.set_status(format!(
            "Loaded with warnings: {}",
            outcome.warnings.join("; ")
        ));
    }
    Ok((app, count))
}

fn env_path(name: &str, fallback: &Path) -> PathBuf {
    env::var_os(name).map_or_else(|| fallback.to_path_buf(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use session_command_center_preview::{CodexAdapter, SessionSourceAdapter};
    use std::time::{Duration, Instant};

    #[test]
    fn gui_returns_saved_sessions_then_reconciles_new_sources_while_probe_waits() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("sessions");
        std::fs::create_dir(&source).unwrap();
        let write_session = |id: &str| {
            std::fs::write(
                source.join(format!("{id}.jsonl")),
                format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"cwd\":\"/project\"}}}}\n"),
            ).unwrap();
        };
        write_session("saved");
        let project = ProjectRef::new("project", "/project");
        let data = dir.path().join("data");
        let mut registry = Registry::open(data.join("registry.sqlite")).unwrap();
        registry
            .import(&CodexAdapter::new(&source).discover(&project).unwrap())
            .unwrap();
        drop(registry);
        write_session("new");
        let sources = SourceRefresher::new(project, source, dir.path().join("missing-dsh"));
        let (mut app, count) = load_project(&data, sources.clone(), false).unwrap();
        assert_eq!(count, 1);
        assert_eq!(app.records()[0].locator.native_id(), "saved");
        assert!(app.is_refreshing());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.is_refreshing() && Instant::now() < deadline {
            app.poll_background();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.is_refreshing());
        assert_eq!(app.records().len(), 2);
        let (probe, count) = load_project(&data, sources, true).unwrap();
        assert_eq!(count, 2);
        assert!(!probe.is_refreshing());
    }
}

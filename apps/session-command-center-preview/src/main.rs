use std::env;
use std::path::{Path, PathBuf};

use session_command_center_preview::{
    CommandCenterApp, NativeLocator, ProjectRef, Registry, SnapshotStore, SourceRefresher,
    stable_session_id,
};

fn main() -> eframe::Result<()> {
    let probe = env::args_os().any(|argument| argument == "--probe");
    if probe {
        match load_app() {
            Ok((_, count)) => println!("session-command-center-preview: imported {count} sessions"),
            Err(error) => {
                eprintln!("session-command-center-preview: probe failed: {error:#}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut app = load_app().map(|(app, _)| app).unwrap_or_else(|error| {
        let mut app = CommandCenterApp::new(Vec::new());
        app.set_status(format!("Preview could not load sessions: {error}"));
        app
    });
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

fn load_app() -> anyhow::Result<(CommandCenterApp, usize)> {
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

    let mut registry = Registry::open(data_root.join("registry.sqlite"))?;
    let recovered_operations = registry.pending_operations()?;
    let sources = SourceRefresher::new(project, codex_root, deepseek_root);
    let outcome = sources.refresh(&mut registry)?;
    let records = registry.list()?;
    let count = records.len();
    let snapshots = SnapshotStore::new(data_root.join("snapshots"))?;
    let mut app = CommandCenterApp::with_sources(records, registry, snapshots, sources);
    if !recovered_operations.is_empty() {
        app.set_status(format!(
            "Recovered interrupted operations before replay: {}",
            recovered_operations.join(", ")
        ));
    } else if !outcome.warnings.is_empty() {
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

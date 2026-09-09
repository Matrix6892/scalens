//! Reproducible read-only discovery timing; reports counts/times, never transcript content.
use session_command_center_preview::{ProjectRef, Registry, SourceRefresher};
use std::{path::PathBuf, time::Instant};
fn main() -> anyhow::Result<()> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let project = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?)
        .canonicalize()?;
    let source_root = |name: &str, fallback: PathBuf| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .unwrap_or(fallback)
    };
    let dir = tempfile::tempdir()?;
    let mut registry = Registry::open(dir.path().join("registry.sqlite"))?;
    let sources = SourceRefresher::new(
        ProjectRef::new("benchmark", project.to_string_lossy()),
        source_root("SCC_CODEX_ROOT", home.join(".codex/sessions")),
        source_root("SCC_DEEPSEEK_ROOT", home.join(".dsh")),
    );
    let cold = Instant::now();
    let first = sources.refresh(&mut registry)?;
    let cold_seconds = cold.elapsed().as_secs_f64();
    let warm = Instant::now();
    let second = sources.clone().refresh(&mut registry)?;
    let warm_seconds = warm.elapsed().as_secs_f64();
    println!(
        "{}",
        serde_json::json!({"cold_seconds":cold_seconds,"warm_seconds":warm_seconds,"cold_imported":first.imported,"warm_imported":second.imported,"warning_count":first.warnings.len()+second.warnings.len()})
    );
    Ok(())
}

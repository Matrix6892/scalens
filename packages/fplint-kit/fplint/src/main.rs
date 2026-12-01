//! Оболочка: читает файлы, запускает `cargo clippy` и `git diff`, печатает отчёт или карту типов.
//! Все решения принимает чистый код в `domain`.

mod domain;

use domain::args::{self, Command, Config};
use domain::diff;
use domain::items;
use domain::lexer;
use domain::lints;
use domain::map;
use domain::report::{self, Notice, Report, Verdict};
use domain::rules::{self, Options};
use domain::scope::{
    git_paths, is_excluded_test_module, path_in_set, selection, test_module_targets,
    with_git_prefix, Selection,
};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

const SKIPPED_DIRS: &[&str] = &["target", "tests", "benches", "examples"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = args::parse(&args).and_then(|cmd| match cmd {
        Command::Help => {
            println!("{}", args::HELP);
            Ok(ExitCode::SUCCESS)
        }
        Command::Map(paths) => run_map(&paths),
        Command::Run(config) => run(&config),
    });
    result.unwrap_or_else(|problem| {
        eprintln!("fplint: {problem}");
        ExitCode::from(2)
    })
}

fn run_map(paths: &[String]) -> Result<ExitCode, String> {
    let mut blocks: Vec<String> = Vec::new();
    for file in production_rust_files(paths)? {
        let src = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
        let skeleton = map::extract(&file, &src);
        if !skeleton.is_empty() {
            blocks.push(skeleton);
        }
    }
    if !blocks.is_empty() {
        println!("{}", blocks.join("\n"));
    }
    Ok(ExitCode::SUCCESS)
}

fn run(config: &Config) -> Result<ExitCode, String> {
    let options = Options {
        pure_names: config.pure_names.clone(),
        chain_limit: config.chain_limit,
        max_lines: config.max_lines,
    };
    let mut report = Report::default();
    let changed = match selection(config.scope, || git_changed_rs(&config.base))? {
        Selection::Changed(paths) => Some(paths),
        Selection::Full => None,
        Selection::Fallback(problem) => {
            eprintln!("fplint: {problem}; full-scan fallback (--allow-full-scan)");
            None
        }
    };
    let clippy_changed = changed.as_ref().map(|set| {
        let prefix = git_show_prefix().unwrap_or_default();
        with_git_prefix(set, &prefix)
    });
    let mut files = production_rust_files(&config.paths)?;
    if let Some(set) = &changed {
        let cwd = std::env::current_dir().ok();
        let canon_cwd = cwd.as_ref().and_then(|dir| dir.canonicalize().ok());
        files.retain(|file| path_in_set(&rel_to_cwd(file, cwd.as_deref(), canon_cwd.as_deref()), set));
    }

    for file in &files {
        match std::fs::read_to_string(file) {
            Ok(src) => report.findings.extend(rules::check(file, &src, &options)),
            Err(problem) => report
                .tool_problems
                .push(format!("не удалось прочитать {file}: {problem}")),
        }
    }
    if config.run_clippy {
        check_clippy(&mut report, &config.cargo_args, clippy_changed.as_ref());
    }
    if let Some(changes) = git_diff(&config.base) {
        report.notices.extend(diff::changed_checks(&changes));
    }

    // Одна и та же диагностика приходит от нескольких целей сборки (lib, bin).
    report.errors.dedup();
    report.findings.sort();
    report.findings.dedup();
    report.warnings.sort();
    report.warnings.dedup();

    print!("{}", report::render_with_limit(&report, config.output_limit));
    Ok(match report::verdict(&report) {
        Verdict::Clean => ExitCode::SUCCESS,
        Verdict::Violations => ExitCode::from(1),
        Verdict::ToolFailure => ExitCode::from(2),
    })
}

fn check_clippy(report: &mut Report, cargo_args: &[String], changed: Option<&BTreeSet<String>>) {
    if !has_clippy_config(cargo_args) {
        report.notices.push(Notice {
            file: "clippy.toml".to_string(),
            message: "файл не найден рядом с проектом → запреты P2/P5 и пороги P3/P7 не активны".to_string(),
        });
    }
    match clippy_output(cargo_args) {
        Ok(output) => {
            let saw_error_level = report::add_diagnostics(
                report,
                &String::from_utf8_lossy(&output.stdout),
                changed,
            );
            if let Some(problem) = report::clippy_failure(
                output.status.success(),
                saw_error_level,
                report,
                &String::from_utf8_lossy(&output.stderr),
            ) {
                report.tool_problems.push(problem);
            }
        }
        Err(problem) => report.tool_problems.push(problem),
    }
}

/// Все `.rs` под заданными путями, исключая внешние `#[cfg(test)] mod name;` файлы.
fn production_rust_files(roots: &[String]) -> Result<Vec<String>, String> {
    let files = rust_files(roots)?;
    let mut excluded_files: BTreeSet<String> = BTreeSet::new();
    let mut excluded_dirs: BTreeSet<String> = BTreeSet::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        let tokens = lexer::lex(&src);
        for module in items::external_test_modules(&tokens) {
            let (target_file, target_dir) = test_module_targets(file, &module);
            excluded_files.insert(target_file);
            excluded_dirs.insert(target_dir);
        }
    }
    Ok(files
        .into_iter()
        .filter(|file| !is_excluded_test_module(file, &excluded_files, &excluded_dirs))
        .collect())
}

fn rel_to_cwd(file: &str, cwd: Option<&Path>, canon_cwd: Option<&Path>) -> String {
    let path = Path::new(file);
    if !path.is_absolute() {
        return file.to_owned();
    }
    if let Some(rel) = cwd.and_then(|dir| path.strip_prefix(dir).ok()) {
        return rel.to_string_lossy().into_owned();
    }
    if let (Some(canon_dir), Ok(canon_file)) = (canon_cwd, path.canonicalize()) {
        if let Ok(rel) = canon_file.strip_prefix(canon_dir) {
            return rel.to_string_lossy().into_owned();
        }
    }
    file.to_owned()
}

fn git_show_prefix() -> Option<String> {
    git(&["rev-parse", "--show-prefix"])
        .ok()
        .map(|raw| String::from_utf8_lossy(&raw).trim().to_owned())
}

fn has_clippy_config(cargo_args: &[String]) -> bool {
    let manifest = cargo_args.iter().enumerate().find_map(|(at, arg)| {
        if arg == "--manifest-path" {
            cargo_args.get(at + 1).map(String::as_str)
        } else {
            arg.strip_prefix("--manifest-path=")
        }
    });
    let has_config = |dir: &Path| {
        ["clippy.toml", ".clippy.toml"].iter().any(|name| dir.join(name).is_file())
    };
    manifest
        .and_then(|path| Path::new(path).parent())
        .is_some_and(|dir| dir.ancestors().take(3).any(has_config))
        || [".", "..", "../.."].iter().any(|dir| has_config(Path::new(dir)))
}

/// Все `.rs` под заданными путями, кроме сборочных и тестовых каталогов.
fn rust_files(roots: &[String]) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = Vec::new();
    let mut pending: Vec<String> = roots.to_vec();
    while let Some(path) = pending.pop() {
        if Path::new(&path).is_file() {
            if path.ends_with(".rs") {
                files.push(path.strip_prefix("./").unwrap_or(&path).to_string());
            }
            continue;
        }
        let entries = std::fs::read_dir(&path).map_err(|e| format!("{path}: {e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{path}: {e}"))?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| format!("{path}: invalid UTF-8 filename"))?;
            if entry
                .file_type()
                .map_err(|e| format!("{path}/{name}: {e}"))?
                .is_symlink()
                && entry.path().is_dir()
            {
                continue;
            }
            let is_skipped = name.starts_with('.') || SKIPPED_DIRS.contains(&name.as_str());
            if !is_skipped {
                pending.push(format!("{}/{name}", path.trim_end_matches('/')));
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Вывод `cargo clippy` в JSON. Ошибка — только если clippy не запустился или упал без диагностик.
fn clippy_output(cargo_args: &[String]) -> Result<std::process::Output, String> {
    std::process::Command::new("cargo")
        .arg("clippy")
        .arg("--message-format=json")
        .args(cargo_args)
        .arg("--")
        .args(lints::clippy_flags())
        .output()
        .map_err(|problem| format!("не удалось запустить cargo clippy: {problem}"))
}

fn git(args: &[&str]) -> Result<Vec<u8>, String> {
    let output = std::process::Command::new("git")
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .output()
        .map_err(|err| format!("git: {err}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn git_changed_rs(base: &str) -> Result<BTreeSet<String>, String> {
    let commit = git(&[
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{base}^{{commit}}"),
    ])?;
    let commit = String::from_utf8_lossy(&commit);
    let tracked = git(&["diff", "--relative", "--name-only", "-z", commit.trim(), "--", "*.rs"])?;
    let untracked = git(&["ls-files", "-z", "--others", "--exclude-standard", "--", "*.rs"])?;
    let mut files = git_paths(&tracked)?;
    files.extend(git_paths(&untracked)?);
    Ok(files)
}

/// Изменения относительно `base`; `None`, если это не git-репозиторий или ссылки нет.
fn git_diff(base: &str) -> Option<String> {
    if base.starts_with('-') {
        return None;
    }
    let output = std::process::Command::new("git")
        .args(["diff", "-U0", base, "--", "."])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

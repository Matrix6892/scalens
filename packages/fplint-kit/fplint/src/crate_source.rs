use crate::{
    domain::{
        self,
        report::Report,
        rules::{self, Options},
        scope::path_in_set,
    },
    rel_to_cwd,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

struct Location {
    targets: Vec<PathBuf>,
    module: Vec<String>,
}

type EntryModules = BTreeMap<PathBuf, Option<(rules::Source, rules::Source)>>;

/// Find the nearest manifest, then infer module paths from the conventional source layout.
fn locate(file: &str, entries: &mut EntryModules) -> Location {
    let original = Path::new(file);
    let canonical = original.canonicalize().ok();
    let file = canonical.as_deref().unwrap_or(original);
    let mut ancestors = file.ancestors().skip(1);
    let Some(package) = ancestors.find(|dir| dir.join("Cargo.toml").is_file()) else {
        return Location {
            targets: vec![file.to_path_buf()],
            module: Vec::new(),
        };
    };
    let src = package.join("src");
    let (root, relative) = match file.strip_prefix(&src) {
        Ok(relative) => (src.as_path(), relative),
        Err(_) => (package, file.strip_prefix(package).unwrap_or(file)),
    };
    if let Ok(bin) = relative.strip_prefix("bin") {
        return binary(root, bin);
    }
    let module = match relative.to_str() {
        Some("lib.rs" | "main.rs") => Vec::new(),
        _ => module_parts(relative),
    };
    let targets = entry_targets(entries, root, relative, &module);
    Location { targets, module }
}

fn entry_targets(
    entries: &mut EntryModules,
    root: &Path,
    relative: &Path,
    module: &[String],
) -> Vec<PathBuf> {
    let main = root.join("main.rs");
    let entries = entries.entry(root.to_path_buf()).or_insert_with(|| {
        let lib = std::fs::read_to_string(root.join("lib.rs")).ok()?;
        let main = std::fs::read_to_string(&main).ok()?;
        Some((rules::Source::new(&lib), rules::Source::new(&main)))
    });
    let Some((lib, bin)) = entries else {
        return vec![root.to_path_buf()];
    };
    if relative == Path::new("main.rs") {
        return vec![main];
    }
    if let Some(first) = module.first().filter(|name| bin.declares_root_module(name)) {
        if lib.declares_root_module(first) {
            return vec![root.to_path_buf(), main];
        }
        return vec![main];
    }
    vec![root.to_path_buf()]
}

fn binary(root: &Path, path: &Path) -> Location {
    let Some(name) = path.iter().next() else {
        return Location {
            targets: vec![root.to_path_buf()],
            module: Vec::new(),
        };
    };
    let target = root.join("bin").join(name);
    let module = match path.strip_prefix(name).ok() {
        Some(rest) if !rest.as_os_str().is_empty() && rest != Path::new("main.rs") => {
            module_parts(rest)
        }
        _ => Vec::new(),
    };
    Location {
        targets: vec![target],
        module,
    }
}

fn module_parts(relative: &Path) -> Vec<String> {
    let mut module = Vec::new();
    if let Some(parent) = relative.parent() {
        module.extend(
            parent
                .iter()
                .map(|part| part.to_string_lossy().into_owned()),
        );
    }
    if let Some(stem) = relative.file_stem().filter(|stem| *stem != "mod") {
        module.push(stem.to_string_lossy().into_owned());
    }
    module
}

pub(super) fn check_sources(
    report: &mut Report,
    files: Vec<String>,
    options: &Options,
    changed: Option<&BTreeSet<String>>,
) {
    let cwd = changed.and_then(|_| std::env::current_dir().ok());
    let canon_cwd = cwd.as_ref().and_then(|dir| dir.canonicalize().ok());
    let mut entries = EntryModules::new();
    let mut indices = BTreeMap::<_, domain::Index>::new();
    let mut selected = Vec::new();
    for file in files {
        let report_file = changed.is_none_or(|set| {
            path_in_set(
                &rel_to_cwd(&file, cwd.as_deref(), canon_cwd.as_deref()),
                set,
            )
        });
        match std::fs::read_to_string(&file) {
            Ok(src) => {
                let source = rules::Source::new(&src);
                let location = locate(&file, &mut entries);
                for target in &location.targets {
                    source.collect(
                        &file,
                        &location.module,
                        options,
                        indices.entry(target.clone()).or_default(),
                    );
                }
                if report_file {
                    selected.push((file, location, source));
                }
            }
            Err(problem) if report_file => report
                .tool_problems
                .push(format!("не удалось прочитать {file}: {problem}")),
            Err(_) => {}
        }
    }
    for (file, location, source) in selected {
        for index in location
            .targets
            .iter()
            .filter_map(|target| indices.get(target))
        {
            report.findings.extend(rules::check_with_index(
                &file,
                &location.module,
                &source,
                options,
                index,
            ));
        }
    }
}

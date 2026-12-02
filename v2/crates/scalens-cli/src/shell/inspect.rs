use super::{Result, args::Args, disk};
use scalens_core::domain::{
    brief::{self, Diagnostic},
    hygiene::HygieneConfig,
    portfolio::{Inventory, is_generated},
    scope,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read},
    path::{Component, Path, PathBuf},
    process::Command,
};

fn reject_symlink_under(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            return Err(format!(
                "ambiguous glob scope can traverse symlink {}",
                entry.path().display()
            )
            .into());
        }
        if ty.is_dir() {
            reject_symlink_under(&entry.path())?;
        }
    }
    Ok(())
}

pub fn canonical_scope(raw: &str) -> Result<PathBuf> {
    if raw.contains(['[', ']', '{', '}']) {
        return Err(format!("ambiguous write scope {raw}; declare a file or directory").into());
    }
    let mut absolute = env::current_dir()?;
    for c in Path::new(raw).components() {
        match c {
            Component::RootDir => absolute = PathBuf::from("/"),
            Component::ParentDir => {
                absolute.pop();
            }
            Component::CurDir => (),
            Component::Normal(s) => {
                let text = s.to_string_lossy();
                if text.contains(['*', '?']) {
                    reject_symlink_under(&absolute)?;
                }
                absolute = disk::resolved(&absolute.join(s))?;
            }
            Component::Prefix(_) => return Err("unsupported path prefix".into()),
        }
    }
    Ok(absolute)
}

pub fn load_privacy_terms(a: &Args, state: Option<&Path>) -> Result<Vec<String>> {
    if let Some(file) = a.opt("privacy-terms") {
        let raw = disk::read_regular(Path::new(file))?.ok_or("missing --privacy-terms file")?;
        return parse_terms(&String::from_utf8(raw)?);
    }
    if let Ok(val) = env::var("SCALENS_PII_TERMS")
        && !val.trim().is_empty()
    {
        return Ok(val.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect());
    }
    if env::var("SCALENS_PRIVACY_TERMS_DISABLE").ok().as_deref() == Some("1") {
        return Ok(Vec::new());
    }
    let dir = state.map(Path::to_path_buf).or_else(|| {
        env::var("SCALENS_CANONICAL_STATE_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var("XDG_STATE_HOME")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| PathBuf::from(v).join("scalens-v2"))
            })
            .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/state/scalens-v2")))
    });
    if let Some(path) = dir.map(|d| d.join("privacy-terms.txt"))
        && let Some(raw) = disk::read_regular(&path)?
    {
        return parse_terms(&String::from_utf8(raw)?);
    }
    Ok(Vec::new())
}

fn parse_terms(text: &str) -> Result<Vec<String>> {
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

pub fn brief(a: &Args) -> Result<(Value, u8)> {
    let kind = a.get("kind")?;
    if !matches!(
        kind,
        "t3-review"
            | "t3-delegate"
            | "ambition-wave"
            | "docs-only"
            | "bridge-job"
            | "codex-cell"
            | "fast-fleet"
            | "public-only"
    ) || a.files.is_empty()
    {
        return Err("provide a valid --kind and at least one brief".into());
    }
    let cfg = HygieneConfig {
        strict_public: matches!(kind, "fast-fleet" | "public-only"),
        allow_network_ip: a.has("allow-network-ip"),
        extra_terms: load_privacy_terms(a, None)?,
    };
    let mut findings = Vec::new();
    let mut scopes: Vec<(usize, PathBuf)> = Vec::new();
    for (index, file) in a.files.iter().enumerate() {
        let body = fs::read_to_string(file)?;
        findings.extend(brief::lint_configured(kind, file, &body, &cfg));
        if a.files.len() < 2 {
            continue;
        }
        for raw in scope::paths(&body)? {
            let path = canonical_scope(&raw)?;
            for (other, prior) in &scopes {
                if *other != index && scope::overlaps(&path, prior) {
                    findings.push(Diagnostic {
                        file: file.clone(),
                        rule: "disjoint-writers",
                        message: format!(
                            "{} overlaps {} in {}",
                            path.display(),
                            prior.display(),
                            a.files.get(*other).ok_or("missing brief")?
                        ),
                    });
                }
            }
            scopes.push((index, path));
        }
    }
    let code = u8::from(!findings.is_empty());
    Ok((json!({"findings":findings}), code))
}

fn visit(root: &Path, dir: &Path, inventory: &mut Inventory) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ty = entry.file_type()?;
        if ty.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some(".git" | "target" | "node_modules")
            ) {
                visit(root, &path, inventory)?;
            }
        } else if ty.is_file() && entry.file_name() != ".git" {
            if is_generated(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let mut reader = BufReader::new(fs::File::open(&path)?);
            if reader.fill_buf()?.contains(&0) {
                continue;
            }
            let mut data = Vec::new();
            reader.read_to_end(&mut data)?;
            if let Ok(text) = std::str::from_utf8(&data) {
                let name = path.strip_prefix(root)?.to_string_lossy();
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("(none)");
                inventory.add(&name, ext, text);
            }
        }
    }
    Ok(())
}

pub fn scan(a: &Args) -> Result<Value> {
    let root = fs::canonicalize(a.get("project")?)?;
    let mut inventory = Inventory::default();
    visit(&root, &root, &mut inventory)?;
    let mut fixes = Vec::new();
    if disk::git_root(&root)?.is_some() {
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "log",
                "--all",
                "-n",
                "20",
                "-i",
                "-E",
                "--grep=fix|bug",
                "--format=%h %s",
                "--",
                ".",
            ])
            .output()?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        fixes = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
    }
    Ok(serde_json::to_value(inventory.report(fixes))?)
}

use super::{Result, args::Args, disk};
use scalens_core::domain::{migration, mutate};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

type Files = BTreeMap<PathBuf, Vec<u8>>;
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn safe(root: &Path, rel: &Path) -> Result<PathBuf> {
    let mut p = root.to_path_buf();
    for part in rel.components() {
        let Component::Normal(s) = part else {
            return Err("non-local file name".into());
        };
        p.push(s);
        if p.is_symlink() {
            return Err(format!("refusing symlink {}", p.display()).into());
        }
    }
    Ok(p)
}

fn collect(source: &Path, rel: &Path, files: &mut Files) -> Result<()> {
    for entry in fs::read_dir(source.join(rel))? {
        let entry = entry?;
        let child = rel.join(entry.file_name());
        if child == Path::new("AGENTS.md") || entry.file_name() == ".git" {
            continue;
        }
        if child.to_str().is_none() {
            return Err("non-UTF-8 engineering file name".into());
        }
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect(source, &child, files)?;
        } else if ty.is_file() {
            files.insert(
                Path::new("docs/engineering").join(&child),
                fs::read(entry.path())?,
            );
        } else {
            return Err(format!("unsupported engineering source {}", child.display()).into());
        }
    }
    Ok(())
}

fn source_dir(a: &Args, key: &str) -> Result<Option<PathBuf>> {
    a.opt(key)
        .map(|p| {
            let dir = Path::new(p).canonicalize()?;
            if !dir.is_dir() {
                return Err(format!("{key} must name a directory").into());
            }
            Ok(dir)
        })
        .transpose()
}

struct Plan {
    root: PathBuf,
    git: Option<PathBuf>,
    backup: PathBuf,
    files: Files,
    layout: &'static str,
    detected: Value,
}

fn backup_dir(root: &Path, anchor: &Path, a: &Args) -> Result<PathBuf> {
    let default = disk::parent(anchor)
        .join(".scalens-backups")
        .join(digest(root.as_os_str().as_encoded_bytes()));
    let backup = disk::resolved(a.opt("backup-dir").map(Path::new).unwrap_or(&default))?;
    if backup.starts_with(anchor)
        || backup.components().any(|c| c == Component::ParentDir)
        || disk::git_root(
            &backup
                .ancestors()
                .find(|p| p.is_dir())
                .ok_or("invalid backup directory")?
                .canonicalize()?,
        )?
        .is_some()
    {
        return Err("backup directory must be outside project and Git worktrees".into());
    }
    Ok(backup)
}
fn guides(dir: Option<&Path>, root: &Path, files: &mut Files) -> Result<Option<String>> {
    let Some(dir) = dir else {
        return Ok(None);
    };
    let nested = dir.join("docs/engineering");
    let source = if nested.is_dir() {
        nested.as_path()
    } else {
        dir
    };
    if root.join("docs/engineering").starts_with(source) && root.join("docs/engineering") != source
    {
        return Err("engineering source contains the destination".into());
    }
    collect(source, Path::new(""), files)?;
    disk::read(&dir.join("AGENTS.md"))?
        .map(String::from_utf8)
        .transpose()
        .map_err(Into::into)
}

fn find_cargo(root: &Path, rel: &Path, depth: u8, manifests: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let name = entry.file_name();
        let ty = entry.file_type()?;
        if ty.is_file() && name == "Cargo.toml" {
            manifests.push(rel.join(name));
        } else if depth > 0
            && ty.is_dir()
            && !matches!(
                name.to_str(),
                Some(
                    ".git"
                        | "target"
                        | "node_modules"
                        | "tests"
                        | "fixtures"
                        | "archive"
                        | "examples"
                        | "testdata"
                )
            )
        {
            find_cargo(root, &rel.join(name), depth - 1, manifests)?;
        }
    }
    Ok(())
}

fn cargo_manifests(root: &Path) -> Result<Vec<PathBuf>> {
    let mut manifests = Vec::new();
    find_cargo(root, Path::new(""), 3, &mut manifests)?;
    manifests.sort_unstable_by(|left, right| left.as_os_str().cmp(right.as_os_str()));
    Ok(manifests)
}

fn add_agents(root: &Path, mut agents: String, files: &mut Files, ironclad: bool) -> Result<()> {
    if ironclad {
        let manifest = Path::new("mutants.json");
        let existing = disk::read_regular(&safe(root, manifest)?)?;
        files.insert(
            manifest.into(),
            existing.unwrap_or_else(|| mutate::STARTER_MANIFEST.as_bytes().to_vec()),
        );
        files.insert(
            "docs/engineering/IRONCLAD_GATE.md".into(),
            mutate::IRONCLAD_CHECKLIST.as_bytes().to_vec(),
        );
        agents = mutate::ironclad_agents(&agents)?;
    }
    files.insert("AGENTS.md".into(), agents.into_bytes());
    Ok(())
}

fn prepare(root: PathBuf, a: &Args, ironclad: bool) -> Result<Plan> {
    let git = disk::git_root(&root)?;
    let backup = backup_dir(&root, git.as_deref().unwrap_or(&root), a)?;
    let engineering = source_dir(a, "engineering-dir")?;
    let kit = source_dir(a, "fplint-dir")?;
    let mut files = Files::new();
    let guidance = guides(engineering.as_deref(), &root, &mut files)?;
    let standalone = Path::new("docs/engineering/RUST_FPLINT_RULES.md");
    let local = safe(&root, standalone)?.is_file();
    if local {
        files.insert(standalone.into(), fs::read(root.join(standalone))?);
    }
    let old = disk::read(&safe(&root, Path::new("AGENTS.md"))?)?;
    let agents = std::str::from_utf8(old.as_deref().unwrap_or_default())?;
    let rules = kit
        .as_ref()
        .map(|dir| fs::read_to_string(dir.join("AGENTS.md")))
        .transpose()?;
    let cargo_manifests = cargo_manifests(&root)?;
    let rust = ironclad || !cargo_manifests.is_empty() || a.has("rust-first") || kit.is_some();
    let (body, layout) = migration::agents(
        agents,
        rust,
        local || files.contains_key(standalone),
        rules.as_deref(),
        guidance.as_deref(),
    )?;
    add_agents(&root, body, &mut files, ironclad)?;
    if rust {
        let clippy = match &kit {
            Some(dir) => fs::read(dir.join("clippy.toml"))?,
            None => include_bytes!("../../../../clippy.toml").to_vec(),
        };
        files.insert("clippy.toml".into(), clippy);
    }
    let hashes: BTreeMap<_, _> = files.iter().map(|(p, b)| (p, digest(b))).collect();
    let lock = json!({"version":1,"files":hashes,"provenance":{"project":root,"git_root":git,"engineering_dir":engineering,"fplint_dir":kit}});
    files.insert(
        ".scalens/discipline.lock.json".into(),
        serde_json::to_vec_pretty(&lock)?,
    );
    let detected = json!({"cargo":!cargo_manifests.is_empty(),"cargo_manifests":serde_json::to_value(&cargo_manifests)?,"agents":old.is_some(),"engineering":root.join("docs/engineering").is_dir(),"clippy":root.join("clippy.toml").is_file(),"standalone":local});
    Ok(Plan {
        root,
        git,
        backup,
        files,
        layout,
        detected,
    })
}

struct Change {
    path: PathBuf,
    old: Option<Vec<u8>>,
    backup: Option<PathBuf>,
    new: Vec<u8>,
}

fn managed_digests(root: &Path) -> Result<BTreeMap<String, String>> {
    let lock_path = safe(root, Path::new(".scalens/discipline.lock.json"))?;
    let Some(raw) = disk::read(&lock_path)? else {
        return Ok(BTreeMap::new());
    };
    let doc: Value = serde_json::from_slice(&raw)?;
    let mut map = BTreeMap::new();
    if let Some(files) = doc.get("files").and_then(Value::as_object) {
        for (k, v) in files {
            if let Some(hash) = v.as_str() {
                map.insert(k.clone(), hash.to_owned());
            }
        }
    }
    Ok(map)
}

fn changes(plan: &mut Plan) -> Result<Vec<Change>> {
    let managed = managed_digests(&plan.root)?;
    let mut result = Vec::new();
    for (rel, new) in std::mem::take(&mut plan.files) {
        let path = safe(&plan.root, &rel)?;
        let old = disk::read(&path)?;
        if old.as_ref() == Some(&new) {
            continue;
        }
        if let Some(existing) = &old {
            let rel_str = rel.to_string_lossy();
            let is_guidance = rel.starts_with("docs/engineering");
            if is_guidance && managed.get(rel_str.as_ref()) != Some(&digest(existing)) {
                return Err(format!(
                    "conflict: local or unmanaged edits in {rel_str}; reconcile before applying"
                )
                .into());
            }
        }
        let backup = old
            .as_ref()
            .map(|v| safe(&plan.backup, &PathBuf::from(digest(v)).join(&rel)))
            .transpose()?;
        result.push(Change {
            path,
            old,
            backup,
            new,
        });
    }
    Ok(result)
}

fn apply(items: &[Change]) -> Result<()> {
    for c in items {
        if let (Some(old), Some(target)) = (&c.old, &c.backup) {
            match disk::read(target)? {
                Some(existing) if existing != *old => {
                    return Err(format!("backup conflict {}", target.display()).into());
                }
                Some(_) => (),
                None => disk::replace(target, old)?,
            }
        }
    }
    // Write the receipt last, so an interrupted migration can be replayed.
    for c in items
        .iter()
        .filter(|c| !c.path.ends_with(".scalens/discipline.lock.json"))
        .chain(
            items
                .iter()
                .filter(|c| c.path.ends_with(".scalens/discipline.lock.json")),
        )
    {
        if disk::read(&c.path)? != c.old {
            return Err(format!("file changed during planning: {}", c.path.display()).into());
        }
        disk::replace(&c.path, &c.new)?;
    }
    Ok(())
}

pub fn run(a: &Args) -> Result<Value> {
    let ironclad = match a.opt("profile").unwrap_or("standard") {
        "standard" => false,
        "ironclad" => true,
        _ => return Err("expected --profile standard or ironclad".into()),
    };
    let root = fs::canonicalize(a.get("project")?)?;
    if !root.is_dir() {
        return Err("project must be a directory".into());
    }
    let _lock = if a.has("apply") {
        Some(disk::lock(&root)?)
    } else {
        None
    };
    let mut plan = prepare(root, a, ironclad)?;
    let items = changes(&mut plan)?;
    let actions:Vec<_>=items.iter().map(|c|json!({"path":c.path,"old_sha256":c.old.as_deref().map(digest),"new_sha256":digest(&c.new),"backup":c.backup})).collect();
    if a.has("apply") {
        apply(&items)?;
    }
    Ok(
        json!({"applied":a.has("apply"),"git_root":plan.git,"backup_dir":plan.backup,"detected":plan.detected,"layout":plan.layout,"actions":actions}),
    )
}

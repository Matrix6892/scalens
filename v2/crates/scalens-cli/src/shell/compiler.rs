use super::{Result, args::Args, disk, inspect, memory::read_events};
use scalens_core::domain::{
    brief,
    compiler::{Evidence, Tool, ToolManifest, ToolSuggestion, VerdictDefect},
    hygiene::HygieneConfig,
    rules::{self, Rule, RuleManifest, Scope},
};
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub fn registry(a: &Args, state: Option<&Path>) -> Result<Option<PathBuf>> {
    let dir = a
        .opt("registry")
        .map(PathBuf::from)
        .or_else(|| state.map(|s| s.join("registry")));
    if let Some(path) = &dir {
        disk::check_path(path)?;
        if path.try_exists()? && !path.is_dir() {
            return Err("expected registry directory".into());
        }
    }
    Ok(dir)
}

pub fn tools(dir: Option<&Path>) -> Result<Vec<Tool>> {
    let Some(dir) = dir else {
        return Ok(Vec::new());
    };
    let Some(raw) = disk::read_regular(&dir.join("tools.json"))? else {
        return Ok(Vec::new());
    };
    let manifest: ToolManifest = serde_json::from_slice(&raw)?;
    Ok(manifest.into_tools())
}

fn rule_list(dir: Option<&Path>) -> Result<Vec<Rule>> {
    let Some(dir) = dir else {
        return Ok(Vec::new());
    };
    let Some(raw) = disk::read_regular(&dir.join("rules.json"))? else {
        return Ok(Vec::new());
    };
    let manifest: RuleManifest = serde_json::from_slice(&raw)?;
    Ok(manifest.into_rules())
}

fn executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn binary_present(binary: &str) -> bool {
    let path = Path::new(binary);
    if path.is_absolute() {
        return executable(path);
    }
    path.components().count() == 1
        && env::var_os("PATH")
            .is_some_and(|paths| env::split_paths(&paths).any(|dir| executable(&dir.join(path))))
}

pub fn suggest(evidence: &Evidence, tools: &[Tool]) -> Vec<ToolSuggestion> {
    let present = tools
        .iter()
        .filter(|t| binary_present(&t.binary))
        .map(|t| t.binary.as_str())
        .collect();
    evidence.suggest(tools, &present)
}

fn defect_text<'a>(value: &'a Value, fragments: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => fragments.push(text),
        Value::Array(items) => {
            for item in items {
                defect_text(item, fragments);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                fragments.push(key);
                defect_text(value, fragments);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn verdict_defects(source: &str, verdict: &Value) -> Option<Vec<VerdictDefect>> {
    let mut found = false;
    let mut defects = Vec::new();
    for key in ["p0_bugs", "p1_notes", "findings", "defects"] {
        let Some(items) = verdict.get(key) else { continue };
        found = true;
        for (index, item) in items.as_array().into_iter().flatten().enumerate() {
            let is_p0 = key == "p0_bugs"
                || ["severity", "priority"].iter().any(|field| {
                    item.get(field).and_then(Value::as_str).is_some_and(|v| v.eq_ignore_ascii_case("p0"))
                });
            let mut fragments = Vec::new();
            defect_text(item, &mut fragments);
            let id = format!("{key}:{index}");
            // Keep fragments separate so a pattern cannot span two JSON fields.
            defects.extend(fragments.into_iter().map(|text| VerdictDefect {
                source: source.into(),
                id: id.clone(),
                text: text.into(),
                is_p0,
            }));
        }
    }
    found.then_some(defects)
}

fn scan_verdicts(dir: &Path, depth: u8, evidence: &mut Evidence) -> Result<usize> {
    let mut scanned = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        let path = entry.path();
        disk::check_path(&path)?;
        if ty.is_dir() && depth > 0 {
            scanned += scan_verdicts(&path, depth - 1, evidence)?;
        } else if ty.is_file() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".json") && (name.contains("verdict") || name.contains("audit")) {
                let raw = disk::read_regular(&path)?.ok_or("verdict disappeared during scan")?;
                let value = serde_json::from_slice(&raw)?;
                if let Some(defects) = verdict_defects(&path.to_string_lossy(), &value) {
                    evidence.verdict(&defects);
                    scanned += 1;
                }
            }
        }
    }
    Ok(scanned)
}

pub fn tool(a: &Args) -> Result<Value> {
    let state = disk::state_root(a.get("state-dir")?)?;
    let registry = registry(a, Some(&state))?;
    let events = read_events(&state)?;
    let mut evidence = Evidence::default();
    evidence.events(&events);
    let scanned = if let Some(raw) = a.opt("verdicts-dir") {
        let dir = Path::new(raw);
        disk::check_path(dir)?;
        scan_verdicts(dir, 4, &mut evidence)?
    } else {
        0
    };
    Ok(
        json!({"scanned_events":events.len(), "scanned_verdicts":scanned,
        "suggestions":suggest(&evidence, &tools(registry.as_deref())?)}),
    )
}

pub fn audit(a: &Args) -> Result<Value> {
    let state = disk::state_root(a.get("state-dir")?)?;
    let registry = registry(a, Some(&state))?;
    let release = a
        .opt("new-release")
        .map(|s| {
            s.split_once(':')
                .filter(|(model, rel)| !model.trim().is_empty() && !rel.trim().is_empty())
                .ok_or("expected --new-release MODEL:RELEASE")
        })
        .transpose()?;
    Ok(serde_json::to_value(rules::audit(
        &rule_list(registry.as_deref())?,
        &read_events(&state)?,
        release,
    ))?)
}

pub fn compile(a: &Args) -> Result<(Value, u8)> {
    let model = a.get("model")?;
    if model.trim().is_empty() {
        return Err("empty --model".into());
    }
    let state = a.opt("state-dir").map(disk::state_root).transpose()?;
    let registry = registry(a, state.as_deref())?;
    let scope = Scope {
        model: Some(model.into()),
        coordinator: a.opt("coordinator").map(str::to_owned),
        release: a.opt("release").map(str::to_owned),
        effort: a.opt("effort").map(str::to_owned),
        task_class: a.opt("task-class").map(str::to_owned),
        domain: a.opt("domain").map(str::to_owned),
    };
    let base = a
        .opt("base-brief")
        .map(|file| -> Result<_> {
            Ok(disk::read_regular(Path::new(file))?.ok_or("missing base brief")?)
        })
        .transpose()?
        .map(String::from_utf8)
        .transpose()?
        .unwrap_or_default();
    let budget = a.opt("max-tokens").unwrap_or("250").parse()?;
    let tools = tools(registry.as_deref())?;
    let rules = rule_list(registry.as_deref())?;
    let compiled = rules::compile(&tools, &rules, &scope, &base, budget);
    finish_compile(a, state.as_deref(), &compiled, model)
}

fn lint_compiled(
    a: &Args,
    state: Option<&Path>,
    body: &str,
    model: &str,
) -> Result<(Vec<brief::Diagnostic>, bool)> {
    let lower = model.to_ascii_lowercase();
    let codex = ["astra", "sol", "luna", "terra", "codex"].iter().any(|m| lower.contains(m));
    let fast = ["deepseek", "-free", "big-pickle", "muse", "contributor", "flint", "mimo"]
        .iter()
        .any(|m| lower.contains(m));
    let kind = a.opt("kind").or(fast.then_some("fast-fleet")).or(codex.then_some("t3-delegate"));
    if kind.is_some_and(|k| {
        !matches!(
            k,
            "t3-delegate" | "t3-review" | "ambition-wave" | "bridge-job"
                | "codex-cell" | "docs-only" | "fast-fleet" | "public-only"
        )
    }) {
        return Err("invalid --kind".into());
    }
    let cfg = HygieneConfig {
        strict_public: fast || matches!(kind, Some("fast-fleet" | "public-only")),
        allow_network_ip: a.has("allow-network-ip"),
        extra_terms: inspect::load_privacy_terms(a, state)?,
    };
    let mut findings =
        kind.map_or_else(Vec::new, |k| brief::lint_configured(k, "compiled brief", body, &cfg));
    let neutral = "codex-neutral-qa-phrasing";
    if codex
        && !findings.iter().any(|f| f.rule == neutral)
        && !matches!(kind, Some("t3-delegate" | "t3-review" | "ambition-wave"))
    {
        findings.extend(
            brief::lint_configured("t3-delegate", "compiled brief", body, &cfg)
                .into_iter()
                .filter(|f| f.rule == neutral),
        );
    }
    let blocked = findings.iter().any(|f| {
        matches!(f.rule, "codex-neutral-qa-phrasing" | "pragmatic-pii-hygiene" | "receiver-first-hygiene")
    }) || (a.has("kind") && !findings.is_empty());
    Ok((findings, blocked))
}

fn finish_compile(
    a: &Args,
    state: Option<&Path>,
    compiled: &rules::Compiled,
    model: &str,
) -> Result<(Value, u8)> {
    let body = &compiled.compiled_markdown;
    let (findings, blocked) = lint_compiled(a, state, body, model)?;
    if let Some(file) = a.opt("out") {
        let path = Path::new(file);
        disk::check_path(path)?;
        let output = disk::resolved(path)?;
        if state.is_some_and(|s| output.starts_with(s)) {
            return Err("refusing to write brief inside --state-dir".into());
        }
        if !blocked {
            disk::replace(&output, body.as_bytes())?;
        }
    }
    let mut response = serde_json::to_value(compiled)?;
    response
        .as_object_mut()
        .ok_or("expected compiled brief object")?
        .insert("lint_findings".into(), json!(findings));
    Ok((response, u8::from(blocked)))
}

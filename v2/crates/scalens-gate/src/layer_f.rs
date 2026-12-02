use crate::at;
use crate::{
    Checks, Context, Result, cargo, digest,
    source::{workspace_digest, workspace_files},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
    process::Output,
};

#[cfg(test)]
mod probes;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mutant {
    id: String,
    file: PathBuf,
    from: String,
    to: String,
    probe: String,
    #[serde(default)]
    cli: bool,
    #[serde(default = "one")]
    matches: usize,
    #[serde(default)]
    index: usize,
}

fn one() -> usize {
    1
}

impl Mutant {
    fn edit(&self, text: &str) -> Result<String> {
        let core = Path::new("crates/scalens-core/src");
        let cli = Path::new("crates/scalens-cli/src");
        if !self
            .file
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
            || self.file.extension().and_then(|ext| ext.to_str()) != Some("rs")
            || !(self.file.starts_with(core) || self.file.starts_with(cli) && self.cli)
            || [&self.from, &self.to]
                .iter()
                .any(|s| s.trim().is_empty() || s.contains(['\r', '\n']))
            || self.from == self.to
        {
            return Err(format!("invalid mutation {}", self.id).into());
        }
        let offsets: Vec<_> = text
            .match_indices(&self.from)
            .filter_map(|(start, _)| {
                let end = start + self.from.len();
                let prefix = text[..start].rsplit('\n').next()?;
                let suffix = text[end..].split('\n').next()?;
                (prefix.trim().is_empty() && suffix.trim().is_empty()).then_some(start)
            })
            .collect();
        if offsets.len() != self.matches || self.index >= offsets.len() {
            return Err(format!(
                "{} expected {} source matches at index {}, found {}",
                self.id,
                self.matches,
                self.index,
                offsets.len()
            )
            .into());
        }
        let start = *offsets
            .get(self.index)
            .ok_or("mutation index out of range")?;
        let mut changed = text.to_owned();
        changed.replace_range(start..start + self.from.len(), &self.to);
        Ok(changed)
    }
}

fn copy_workspace(source: &Path, copy: &Path) -> Result<()> {
    for file in workspace_files(source, |_| {})? {
        let dest = copy.join(&file);
        fs::create_dir_all(dest.parent().ok_or("workspace file without parent")?)?;
        fs::copy(source.join(file), dest)?;
    }
    Ok(())
}

fn build(copy: &Path, target: &Path, args: &[&str]) -> Result<Output> {
    Ok(cargo(copy)
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_PROFILE_DEV_INCREMENTAL", "true")
        .env("CARGO_PROFILE_TEST_INCREMENTAL", "true")
        .args(args)
        .output()?)
}

struct Binaries {
    test: PathBuf,
    cli: PathBuf,
}

#[allow(
    clippy::too_many_lines,
    reason = "one Cargo invocation contract with its artifact and error decoding"
)]
fn artifacts(
    copy: &Path,
    target: &Path,
    cli: bool,
) -> Result<std::result::Result<Binaries, Value>> {
    let commands = [
        (
            "targeted_gate",
            &[
                "test",
                "--locked",
                "-p",
                "scalens-gate",
                "--bin",
                "scalens-gate",
                "--no-run",
                "--message-format=json",
            ][..],
        ),
        (
            "cli",
            &[
                "build",
                "--locked",
                "-p",
                "scalens-cli",
                "--bin",
                "scalens-v2",
            ][..],
        ),
    ];
    let mut test = None;
    for (name, args) in commands.into_iter().take(if cli { 2 } else { 1 }) {
        let output = build(copy, target, args)?;
        if !output.status.success() {
            let diagnostics: Vec<_> = std::str::from_utf8(&output.stdout)?
                .lines()
                .filter_map(|line| {
                    let item: Value = serde_json::from_str(line).ok()?;
                    let message = at(&item, "/message");
                    (at(message, "/level") == "error").then(|| at(message, "/message").clone())
                })
                .collect();
            return Ok(Err(
                json!({"stage":name,"exit_code":output.status.code(),"compiler_errors":diagnostics}),
            ));
        }
        if name == "targeted_gate" {
            test = std::str::from_utf8(&output.stdout)?
                .lines()
                .find_map(|line| {
                    let item: Value = serde_json::from_str(line).ok()?;
                    if at(&item, "/reason") == "compiler-artifact"
                        && at(&item, "/target/name") == "scalens-gate"
                        && at(&item, "/profile/test") == true
                    {
                        return at(&item, "/executable").as_str().map(PathBuf::from);
                    }
                    None
                });
        }
    }
    Ok(Ok(Binaries {
        test: test.ok_or("Cargo did not report targeted gate test executable")?,
        cli: target.join("debug/scalens-v2"),
    }))
}

fn probe(bins: &Binaries, spec: &Mutant, scratch: &Path) -> Result<Value> {
    let output = std::process::Command::new(&bins.test)
        .current_dir(scratch)
        .env("SCALENS_GATE_MUTATION_PROBE", &spec.probe)
        .env("SCALENS_GATE_MUTATION_BIN", &bins.cli)
        .args(["--exact", "layer_f::probes::mutation_oracle", "--nocapture"])
        .output()?;
    let stdout = std::str::from_utf8(&output.stdout)?;
    let marker = format!("scalens-gate oracle {}:", spec.probe);
    let expected = stdout.lines().find_map(|line| line.strip_prefix(&marker));
    let exit = output.status.code();
    let status = match (exit, expected) {
        (Some(0), Some(" pass")) => "passed",
        (Some(101), Some(" falsified")) => "detected",
        _ => "probe_error",
    };
    Ok(json!({"status":status,"exit_code":exit,"probe":spec.probe}))
}

#[allow(
    clippy::too_many_lines,
    reason = "keep the control, mutation loop, and restoration check in execution order"
)]
pub fn run(context: &Context) -> Result<Checks> {
    let copy = context.scratch()?.join("mutation-workspace");
    let target = context.scratch()?.join("mutation-target");
    copy_workspace(&context.repo, &copy)?;
    let source_hash = workspace_digest(&copy, |_| {})?;
    let manifest = copy.join("crates/scalens-gate/mutants.json");
    let bytes = fs::read(manifest)?;
    let mutants: Vec<Mutant> = serde_json::from_slice(&bytes)?;
    if mutants.len() < 16 {
        return Err("mutation manifest must contain at least 16 variants".into());
    }
    let mut ids = BTreeSet::new();
    for m in &mutants {
        if m.id.is_empty() || !ids.insert(&m.id) {
            return Err(format!("duplicate or empty mutant id {}", m.id).into());
        }
        m.edit(&fs::read_to_string(copy.join(&m.file))?)?;
    }
    let clean = artifacts(&copy, &target, true)?
        .map_err(|detail| format!("clean build failed: {detail}"))?;
    let mut checks = Checks::default();
    let mut controls = Vec::new();
    for spec in &mutants {
        let result = probe(&clean, spec, context.scratch()?)?;
        checks.check(
            at(&result, "/status") == "passed",
            "mutation.clean_control",
            || json!({"id":spec.id,"result":result}),
        );
        controls.push(result);
    }
    let false_positives = controls
        .iter()
        .filter(|r| at(r, "/status") == "detected")
        .count();
    let control_errors = controls
        .iter()
        .filter(|r| at(r, "/status") == "probe_error")
        .count();
    let mut variants = Vec::new();
    let mut detected = 0;
    if false_positives + control_errors == 0 {
        for spec in &mutants {
            let file = copy.join(&spec.file);
            let original = fs::read_to_string(&file)?;
            let mutation = spec.edit(&original)?;
            fs::write(&file, &mutation)?;
            let result = artifacts(&copy, &target, spec.cli);
            fs::write(&file, original)?;
            let result = match result? {
                Ok(bins) => probe(&bins, spec, context.scratch()?)?,
                Err(build) => json!({"status":"build_error","build":build}),
            };
            let killed = at(&result, "/status") == "detected";
            detected += usize::from(killed);
            checks.check(
                killed,
                "mutation.detected",
                || json!({"id":spec.id,"result":result}),
            );
            variants.push(
                json!({"id":spec.id,"source_sha256":digest(mutation.as_bytes()),"result":result}),
            );
        }
    }
    if workspace_digest(&copy, |_| {})? != source_hash {
        return Err("scratch workspace was not restored after mutation".into());
    }
    let build_errors = variants
        .iter()
        .filter(|row| at(row, "/result/status") == "build_error")
        .count();
    checks.details = json!({"build_errors":build_errors,"total":mutants.len(),"detected":detected,"missed":variants.len()-detected,
        "unrun":mutants.len()-variants.len(),"false_positives":false_positives,"control_errors":control_errors,
        "manifest_sha256":digest(&bytes),"clean_workspace_sha256":source_hash,
        "controls":controls,"variants":variants});
    Ok(checks)
}

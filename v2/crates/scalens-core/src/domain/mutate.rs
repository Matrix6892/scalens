use super::types::{InputDigest, ReceiptDigest, ToolDigest};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(try_from = "RawMutantManifest")]
pub struct MutantManifest(Vec<MutantVariant>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMutantManifest {
    version: u32,
    variants: Vec<MutantVariant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutantVariant {
    pub id: String,
    pub file: String,
    pub target: String,
    pub replacement: String,
    #[serde(default)]
    pub allow_compile_error: bool,
    pub expect_failure_contains: Option<String>,
}

impl TryFrom<RawMutantManifest> for MutantManifest {
    type Error = String;

    fn try_from(raw: RawMutantManifest) -> Result<Self, String> {
        if raw.version != 1 || raw.variants.is_empty() {
            return Err("expected version 1 with at least one variant".into());
        }
        let mut ids = BTreeSet::new();
        for variant in &raw.variants {
            if variant.id.trim().is_empty() || !ids.insert(&variant.id) {
                return Err(format!("empty or duplicate variant ID {:?}", variant.id));
            }
            if variant.file.contains(['\\', ':', '\0'])
                || variant
                    .file
                    .split('/')
                    .any(|part| matches!(part, "" | "." | ".."))
            {
                return Err(format!("{}: invalid repository-relative file", variant.id));
            }
            if variant.target.is_empty() || variant.target == variant.replacement {
                return Err(format!(
                    "{}: expected a nonempty target and a distinct replacement",
                    variant.id
                ));
            }
            if variant.expect_failure_contains.as_deref().is_some_and(|text| text.trim().is_empty()) {
                return Err(format!("{}: expected a nonempty failure signal", variant.id));
            }
        }
        Ok(Self(raw.variants))
    }
}

impl MutantManifest {
    pub fn variants(&self) -> &[MutantVariant] {
        &self.0
    }
}

fn unique_offset(source: &str, target: &str) -> Result<usize, &'static str> {
    let missing = "target has no matches";
    let first_char = target.chars().next().ok_or(missing)?;
    let start = source.find(target).ok_or(missing)?;
    // Advance one character so overlapping matches also count.
    if source[start + first_char.len_utf8()..].contains(target) {
        return Err("target has multiple matches");
    }
    Ok(start)
}

pub fn apply_variant(source: &str, variant: &MutantVariant) -> Result<String, String> {
    let start =
        unique_offset(source, &variant.target).map_err(|err| format!("{}: {err}", variant.id))?;
    let mut patched = source.to_owned();
    patched.replace_range(start..start + variant.target.len(), &variant.replacement);
    Ok(patched)
}

pub struct MutationProvenance {
    pub argv: Vec<String>,
    pub expect_failure_contains: Option<String>,
    pub manifest_sha256: InputDigest,
    pub source_sha256: InputDigest,
    pub tool: String,
    pub tool_sha256: ToolDigest,
}

pub struct VariantRun {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub patched_sha256: InputDigest,
}

#[derive(Deserialize)]
struct GateVerdict {
    version: u32,
    passed: bool,
    exit_code: i32,
    setup_error: Option<String>,
    layers: Option<BTreeMap<String, GateLayer>>,
}
#[derive(Deserialize)]
struct GateLayer {
    passed: bool,
    setup_error: Option<String>,
    report: Option<GateReport>,
}
#[derive(Deserialize)]
struct GateReport {
    failures: Vec<GateFailure>,
}
#[derive(Deserialize)]
struct GateFailure { outcome: String }
#[derive(Deserialize)]
struct CargoMessage { reason: String, message: CargoDiagnostic }
#[derive(Deserialize)]
struct CargoDiagnostic { level: String }

pub fn gate_setup_error(exit: i32, stdout: &str) -> Option<String> {
    let verdict: GateVerdict = serde_json::from_str(stdout).ok()?;
    if verdict.version != 1 || (verdict.setup_error.is_none() && verdict.layers.is_none()) {
        return None;
    }
    if let Some(error) = verdict.setup_error {
        return Some(error);
    }
    let layers = verdict.layers.iter().flat_map(|layers| layers.values());
    if let Some(error) = layers.clone().find_map(|layer| layer.setup_error.as_ref()) {
        return Some(error.clone());
    }
    match (exit, verdict.exit_code, verdict.passed) {
        (0, 0, true) => None,
        (1, 1, false) if layers.filter(|layer| !layer.passed)
            .filter_map(|layer| layer.report.as_ref()).flat_map(|report| &report.failures)
            .any(|failure| failure.outcome == "falsified_honest") => None,
        _ => Some("scalens-gate did not report a matching, witnessed verdict".into()),
    }
}

fn compile_error(run: &VariantRun) -> bool {
    let mut lines = run.stdout.lines().chain(run.stderr.lines());
    let test_failed = lines.clone().any(|line| line.starts_with("test result: FAILED."));
    lines.any(|line| {
        line.starts_with("error: could not compile ") || line.starts_with("error: aborting due to ")
            || serde_json::from_str::<CargoMessage>(line).is_ok_and(|msg| {
                msg.reason == "compiler-message" && msg.message.level == "error"
            })
            || (!test_failed && line.strip_prefix("error[E").is_some_and(|tail| {
                let bytes = tail.as_bytes();
                bytes.get(..4).is_some_and(|code| code.iter().all(u8::is_ascii_digit))
                    && bytes.get(4..7) == Some(b"]: ")
            }))
    })
}

#[derive(PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum VariantStatus {
    Detected,
    Missed,
    CompileError,
    #[serde(skip)]
    SetupError(String),
}

fn classify(variant: &MutantVariant, run: &VariantRun, expected: Option<&str>) -> VariantStatus {
    if let Some(error) = gate_setup_error(run.exit_code, &run.stdout) {
        return VariantStatus::SetupError(error);
    }
    if matches!(run.exit_code, 0 | 126 | 127) {
        return VariantStatus::Missed;
    }
    if !variant.allow_compile_error && compile_error(run) {
        return VariantStatus::CompileError;
    }
    if [expected, variant.expect_failure_contains.as_deref()]
        .into_iter()
        .flatten()
        .all(|signal| run.stdout.contains(signal) || run.stderr.contains(signal))
    {
        VariantStatus::Detected
    } else {
        VariantStatus::Missed
    }
}

// Sorted keys define the compact JSON payload covered by the receipt digest.
#[derive(Serialize)]
struct VariantResult {
    detected: bool,
    exit_code: i32,
    file: String,
    id: String,
    patched_sha256: InputDigest,
    status: VariantStatus,
}

impl VariantResult {
    fn new(variant: MutantVariant, run: VariantRun, expected: Option<&str>) -> Result<Self, String> {
        let status = classify(&variant, &run, expected);
        if let VariantStatus::SetupError(error) = status {
            return Err(format!("{}: checker setup failed: {error}", variant.id));
        }
        Ok(Self {
            detected: status == VariantStatus::Detected,
            exit_code: run.exit_code,
            file: variant.file,
            id: variant.id,
            patched_sha256: run.patched_sha256,
            status,
        })
    }
}

#[derive(Serialize)]
struct MutationSummary {
    argv: Vec<String>,
    clean_exit: i32,
    clean_passed: bool,
    detected: u32,
    detection_rate: f64,
    expect_failure_contains: Option<String>,
    kind: &'static str,
    manifest_sha256: InputDigest,
    missed: Vec<String>,
    passed: bool,
    source_sha256: InputDigest,
    tool: String,
    tool_sha256: ToolDigest,
    total: u32,
    variants: Vec<VariantResult>,
    version: u32,
}

#[derive(Serialize)]
pub struct MutationReport {
    #[serde(flatten)]
    summary: MutationSummary,
    receipt_sha256: ReceiptDigest,
}

impl MutationReport {
    pub fn seal(
        provenance: MutationProvenance,
        manifest: MutantManifest,
        clean_exit: i32,
        runs: Vec<VariantRun>,
    ) -> Result<Self, String> {
        let clean_passed = clean_exit == 0;
        let total = manifest.variants().len();
        if runs.len() != if clean_passed { total } else { 0 } {
            return Err("variant exits do not match the clean control and manifest".into());
        }
        let variants: Vec<_> = manifest
            .0
            .into_iter()
            .zip(runs)
            .map(|(variant, run)| VariantResult::new(variant, run, provenance.expect_failure_contains.as_deref()))
            .collect::<Result<_, _>>()?;
        let missed: Vec<_> = variants.iter().filter(|r| !r.detected).map(|r| r.id.clone()).collect();
        let count = |n: usize| u32::try_from(n).map_err(|e| e.to_string());
        let detected = count(variants.len() - missed.len())?;
        let total = count(total)?;
        let summary = MutationSummary {
            argv: provenance.argv,
            clean_exit,
            clean_passed,
            detected,
            detection_rate: f64::from(detected) / f64::from(total),
            expect_failure_contains: provenance.expect_failure_contains,
            kind: "mutation_coverage",
            manifest_sha256: provenance.manifest_sha256,
            passed: clean_passed && missed.is_empty(),
            missed,
            source_sha256: provenance.source_sha256,
            tool: provenance.tool,
            tool_sha256: provenance.tool_sha256,
            total,
            variants,
            version: 1,
        };
        let bytes = serde_json::to_vec(&summary).map_err(|e| e.to_string())?;
        Ok(Self {
            summary,
            receipt_sha256: ReceiptDigest::hash(&bytes),
        })
    }

    pub fn passed(&self) -> bool {
        self.summary.passed
    }
}

pub const STARTER_MANIFEST: &str = "{\n  \"version\": 1,\n  \"variants\": []\n}\n";

pub const IRONCLAD_CHECKLIST: &str = r#"# Ironclad verification

- [ ] A. Verify pinned fplint v0.3, including pure-domain checks.
- [ ] B. Validate input invariants with checked `try_from` deserialization.
- [ ] C. Check type boundaries with `compile_fail` doctests.
- [ ] D. Check properties with `proptest` and retain regression cases.
- [ ] E. Check reachable states with breadth-first search (BFS) and run deterministic simulation tests (DST).
- [ ] F. Populate `mutants.json` with version 1 variants containing `id`, `file`,
  `target`, and `replacement`. Give each variant a unique ID, a repository-relative
  file, and a target that occurs exactly once in the clean source.
  Use `expect_failure_contains` to require a diagnostic. Compiler errors count
  only for variants with `allow_compile_error: true`.
  Run `scalens-v2 gate mutate-check --manifest mutants.json --pins PINS --tool CHECKER --source-dir . -- ARGS`
  with a pinned checker and project-relative arguments. Record the clean control,
  per-variant results, and receipt digest.

If the project supplies `scalens-gate`, run `scalens-gate --mode full`
and record the result alongside the mutation coverage receipt.
"#;

pub fn ironclad_agents(text: &str) -> Result<String, String> {
    const START: &str = "<!-- ironclad-standard:start -->";
    const END: &str = "<!-- ironclad-standard:end -->";
    const BODY: &str = "## Ironclad verification\n\nFollow docs/engineering/IRONCLAD_GATE.md and record the clean control, verification results, and mutation coverage receipt.";
    let block = format!("{START}\n{BODY}\n{END}");
    match (text.split_once(START), text.matches(END).count()) {
        (None, 0) => {
            let separator = if text.is_empty() || text.ends_with("\n\n") {
                ""
            } else if text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            Ok(format!("{text}{separator}{block}\n"))
        }
        (Some((before, rest)), 1) if !rest.contains(START) => {
            let (_, after) = rest
                .split_once(END)
                .ok_or("out-of-order ironclad markers")?;
            Ok(format!("{before}{block}{after}"))
        }
        _ => Err("ambiguous or incomplete ironclad markers".into()),
    }
}

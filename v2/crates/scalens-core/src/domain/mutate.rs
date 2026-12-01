use super::types::{ReceiptDigest, ToolDigest};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt};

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
        }
        Ok(Self(raw.variants))
    }
}

impl MutantManifest {
    pub fn variants(&self) -> &[MutantVariant] {
        &self.0
    }
}

enum MatchError {
    Missing,
    Multiple,
}

impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "target has no matches",
            Self::Multiple => "target has multiple matches",
        })
    }
}

fn unique_offset(source: &str, target: &str) -> Result<usize, MatchError> {
    let first_char = target.chars().next().ok_or(MatchError::Missing)?;
    let start = source.find(target).ok_or(MatchError::Missing)?;
    // Advance one character so overlapping matches also count.
    if source[start + first_char.len_utf8()..].contains(target) {
        return Err(MatchError::Multiple);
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

// Sorted keys define the compact JSON payload covered by the receipt digest.
#[derive(Serialize)]
struct VariantResult {
    detected: bool,
    exit_code: i32,
    file: String,
    id: String,
}

#[derive(Serialize)]
struct MutationSummary {
    clean_exit: i32,
    clean_passed: bool,
    detected: u32,
    detection_rate: f64,
    kind: &'static str,
    missed: Vec<String>,
    passed: bool,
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
        tool: &str,
        tool_sha256: ToolDigest,
        manifest: MutantManifest,
        clean_exit: i32,
        exits: Vec<i32>,
    ) -> Result<Self, String> {
        let clean_passed = clean_exit == 0;
        let total = manifest.variants().len();
        if exits.len() != if clean_passed { total } else { 0 } {
            return Err("variant exits do not match the clean control and manifest".into());
        }
        let variants: Vec<_> = manifest
            .0
            .into_iter()
            .zip(exits)
            .map(|(variant, exit_code)| VariantResult {
                detected: exit_code != 0 && !matches!(exit_code, 126 | 127),
                exit_code,
                file: variant.file,
                id: variant.id,
            })
            .collect();
        let missed: Vec<_> = variants
            .iter()
            .filter(|r| !r.detected)
            .map(|r| r.id.clone())
            .collect();
        let count = |n: usize| u32::try_from(n).map_err(|e| e.to_string());
        let detected = count(variants.len() - missed.len())?;
        let total = count(total)?;
        let summary = MutationSummary {
            clean_exit,
            clean_passed,
            detected,
            detection_rate: f64::from(detected) / f64::from(total),
            kind: "mutation_coverage",
            passed: clean_passed && missed.is_empty(),
            missed,
            tool: tool.into(),
            tool_sha256,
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

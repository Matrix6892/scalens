use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Inventory {
    pub extensions: BTreeMap<String, usize>,
    pub modules: BTreeMap<String, usize>,
    pub monoliths: BTreeMap<String, usize>,
    pub smells: BTreeMap<String, usize>,
    pub manifest_signals: Vec<String>,
    pub files: usize,
    pub rust_loc: usize,
}

#[derive(Serialize)]
pub struct PortfolioReport {
    files: usize,
    loc_by_extension: BTreeMap<String, usize>,
    loc_by_module: BTreeMap<String, usize>,
    manifest_signals: Vec<String>,
    monoliths: BTreeMap<String, usize>,
    rust_loc: usize,
    smells: BTreeMap<String, usize>,
    recent_bug_fixes: Vec<String>,
    goal_synthesis: GoalSynthesis,
    portfolio: Vec<Operator>,
}

#[derive(Serialize)]
struct GoalSynthesis {
    starter_operators_exhaustive: bool,
    required_stage_0: [&'static str; 4],
}

#[derive(Serialize)]
struct Operator {
    operator: &'static str,
    score: usize,
    basis: &'static str,
}

pub fn is_generated(base: &str) -> bool {
    matches!(
        base,
        "Cargo.lock"
            | "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "poetry.lock"
            | "uv.lock"
    ) || base.ends_with(".min.js")
        || base.ends_with(".snap")
}

fn is_source(ext: &str) -> bool {
    "rs py ts tsx js jsx go c cc cpp h hpp java kt swift rb sh zsh sql"
        .split_ascii_whitespace()
        .any(|source| source == ext)
}

fn is_signal_file(path: &str) -> bool {
    if [
        ("fixtures/", "/fixtures/"),
        ("archive/", "/archive/"),
        ("tests/fixtures/", "/tests/fixtures/"),
        ("docs/archive/", "/docs/archive/"),
        ("docs/adr/", "/docs/adr/"),
    ]
    .iter()
    .any(|(prefix, nested)| path.starts_with(prefix) || path.contains(nested))
    {
        return false;
    }
    let base = path.rsplit('/').next().unwrap_or(path);
    matches!(
        base,
        "Cargo.toml"
            | "package.json"
            | "pyproject.toml"
            | "go.mod"
            | "CMakeLists.txt"
            | "Makefile"
            | "Dockerfile"
            | "README.md"
            | "AGENTS.md"
    ) || path.contains("/benches/")
        || path.starts_with("benches/")
}

impl Inventory {
    pub fn add(&mut self, path: &str, ext: &str, content: &str) {
        let lines = content.lines().count();
        self.files += 1;
        *self.extensions.entry(ext.into()).or_default() += lines;
        *self
            .modules
            .entry(path.split_once('/').map_or(".", |(head, _)| head).into())
            .or_default() += lines;
        if is_signal_file(path) && self.manifest_signals.len() < 32 {
            self.manifest_signals.push(path.into());
        }
        if lines > 350 && is_source(ext) {
            self.monoliths.insert(path.into(), lines);
        }
        if ext == "rs" {
            self.rust_loc += lines;
            for (name, needle) in [
                ("unwrap", ".unwrap("),
                ("panic", "panic!("),
                ("unsafe", "unsafe"),
                ("clone", ".clone("),
            ] {
                *self.smells.entry(name.into()).or_default() += content.matches(needle).count();
            }
        }
    }

    pub fn report(self, fixes: Vec<String>) -> PortfolioReport {
        let excess = self.monoliths.values().map(|n| n - 350).sum::<usize>();
        let count = |k: &str| self.smells.get(k).copied().unwrap_or(0);
        let mut portfolio = [
            ("10x-speed", count("clone"), "Rust clone call sites"),
            (
                "demolition-50pct",
                excess,
                "text lines above the 350-line threshold",
            ),
            ("bug-to-proptest", fixes.len(), "recent fix or bug commits"),
            (
                "implicit-invariants",
                count("unwrap") + count("panic"),
                "Rust unwrap and panic sites",
            ),
            ("zero-blindspot-o1", count("unsafe"), "Rust unsafe tokens"),
            (
                "ceiling-oracle-probe",
                self.modules.len(),
                "top-level modules to probe",
            ),
        ];
        portfolio.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        let portfolio = portfolio.into_iter().map(|(operator, score, basis)| Operator { operator, score, basis }).collect();
        PortfolioReport {
            files: self.files, loc_by_extension: self.extensions, loc_by_module: self.modules,
            manifest_signals: self.manifest_signals, monoliths: self.monoliths, rust_loc: self.rust_loc,
            smells: self.smells, recent_bug_fixes: fixes, portfolio,
            goal_synthesis: GoalSynthesis {
                starter_operators_exhaustive: false,
                required_stage_0: [
                    "discover_project_native_axes",
                    "elevate_to_principal_specialist_mechanisms",
                    "rank_by_real_consumer_impact_and_amdahl_ceiling",
                    "bind_falsifiable_metric_input_sha256_and_kill_trigger",
                ],
            },
        }
    }
}

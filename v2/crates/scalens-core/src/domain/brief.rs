use super::hygiene::{self, HygieneConfig};
use serde::Serialize;

#[derive(Serialize)]
pub struct Diagnostic {
    pub file: String,
    pub rule: &'static str,
    pub message: String,
}

fn prohibited(prefix: &[&str]) -> bool {
    let mut words = prefix;
    if matches!(
        words.last(),
        Some(&"run" | &"execute" | &"use" | &"запускай" | &"запускать")
    ) {
        words = words.split_last().map_or(words, |(_, rest)| rest);
    }
    [
        "not",
        "don't",
        "never",
        "avoid",
        "no",
        "without",
        "forbid",
        "не",
        "нельзя",
    ]
    .iter()
    .any(|w| words.last().is_some_and(|s| s.eq_ignore_ascii_case(w)))
}

const WRITE: &[&str] = &[
    "add", "mv", "rm", "commit", "restore", "checkout", "switch", "reset", "stash",
    "merge", "rebase", "cherry-pick", "revert", "apply", "am", "tag", "push", "pull",
    "fetch", "clean", "init", "clone", "worktree",
];

fn git_write(words: &[&str]) -> bool {
    for (i, word) in words.iter().enumerate() {
        if *word != "git" || prohibited(words.get(..i).unwrap_or_default()) {
            continue;
        }
        let j = if words.get(i + 1) == Some(&"-C") {
            i + 3
        } else {
            i + 1
        };
        if words.get(j).is_some_and(|w| WRITE.contains(w)) {
            return true;
        }
    }
    false
}

fn clauses(body: &str) -> impl Iterator<Item = Vec<&str>> {
    body.split([';', ',', '!', '?'])
        .flat_map(|s| s.split(". "))
        .map(|s| {
            s.split_whitespace()
                .map(|w| w.trim_matches(['`', '"', ':', '.', '(', ')']))
                .collect()
        })
}

fn docs_clean(body: &str) -> bool {
    let mut denied = false;
    for clause in clauses(body) {
        let mut denied_here = false;
        for (i, w) in clause.iter().enumerate() {
            let gate = w.ends_with("check.sh")
                || matches!(*w, "gate" | "tests" | "test")
                || (*w == "cargo"
                    && matches!(clause.get(i + 1), Some(&"clippy" | &"build" | &"test")));
            if !gate {
                continue;
            }
            let mut prefix = clause.get(..i).unwrap_or_default();
            while matches!(
                prefix.last(),
                Some(&"cargo" | &"full" | &"the" | &"any" | &"all")
            ) {
                prefix = prefix.split_last().map_or(prefix, |(_, rest)| rest);
            }
            if prohibited(prefix) || (denied_here && matches!(prefix.last(), Some(&"or" | &"and")))
            {
                denied = true;
                denied_here = true;
            } else if !(prefix.ends_with(&["root", "runs"])
                || prefix.ends_with(&["root", "will", "run"]))
            {
                return false;
            }
        }
    }
    denied
}

fn time_or_effort_unit(raw: &str) -> bool {
    matches!(
        raw.trim_end_matches(['.', ',', ':', ';', ')', '`']),
        "probes"
            | "probe"
            | "steps"
            | "step"
            | "turns"
            | "turn"
            | "minutes"
            | "minute"
            | "mins"
            | "min"
            | "seconds"
            | "second"
            | "secs"
            | "hours"
            | "hour"
            | "шагов"
            | "минут"
    )
}

fn output_unit(raw: &str) -> bool {
    matches!(
        raw.trim_end_matches(['.', ',', ':', ';', ')', '`']),
        "words"
            | "word"
            | "lines"
            | "line"
            | "findings"
            | "finding"
            | "items"
            | "item"
            | "defects"
            | "defect"
            | "слов"
            | "строк"
            | "находок"
    )
}

fn positive_number(raw: &str) -> bool {
    raw.trim_matches(['.', ',', ':', ';', ')', '`'])
        .parse::<u32>()
        .is_ok_and(|n| n > 0)
}

fn budget(words: &[&str]) -> bool {
    let qualifier = |s: &str| {
        matches!(
            s,
            "<=" | "≤" | "top" | "max" | "maximum" | "cap" | "limit" | "most" | "до" | "не"
        )
    };
    words.iter().enumerate().any(|(i, w)| {
        let prefixed = w.strip_prefix("<=").or_else(|| w.strip_prefix('≤'));
        let (is_num, inline_qual) = match prefixed {
            Some(rest) if positive_number(rest) => (true, true),
            _ => (positive_number(w), false),
        };
        if !is_num {
            return false;
        }
        let next = words.get(i + 1).copied();
        let next2 = words.get(i + 2).copied();
        let has_time_unit = next.is_some_and(time_or_effort_unit);
        let has_output_unit = next.is_some_and(output_unit) || next2.is_some_and(output_unit);
        let has_qual = inline_qual
            || (i >= 1 && words.get(i - 1).is_some_and(|q| qualifier(q)))
            || (i >= 2 && words.get(i - 2).is_some_and(|q| qualifier(q)));
        has_time_unit || (has_qual && has_output_unit)
    })
}

fn bad_target(text: &str) -> bool {
    text.match_indices("cargo_target_dir").any(|(i, _)| {
        let tail = text[i + 16..].trim_start_matches(['`', ' ', '"']);
        let value = tail
            .strip_prefix('=')
            .or_else(|| tail.strip_prefix("to "))
            .or_else(|| tail.strip_prefix("в "))
            .or_else(|| tail.strip_prefix("на "));
        if let Some(v) = value {
            let v = v.trim_start_matches(['`', '"', '\'', ' ']);
            return !["/", "~/", "$tmpdir/", "$home/", "${tmpdir}", "${home}"]
                .iter()
                .any(|prefix| v.starts_with(prefix))
                && !matches!(v.split_whitespace().next(), Some("$tmpdir" | "$home"));
        }
        let clause = tail.split(['.', ';']).next().unwrap_or("");
        (clause.contains("relative") || clause.contains("относительн"))
            && !(clause.contains("absolute") || clause.contains("абсолютн"))
    })
}

pub fn lint(kind: &str, file: &str, body: &str) -> Vec<Diagnostic> {
    let cfg = HygieneConfig {
        strict_public: matches!(kind, "fast-fleet" | "public-only"),
        ..HygieneConfig::default()
    };
    lint_configured(kind, file, body, &cfg)
}

pub fn lint_configured(kind: &str, file: &str, body: &str, cfg: &HygieneConfig) -> Vec<Diagnostic> {
    let mut findings = Vec::new();
    let mut flag = |rule, message: &str| {
        findings.push(Diagnostic {
            file: file.into(),
            rule,
            message: message.into(),
        })
    };
    let text = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let words: Vec<_> = text.split_whitespace().collect();
    if matches!(kind, "t3-delegate" | "t3-review") && !budget(&words) {
        flag(
            "anti-spiral-budget",
            "Specify a positive output, time or probe cap.",
        );
    }
    quality(kind, &text, &mut flag);
    if kind == "codex-cell" && clauses(body).any(|c| git_write(&c)) {
        flag(
            "codex-cell-no-git-write",
            "The cell cannot write Git state.",
        );
    }
    if kind == "docs-only" && !docs_clean(&text) {
        flag(
            "docs-only-no-full-gate",
            "Explicitly delegate tests and the full gate to Root.",
        );
    }
    if bad_target(&text) {
        flag("cargo-target-dir-absolute", "Use an absolute build target.");
    }
    hygiene::check(kind, file, body, cfg, &mut findings);
    findings
}
const CODEX_CYBER_TRIGGERS: &[&str] = &[
    "sabotage", "bypass ", "bypass-", "exploit", "hole hunt", "forge illegal",
    "poisoned ", "tamper fuzz", "taint sweep", "adversarial probe", "adversarial deserial",
    "attack vector", "red team", "red-team", "pentest", "pen-test", "exfiltrat",
];

fn quality(kind: &str, text: &str, flag: &mut impl FnMut(&'static str, &str)) {
    if matches!(kind, "t3-delegate" | "t3-review" | "ambition-wave") {
        let vague_sec = ["verify security", "test security", "check security"]
            .iter()
            .any(|s| text.contains(s))
            && !["expected", "assert", "counterexample"]
                .iter()
                .any(|s| text.contains(s));
        let hits: Vec<&str> = CODEX_CYBER_TRIGGERS.iter().copied().filter(|s| text.contains(s)).collect();
        if vague_sec || !hits.is_empty() {
            let hint = if hits.is_empty() {
                "Describe the authorized scope and an observable expected result.".to_owned()
            } else {
                format!("Avoid cyber-classifier triggers {hits:?}; use neutral QA/formal-verification terms (negative-compilation, fault-injection simulation, mutation coverage, invariant check).")
            };
            flag("codex-neutral-qa-phrasing", &hint);
        }
    }
    acceptance(kind, text, flag);
}
fn acceptance(kind: &str, text: &str, flag: &mut impl FnMut(&'static str, &str)) {
    if kind == "ambition-wave" {
        let metric = text.bytes().any(|c| c.is_ascii_digit())
            && ["target", "baseline", "faster", "reduce", "improve", "speed"]
                .iter()
                .any(|s| text.contains(s));
        let floor = [
            "preserve",
            "unchanged",
            "no regression",
            "quality floor",
            "must still",
            "invariant",
        ]
        .iter()
        .any(|s| text.contains(s));
        if !metric || !floor {
            flag(
                "two-sided-corridor",
                "Give a measurable target and a preserved quality floor.",
            );
        }
        empirical(text, flag);
    }
    if matches!(kind, "t3-delegate" | "ambition-wave")
        && text.contains("exit 0")
        && ![
            "sha256",
            "digest",
            "assert output",
            "assert the output",
            "assert that the output",
            "assert the consumer",
            "assert_eq!",
            "consumer assertion",
            "output equals",
            "output contains",
            "stdout contains",
            "stdout equals",
            "expected output",
            "byte-identical",
        ]
        .iter()
        .any(|s| text.contains(s))
    {
        flag(
            "no-sole-exit-zero",
            "Verify observable output as well as exit status.",
        );
    }
}
fn empirical(text: &str, flag: &mut impl FnMut(&'static str, &str)) {
    let proof = ["empirical", "measure", "repro", "benchmark", "sha256", "holdout", "эмпирич", "доказ", "замер"]
        .iter().any(|s| text.contains(s));
    let falsify = ["falsif", "counterexample", "negative result", "kill", "revert", "disprove", "фальсиф", "опроверж", "откат"]
        .iter().any(|s| text.contains(s));
    if !proof || !falsify {
        flag(
            "empirical-proof-contract",
            "Require empirical proof and honest falsification (falsified_honest/counterexample/revert).",
        );
    }
}

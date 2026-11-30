use super::args::Scope;
use super::report::{add_diagnostics, clippy_failure, verdict, Report, Verdict};
use super::rules::{check, Options};
use super::scope::{git_paths, path_in_set, selection, Selection};
use std::collections::BTreeSet;

fn samples() -> impl Iterator<Item = u32> {
    std::iter::successors(Some(0x2a11_ce57u32), |n| {
        Some(n.wrapping_mul(1664525).wrapping_add(1013904223))
    })
    .take(192)
}

fn pure_lines(src: &str) -> Vec<usize> {
    let opts = Options {
        pure_names: vec!["domain".into()],
        chain_limit: 4,
        max_lines: 350,
    };
    check("src/domain/x.rs", src, &opts)
        .into_iter()
        .filter(|f| f.rule == "pure-io")
        .map(|f| f.line)
        .collect()
}

#[test]
fn git_paths_preserve_unicode_and_newlines() {
    assert_eq!(
        git_paths("src/тест 1.rs\0a\nb.rs\0".as_bytes()).unwrap(),
        BTreeSet::from(["src/тест 1.rs".into(), "a\nb.rs".into()])
    );
}

#[test]
fn seeded_git_records_round_trip() {
    let paths: BTreeSet<_> = samples().map(|n| format!("a/{n:08x} 文/т\n{n}.rs")).collect();
    let data: String = paths.iter().map(|p| format!("{p}\0")).collect();
    assert_eq!(git_paths(data.as_bytes()).unwrap(), paths);
}

#[test]
fn only_a_line_comment_can_suppress() {
    let literal = r#"let url = "https://fplint: allow(pure-io): fake";"#;
    assert_eq!(pure_lines(&format!("{literal}\nprintln!();")), [2]);
    assert!(pure_lines(&format!("{literal} // fplint: allow(pure-io): evidence\nprintln!();")).is_empty());
    assert_eq!(pure_lines("/* // fplint: allow(pure-io): fake */\nprintln!();"), [2]);
}

#[test]
fn seeded_literal_contents_never_suppress() {
    for n in samples() {
        let marker = format!("// fplint: allow(pure-io): fake {n}");
        let hashes = "#".repeat((n % 7 + 1) as usize);
        let lit = match n % 4 {
            0 => format!("{:?}", format!("雪\\\"{marker}")),
            1 => format!("r{hashes}\"雪\"{marker}\"{hashes}"),
            2 => format!("br{hashes}\"x\n{marker}\"{hashes}"),
            _ => format!("b{marker:?}"),
        };
        let src = format!("let x = {lit};\nprintln!();");
        assert_eq!(pure_lines(&src), [src.lines().count()], "{src}");
    }
}

#[test]
fn suffixes_require_whole_components() {
    let set = BTreeSet::from(["src/data.rs".into()]);
    assert!(!path_in_set("a.rs", &set));
    assert!(path_in_set("./src/./data.rs", &set));
}

#[test]
fn seeded_partial_components_do_not_collide_in_either_direction() {
    for n in samples() {
        let suffix = format!("{n:x}.rs");
        let other = format!("src/nested/x{suffix}");
        assert!(!path_in_set(&suffix, &BTreeSet::from([other.clone()])));
        assert!(!path_in_set(&other, &BTreeSet::from([suffix])));
    }
}

fn check_scope_failure(message: String) {
    let fail = || Err(message.clone());
    assert!(matches!(selection(Scope::Changed, fail), Err(e) if e == message));
    assert!(matches!(selection(Scope::ChangedOrFull, fail), Ok(Selection::Fallback(e)) if e == message));
}

#[test]
fn missing_base_requires_opt_in() {
    check_scope_failure("bad revision".into());
}

#[test]
fn seeded_scope_failures_preserve_diagnostic() {
    for n in samples() {
        check_scope_failure(format!("bad ref {n:x}"));
    }
}

fn failed_clippy(line: u32, stderr: &str) {
    let json = format!(
        r#"{{"reason":"compiler-message","message":{{"level":"warning","message":"unused","spans":[{{"is_primary":true,"file_name":"src/x.rs","line_start":{line}}}]}}}}"#
    );
    let mut report = Report::default();
    add_diagnostics(&mut report, &json, None);
    assert_eq!(report.warnings.len(), 1);
    let failure = clippy_failure(false, &report, stderr).unwrap();
    assert!(failure.contains(stderr.lines().last().unwrap()));
    report.tool_problems.push(failure);
    assert_eq!(verdict(&report), Verdict::ToolFailure);
}

#[test]
fn warning_cannot_mask_failed_build() {
    failed_clippy(7, "linker failed");
}

#[test]
fn seeded_clippy_failure_keeps_stderr_tail() {
    for n in samples() {
        let mut lines = "warning\n".repeat((n % 10) as usize);
        lines.push_str(&format!("build script failed {n:x}"));
        failed_clippy(n, &lines);
    }
}

fn test_item(attr: &str, width: u32) -> String {
    format!("#[{attr}]\nconst ARR: [u8; {width}] = [effect!(std::fs::read); {width}];\nfn real() {{ println!(); }}")
}

#[test]
fn cfg_array_ends_at_outer_semicolon() {
    assert_eq!(pure_lines(&test_item("cfg(test)", 4)), [3]);
    assert_eq!(pure_lines(&test_item("allow(foo::test)", 4)), [2, 3]);
}

#[test]
fn seeded_attributes_and_arrays_preserve_production_code() {
    let tests = [
        "cfg(test)",
        "cfg(all(unix, test, feature = \"x\"))",
        "cfg(all(all(test), unix))",
        "test",
        "rstest",
        "tokio::test",
        "async_std::test",
        "actix_rt::test",
        "sqlx::test",
    ];
    let others = [
        "allow(foo::test)",
        "foo::test",
        "cfg(not(test))",
        "cfg(all(unix, any(test, windows)))",
        "cfg(all(not(test), unix))",
        "cfg(any(test, unix))",
    ];
    for n in samples() {
        let i = n as usize;
        assert_eq!(pure_lines(&test_item(tests[i % tests.len()], n)), [3]);
        assert_eq!(pure_lines(&test_item(others[i % others.len()], n)), [2, 3]);
    }
}

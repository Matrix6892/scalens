mod support;
use serde_json::{Value, json};
use std::fs;
use support::{Result, cli};
fn next(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed
}
use tempfile::tempdir;

#[test]
fn seeded_git_directives_and_overlapping_scopes() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut seed = 531;
    for i in 0..32 {
        let verb = ["add", "commit", "reset", "push"]
            .get(usize::try_from(next(&mut seed) % 4)?)
            .ok_or("seed index")?;
        let whitespace = if i % 2 == 0 { "\n" } else { " " };
        let prefix = if i % 3 == 0 { "Never run" } else { "Run" };
        fs::write(
            p.join("a"),
            format!("{prefix} git{whitespace}{verb} with no message"),
        )?;
        cli(
            p,
            &["brief", "lint", "--kind", "codex-cell", "a"],
            i32::from(i % 3 != 0),
        )?;
    }
    fs::write(p.join("a"), "WRITABLE: x/./a\n")?;
    fs::write(p.join("b"), "EXCLUSIVE WRITABLE PATHS:\n- x/a/tests\n")?;
    let out = cli(p, &["brief", "lint", "--kind", "codex-cell", "a", "b"], 1)?;
    assert_eq!(
        out.pointer("/findings/0/rule").ok_or("missing field")?,
        "disjoint-writers"
    );
    fs::write(p.join("b"), "WRITABLE: x/ab")?;
    cli(p, &["brief", "lint", "--kind", "codex-cell", "a", "b"], 0)?;
    Ok(())
}

#[test]
fn brief_quality_contracts() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    for (kind, text, code) in [
        ("t3-review", "top 4 findings", 0),
        ("t3-review", "top 5 P0/P1 findings", 0),
        (
            "t3-review",
            "Model context: max 128 tokens. Review until all defects are found.",
            1,
        ),
        ("t3-review", "Review 10 lines until all defects are found.", 1),
        ("t3-review", "review everything", 1),
        ("ambition-wave", "target 10x speed; preserve oracle output; prove empirically; falsified_honest on failure", 0),
        ("ambition-wave", "target 10x speed", 1),
        ("t3-delegate", "max 2 steps; exit 0", 1),
        ("t3-delegate", "max 2 steps; assert exit 0", 1),
        (
            "t3-delegate",
            "max 2 steps; exit 0 and assert output equals ABC",
            0,
        ),
        ("docs-only", "Do not run the full gate or tests", 0),
        ("bridge-job", "CARGO_TARGET_DIR=relative", 1),
        ("docs-only", "Do not run\ncargo test", 0),
        (
            "docs-only",
            "Do not run tests; run cargo test with no flags",
            1,
        ),
    ] {
        fs::write(p.join("brief"), text)?;
        cli(p, &["brief", "lint", "--kind", kind, "brief"], code)?;
    }
    Ok(())
}

#[test]
fn seeded_advance_locks_floor_and_input() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();

    let cmd = [
        "ambition",
        "advance",
        "--state",
        "state",
        "--observation",
        "obs",
        "--write",
    ];
    let mut obs = json!({"baseline":1000,"observed":1000,"unit":"ms","repro_cmd":"bench","input_sha256":"a".repeat(64),"quality_floor_passed":true});
    for (n, stage) in [
        (1000, "R1_10x"),
        (100, "R2_100x"),
        (10, "R3_1000x"),
        (1, "Closed"),
    ] {
        *obs.get_mut("observed").ok_or("missing input")? = json!(n);
        fs::write(p.join("obs"), serde_json::to_vec(&obs)?)?;
        assert_eq!(
            cli(p, &cmd, 0)?
                .pointer("/state/stage")
                .ok_or("missing field")?,
            stage
        );
    }
    validate_observations(p, &cmd, obs)
}
fn validate_observations(p: &std::path::Path, cmd: &[&str], mut obs: Value) -> Result {
    let mut seed = 129;
    let before = fs::read(p.join("state"))?;
    for key in [
        "baseline",
        "observed",
        "unit",
        "repro_cmd",
        "input_sha256",
        "quality_floor_passed",
    ] {
        let mut bad = obs.clone();
        bad.as_object_mut().ok_or("expected object")?.remove(key);
        fs::write(p.join("obs"), serde_json::to_vec(&bad)?)?;
        cli(p, cmd, 2)?;
        assert_eq!(fs::read(p.join("state"))?, before);
    }
    for i in 0..12 {
        let n = next(&mut seed);
        *obs.get_mut("input_sha256").ok_or("missing input")? = json!(format!("{n:064x}"));
        *obs.get_mut("quality_floor_passed").ok_or("missing input")? = json!(i % 2 == 0);
        fs::write(p.join("obs"), serde_json::to_vec(&obs)?)?;
        let result = cli(p, cmd, if i % 2 == 0 { 0 } else { 2 })?;
        if i % 2 == 0 {
            assert_eq!(result.pointer("/decision").ok_or("missing field")?, "HOLD");
            assert_eq!(
                result.pointer("/state/stage").ok_or("missing field")?,
                "Baseline"
            );
        }
    }
    Ok(())
}

#[test]
fn scan_counts_sources_skips_generated() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("target"))?;
    fs::write(p.join("target/ignored.rs"), "unsafe")?;
    fs::write(p.join("Cargo.toml"), "[package]\nname = \"x\"\n")?;
    fs::write(p.join("main.rs"), "let z = x.unwrap();\n".repeat(351))?;
    for file in ["Cargo.lock", "docs/spec.md", "tests/fixtures/README.md"] {
        let path = p.join(file);
        fs::create_dir_all(path.parent().ok_or("missing fixture parent")?)?;
        fs::write(path, "fixture\n".repeat(401))?;
    }
    let v = cli(p, &["ambition", "scan", "--project", "."], 0)?;
    assert_eq!(v.pointer("/rust_loc").ok_or("missing field")?, 351);
    assert_eq!(v.pointer("/smells/unwrap").ok_or("missing field")?, 351);
    assert_eq!(v.get("monoliths"), Some(&json!({"main.rs":351})));
    assert_eq!(v.get("files").and_then(Value::as_u64), Some(4));
    assert_eq!(
        v.pointer("/goal_synthesis/starter_operators_exhaustive")
            .ok_or("missing field")?,
        false
    );
    assert_eq!(v.get("manifest_signals"), Some(&json!(["Cargo.toml"])));
    assert_eq!(
        v.pointer("/portfolio")
            .ok_or("missing field")?
            .as_array()
            .map(Vec::len),
        Some(6)
    );
    Ok(())
}

#[test]
fn seeded_cross_project_compression_and_panel() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut seed = 13;
    let mut counts = [0; 8];
    for i in 0..25 {
        let ix = usize::try_from((next(&mut seed) >> 16) % 8)?;
        *counts.get_mut(ix).ok_or("seed index")? += 1;
        let class = format!("FC-{ix}");
        cli(
            p,
            &[
                "memory",
                "record",
                "--state-dir",
                "db",
                "--project",
                "a",
                "--model",
                "sol",
                "--effort",
                "high",
                "--role",
                "reviewer",
                "--outcome",
                "verified",
                "--failure-class",
                &class,
                "--steps",
                &i.to_string(),
            ],
            0,
        )?;
    }
    let v = cli(p, &["memory", "compress", "--state-dir", "db"], 0)?;
    for (i, n) in counts.iter().enumerate() {
        let found = v
            .pointer("/recommendations")
            .ok_or("missing field")?
            .as_array()
            .ok_or("missing rows")?
            .iter()
            .any(|v| v.get("failure_class") == Some(&json!(format!("FC-{i}"))));
        assert_eq!(found, *n >= 3);
    }
    check_panel(p)
}
fn check_panel(p: &std::path::Path) -> Result {
    for project in ["a", "b"] {
        cli(
            p,
            &[
                "memory",
                "record",
                "--state-dir",
                "db",
                "--project",
                project,
                "--model",
                "astra",
                "--effort",
                "max",
                "--role",
                "author",
                "--outcome",
                "verified",
                "--failure-class",
                "brief-scope",
                "--verified-bugs",
                "3",
                "--paranoia-cut",
                "1",
            ],
            0,
        )?;
    }
    check_statistics(p)
}
fn check_statistics(p: &std::path::Path) -> Result {
    let rc = cli(p, &["memory", "compress", "--state-dir", "db"], 0)?;
    assert!(
        rc.pointer("/recommendations")
            .ok_or("missing field")?
            .as_array()
            .ok_or("missing rows")?
            .iter()
            .any(|r| r.get("recommendation") == Some(&json!("promote_to_brief_lint")))
    );
    let panel = cli(p, &["memory", "panel", "--state-dir", "db"], 0)?;
    assert_eq!(
        panel.pointer("/panel/0/precision").ok_or("missing field")?,
        0.75
    );
    assert_eq!(
        panel.pointer("/panel/1/precision").ok_or("missing field")?,
        &Value::Null
    );
    assert_eq!(
        panel
            .pointer("/panel/1/median_steps")
            .ok_or("missing field")?,
        12.
    );
    let query = cli(
        p,
        &["memory", "query", "--state-dir", "db", "--project", "b"],
        0,
    )?;
    assert_eq!(
        query
            .pointer("/events")
            .ok_or("missing field")?
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    Ok(())
}

#[test]
fn seeded_triage_preserves_critical_and_merges() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    let mut seed = 91;
    let mut rows = vec![];
    let mut critical = 0;
    for id in 0..75 {
        let p0 = next(&mut seed).is_multiple_of(3);
        let credible = id % 4 != 0;
        if p0 && credible {
            critical += 1;
        }
        rows.push(json!({"id":id.to_string(),"severity":if p0{"P0"}else{"P2"},"root_cause":id.to_string(),"counterexample":"result is empty for x","decision_changed":credible}));
    }
    let mut duplicate = rows.get(1).ok_or("seed row")?.clone();
    *duplicate.get_mut("id").ok_or("missing input")? = json!("duplicate");
    rows.push(duplicate);
    fs::write(p.join("review"), serde_json::to_vec(&rows)?)?;
    let report = cli(p, &["triage", "--review", "review"], 0)?;
    let kept = report
        .pointer("/kept")
        .ok_or("missing field")?
        .as_array()
        .ok_or("missing kept")?;
    assert_eq!(
        kept.iter()
            .filter(|r| r.get("severity") == Some(&json!("P0")))
            .count(),
        critical
    );
    assert_eq!(kept.len(), critical + 2);
    assert_eq!(
        report
            .pointer("/merged")
            .ok_or("missing field")?
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    Ok(())
}

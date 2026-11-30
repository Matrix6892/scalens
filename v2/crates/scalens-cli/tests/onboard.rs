mod support;
use std::{fs, path::Path, process::Command};
use support::{Result, cli};
use tempfile::tempdir;

#[test]
fn detects_nested_cargo_manifests() -> Result {
    let tmp = tempdir()?;
    let root = tmp.path();
    for dir in [
        "crates/sub",
        "crates/a/member",
        "crates/a/member/deep",
        "target/cache",
    ] {
        fs::create_dir_all(root.join(dir))?;
        fs::write(root.join(dir).join("Cargo.toml"), "[package]\n")?;
    }
    std::os::unix::fs::symlink(root.join("crates/sub"), root.join("alias"))?;
    let report = cli(root, &["onboard", "--project", "."], 0)?;
    assert_eq!(
        report.pointer("/detected/cargo").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        report.pointer("/detected/cargo_manifests"),
        Some(&serde_json::json!([
            "crates/a/member/Cargo.toml",
            "crates/sub/Cargo.toml"
        ]))
    );
    Ok(())
}

fn twice(p: &Path, extra: &[&str]) -> Result<serde_json::Value> {
    let mut args = vec!["onboard", "--project", "project", "--backup-dir", "backup"];
    args.extend_from_slice(extra);
    let before = fs::read(p.join("project/AGENTS.md"))?;
    let dry = cli(p, &args, 0)?;
    assert_eq!(before, fs::read(p.join("project/AGENTS.md"))?);
    assert!(!p.join("backup").exists());
    args.push("--apply");
    let first = cli(p, &args, 0)?;
    assert_eq!(
        first.pointer("/actions").ok_or("missing field")?,
        dry.pointer("/actions").ok_or("missing field")?
    );
    let agent_backup = first
        .pointer("/actions")
        .ok_or("missing field")?
        .as_array()
        .ok_or("actions")?
        .iter()
        .find(|v| {
            v.get("path")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|s| s.ends_with("/AGENTS.md"))
        })
        .ok_or("missing agent change")?;
    assert_eq!(
        fs::read(
            agent_backup
                .pointer("/backup")
                .ok_or("missing field")?
                .as_str()
                .ok_or("backup")?
        )?,
        before
    );
    let new = fs::read(p.join("project/AGENTS.md"))?;
    let receipt = fs::read(p.join("project/.scalens/discipline.lock.json"))?;
    assert_eq!(
        cli(p, &args, 0)?
            .pointer("/actions")
            .ok_or("missing field")?,
        &serde_json::json!([])
    );
    assert_eq!(new, fs::read(p.join("project/AGENTS.md"))?);
    assert_eq!(
        receipt,
        fs::read(p.join("project/.scalens/discipline.lock.json"))?
    );
    Ok(first)
}

#[test]
fn inline_v1_preserves_local_sections() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("project"))?;
    fs::write(
        p.join("project/AGENTS.md"),
        "# Start\ncontext\n# Rust: правила работы\nUse fplint.\n## Порядок\nSteps.\n# End\nLocal.",
    )?;
    fs::write(p.join("project/Cargo.toml"), "")?;
    let report = twice(p, &[])?;
    assert_eq!(report.pointer("/layout").ok_or("missing field")?, "inline");
    let body = fs::read_to_string(p.join("project/AGENTS.md"))?;
    assert_eq!(body.matches("# Rust: правила работы").count(), 1);
    assert!(body.contains("<!-- fplint-kit:end -->\n# End"));
    assert!(p.join("project/clippy.toml").is_file());
    Ok(())
}

#[test]
fn git_standalone_preserves_precedence() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir_all(p.join("project/docs/engineering"))?;
    assert!(
        Command::new("git")
            .args(["init", "-q", "project"])
            .current_dir(p)
            .status()?
            .success()
    );
    fs::write(p.join("project/AGENTS.md"), "# Local\n")?;
    fs::write(
        p.join("project/docs/engineering/RUST_FPLINT_RULES.md"),
        "local",
    )?;
    fs::create_dir(p.join("engineering"))?;
    fs::write(p.join("engineering/RUST_FPLINT_RULES.md"), "upstream")?;
    fs::write(p.join("engineering/guide.md"), "guide")?;
    let report = twice(p, &["--engineering-dir", "engineering"])?;
    assert_eq!(
        report.pointer("/layout").ok_or("missing field")?,
        "standalone"
    );
    assert!(
        report
            .pointer("/git_root")
            .ok_or("missing field")?
            .is_string()
    );
    assert_eq!(
        fs::read_to_string(p.join("project/docs/engineering/RUST_FPLINT_RULES.md"))?,
        "local"
    );
    assert_eq!(
        fs::read_to_string(p.join("project/docs/engineering/guide.md"))?,
        "guide"
    );
    Ok(())
}

#[test]
fn marked_blocks_update_in_place() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("project"))?;
    fs::write(
        p.join("project/AGENTS.md"),
        "<!-- engineering-discipline:start -->\nLocal guidance\n<!-- engineering-discipline:end -->\nBefore\n<!-- fplint-kit-v2:start -->\nold\n<!-- fplint-kit-v2:end -->\nAfter",
    )?;
    fs::create_dir(p.join("kit"))?;
    fs::write(p.join("kit/AGENTS.md"), "current")?;
    fs::write(p.join("kit/clippy.toml"), "# upstream")?;
    twice(p, &["--fplint-dir", "kit"])?;
    let body = fs::read_to_string(p.join("project/AGENTS.md"))?;
    assert!(body.contains(
        "Before\n<!-- fplint-kit-v2:start -->\ncurrent\n<!-- fplint-kit-v2:end -->\nAfter"
    ));
    assert!(body.contains("Local guidance"));
    Ok(())
}

#[test]
fn non_git_rust_first() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("project"))?;
    fs::write(p.join("project/AGENTS.md"), "local")?;
    let report = twice(p, &["--rust-first"])?;
    assert!(
        report
            .pointer("/git_root")
            .ok_or("missing field")?
            .is_null()
    );
    assert!(p.join("project/clippy.toml").is_file());
    Ok(())
}

#[test]
fn rejects_unsafe_backup_and_symlink() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir(p.join("project"))?;
    cli(
        p,
        &[
            "onboard",
            "--project",
            "project",
            "--apply",
            "--backup-dir",
            "project/backups",
        ],
        2,
    )?;
    fs::write(p.join("foreign"), "safe")?;
    std::os::unix::fs::symlink(p.join("foreign"), p.join("project/AGENTS.md"))?;
    cli(p, &["onboard", "--project", "project", "--apply"], 2)?;
    assert_eq!(fs::read_to_string(p.join("foreign"))?, "safe");
    Ok(())
}

#[test]
fn rejects_unmanaged_guidance_overwrite_and_preserves_local_subsections() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir_all(p.join("project/docs/engineering"))?;
    fs::write(
        p.join("project/AGENTS.md"),
        "# Rust: правила работы\nUse fplint.\n## Порядок\nSteps.\n## Local exceptions\nKeep this rule.\n### Local\nKeep local.\n",
    )?;
    fs::write(p.join("project/docs/engineering/guide.md"), "local")?;
    fs::create_dir(p.join("engineering"))?;
    fs::write(p.join("engineering/guide.md"), "upstream")?;
    cli(
        p,
        &[
            "onboard",
            "--project",
            "project",
            "--engineering-dir",
            "engineering",
            "--backup-dir",
            "backup",
            "--apply",
        ],
        2,
    )?;
    assert_eq!(
        fs::read_to_string(p.join("project/docs/engineering/guide.md"))?,
        "local"
    );
    fs::create_dir(p.join("kit"))?;
    fs::write(p.join("kit/AGENTS.md"), "# Rust: правила работы\nKit v2.\n")?;
    fs::write(p.join("kit/clippy.toml"), "# kit\n")?;
    cli(
        p,
        &[
            "onboard",
            "--project",
            "project",
            "--fplint-dir",
            "kit",
            "--backup-dir",
            "backup",
            "--apply",
        ],
        0,
    )?;
    let body = fs::read_to_string(p.join("project/AGENTS.md"))?;
    assert!(body.contains("Kit v2."));
    assert!(body.contains("## Local exceptions\nKeep this rule."));
    assert!(body.contains("### Local\nKeep local."));
    Ok(())
}

#[test]
fn preserves_h3_local_subsection_immediately_under_legacy_rust_heading() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir_all(p.join("project"))?;
    fs::write(
        p.join("project/AGENTS.md"),
        "# Rust: правила работы\nUse fplint.\n### Local\nKeep local.\n",
    )?;
    fs::create_dir(p.join("kit"))?;
    fs::write(p.join("kit/AGENTS.md"), "# Rust: правила работы\nKit v2.\n")?;
    fs::write(p.join("kit/clippy.toml"), "# kit\n")?;
    cli(
        p,
        &[
            "onboard",
            "--project",
            "project",
            "--fplint-dir",
            "kit",
            "--backup-dir",
            "backup",
            "--apply",
        ],
        0,
    )?;
    let body = fs::read_to_string(p.join("project/AGENTS.md"))?;
    assert!(body.contains("Kit v2."));
    assert!(body.contains("### Local\nKeep local."));
    Ok(())
}

#[test]
fn fixture_cargo_manifest_does_not_enable_rust_onboarding() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::create_dir_all(p.join("project/tests/fixtures"))?;
    fs::write(p.join("project/package.json"), "{}\n")?;
    fs::write(p.join("project/tests/fixtures/Cargo.toml"), "[workspace]\n")?;
    let report = cli(p, &["onboard", "--project", "project"], 0)?;
    assert_eq!(report.pointer("/detected/cargo"), Some(&serde_json::json!(false)));
    assert_eq!(
        report.pointer("/detected/cargo_manifests"),
        Some(&serde_json::json!([]))
    );
    assert_eq!(report.pointer("/layout"), Some(&serde_json::json!("none")));
    Ok(())
}

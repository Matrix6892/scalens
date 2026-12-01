use crate::{Checks, Context, Result, cargo};
use serde_json::json;

pub fn run(context: &Context) -> Result<Checks> {
    let target = match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => std::fs::canonicalize(dir)?,
        None => context.scratch()?.join("doc-target"),
    };
    if target.starts_with(&context.repo) {
        return Err("CARGO_TARGET_DIR must be outside --repo-root".into());
    }
    let command = [
        "test",
        "--doc",
        "-p",
        "scalens-core",
        "--manifest-path",
        "Cargo.toml",
        "--locked",
    ];
    let output = cargo(&context.repo)
        .env("CARGO_TARGET_DIR", target)
        .args(command)
        .output()?;
    let stdout = String::from_utf8(output.stdout)?;
    let probes: std::collections::BTreeSet<_> = stdout
        .lines()
        .filter(|l| l.contains("(line ") && l.contains(" - compile fail ... "))
        .collect();
    if !output.status.success() && probes.is_empty() {
        return Err(format!(
            "Rustdoc setup failed (exit {:?}): {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let passed = probes.iter().filter(|l| l.ends_with(" ... ok")).count();
    let mut checks = super::contracts();
    checks.check(
        output.status.success() && passed >= 8 && passed == probes.len(),
        "rustdoc.compile_fail",
        || json!({"probes":probes,"exit_code":output.status.code()}),
    );
    checks.details = json!({"command":command,"compile_fail_passed":passed,"compile_fail_total":probes.len(),
        "exit_code":output.status.code()});
    Ok(checks)
}

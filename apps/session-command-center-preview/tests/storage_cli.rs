//! Root-owned checks of the real CLI's budget/refusal consumer contract.
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn cell_budget_refusal_preserves_structured_accounting_and_exit_status() {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join("cells");
    let source = root.path().join("project");
    fs::create_dir(&store).unwrap();
    fs::create_dir(&source).unwrap();
    for binary in [env!("CARGO_BIN_EXE_scalens"), env!("CARGO_BIN_EXE_orch")] {
        for action in ["plan", "enforce"] {
            let output = Command::new(binary)
                .args(["storage", "cells", action, "--store-root"])
                .arg(&store)
                .arg("--source-root")
                .arg(&source)
                .args([
                    "--cache-bytes",
                    "0",
                    "--disk-reserve-bytes",
                    "0",
                    "--job-headroom-bytes",
                    "1",
                ])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(3),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let value: Value = serde_json::from_slice(&output.stdout).unwrap();
            let plan = if action == "enforce" {
                assert_eq!(value["error"]["code"], "cache_budget_exceeded");
                &value["error"]["details"]["cache_plan"]
            } else {
                &value
            };
            assert_eq!(plan["decision"], "block");
            assert_eq!(plan["unmet_cache_bytes"], 1);
            assert_eq!(plan["budget"]["job_headroom_bytes"], 1);
            assert_eq!(plan["removed"], serde_json::json!([]));
        }
    }
}

#[test]
fn cell_plan_is_read_only_and_missing_store_is_structured() {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join("absent");
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["storage", "cells", "plan", "--store-root"])
        .arg(&store)
        .arg("--source-root")
        .arg(root.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["code"], "cell_store_unavailable");
    assert!(!store.exists());
}

#[test]
fn malformed_or_duplicate_dispatch_budget_never_reaches_host_preflight() {
    for extra in [
        vec!["--cache-bytes", "-1"],
        vec!["--cache-bytes", "1", "--cache-bytes", "2"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args([
                "worker",
                "deepseek",
                "--workspace",
                "/nonexistent-scalens-cli-fixture",
            ])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("--cache-bytes"), "{stderr}");
        assert!(!stderr.contains("preflight"), "{stderr}");
    }
}

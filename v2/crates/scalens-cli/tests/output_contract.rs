mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{FileTypeExt, PermissionsExt, symlink},
    path::Path,
    process::{Command, Output},
};
use support::{Result, cli};

const QUALIFY: &[&str] = &[
    "gate",
    "qualify-output",
    "--contract",
    "contract",
    "--sample",
    "sample",
];
const CONTRACT: &str = r#"{"version":1,"pointer":"/items","min_items":1}"#;

fn invoke(dir: &Path, args: &[&str], expected: i32) -> Result<Output> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(dir)
        .args(args)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(out)
}

#[test]
fn qualification_canonicalizes_contract_keys_and_hashes_raw_sample() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let sample = br#" {"items":[1,2]} "#;
    fs::write(dir.join("sample"), sample)?;
    let canonical =
        br#"{"id":null,"min_items":1,"pointer":"/items","required_pointers":[],"version":1}"#;
    let expected = json!({
        "version": 1, "kind": "qualify_output", "passed": true, "contract_id": null,
        "contract_sha256": format!("{:x}", Sha256::digest(canonical)),
        "sample_sha256": format!("{:x}", Sha256::digest(sample)),
        "pointer": "/items", "min_items": 1, "item_count": 2,
        "failure_class": null, "reason": null, "failed_pointer": null
    });
    for contract in [
        CONTRACT,
        r#" { "required_pointers" : [], "pointer": "/items", "min_items": 1,
              "id": null, "version": 1 }
        "#,
    ] {
        fs::write(dir.join("contract"), contract)?;
        assert_eq!(cli(dir, QUALIFY, 0)?, expected);
    }
    Ok(())
}

#[test]
fn root_arrays_support_both_populated_and_explicitly_legal_empty_output() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    for (min_items, sample, count) in [(1, "[true]", 1), (0, "[]", 0)] {
        fs::write(
            dir.join("contract"),
            serde_json::to_vec(&json!({"version":1, "pointer":"", "min_items":min_items}))?,
        )?;
        fs::write(dir.join("sample"), sample)?;
        let verdict = cli(dir, QUALIFY, 0)?;
        assert_eq!(verdict["passed"], true);
        assert_eq!(verdict["item_count"], count);
    }
    Ok(())
}

#[test]
fn nested_escaped_array_and_required_values_pass() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("contract"),
        r#"{"version":1,"id":"escaped","pointer":"/a~1b/~0","min_items":1,
            "required_pointers":["/a~1b/~0/0","/text","/zero","/array","/object",""]}"#,
    )?;
    fs::write(
        dir.join("sample"),
        r#"{"a/b":{"~":[false]},"text":"ok","zero":0,"array":[null],"object":{"x":null}}"#,
    )?;
    let verdict = cli(dir, QUALIFY, 0)?;
    assert_eq!(verdict["passed"], true);
    assert_eq!(verdict["item_count"], 1);
    assert_eq!(verdict["contract_id"], "escaped");
    Ok(())
}

#[test]
fn sample_faults_report_first_typed_failure() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("contract"),
        r#"{"version":1,"pointer":"/items","min_items":2,"required_pointers":["/required"]}"#,
    )?;
    for (sample, reason, count) in [
        ("", "empty_sample", Value::Null),
        (" \t\r\n", "empty_sample", Value::Null),
        (r#"{"items":["#, "invalid_json", Value::Null),
        (r#"[1,]"#, "invalid_json", Value::Null),
        ("{}", "missing_pointer", Value::Null),
        (r#"{"items":{}}"#, "wrong_type", Value::Null),
        (r#"{"items":"[]"}"#, "wrong_type", Value::Null),
        (r#"{"items":0}"#, "wrong_type", Value::Null),
        (r#"{"items":null}"#, "wrong_type", Value::Null),
        (r#"{"items":[]}"#, "too_few_items", json!(0)),
        (r#"{"items":[0]}"#, "too_few_items", json!(1)),
        (r#"{"items":[],"items":[1,2]}"#, "invalid_json", Value::Null),
        (r#"{"items":[{"k":1,"k":2},{"k":3}]}"#, "invalid_json", Value::Null),
    ] {
        fs::write(dir.join("sample"), sample)?;
        let verdict = cli(dir, QUALIFY, 1)?;
        assert_eq!(verdict["passed"], false, "{sample:?}");
        assert_eq!(verdict["failure_class"], "FC-4", "{sample:?}");
        assert_eq!(verdict["reason"], reason, "{sample:?}");
        assert_eq!(verdict["item_count"], count, "{sample:?}");
        assert_eq!(verdict["failed_pointer"], Value::Null, "{sample:?}");
        assert_eq!(
            verdict["sample_sha256"],
            format!("{:x}", Sha256::digest(sample.as_bytes()))
        );
    }
    Ok(())
}

#[test]
fn missing_and_empty_required_values_report_first_pointer_in_declaration_order() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("contract"),
        r#"{"version":1,"pointer":"/items","min_items":1,"required_pointers":["/z","/a"]}"#,
    )?;
    for field in [
        "",
        r#","z":null"#,
        r#","z":"""#,
        r#","z":"   ""#,
        r#","z":[]"#,
        r#","z":{}"#,
    ] {
        fs::write(dir.join("sample"), format!(r#"{{"items":[1]{field}}}"#))?;
        let verdict = cli(dir, QUALIFY, 1)?;
        assert_eq!(verdict["passed"], false, "{field:?}");
        assert_eq!(verdict["failure_class"], "FC-4");
        assert_eq!(verdict["reason"], "missing_required_pointer");
        assert_eq!(verdict["failed_pointer"], "/z");
        assert_eq!(verdict["item_count"], 1);
    }
    Ok(())
}

#[test]
fn invalid_contracts_fail_with_setup_exit_and_no_verdict() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fs::write(dir.join("sample"), r#"{"items":[1]}"#)?;
    let args = [QUALIFY, &["--out", "receipt", "--json"]].concat();
    let byte_limit = format!(
        r#"{{"version":1,"id":"{}","pointer":"","min_items":0}}"#,
        "é".repeat(65)
    );
    for (contract, message) in [
        (
            r#"{"version":2,"pointer":"","min_items":0}"#,
            "version must be 1",
        ),
        (
            r#"{"version":1,"pointer":"","min_items":0,"extra":true}"#,
            "unknown field",
        ),
        (
            r#"{"version":1,"pointer":"items","min_items":0}"#,
            "invalid output contract pointer",
        ),
        (
            r#"{"version":1,"pointer":"/~2","min_items":0}"#,
            "invalid output contract pointer",
        ),
        (
            r#"{"version":1,"pointer":"","min_items":0,"required_pointers":["/~"]}"#,
            "invalid required pointer",
        ),
        (
            r#"{"version":1,"pointer":"","min_items":0,"required_pointers":["/a","/a"]}"#,
            "duplicate required pointer",
        ),
        (
            r#"{"version":1,"id":"  ","pointer":"","min_items":0}"#,
            "output contract id",
        ),
        (
            r#"{"version":1,"id":"a\tb","pointer":"","min_items":0}"#,
            "output contract id",
        ),
        (byte_limit.as_str(), "output contract id"),
        (r#"[null,1,"/items",[],1]"#, "JSON object"),
        (
            r#"{"version":1,"pointer":"/items","min_items":1,"min_items":0}"#,
            "duplicate JSON key",
        ),
    ] {
        fs::write(dir.join("contract"), contract)?;
        let out = invoke(dir, &args, 2)?;
        assert!(out.stdout.is_empty());
        let stderr = std::str::from_utf8(&out.stderr)?;
        assert!(stderr.contains(message), "{contract}: {stderr}");
        assert!(!dir.join("receipt").exists());
    }
    Ok(())
}

#[test]
fn path_and_argument_errors_do_not_write_verdicts() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let sample = r#"{"items":[1]}"#;
    fs::write(dir.join("contract"), CONTRACT)?;
    fs::write(dir.join("sample"), sample)?;
    fs::create_dir(dir.join("sub"))?;
    symlink("contract", dir.join("contract-link"))?;
    symlink("sample", dir.join("sample-link"))?;
    symlink("sample", dir.join("out-link"))?;
    for (contract, sample_file, out_file, message) in [
        ("missing", "sample", "receipt", "missing output contract"),
        ("contract", "missing", "receipt", "missing sample"),
        ("contract", "sub", "receipt", "expected regular file"),
        ("contract-link", "sample", "receipt", "refusing symlink"),
        ("contract", "sample-link", "receipt", "refusing symlink"),
        ("contract", "sample", "out-link", "refusing symlink"),
        ("sub/../contract", "sample", "receipt", "invalid path"),
        ("contract", "sub/../sample", "receipt", "invalid path"),
        ("contract", "sample", "sub/../receipt", "invalid path"),
    ] {
        let out = invoke(
            dir,
            &[
                "gate",
                "qualify-output",
                "--contract",
                contract,
                "--sample",
                sample_file,
                "--out",
                out_file,
            ],
            2,
        )?;
        assert!(out.stdout.is_empty());
        let stderr = std::str::from_utf8(&out.stderr)?;
        assert!(stderr.contains(message), "{stderr}");
        assert!(!dir.join("receipt").exists());
    }
    let out = invoke(
        dir,
        &[QUALIFY, &["--out", "receipt", "--", "forwarded"]].concat(),
        2,
    )?;
    assert!(out.stdout.is_empty());
    assert!(std::str::from_utf8(&out.stderr)?.contains("unknown option"));
    assert!(!dir.join("receipt").exists());
    assert!(fs::symlink_metadata(dir.join("out-link"))?.is_symlink());
    assert_eq!(fs::read_to_string(dir.join("sample"))?, sample);
    Ok(())
}

#[test]
fn both_pass_and_fail_replace_the_receipt_with_pretty_json() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let receipt_path = dir.join("result/receipt");
    let args = [QUALIFY, &["--out", "result/receipt", "--json"]].concat();
    fs::write(dir.join("contract"), CONTRACT)?;
    for (sample, code, passed) in [(r#"{"items":[1]}"#, 0, true), ("", 1, false)] {
        fs::write(dir.join("sample"), sample)?;
        let out = invoke(dir, &args, code)?;
        assert_eq!(std::str::from_utf8(&out.stdout)?.lines().count(), 1);
        let verdict: Value = serde_json::from_slice(&out.stdout)?;
        assert_eq!(verdict["passed"], passed);
        let pretty = serde_json::to_string_pretty(&verdict)?;
        assert_eq!(fs::read_to_string(&receipt_path)?, pretty);
    }
    let saved = fs::read(&receipt_path)?;
    fs::remove_file(dir.join("sample"))?;
    invoke(dir, &args, 2)?;
    assert_eq!(fs::read(&receipt_path)?, saved);
    Ok(())
}

#[test]
fn guards_against_input_overwrite_flag_value_collision_and_stdout_failure() -> Result {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let sample = r#"{"items":[1]}"#;
    fs::write(dir.join("contract"), CONTRACT)?;
    fs::write(dir.join("sample"), sample)?;
    fs::write(dir.join("-h"), r#"{"items":[]}"#)?;
    let readonly = dir.join("readonly");
    fs::create_dir(&readonly)?;
    fs::set_permissions(&readonly, fs::Permissions::from_mode(0o500))?;
    assert!(Command::new("mkfifo").arg(dir.join("channel")).status()?.success());
    for target in ["contract", "./sample", "sample/receipt", "readonly/result", "channel"] {
        let out = invoke(dir, &[QUALIFY, &["--out", target]].concat(), 2)?;
        assert!(out.stdout.is_empty(), "{target}");
    }
    fs::set_permissions(&readonly, fs::Permissions::from_mode(0o700))?;
    assert!(fs::symlink_metadata(dir.join("channel"))?.file_type().is_fifo());
    assert_eq!(fs::read_to_string(dir.join("contract"))?, CONTRACT);
    assert_eq!(fs::read_to_string(dir.join("sample"))?, sample);
    let missing_val = invoke(dir, &["gate", "qualify-output", "--contract", "--sample", "-h"], 2)?;
    assert!(missing_val.stdout.is_empty());
    let dash_h = cli(dir, &["gate", "qualify-output", "--contract", "contract", "--sample", "-h"], 1)?;
    assert_eq!((&dash_h["passed"], &dash_h["reason"]), (&json!(false), &json!("too_few_items")));
    if Path::new("/dev/full").exists() {
        let dev_full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        let status = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
            .current_dir(dir).args([QUALIFY, &["--out", "untouched"]].concat())
            .stdout(dev_full).status()?;
        assert_eq!(status.code(), Some(2));
        assert!(!dir.join("untouched").exists());
    }
    Ok(())
}

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::{Command, Output},
};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn executable(path: &Path, script: &str) -> std::io::Result<()> {
    fs::write(path, script)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

fn invoke(root: &Path, action: &str, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(root)
        .env("PATH", root.join("poison"))
        .args(["pin", action, "--pins", "pins.json"])
        .args(args)
        .output()
}

fn rejected(out: Output, reason: &str) -> Result {
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8(out.stderr)?;
    assert!(stderr.contains(reason), "{stderr}");
    Ok(())
}

fn check_receipt(out: Output, sha: &str) -> Result {
    assert_eq!(out.status.code(), Some(2));
    let receipt: Value = serde_json::from_slice(&out.stdout)?;
    for (key, expected) in [
        ("stdout", json!("pinned-ok")),
        ("sha256", json!(sha)),
        ("argv", json!(["--changed", "--base", "missing"])),
        ("exit_code", json!(2)),
        (
            "stdout_sha256",
            json!(format!("{:x}", Sha256::digest(b"pinned-ok"))),
        ),
        ("stderr_sha256", json!(format!("{:x}", Sha256::digest(b"")))),
    ] {
        assert_eq!(receipt.get(key), Some(&expected), "{key}");
    }
    Ok(())
}

#[test]
fn pin_verify_and_run_defeat_poisoned_path_and_digest_drift() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let pinned = root.join("fplint");
    let poisoned = root.join("poison");
    fs::create_dir(&poisoned)?;
    executable(&poisoned.join("fplint"), "#!/bin/sh\nprintf poisoned\n")?;
    let script = "#!/bin/sh\n: > marker\n[ \"$#/$1/$2/$3\" = '3/--changed/--base/missing' ] || exit 7\nprintf pinned-ok\nexit 2\n";
    executable(&pinned, script)?;
    let sha = format!("{:x}", Sha256::digest(script));
    let write_pins = |path: &Path| {
        fs::write(
            root.join("pins.json"),
            json!({
                "version":1, "tools":{"fplint":{"path":path,"sha256":sha.to_uppercase()}}
            })
            .to_string(),
        )
    };
    write_pins(&pinned)?;
    let verify = invoke(&root, "verify", &[])?;
    assert_eq!(verify.status.code(), Some(0), "{:?}", verify.stderr);
    let report: Value = serde_json::from_slice(&verify.stdout)?;
    assert_eq!(
        report,
        json!({"ok":true,"tools":[
            {"tool":"fplint","path":pinned,"sha256":sha,"size_bytes":script.len()}
        ]})
    );

    let args = ["--tool", "fplint", "--", "--changed", "--base", "missing"];
    check_receipt(invoke(&root, "run", &args)?, &sha)?;
    fs::remove_file(root.join("marker"))?;

    fs::write(&pinned, script.replace("exit 2", "exit 1"))?;
    rejected(invoke(&root, "run", &args)?, "expected SHA-256")?;
    assert!(!root.join("marker").exists());

    fs::set_permissions(&pinned, fs::Permissions::from_mode(0o600))?;
    rejected(invoke(&root, "run", &args)?, "not executable")?;
    fs::rename(&pinned, root.join("real"))?;
    rejected(invoke(&root, "run", &args)?, "No such file")?;
    executable(&root.join("real"), script)?;
    symlink(root.join("real"), &pinned)?;
    rejected(invoke(&root, "verify", &[])?, "symlink")?;

    symlink(&root, root.join("alias"))?;
    write_pins(&root.join("alias/real"))?;
    rejected(invoke(&root, "verify", &[])?, "symlink")
}

#[test]
fn rejects_invalid_pin_manifests() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let sha = "a".repeat(64);
    let manifest = |name: &str, path: &str, digest: &str| {
        json!({"version":1,"tools":{(name):{"path":path,"sha256":digest}}})
    };
    for (doc, reason) in [
        (
            json!({"version":2,"tools":{}}),
            "unsupported pin manifest version",
        ),
        (
            json!({"version":1,"tools":{}}),
            "at least one tool",
        ),
        (manifest("", "/tool", sha.as_str()), "empty pin tool name"),
        (manifest("tool", "tool", &sha), "absolute path"),
        (manifest("tool", "/a/../tool", &sha), "absolute path"),
        (manifest("tool", "/tool", &"g".repeat(64)), "hex SHA-256"),
        (
            json!({"version":1,"tools":{},"extra":true}),
            "unknown field",
        ),
        (
            json!({"version":1,"tools":{"tool":{"extra":true}}}),
            "unknown field",
        ),
    ] {
        fs::write(root.join("pins.json"), doc.to_string())?;
        rejected(invoke(root, "verify", &[])?, reason)?;
    }
    fs::write(root.join("real-pins.json"), manifest("tool", "/tool", &sha).to_string())?;
    fs::remove_file(root.join("pins.json"))?;
    symlink(root.join("real-pins.json"), root.join("pins.json"))?;
    rejected(invoke(root, "verify", &[])?, "symlink")?;
    Ok(())
}

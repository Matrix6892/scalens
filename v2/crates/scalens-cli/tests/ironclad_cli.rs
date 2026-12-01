mod support;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};
use support::{Result, cli};

const SOURCE: &str = "alpha=1 beta=2\n";
const CHECKER: &str = r#"#!/bin/sh
[ "$#" = 1 ] || exit 126
[ ! -e .git ] && [ ! -e target ] && [ ! -e run-marker ] || exit 126
: > run-marker
read -r source < sample.txt || exit 126
case "$1:$source" in
  'detect all:alpha=1 beta=2'|'miss beta:alpha=1 beta=2'|'miss beta:alpha=1 beta=0') exit 0 ;;
  'clean fails:alpha=1 beta=2') exit 9 ;;
  'setup fails:alpha=1 beta=2'|'setup denied:alpha=1 beta=2') exit 0 ;;
  'setup denied:'*) exit 126 ;;
  'setup fails:'*) exit 127 ;;
  'clean fails:'*) exit 126 ;;
  'detect all:alpha=0 beta=2'|'detect all:alpha=1 beta=0'|'miss beta:alpha=0 beta=2') exit 1 ;;
  *) exit 126 ;;
esac
"#;

fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn manifest() -> Value {
    json!({"version": 1, "variants": [
        {"id": "alpha", "file": "sample.txt", "target": "alpha=1", "replacement": "alpha=0"},
        {"id": "beta", "file": "sample.txt", "target": "beta=2", "replacement": "beta=0"}
    ]})
}

struct Fixture {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().canonicalize()?;
        fs::create_dir_all(root.join("source/target"))?;
        fs::write(root.join("source/.git"), "gitdir: elsewhere")?;
        fs::write(root.join("source/sample.txt"), SOURCE)?;
        fs::create_dir(root.join("scratch"))?;
        let checker = root.join("checker");
        fs::write(&checker, CHECKER)?;
        fs::set_permissions(&checker, fs::Permissions::from_mode(0o700))?;
        fs::write(
            root.join("pins.json"),
            json!({"version": 1, "tools": {"checker": {
                "path": checker, "sha256": sha(CHECKER.as_bytes())
            }}})
            .to_string(),
        )?;
        let fixture = Self { tmp, root };
        fixture.write_manifest(&manifest())?;
        Ok(fixture)
    }

    fn write_manifest(&self, doc: &Value) -> Result {
        fs::write(self.root.join("mutants.json"), serde_json::to_vec(doc)?)?;
        Ok(())
    }

    fn invoke(
        &self,
        [manifest, source, out, scratch]: [&str; 4],
        mode: &str,
        code: i32,
    ) -> Result<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
            .current_dir(self.tmp.path())
            .args([
                "gate",
                "mutate-check",
                "--manifest",
                manifest,
                "--pins",
                "pins.json",
                "--tool",
                "checker",
                "--source-dir",
                source,
                "--scratch-dir",
                scratch,
                "--out",
                out,
                "--json",
                "--",
                mode,
            ])
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(fs::read_dir(self.root.join(scratch))?.next().is_none());
        assert_eq!(
            fs::read_to_string(self.root.join("source/sample.txt"))?,
            SOURCE
        );
        assert!(!self.root.join("source/run-marker").exists());
        if code == 2 {
            assert!(output.stdout.is_empty());
            return Ok(json!(String::from_utf8(output.stderr)?));
        }
        let receipt: Value = serde_json::from_slice(&output.stdout)?;
        let saved: Value = serde_json::from_slice(&fs::read(self.root.join(out))?)?;
        assert_eq!(receipt, saved);
        let mut payload = receipt.clone();
        let digest = payload
            .as_object_mut()
            .unwrap()
            .remove("receipt_sha256")
            .unwrap();
        assert_eq!(digest, sha(&serde_json::to_vec(&payload)?));
        assert_eq!(receipt["tool_sha256"], sha(CHECKER.as_bytes()));
        Ok(receipt)
    }

    fn run(&self, mode: &str, code: i32) -> Result<Value> {
        self.invoke(
            ["mutants.json", "source", "receipt.json", "scratch"],
            mode,
            code,
        )
    }
}

#[test]
fn detects_both_variants_with_a_stable_receipt() -> Result {
    let fixture = Fixture::new()?;
    let receipt = fixture.run("detect all", 0)?;
    assert_eq!(receipt["version"], 1);
    assert_eq!(receipt["kind"], "mutation_coverage");
    assert_eq!(receipt["tool"], "checker");
    assert_eq!(receipt["clean_exit"], 0);
    assert_eq!(receipt["clean_passed"], true);
    assert_eq!(receipt["passed"], true);
    assert_eq!(receipt["total"], 2);
    assert_eq!(receipt["detected"], 2);
    assert_eq!(receipt["detection_rate"], 1.0);
    assert_eq!(receipt["missed"], json!([]));
    assert_eq!(
        receipt["variants"],
        json!([
            {"id": "alpha", "file": "sample.txt", "exit_code": 1, "detected": true},
            {"id": "beta", "file": "sample.txt", "exit_code": 1, "detected": true}
        ])
    );
    assert_eq!(fixture.run("detect all", 0)?, receipt);
    fs::create_dir(fixture.root.join("source/scratch"))?;
    assert_eq!(
        fixture.invoke(
            ["mutants.json", "source", "receipt.json", "source/scratch"],
            "detect all",
            0
        )?,
        receipt,
    );
    Ok(())
}

#[test]
fn records_exact_missed_variant() -> Result {
    let receipt = Fixture::new()?.run("miss beta", 1)?;
    assert_eq!(receipt["clean_passed"], true);
    assert_eq!(receipt["passed"], false);
    assert_eq!(receipt["detected"], 1);
    assert_eq!(receipt["detection_rate"], 0.5);
    assert_eq!(receipt["missed"], json!(["beta"]));
    assert_eq!(receipt["variants"][1]["exit_code"], 0);
    assert_eq!(receipt["variants"][1]["detected"], false);
    Ok(())
}

#[test]
fn records_failed_clean_control_and_skips_variants() -> Result {
    let receipt = Fixture::new()?.run("clean fails", 1)?;
    assert_eq!(receipt["clean_exit"], 9);
    assert_eq!(receipt["clean_passed"], false);
    assert_eq!(receipt["passed"], false);
    assert_eq!(receipt["total"], 2);
    assert_eq!(receipt["detected"], 0);
    assert_eq!(receipt["variants"], json!([]));
    Ok(())
}

#[test]
fn rejects_missing_repeated_and_overlapping_targets() -> Result {
    let fixture = Fixture::new()?;
    let mut doc = manifest();
    // "=" occurs twice in SOURCE. "aa" occurs twice, overlapping, in "aaa".
    fs::write(fixture.root.join("source/overlap.txt"), "aaa")?;
    for (file, target, reason) in [
        ("sample.txt", "absent", "no matches"),
        ("sample.txt", "=", "multiple matches"),
        ("overlap.txt", "aa", "multiple matches"),
    ] {
        doc["variants"][0]["file"] = json!(file);
        doc["variants"][0]["target"] = json!(target);
        fixture.write_manifest(&doc)?;
        let error = fixture.run("detect all", 2)?;
        assert!(error.as_str().unwrap().contains(reason));
    }
    assert!(!fixture.root.join("receipt.json").exists());
    Ok(())
}

#[test]
fn rejects_invalid_manifest_fields_and_paths() -> Result {
    let fixture = Fixture::new()?;
    for (pointer, invalid) in [
        ("/version", json!(2)),
        ("/variants", json!([])),
        ("/variants/0/id", json!(" ")),
        ("/variants/0/id", json!("beta")),
        ("/variants/0/file", json!("../sample.txt")),
        ("/variants/0/file", json!("/sample.txt")),
        ("/variants/0/target", json!("")),
        ("/variants/0/replacement", json!("alpha=1")),
    ] {
        let mut doc = manifest();
        *doc.pointer_mut(pointer).unwrap() = invalid;
        fixture.write_manifest(&doc)?;
        fixture.run("detect all", 2)?;
    }
    for pointer in ["", "/variants/0"] {
        let mut doc = manifest();
        doc.pointer_mut(pointer).unwrap()["unknown"] = json!(true);
        fixture.write_manifest(&doc)?;
        assert!(
            fixture
                .run("detect all", 2)?
                .as_str()
                .unwrap()
                .contains("unknown field")
        );
    }
    Ok(())
}

#[test]
fn rejects_symlinks_in_input_and_output_paths() -> Result {
    let fixture = Fixture::new()?;
    symlink("mutants.json", fixture.root.join("alias.json"))?;
    symlink("source", fixture.root.join("alias-source"))?;
    symlink("missing.json", fixture.root.join("alias-out.json"))?;
    for (manifest, source, out) in [
        ("alias.json", "source", "receipt.json"),
        ("mutants.json", "alias-source", "receipt.json"),
        ("mutants.json", "source", "alias-out.json"),
    ] {
        assert!(
            fixture
                .invoke([manifest, source, out, "scratch"], "detect all", 2)?
                .as_str()
                .unwrap()
                .contains("symlink")
        );
    }
    symlink("sample.txt", fixture.root.join("source/alias.txt"))?;
    assert!(
        fixture
            .run("detect all", 2)?
            .as_str()
            .unwrap()
            .contains("unsupported source entry")
    );
    assert!(!fixture.root.join("missing.json").exists());
    Ok(())
}

#[test]
fn setup_exits_and_pin_mismatches_are_tool_errors() -> Result {
    let fixture = Fixture::new()?;
    for (mode, code) in [("setup denied", "126"), ("setup fails", "127")] {
        assert!(fixture.run(mode, 2)?.as_str().unwrap().contains(code));
    }
    fs::write(fixture.root.join("checker"), "#!/bin/sh\nexit 0\n")?;
    assert!(
        fixture
            .run("detect all", 2)?
            .as_str()
            .unwrap()
            .contains("SHA-256")
    );
    assert!(!fixture.root.join("receipt.json").exists());
    Ok(())
}

fn onboard(root: &Path, profile: &str, apply: bool, code: i32) -> Result<Value> {
    let mut args = vec!["onboard", "--project", ".", "--profile", profile];
    if apply {
        args.push("--apply");
    }
    cli(root, &args, code)
}

#[test]
fn ironclad_previews_applies_and_preserves_local_material() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("repo");
    fs::create_dir(&root)?;
    let old = "# Local policy\n\nKeep this section.\n";
    let agents_path = root.join("AGENTS.md");
    fs::write(&agents_path, old)?;
    let checklist = "docs/engineering/IRONCLAD_GATE.md";
    let dry = onboard(&root, "ironclad", false, 0)?;
    assert_eq!(dry["applied"], false);
    for name in [checklist, "mutants.json", ".scalens/discipline.lock.json"] {
        assert!(!root.join(name).exists());
        assert!(
            dry["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["path"].as_str().unwrap().ends_with(name))
        );
    }
    assert_eq!(fs::read_to_string(&agents_path)?, old);
    let applied = onboard(&root, "ironclad", true, 0)?;
    assert_eq!(applied["actions"], dry["actions"]);
    let agents = fs::read_to_string(&agents_path)?;
    assert!(agents.starts_with(old));
    for marker in [
        "<!-- ironclad-standard:start -->",
        "<!-- ironclad-standard:end -->",
    ] {
        assert_eq!(agents.matches(marker).count(), 1);
    }
    let backup = applied["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["path"].as_str().unwrap().ends_with("/AGENTS.md"))
        .unwrap();
    assert_eq!(fs::read_to_string(backup["backup"].as_str().unwrap())?, old);
    let guide = fs::read_to_string(root.join(checklist))?;
    for term in [
        "fplint v0.3",
        "compile_fail",
        "proptest",
        "BFS",
        "DST",
        "scalens-v2 gate mutate-check",
    ] {
        assert!(guide.contains(term), "{term}");
    }
    assert_eq!(onboard(&root, "ironclad", true, 0)?["actions"], json!([]));
    assert_eq!(fs::read_to_string(&agents_path)?, agents);
    let edited = serde_json::to_vec(&manifest())?;
    fs::write(root.join("mutants.json"), &edited)?;
    onboard(&root, "ironclad", true, 0)?;
    assert_eq!(fs::read(root.join("mutants.json"))?, edited);
    assert_eq!(onboard(&root, "ironclad", true, 0)?["actions"], json!([]));
    fs::write(root.join(checklist), "Local checklist\n")?;
    onboard(&root, "ironclad", true, 2)?;
    assert_eq!(
        fs::read_to_string(root.join(checklist))?,
        "Local checklist\n"
    );
    Ok(())
}

#[test]
fn profile_validation_and_standard_default() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    onboard(root, "unsupported", true, 2)?;
    assert!(fs::read_dir(root)?.next().is_none());
    assert_eq!(
        cli(root, &["onboard", "--project", "."], 0)?,
        onboard(root, "standard", false, 0)?,
    );
    Ok(())
}

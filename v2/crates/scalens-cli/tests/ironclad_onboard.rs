mod support;

use serde_json::{Value, json};
use std::{fs, path::Path};
use support::{Result, cli};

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
    let edited = serde_json::to_vec(&json!({"version": 1, "variants": [
        {"id": "alpha", "file": "sample.txt", "target": "alpha=1", "replacement": "alpha=0"},
        {"id": "beta", "file": "sample.txt", "target": "beta=2", "replacement": "beta=0"}
    ]}))?;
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

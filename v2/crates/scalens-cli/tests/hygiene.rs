use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cli(dir: &Path, args: &[&str], expected: i32) -> Result<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(dir)
        .env("SCALENS_PRIVACY_TERMS_DISABLE", "1")
        .args(args)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(expected),
        "args={args:?} stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(if expected == 2 {
        Value::Null
    } else {
        serde_json::from_slice(&out.stdout)?
    })
}

fn rules(v: &Value) -> Vec<&str> {
    v["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["rule"].as_str())
        .collect()
}

#[test]
fn pragmatic_pii_catches_identifiers_without_blocking_domain_signal() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::write(p.join("terms.txt"), "# custom owner terms\nalice_owner\nsecret_box\n")?;
    // Clean domain brief with tickers, deposit sizes, repo-relative paths, loopback, semver -> PASS!
    fs::write(
        p.join("clean.md"),
        "# Task\nAnalyze BTC, SPCX, ANTHROPIC, GOOGL on $1k/$2k/$4k test baskets (fee 5 bps).\nUse desk_lab/staged_loader.py and loopback http://127.0.0.1:8080 (v1.100.1, RFC5737 192.0.2.10).\nCap <= 6 turns.\n",
    )?;
    cli(p, &["brief", "lint", "--kind", "fast-fleet", "--privacy-terms", "terms.txt", "clean.md"], 0)?;

    // Personal name in crate/title, personal home dir, device name, UID, email, external IP -> FAIL!
    for (name, body) in [
        ("custom.md", "# Task\nCreate crate alice_owner_bb15_lab_rs. Cap <= 5 turns."),
        ("home.md", "# Task\nRead /Users/jdoe/private/file.txt. Cap <= 5 turns."),
        ("device.md", "# Task\nDo not run cargo on MacBook Air. Cap <= 5 turns."),
        ("uid.md", "# Task\nVerify okx_uid: 987654321 balances. Cap <= 5 turns."),
        ("email.md", "# Task\nSend report to owner@privatecorp.io. Cap <= 5 turns."),
        ("ip.md", "# Task\nConnect to http://185.199.108.153:8080/api. Cap <= 5 turns."),
    ] {
        fs::write(p.join(name), body)?;
        let out = cli(p, &["brief", "lint", "--kind", "t3-delegate", "--privacy-terms", "terms.txt", name], 1)?;
        assert!(rules(&out).contains(&"pragmatic-pii-hygiene"), "{name}: {out}");
    }

    // Opt-in network IP works for standard t3-delegate, but STILL hard-fails on fast-fleet / public-only!
    cli(p, &["brief", "lint", "--kind", "t3-delegate", "--allow-network-ip", "ip.md"], 0)?;
    let strict = cli(p, &["brief", "lint", "--kind", "fast-fleet", "--allow-network-ip", "ip.md"], 1)?;
    assert!(rules(&strict).contains(&"pragmatic-pii-hygiene"));

    // Host paths (/srv/, /mnt/) allowed on local t3-delegate, blocked on fast-fleet/public-only!
    fs::write(p.join("hostpath.md"), "# Task\nRun inside /srv/work/repo. Cap <= 5 turns.")?;
    cli(p, &["brief", "lint", "--kind", "t3-delegate", "hostpath.md"], 0)?;
    let ff = cli(p, &["brief", "lint", "--kind", "public-only", "hostpath.md"], 1)?;
    assert!(rules(&ff).contains(&"pragmatic-pii-hygiene"));
    Ok(())
}

#[test]
fn receiver_first_hygiene_blocks_sender_dump_and_compile_enforces_fast_fleet() -> Result {
    let tmp = tempdir()?;
    let p = tmp.path();
    fs::write(
        p.join("dump_ru.md"),
        "# Задача\nРанее пользователь говорил что в прошлой волне мы пробовали другое. Лимит <= 5 шагов.",
    )?;
    let ru = cli(p, &["brief", "lint", "--kind", "t3-delegate", "dump_ru.md"], 1)?;
    assert!(rules(&ru).contains(&"receiver-first-hygiene"));

    fs::write(
        p.join("dump_en.md"),
        "# Task\nAs I mentioned earlier, the user previously tried X. Cap <= 5 turns.",
    )?;
    let en = cli(p, &["brief", "lint", "--kind", "t3-delegate", "dump_en.md"], 1)?;
    assert!(rules(&en).contains(&"receiver-first-hygiene"));

    // Bloated fast-fleet prompt (>1000 words) blocked even with headings.
    let bloated = format!("# Task\n{}\nCap <= 5 turns.", "signal ".repeat(1050));
    fs::write(p.join("bloat.md"), bloated)?;
    let b = cli(p, &["brief", "lint", "--kind", "fast-fleet", "bloat.md"], 1)?;
    assert!(rules(&b).contains(&"receiver-first-hygiene"));

    // brief compile for deepseek auto-activates strict fast-fleet hygiene!
    fs::create_dir_all(p.join("reg"))?;
    fs::write(p.join("reg/tools.json"), json!({"version":1,"tools":[]}).to_string())?;
    fs::write(p.join("reg/rules.json"), json!({"version":1,"rules":[]}).to_string())?;
    fs::write(p.join("leak.md"), "# Sweep\nRead /srv/private/data.csv for BTC $2k test.")?;
    let comp = cli(
        p,
        &["brief", "compile", "--model", "opencode-go/deepseek-v4.1-flash", "--registry", "reg", "--base-brief", "leak.md"],
        1,
    )?;
    assert!(comp["lint_findings"].as_array().ok_or("lint")?.iter().any(|f| f["rule"] == "pragmatic-pii-hygiene"));
    Ok(())
}

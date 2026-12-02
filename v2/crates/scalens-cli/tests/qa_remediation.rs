use scalens_core::domain::receipt::sha256;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::{Path, PathBuf}, process::Command};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const WAL: &str = "attempts/.finish.json.pending";

fn repo_root() -> Result<PathBuf> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize()?)
}

fn cli(dir: &Path, args: &[&str], code: i32) -> Result<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(dir)
        .env("HOME", dir)
        .env_remove("SCALENS_CANONICAL_STATE_DIR")
        .env_remove("XDG_STATE_HOME")
        .args(args)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(code),
        "args={args:?}\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.stdout.is_empty() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn write_pins(dir: &Path) -> Result {
    let bin = Path::new("/bin/true").canonicalize()?;
    let digest = sha256(&fs::read(&bin)?);
    let pins = json!({
        "version": 1,
        "tools": {
            "checker": { "path": bin, "sha256": digest }
        }
    });
    fs::write(dir.join("pins.json"), serde_json::to_vec(&pins)?)?;
    Ok(())
}

fn write_packet(dir: &Path, file: &str, attempt_id: &str) -> Result {
    let pkt = json!({
        "version": 1, "attempt_id": attempt_id,
        "route": { "model": "worker", "effort": "high", "role": "reviewer" },
        "consumer_outcome": "Check output",
        "input_sha256": "a".repeat(64), "writable_paths": [],
        "budget": { "max_minutes": 5, "max_steps": 10, "max_words": 100, "max_rework": 2 },
        "criteria": [{
            "id": "shape", "metric": "latency", "unit": "ms", "direction": "lower",
            "floor": 10000, "ceiling": 10, "gate_tool": "checker"
        }]
    });
    fs::write(dir.join(file), serde_json::to_vec(&pkt)?)?;
    Ok(())
}

fn run_gate(dir: &Path, packet: &str, output: &str, receipt: &str) -> Result<Value> {
    cli(dir, &[
        "gate", "run", "--packet", packet, "--tool", "checker", "--criterion", "shape",
        "--pins", "pins.json", "--output", output, "--out", receipt,
    ], 0)
}

fn peer_good() -> Value {
    let checks: Vec<_> = (0..10).map(|i| json!({"id": format!("C-{i}"), "ok": true})).collect();
    json!({
        "schema": "v1", "verdict": "NO-GO", "replay": true, "checks": checks,
        "findings": [{
            "id": "F-1", "severity": "P1", "file": "src/lib.rs", "line": 42,
            "counterexample": "input 0 panicked", "proof": "cargo test --lib reproduced panic",
            "decision_changed": true
        }]
    })
}

#[test]
fn shipped_verification_gate_recipe_binds_output_digest_and_rejects_failed_or_swapped_outputs() -> Result {
    let tmp = tempfile::tempdir()?;
    let d = tmp.path();
    write_pins(d)?;
    let recipe = repo_root()?.join("plugins/scalens/assets/v3-registry-template/verification-gate.recipe.json");
    let recipe_str = recipe.to_str().ok_or("utf8 recipe")?;

    let good = json!({"passed":true,"input_sha256":"a","layers":{"A":{"passed":true,"report":{"failures":[]}},"F":{"passed":true}}});
    let good_alt = json!({"passed":true,"input_sha256":"b","layers":{"A":{"passed":true,"report":{"failures":[]}},"F":{"passed":true}}});
    let bad_passed = json!({"passed":false,"input_sha256":"a","layers":{"A":{"passed":true,"report":{"failures":[]}},"F":{"passed":true}}});
    let bad_fail = json!({"passed":true,"input_sha256":"a","layers":{"A":{"passed":true,"report":{"failures":["boom"]}},"F":{"passed":true}}});
    fs::write(d.join("good.json"), serde_json::to_vec(&good)?)?;
    fs::write(d.join("good_alt.json"), serde_json::to_vec(&good_alt)?)?;
    fs::write(d.join("bad_passed.json"), serde_json::to_vec(&bad_passed)?)?;
    fs::write(d.join("bad_fail.json"), serde_json::to_vec(&bad_fail)?)?;

    write_packet(d, "pkt1.json", "gate-1")?;
    cli(d, &["attempt", "start", "--packet", "pkt1.json", "--recipe", recipe_str], 0)?;
    let receipt = run_gate(d, "pkt1.json", "good.json", "receipt.json")?;
    assert!(receipt["output_sha256"].is_string());

    // Swapping to different bytes (even valid output) must fail closed (T2-01 / QA-1).
    cli(d, &["attempt", "close-checked", "--attempt-id", "gate-1", "--output", "good_alt.json", "--receipt", "receipt.json"], 2)?;
    // Failed output (passed=false or non-empty failures) must fail qualification with exit 1 (QA-1).
    for (aid, bad) in [("gate-bad-1", "bad_passed.json"), ("gate-bad-2", "bad_fail.json")] {
        write_packet(d, "pkt_bad.json", aid)?;
        cli(d, &["attempt", "start", "--packet", "pkt_bad.json", "--recipe", recipe_str], 0)?;
        run_gate(d, "pkt_bad.json", bad, "bad_rcpt.json")?;
        let res = cli(d, &["attempt", "close-checked", "--attempt-id", aid, "--output", bad, "--receipt", "bad_rcpt.json"], 1)?;
        assert_eq!(res["qualification"]["passed"], false);
    }

    // Matching valid output + bound receipt closes cleanly as verified.
    let closed = cli(d, &["attempt", "close-checked", "--attempt-id", "gate-1", "--output", "good.json", "--receipt", "receipt.json"], 0)?;
    assert_eq!(closed["attempt"]["outcome"], "verified");
    assert_eq!(closed["event"]["end_to_end_verified"], true);
    Ok(())
}

#[test]
fn shipped_peer_verdict_recipes_reject_null_items_and_enter_triage() -> Result {
    let tmp = tempfile::tempdir()?;
    let d = tmp.path();
    write_pins(d)?;
    let r1 = repo_root()?.join("plugins/scalens/assets/v3-registry-template/peer-verdict.recipe.json");
    let r2 = repo_root()?.join("plugins/scalens-trading-research/assets/peer-verdict.recipe.json");
    assert_eq!(fs::read(&r1)?, fs::read(&r2)?, "shipped peer-verdict recipes diverged");
    let recipe_str = r1.to_str().ok_or("utf8 recipe")?;

    let nulls = json!({"schema":"v1","verdict":"ACCEPT_CLEAN","replay":true,"checks":[null,null,null,null,null,null,null,null,null,null],"findings":[]});
    let ok_checks: Vec<_> = (0..10).map(|i| json!({"id": i})).collect();
    let no_findings = json!({"schema":"v1","verdict":"ACCEPT_CLEAN","replay":true,"checks":ok_checks});
    let null_finding = json!({"schema":"v1","verdict":"NO-GO","replay":true,"checks":ok_checks,"findings":[null]});
    let dup_finding = json!({"schema":"v1","verdict":"NO-GO","replay":true,"checks":ok_checks,"findings":[
        {"id":"F-1","severity":"P1"},{"id":"F-1","severity":"P1"}
    ]});
    let null_id = json!({"schema":"v1","verdict":"NO-GO","replay":true,"checks":ok_checks,"findings":[{"id":null,"severity":"P1"}]});
    for (aid, file, doc) in [
        ("pv-null", "nulls.json", nulls),
        ("pv-nofind", "nofind.json", no_findings),
        ("pv-fnull", "fnull.json", null_finding),
        ("pv-fdup", "fdup.json", dup_finding),
        ("pv-idnull", "idnull.json", null_id),
    ] {
        fs::write(d.join(file), serde_json::to_vec(&doc)?)?;
        write_packet(d, "pkt_bad.json", aid)?;
        cli(d, &["attempt", "start", "--packet", "pkt_bad.json", "--recipe", recipe_str], 0)?;
        run_gate(d, "pkt_bad.json", file, "r_bad.json")?;
        let q_bad = cli(d, &["attempt", "close-checked", "--attempt-id", aid, "--output", file, "--receipt", "r_bad.json"], 1)?;
        assert_eq!(q_bad["qualification"]["passed"], false);
    }

    fs::write(d.join("good.json"), serde_json::to_vec(&peer_good())?)?;
    write_packet(d, "pkt_ok.json", "pv-ok")?;
    cli(d, &["attempt", "start", "--packet", "pkt_ok.json", "--recipe", recipe_str], 0)?;
    run_gate(d, "pkt_ok.json", "good.json", "r_ok.json")?;
    let closed = cli(d, &["attempt", "close-checked", "--attempt-id", "pv-ok", "--output", "good.json", "--receipt", "r_ok.json"], 0)?;
    assert_eq!(closed["attempt"]["outcome"], "verified");
    let triaged = cli(d, &["triage", "--review", "good.json"], 0)?;
    assert_eq!(triaged["kept"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[test]
fn inbox_id_collision_frozen_recipe_bytes_temp_sweep_and_rlimit_fsize() -> Result {
    let tmp = tempfile::tempdir()?;
    let d = tmp.path();
    write_pins(d)?;
    let recipe = repo_root()?.join("plugins/scalens/assets/v3-registry-template/peer-verdict.recipe.json");
    let recipe_str = recipe.to_str().ok_or("utf8 recipe")?;
    let mut base_recipe: Value = serde_json::from_slice(&fs::read(&recipe)?)?;
    fs::write(d.join("good.json"), serde_json::to_vec(&peer_good())?)?;

    // T2-06: (a-b, c) and (a, b-c) must produce distinct inbox incident IDs.
    let mut ids = Vec::new();
    for (i, (proj, aid)) in [("a-b", "c"), ("a", "b-c")].into_iter().enumerate() {
        base_recipe["project"] = json!(proj);
        let rfile = format!("r{i}.json");
        fs::write(d.join(&rfile), serde_json::to_vec(&base_recipe)?)?;
        write_packet(d, "pkt.json", aid)?;
        cli(d, &["attempt", "start", "--packet", "pkt.json", "--recipe", &rfile], 0)?;
        run_gate(d, "pkt.json", "good.json", "rcpt.json")?;
        let res = cli(d, &["attempt", "close-checked", "--attempt-id", aid, "--output", "good.json", "--receipt", "rcpt.json", "--emit-inbox"], 0)?;
        ids.push(res["event"]["incident_id"].as_str().ok_or("incident_id")?.to_owned());
    }
    assert_ne!(ids[0], ids[1]);
    let state = d.join(".local/state/scalens-v2");
    assert_eq!(fs::read_dir(state.join("inbox/pending"))?.count(), 2);

    // T2-08: stale .scalens-tmp-*.tmp files are swept even WITHOUT pending intent on status & drain.
    let stale = [
        state.join(".scalens-tmp-stale.tmp"),
        state.join("attempts/.scalens-tmp-stale.tmp"),
        state.join("inbox/pending/.scalens-tmp-stale.tmp"),
    ];
    for p in &stale { fs::write(p, b"orphan")?; }
    cli(d, &["attempt", "status"], 0)?;
    for p in &stale { assert!(!p.exists(), "stale tempfile survived status: {}", p.display()); }
    for p in &stale { fs::write(p, b"orphan")?; }
    cli(d, &["inbox", "drain"], 0)?;
    for p in &stale { assert!(!p.exists(), "stale tempfile survived drain: {}", p.display()); }

    // Durable records named .scalens-tmp-* MUST NOT be deleted by sweep, and 0111 inbox/pending must not fail commit.
    write_packet(d, "pkt_wd.json", ".scalens-tmp-watchdog")?;
    cli(d, &["attempt", "start", "--packet", "pkt_wd.json", "--recipe", recipe_str], 0)?;
    write_packet(d, "pkt3.json", "sweep")?;
    cli(d, &["attempt", "start", "--packet", "pkt3.json", "--recipe", recipe_str], 0)?;
    run_gate(d, "pkt3.json", "good.json", "rcpt3.json")?;
    cli(d, &["attempt", "close-checked", "--attempt-id", "sweep", "--output", "good.json", "--receipt", "rcpt3.json",
        "--emit-inbox", "--incident-id", ".scalens-tmp-alert"], 0)?;
    assert_eq!(cli(d, &["attempt", "status", "--attempt-id", ".scalens-tmp-watchdog"], 0)?["status"], "started");
    assert!(state.join("inbox/pending/.scalens-tmp-alert.json").exists());

    write_packet(d, "pkt_ro.json", "ro-inbox")?;
    cli(d, &["attempt", "start", "--packet", "pkt_ro.json", "--recipe", recipe_str], 0)?;
    run_gate(d, "pkt_ro.json", "good.json", "rcpt_ro.json")?;
    fs::set_permissions(state.join("inbox/pending"), fs::Permissions::from_mode(0o111))?;
    let ro_res = cli(d, &["attempt", "close-checked", "--attempt-id", "ro-inbox", "--output", "good.json", "--receipt", "rcpt_ro.json"], 0);
    fs::set_permissions(state.join("inbox/pending"), fs::Permissions::from_mode(0o755))?;
    assert_eq!(ro_res?["attempt"]["outcome"], "verified");

    // Gate must refuse --output and --out pointing to the same file or hardlink.
    let before_out = fs::read(d.join("good.json"))?;
    cli(d, &["gate", "run", "--packet", "pkt3.json", "--tool", "checker", "--criterion", "shape",
        "--pins", "pins.json", "--output", "good.json", "--out", "good.json"], 2)?;
    fs::hard_link(d.join("good.json"), d.join("good_hl.json"))?;
    cli(d, &["gate", "run", "--packet", "pkt3.json", "--tool", "checker", "--criterion", "shape",
        "--pins", "pins.json", "--output", "good.json", "--out", "good_hl.json"], 2)?;
    assert_eq!(fs::read(d.join("good.json"))?, before_out);

    // T2-07: byte-modified frozen recipe (trailing newline) must fail closed.
    write_packet(d, "pkt4.json", "tamper")?;
    let open4 = cli(d, &["attempt", "start", "--packet", "pkt4.json", "--recipe", recipe_str], 0)?;
    let digest = open4["profile_sha256"].as_str().ok_or("profile_sha256")?;
    let frozen = state.join("attempts/.recipes").join(format!("{digest}.json"));
    let mut raw = fs::read(&frozen)?;
    raw.push(b'\n');
    fs::write(&frozen, &raw)?;
    run_gate(d, "pkt4.json", "good.json", "rcpt4.json")?;
    cli(d, &["attempt", "close-checked", "--attempt-id", "tamper", "--output", "good.json", "--receipt", "rcpt4.json"], 2)?;
    raw.pop();
    fs::write(&frozen, &raw)?;

    // Symlinked inbox/pending must never allow sweep to delete staged files outside locked state root.
    let outside = d.join("outside_state/inbox/pending");
    fs::create_dir_all(&outside)?;
    let foreign_tmp = outside.join(".scalens-tmp-active.tmp");
    fs::write(&foreign_tmp, b"in-flight")?;
    let linked_state = d.join("linked_state");
    fs::create_dir_all(linked_state.join("attempts"))?;
    fs::create_dir_all(linked_state.join("inbox"))?;
    std::os::unix::fs::symlink(&outside, linked_state.join("inbox/pending"))?;
    cli(d, &["attempt", "status", "--state-dir", "linked_state"], 0)?;
    assert!(foreign_tmp.exists(), "sweep deleted staged file outside locked state dir via symlink");

    // T2-02: under RLIMIT_FSIZE (8192 bytes) with default SIGXFSZ disposition, close-checked must exit 2 with zero stdout and no WAL.
    let ledger_path = state.join("events.jsonl");
    let mut ledger = fs::read_to_string(&ledger_path)?;
    let row = ledger.lines().next().ok_or("first row")?.to_owned();
    while ledger.len() + row.len() < 8100 {
        ledger.push_str(&row);
        ledger.push('\n');
    }
    fs::write(&ledger_path, &ledger)?;
    let before = fs::read(&ledger_path)?;
    let bin = env!("CARGO_BIN_EXE_scalens-v2");
    let out = Command::new("sh")
        .current_dir(d)
        .env("HOME", d)
        .env_remove("SCALENS_CANONICAL_STATE_DIR")
        .env_remove("XDG_STATE_HOME")
        .args(["-c", &format!(
            "ulimit -f 16 && exec '{}' attempt close-checked --attempt-id tamper --output good.json --receipt rcpt4.json",
            bin
        )])
        .output()?;
    assert_eq!(out.status.code(), Some(2), "expected exit 2 (EFBIG), got status={:?} stderr={}", out.status, String::from_utf8_lossy(&out.stderr));
    assert!(out.stdout.is_empty(), "contradictory stdout under EFBIG: {}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(fs::read(&ledger_path)?, before);
    assert!(!state.join(WAL).exists());
    Ok(())
}

use serde_json::{Value, json};
use session_command_center_preview::{
    brief, learning::LearningCycle, worker::pilot_preparation::prepare_pilot,
};
use std::{fs, path::PathBuf, process::Command};

struct Fixture {
    _dir: tempfile::TempDir,
    request: Value,
    state: PathBuf,
    root: PathBuf,
}
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let root = base.join("repo");
    let state = base.join("state");
    fs::create_dir(&root).unwrap();
    let actor = json!({"role":"implement","manufacturer":"test","provider":"test","model_requested":"test","model_observed":"unknown","effort_requested":"high","effort_observed":"unknown","harness":"test","harness_version":"1"});
    let event = json!({"schema_version":1,"experience_id":"p01-fixture","recorded_at":"2026-09-20T16:00:00Z","project":"scalens","task_family":"runtime-preflight","task_contract_digest":"a".repeat(64),"brief_digest":"b".repeat(64),"direction":{"setters":[actor.clone()],"executor":actor,"reviewers":[]},"prior_experience_id":null,"intervention":"Fixture","prediction":null,"outcome":{"status":"failed","cause":"environment","summary":"Source unavailable"},"cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":null,"root_review_ms":null},"evidence_refs":["test:p01"],"tags":["fixture"]});
    LearningCycle::new(&state)
        .record_experience(&event)
        .unwrap();
    let card = json!({"card_id":"card-pilot-access","card_version":1,"project":"scalens","task_family":"backlog-execution","scope":"transferable_hypothesis","direction_source_experience_id":null,"when":"Новое задание","instruction":"Если источник недоступен, то запроси его до выполнения.","failure_prevented":"Неизвестный контракт","evidence_ids":["p01-fixture"],"evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: другой исполнитель","tags":["advisory-capsule","fixture"]});
    let text = "Полный контракт\n";
    fs::write(root.join("contract.txt"), text).unwrap();
    let request = json!({"schema_version":1,"repo_root":root,"state_root":state,"sources":[{"source_id":"src-contract","path":"contract.txt","role":"contract","sha256":brief::sha256_bytes(text.as_bytes())}],"experience":{"request":{"schema_version":1,"target":{"project":"scalens","task_family":"backlog-execution","direction":null},"byte_budget":2048},"catalog":{"schema_version":2,"candidates":[card],"required_cards":[{"card_id":"card-pilot-access","card_version":1}]}}});
    Fixture {
        _dir: dir,
        request,
        state,
        root,
    }
}
fn refuses(request: &Value, class: &str) {
    let err = prepare_pilot(request).unwrap_err();
    assert!(err.starts_with(&format!("{class}:")), "{err}");
}
#[test]
fn root_pilot_success_binds_bytes_and_delivers_experience_without_admission() {
    let f = fixture();
    let before = fs::read(f.state.join("experience.sqlite3")).unwrap();
    let v = prepare_pilot(&f.request).unwrap();
    let keys: std::collections::BTreeSet<_> =
        v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "schema_version",
            "preparation_kind",
            "advisory",
            "policy_effect",
            "dispatch_allowed",
            "repo_root",
            "state_root",
            "request_digest",
            "manifest_digest",
            "sources",
            "experience"
        ]
        .into_iter()
        .collect()
    );
    assert_eq!(v["dispatch_allowed"], false);
    assert_eq!(v["policy_effect"], "none");
    assert_eq!(v["sources"][0]["text"], "Полный контракт\n");
    assert_eq!(v["sources"][0]["bytes"], "Полный контракт\n".len());
    assert_eq!(v["request_digest"], brief::digest(&f.request).unwrap());
    let metadata = json!([{"source_id":"src-contract","path":"contract.txt","role":"contract","sha256":f.request["sources"][0]["sha256"],"bytes":"Полный контракт\n".len()}]);
    assert_eq!(v["manifest_digest"], brief::digest(&metadata).unwrap());
    assert_eq!(
        v["experience"]["preparation_kind"],
        "required_experience_preparation"
    );
    assert_eq!(v, prepare_pilot(&f.request).unwrap());
    assert_eq!(
        before,
        fs::read(f.state.join("experience.sqlite3")).unwrap()
    );
}
#[test]
fn root_pilot_closed_shape_paths_and_duplicates_refuse() {
    let f = fixture();
    for (path, value) in [
        ("/repo_root", json!("relative")),
        ("/state_root", json!("relative")),
        ("/sources/0/path", json!("../contract.txt")),
        ("/sources/0/path", json!("/contract.txt")),
        ("/sources/0/path", json!("a//b")),
        ("/schema_version", json!(2)),
        ("/experience/catalog/schema_version", json!(1)),
    ] {
        let mut r = f.request.clone();
        *r.pointer_mut(path).unwrap() = value;
        refuses(&r, "invalid_request");
    }
    let mut r = f.request.clone();
    r["extra"] = json!(1);
    refuses(&r, "invalid_request");
    let mut r = f.request.clone();
    r["sources"]
        .as_array_mut()
        .unwrap()
        .push(f.request["sources"][0].clone());
    refuses(&r, "invalid_request");
}
#[test]
fn root_pilot_source_failure_never_creates_missing_state() {
    let f = fixture();
    let absent = f.root.join("never-state");
    let mut r = f.request.clone();
    r["state_root"] = json!(absent);
    r["sources"][0]["path"] = json!("absent.txt");
    refuses(&r, "source_missing");
    assert!(!absent.exists());
    r["sources"][0]["path"] = json!("contract.txt");
    r["sources"][0]["sha256"] = json!("0".repeat(64));
    refuses(&r, "source_digest_mismatch");
    assert!(!absent.exists());
}
#[test]
fn root_pilot_symlinks_non_utf8_and_size_refuse() {
    use std::os::unix::fs::symlink;
    let f = fixture();
    symlink(f.root.join("contract.txt"), f.root.join("link.txt")).unwrap();
    let mut r = f.request.clone();
    r["sources"][0]["path"] = json!("link.txt");
    refuses(&r, "source_unreadable");
    symlink(&f.root, f.root.join("linked-dir")).unwrap();
    r["sources"][0]["path"] = json!("linked-dir/contract.txt");
    refuses(&r, "source_unreadable");
    for bytes in [vec![0xff], vec![b'x'; 512 * 1024 + 1]] {
        fs::write(f.root.join("bad.txt"), &bytes).unwrap();
        r["sources"][0]["path"] = json!("bad.txt");
        r["sources"][0]["sha256"] = json!(brief::sha256_bytes(&bytes));
        refuses(&r, "source_unreadable");
    }
}
#[test]
fn root_pilot_required_refusal_and_v1_compatibility() {
    let f = fixture();
    let mut r = f.request.clone();
    r["experience"]["catalog"]["candidates"][0]["evidence_ids"] = json!(["missing-record"]);
    refuses(&r, "experience_refused");
    let absent = f.root.join("absent-state");
    let mut r = f.request.clone();
    r["state_root"] = json!(absent);
    refuses(&r, "experience_refused");
    assert!(!absent.exists());
    let v1 =
        json!({"schema_version":1,"candidates":f.request["experience"]["catalog"]["candidates"]});
    assert!(
        LearningCycle::new(&f.state)
            .prepare_experience(&f.request["experience"]["request"], &v1)
            .is_ok()
    );
}
#[test]
fn root_pilot_cli_uses_explicit_roots_and_empty_stdout_on_error() {
    let f = fixture();
    let path = f.root.join("request.json");
    fs::write(&path, serde_json::to_vec(&f.request).unwrap()).unwrap();
    let invoke = |cwd: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .current_dir(cwd)
            .args(["worker", "pilot-prepare", "--request"])
            .arg(&path)
            .output()
            .unwrap()
    };
    let a = invoke(&f.root);
    let b = invoke(f._dir.path());
    assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
    assert_eq!(a.stdout, b.stdout);
    assert_eq!(
        serde_json::from_slice::<Value>(&a.stdout).unwrap(),
        prepare_pilot(&f.request).unwrap()
    );
    let mut bad = f.request.clone();
    bad["repo_root"] = json!("relative");
    fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    let out = invoke(&f.root);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[test]
fn root_pilot_fifo_source_refuses_without_waiting_for_a_writer() {
    use std::{
        ffi::CString,
        os::unix::ffi::OsStrExt,
        process::Stdio,
        time::{Duration, Instant},
    };
    let f = fixture();
    let fifo = f.root.join("pipe");
    let c = CString::new(fifo.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let mut request = f.request.clone();
    request["sources"][0]["path"] = json!("pipe");
    let path = f.root.join("fifo-request.json");
    fs::write(&path, serde_json::to_vec(&request).unwrap()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["worker", "pilot-prepare", "--request"])
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("nonregular source blocked waiting for FIFO writer");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("source_unreadable"));
}

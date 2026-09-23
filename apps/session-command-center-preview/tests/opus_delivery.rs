//! Section D1 of the reliable cycle: `scalens.invocation-evidence.v1`.
//!
//! A compiled local Rust process stands in for the native task process, so
//! every case runs the real runner, the real stream guard, the real
//! application and the real durable job lifecycle over actual pipes. It is a
//! process fixture, never a model invocation, and it qualifies no model route.
//!
//! The controller-death case re-executes one helper test of this binary as its
//! own process and kills it. That helper is selected by exact name, checks the
//! environment the parent set, and is a no-op otherwise: it is test plumbing,
//! not a production entry point, and no transport or argument selects it.

use std::cell::Cell;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow, call_claude_with_evidence,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::evidence::{TaskEvidence, inspect};
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::policy::{
    ClaudeWorkflow, EffortLevel, FanoutMode, FilesystemAccess,
};
use session_command_center_preview::opus::profile::{ProfileStore, StoredEvent};
use tempfile::TempDir;
use uuid::Uuid;

const MODEL: &str = "claude-opus-5-5";
const CLAUDE_PATH: &str = "OPUS_BRIDGE_CLAUDE_PATH";
/// Test plumbing for the controller-death case: the parent test names the exact
/// state directory and job of the child controller it is going to kill, and the
/// child helper does nothing without both. Nothing else sets them.
const CONTROLLER_STATE: &str = "OPUS_DELIVERY_CONTROLLER_STATE";
const CONTROLLER_JOB: &str = "OPUS_DELIVERY_CONTROLLER_JOB";
const CONTROLLER_TEST: &str = "case_1_controller_child";
const INIT: &str = r#"{"type":"system","subtype":"init","model":"claude-opus-5-5"}"#;
const WRONG_INIT: &str = r#"{"type":"system","subtype":"init","model":"claude-sonnet-5"}"#;
/// The aggregate bound the runner keeps across stdout and stderr, in bytes.
const OUTPUT_BOUND: u64 = 32_000_000;
/// What each stream of the overflow fixture writes: less than the bound, so
/// neither stream can reach it alone.
const OVERFLOW_PER_STREAM: u64 = OVERFLOW_CHUNKS as u64 * 65_536;
/// 64 KiB chunks per stream: 20.97 MB each, 41.9 MB together. The fixture
/// source is compiled on its own and repeats this literal.
const OVERFLOW_CHUNKS: usize = 320;
const OWNER_LOST: &str =
    "Worker exited without a terminal receipt. Execution is not automatically repeated.";

/// The native task process. It reads its case and a private directory from
/// the prompt, counts every launch there, and echoes the assigned session.
const FIXTURE_SOURCE: &str = r##"
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

const INIT: &str = r#"{"type":"system","subtype":"init","model":"claude-opus-5-5"}"#;
const WRONG_INIT: &str = r#"{"type":"system","subtype":"init","model":"claude-sonnet-5"}"#;

fn marker(prompt: &str, key: &str) -> String {
    prompt
        .lines()
        .find_map(|line| line.trim().strip_prefix(key))
        .map(|value| value.trim().to_owned())
        .unwrap_or_default()
}

fn result_line(session: &str) -> String {
    format!(
        r#"{{"type":"result","subtype":"success","is_error":false,"result":"price €","session_id":"{session}","modelUsage":{{"claude-opus-5-5":{{"inputTokens":11,"outputTokens":7}}}},"duration_ms":123.0,"duration_api_ms":101.0,"total_cost_usd":0.42,"usage":{{"input_tokens":11,"output_tokens":7}},"permission_denials":[]}}"#
    )
}

/// A descendant that left the process group and keeps the stderr pipe open.
///
/// It stays silent while the run is expected to last, then probes the pipe
/// until its write fails, which happens exactly when the controller's reader
/// released the last read end. The marker file is that observation, and this
/// process stays alive well past it so the parent can prove the reader, not the
/// descendant, went away.
fn hold_pipe(dir: PathBuf) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let silent_until = Instant::now() + Duration::from_secs(3);
    let mut err = io::stderr();
    let mut released = false;
    while Instant::now() < deadline {
        if !released && Instant::now() >= silent_until && err.write_all(b".").is_err() {
            fs::write(dir.join("pipe-closed"), b"released").expect("released marker");
            released = true;
        }
        sleep(Duration::from_millis(25));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--holder") {
        hold_pipe(PathBuf::from(args.get(2).expect("holder directory")));
        return;
    }
    let mut prompt = String::new();
    io::stdin().read_to_string(&mut prompt).expect("prompt");
    let session = args
        .iter()
        .position(|arg| arg == "--session-id" || arg == "--resume")
        .and_then(|index| args.get(index + 1))
        .cloned()
        .unwrap_or_default();
    let case = marker(&prompt, "fixture-case:");
    let dir = PathBuf::from(marker(&prompt, "fixture-dir:"));
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("launches"))
        .and_then(|mut file| file.write_all(b"launch\n"))
        .expect("launch count");
    let mut out = io::stdout();
    match case.as_str() {
        "euro-split" | "euro-whole" => {
            let stream = format!("{INIT}\n{}\n", result_line(&session));
            let bytes = stream.as_bytes();
            if case == "euro-split" {
                // E2 ends one write; 82 AC and the rest follow in the next.
                let euro = bytes
                    .windows(3)
                    .position(|window| window == [0xE2, 0x82, 0xAC])
                    .expect("euro sign");
                out.write_all(&bytes[..=euro]).unwrap();
                out.flush().unwrap();
                sleep(Duration::from_millis(300));
                out.write_all(&bytes[euro + 1..]).unwrap();
            } else {
                out.write_all(bytes).unwrap();
            }
            out.flush().unwrap();
        }
        "prefix-then-sleep" => {
            writeln!(out, "{INIT}").unwrap();
            out.flush().unwrap();
            sleep(Duration::from_secs(60));
        }
        "flush-then-wait" => {
            writeln!(out, "{INIT}").unwrap();
            out.flush().unwrap();
            let deadline = Instant::now() + Duration::from_secs(60);
            while !dir.join("release").exists() && Instant::now() < deadline {
                sleep(Duration::from_millis(10));
            }
            std::process::exit(1);
        }
        "wrong-model" => {
            writeln!(out, "{WRONG_INIT}").unwrap();
            out.flush().unwrap();
        }
        "guard-escape" => {
            // A descendant outside the owned process group holds both pipes
            // open and reports when the controller's reader finally releases
            // the read end. It exists before the refused line is written.
            let escaped = Command::new(std::env::current_exe().expect("fixture path"))
                .arg("--holder")
                .arg(&dir)
                .process_group(0)
                .spawn()
                .expect("escaped descendant");
            fs::write(dir.join("escaped.pid"), escaped.id().to_string()).expect("pid");
            writeln!(out, "{WRONG_INIT}").unwrap();
            out.flush().unwrap();
            sleep(Duration::from_secs(60));
        }
        "no-final" => {
            writeln!(out, "{INIT}").unwrap();
            out.flush().unwrap();
            std::process::exit(3);
        }
        "overflow" => {
            let writer = std::thread::spawn(|| {
                let chunk = vec![b'e'; 65_536];
                let mut err = io::stderr();
                for _ in 0..320 {
                    if err.write_all(&chunk).is_err() {
                        break;
                    }
                }
            });
            let chunk = vec![b'o'; 65_536];
            for _ in 0..320 {
                if out.write_all(&chunk).is_err() {
                    break;
                }
            }
            let _ = out.flush();
            let _ = writer.join();
        }
        other => panic!("unknown fixture case {other:?}"),
    }
}
"##;

// ---------------------------------------------------------------- fixtures --

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn fixture() -> &'static Path {
    static FIXTURE: OnceLock<(TempDir, PathBuf)> = OnceLock::new();
    &FIXTURE
        .get_or_init(|| {
            let root = temporary();
            let source = root.path().join("native_task_fixture.rs");
            let binary = root.path().join("native-task-fixture");
            fs::write(&source, FIXTURE_SOURCE).expect("fixture source");
            let output = Command::new("rustc")
                .args(["--edition=2024", "-O"])
                .arg(&source)
                .arg("-o")
                .arg(&binary)
                .output()
                .expect("compile the native task fixture");
            assert!(
                output.status.success(),
                "native task fixture compilation failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            (root, binary)
        })
        .1
}

/// The native route reads its executable from the process environment, so
/// every native case in this binary holds this lock, and the previous value
/// is restored afterwards.
struct Native {
    _lock: MutexGuard<'static, ()>,
    previous: Option<OsString>,
}

fn native() -> Native {
    static LOCK: Mutex<()> = Mutex::new(());
    let lock = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = env::var_os(CLAUDE_PATH);
    // Serialized by the lock above.
    unsafe { env::set_var(CLAUDE_PATH, fixture()) };
    Native {
        _lock: lock,
        previous,
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            match self.previous.take() {
                Some(value) => env::set_var(CLAUDE_PATH, value),
                None => env::remove_var(CLAUDE_PATH),
            }
        }
    }
}

/// The runner's own chosen drain bound. It is private to the runner, and this
/// mirror only bounds how long a test waits for a reader of that run to end.
const DRAIN_GRACE: Duration = Duration::from_secs(2);

fn descendant(path: &Path) -> i32 {
    fs::read_to_string(path)
        .expect("descendant pid")
        .trim()
        .parse()
        .expect("descendant pid")
}

fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Kills the descendant a fixture moved out of its process group, also when
/// an assertion fails first.
struct Escaped(PathBuf);

impl Drop for Escaped {
    fn drop(&mut self) {
        if let Some(pid) = fs::read_to_string(&self.0)
            .ok()
            .and_then(|pid| pid.trim().parse::<i32>().ok())
        {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
        }
    }
}

/// A fresh preflight: the route's own freshness and quota checks pass
/// without any credential, network or usage probe.
fn fresh_preflight() -> ClaudePreflight {
    let window = UsageWindow {
        utilization: 12.5,
        resets_at: None,
    };
    ClaudePreflight {
        ok: true,
        harness: None,
        claude_path: "/native/task/fixture".into(),
        claude_version: "2.1.278 (Claude Code)".into(),
        auth: AuthStatus {
            logged_in: true,
            auth_method: "claude.ai".into(),
            api_provider: "firstParty".into(),
            subscription_type: "max".into(),
        },
        required_model: MODEL.into(),
        billing_mode: "claude.ai_subscription".into(),
        subscription_usage: SubscriptionUsageSnapshot {
            checked_at: chrono::Utc::now().to_rfc3339(),
            source: "native-task-fixture".into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_type: "max".into(),
            subscription_confirmed: true,
            five_hour: window.clone(),
            seven_day: window,
            seven_day_opus: None,
            seven_day_models: Default::default(),
            extra_usage: ExtraUsage {
                enabled: false,
                utilization: None,
                monthly_limit: None,
                used_credits: None,
            },
            maximum_relevant_utilization: 12.5,
        },
    }
}

fn task(case: &str, cell: &Path) -> String {
    format!("fixture-case: {case}\nfixture-dir: {}\n", cell.display())
}

fn request(cell: &Path, case: &str, timeout_seconds: u64) -> ClaudeRequest {
    ClaudeRequest {
        model: MODEL.into(),
        prompt: task(case, cell),
        cwd: cell.display().to_string(),
        session_id: "00000000-0000-4000-8000-000000000001".into(),
        resume_session: false,
        effort: EffortLevel::High,
        filesystem_access: FilesystemAccess::None,
        workflow: ClaudeWorkflow::None,
        fanout: FanoutMode::None,
        web_enabled: false,
        timeout_seconds,
        worktree_root: None,
        source_root: None,
        git_common_dir: None,
        heavy_execution: false,
        protected_paths: Vec::new(),
        prepared_writable_paths: None,
        execution_policy: None,
        read_denied_paths: Vec::new(),
    }
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().expect("object")
}

fn launches(cell: &Path) -> usize {
    fs::read_to_string(cell.join("launches")).map_or(0, |text| text.lines().count())
}

fn file(handle: &Value, key: &str) -> Vec<u8> {
    fs::read(handle[key].as_str().expect("evidence path")).expect("evidence bytes")
}

fn outcome(handle: &Value) -> Value {
    serde_json::from_slice(&file(handle, "outcome")).expect("outcome JSON")
}

fn line(text: &str) -> Vec<u8> {
    format!("{text}\n").into_bytes()
}

fn secondary(outcome: &Value) -> Vec<String> {
    outcome["secondary_failures"]
        .as_array()
        .expect("secondary failures")
        .iter()
        .map(|entry| entry.as_str().expect("secondary failure").to_owned())
        .collect()
}

fn snapshot(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(directory)
        .expect("evidence directory")
        .map(|entry| {
            let entry = entry.expect("evidence entry");
            (
                entry.file_name().to_string_lossy().into_owned(),
                fs::read(entry.path()).expect("evidence bytes"),
            )
        })
        .collect();
    files.sort();
    files
}

/// One native call through the real runner and stream guard, captured into
/// fresh evidence, whose outcome is then published as the application does.
struct Direct {
    _state: TempDir,
    cell: TempDir,
    handle: Value,
    result: Result<ClaudeResponse, BridgeError>,
    elapsed: Duration,
}

fn direct(case: &str, timeout_seconds: u64) -> Direct {
    let state = temporary();
    let cell = temporary();
    let evidence = TaskEvidence::create(
        state.path(),
        Uuid::new_v4(),
        Map::from_iter([("fixture_case".to_owned(), json!(case))]),
    )
    .expect("evidence before the launch");
    let started = Instant::now();
    let result = call_claude_with_evidence(
        &request(cell.path(), case, timeout_seconds),
        Some(&fresh_preflight()),
        &evidence,
    );
    let elapsed = started.elapsed();
    evidence
        .publish_outcome(result.as_ref().err())
        .expect("the outcome is published");
    Direct {
        handle: evidence.handle(),
        _state: state,
        cell,
        result,
        elapsed,
    }
}

/// The application's provider seam wired to the real native route, with a
/// fresh preflight instead of the credential checks. Every case below runs the
/// real task process, the real runner and the real stream guard through it.
struct NativeRoute {
    calls: Rc<Cell<u32>>,
}

impl ExecutionProvider for NativeRoute {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        Ok(fresh_preflight())
    }

    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        panic!("the application called the native route without its evidence")
    }

    fn call_with_evidence(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
        evidence: &TaskEvidence,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        call_claude_with_evidence(request, Some(preflight), evidence)
    }
}

fn service(state: &Path, calls: &Rc<Cell<u32>>) -> ExecutionService {
    let store = ProfileStore::new(state);
    store.initialize().expect("profile store");
    ExecutionService::with_provider(
        store,
        NativeRoute {
            calls: Rc::clone(calls),
        },
    )
}

fn delegations(state: &Path) -> Vec<StoredEvent> {
    ProfileStore::new(state)
        .read_events()
        .expect("journal")
        .into_iter()
        .filter(|event| matches!(event, StoredEvent::Delegation(_)))
        .collect()
}

// ------------------------------------------------------------ native runner --

/// Case 2, first half. The euro sign's first byte E2 ends one write and
/// 82 AC arrive in the next. The stream guard must parse exactly what one
/// write delivers, and the raw capture holds the exact bytes of both.
#[test]
fn case_2_a_split_euro_sign_is_parsed_exactly_like_one_write() {
    let _native = native();
    let mut observed = Vec::new();
    for case in ["euro-split", "euro-whole"] {
        let run = direct(case, 30);
        let response = run.result.expect(case);
        assert_eq!(response.result, "price €", "{case}");
        let stdout = file(&run.handle, "stdout");
        let text = String::from_utf8(stdout.clone()).expect("exact UTF-8 bytes");
        assert!(text.starts_with(&format!("{INIT}\n")), "{case}");
        assert!(text.contains("\"result\":\"price €\""), "{case}");
        assert_eq!(run.handle["capture_state"], "recorded", "{case}");
        assert_eq!(run.handle["truncated"], false, "{case}");
        let outcome = outcome(&run.handle);
        assert_eq!(outcome["parsed_delivery"], true, "{case}");
        assert_eq!(outcome["process"]["launch"], "launched", "{case}");
        assert_eq!(outcome["process"]["exit_code"], 0, "{case}");
        assert_eq!(launches(run.cell.path()), 1, "{case}");
        observed.push((response.result, stdout));
    }
    assert_eq!(observed[0], observed[1], "split and whole writes differ");
}

/// Case 2, second half. The guard refuses the first line while a descendant
/// that left the process group keeps the pipes open. The bounded drain after
/// the kill is itself as long as the two-second time bound, so termination
/// always crosses it. The refusal stays first, its line is retained exactly,
/// the timeout and the stuck drain are secondary facts, and the call returns
/// within its bounds instead of waiting for the descendant.
#[test]
fn case_2_a_guard_refusal_keeps_its_line_and_stays_first_past_the_time_bound() {
    let _native = native();
    let run = direct("guard-escape", 2);
    let _escaped = Escaped(run.cell.path().join("escaped.pid"));
    let error = run.result.expect_err("the guard refuses");
    assert_eq!(error.code, "model_mismatch");
    assert!(
        run.elapsed < Duration::from_secs(10),
        "the call waited {:?} on an escaped descendant",
        run.elapsed
    );
    assert_eq!(file(&run.handle, "stdout"), line(WRONG_INIT));
    let outcome = outcome(&run.handle);
    assert_eq!(outcome["first_failure"]["code"], "model_mismatch");
    assert_eq!(outcome["parsed_delivery"], false);
    assert_eq!(outcome["process"]["killed_by_controller"], true);
    let secondary = secondary(&outcome);
    assert!(
        secondary
            .iter()
            .any(|fact| fact.starts_with("claude_timeout")),
        "the crossed time bound is not recorded: {secondary:?}"
    );
    assert!(
        secondary
            .iter()
            .any(|fact| fact.starts_with("claude_output_incomplete")),
        "the stuck drain is not recorded: {secondary:?}"
    );

    // A reader must not outlive its run because a descendant that left the
    // process group still holds the write end. The descendant itself observes
    // the read end closing, which is what proves the reader returned and
    // dropped both the pipe and the shared state of that run. The server is
    // long-lived, so a thread left blocked here would be a leak per run.
    let holder = descendant(&run.cell.path().join("escaped.pid"));
    let released = run.cell.path().join("pipe-closed");
    let deadline = Instant::now() + 2 * DRAIN_GRACE;
    while !released.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(25));
    }
    assert!(
        released.exists(),
        "a reader still held the pipe {:?} after the call returned",
        2 * DRAIN_GRACE
    );
    assert!(
        alive(holder),
        "the escaped descendant exited, so releasing its pipe proves nothing"
    );
}

/// A process that flushed a prefix and then outlived its bound returns that
/// exact durable prefix with the timeout.
#[test]
fn a_timeout_returns_its_exact_durable_prefix() {
    let _native = native();
    let run = direct("prefix-then-sleep", 2);
    let error = run.result.expect_err("the time bound");
    assert_eq!(error.code, "claude_timeout");
    assert!(run.elapsed < Duration::from_secs(10), "{:?}", run.elapsed);
    assert_eq!(file(&run.handle, "stdout"), line(INIT));
    assert_eq!(file(&run.handle, "stderr"), Vec::<u8>::new());
    assert_eq!(
        run.handle["retained_bytes"]["stdout"],
        json!(line(INIT).len())
    );
    let outcome = outcome(&run.handle);
    assert_eq!(outcome["first_failure"]["code"], "claude_timeout");
    assert_eq!(outcome["process"]["killed_by_controller"], true);
    assert_eq!(outcome["parsed_delivery"], false);
}

/// Missing final JSON never becomes a parsed delivery, and the prefix and the
/// observed exit status survive.
#[test]
fn a_missing_final_result_keeps_its_prefix_and_is_never_a_parsed_delivery() {
    let _native = native();
    let run = direct("no-final", 30);
    let error = run.result.expect_err("no final result");
    assert_eq!(error.code, "claude_output_unreadable");
    assert_eq!(file(&run.handle, "stdout"), line(INIT));
    let outcome = outcome(&run.handle);
    assert_eq!(outcome["parsed_delivery"], false);
    assert_eq!(outcome["process"]["exit_code"], 3);
    assert_eq!(outcome["process"]["killed_by_controller"], false);
    assert_eq!(outcome["first_failure"]["code"], "claude_output_unreadable");
}

/// Both streams share one bound. The chunk that reaches it keeps its prefix,
/// so exactly the bound is retained, each raw file is a prefix of exactly one
/// stream, and the truncation is explicit.
///
/// Each stream writes `OVERFLOW_PER_STREAM`, which is less than the bound, and
/// its own distinguishable byte. So the bound is reachable only by retaining
/// both streams in order: a capture that kept stdout only would stop at
/// `OVERFLOW_PER_STREAM`, and one that interleaved them would mix the bytes.
#[test]
fn combined_overflow_retains_exactly_the_bound_and_marks_the_truncation() {
    let _native = native();
    let run = direct("overflow", 120);
    let error = run.result.expect_err("the output bound");
    assert_eq!(error.code, "claude_output_too_large");
    let stdout = file(&run.handle, "stdout");
    let stderr = file(&run.handle, "stderr");
    assert_eq!((stdout.len() + stderr.len()) as u64, OUTPUT_BOUND);
    assert!(
        !stdout.is_empty() && !stderr.is_empty(),
        "one stream retained nothing: {} and {} bytes",
        stdout.len(),
        stderr.len()
    );
    assert!(
        stdout.len() as u64 <= OVERFLOW_PER_STREAM && stderr.len() as u64 <= OVERFLOW_PER_STREAM,
        "a stream retained more than it wrote"
    );
    assert!(
        stdout.iter().all(|byte| *byte == b'o'),
        "stdout is not a prefix"
    );
    assert!(
        stderr.iter().all(|byte| *byte == b'e'),
        "stderr is not a prefix"
    );
    assert_eq!(run.handle["truncated"], true);
    let outcome = outcome(&run.handle);
    assert_eq!(outcome["truncated"], true);
    assert_eq!(
        outcome["retained_bytes"]["stdout"].as_u64().unwrap()
            + outcome["retained_bytes"]["stderr"].as_u64().unwrap(),
        OUTPUT_BOUND
    );
}

// -------------------------------------------------------------- application --

/// A delivery and a guard refusal through the real application each carry
/// one handle, and it is exactly what a later read of that identity returns.
/// The intent binds identity and routing but no prompt text, and a refusal
/// records its attempt without inventing usage or cost.
#[test]
fn the_application_publishes_one_handle_on_delivery_and_on_refusal() {
    let _native = native();
    let state = temporary();
    let cell = temporary();
    let calls = Rc::new(Cell::new(0));
    let delivered = service(state.path(), &calls)
        .execute(&object(json!({
            "task": task("euro-split", cell.path()),
            "model": MODEL,
        })))
        .expect("delivered");
    assert_eq!(calls.get(), 1);
    assert_eq!(delivered["result"], "price €");
    let handle = &delivered["invocation_evidence"];
    assert_eq!(handle["capture_state"], "recorded");
    let id = handle["invocation_id"].as_str().expect("invocation id");
    assert_eq!(&inspect(state.path(), id).expect("read back"), handle);
    assert_eq!(outcome(handle)["parsed_delivery"], true);
    let intent: Value = serde_json::from_slice(&file(handle, "intent")).expect("intent");
    assert_eq!(intent["contract"], "scalens.invocation-evidence.v1");
    assert_eq!(intent["invocation_id"], json!(id));
    assert_eq!(intent["job_id"], Value::Null);
    assert_eq!(intent["delegation_id"], delivered["delegation_id"]);
    assert_eq!(intent["session_id"], delivered["session_id"]);
    assert_eq!(intent["requested_model"], MODEL);
    assert!(
        !intent.to_string().contains("fixture-case"),
        "the intent recorded prompt text"
    );

    let state = temporary();
    let cell = temporary();
    let calls = Rc::new(Cell::new(0));
    let refused = service(state.path(), &calls)
        .execute(&object(json!({
            "task": task("wrong-model", cell.path()),
            "model": MODEL,
        })))
        .expect_err("the guard refuses");
    assert_eq!(calls.get(), 1);
    assert_eq!(refused.code, "model_mismatch");
    let details = refused.details.expect("details");
    let handle = &details["invocation_evidence"];
    assert_eq!(handle["capture_state"], "recorded");
    let id = handle["invocation_id"].as_str().expect("invocation id");
    assert_eq!(&inspect(state.path(), id).expect("read back"), handle);
    assert_eq!(file(handle, "stdout"), line(WRONG_INIT));
    assert_eq!(outcome(handle)["first_failure"]["code"], "model_mismatch");
    let attempts = delegations(state.path());
    let [StoredEvent::Delegation(attempt)] = attempts.as_slice() else {
        panic!("expected one recorded attempt, found {attempts:?}");
    };
    assert_eq!(
        attempt.rejection.as_ref().expect("rejection").code,
        "model_mismatch"
    );
    assert_eq!(attempt.list_price_estimate_usd, None, "a cost was invented");
    assert_eq!(attempt.token_usage, None, "usage was invented");
}

/// A capture destination that cannot hold new evidence refuses before any
/// task process exists, and the existing content stays exactly as it was.
#[test]
fn an_unusable_capture_destination_launches_no_task_process() {
    let _native = native();
    for label in [
        "root is a file",
        "identity is a symlink",
        "identity is occupied",
    ] {
        let state = temporary();
        let cell = temporary();
        let foreign = temporary();
        let id = Uuid::new_v4();
        let root = state.path().join("invocations");
        let occupied = root.join(id.to_string());
        fs::write(foreign.path().join("kept"), b"foreign evidence").expect("foreign");
        match label {
            "root is a file" => fs::write(&root, b"not a directory").expect("root file"),
            "identity is a symlink" => {
                fs::create_dir_all(&root).expect("root");
                std::os::unix::fs::symlink(foreign.path(), &occupied).expect("symlink");
            }
            _ => {
                fs::create_dir_all(&occupied).expect("occupied");
                fs::write(occupied.join("stdout.raw"), b"earlier bytes").expect("earlier");
            }
        }
        let root_before = fs::symlink_metadata(&root).expect("root").file_type();
        let occupied_before = fs::symlink_metadata(&occupied)
            .ok()
            .map(|metadata| metadata.file_type());
        let calls = Rc::new(Cell::new(0));
        let error = service(state.path(), &calls)
            .execute_with_invocation(
                &object(json!({"task": task("euro-whole", cell.path()), "model": MODEL})),
                id,
            )
            .expect_err(label);
        assert_eq!(error.code, "invocation_evidence_unavailable", "{label}");
        assert_eq!(calls.get(), 0, "{label}: the provider was called");
        assert_eq!(
            launches(cell.path()),
            0,
            "{label}: a task process was launched"
        );
        assert!(
            delegations(state.path()).is_empty(),
            "{label}: an attempt was recorded"
        );
        assert_eq!(
            fs::symlink_metadata(&root).expect("root").file_type(),
            root_before
        );
        assert_eq!(
            fs::symlink_metadata(&occupied)
                .ok()
                .map(|metadata| metadata.file_type()),
            occupied_before,
            "{label}"
        );
        assert_eq!(
            snapshot(foreign.path()),
            vec![("kept".to_owned(), b"foreign evidence".to_vec())]
        );
        if label == "identity is occupied" {
            assert_eq!(
                snapshot(&occupied),
                vec![("stdout.raw".to_owned(), b"earlier bytes".to_vec())],
                "occupied evidence was replaced"
            );
        }
        if label == "root is a file" {
            assert_eq!(fs::read(&root).expect("root file"), b"not a directory");
        }
    }
}

// ------------------------------------------------------------- durable jobs --

/// A job invokes under its own ID. Its delivery and its guard refusal each
/// carry one handle, and retrieval by the job ID returns that same handle,
/// repeatedly and without a second launch.
#[test]
fn a_job_exposes_its_delivered_or_refused_invocation_under_its_own_id() {
    let _native = native();
    for (case, status) in [("euro-whole", "completed"), ("wrong-model", "failed")] {
        let state = temporary();
        let cell = temporary();
        let submission = json!({"task": task(case, cell.path()), "model": MODEL});
        let started = jobs::start(state.path(), case, submission).expect("admitted");
        let id = started["job_id"].as_str().expect("job id").to_owned();
        let calls = Rc::new(Cell::new(0));
        let invocation = Uuid::parse_str(&id).expect("job UUID");
        jobs::run_with_executor(state.path(), &id, |arguments: &Map<String, Value>| {
            service(state.path(), &calls).execute_with_invocation(arguments, invocation)
        })
        .expect("the outcome is recorded");
        let first = jobs::get(state.path(), &id).expect("retrieval");
        let second = jobs::get(state.path(), &id).expect("repeated retrieval");
        assert_eq!(first, second, "{case}");
        assert_eq!(first["status"], status, "{case}");
        let handle = &first["invocation_evidence"];
        assert_eq!(handle["invocation_id"], json!(id), "{case}");
        assert_eq!(handle["capture_state"], "recorded", "{case}");
        let reported = if status == "completed" {
            &first["result"]["invocation_evidence"]
        } else {
            &first["error"]["details"]["invocation_evidence"]
        };
        assert_eq!(reported, handle, "{case}");
        let intent: Value = serde_json::from_slice(&file(handle, "intent")).expect("intent");
        assert_eq!(intent["job_id"], json!(id), "{case}");
        assert_eq!(calls.get(), 1, "{case}");
        assert_eq!(launches(cell.path()), 1, "{case}");
    }
}

/// Evidence under a job identity that cannot be read as this contract is
/// refused by every consumer exactly as it stands: retrieval names it, and a
/// run of that job launches nothing and replaces nothing.
#[test]
fn malformed_job_evidence_is_refused_and_never_replaced() {
    let _native = native();
    let state = temporary();
    let cell = temporary();
    let submission = json!({"task": task("euro-whole", cell.path()), "model": MODEL});
    let started = jobs::start(state.path(), "malformed-evidence", submission).expect("admitted");
    let id = started["job_id"].as_str().expect("job id").to_owned();
    let directory = state.path().join("invocations").join(&id);
    fs::create_dir_all(&directory).expect("evidence directory");
    fs::write(directory.join("intent.json"), b"{not an intent").expect("malformed intent");
    let before = snapshot(&directory);

    let refused = jobs::get(state.path(), &id).expect_err("malformed evidence");
    assert_eq!(refused.code, "invocation_evidence_invalid");
    let calls = Rc::new(Cell::new(0));
    let invocation = Uuid::parse_str(&id).expect("job UUID");
    jobs::run_with_executor(state.path(), &id, |arguments: &Map<String, Value>| {
        service(state.path(), &calls).execute_with_invocation(arguments, invocation)
    })
    .expect("the refusal is recorded");
    assert_eq!(calls.get(), 0, "the provider was called");
    assert_eq!(launches(cell.path()), 0, "a task process was launched");
    assert_eq!(
        snapshot(&directory),
        before,
        "malformed evidence was replaced"
    );
    let record = state.path().join("jobs").join(format!("{id}.json"));
    let failed: Value = serde_json::from_slice(&fs::read(&record).expect("record")).unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error"]["code"], "invocation_evidence_unavailable");
    assert_eq!(
        jobs::get(state.path(), &id)
            .expect_err("still refused")
            .code,
        "invocation_evidence_invalid"
    );
    assert!(
        delegations(state.path()).is_empty(),
        "an attempt was recorded"
    );
}

/// The controller of the killed-controller case below, as its own process.
///
/// It is selected by exact name and is a no-op unless that parent test asked
/// for this exact state directory and job through the environment, so an
/// ordinary run executes it as an immediate no-op. This is test plumbing inside
/// `tests/`: it reaches execution only through the same public entry points the
/// parent uses and adds no production seam.
#[test]
fn case_1_controller_child() {
    let (Some(state), Some(job)) = (env::var_os(CONTROLLER_STATE), env::var_os(CONTROLLER_JOB))
    else {
        return;
    };
    let state = PathBuf::from(state);
    let job = job.to_string_lossy().into_owned();
    let invocation = Uuid::parse_str(&job).expect("job UUID");
    let calls = Rc::new(Cell::new(0));
    // The parent kills this process while its task process is still waiting,
    // so nothing here ever writes an outcome or a terminal receipt.
    let _ = jobs::run_with_executor(&state, &job, |arguments: &Map<String, Value>| {
        service(&state, &calls).execute_with_invocation(arguments, invocation)
    });
}

/// Case 1, with a real controller death. A separate OS process owns this job's
/// execution and is killed with SIGKILL once its task process flushed prefix P
/// and P is durable. Retrieval twice by the original job ID then finds P,
/// reports the job interrupted with an unknown capture, and neither retrieval,
/// a run, a production run nor a key replay launches a new task process.
///
/// A missing outcome is not evidence that nothing ran: the intent is written
/// before the launch and the outcome only after the process was reaped, so a
/// death anywhere between them, even after the task had finished its work,
/// leaves exactly this shape. P on disk is itself proof that a process ran,
/// which is why an unknown outcome is never permission to repeat the work.
#[test]
fn case_1_a_killed_controller_leaves_its_prefix_locatable_and_nothing_runs_again() {
    let _native = native();
    let state = temporary();
    let cell = temporary();
    let key = "case-1-controller-killed";
    let submission = json!({"task": task("flush-then-wait", cell.path()), "model": MODEL});
    let started = jobs::start(state.path(), key, submission.clone()).expect("admitted");
    let id = started["job_id"].as_str().expect("job id").to_owned();
    assert_eq!(
        started["invocation_evidence"]["capture_state"],
        "absent_intent"
    );
    let record = state.path().join("jobs").join(format!("{id}.json"));
    let directory = state.path().join("invocations").join(&id);
    let prefix = line(INIT);

    let mut controller = Command::new(env::current_exe().expect("test binary"))
        .args([CONTROLLER_TEST, "--exact", "--nocapture"])
        .env(CLAUDE_PATH, fixture())
        .env(CONTROLLER_STATE, state.path())
        .env(CONTROLLER_JOB, &id)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("controller process");
    // The controller is killed only once its task process flushed P and P is
    // durable: output that a capture wrote at the end of the call could never
    // be observed here at all.
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut flushed = Vec::new();
    while flushed != prefix && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
        flushed = fs::read(directory.join("stdout.raw")).unwrap_or_default();
    }
    unsafe {
        libc::kill(controller.id() as i32, libc::SIGKILL);
    }
    let died = controller.wait().expect("the controller is reaped");
    // The task process outlived its controller, in its own process group. It is
    // released so it exits instead of waiting out its own bound.
    fs::write(cell.path().join("release"), b"release").expect("release");
    assert_eq!(
        flushed,
        prefix,
        "P was not durable while the controller still ran; {} task launches, controller {died:?}",
        launches(cell.path())
    );
    assert!(
        !died.success(),
        "the controller finished instead of being killed"
    );
    assert_eq!(launches(cell.path()), 1);
    assert!(
        !directory.join("outcome.json").exists(),
        "an outcome was published"
    );
    let running: Value = serde_json::from_slice(&fs::read(&record).expect("record")).unwrap();
    assert_eq!(
        running["status"], "running",
        "the killed controller left no claim"
    );
    let evidence_before = snapshot(&directory);

    let first = jobs::get(state.path(), &id).expect("first retrieval");
    let settled = fs::read(&record).expect("settled record");
    let second = jobs::get(state.path(), &id).expect("second retrieval");
    assert_eq!(first, second, "a repeated retrieval changed the job");
    assert_eq!(first["status"], "interrupted");
    assert_eq!(first["error"], OWNER_LOST);
    let handle = &first["invocation_evidence"];
    assert_eq!(handle["invocation_id"], json!(id));
    assert_eq!(handle["directory"], json!(directory.to_string_lossy()));
    assert_eq!(handle["capture_state"], "unknown");
    assert_eq!(handle["retained_bytes"]["stdout"], json!(prefix.len()));
    assert_eq!(handle["truncated"], Value::Null);
    assert_eq!(
        file(handle, "stdout"),
        prefix,
        "P is not reachable from the job ID"
    );
    assert_eq!(&inspect(state.path(), &id).expect("read back"), handle);

    let invoked = Cell::new(0);
    jobs::run_with_executor(state.path(), &id, |_: &Map<String, Value>| {
        invoked.set(invoked.get() + 1);
        Err(BridgeError::internal("unknown work reached its executor"))
    })
    .expect("replay");
    jobs::run(state.path(), &id).expect("production replay");
    let replayed = jobs::start(state.path(), key, submission).expect("key replay");
    assert_eq!(invoked.get(), 0, "unknown work reached its executor");
    assert_eq!(launches(cell.path()), 1, "a new task process was launched");
    assert_eq!(replayed, second);
    assert_eq!(
        fs::read(&record).expect("record"),
        settled,
        "a settled job was rewritten"
    );
    assert_eq!(
        snapshot(&directory),
        evidence_before,
        "the evidence was changed"
    );
    assert_eq!(
        fs::read_dir(state.path().join("invocations"))
            .expect("invocations")
            .count(),
        1,
        "another invocation was created"
    );
    // The lost attempt reported nothing, so nothing was recorded or invented.
    assert!(delegations(state.path()).is_empty(), "a cost was invented");
}

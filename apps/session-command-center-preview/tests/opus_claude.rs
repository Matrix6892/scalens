use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeStreamGuard, DEFAULT_MODEL_FAMILY,
    ExtraUsage, MAX_CONCURRENT_SUBAGENTS, MAX_CONTROLLED_PROMPT_BYTES, MAX_SUBAGENTS,
    NATIVE_TMPDIR_BUDGET_BYTES, SubscriptionUsageSnapshot, UsageWindow,
    assert_prompt_within_context_budget, assert_quota_available, blocked_billing_environment,
    build_claude_args, build_claude_settings, build_claude_usage_args, call_claude,
    call_claude_with_evidence_at, combine_subscription_usage, credential_store_for_platform,
    enabled_claude_tools, native_tmpdir_is_honored, parse_claude_usage_command,
    parse_subscription_usage, parse_version, sanitized_environment, validate_runtime_models,
    validate_subscription_auth, version_at_least,
};
use session_command_center_preview::opus::evidence::TaskEvidence;
use session_command_center_preview::opus::policy::{
    ClaudeWorkflow, EffortLevel, ExecutionPolicy, FanoutMode, FilesystemAccess,
};

/// The exact Opus ID the fixture provider below reports.  It is an
/// observation, not the default: a family request accepts it until it retires.
const FIXTURE_OPUS: &str = "claude-opus-5-5";

static CLAUDE_ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[test]
fn ambiguous_deny_paths_refuse_before_any_provider_or_preflight() {
    let _lock = claude_environment_lock();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-provider-executable");
    let _env = ScopedEnvironment::new(&[("OPUS_BRIDGE_CLAUDE_PATH", &missing)]);
    for path in [
        "/tmp/pro[j]ect",
        "/tmp/project(old)",
        "/tmp/pro*ject",
        "/tmp/pro\nject",
    ] {
        for protected in [false, true] {
            let request = request(|r| {
                r.filesystem_access = FilesystemAccess::IsolatedWorktree;
                if protected {
                    r.protected_paths = vec![path.into()];
                } else {
                    r.source_root = Some(path.into());
                }
            });
            let error = call_claude(&request, None).expect_err("policy path must refuse");
            assert_eq!(error.code, "claude_permission_path_unrepresentable");
        }
    }
}

struct ScopedEnvironment {
    previous: Vec<(String, Option<OsString>)>,
}

impl ScopedEnvironment {
    fn new(values: &[(&str, &Path)]) -> Self {
        let mut previous = Vec::with_capacity(values.len());
        for (key, value) in values {
            previous.push(((*key).to_owned(), env::var_os(key)));
            // Environment mutation is process-global; the test-level lock below
            // serializes these fixtures, and Drop restores every prior value.
            unsafe { env::set_var(key, value.as_os_str()) };
        }
        Self { previous }
    }
}

impl Drop for ScopedEnvironment {
    fn drop(&mut self) {
        for (key, value) in self.previous.drain(..).rev() {
            unsafe {
                if let Some(value) = value {
                    env::set_var(key, value);
                } else {
                    env::remove_var(key);
                }
            }
        }
    }
}

fn claude_environment_lock() -> std::sync::MutexGuard<'static, ()> {
    CLAUDE_ENV_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        // A panic in one fixture must not mask every later fixture's result.
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn compile_claude_fixture(root: &Path) -> PathBuf {
    // This is a local Rust process fixture, not a provider invocation. It
    // records the environment that the public call_claude seam supplies and
    // emits the smallest valid stream-json response for the requested case.
    let source = root.join("claude_fixture.rs");
    let binary = root.join("claude-fixture");
    fs::write(
        &source,
        r##"
use std::env;
use std::fs;
use std::io::{self, Read, Write};

fn main() {
    let mut prompt = String::new();
    io::stdin().read_to_string(&mut prompt).expect("prompt");
    let cwd = env::current_dir().expect("cwd");
    fs::OpenOptions::new().create(true).append(true)
        .open(cwd.join("provider-calls.txt")).expect("call counter")
        .write_all(b"call\n").expect("record call");
    fs::write(cwd.join("provider-args.txt"), env::args().skip(1).collect::<Vec<_>>().join("\n"))
        .expect("argument observation");
    let tmpdir = env::var("TMPDIR").unwrap_or_default();
    let claude_tmpdir = env::var("CLAUDE_CODE_TMPDIR").unwrap_or_default();
    let scratch = if tmpdir.is_empty() {
        String::new()
    } else {
        let scratch = std::path::Path::new(&tmpdir).join("fixture-scratch");
        fs::create_dir_all(&scratch).expect("fixture scratch");
        scratch.display().to_string()
    };
    fs::write(
        cwd.join("provider-environment.txt"),
        format!(
            "TMPDIR={}\nCLAUDE_CODE_TMPDIR={}\nSCRATCH={}\n",
            tmpdir, claude_tmpdir, scratch
        ),
    ).expect("environment observation");

    if prompt == "terminal-replay" {
        let stream = fs::read(cwd.join("terminal-replay.jsonl")).expect("synthetic stream");
        io::stdout().write_all(&stream).expect("replay output");
        return;
    }

    let denial = prompt.contains("permission-denial");
    let usage_model = if prompt.contains("modelusage-opus-5") {
        "claude-opus-5"
    } else {
        "claude-opus-5-5"
    };
    println!(r#"{{"type":"system","subtype":"init","model":"claude-opus-5-5"}}"#);
    if denial {
        println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"reasoning-secret","session_id":"00000000-0000-4000-8000-000000000001","modelUsage":{{"{usage_model}":{{"inputTokens":11,"outputTokens":7}}}},"duration_ms":123.0,"duration_api_ms":101.0,"total_cost_usd":0.42,"usage":{{"input_tokens":11,"output_tokens":7}},"permission_denials":[{{"reasoning":"reasoning-secret"}}]}}"#);
    } else {
        println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"fixture-result","session_id":"00000000-0000-4000-8000-000000000001","modelUsage":{{"{usage_model}":{{"inputTokens":11,"outputTokens":7}}}},"duration_ms":123.0,"duration_api_ms":101.0,"total_cost_usd":0.42,"usage":{{"input_tokens":11,"output_tokens":7}},"permission_denials":[]}}"#);
    }
}
"##,
    )
    .expect("write Claude fixture source");
    let result = Command::new("rustc")
        .args(["--edition=2024"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("compile Claude fixture");
    assert!(
        result.status.success(),
        "Claude fixture compilation failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    binary
}

fn terminal_result() -> Value {
    json!({
        "type": "result", "subtype": "success", "is_error": false,
        "result": "fixture-result", "session_id": "00000000-0000-4000-8000-000000000001",
        "modelUsage": {FIXTURE_OPUS: {"inputTokens": 11, "outputTokens": 7}},
        "permission_denials": [], "usage": {"input_tokens": 11, "output_tokens": 7},
        "fixture_unknown_field": {"a": 1, "b": 2}
    })
}

const REORDERED_TERMINAL_RESULT: &str = r#"{"fixture_unknown_field":{"b":2,"a":1},"usage":{"output_tokens":7,"input_tokens":11},"permission_denials":[],"modelUsage":{"claude-opus-5-5":{"outputTokens":7,"inputTokens":11}},"session_id":"00000000-0000-4000-8000-000000000001","result":"fixture-result","is_error":false,"subtype":"success","type":"result"}"#;

fn terminal_replay_cases() -> Vec<(&'static str, Vec<Value>, Option<&'static str>)> {
    let success = terminal_result();
    let changed = |field: &str, value: Value| {
        let mut result = success.clone();
        result[field] = value;
        result
    };
    let mut failed = changed("is_error", json!(true));
    failed["subtype"] = json!("error_during_execution");
    vec![
        ("single-success", vec![success.clone()], None),
        (
            "identical-repeat",
            vec![success.clone(), success.clone()],
            None,
        ),
        (
            "denial-then-success",
            vec![
                changed("permission_denials", json!([{"tool_name":"Write"}])),
                success.clone(),
            ],
            Some("claude_result_conflict"),
        ),
        (
            "failed-then-success",
            vec![failed, success.clone()],
            Some("claude_result_conflict"),
        ),
        (
            "malformed-then-success",
            vec![changed("result", json!(42)), success.clone()],
            Some("claude_result_unreadable"),
        ),
        (
            "success-then-malformed",
            vec![success.clone(), changed("result", json!(42))],
            Some("claude_result_unreadable"),
        ),
        (
            "wrong-session-then-right",
            vec![
                changed("session_id", json!("00000000-0000-4000-8000-000000000002")),
                success.clone(),
            ],
            Some("claude_result_conflict"),
        ),
        (
            "unknown-field-conflict",
            vec![
                success.clone(),
                changed("fixture_unknown_field", json!({"a":2,"b":2})),
            ],
            Some("claude_result_conflict"),
        ),
        (
            "null-versus-absent",
            vec![success.clone(), changed("duration_ms", Value::Null)],
            Some("claude_result_conflict"),
        ),
    ]
}

#[test]
fn stream_guard_keeps_the_first_full_terminal_result() {
    for (name, events, expected_error) in terminal_replay_cases() {
        let mut guard = ClaudeStreamGuard::new(FanoutMode::None);
        let mut first = None;
        let outcome = events.iter().try_for_each(|event| {
            let outcome = guard.consume(event);
            if first.is_none() && outcome.is_ok() {
                first = guard.final_result.clone();
            }
            outcome
        });
        assert_eq!(
            outcome.err().map(|error| error.code),
            expected_error.map(str::to_owned),
            "{name}"
        );
        assert_eq!(guard.final_result, first, "first result changed in {name}");
    }
    // Equality is JSON value equality, including unknown fields and nested
    // objects; serialization order is not invocation identity.
    let reordered: Value = serde_json::from_str(REORDERED_TERMINAL_RESULT).unwrap();
    let mut guard = ClaudeStreamGuard::new(FanoutMode::None);
    guard.consume(terminal_result()).unwrap();
    let first = guard.final_result.clone();
    guard.consume(reordered).expect("reordered duplicate");
    assert_eq!(guard.final_result, first);
}

#[test]
fn terminal_result_replays_use_one_executor_and_keep_received_evidence() {
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().unwrap();
    let executable = compile_claude_fixture(root.path());
    let mut status = fresh_preflight();
    status.auth.subscription_type = "Pro".into();
    status.subscription_usage.subscription_type = "pro".into();
    for (name, events, expected_error) in terminal_replay_cases() {
        let cwd = root.path().join(name);
        fs::create_dir(&cwd).unwrap();
        let stream = events
            .iter()
            .enumerate()
            .map(|(index, event)| {
                if name == "identical-repeat" && index == 1 {
                    format!("{REORDERED_TERMINAL_RESULT}\n")
                } else {
                    format!("{event}\n")
                }
            })
            .collect::<String>();
        fs::write(cwd.join("terminal-replay.jsonl"), &stream).unwrap();
        let request = request(|r| {
            r.cwd = cwd.display().to_string();
            r.filesystem_access = FilesystemAccess::None;
            r.worktree_root = None;
            r.workflow = ClaudeWorkflow::None;
            r.web_enabled = true;
            r.prompt = "terminal-replay".into();
        });
        let evidence = TaskEvidence::create(
            root.path(),
            uuid::Uuid::new_v4(),
            json!({"fixture":name}).as_object().unwrap().clone(),
        )
        .unwrap();
        let outcome = call_claude_with_evidence_at(&executable, &request, Some(&status), &evidence);
        assert_eq!(
            outcome.as_ref().err().map(|error| error.code.as_str()),
            expected_error,
            "{name}"
        );
        if let Ok(response) = &outcome {
            assert_eq!(response.result, "fixture-result", "{name}");
            assert_eq!(response.session_id, request.session_id);
            assert_eq!(response.subscription_usage.subscription_type, "pro");
        }
        evidence.publish_outcome(outcome.as_ref().err()).unwrap();
        let handle = evidence.handle();
        assert_eq!(
            fs::read_to_string(handle["stdout"].as_str().unwrap()).unwrap(),
            stream,
            "{name}"
        );
        let recorded: Value =
            serde_json::from_slice(&fs::read(handle["outcome"].as_str().unwrap()).unwrap())
                .unwrap();
        assert_eq!(
            recorded["parsed_delivery"],
            json!(expected_error.is_none()),
            "{name}"
        );
        assert_eq!(
            recorded["first_failure"]["code"],
            json!(expected_error),
            "{name}"
        );
        assert_eq!(
            fs::read_to_string(cwd.join("provider-calls.txt")).unwrap(),
            "call\n",
            "{name}"
        );
        let args = fs::read_to_string(cwd.join("provider-args.txt")).unwrap();
        let args = args.lines().collect::<Vec<_>>();
        let after = |flag| args[args.iter().position(|arg| *arg == flag).unwrap() + 1];
        assert_eq!(after("--model"), models::OPUS);
        assert_eq!(after("--permission-mode"), "dontAsk");
        let settings: Value = serde_json::from_str(after("--settings")).unwrap();
        assert!(
            settings["permissions"]["allow"]
                .as_array()
                .unwrap()
                .iter()
                .any(|rule| rule == "WebSearch")
        );
        assert_eq!(settings["sandbox"]["allowUnsandboxedCommands"], false);
    }
}

#[test]
fn late_foreign_model_replay_never_delivers_an_earlier_success() {
    let fixture: Value = serde_json::from_str(include_str!(
        "fixtures/claude_protocol/late_foreign_model.json"
    ))
    .unwrap();
    assert_eq!(fixture["metadata"]["kind"], "synthetic");
    let stream = fixture["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| format!("{event}\n"))
        .collect::<String>();
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("late-identity-cell");
    fs::create_dir(&cwd).unwrap();
    fs::write(cwd.join("terminal-replay.jsonl"), &stream).unwrap();
    let executable = compile_claude_fixture(root.path());
    let request = request(|r| {
        r.cwd = cwd.display().to_string();
        r.filesystem_access = FilesystemAccess::None;
        r.worktree_root = None;
        r.workflow = ClaudeWorkflow::None;
        r.prompt = "terminal-replay".into();
    });
    let evidence = TaskEvidence::create(
        root.path(),
        uuid::Uuid::new_v4(),
        json!({"fixture_metadata":fixture["metadata"]})
            .as_object()
            .unwrap()
            .clone(),
    )
    .unwrap();
    let error =
        call_claude_with_evidence_at(&executable, &request, Some(&fresh_preflight()), &evidence)
            .expect_err("late model identity must refuse the earlier success");
    assert_eq!(error.code, fixture["metadata"]["expected_failure"]);
    let details = error.details.as_ref().unwrap();
    assert_eq!(details["requested_model"], models::OPUS);
    assert_eq!(details["actual_model"], "claude-sonnet-5");
    // Cost is unobserved on this refused delivery, never inferred from the
    // success-shaped prefix or replaced by zero.
    assert!(!details.contains_key("observed_cost"));
    evidence.publish_outcome(Some(&error)).unwrap();
    let handle = evidence.handle();
    let recorded: Value =
        serde_json::from_slice(&fs::read(handle["outcome"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(recorded["parsed_delivery"], false);
    assert_eq!(recorded["first_failure"]["code"], "model_mismatch");
    assert_eq!(
        fs::read_to_string(handle["stdout"].as_str().unwrap()).unwrap(),
        stream
    );
    assert_eq!(
        fs::read_to_string(cwd.join("provider-calls.txt")).unwrap(),
        "call\n"
    );
    let args = fs::read_to_string(cwd.join("provider-args.txt")).unwrap();
    let args = args.lines().collect::<Vec<_>>();
    let after = |flag| args[args.iter().position(|arg| *arg == flag).unwrap() + 1];
    assert_eq!(after("--model"), models::OPUS);
    assert_eq!(after("--session-id"), request.session_id);
    assert_eq!(after("--tools"), "");
    assert_eq!(after("--permission-mode"), "dontAsk");
    let settings: Value = serde_json::from_str(after("--settings")).unwrap();
    assert_eq!(settings["sandbox"]["allowUnsandboxedCommands"], false);
    // Retrieval uses the same identity and neither mutates nor redispatches.
    assert_eq!(
        session_command_center_preview::opus::evidence::inspect(
            root.path(),
            evidence.invocation_id()
        )
        .unwrap(),
        handle
    );
    assert_eq!(
        fs::read_to_string(cwd.join("provider-calls.txt")).unwrap(),
        "call\n"
    );
}

fn fresh_preflight() -> ClaudePreflight {
    ClaudePreflight {
        ok: true,
        harness: None,
        claude_path: "test-fixture".to_owned(),
        claude_version: "2.1.220".to_owned(),
        auth: AuthStatus {
            logged_in: true,
            auth_method: "claude.ai".to_owned(),
            api_provider: "firstParty".to_owned(),
            subscription_type: "Max".to_owned(),
        },
        required_model: DEFAULT_MODEL_FAMILY.to_owned(),
        billing_mode: "claude.ai_subscription".to_owned(),
        subscription_usage: parse_subscription_usage(
            usage_payload(json!({})),
            "max",
            chrono::Utc::now().to_rfc3339(),
        )
        .expect("fresh subscription usage fixture"),
    }
}

fn observed_environment(cwd: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(cwd.join("provider-environment.txt"))
        .expect("Claude fixture environment observation")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

fn usage_payload(overrides: Value) -> Value {
    let mut payload = json!({
        "five_hour": {"utilization": 21, "resets_at": "five"},
        "seven_day": {"utilization": 35, "resets_at": "week"},
        "seven_day_opus": {"utilization": 42, "resets_at": "opus"},
        "extra_usage": {
            "is_enabled": false,
            "utilization": 0,
            "monthly_limit": 0,
            "used_credits": 0
        }
    });
    if let (Some(base), Some(extra)) = (payload.as_object_mut(), overrides.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
    payload
}

fn usage_command_payload(result: &str) -> Value {
    json!({
        "is_error": false,
        "duration_api_ms": 0,
        "num_turns": 0,
        "total_cost_usd": 0,
        "usage": {
            "input_tokens": 0,
            "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 0,
            "output_tokens": 0
        },
        "modelUsage": {},
        "subtype": "success",
        "result": result
    })
}

fn request(overrides: impl FnOnce(&mut ClaudeRequest)) -> ClaudeRequest {
    let mut request = ClaudeRequest {
        model: DEFAULT_MODEL_FAMILY.into(),
        prompt: "Review the supplied project.".to_owned(),
        cwd: "/bridge/worktree".to_owned(),
        session_id: "00000000-0000-4000-8000-000000000001".to_owned(),
        resume_session: false,
        effort: EffortLevel::High,
        filesystem_access: FilesystemAccess::IsolatedWorktree,
        workflow: ClaudeWorkflow::Verify,
        fanout: FanoutMode::None,
        web_enabled: false,
        timeout_seconds: 600,
        worktree_root: Some("/bridge/worktree".to_owned()),
        source_root: Some("/source/repository".to_owned()),
        git_common_dir: Some("/source/repository/.git".to_owned()),
        heavy_execution: false,
        protected_paths: Vec::new(),
        prepared_writable_paths: None,
        execution_policy: None,
        read_denied_paths: Vec::new(),
    };
    overrides(&mut request);
    request
}

#[test]
fn blocks_billing_environment_and_scrubs_child_environment() {
    let environment = BTreeMap::from([
        ("HOME".to_owned(), "/safe-home".to_owned()),
        ("PATH".to_owned(), "/bin".to_owned()),
        ("LANG".to_owned(), "en_US.UTF-8".to_owned()),
        ("ANTHROPIC_API_KEY".to_owned(), "secret".to_owned()),
        ("CLAUDE_CODE_USE_BEDROCK".to_owned(), "1".to_owned()),
        ("AWS_PROFILE".to_owned(), "paid-provider".to_owned()),
        ("SAFE_VALUE".to_owned(), "must-not-leak".to_owned()),
    ]);
    assert_eq!(
        blocked_billing_environment(&environment),
        [
            "ANTHROPIC_API_KEY",
            "AWS_PROFILE",
            "CLAUDE_CODE_USE_BEDROCK"
        ]
    );
    let clean = sanitized_environment(&environment);
    assert_eq!(clean.get("HOME"), Some(&"/safe-home".to_owned()));
    assert_eq!(clean.get("PATH"), Some(&"/bin".to_owned()));
    assert!(!clean.contains_key("SAFE_VALUE"));
    assert_eq!(
        clean.get("CLAUDE_CODE_SUBAGENT_MODEL"),
        Some(&"opus".to_owned())
    );
    assert_eq!(
        clean.get("CLAUDE_CODE_MAX_SUBAGENTS_PER_SESSION"),
        Some(&MAX_SUBAGENTS.to_string())
    );
    assert_eq!(
        clean.get("CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS"),
        Some(&MAX_CONCURRENT_SUBAGENTS.to_string())
    );
    assert_eq!(
        clean.get("CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH"),
        Some(&"1".to_owned())
    );
    assert_eq!(
        clean.get("DISABLE_EXTRA_USAGE_COMMAND"),
        Some(&"1".to_owned())
    );
    assert_eq!(
        clean.get("ENABLE_CLAUDEAI_MCP_SERVERS"),
        Some(&"false".to_owned())
    );
}

#[test]
fn validates_version_model_and_subscription_auth() {
    assert_eq!(parse_version("2.1.220 (Claude Code)").unwrap(), (2, 1, 220));
    assert!(version_at_least("2.1.220 (Claude Code)", "2.1.220").unwrap());
    assert!(version_at_least("2.2.0", "2.1.220").unwrap());
    assert!(!version_at_least("2.1.219", "2.1.220").unwrap());
    assert_eq!(
        parse_version("unknown").unwrap_err().code,
        "claude_version_unknown"
    );

    let models = serde_json::from_value::<Value>(json!({"claude-opus-5-5": {}}))
        .unwrap()
        .as_object()
        .cloned()
        .unwrap();
    assert_eq!(
        validate_runtime_models(&models).unwrap(),
        vec!["claude-opus-5-5".to_owned()]
    );
    assert_eq!(
        validate_runtime_models(&serde_json::Map::new())
            .unwrap_err()
            .code,
        "model_identity_missing"
    );
    let fallback = serde_json::from_value::<Value>(json!({"claude-sonnet-5": {}}))
        .unwrap()
        .as_object()
        .cloned()
        .unwrap();
    assert_eq!(
        validate_runtime_models(&fallback).unwrap_err().code,
        "model_mismatch"
    );

    let auth = AuthStatus {
        logged_in: true,
        auth_method: "claude.ai".to_owned(),
        api_provider: "firstParty".to_owned(),
        subscription_type: "Max".to_owned(),
    };
    assert_eq!(
        validate_subscription_auth(&auth, 0)
            .unwrap()
            .subscription_type,
        "max"
    );
    assert_eq!(
        validate_subscription_auth(&auth, 1).unwrap_err().code,
        "auth_not_subscription"
    );
    assert_eq!(
        validate_subscription_auth(
            &AuthStatus {
                auth_method: "api_key".to_owned(),
                ..auth
            },
            0,
        )
        .unwrap_err()
        .code,
        "auth_not_subscription"
    );
}

#[test]
fn claude_ai_pro_and_max_auth_preserve_the_observed_tariff() {
    for tariff in ["pro", "Pro", "pRo", "max", "Max", "MAX"] {
        let auth = AuthStatus {
            logged_in: true,
            auth_method: "claude.ai".to_owned(),
            api_provider: "firstParty".to_owned(),
            subscription_type: tariff.to_owned(),
        };
        let validated = validate_subscription_auth(&auth, 0).unwrap();
        assert_eq!(validated.subscription_type, tariff.to_lowercase());
        assert_eq!(validated.auth_method, auth.auth_method);
        assert_eq!(validated.api_provider, auth.api_provider);
        assert!(validated.logged_in);
    }
}

#[test]
fn tariff_names_never_replace_first_party_subscription_auth_proof() {
    for tariff in ["pro", "max"] {
        for (logged_in, method, provider, exit_code) in [
            (false, "claude.ai", "firstParty", 0),
            (true, "claude.ai", "firstParty", 1),
            (true, "api_key", "firstParty", 0),
            (true, "console", "firstParty", 0),
            (true, "", "firstParty", 0),
            (true, "claude.ai", "bedrock", 0),
            (true, "claude.ai", "vertex", 0),
            (true, "claude.ai", "external", 0),
            (true, "claude.ai", "", 0),
        ] {
            let auth = AuthStatus {
                logged_in,
                auth_method: method.to_owned(),
                api_provider: provider.to_owned(),
                subscription_type: tariff.to_owned(),
            };
            let error = validate_subscription_auth(&auth, exit_code).unwrap_err();
            assert_eq!(error.code, "auth_not_subscription");
            let details = error.details.unwrap();
            assert_eq!(details["subscription_type"], tariff);
            assert_eq!(details["logged_in"], logged_in);
            assert_eq!(details["auth_method"], method);
            assert_eq!(details["api_provider"], provider);
        }
    }
    for tariff in ["", "unknown", "free", "team", "max-fake", "pro "] {
        let auth = AuthStatus {
            logged_in: true,
            auth_method: "claude.ai".to_owned(),
            api_provider: "firstParty".to_owned(),
            subscription_type: tariff.to_owned(),
        };
        let error = validate_subscription_auth(&auth, 0).unwrap_err();
        assert_eq!(error.code, "auth_not_subscription");
        assert_eq!(error.details.unwrap()["subscription_type"], tariff);
    }
}

#[test]
fn pro_and_max_usage_keep_disabled_credit_and_quota_reserve_guards() {
    for tariff in ["pro", "max"] {
        for (utilization, heavy, admitted) in [
            (74.99, true, true),
            (75.0, true, false),
            (89.99, false, true),
            (90.0, false, false),
        ] {
            let usage = parse_subscription_usage(
                usage_payload(json!({
                    "seven_day_opus": {"utilization": utilization, "resets_at": null}
                })),
                tariff,
                "now",
            )
            .unwrap();
            assert_eq!(usage.subscription_type, tariff);
            assert_eq!(usage.billing_mode, "claude.ai_subscription");
            assert!(!usage.extra_usage.enabled);
            let result = assert_quota_available(&usage, heavy);
            if admitted {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err().code, "subscription_quota_reserve");
            }
        }
        for (overrides, code) in [
            (
                json!({"extra_usage": {"is_enabled": true}}),
                "extra_usage_enabled",
            ),
            (json!({"extra_usage": {}}), "extra_usage_status_unknown"),
            (
                json!({"five_hour": {"utilization": "unknown"}}),
                "subscription_usage_unknown",
            ),
        ] {
            assert_eq!(
                parse_subscription_usage(usage_payload(overrides), tariff, "now")
                    .unwrap_err()
                    .code,
                code
            );
        }
    }
}

#[test]
fn parses_free_usage_and_combines_quota_conservatively() {
    let command = parse_claude_usage_command(
        usage_command_payload(
            "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 21% used · resets Jul 25 at 10pm\nCurrent week (all models): 35% used · resets Jul 30 at 3am\nCurrent week (Opus): 42% used · resets Jul 30 at 3am",
        ),
        "2026-07-25T20:00:00Z",
    )
    .unwrap();
    assert_eq!(command.five_hour.as_ref().unwrap().utilization, 21.0);
    assert_eq!(command.seven_day.as_ref().unwrap().utilization, 35.0);
    assert_eq!(command.seven_day_opus.as_ref().unwrap().utilization, 42.0);

    let endpoint = parse_subscription_usage(
        usage_payload(json!({
            "five_hour": {"utilization": 22, "resets_at": "endpoint-five"},
            "seven_day": {"utilization": 34, "resets_at": "endpoint-week"},
            "seven_day_opus": {"utilization": 41, "resets_at": "endpoint-opus"}
        })),
        "max",
        "2026-07-25T20:00:01Z",
    )
    .unwrap();
    let combined = combine_subscription_usage(&command, &endpoint);
    assert_eq!(
        combined.source,
        "claude_code_usage_command+claude_subscription_usage_endpoint"
    );
    assert_eq!(combined.five_hour.utilization, 22.0);
    assert_eq!(combined.seven_day.utilization, 35.0);
    assert_eq!(combined.seven_day_opus.as_ref().unwrap().utilization, 42.0);
    assert_eq!(combined.maximum_relevant_utilization, 42.0);
    assert!(!combined.extra_usage.enabled);
}

#[test]
fn usage_proof_fails_closed_for_paid_stale_or_ambiguous_results() {
    let paid = usage_command_payload(
        "You are currently using your subscription to power your Claude Code usage",
    );
    let mut paid = paid;
    paid["duration_api_ms"] = json!(1);
    assert_eq!(
        parse_claude_usage_command(paid, "now").unwrap_err().code,
        "usage_preflight_not_free"
    );
    assert_eq!(
        parse_claude_usage_command(
            usage_command_payload(
                "You are currently using your overages to power your Claude Code usage"
            ),
            "now",
        )
        .unwrap_err()
        .code,
        "extra_usage_detected"
    );
    assert_eq!(
        parse_claude_usage_command(
            usage_command_payload("You are currently using your subscription to power your Claude Code usage\nShowing last-known usage"),
            "now",
        )
        .unwrap_err()
        .code,
        "subscription_usage_stale"
    );
    assert_eq!(
        parse_claude_usage_command(usage_command_payload("Billing mode unavailable"), "now")
            .unwrap_err()
            .code,
        "auth_not_subscription"
    );
    assert_eq!(
        parse_claude_usage_command("not json", "now")
            .unwrap_err()
            .code,
        "subscription_usage_unreadable"
    );

    assert_eq!(
        parse_subscription_usage(
            usage_payload(json!({"extra_usage": {"utilization": 0}})),
            "max",
            "now",
        )
        .unwrap_err()
        .code,
        "extra_usage_status_unknown"
    );
    assert_eq!(
        parse_subscription_usage(
            usage_payload(json!({
                "extra_usage": {"is_enabled": true, "utilization": 0}
            })),
            "max",
            "now",
        )
        .unwrap_err()
        .code,
        "extra_usage_enabled"
    );
    let inactive = parse_subscription_usage(
        usage_payload(json!({"five_hour": {"utilization": null, "resets_at": null}})),
        "max",
        "now",
    )
    .unwrap();
    assert_eq!(inactive.five_hour.utilization, 0.0);
}

#[test]
fn quota_and_prompt_limits_are_strict() {
    let usage = SubscriptionUsageSnapshot {
        checked_at: "now".to_owned(),
        source: "test".to_owned(),
        billing_mode: "claude.ai_subscription".to_owned(),
        subscription_type: "max".to_owned(),
        subscription_confirmed: true,
        five_hour: UsageWindow {
            utilization: 90.0,
            resets_at: None,
        },
        seven_day: UsageWindow {
            utilization: 0.0,
            resets_at: None,
        },
        seven_day_opus: None,
        seven_day_models: Default::default(),
        extra_usage: ExtraUsage {
            enabled: false,
            utilization: None,
            monthly_limit: None,
            used_credits: None,
        },
        maximum_relevant_utilization: 90.0,
    };
    assert_eq!(
        assert_quota_available(&usage, false).unwrap_err().code,
        "subscription_quota_reserve"
    );
    assert!(
        assert_quota_available(
            &SubscriptionUsageSnapshot {
                maximum_relevant_utilization: 89.99,
                ..usage.clone()
            },
            false
        )
        .is_ok()
    );
    assert_eq!(
        assert_quota_available(
            &SubscriptionUsageSnapshot {
                maximum_relevant_utilization: 75.0,
                ..usage.clone()
            },
            true
        )
        .unwrap_err()
        .code,
        "subscription_quota_reserve"
    );
    assert!(assert_prompt_within_context_budget(&"x".repeat(MAX_CONTROLLED_PROMPT_BYTES)).is_ok());
    assert_eq!(
        assert_prompt_within_context_budget(&"x".repeat(MAX_CONTROLLED_PROMPT_BYTES + 1))
            .unwrap_err()
            .code,
        "context_budget_exceeded"
    );
}

#[test]
fn builds_zero_tool_usage_command_and_sandboxed_request() {
    let usage_args = build_claude_usage_args();
    let value_after = |flag: &str| {
        usage_args
            .iter()
            .position(|value| value == flag)
            .and_then(|index| usage_args.get(index + 1))
            .cloned()
    };
    assert_eq!(value_after("--tools"), Some(String::new()));
    // The usage probe and a default call launch the Opus alias.
    assert_eq!(value_after("--model"), Some("opus".to_owned()));
    assert_eq!(value_after("--effort"), Some("low".to_owned()));
    assert_eq!(value_after("--output-format"), Some("json".to_owned()));
    assert_eq!(usage_args.last(), Some(&"-p".to_owned()));
    assert!(!usage_args.iter().any(|arg| arg == "--fallback-model"));

    let mut delegated = request(|request| {
        request.fanout = FanoutMode::Small;
        request.web_enabled = true;
        request.resume_session = true;
        request.heavy_execution = true;
    });
    let args = build_claude_args(&delegated, None);
    assert_eq!(
        args.iter().find_map(|arg| (arg == "--model")
            .then(|| args[args.iter().position(|value| value == "--model").unwrap() + 1].clone())),
        Some("opus".to_owned())
    );
    assert!(
        args.windows(2)
            .any(|pair| { pair[0] == "--resume" && pair[1] == delegated.session_id })
    );
    assert!(!args.iter().any(|arg| arg == "--fallback-model"));
    let system_prompt = args[args
        .iter()
        .position(|arg| arg == "--append-system-prompt")
        .unwrap()
        + 1]
    .clone();
    assert!(system_prompt.contains("Plan and analyze privately in English."));
    assert!(system_prompt.contains("Do not reveal chain-of-thought"));
    assert!(system_prompt.contains("natural, idiomatic Russian"));
    assert!(system_prompt.contains("Every subagent must use opus."));
    assert!(
        system_prompt.contains(
            "Root (the host-selected latest Astra in Codex or latest Opus in Claude Code)"
        )
    );
    // The standing prompt names no model version, so a release edits nothing.
    assert!(!system_prompt.contains(latest(models::OPUS)));
    assert!(!system_prompt.contains(latest(models::ASTRA)));
    assert!(!system_prompt.contains("gpt-5.6-sol"));
    assert!(system_prompt.contains("Exactly one Root owns this task"));
    assert!(system_prompt.contains("A delegated actor never becomes Root"));
    assert!(!system_prompt.contains("reporting only to GPT-5.6 Sol"));

    let settings = build_claude_settings(&delegated);
    assert_eq!(settings["sandbox"]["enabled"], json!(true));
    assert_eq!(settings["sandbox"]["failIfUnavailable"], json!(true));
    assert_eq!(
        settings["sandbox"]["filesystem"]["allowWrite"],
        json!(["/bridge/worktree"])
    );
    assert_eq!(
        settings["sandbox"]["filesystem"]["allowRead"],
        json!(["/source/repository/.git"])
    );
    assert!(
        settings["sandbox"]["filesystem"]["denyRead"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "/source/repository")
    );
    assert!(
        settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "Bash(git push *)")
    );
    assert_eq!(
        enabled_claude_tools(&delegated),
        vec![
            "Read".to_owned(),
            "Glob".to_owned(),
            "Grep".to_owned(),
            "Edit".to_owned(),
            "Write".to_owned(),
            "Bash".to_owned(),
            "WebSearch".to_owned(),
            "WebFetch".to_owned(),
            "Agent".to_owned()
        ]
    );
    delegated.filesystem_access = FilesystemAccess::None;
    delegated.fanout = FanoutMode::None;
    delegated.web_enabled = false;
    delegated.workflow = ClaudeWorkflow::None;
    assert!(enabled_claude_tools(&delegated).is_empty());
}

#[test]
fn public_web_search_launch_grants_only_the_admitted_native_tool() {
    for (web_enabled, execution_policy, admitted) in [
        (false, None, false),
        (true, None, true),
        (true, Some(ExecutionPolicy::EditOnlyV1), false),
    ] {
        let delegated = request(|r| {
            r.filesystem_access = FilesystemAccess::None;
            r.fanout = FanoutMode::None;
            r.workflow = ClaudeWorkflow::None;
            r.web_enabled = web_enabled;
            r.execution_policy = execution_policy;
        });
        let args = build_claude_args(&delegated, None);
        let after = |flag: &str| &args[args.iter().position(|arg| arg == flag).unwrap() + 1];
        let settings: Value = serde_json::from_str(after("--settings")).unwrap();
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert_eq!(after("--permission-mode"), "dontAsk");
        assert_eq!(
            after("--tools").split(',').any(|tool| tool == "WebSearch"),
            admitted
        );
        assert_eq!(allow.iter().any(|rule| rule == "WebSearch"), admitted);
        for unrelated in ["WebFetch", "Bash", "Read", "Write", "Edit", "Agent"] {
            assert!(!allow.iter().any(|rule| rule == unrelated));
        }
        assert_eq!(settings["sandbox"]["enabled"], json!(true));
        assert_eq!(settings["sandbox"]["failIfUnavailable"], json!(true));
        assert_eq!(
            settings["sandbox"]["allowUnsandboxedCommands"],
            json!(false)
        );
        assert_eq!(settings["sandbox"]["network"]["allowedDomains"], json!([]));
    }
}

#[test]
fn stream_guard_bounds_direct_workflow_and_model_activity() {
    let mut disabled = ClaudeStreamGuard::new(FanoutMode::None);
    assert_eq!(
        disabled
            .consume(json!({
                "type": "assistant",
                "message": {
                    "model": FIXTURE_OPUS,
                    "content": [{"type": "tool_use", "name": "Agent", "id": "a"}]
                }
            }))
            .unwrap_err()
            .code,
        "unexpected_subagent"
    );

    let mut guard = ClaudeStreamGuard::new(FanoutMode::Small);
    for index in 0..MAX_SUBAGENTS {
        let id = format!("agent-{index}");
        guard
            .consume(json!({
                "type": "assistant",
                "message": {
                    "model": FIXTURE_OPUS,
                    "content": [{"type": "tool_use", "name": "Agent", "id": id}]
                }
            }))
            .unwrap();
        guard
            .consume(json!({
                "type": "user",
                "message": {
                    "content": [{"type": "tool_result", "tool_use_id": id, "content": "done"}]
                }
            }))
            .unwrap();
    }
    assert_eq!(guard.total_agent_calls, MAX_SUBAGENTS);
    assert_eq!(guard.max_concurrent_agent_calls, 1);
    assert_eq!(
        guard
            .consume(json!({
                "type": "assistant",
                "message": {
                    "model": FIXTURE_OPUS,
                    "content": [{"type": "tool_use", "name": "Agent", "id": "too-many"}]
                }
            }))
            .unwrap_err()
            .code,
        "fanout_limit_exceeded"
    );

    let mut concurrent = ClaudeStreamGuard::new(FanoutMode::Small);
    assert_eq!(
        concurrent
            .consume(json!({
                "type": "assistant",
                "message": {
                    "model": FIXTURE_OPUS,
                    "content": [
                        {"type": "tool_use", "name": "Agent", "id": "a"},
                        {"type": "tool_use", "name": "Agent", "id": "b"},
                        {"type": "tool_use", "name": "Agent", "id": "c"}
                    ]
                }
            }))
            .unwrap_err()
            .code,
        "fanout_concurrency_exceeded"
    );
    let mut workflow = ClaudeStreamGuard::new(FanoutMode::Small);
    workflow
        .consume(json!({
            "type": "assistant",
            "message": {"model": FIXTURE_OPUS, "content": [{"type": "tool_use", "name": "Workflow", "id": "workflow"}]}
        }))
        .unwrap();
    workflow
        .consume(json!({
            "type": "user",
            "message": {"content": [{"type": "tool_result", "tool_use_id": "workflow", "content": {"usage": {"agentCount": 3, "activeAgents": ["a", "b"]}}}]}
        }))
        .unwrap();
    assert_eq!(workflow.total_agent_calls, 3);
    assert_eq!(workflow.max_concurrent_agent_calls, 2);
    let mut mismatched = ClaudeStreamGuard::new(FanoutMode::Small);
    assert_eq!(
        mismatched
            .consume(json!({"type": "system", "subtype": "init", "model": "claude-sonnet-5"}))
            .unwrap_err()
            .code,
        "model_mismatch"
    );
}

#[test]
fn platform_and_request_shapes_remain_explicit() {
    assert_eq!(credential_store_for_platform("darwin"), "macos-keychain");
    assert_eq!(credential_store_for_platform("linux"), "credentials-file");
    assert_eq!(credential_store_for_platform("win32"), "credentials-file");
    assert_eq!(MAX_CONCURRENT_SUBAGENTS, 2);
    assert_eq!(request(|_| {}).effort, EffortLevel::High);
}

#[test]
fn fable_is_explicit_and_never_an_opus_fallback() {
    use session_command_center_preview::opus::claude::{selected_model, validate_models_for};
    let fable = latest(models::FABLE);
    assert_eq!(selected_model(None).unwrap(), models::OPUS);
    assert_eq!(selected_model(Some(models::FABLE)).unwrap(), models::FABLE);
    assert_eq!(selected_model(Some(fable)).unwrap(), fable);
    assert!(selected_model(Some("claude-sonnet-5")).is_err());

    // The family launches the Claude Code alias; the exact ID launches itself.
    for (requested, launched) in [(models::FABLE, "fable"), (fable, fable)] {
        let req = request(|r| {
            r.model = requested.into();
            r.timeout_seconds = 14400;
        });
        let args = build_claude_args(&req, None);
        assert!(
            args.windows(2).any(|pair| pair == ["--model", launched]),
            "{requested}"
        );
    }
    let model_usage = json!({ fable: {} }).as_object().unwrap().clone();
    assert!(validate_models_for(&model_usage, fable).is_ok());
    assert!(validate_models_for(&model_usage, models::FABLE).is_ok());
    // Fable never satisfies an Opus request, and a near ID never satisfies Fable.
    assert!(validate_runtime_models(&model_usage).is_err());
    let near = json!({ format!("{fable}-extra"): {} })
        .as_object()
        .unwrap()
        .clone();
    assert!(validate_models_for(&near, fable).is_err());
    assert!(validate_models_for(&near, models::FABLE).is_err());
    for requested in [fable, models::FABLE] {
        let mut guard = ClaudeStreamGuard::with_model(FanoutMode::None, requested);
        assert!(
            guard
                .consume(json!({"type":"system","subtype":"init","model":fable}))
                .is_ok()
        );
        assert!(
            guard
                .consume(json!({"type":"assistant","message":{"model":latest(models::OPUS)}}))
                .is_err()
        );
    }
}

#[test]
fn the_opus_family_is_the_default_and_opus_5_is_retired() {
    use session_command_center_preview::opus::claude::{selected_model, validate_models_for};
    let opus = latest(models::OPUS);
    assert_eq!(DEFAULT_MODEL_FAMILY, models::OPUS);
    assert_eq!(selected_model(None).unwrap(), models::OPUS);
    assert_eq!(selected_model(Some(opus)).unwrap(), opus);
    // Opus 5 is fully replaced: naming it is refused before launch, never
    // mapped to a successor.
    let retired = selected_model(Some("claude-opus-5")).expect_err("Opus 5 is retired");
    assert_eq!(retired.code, "model_not_allowed");
    assert!(retired.message.contains("opus_5_is_replaced_by_opus_5_5"));
    for malformed in [
        "opus-5.5",
        "claude-opus-5.5",
        "claude-opus-5-5[1m]",
        "claude-opus",
        "Opus",
    ] {
        assert!(
            selected_model(Some(malformed)).is_err(),
            "{malformed} was accepted"
        );
    }
    // An ID of another family is refused by the same check.
    for foreign in [
        latest(models::LUNA),
        latest(models::ASTRA),
        "claude-sonnet-5",
    ] {
        let error = selected_model(Some(foreign)).expect_err(foreign);
        assert_eq!(error.code, "model_not_allowed", "{foreign}");
    }
    let req = request(|r| {
        r.model = opus.into();
        r.timeout_seconds = 14400;
    });
    let args = build_claude_args(&req, None);
    assert!(args.windows(2).any(|pair| pair == ["--model", opus]));

    // Observed live on Claude Code 2.1.280: modelUsage reports "claude-opus-5-5".
    let usage = json!({"claude-opus-5-5":{}}).as_object().unwrap().clone();
    assert!(validate_models_for(&usage, "claude-opus-5-5").is_ok());
    assert!(validate_models_for(&usage, models::OPUS).is_ok());
    assert!(validate_models_for(&usage, "claude-opus-5").is_err());
    let downgraded = json!({"claude-opus-5":{}}).as_object().unwrap().clone();
    assert!(validate_models_for(&downgraded, models::OPUS).is_err());
    assert!(validate_models_for(&downgraded, opus).is_err());
    let mut guard = ClaudeStreamGuard::with_model(FanoutMode::None, opus);
    assert!(
        guard
            .consume(json!({"type":"system","subtype":"init","model":opus}))
            .is_ok()
    );
    assert!(
        guard
            .consume(json!({"type":"assistant","message":{"model":"claude-opus-5"}}))
            .is_err()
    );
}

#[test]
fn a_family_request_accepts_a_newer_same_family_model_and_reports_drift() {
    use session_command_center_preview::opus::claude::{
        launch_model, model_drift, validate_models_for,
    };
    // Default Opus launches the alias, so Claude Code resolves the newest.
    assert_eq!(launch_model(models::OPUS), "opus");
    assert_eq!(launch_model(models::FABLE), "fable");
    let newer = "claude-opus-99-9";
    assert_eq!(models::family_of(newer), Some(models::OPUS));
    let usage = json!({ newer: {} }).as_object().unwrap().clone();
    assert_eq!(
        validate_models_for(&usage, models::OPUS).unwrap(),
        vec![newer.to_owned()]
    );
    let drift = model_drift(models::OPUS, &[newer.to_owned()]).expect("drift");
    assert_eq!(
        drift.to_json(),
        json!({
            "family": models::OPUS,
            "registry_latest": latest(models::OPUS),
            "observed": newer,
        })
    );
    let mut guard = ClaudeStreamGuard::with_model(FanoutMode::None, models::OPUS);
    assert!(
        guard
            .consume(json!({"type":"system","subtype":"init","model":newer}))
            .is_ok()
    );
    // The registry latest itself is no drift, and an exact request never
    // drifts: it is strict instead.
    assert!(model_drift(models::OPUS, &[latest(models::OPUS).to_owned()]).is_none());
    assert!(model_drift(latest(models::OPUS), &[newer.to_owned()]).is_none());
    assert_eq!(
        validate_models_for(&usage, latest(models::OPUS))
            .unwrap_err()
            .code,
        "model_mismatch"
    );
    let mut strict = ClaudeStreamGuard::with_model(FanoutMode::None, latest(models::OPUS));
    assert!(
        strict
            .consume(json!({"type":"system","subtype":"init","model":newer}))
            .is_err()
    );
    // Another family never satisfies the Opus family.
    for foreign in [latest(models::FABLE), "claude-sonnet-5", "claude-opus-5"] {
        let usage = json!({ foreign: {} }).as_object().unwrap().clone();
        assert_eq!(
            validate_models_for(&usage, models::OPUS).unwrap_err().code,
            "model_mismatch",
            "{foreign}"
        );
    }
}

#[test]
fn default_call_requires_opus_family_model_usage_and_refuses_opus_5() {
    // A request that names no model deserializes to the Opus family default.
    let mut unnamed = serde_json::to_value(request(|_| {})).expect("request value");
    unnamed
        .as_object_mut()
        .expect("request object")
        .remove("model");
    let default_request: ClaudeRequest =
        serde_json::from_value(unnamed).expect("request without a model");
    assert_eq!(default_request.model, models::OPUS);
    let accepted = json!({ FIXTURE_OPUS: {} }).as_object().unwrap().clone();
    assert_eq!(
        validate_runtime_models(&accepted).unwrap(),
        vec![FIXTURE_OPUS.to_owned()]
    );
    let opus_5 = json!({"claude-opus-5":{}}).as_object().unwrap().clone();
    assert_eq!(
        validate_runtime_models(&opus_5).unwrap_err().code,
        "model_mismatch"
    );

    // Take the lock before creating the temp root: tests that rebind TMPDIR
    // would otherwise nest it inside their own temporary directory.
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().expect("fixture root");
    let cwd = root.path().join("default-model-cell");
    let host_tmp = root.path().join("host-tmp");
    fs::create_dir_all(&cwd).expect("default model cwd");
    fs::create_dir(&host_tmp).expect("host tmp");
    let executable = compile_claude_fixture(root.path());
    let call = |prompt: &str| ClaudeRequest {
        cwd: cwd.display().to_string(),
        worktree_root: None,
        filesystem_access: FilesystemAccess::None,
        prompt: prompt.to_owned(),
        ..default_request.clone()
    };
    let status = fresh_preflight();

    let _environment = ScopedEnvironment::new(&[
        ("OPUS_BRIDGE_CLAUDE_PATH", &executable),
        ("TMPDIR", &host_tmp),
    ]);
    let response = call_claude(&call("default-model"), Some(&status)).expect("Opus usage");
    assert_eq!(response.actual_models, vec![FIXTURE_OPUS.to_owned()]);
    // The stream still reports an Opus family model; only modelUsage names Opus 5.
    let error = call_claude(&call("modelusage-opus-5"), Some(&status))
        .expect_err("a default call must refuse Opus 5 usage");
    assert_eq!(error.code, "model_mismatch");
    let details = error.details.as_ref().expect("model mismatch details");
    assert_eq!(details["requested_model"], json!(models::OPUS));
    assert_eq!(details["actual_models"], json!(["claude-opus-5"]));
}

#[test]
fn model_specific_usage_is_included_in_reserve_guard() {
    let mut payload = usage_payload(json!({"seven_day_fable":{"utilization":96,"resets_at":null}}));
    let usage = parse_subscription_usage(&payload, "max", "now").unwrap();
    assert_eq!(usage.maximum_relevant_utilization, 96.0);
    assert!(assert_quota_available(&usage, false).is_err());
    payload["seven_day_fable"]["utilization"] = json!("unknown");
    assert!(parse_subscription_usage(&payload, "max", "now").is_err());
}

#[test]
fn client_share_breakdown_is_not_a_subscription_quota_window() {
    // Shape observed from the authenticated usage endpoint on 2026-09-20:
    // 100% Claude Code is the share of usage, not 100% of the quota consumed.
    let mut payload = usage_payload(json!({
        "five_hour": {"utilization": 0, "resets_at": null},
        "seven_day": {"utilization": 51, "resets_at": "week"},
        "seven_day_opus": null,
        "seven_day_breakdown": {
            "as_of": "2026-09-20T14:11:36Z",
            "window_started_at": "2026-09-14T13:59:59Z",
            "rows": [
                {"key": "claude_code", "display_name": "Claude Code", "percent": 100},
                {"key": "chat", "display_name": "Chats", "percent": 0},
                {"key": "cowork", "display_name": "Cowork", "percent": 0},
                {"key": "other", "display_name": "Other", "percent": 0}
            ]
        }
    }));
    let usage = parse_subscription_usage(&payload, "max", "now").unwrap();
    assert_eq!(usage.maximum_relevant_utilization, 51.0);
    assert!(assert_quota_available(&usage, false).is_ok());

    // Excluding this one descriptive field must not hide real model limits.
    payload["seven_day_fable"] = json!({"utilization": 96, "resets_at": null});
    let usage = parse_subscription_usage(&payload, "max", "now").unwrap();
    assert_eq!(usage.maximum_relevant_utilization, 96.0);
    assert!(assert_quota_available(&usage, false).is_err());
    payload["seven_day_fable"]["utilization"] = json!("unknown");
    assert_eq!(
        parse_subscription_usage(&payload, "max", "now")
            .unwrap_err()
            .code,
        "subscription_usage_unknown"
    );
}

#[test]
fn every_weekly_model_window_reaches_the_combined_reserve_guard() {
    // Shape observed from Claude Code /usage on 2026-09-23: a Fable weekly line
    // and no Opus line.
    let usage_with = |weekly_model_line: &str| {
        parse_claude_usage_command(
            usage_command_payload(&format!(
                "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 0% used · resets Sep 23 at 10pm (Europe/Moscow)\nCurrent week (all models): 6% used · resets Sep 28 at 5pm (Europe/Moscow)\n{weekly_model_line}"
            )),
            "now",
        )
    };
    let mut endpoint_payload = usage_payload(json!({
        "five_hour": {"utilization": 0, "resets_at": null},
        "seven_day": {"utilization": 6, "resets_at": "week"},
        "seven_day_opus": null
    }));
    let endpoint = parse_subscription_usage(&endpoint_payload, "max", "now").unwrap();

    // Case 1: the observed Fable line parses and is not an Opus window.
    let observed = "Current week (Fable): 0% used · resets Sep 28 at 5pm (Europe/Moscow)";
    let command = usage_with(observed).unwrap();
    assert_eq!(command.seven_day_opus, None);
    assert_eq!(command.seven_day_models["Fable"].utilization, 0.0);
    let combined = combine_subscription_usage(&command, &endpoint);
    assert_eq!(combined.seven_day_opus, None);
    assert_eq!(combined.maximum_relevant_utilization, 6.0);
    assert!(assert_quota_available(&combined, false).is_ok());
    assert!(assert_quota_available(&combined, true).is_ok());

    // Case 2: a weekly model window that only /usage reports still blocks.
    let command = usage_with("Current week (Fable): 93% used · resets Sep 28 at 5pm").unwrap();
    let combined = combine_subscription_usage(&command, &endpoint);
    assert_eq!(combined.maximum_relevant_utilization, 93.0);
    assert_eq!(
        assert_quota_available(&combined, false).unwrap_err().code,
        "subscription_quota_reserve"
    );
    // Any family counts, not only Fable.
    let command = usage_with("current week (Sonnet only): 91% used").unwrap();
    assert_eq!(command.seven_day_models["Sonnet only"].utilization, 91.0);
    let combined = combine_subscription_usage(&command, &endpoint);
    assert_eq!(combined.maximum_relevant_utilization, 91.0);
    assert!(assert_quota_available(&combined, false).is_err());

    // Case 3: a model window that only the endpoint reports reaches the combination.
    endpoint_payload["seven_day_fable"] = json!({"utilization": 96, "resets_at": null});
    let endpoint = parse_subscription_usage(&endpoint_payload, "max", "now").unwrap();
    let combined = combine_subscription_usage(&usage_with("").unwrap(), &endpoint);
    assert_eq!(combined.maximum_relevant_utilization, 96.0);
    assert_eq!(
        assert_quota_available(&combined, false).unwrap_err().code,
        "subscription_quota_reserve"
    );

    // Case 4: an unreadable weekly line fails closed instead of being skipped.
    for line in [
        "Current week (Fable): unavailable",
        "Current week (Fable): 101% used",
        "Current week: 5% used",
    ] {
        assert_eq!(
            usage_with(line).unwrap_err().code,
            "subscription_usage_unknown"
        );
    }
}

#[test]
fn native_temp_budget_rejects_an_in_cell_scratch_and_accepts_a_short_home() {
    // The consumer, not the variable: Claude Code 2.1.266 measures the temp
    // root it was handed joined with claude-<uid>, and quietly substitutes the
    // shared host temp root once that exceeds NATIVE_TMPDIR_BUDGET_BYTES. A
    // scratch directory inside a bridge worktree can never fit, which is why
    // injecting CLAUDE_CODE_TMPDIR alone left every Bash call reporting the
    // denied /tmp/claude-<uid>/cwd-<id> write instead of its own exit status.
    let in_cell = Path::new(
        "/Users/example/state/scalens-bridge/worktrees/\
         9072fdff-5be5-45e2-9178-b4cd5fc2de79/.scalens-provider-mH56mY",
    );
    assert!(
        !native_tmpdir_is_honored(in_cell),
        "an in-cell scratch cannot fit the {NATIVE_TMPDIR_BUDGET_BYTES} byte native budget"
    );
    assert!(
        native_tmpdir_is_honored(Path::new("/Users/example/.scl-a1b2c3")),
        "a short home scratch must stay within the {NATIVE_TMPDIR_BUDGET_BYTES} byte native budget"
    );
}

#[test]
fn isolated_settings_allow_the_exact_scratch_and_keep_every_denied_root() {
    // The builder reads the host temp directory, so hold the fixture lock that
    // serializes the tests which rebind TMPDIR.
    let _lock = claude_environment_lock();
    let delegated = request(|request| {
        request.protected_paths = vec!["/bridge/worktree/skills".to_owned()];
    });
    let scratch = PathBuf::from("/Users/example/.scl-a1b2c3");
    let settings_of = |args: &[String]| -> Value {
        let index = args
            .iter()
            .position(|arg| arg == "--settings")
            .expect("settings argument");
        serde_json::from_str(&args[index + 1]).expect("settings payload")
    };

    let settings = settings_of(&build_claude_args(&delegated, Some(&scratch)));
    let filesystem = &settings["sandbox"]["filesystem"];
    assert_eq!(
        filesystem["allowWrite"],
        json!(["/bridge/worktree", "/Users/example/.scl-a1b2c3"]),
        "the scratch must be writable by exact path and nothing wider"
    );
    let deny_write = filesystem["denyWrite"].as_array().expect("denyWrite");
    for denied in [
        "/source/repository",
        "/tmp",
        "/private/tmp",
        "/bridge/worktree/skills",
    ] {
        assert!(
            deny_write.iter().any(|value| value == denied),
            "{denied} must stay denied for writing"
        );
    }
    assert!(
        deny_write
            .iter()
            .any(|value| value == &json!(env::temp_dir().display().to_string())),
        "the host temp directory must stay denied for writing"
    );
    assert!(
        !deny_write.iter().any(|value| value
            .as_str()
            .is_some_and(|denied| scratch.starts_with(denied))),
        "the scratch must not depend on winning a precedence contest with a denied root"
    );
    assert_eq!(settings["sandbox"]["enabled"], json!(true));
    assert!(
        settings["permissions"]["deny"]
            .as_array()
            .expect("deny rules")
            .iter()
            .any(|value| value == "Bash(git push *)")
    );

    // Without a scratch the payload is byte-identical to the public builder the
    // prepared-phase seam calls, so that signature stays compatible.
    assert_eq!(
        settings_of(&build_claude_args(&delegated, None)),
        build_claude_settings(&delegated)
    );
    assert_eq!(
        build_claude_settings(&delegated)["sandbox"]["filesystem"]["allowWrite"],
        json!(["/bridge/worktree"])
    );
}

#[test]
fn native_file_tools_may_write_the_exact_scratch_of_a_writable_isolated_call() {
    // Job 67e575a6 finished its work and then wrote a draft into its per-call
    // TMPDIR with the native Write tool. The brief allowed that directory but
    // only Bash could write there, so the finished job failed with
    // claude_permission_denied.
    let _lock = claude_environment_lock();
    let scratch = PathBuf::from("/Users/example/.scl-a1b2c3");
    let settings_of = |request: &ClaudeRequest| -> Value {
        let args = build_claude_args(request, Some(&scratch));
        let index = args
            .iter()
            .position(|arg| arg == "--settings")
            .expect("settings argument");
        serde_json::from_str(&args[index + 1]).expect("settings payload")
    };
    let rules = |settings: &Value, kind: &str| -> Vec<String> {
        settings["permissions"][kind]
            .as_array()
            .expect("permission rules")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    // The same prefix semantics Claude Code gives `Edit(//path/**)`.
    let covers = |rules: &[String], tool: &str, path: &str| {
        rules.iter().any(|rule| {
            let Some(pattern) = rule
                .strip_prefix(tool)
                .and_then(|rest| rest.strip_prefix("(/"))
                .and_then(|rest| rest.strip_suffix(')'))
            else {
                return false;
            };
            match pattern.strip_suffix("/**") {
                Some(directory) => path == directory || path.starts_with(&format!("{directory}/")),
                None => path == pattern,
            }
        })
    };
    let draft = "/Users/example/.scl-a1b2c3/scalens-work/draft/lint.rs";

    let writable = request(|_| {});
    let settings = settings_of(&writable);
    let allow = rules(&settings, "allow");
    for rule in [
        "Edit(//Users/example/.scl-a1b2c3)",
        "Edit(//Users/example/.scl-a1b2c3/**)",
        "Read(//Users/example/.scl-a1b2c3)",
        "Read(//Users/example/.scl-a1b2c3/**)",
    ] {
        assert!(allow.iter().any(|value| value == rule), "{rule} is missing");
    }
    assert!(covers(&allow, "Edit", draft), "the draft is not writable");
    assert!(covers(&allow, "Read", draft), "the draft is not readable");
    // Only that exact scratch: never a sibling call's scratch, its parent or
    // a host temp root.
    for outside in [
        "/Users/example/.scl-a1b2c4/draft.rs",
        "/Users/example/.scl-a1b2c3-sibling/draft.rs",
        "/Users/example/draft.rs",
        "/Users/example",
        "/tmp/draft.rs",
    ] {
        assert!(
            !covers(&allow, "Edit", outside),
            "{outside} became writable"
        );
        assert!(
            !covers(&allow, "Read", outside),
            "{outside} became readable"
        );
    }
    // Every deny rule stays exactly as it is without a scratch.
    assert_eq!(
        rules(&settings, "deny"),
        rules(&build_claude_settings(&writable), "deny")
    );

    // Edit-only and response-only turns never gain a write through it.
    let edit_only = request(|request| {
        request.execution_policy = Some(ExecutionPolicy::EditOnlyV1);
        request.prepared_writable_paths = Some(vec!["/bridge/worktree/src/lib.rs".to_owned()]);
    });
    let response_only = request(|request| {
        request.prepared_writable_paths = Some(Vec::new());
    });
    for (label, request) in [("edit_only", edit_only), ("response-only", response_only)] {
        let allow = rules(&settings_of(&request), "allow");
        assert!(
            !covers(&allow, "Edit", draft),
            "{label} may write the scratch: {allow:?}"
        );
        assert!(
            !allow
                .iter()
                .any(|rule| rule.starts_with("Edit(//Users/example")),
            "{label} gained a scratch Edit rule: {allow:?}"
        );
    }
}

#[test]
fn isolated_call_refuses_a_scratch_base_that_would_lose_the_native_override() {
    // Fail closed rather than hand Claude Code a root it silently discards.
    // Take the lock before creating the temp root: tests that rebind TMPDIR
    // would otherwise nest it inside their own temporary directory.
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().expect("fixture root");
    let cwd = root.path().join("isolated-cell");
    let long_home = root
        .path()
        .join("a-home-path-far-past-the-native-temp-budget");
    fs::create_dir_all(&cwd).expect("isolated cwd");
    fs::create_dir(&long_home).expect("long home");
    let request = request(|request| {
        request.cwd = cwd.display().to_string();
        request.worktree_root = Some(cwd.display().to_string());
        request.prompt = "isolated-budget-guard".to_owned();
    });
    let status = fresh_preflight();

    let _environment = ScopedEnvironment::new(&[
        (
            "OPUS_BRIDGE_CLAUDE_PATH",
            &root.path().join("absent-claude"),
        ),
        ("HOME", &long_home),
        ("TMPDIR", root.path()),
    ]);
    let error = call_claude(&request, Some(&status)).expect_err("over-budget scratch base");
    assert_eq!(error.code, "internal_error");
    assert!(
        error.message.contains(&format!(
            "{NATIVE_TMPDIR_BUDGET_BYTES} byte native temp budget"
        )),
        "the failure must name the native budget, got: {}",
        error.message
    );
    assert!(
        fs::read_dir(&long_home)
            .expect("home entries")
            .filter_map(Result::ok)
            .all(|entry| !entry.file_name().to_string_lossy().starts_with(".scl-")),
        "the rejected scratch was not removed"
    );
}

#[test]
fn isolated_calls_use_a_honored_private_scratch_across_resume_and_clean_it_up() {
    // Take the lock before creating the temp root: tests that rebind TMPDIR
    // would otherwise nest it inside their own temporary directory.
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().expect("fixture root");
    let cwd = root.path().join("isolated-cell");
    let host_tmp = root.path().join("host-tmp");
    fs::create_dir_all(&cwd).expect("isolated cwd");
    fs::create_dir(&host_tmp).expect("host tmp");
    let executable = compile_claude_fixture(root.path());
    let status = fresh_preflight();

    let _environment = ScopedEnvironment::new(&[
        ("OPUS_BRIDGE_CLAUDE_PATH", &executable),
        ("TMPDIR", &host_tmp),
    ]);
    // The scratch lives under the real home the controller owns, because that
    // is the only root short enough for the native budget above.
    let home = PathBuf::from(env::var("HOME").expect("HOME"))
        .canonicalize()
        .expect("canonical home");

    let mut scratches = Vec::new();
    // Both phases of one session: the initial turn and the resumed turn share
    // this seam, so each has to get its own honored scratch.
    for resume in [false, true] {
        let request = request(|request| {
            request.cwd = cwd.display().to_string();
            request.worktree_root = Some(cwd.display().to_string());
            request.resume_session = resume;
            request.prompt = "isolated-temp-lifetime".to_owned();
        });
        let response = call_claude(&request, Some(&status)).expect("isolated fixture call");
        assert_eq!(response.result, "fixture-result");

        let observed = observed_environment(&cwd);
        let scratch = PathBuf::from(
            observed
                .get("CLAUDE_CODE_TMPDIR")
                .expect("isolated request must expose its private scratch to the child"),
        );
        assert_eq!(observed.get("TMPDIR"), observed.get("CLAUDE_CODE_TMPDIR"));
        assert!(
            native_tmpdir_is_honored(&scratch),
            "Claude Code would discard {} and fall back to the denied host temp root",
            scratch.display()
        );
        assert!(scratch.starts_with(&home), "scratch escaped the user home");
        assert!(
            !scratch.starts_with(&cwd),
            "scratch fell back into the cell"
        );
        // The child really wrote inside the scratch it was handed.
        assert_eq!(
            observed.get("SCRATCH"),
            Some(&scratch.join("fixture-scratch").display().to_string())
        );
        assert!(
            !scratch.exists(),
            "the private scratch survived call_claude"
        );
        scratches.push(scratch);
    }
    assert_ne!(scratches[0], scratches[1], "resume reused a stale scratch");
    assert!(
        fs::read_dir(&cwd)
            .expect("isolated cwd entries")
            .filter_map(Result::ok)
            .all(|entry| !entry
                .file_name()
                .to_string_lossy()
                .starts_with(".scalens-provider-")),
        "a provider temp directory was left inside the cell"
    );
}

#[test]
fn nonisolated_call_keeps_host_tmpdir_without_creating_cell_private_state() {
    // Take the lock before creating the temp root: tests that rebind TMPDIR
    // would otherwise nest it inside their own temporary directory.
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().expect("fixture root");
    let cwd = root.path().join("nonisolated-cell");
    let host_tmp = root.path().join("host-tmp");
    fs::create_dir_all(&cwd).expect("nonisolated cwd");
    fs::create_dir(&host_tmp).expect("host tmp");
    let executable = compile_claude_fixture(root.path());
    let request = request(|request| {
        request.cwd = cwd.display().to_string();
        request.worktree_root = None;
        request.filesystem_access = FilesystemAccess::None;
        request.prompt = "nonisolated-temp-lifetime".to_owned();
    });
    let status = fresh_preflight();

    let _environment = ScopedEnvironment::new(&[
        ("OPUS_BRIDGE_CLAUDE_PATH", &executable),
        ("TMPDIR", &host_tmp),
    ]);
    let response = call_claude(&request, Some(&status)).expect("nonisolated fixture call");
    assert_eq!(response.result, "fixture-result");

    let observed = observed_environment(&cwd);
    assert_eq!(
        observed.get("TMPDIR"),
        Some(&host_tmp.display().to_string())
    );
    assert_eq!(observed.get("CLAUDE_CODE_TMPDIR"), Some(&String::new()));
    assert_eq!(
        observed.get("SCRATCH"),
        Some(&host_tmp.join("fixture-scratch").display().to_string())
    );
    assert!(host_tmp.join("fixture-scratch").is_dir());
    assert!(
        fs::read_dir(&cwd)
            .expect("nonisolated cwd entries")
            .filter_map(Result::ok)
            .all(|entry| !entry
                .file_name()
                .to_string_lossy()
                .starts_with(".scalens-provider-")),
        "nonisolated call created an in-cell provider temp directory"
    );
}

#[test]
fn permission_denial_preserves_observed_cost_without_returning_reasoning() {
    // Take the lock before creating the temp root: tests that rebind TMPDIR
    // would otherwise nest it inside their own temporary directory.
    let _lock = claude_environment_lock();
    let root = tempfile::tempdir().expect("fixture root");
    let cwd = root.path().join("denial-cell");
    let host_tmp = root.path().join("host-tmp");
    fs::create_dir_all(&cwd).expect("denial cwd");
    fs::create_dir(&host_tmp).expect("host tmp");
    let executable = compile_claude_fixture(root.path());
    let request = request(|request| {
        request.cwd = cwd.display().to_string();
        request.worktree_root = None;
        request.filesystem_access = FilesystemAccess::None;
        request.prompt = "permission-denial".to_owned();
    });
    let status = fresh_preflight();

    let _environment = ScopedEnvironment::new(&[
        ("OPUS_BRIDGE_CLAUDE_PATH", &executable),
        ("TMPDIR", &host_tmp),
    ]);
    let error = call_claude(&request, Some(&status)).expect_err("permission denial");
    assert_eq!(error.code, "claude_permission_denied");
    let details = error.details.as_ref().expect("permission denial details");
    assert_eq!(details["permission_denial_count"], json!(1));
    let observed_cost = &details["observed_cost"];
    assert_eq!(observed_cost["actual_models"], json!([FIXTURE_OPUS]));
    assert_eq!(observed_cost["session_id"], json!(request.session_id));
    assert_eq!(observed_cost["duration_ms"], json!(123.0));
    assert_eq!(observed_cost["duration_api_ms"], json!(101.0));
    assert_eq!(observed_cost["list_price_estimate_usd"], json!(0.42));
    assert_eq!(
        observed_cost["token_usage"],
        json!({"input_tokens": 11, "output_tokens": 7})
    );
    assert_eq!(observed_cost["observed_api_charge_usd"], Value::Null);
    assert_eq!(
        observed_cost["billing_mode"],
        json!("claude.ai_subscription")
    );

    let rendered = error.as_json().to_string();
    assert!(
        !rendered.contains("reasoning-secret"),
        "permission-denial response exposed provider reasoning"
    );
}

#[test]
fn prepared_response_only_removes_every_mutating_tool_but_legacy_keeps_them() {
    let legacy = request(|_| {});
    let scoped = request(|r| r.prepared_writable_paths = Some(Vec::new()));
    let tools = enabled_claude_tools(&scoped);
    for name in ["Edit", "Write", "Bash"] {
        assert!(enabled_claude_tools(&legacy).contains(&name.to_owned()));
        assert!(
            !tools.contains(&name.to_owned()),
            "response-only exposed {name}"
        );
    }
    let args = build_claude_args(&scoped, Some(std::path::Path::new("/private-call-scratch")));
    let advertised = &args[args.iter().position(|a| a == "--tools").unwrap() + 1];
    assert!(
        !advertised
            .split(',')
            .any(|t| ["Edit", "Write", "Bash"].contains(&t))
    );
    let settings: serde_json::Value =
        serde_json::from_str(&args[args.iter().position(|a| a == "--settings").unwrap() + 1])
            .unwrap();
    assert!(
        settings["sandbox"]["filesystem"]["denyWrite"]
            .as_array()
            .unwrap()
            .contains(&json!("/bridge/worktree")),
        "native implicit cwd grant needs an explicit sandbox deny"
    );
    assert_eq!(
        settings["sandbox"]["filesystem"]["allowWrite"],
        json!(["/private-call-scratch"])
    );
}

#[test]
fn prepared_edits_are_scoped_and_bash_cannot_write_the_source_even_via_implicit_cwd() {
    let bounded = request(|r| {
        r.prepared_writable_paths = Some(vec!["/bridge/worktree/src/allowed.rs".into()])
    });
    let settings = build_claude_settings(&bounded);
    let allow = settings["permissions"]["allow"].as_array().unwrap();
    assert!(allow.contains(&json!("Edit(//bridge/worktree/src/allowed.rs)")));
    assert!(!allow.contains(&json!("Edit(//bridge/worktree/**)")));
    assert!(
        settings["sandbox"]["filesystem"]["denyWrite"]
            .as_array()
            .unwrap()
            .contains(&json!("/bridge/worktree"))
    );
    assert!(
        !settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .contains(&json!("Edit(//bridge/worktree/**)")),
        "source-only Bash deny must not cancel explicitly granted Edit"
    );
    assert!(enabled_claude_tools(&bounded).contains(&"Bash".to_owned()));
}

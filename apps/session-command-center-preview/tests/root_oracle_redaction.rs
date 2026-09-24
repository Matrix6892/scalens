//! Root hidden oracle for provider-text redaction (not shown to the Worker).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::jobs;
use session_command_center_preview::opus::redact::{MAX_PROVIDER_TEXT_CHARS, provider_text};
use tempfile::TempDir;

const JOB: &str = "b1111111-1111-4111-8111-111111111111";

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

/// Realistic failure texts and the secrets none of them may keep.
fn leaking() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            "API Error: request to https://api.anthropic.com/v1/messages?beta=true&key=q1w2e3r4t5 failed",
            vec!["q1w2e3r4t5", "beta=true"],
        ),
        (
            "fatal: unable to access 'https://oauth2:glpat-Zx9Zx9Zx9Zx9@gitlab.example.com/a/b.git/': 403",
            vec!["glpat-Zx9Zx9Zx9Zx9", "oauth2:"],
        ),
        (
            "error: failed to fetch https://ghp_abcdefghijklmnopqrstuvwxyz0123@github.com/o/r",
            vec!["ghp_abcdefghijklmnopqrstuvwxyz0123"],
        ),
        (
            "Authorization: Bearer sk-ant-oat01-AAAAbbbbCCCCddddEEEE",
            vec!["sk-ant-oat01", "AAAAbbbbCCCCddddEEEE"],
        ),
        (
            "authorization: basic dXNlcjpodW50ZXIy",
            vec!["dXNlcjpodW50ZXIy"],
        ),
        (
            "env: ANTHROPIC_API_KEY=sk-ant-api03-xyzxyzxyzxyzxyzxyz started",
            vec!["xyzxyzxyzxyz"],
        ),
        (
            r#"{"access_token":"eyJhbGciOiJIUzI1NiJ9.e30.sig","refresh_token":"rt-9f8e7d6c5b"}"#,
            vec!["eyJhbGciOiJIUzI1NiJ9", "rt-9f8e7d6c5b"],
        ),
        ("x-api-key: abcdef1234567890", vec!["abcdef1234567890"]),
        ("password: hunter2hunter2, retrying", vec!["hunter2hunter2"]),
        // A plain pair must not swallow an adjacent secret pair.
        ("X-Forwarded: token=t0k3nt0k3n", vec!["t0k3nt0k3n"]),
        ("env:GITHUB_TOKEN=abc123abc123", vec!["abc123abc123"]),
        (
            "leaked key sk-proj-ABCDEFGHIJKLMNOPQRSTUVWX in output",
            vec!["ABCDEFGHIJKLMNOPQRSTUVWX"],
        ),
    ]
}

/// Texts that carry nothing secret and must survive byte-for-byte.
fn survivors() -> Vec<&'static str> {
    vec![
        "Claude Code timed out at 2026-09-24T18:00:00Z after 1800 s (claude_timeout)",
        "/Users/x/.codex/state/scalens-bridge/jobs/b1111111-1111-4111-8111-111111111111.json",
        "diff 9bec02a6e8d7c9de010f6924fe5696f7a328990328ad97496135ca00e197794d (3 changed file(s))",
        "POST https://api.anthropic.com/v1/messages returned 529 overloaded_error",
        "max tokens exceeded; token budget 32000 used",
        r#"API Error: 401 {"type":"error","error":{"type":"authentication_error","message":"OAuth token has expired"}}"#,
        "exit 1\n\tat line 2",
        "Модель вернула ошибку: превышен лимит",
        "max_tokens: 64001 > 64000, which is the maximum allowed",
        r#"{"input_tokens":812,"output_tokens":44}"#,
    ]
}

#[test]
fn root_oracle_no_secret_survives_and_plain_text_is_unchanged() {
    for (text, secrets) in leaking() {
        let redacted = provider_text(text);
        for secret in secrets {
            assert!(
                !redacted.contains(secret),
                "{secret} survived in {redacted:?}"
            );
        }
        assert!(redacted.contains("[REDACTED]"), "{redacted:?}");
        assert_eq!(provider_text(&redacted), redacted, "not idempotent: {text}");
    }
    // Host and path stay readable next to a redacted query.
    let url = provider_text("GET https://api.anthropic.com/v1/messages?token=abc123def ok");
    assert!(
        url.contains("https://api.anthropic.com/v1/messages"),
        "{url}"
    );
    assert!(url.ends_with(" ok"), "{url}");
    for text in survivors() {
        assert_eq!(provider_text(text), text, "over-redacted");
    }
}

#[test]
fn root_oracle_bound_control_characters_and_straddling_secret() {
    let colored = provider_text("\u{1b}[31merror\u{1b}[0m\r\nnext\u{7}");
    assert!(
        !colored
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t'),
        "{colored:?}"
    );
    assert!(colored.contains("error") && colored.contains("next"));

    let long = "é".repeat(10_000);
    let bounded = provider_text(&long);
    assert!(
        bounded.chars().count() <= MAX_PROVIDER_TEXT_CHARS,
        "{}",
        bounded.chars().count()
    );

    let prefix = "a".repeat(MAX_PROVIDER_TEXT_CHARS - 12);
    let straddle = provider_text(&format!("{prefix} token=SUPERSECRETVALUE123456"));
    assert!(straddle.chars().count() <= MAX_PROVIDER_TEXT_CHARS);
    assert!(
        !straddle.contains("SUPERSEC"),
        "a prefix of the secret leaked"
    );
}

fn write_queued(state: &Path, arguments: &Value) -> PathBuf {
    let directory = state.join("jobs");
    fs::create_dir_all(&directory).expect("job directory");
    let path = directory.join(format!("{JOB}.json"));
    let job = json!({"schema": 1, "job_id": JOB, "status": "queued",
        "created_at": "2026-09-24T10:00:00Z", "arguments": arguments});
    fs::write(&path, serde_json::to_vec(&job).expect("bytes")).expect("write");
    path
}

#[test]
fn root_oracle_a_persisted_failure_keeps_no_secret() {
    let state = temporary();
    let arguments = json!({"task": "keep sk-ant-api03-argumentsargumentsargs verbatim"});
    let path = write_queued(state.path(), &arguments);

    jobs::run_with_executor(state.path(), JOB, |_| {
        Err(BridgeError::with_detail_values(
            "claude_request_failed",
            "Request to https://u:p4ssw0rd@proxy.example/v1?api_key=k3y failed: Bearer sk-ant-oat01-LEAKLEAKLEAK",
            "Inspect Claude Code status.",
            [
                ("stderr", json!("Authorization: Bearer abc.def.ghi")),
                ("retry_after", json!("2026-09-24T18:00:00Z")),
                ("exit_code", json!(1)),
                ("rate_limited", json!(false)),
                ("nested", json!({"list": [{"cookie": "session=s3cr3tc00kie"}], "none": null})),
            ],
        ))
    })
    .expect("run");

    let record: Value = serde_json::from_slice(&fs::read(&path).expect("record")).expect("json");
    assert_eq!(record["status"], "failed");
    let error = &record["error"];
    assert_eq!(error["code"], "claude_request_failed");
    assert_eq!(error["next_action"], "Inspect Claude Code status.");
    let text = error.to_string();
    for secret in [
        "p4ssw0rd",
        "k3y",
        "LEAKLEAKLEAK",
        "abc.def.ghi",
        "s3cr3tc00kie",
    ] {
        assert!(!text.contains(secret), "{secret} persisted: {text}");
    }
    let details = &error["details"];
    assert_eq!(details["retry_after"], "2026-09-24T18:00:00Z");
    assert_eq!(details["exit_code"], 1);
    assert_eq!(details["rate_limited"], false);
    assert_eq!(details["nested"]["none"], Value::Null);
    // The submitted arguments are Root's own input and stay byte-for-byte.
    assert_eq!(record["arguments"], arguments);

    let got = jobs::get(state.path(), JOB).expect("get");
    assert!(!got.to_string().contains("LEAKLEAKLEAK"));
}

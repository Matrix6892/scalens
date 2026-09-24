use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use session_command_center_preview::harness;
use session_command_center_preview::models;
use session_command_center_preview::opus::claude::ClaudeStreamGuard;
use session_command_center_preview::opus::policy::FanoutMode;
use session_command_center_preview::worker::luna::replay_exec_events;
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

const FIXTURES: &str = "apps/session-command-center-preview/tests/fixtures/transcripts";
const INDEX: &str = "plugins/scalens/assets/recorded-transcripts.json";

#[derive(Deserialize)]
struct TranscriptIndex {
    schema_version: u32,
    transcripts: Vec<Transcript>,
}

#[derive(Deserialize)]
struct Transcript {
    family: String,
    release: String,
    scenario: String,
    path: String,
    sha256: String,
    recorded_at: String,
    source: String,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn index() -> TranscriptIndex {
    serde_json::from_slice(&fs::read(repo_root().join(INDEX)).expect("shipped transcript index"))
        .expect("valid transcript index")
}

fn fixture(entry: &Transcript) -> String {
    fs::read_to_string(repo_root().join(&entry.path)).expect("recorded transcript")
}

fn replay_claude(stdout: &str) -> ClaudeStreamGuard {
    let mut guard = ClaudeStreamGuard::with_model(FanoutMode::None, models::OPUS);
    for line in stdout.lines() {
        let event: Value = serde_json::from_str(line).expect("Claude JSONL event");
        guard.consume(event).expect("Claude stream accepted");
    }
    guard
}

#[test]
fn index_covers_exact_fixture_bytes() {
    let index = index();
    assert_eq!(index.schema_version, 1);
    let mut indexed = BTreeSet::new();
    for entry in &index.transcripts {
        assert!(harness::FAMILIES.contains(&entry.family.as_str()));
        assert!(!entry.recorded_at.is_empty());
        assert!(!entry.source.is_empty());
        assert_eq!(
            entry.path,
            format!(
                "{FIXTURES}/{}/{}/{}.jsonl",
                entry.family, entry.release, entry.scenario
            )
        );
        assert!(indexed.insert(entry.path.clone()), "duplicate index path");
        let bytes = fs::read(repo_root().join(&entry.path)).expect("indexed file exists");
        assert_eq!(
            hex::encode(Sha256::digest(bytes)),
            entry.sha256,
            "{}",
            entry.path
        );
    }

    let on_disk = WalkDir::new(repo_root().join(FIXTURES))
        .into_iter()
        .map(|entry| entry.expect("read fixture tree"))
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "jsonl"))
        .map(|entry| {
            entry
                .path()
                .strip_prefix(repo_root())
                .expect("repository-relative fixture")
                .to_string_lossy()
                .into_owned()
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(indexed, on_disk, "every JSONL fixture must be indexed");
}

#[test]
fn recorded_successes_replay_through_live_parsers() {
    for entry in index().transcripts {
        let stdout = fixture(&entry);
        match entry.family.as_str() {
            harness::CLAUDE_CODE => {
                let result = replay_claude(&stdout)
                    .final_result
                    .expect("final Claude result");
                assert_eq!(result.subtype.as_deref(), Some("success"));
                assert_ne!(result.is_error, Some(true));
                assert_eq!(result.result.as_deref(), Some("ok"));
            }
            harness::CODEX_CLI => {
                let replay = replay_exec_events(&stdout).expect("terminal Codex turn");
                assert!(!replay.thread_id.is_empty());
                assert!(replay.usage.is_object());
                assert_eq!(replay.last_agent_message, "ok");
            }
            _ => {}
        }
    }
}

#[test]
fn incomplete_transcripts_do_not_appear_terminal() {
    for entry in index().transcripts {
        let mut lines = fixture(&entry)
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        lines.pop().expect("terminal line");
        let incomplete = lines.join("\n");
        match entry.family.as_str() {
            harness::CLAUDE_CODE => assert!(replay_claude(&incomplete).final_result.is_none()),
            harness::CODEX_CLI => assert!(replay_exec_events(&incomplete).is_err()),
            _ => {}
        }
    }
}

#[test]
fn recorded_releases_are_advisory_in_status() {
    assert!(harness::transcript_recorded("claude-code", "2.1.281"));
    assert!(harness::transcript_recorded("codex-cli", "0.156.1"));
    assert!(!harness::transcript_recorded("claude-code", "0.0.0"));
    assert!(!harness::transcript_recorded("opencode-cli", "2.0.16"));

    let row = json!({
        "family": "claude-code",
        "status": "amber",
        "release": "0.0.0",
        "sha256": "abc",
        "executable": "/tmp/claude",
        "transcript_recorded": false,
    });
    assert_eq!(
        harness::status_line(&row),
        "claude-code: amber: 0.0.0 sha256:abc at /tmp/claude; no recorded transcript for this release"
    );
    let mut recorded = row;
    recorded["transcript_recorded"] = json!(true);
    assert_eq!(
        harness::status_line(&recorded),
        "claude-code: amber: 0.0.0 sha256:abc at /tmp/claude"
    );
}

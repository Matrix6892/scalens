//! The learning loop after a delegated task: capture from machine records, the
//! routing card, the generated ledger, brief lint and lint-aware preparation.
//! Every store is a temporary directory under `$TMPDIR`; no real state is read.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};
use session_command_center_preview::brief::lint::Rules;
use session_command_center_preview::brief::sha256_bytes;
use session_command_center_preview::learning::{
    CARD_DEFAULT_BYTES, CaptureSource, CardRequest, Judgment, LearningCycle,
};
use session_command_center_preview::models;
use session_command_center_preview::worker::luna::{self, DispatchRequest, LunaError, LunaRoute};

const JOB: &str = "11111111-2222-4333-8444-555555555555";
const OTHER_JOB: &str = "11111111-2222-4333-8444-666666666666";
const NOW: &str = "2026-09-23T12:00:00Z";

/// A temporary root without symlinks in its path (macOS `/var` is one).
struct Scratch {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        Self { _dir: dir, root }
    }
    fn state(&self) -> PathBuf {
        self.root.join("state")
    }
    fn bridge(&self) -> PathBuf {
        self.root.join("bridge")
    }
    fn cycle(&self) -> LearningCycle {
        LearningCycle::new(self.state())
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn shipped_rules() -> Rules {
    Rules::parse(
        &fs::read(repository_root().join("plugins/scalens/assets/brief-lint-rules.json")).unwrap(),
    )
    .unwrap()
}

fn opus() -> &'static str {
    models::latest(models::OPUS)
}

/// A synthetic older exact ID of the Opus family: it matches the family
/// pattern and is not the registry latest.
const OLDER_OPUS: &str = "claude-opus-1";

fn completed_job(id: &str) -> Value {
    json!({
        "schema": 1,
        "job_id": id,
        "status": "completed",
        "created_at": "2026-09-23T10:00:00Z",
        "started_at": "2026-09-23T10:00:01Z",
        "finished_at": "2026-09-23T10:21:00Z",
        "arguments": {
            "task": "Implement the pause arithmetic with tests.",
            "model": "opus",
            "effort": "high",
            "cwd": "/source",
            "filesystem_access": "isolated-worktree",
            "task_tags": ["rust-module", "opus-produce"]
        },
        "result": {
            "ok": true,
            "requested_model": "opus",
            "actual_models": [opus()],
            "model_drift": null,
            "requested_effort": "high",
            "effective_effort": "high",
            "self_check": {"status": "passed", "reason": null, "failed_step": null},
            "telemetry": {
                "duration_ms": 1_234_567.0,
                "duration_api_ms": 1_000_000.0,
                "total_cost_usd_estimate": 3.5,
                "usage": {"input_tokens": 10, "output_tokens": 20, "server_tool_use": {"web_search_requests": 0}},
                "model_usage": {opus(): {"costUSD": 3.5}}
            },
            "worktree": {"changed_files": ["src/a.rs", "tests/b.rs"], "diff_sha256": "c".repeat(64)}
        }
    })
}

fn write_job(scratch: &Scratch, job: &Value) {
    let id = job["job_id"].as_str().unwrap();
    let jobs = scratch.bridge().join("jobs");
    fs::create_dir_all(&jobs).unwrap();
    fs::write(
        jobs.join(format!("{id}.json")),
        serde_json::to_vec(job).unwrap(),
    )
    .unwrap();
}

fn write_intent(scratch: &Scratch, id: &str, version: &str) {
    let dir = scratch.bridge().join("invocations").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("intent.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "contract": "scalens.invocation-evidence.v1",
            "invocation_id": id,
            "job_id": id,
            "harness": {"prepared_release": null, "attested_version": version}
        }))
        .unwrap(),
    )
    .unwrap();
}

fn judgment(verdict: &str, cause: &str, family: &str) -> Judgment {
    Judgment {
        verdict: verdict.to_owned(),
        cause: cause.to_owned(),
        task_family: family.to_owned(),
        project: "scalens".to_owned(),
        recorded_at: Some(NOW.to_owned()),
        ..Judgment::default()
    }
}

fn job_source(scratch: &Scratch, id: &str) -> CaptureSource {
    CaptureSource::BridgeJob {
        state_dir: scratch.bridge(),
        job_id: id.to_owned(),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

fn capture_luna_fixture(scratch: &Scratch, receipt: &Value, judged: &Judgment) -> Value {
    let path = scratch.root.join("luna-fixture.json");
    fs::write(&path, serde_json::to_vec(receipt).unwrap()).unwrap();
    scratch
        .cycle()
        .capture_experience(&CaptureSource::LunaReceipt(path), judged)
        .unwrap()["record"]
        .clone()
}

/// T6: the P1 T1 pre-probe refusal reaches capture and the public routing card.
#[test]
fn a_real_sol_low_refusal_is_captured_and_counted_by_the_routing_card() {
    let scratch = Scratch::new();
    let inputs = scratch.root.join("inputs");
    fs::create_dir_all(&inputs).unwrap();
    for (name, body) in [
        (
            "packet.json",
            "{\"packet_id\":\"luna-pin\",\"author_family\":\"opus\"}",
        ),
        ("gate.json", "{\"gate\":\"frozen\"}"),
        ("schema.json", "{\"type\":\"object\"}"),
        ("context.md", "frozen context"),
        ("prompt.md", "frozen prompt"),
        ("skill.md", "frozen skill"),
    ] {
        fs::write(inputs.join(name), body).unwrap();
    }
    let manifest: Value = serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .unwrap();
    // P1 T1 replaces the configured launcher with this missing executable
    // before dispatch; the fake install is never consulted on this path.
    let dispatch_request = DispatchRequest {
        packet: inputs.join("packet.json"),
        context: inputs.join("context.md"),
        skills: vec![inputs.join("skill.md")],
        gate_bundle: inputs.join("gate.json"),
        prompt: inputs.join("prompt.md"),
        output_schema: inputs.join("schema.json"),
        parent_packet_digest: "a".repeat(64),
        receipt: scratch.root.join("receipt.json"),
        route: LunaRoute::from_manifest(&manifest, "codex-sol-low").unwrap(),
        timeout: Duration::from_secs(60),
        sessions_root: scratch.root.join("sessions"),
        codex_binary: scratch.root.join("codex-does-not-exist"),
        harness_state: scratch.root.join("state"),
    };
    assert!(!dispatch_request.codex_binary.exists());
    let packet: Value =
        serde_json::from_slice(&fs::read(&dispatch_request.packet).unwrap()).unwrap();
    assert!(packet.get("acceptance_oracles").is_none());
    let failure = luna::dispatch(&dispatch_request).expect_err("missing acceptance oracles");
    assert!(matches!(&failure, LunaError::Refused(_)), "{failure:?}");
    assert_eq!(
        failure.to_string(),
        "sol_low_requires_packet_id_and_named_acceptance_oracles"
    );
    assert!(!dispatch_request.harness_state.exists());
    assert!(!dispatch_request.sessions_root.exists());
    let bytes = fs::read(&dispatch_request.receipt).unwrap();
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["error"], failure.to_string());
    assert_eq!(receipt["error_code"], Value::Null);
    assert_eq!(receipt["dispatch"]["worker_process_launched"], false);
    assert_eq!(receipt["harness_observed"], Value::Null);
    assert_eq!(receipt["bindings"], Value::Null);
    assert!(receipt["runner_wall_ms"].as_u64().is_some());

    let cycle = scratch.cycle();
    let captured = cycle
        .capture_experience(
            &CaptureSource::LunaReceipt(dispatch_request.receipt.clone()),
            &judgment("failed", "unknown", "backlog-execution"),
        )
        .unwrap();
    let record = &captured["record"];
    let executor = &record["direction"]["executor"];
    assert_eq!(executor["model_requested"], models::latest(models::SOL));
    assert_eq!(executor["model_observed"], "unknown");
    assert_eq!(executor["effort_requested"], "low");
    assert_eq!(executor["effort_observed"], "unknown");
    assert_eq!(executor["harness_version"], "unknown");
    assert_eq!(executor["role"], "review");
    assert_eq!(executor["provider"], "openai");
    assert_eq!(record["outcome"]["status"], "failed");
    assert_eq!(record["outcome"]["cause"], "unknown");
    assert_eq!(record["cost"]["wall_ms"], receipt["runner_wall_ms"]);
    assert_eq!(record["cost"]["reported_usd"], Value::Null);
    assert_eq!(record["cost"]["estimated_usd"], Value::Null);
    let sha = sha256_bytes(&bytes);
    assert_eq!(captured["source_ref"], format!("source:luna-receipt:{sha}"));
    assert_eq!(record["brief_digest"], sha);
    assert_eq!(record["task_contract_digest"], sha);
    let refs = strings(&record["evidence_refs"]);
    for expected in [
        "delivery:failed",
        "worker-process:not-launched",
        "digest-basis:source-record",
    ] {
        assert!(refs.iter().any(|item| item == expected), "{refs:?}");
    }
    assert!(!refs.iter().any(|item| item.starts_with("telemetry:")));
    assert_eq!(query(&cycle, "backlog-execution"), vec![record.clone()]);
    let card = cycle
        .routing_card(&CardRequest {
            project: Some("scalens".to_owned()),
            task_family: None,
            work_class: None,
            max_bytes: CARD_DEFAULT_BYTES,
        })
        .unwrap();
    assert!(
        card.contains("sol n=1 cur=0: acc 0 rev 0 fail 1 aband 0"),
        "{card}"
    );
    assert!(card.contains("low? 0/1"), "{card}");
    assert!(card.contains("causes: unknown 1"), "{card}");
}

/// T7: terminal usage survives failure without becoming identity or billing.
#[test]
fn a_failed_luna_receipt_keeps_exec_attempt_thread_code_and_terminal_usage() {
    for explicit_null in [false, true] {
        let scratch = Scratch::new();
        let mut receipt = json!({
            "schema_version": 1,
            "runner_version": luna::RUNNER_VERSION,
            "status": "failed",
            "error": "synthetic failure",
            "error_code": "harness_capability_missing",
            "route": {"route_id": "codex-luna-max"},
            "harness_observed": null,
            "dispatch": {
                "model_family": models::LUNA,
                "model": models::latest(models::LUNA),
                "reasoning_effort": "max",
                "requested_cli_version": null,
                "thread_id": "t-fake",
                "worker_process_launched": true
            },
            "bindings": {
                "packet_digest": "d".repeat(64),
                "effective_prompt_digest": "e".repeat(64)
            },
            "evidence": {"terminal_usage": {"input_tokens": 1, "output_tokens": 2}},
            "runner_wall_ms": 123
        });
        if explicit_null {
            receipt["evidence"]["usage"] = Value::Null;
        }
        let record = capture_luna_fixture(
            &scratch,
            &receipt,
            &judgment("failed", "unknown", "docs-edit"),
        );
        let refs = strings(&record["evidence_refs"]);
        for expected in [
            "worker-process:launched",
            "luna-thread:t-fake",
            "delivery:failed;code=harness_capability_missing",
        ] {
            assert!(refs.iter().any(|item| item == expected), "{refs:?}");
        }
        let telemetry: Value = serde_json::from_str(
            refs.iter()
                .find_map(|item| item.strip_prefix("telemetry:"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            telemetry,
            json!({
                "kind": "telemetry_not_billing",
                "terminal_usage": {"input_tokens": 1, "output_tokens": 2}
            })
        );
        assert_eq!(
            record["brief_digest"],
            receipt["bindings"]["effective_prompt_digest"]
        );
        assert_eq!(
            record["task_contract_digest"],
            receipt["bindings"]["packet_digest"]
        );
        assert_eq!(record["cost"]["wall_ms"], 123);
        assert_eq!(record["cost"]["reported_usd"], Value::Null);
        assert_eq!(record["cost"]["estimated_usd"], Value::Null);
        let executor = &record["direction"]["executor"];
        assert_eq!(executor["model_requested"], models::latest(models::LUNA));
        assert_eq!(executor["model_observed"], "unknown");
        assert_eq!(executor["effort_observed"], "unknown");
        assert_eq!(executor["harness_version"], "unknown");
        assert_eq!(executor["role"], "review");
    }
}

/// T8: both statuses accept only unsigned integer runner durations.
#[test]
fn luna_runner_wall_time_is_never_rounded_or_coerced() {
    for status in ["failed", "attested"] {
        for (duration, expected) in [
            (json!(1.5), Value::Null),
            (json!("12"), Value::Null),
            (json!(-1), Value::Null),
            (Value::Null, Value::Null),
            (json!(0), json!(0)),
            (json!(123), json!(123)),
        ] {
            let scratch = Scratch::new();
            let receipt = json!({
                "schema_version": 1,
                "status": status,
                "error_code": "",
                "dispatch": {
                    "requested_model": models::latest(models::LUNA),
                    "model": models::latest(models::LUNA),
                    "requested_reasoning_effort": "max",
                    "reasoning_effort": "max",
                    "cli_version": "test",
                    "worker_process_launched": false
                },
                "runner_wall_ms": duration
            });
            let record = capture_luna_fixture(
                &scratch,
                &receipt,
                &judgment("failed", "unknown", "docs-edit"),
            );
            assert_eq!(record["cost"]["wall_ms"], expected, "{receipt}");
            let refs = strings(&record["evidence_refs"]);
            assert!(refs.contains(&format!("delivery:{status}")), "{refs:?}");
            assert!(!refs.iter().any(|item| item.contains(";code=")), "{refs:?}");
            if status == "failed" {
                assert!(refs.contains(&"worker-process:not-launched".to_owned()));
            } else {
                assert!(!refs.iter().any(|item| item.starts_with("worker-process:")));
            }
        }
    }
}

/// T9: supplied usage wins, including a supplied empty usage object.
#[test]
fn an_attested_luna_receipt_does_not_duplicate_terminal_usage() {
    for usage in [json!({"total_tokens": 33}), json!({})] {
        let scratch = Scratch::new();
        let receipt = json!({
            "schema_version": 1,
            "status": "attested",
            "error_code": "synthetic-ignored-code",
            "dispatch": {
                "requested_model": models::latest(models::LUNA),
                "model": models::latest(models::LUNA),
                "requested_reasoning_effort": "max",
                "reasoning_effort": "max",
                "cli_version": "test",
                "worker_process_launched": true
            },
            "evidence": {
                "usage": usage,
                "terminal_usage": {"total_tokens": 999},
                "credits": {"has_credits": false}
            },
            "runner_wall_ms": 42
        });
        let record = capture_luna_fixture(
            &scratch,
            &receipt,
            &judgment("accepted", "worker", "docs-edit"),
        );
        let refs = strings(&record["evidence_refs"]);
        let telemetry_refs: Vec<&str> = refs
            .iter()
            .filter_map(|item| item.strip_prefix("telemetry:"))
            .collect();
        assert_eq!(telemetry_refs.len(), 1, "{refs:?}");
        let telemetry: Value = serde_json::from_str(telemetry_refs[0]).unwrap();
        assert_eq!(telemetry["kind"], "telemetry_not_billing");
        assert!(telemetry.get("terminal_usage").is_none(), "{telemetry}");
        if receipt["evidence"]["usage"].as_object().unwrap().is_empty() {
            assert!(telemetry.get("usage").is_none(), "{telemetry}");
        } else {
            assert_eq!(telemetry["usage"], receipt["evidence"]["usage"]);
        }
        assert!(refs.contains(&"delivery:attested".to_owned()));
        assert!(!refs.iter().any(|item| item.contains(";code=")));
        assert!(!refs.iter().any(|item| item.starts_with("worker-process:")));
        assert_eq!(record["cost"]["reported_usd"], Value::Null);
        assert_eq!(record["cost"]["estimated_usd"], Value::Null);
    }
}

fn query(cycle: &LearningCycle, family: &str) -> Vec<Value> {
    cycle
        .query_experiences(
            &json!({"project":"scalens","task_family":family,"direction":null,"limit":100}),
        )
        .unwrap()["records"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn capture_from_a_completed_job_reads_every_executor_fact_from_the_record() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    write_intent(&scratch, JOB, "2.1.280");
    let mut judged = judgment("accepted", "worker", "rust-module");
    judged.lessons = vec!["Give CARGO_TARGET_DIR as an absolute path.".to_owned()];
    judged.hidden_oracle = Some("passed".to_owned());
    judged.root_minutes = Some(12);
    judged.commit = Some("abcdef1".to_owned());
    judged.work_class = Some("substantive".to_owned());

    let receipt = scratch
        .cycle()
        .capture_experience(&job_source(&scratch, JOB), &judged)
        .unwrap();
    assert_eq!(receipt["inserted"], true);
    assert_eq!(receipt["lint_kind"], "bridge-job");
    assert_eq!(receipt["source_ref"], format!("source:bridge-job:{JOB}"));
    let record = &receipt["record"];
    assert_eq!(record["experience_id"], format!("capture-bridge-job-{JOB}"));
    let executor = &record["direction"]["executor"];
    assert_eq!(executor["model_requested"], "opus");
    assert_eq!(executor["model_observed"], opus());
    assert_eq!(executor["effort_requested"], "high");
    assert_eq!(executor["effort_observed"], "high");
    assert_eq!(executor["harness"], "claude-code");
    assert_eq!(executor["harness_version"], "2.1.280");
    assert_eq!(executor["role"], "implement");
    assert_eq!(executor["provider"], "anthropic");
    assert_eq!(
        record["direction"]["setters"][0]["model_observed"],
        "unknown"
    );
    assert_eq!(record["cost"]["wall_ms"], 1_234_567);
    assert_eq!(record["cost"]["estimated_usd"], 3.5);
    assert_eq!(record["cost"]["reported_usd"], Value::Null);
    assert_eq!(record["cost"]["root_review_ms"], 720_000);
    assert_eq!(
        record["brief_digest"],
        sha256_bytes("Implement the pause arithmetic with tests.".as_bytes())
    );
    let tags = strings(&record["tags"]);
    for tag in [
        "capture:bridge-job",
        "hidden-oracle:passed",
        "self-check:passed",
        "work-class:substantive",
        "rust-module",
        "opus-produce",
    ] {
        assert!(
            tags.contains(&tag.to_owned()),
            "{tag} missing from {tags:?}"
        );
    }
    let refs = strings(&record["evidence_refs"]);
    assert!(refs.contains(&format!("source:bridge-job:{JOB}")));
    assert!(refs.contains(&"commit:abcdef1".to_owned()));
    assert!(refs.contains(&"delivery:completed".to_owned()));
    assert!(refs.contains(&format!(
        "worktree:changed_files=2;diff_sha256={}",
        "c".repeat(64)
    )));
    let telemetry = refs
        .iter()
        .find(|item| item.starts_with("telemetry:"))
        .unwrap();
    assert!(
        telemetry.contains("telemetry_not_billing") && telemetry.contains("\"input_tokens\":10")
    );
    assert!(
        !telemetry.contains("server_tool_use"),
        "nested usage is not copied: {telemetry}"
    );
    assert!(
        record["outcome"]["summary"]
            .as_str()
            .unwrap()
            .contains("\nlesson: Give CARGO_TARGET_DIR as an absolute path.")
    );
    // The row went through the ordinary store and reads back unchanged.
    assert_eq!(query(&scratch.cycle(), "rust-module"), vec![record.clone()]);
}

#[test]
fn a_failed_self_check_and_a_failed_job_keep_their_machine_facts() {
    let scratch = Scratch::new();
    let mut job = completed_job(JOB);
    job["result"]["self_check"] =
        json!({"status": "failed", "reason": "step_failed", "failed_step": "test"});
    write_job(&scratch, &job);
    let receipt = scratch
        .cycle()
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("failed", "worker", "rust-module"),
        )
        .unwrap();
    let record = &receipt["record"];
    assert_eq!(record["outcome"]["status"], "failed");
    assert!(strings(&record["tags"]).contains(&"self-check:failed".to_owned()));
    assert!(
        strings(&record["evidence_refs"])
            .contains(&"self-check:status=failed;reason=step_failed;failed_step=test".to_owned())
    );
    // No intent: the harness release was not observed.
    assert_eq!(
        record["direction"]["executor"]["harness_version"],
        "unknown"
    );

    // A job the bridge itself failed keeps the cost it observed.
    let failed = json!({
        "schema": 1, "job_id": OTHER_JOB, "status": "failed",
        "created_at": "2026-09-23T10:00:00Z", "finished_at": "2026-09-23T10:05:00Z",
        "arguments": {"task": "Copy the repository for mutants.", "effort": "high",
            "filesystem_access": "isolated-worktree", "task_tags": ["rust-module"]},
        "error": {"code": "claude_permission_denied", "message": "denied", "next_action": "x",
            "details": {"observed_cost": {"actual_models": [opus()], "duration_ms": 300_000,
                "list_price_estimate_usd": 1.25}}}
    });
    write_job(&scratch, &failed);
    let receipt = scratch
        .cycle()
        .capture_experience(
            &job_source(&scratch, OTHER_JOB),
            &judgment("accepted", "brief", "rust-module"),
        )
        .unwrap();
    let record = &receipt["record"];
    assert_eq!(record["direction"]["executor"]["model_observed"], opus());
    assert_eq!(
        record["direction"]["executor"]["effort_observed"],
        "unknown"
    );
    assert_eq!(record["cost"]["wall_ms"], 300_000);
    assert_eq!(record["cost"]["estimated_usd"], 1.25);
    assert!(strings(&record["tags"]).contains(&"self-check:unknown".to_owned()));
    assert!(
        strings(&record["evidence_refs"])
            .contains(&"delivery:failed;code=claude_permission_denied".to_owned())
    );
}

#[test]
fn facts_the_record_does_not_carry_stay_unknown() {
    let scratch = Scratch::new();
    write_job(
        &scratch,
        &json!({
            "schema": 1, "job_id": JOB, "status": "interrupted",
            "created_at": "2026-09-23T10:00:00Z",
            "arguments": {"task": "Review the module.", "filesystem_access": "read-only"},
            "error": "Worker exited without a terminal receipt. Execution is not automatically repeated."
        }),
    );
    let record = scratch
        .cycle()
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("abandoned", "environment", "review"),
        )
        .unwrap()["record"]
        .clone();
    let executor = &record["direction"]["executor"];
    // An absent model and effort are the bridge's documented defaults.
    assert_eq!(executor["model_requested"], "opus");
    assert_eq!(executor["effort_requested"], "auto");
    assert_eq!(executor["model_observed"], "unknown");
    assert_eq!(executor["effort_observed"], "unknown");
    assert_eq!(executor["harness_version"], "unknown");
    assert_eq!(executor["role"], "review");
    assert_eq!(record["cost"]["wall_ms"], Value::Null);
    assert_eq!(record["cost"]["estimated_usd"], Value::Null);
    let tags = strings(&record["tags"]);
    assert!(tags.contains(&"hidden-oracle:unknown".to_owned()));
    assert!(tags.contains(&"self-check:unknown".to_owned()));
    assert!(
        !strings(&record["evidence_refs"])
            .iter()
            .any(|item| item.starts_with("telemetry:"))
    );

    // Two exact IDs of the requested family are mixed, never a pick.
    let mut mixed = completed_job(OTHER_JOB);
    mixed["result"]["actual_models"] = json!([opus(), OLDER_OPUS]);
    write_job(&scratch, &mixed);
    let record = scratch
        .cycle()
        .capture_experience(
            &job_source(&scratch, OTHER_JOB),
            &judgment("accepted", "worker", "review"),
        )
        .unwrap()["record"]
        .clone();
    assert_eq!(record["direction"]["executor"]["model_observed"], "unknown");

    // A running job is not captured at all.
    let mut running = completed_job("11111111-2222-4333-8444-777777777777");
    running["status"] = json!("running");
    write_job(&scratch, &running);
    let error = scratch
        .cycle()
        .capture_experience(
            &job_source(&scratch, "11111111-2222-4333-8444-777777777777"),
            &judgment("accepted", "worker", "review"),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("capture only a completed"), "{error}");
}

#[test]
fn a_luna_receipt_is_captured_with_its_codex_identity() {
    let scratch = Scratch::new();
    fs::create_dir_all(&scratch.root).unwrap();
    let luna = models::latest(models::LUNA);
    let receipt = json!({
        "schema_version": 1,
        "runner_version": "test",
        "status": "attested",
        "route": {"route_id": "codex-luna-max"},
        "dispatch": {
            "thread_id": "thread-1",
            "requested_model": luna,
            "model": luna,
            "requested_reasoning_effort": "max",
            "reasoning_effort": "max",
            "requested_cli_version": "0.156.1",
            "cli_version": "0.156.1"
        },
        "bindings": {"packet_digest": "d".repeat(64), "effective_prompt_digest": "e".repeat(64)},
        "evidence": {"usage": {"total_tokens": 33}, "credits": {"balance": "0", "has_credits": false}}
    });
    let path = scratch.root.join("luna-receipt.json");
    let bytes = serde_json::to_vec(&receipt).unwrap();
    fs::write(&path, &bytes).unwrap();
    let captured = scratch
        .cycle()
        .capture_experience(
            &CaptureSource::LunaReceipt(path.clone()),
            &judgment("accepted", "worker", "docs-edit"),
        )
        .unwrap();
    assert_eq!(captured["lint_kind"], "codex-cell");
    let sha = sha256_bytes(&bytes);
    assert_eq!(captured["source_ref"], format!("source:luna-receipt:{sha}"));
    let record = &captured["record"];
    let executor = &record["direction"]["executor"];
    assert_eq!(executor["model_observed"], luna);
    assert_eq!(executor["effort_observed"], "max");
    assert_eq!(executor["harness"], "codex-cli");
    assert_eq!(executor["harness_version"], "0.156.1");
    assert_eq!(executor["role"], "review");
    assert_eq!(executor["provider"], "openai");
    assert_eq!(record["brief_digest"], "e".repeat(64));
    assert_eq!(record["task_contract_digest"], "d".repeat(64));
    assert_eq!(record["cost"]["wall_ms"], Value::Null);
    let refs = strings(&record["evidence_refs"]);
    assert!(refs.contains(&"luna-thread:thread-1".to_owned()));
    assert!(
        refs.iter()
            .any(|item| item.starts_with("telemetry:") && item.contains("total_tokens"))
    );
    assert!(strings(&record["tags"]).contains(&"capture:luna".to_owned()));

    // A failed receipt names only what was requested.
    let failed = json!({
        "schema_version": 1, "status": "failed", "error": "boom",
        "route": {"route_id": "codex-luna-max"},
        "dispatch": {"model_family": "luna", "model": luna, "reasoning_effort": "max"}
    });
    let failed_path = scratch.root.join("luna-failed.json");
    fs::write(&failed_path, serde_json::to_vec(&failed).unwrap()).unwrap();
    let record = scratch
        .cycle()
        .capture_experience(
            &CaptureSource::LunaReceipt(failed_path),
            &judgment("failed", "environment", "docs-edit"),
        )
        .unwrap()["record"]
        .clone();
    assert_eq!(record["direction"]["executor"]["model_requested"], luna);
    assert_eq!(record["direction"]["executor"]["model_observed"], "unknown");
    assert_eq!(
        record["direction"]["executor"]["harness_version"],
        "unknown"
    );
    assert!(strings(&record["evidence_refs"]).contains(&"digest-basis:source-record".to_owned()));
}

#[test]
fn an_opencode_receipt_is_captured_with_its_reported_model() {
    let scratch = Scratch::new();
    fs::create_dir_all(&scratch.root).unwrap();
    let flash = models::latest(models::DEEPSEEK_FLASH);
    let receipt = json!({
        "schema_version": 1, "status": "recovered", "session_id": "ses_1",
        "model_resolution": {"family": "deepseek-flash", "registry_latest": flash},
        "recovery": {"provider_id": "opencode-go", "model_id": flash, "variant": "max",
            "tokens": {"input": 5, "output": 7}, "cost": 0.01}
    });
    let path = scratch.root.join("opencode.json");
    fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let captured = scratch
        .cycle()
        .capture_experience(
            &CaptureSource::OpenCodeReceipt(path),
            &judgment("accepted", "worker", "rust-module"),
        )
        .unwrap();
    assert_eq!(captured["lint_kind"], "opencode-cell");
    let executor = &captured["record"]["direction"]["executor"];
    assert_eq!(executor["model_observed"], flash);
    assert_eq!(executor["model_requested"], "deepseek-flash");
    assert_eq!(executor["effort_observed"], "max");
    assert_eq!(executor["harness"], "opencode");
    assert_eq!(captured["record"]["cost"]["reported_usd"], Value::Null);
}

#[test]
fn a_foreign_intent_a_symlinked_receipt_and_a_bad_judgment_record_nothing() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    // The intent of another invocation never lends this job a harness release.
    write_intent(&scratch, OTHER_JOB, "9.9.9");
    fs::rename(
        scratch.bridge().join("invocations").join(OTHER_JOB),
        scratch.bridge().join("invocations").join(JOB),
    )
    .unwrap();
    let cycle = scratch.cycle();
    let error = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("accepted", "worker", "rust-module"),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("not the invocation intent"), "{error}");

    let receipt = scratch.root.join("receipt.json");
    fs::write(&receipt, b"{}").unwrap();
    let link = scratch.root.join("link.json");
    std::os::unix::fs::symlink(&receipt, &link).unwrap();
    let error = cycle
        .capture_experience(
            &CaptureSource::LunaReceipt(link),
            &judgment("accepted", "worker", "docs-edit"),
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("not a symlink"), "{error}");

    fs::remove_dir_all(scratch.bridge().join("invocations")).unwrap();
    for (mutate, expected) in [
        (
            (|judged: &mut Judgment| judged.verdict = "great".to_owned()) as fn(&mut Judgment),
            "--verdict",
        ),
        (|judged| judged.cause = "luck".to_owned(), "--cause"),
        (
            |judged| judged.hidden_oracle = Some("unknown".to_owned()),
            "--hidden-oracle",
        ),
        (
            |judged| judged.commit = Some("ABCDEF1".to_owned()),
            "--commit",
        ),
        (
            |judged| judged.lessons = vec!["two\nlines".to_owned()],
            "--lesson",
        ),
    ] {
        let mut judged = judgment("accepted", "worker", "rust-module");
        mutate(&mut judged);
        let error = cycle
            .capture_experience(&job_source(&scratch, JOB), &judged)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    // Nothing above reached the store.
    assert!(
        cycle
            .ledger_markdown(None)
            .unwrap()
            .contains("Наблюдений нет.")
    );
}

#[test]
fn capturing_the_same_job_twice_needs_a_prior_and_the_correction_supersedes() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    let cycle = scratch.cycle();
    let first = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("accepted", "worker", "wrong-family"),
        )
        .unwrap();
    let first_id = first["experience_id"].as_str().unwrap().to_owned();

    let error = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("accepted", "worker", "rust-module"),
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("already captured") && error.contains(&first_id),
        "{error}"
    );

    // A prior that is not a row of this job is refused as well.
    write_job(&scratch, &completed_job(OTHER_JOB));
    let other = cycle
        .capture_experience(
            &job_source(&scratch, OTHER_JOB),
            &judgment("accepted", "worker", "rust-module"),
        )
        .unwrap();
    let mut wrong_prior = judgment("accepted", "worker", "rust-module");
    wrong_prior.prior = Some(other["experience_id"].as_str().unwrap().to_owned());
    assert!(
        cycle
            .capture_experience(&job_source(&scratch, JOB), &wrong_prior)
            .unwrap_err()
            .to_string()
            .contains("must be one of those rows")
    );

    let mut corrected = judgment("accepted", "worker", "rust-module");
    corrected.prior = Some(first_id.clone());
    let correction = cycle
        .capture_experience(&job_source(&scratch, JOB), &corrected)
        .unwrap();
    assert_eq!(correction["experience_id"], format!("{first_id}-r2"));
    assert!(strings(&correction["record"]["tags"]).contains(&"corrects-prior".to_owned()));
    assert_eq!(
        correction["record"]["prior_experience_id"],
        first_id.as_str()
    );
    // The wrong row stays stored, append-only.
    assert_eq!(query(&cycle, "wrong-family").len(), 1);

    // The card counts one observation per attempt; the ledger shows both rows.
    let card = cycle
        .routing_card(&CardRequest {
            project: None,
            task_family: None,
            work_class: None,
            max_bytes: 1500,
        })
        .unwrap();
    assert!(card.contains("opus n=2 "), "{card}");
    assert!(!card.contains("wrong-family"), "{card}");
    let ledger = cycle.ledger_markdown(None).unwrap();
    assert!(
        ledger.contains(&format!("(заменено `{first_id}-r2`)")),
        "{ledger}"
    );
}

#[test]
fn a_first_capture_cannot_correct_an_unrelated_source_or_hide_its_count() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    write_job(&scratch, &completed_job(OTHER_JOB));
    let cycle = scratch.cycle();
    let first = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("failed", "unknown", "rust-module"),
        )
        .unwrap();
    let first_id = first["experience_id"].as_str().unwrap();
    let before = fs::read(scratch.state().join("experience.sqlite3")).unwrap();
    let mut unrelated = judgment("accepted", "worker", "rust-module");
    unrelated.prior = Some(first_id.to_owned());
    let error = cycle
        .capture_experience(&job_source(&scratch, OTHER_JOB), &unrelated)
        .unwrap_err()
        .to_string();
    assert!(error.contains("same source"), "{error}");
    assert_eq!(
        before,
        fs::read(scratch.state().join("experience.sqlite3")).unwrap()
    );
    assert_eq!(query(&cycle, "rust-module").len(), 1);
    let current = card(&cycle, None, 1500);
    assert!(current.contains("opus n=1 "), "{current}");
    assert!(current.contains("fail 1"), "{current}");
    assert!(!cycle.ledger_markdown(None).unwrap().contains("заменено"));

    unrelated.prior = None;
    cycle
        .capture_experience(&job_source(&scratch, OTHER_JOB), &unrelated)
        .unwrap();
    assert_eq!(query(&cycle, "rust-module").len(), 2);
    assert!(card(&cycle, None, 1500).contains("opus n=2 "));

    let mut foreign_project = judgment("revised", "brief", "rust-module");
    foreign_project.project = "other-project".to_owned();
    foreign_project.prior = Some(first_id.to_owned());
    assert!(
        cycle
            .capture_experience(&job_source(&scratch, JOB), &foreign_project)
            .unwrap_err()
            .to_string()
            .contains("another project")
    );
    assert_eq!(query(&cycle, "rust-module").len(), 2);
}

#[test]
fn sibling_corrections_count_one_source_through_r10_and_keep_every_ledger_row() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    let cycle = scratch.cycle();
    let first = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("failed", "unknown", "rust-module"),
        )
        .unwrap();
    let first_id = first["experience_id"].as_str().unwrap();
    for revision in 2..=10 {
        let mut revised = judgment("accepted", "worker", "rust-module");
        // Any previous same-source row remains legal. All corrections here
        // point at the first, and their timestamps move backwards.
        revised.prior = Some(first_id.to_owned());
        revised.recorded_at = Some(format!("2026-09-{:02}T12:00:00Z", 23 - revision));
        revised.lessons = vec![format!("current revision {revision}")];
        let receipt = cycle
            .capture_experience(&job_source(&scratch, JOB), &revised)
            .unwrap();
        assert_eq!(receipt["experience_id"], format!("{first_id}-r{revision}"));
    }
    assert_eq!(query(&cycle, "rust-module").len(), 10);
    let current = card(&cycle, None, 1500);
    assert!(current.contains("opus n=1 "), "{current}");
    assert!(current.contains("acc 1"), "{current}");
    assert!(current.contains("current revision 10"), "{current}");
    assert!(!current.contains("current revision 9"), "{current}");
    assert_eq!(current, card(&cycle, None, 1500));
    let ledger = cycle.ledger_markdown(None).unwrap();
    assert!(ledger.contains(first_id));
    for revision in 2..=10 {
        assert!(
            ledger.contains(&format!("`{first_id}-r{revision}`")),
            "{ledger}"
        );
    }
    assert_eq!(
        ledger
            .matches(&format!("(заменено `{first_id}-r10`)"))
            .count(),
        9
    );
}

#[test]
fn historical_cross_source_edges_and_manual_ids_do_not_supersede_other_attempts() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    let cycle = scratch.cycle();
    let first = cycle
        .capture_experience(
            &job_source(&scratch, JOB),
            &judgment("failed", "unknown", "rust-module"),
        )
        .unwrap();
    let first_id = first["experience_id"].as_str().unwrap();
    for (id, source) in [
        (
            format!("capture-bridge-job-{OTHER_JOB}"),
            format!("source:bridge-job:{OTHER_JOB}"),
        ),
        ("manual-r10".to_owned(), format!("source:bridge-job:{JOB}")),
        (
            "capture-luna-short-r10".to_owned(),
            "source:luna-receipt:short".to_owned(),
        ),
    ] {
        let mut legacy = hand_row(&id, NOW, "rust-module", opus(), "accepted", "worker");
        legacy["prior_experience_id"] = json!(first_id);
        legacy["evidence_refs"] = json!([source]);
        legacy["tags"] = json!(["capture:bridge-job", "corrects-prior"]);
        cycle.record_experience(&legacy).unwrap();
    }
    let before = fs::read(scratch.state().join("experience.sqlite3")).unwrap();
    let current = card(&cycle, None, 1500);
    assert!(current.contains("opus n=4 "), "{current}");
    assert!(current.contains("fail 1"), "{current}");
    assert!(!cycle.ledger_markdown(None).unwrap().contains("заменено"));
    assert_eq!(
        before,
        fs::read(scratch.state().join("experience.sqlite3")).unwrap()
    );
}

fn hand_row(id: &str, at: &str, family: &str, model: &str, status: &str, cause: &str) -> Value {
    let actor = json!({"role":"implement","manufacturer":"test","provider":"test",
        "model_requested":model,"model_observed":model,"effort_requested":"high",
        "effort_observed":"high","harness":"test","harness_version":"1"});
    json!({"schema_version":1,"experience_id":id,"recorded_at":at,
        "project":"scalens","task_family":family,"task_contract_digest":"a".repeat(64),
        "brief_digest":"b".repeat(64),"direction":{"setters":[actor.clone()],"executor":actor,"reviewers":[]},
        "prior_experience_id":null,"intervention":"Hand row","prediction":null,
        "outcome":{"status":status,"cause":cause,"summary":"Hand-written observation"},
        "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":600_000,"root_review_ms":null},
        "evidence_refs":["test:hand"],"tags":["hand-row"]})
}

fn card(cycle: &LearningCycle, family: Option<&str>, max_bytes: usize) -> String {
    cycle
        .routing_card(&CardRequest {
            project: None,
            task_family: family.map(str::to_owned),
            work_class: None,
            max_bytes,
        })
        .unwrap()
}

#[test]
fn the_card_groups_exact_versions_by_family_weighs_old_releases_and_is_deterministic() {
    let scratch = Scratch::new();
    let cycle = scratch.cycle();
    let luna = models::latest(models::LUNA);
    for event in [
        hand_row(
            "old-opus",
            "2026-09-01T10:00:00Z",
            "rust-module",
            OLDER_OPUS,
            "revised",
            "brief",
        ),
        hand_row(
            "new-opus-1",
            "2026-09-22T10:00:00Z",
            "rust-module",
            opus(),
            "accepted",
            "worker",
        ),
        hand_row(
            "new-opus-2",
            "2026-09-23T10:00:00Z",
            "rust-module",
            opus(),
            "accepted",
            "worker",
        ),
        hand_row(
            "luna-1",
            "2026-09-22T11:00:00Z",
            "docs-edit",
            luna,
            "failed",
            "brief",
        ),
    ] {
        cycle.record_experience(&event).unwrap();
    }
    let first = card(&cycle, None, 1500);
    assert_eq!(first, card(&cycle, None, 1500), "same store, same card");
    assert!(first.len() <= 1500);
    // Both exact Opus versions land in one family; the older release weighs half.
    assert!(
        first.contains("opus n=3 cur=2: acc 2 rev 1 fail 0 aband 0 · w-acc 80%"),
        "{first}"
    );
    assert!(first.contains("median 10m"), "{first}");
    assert!(first.contains("causes: brief 1"), "{first}");
    assert!(first.contains("wins: rust-module 2"), "{first}");
    assert!(first.contains("luna n=1"), "{first}");
    assert!(
        !first.contains(OLDER_OPUS),
        "no exact version in the card: {first}"
    );
    assert!(first.contains("never a route change"));
    // Families come by observation count: Opus before Luna.
    assert!(first.find("opus n=").unwrap() < first.find("luna n=").unwrap());

    let docs = card(&cycle, Some("docs-edit"), 1500);
    assert!(
        docs.contains("luna n=1") && !docs.contains("opus n="),
        "{docs}"
    );
}

#[test]
fn the_card_never_exceeds_its_byte_budget() {
    let scratch = Scratch::new();
    let cycle = scratch.cycle();
    let luna = models::latest(models::LUNA);
    let flash = models::latest(models::DEEPSEEK_FLASH);
    let glm = models::latest(models::GLM_FLASH);
    let mut index = 0;
    for model in [opus(), luna, flash, glm, "some-unregistered-model"] {
        for _ in 0..4 {
            index += 1;
            let mut row = hand_row(
                &format!("row-{index:02}"),
                &format!("2026-09-{:02}T10:00:00Z", 1 + index),
                &format!("family-with-a-long-descriptive-name-{}", index % 3),
                model,
                if index % 2 == 0 {
                    "accepted"
                } else {
                    "revised"
                },
                "brief",
            );
            row["tags"] = json!([
                "capture:bridge-job",
                "hidden-oracle:passed",
                "a-long-domain-tag",
                "another-domain-tag"
            ]);
            row["outcome"]["summary"] = json!(format!(
                "Captured.\nlesson: {} number {index}\nlesson: a shared lesson that repeats across many rows",
                "x".repeat(150)
            ));
            cycle.record_experience(&row).unwrap();
        }
    }
    for budget in [512, 600, 700, 1000, 1500, 4000] {
        let text = card(&cycle, None, budget);
        assert!(
            text.len() <= budget,
            "{budget}: {} bytes\n{text}",
            text.len()
        );
        assert!(text.ends_with("(project, task_family).\n"), "{text}");
    }
    // The longest filters still leave room for the header at the minimum.
    let long = "f".repeat(200);
    let text = cycle
        .routing_card(&CardRequest {
            project: Some(long.clone()),
            task_family: Some(long),
            work_class: None,
            max_bytes: 512,
        })
        .unwrap();
    assert!(
        text.len() <= 512 && text.contains("No observations match."),
        "{text}"
    );
    let small = card(&cycle, None, 700);
    assert!(
        small.contains("more families: experience-query only."),
        "{small}"
    );
    let large = card(&cycle, None, 4000);
    assert!(
        large.contains("other:some-unregistered-model n=4"),
        "{large}"
    );
    assert!(
        large.contains("[4] a shared lesson that repeats across many rows"),
        "{large}"
    );
    assert!(large.contains("oracle 4/4"), "{large}");
    assert!(
        cycle
            .routing_card(&CardRequest {
                project: None,
                task_family: None,
                work_class: None,
                max_bytes: 100,
            })
            .is_err()
    );
}

#[test]
fn the_generated_ledger_contains_every_captured_row() {
    let scratch = Scratch::new();
    let cycle = scratch.cycle();
    let mut ids = Vec::new();
    for (job, verdict) in [(JOB, "accepted"), (OTHER_JOB, "revised")] {
        write_job(&scratch, &completed_job(job));
        let mut judged = judgment(verdict, "worker", "rust-module");
        judged.lessons = vec![format!("Lesson of {verdict} | with a pipe")];
        ids.push(
            cycle
                .capture_experience(&job_source(&scratch, job), &judged)
                .unwrap()["experience_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    cycle
        .record_experience(&hand_row(
            "hand-1",
            "2026-09-20T10:00:00Z",
            "docs-edit",
            "unknown",
            "failed",
            "brief",
        ))
        .unwrap();
    ids.push("hand-1".to_owned());
    let ledger = cycle.ledger_markdown(None).unwrap();
    assert_eq!(ledger, cycle.ledger_markdown(None).unwrap());
    for id in &ids {
        assert!(
            ledger.contains(&format!("`{id}`")),
            "{id} missing:\n{ledger}"
        );
    }
    assert!(ledger.contains("## Текущие выводы"));
    assert!(
        ledger.contains("Lesson of accepted \\| with a pipe"),
        "{ledger}"
    );
    assert!(ledger.contains("не меняют маршрут"));
    // Every table row has the same number of cells.
    let rows: Vec<&str> = ledger
        .lines()
        .filter(|line| line.starts_with("| 20"))
        .collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert_eq!(row.matches(" | ").count(), 9, "{row}");
    }
}

#[test]
fn the_seeded_rules_fire_on_every_bad_brief_and_stay_quiet_on_every_fixed_one() {
    let rules = shipped_rules();
    assert_eq!(rules.rules.len(), 7);
    for rule in &rules.rules {
        assert!(!rule.origin.is_empty());
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/briefs");
    let index: Value = serde_json::from_slice(&fs::read(dir.join("index.json")).unwrap()).unwrap();
    let mut fired_somewhere = std::collections::BTreeSet::new();
    for entry in index["briefs"].as_array().unwrap() {
        let file = entry["file"].as_str().unwrap();
        let kinds = strings(&entry["kinds"]);
        let expected = strings(&entry["fires"]);
        let report = rules
            .lint(&fs::read(dir.join(file)).unwrap(), &kinds)
            .unwrap();
        let mut fired: Vec<String> = report
            .findings
            .iter()
            .map(|finding| finding.rule_id.clone())
            .collect();
        fired.sort();
        fired.dedup();
        assert_eq!(fired, expected, "{file}: {}", report.to_text(file));
        fired_somewhere.extend(fired);
    }
    // Every seeded rule has a brief it fires on.
    let every: std::collections::BTreeSet<String> =
        rules.rules.iter().map(|rule| rule.id.clone()).collect();
    assert_eq!(fired_somewhere, every);
}

#[test]
fn lint_exits_zero_or_one_and_refuses_bad_input() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/briefs");
    let lint = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["brief", "lint"])
            .args(args)
            .output()
            .unwrap()
    };
    let bad = dir.join("bridge-job-tmpdir-forbidden.md");
    let good = dir.join("bridge-job-tmpdir-granted.md");
    let output = lint(&["--kind", "bridge-job", bad.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("bridge-job-write-scope") && text.contains("line 8"),
        "{text}"
    );
    let output = lint(&[
        "--kind",
        "bridge-job",
        "--format",
        "json",
        good.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["clean"], true);
    assert_eq!(report["findings"], json!([]));
    assert_eq!(report["policy_effect"], "none");
    // FILE may stand anywhere among the options.
    let first = lint(&[
        bad.to_str().unwrap(),
        "--format",
        "json",
        "--kind",
        "bridge-job",
    ]);
    assert_eq!(first.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(report["findings"][0]["rule_id"], "bridge-job-write-scope");
    // Two files, an unknown kind, a missing kind and a missing file are errors,
    // not clean.
    assert_eq!(
        lint(&[
            "--kind",
            "any",
            good.to_str().unwrap(),
            bad.to_str().unwrap()
        ])
        .status
        .code(),
        Some(2)
    );
    assert_eq!(
        lint(&["--kind", "email", good.to_str().unwrap()])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(lint(&[good.to_str().unwrap()]).status.code(), Some(2));
    assert_eq!(
        lint(&["--kind", "any", "/nonexistent/brief.md"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn a_rule_candidate_is_printed_but_cannot_be_used_until_root_writes_its_check() {
    let scratch = Scratch::new();
    write_job(&scratch, &completed_job(JOB));
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "capture", "--job", JOB, "--bridge-state"])
        .arg(scratch.bridge())
        .arg("--state-root")
        .arg(scratch.state())
        .args([
            "--verdict",
            "failed",
            "--cause",
            "brief",
            "--task-family",
            "rust-module",
            "--lesson",
            "Never forbid $TMPDIR in a bridge brief",
            "--rule-candidate",
            "--now",
            NOW,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
    let candidate = &receipt["rule_candidates"][0];
    assert_eq!(candidate["applies_to"], "bridge-job");
    assert_eq!(candidate["checks"], json!([]));
    assert_eq!(
        candidate["evidence"],
        json!([format!("capture-bridge-job-{JOB}")])
    );
    assert!(
        candidate["id"]
            .as_str()
            .unwrap()
            .starts_with("candidate-never-forbid")
    );
    let file =
        json!({"schema_version": 1, "rules_version": 1, "owner": "root", "rules": [candidate]});
    let error = Rules::parse(&serde_json::to_vec(&file).unwrap())
        .unwrap_err()
        .to_string();
    assert!(error.contains("checks must hold"), "{error}");

    // The same job again, without --prior, is refused by the CLI too.
    let again = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "capture", "--job", JOB, "--bridge-state"])
        .arg(scratch.bridge())
        .arg("--state-root")
        .arg(scratch.state())
        .args([
            "--verdict",
            "failed",
            "--cause",
            "brief",
            "--task-family",
            "rust-module",
        ])
        .output()
        .unwrap();
    assert_eq!(again.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&again.stderr).contains("--prior"));

    // The read-only views reach the same store through the CLI.
    let view = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .arg("learning")
            .args(args)
            .arg("--state-root")
            .arg(scratch.state())
            .output()
            .unwrap()
    };
    let card = view(&["card", "--task-family", "rust-module"]);
    assert!(
        card.status.success(),
        "{}",
        String::from_utf8_lossy(&card.stderr)
    );
    let card = String::from_utf8(card.stdout).unwrap();
    assert!(
        card.len() <= 1500 && card.contains("opus n=1 cur=1: acc 0 rev 0 fail 1"),
        "{card}"
    );
    assert!(
        card.contains("[1] Never forbid $TMPDIR in a bridge brief"),
        "{card}"
    );
    assert_eq!(view(&["card", "--max-bytes", "100"]).status.code(), Some(2));
    let ledger = view(&["ledger", "--format", "md"]);
    assert!(ledger.status.success());
    let ledger = String::from_utf8(ledger.stdout).unwrap();
    assert!(
        ledger.contains(&format!("`capture-bridge-job-{JOB}`")),
        "{ledger}"
    );
    assert_eq!(view(&["ledger", "--format", "json"]).status.code(), Some(2));
}

fn prep_event(id: &str) -> Value {
    hand_row(
        id,
        "2026-09-20T16:00:00Z",
        "backlog-execution",
        "unknown",
        "failed",
        "brief",
    )
}

fn prep_card(card_id: &str, instruction: &str) -> Value {
    json!({"card_id":card_id,"card_version":1,"project":"scalens","task_family":"backlog-execution",
        "scope":"transferable_hypothesis","direction_source_experience_id":null,
        "when":"Новое задание","instruction":instruction,
        "failure_prevented":"Повтор отказа","evidence_ids":["incident-brief"],
        "evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: другой исполнитель",
        "tags":["advisory-capsule","fixture"]})
}

fn prep_request() -> Value {
    json!({"schema_version":1,"target":{"project":"scalens","task_family":"backlog-execution","direction":null},"byte_budget":4096})
}

fn covering_rules(cards: &[&str]) -> Value {
    json!({"schema_version": 1, "rules_version": 7, "owner": "root", "rules": [{
        "id": "bridge-job-write-scope", "applies_to": "bridge-job",
        "checks": [{"forbid": "(?i)do not write to .\\$TMPDIR", "why": "fixture"}],
        "message": "Grant $TMPDIR.", "evidence": ["incident-brief"], "origin": "fixture",
        "covers_cards": cards
    }]})
}

#[test]
fn experience_prepare_leaves_out_a_lint_covered_card_and_reports_it() {
    let scratch = Scratch::new();
    let cycle = scratch.cycle();
    cycle
        .record_experience(&prep_event("incident-brief"))
        .unwrap();
    let covered = prep_card("card-tmpdir", "Если бриф для моста, то разреши $TMPDIR.");
    let kept = prep_card(
        "card-report",
        "Если отчёт, то опиши фактическое состояние файлов.",
    );
    let catalog = json!({"schema_version": 1, "candidates": [covered, kept.clone()]});
    let rules =
        Rules::parse(&serde_json::to_vec(&covering_rules(&["card-tmpdir"])).unwrap()).unwrap();

    // Without coverage the result is exactly the old one and has no report.
    let plain = cycle.prepare_experience(&prep_request(), &catalog).unwrap();
    assert!(plain.get("lint_excluded").is_none());
    assert_eq!(
        plain,
        cycle
            .prepare_experience_with_lint(&prep_request(), &catalog, &Default::default())
            .unwrap()
    );

    let result = cycle
        .prepare_experience_with_lint(&prep_request(), &catalog, &rules.card_coverage())
        .unwrap();
    assert_eq!(
        result["lint_excluded"],
        json!([{"card_id":"card-tmpdir","card_version":1,"rule_id":"bridge-job-write-scope",
            "reason":"covered_by_brief_lint_rule"}])
    );
    assert_eq!(result["capsule"]["selected"], json!([kept]));
    let text = result["brief_text"].as_str().unwrap();
    assert!(
        text.contains("опиши фактическое состояние") && !text.contains("$TMPDIR"),
        "{text}"
    );
    assert!(
        result["brief_text"].as_str().unwrap().len() < plain["brief_text"].as_str().unwrap().len(),
        "a checked rule costs no brief context"
    );

    // A declared card that a rule covers counts as delivered by its check.
    let required = json!({"schema_version": 2,
        "required_cards": [{"card_id":"card-tmpdir","card_version":1},{"card_id":"card-report","card_version":1}],
        "candidates": catalog["candidates"]});
    let result = cycle
        .prepare_experience_with_lint(&prep_request(), &required, &rules.card_coverage())
        .unwrap();
    assert_eq!(result["lint_excluded"][0]["card_id"], "card-tmpdir");
    assert_eq!(
        result["preparation_kind"],
        "required_experience_preparation"
    );

    // Everything covered: nothing to compile, and nothing is hidden.
    let all = Rules::parse(
        &serde_json::to_vec(&covering_rules(&["card-tmpdir", "card-report"])).unwrap(),
    )
    .unwrap();
    let result = cycle
        .prepare_experience_with_lint(&prep_request(), &catalog, &all.card_coverage())
        .unwrap();
    assert_eq!(result["capsule"], Value::Null);
    assert_eq!(result["brief_text"], "");
    assert_eq!(result["lint_excluded"].as_array().unwrap().len(), 2);

    // The CLI reads the rule file and reports the exclusion to Root on stderr.
    let rules_path = scratch.root.join("rules.json");
    fs::write(
        &rules_path,
        serde_json::to_vec(&covering_rules(&["card-tmpdir"])).unwrap(),
    )
    .unwrap();
    let request_path = scratch.root.join("request.json");
    let catalog_path = scratch.root.join("catalog.json");
    fs::write(&request_path, serde_json::to_vec(&prep_request()).unwrap()).unwrap();
    fs::write(&catalog_path, serde_json::to_vec(&catalog).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["learning", "experience-prepare", "--request"])
        .arg(&request_path)
        .arg("--catalog")
        .arg(&catalog_path)
        .arg("--state-root")
        .arg(scratch.state())
        .arg("--lint-rules")
        .arg(&rules_path)
        .args(["--format", "text"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("$TMPDIR"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .contains("left out card-tmpdir v1: covered by brief lint rule bridge-job-write-scope"),
        "{stderr}"
    );
}

#[test]
fn lint_rules_reports_rules_without_stored_evidence() {
    let scratch = Scratch::new();
    let cycle = scratch.cycle();
    cycle
        .record_experience(&prep_event("incident-brief"))
        .unwrap();
    let run = |rules: &Path| {
        Command::new(env!("CARGO_BIN_EXE_scalens"))
            .args(["brief", "lint-rules", "--rules"])
            .arg(rules)
            .arg("--state-root")
            .arg(scratch.state())
            .output()
            .unwrap()
    };
    let present = scratch.root.join("present.json");
    fs::write(&present, serde_json::to_vec(&covering_rules(&[])).unwrap()).unwrap();
    let output = run(&present);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let mut missing = covering_rules(&[]);
    missing["rules"][0]["evidence"] = json!(["incident-brief", "not-stored"]);
    let missing_path = scratch.root.join("missing.json");
    fs::write(&missing_path, serde_json::to_vec(&missing).unwrap()).unwrap();
    let output = run(&missing_path);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("missing from the store: not-stored"));
    // The shipped rules cite no rows yet: Root fills them from the real store.
    let shipped = repository_root().join("plugins/scalens/assets/brief-lint-rules.json");
    let output = run(&shipped);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("cites no experience row yet"));
}

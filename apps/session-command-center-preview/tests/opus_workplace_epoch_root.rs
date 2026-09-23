use serde_json::{Value, json};
use session_command_center_preview::harness::Seal;
use session_command_center_preview::opus::{
    claude::{
        AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
        SubscriptionUsageSnapshot, UsageWindow,
    },
    error::BridgeError,
    execution::{ExecutionProvider, ExecutionService},
    profile::ProfileStore,
    worktree::capture_git_source_epoch,
};
use session_command_center_preview::{
    brief,
    learning::{LearningCycle, PrepareOutcome},
};
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
};
const ROUTE: &str = "claude-code-opus-5-xhigh";
const NOW: &str = "2026-09-09T10:00:00Z";
/// The Claude Code release and digest observed when the delegation is
/// prepared: the release the selection request names.
fn observed(request: &Value) -> Seal {
    Seal {
        family: request["harness"]
            .as_str()
            .expect("request harness")
            .to_owned(),
        release: request["harness_release"]
            .as_str()
            .expect("request release")
            .to_owned(),
        sha256: "1f0f6a4dbb2f4c5a9e0c58a2d1b47c3e5a6f7089badc0ffee1234567890abcde".to_owned(),
    }
}

fn manifest() -> Value {
    json!({
        "schemaVersion": 2,
        "agentModes": {
            "claude-code-worktree": {
                "harnessFamily": "claude-code",
                "nativePreset": "stream-json-isolated-worktree",
                "status": "proven",
            },
        },
        "modelTargets": {
            "anthropic-claude-opus-5-xhigh": {
                "provider": "anthropic",
                "model": "claude-opus-5-5",
                "reasoning": "xhigh",
            },
        },
        "capabilityProfiles": {
            "opus-bridge-worker": {
                "requiredSkills": ["ponytail", "orch-worker"],
                "inputPolicy": "standard",
            },
        },
        "routes": {
            ROUTE: {
                "harnessFamily": "claude-code",
                "agentModeId": "claude-code-worktree",
                "modelTargetId": "anthropic-claude-opus-5-xhigh",
                "capabilityProfileId": "opus-bridge-worker",
                "status": "proven",
                "selectionEnabled": true,
            },
        },
    })
}

fn packet(binding: Value) -> Value {
    json!({
        "schema_version": 1,
        "packet_id": "scalens-b-fixture",
        "task_family": "prepared-opus-dispatch",
        "outcome": "Bind explicit phases to the prepared delegation.",
        "deliverables": ["One bound dispatch"],
        "non_goals": ["No manifest changes"],
        "constraints": ["Rust only"],
        "acceptance_oracles": ["The bound phase is refused when identity changes"],
        "context_plan": {
            "must_know": ["opus bridge seam"],
            "may_discover": ["directly referenced helpers"],
            "excluded": ["credentials"],
            "relevant_failures": ["continuation auto-max"],
        },
        "authority": {
            "acceptance_owner": "GPT-6 Astra/high",
            "worker_may_decide": ["local implementation details"],
        },
        "stop_conditions": ["Missing binding fails closed"],
        "execution_binding": binding,
    })
}

fn selection_request() -> Value {
    json!({
        "schema_version": 1,
        "deployment_namespace": "fixture-deployment",
        "owner_namespace": "fixture-owner",
        "project_namespace": "project-b",
        "policy_namespace": "fixture-policy-v1",
        "task_family": "prepared-opus-dispatch",
        "provider": "anthropic",
        "model": "claude-opus-5-5",
        "harness": "claude-code",
        "profile": "opus-bridge-worker",
        "reasoning": "xhigh",
        "harness_release": "2.1.220",
        "agent_mode": "claude-code-worktree",
        "brief_version": brief::BRIEF_VERSION,
        "understanding_policy": "required",
        "toolchain_epoch": "fixture-epoch-1",
        "task_role": "implementation",
        "runtime_host_route_id": ROUTE,
    })
}

fn ledger_event() -> Value {
    let request = selection_request();
    json!({
        "schema_version": 2,
        "ts": "2026-09-08T10:00:00Z",
        "deployment_namespace": request["deployment_namespace"],
        "owner_namespace": request["owner_namespace"],
        "project_namespace": request["project_namespace"],
        "policy_namespace": request["policy_namespace"],
        "task_family": request["task_family"],
        "provider": request["provider"],
        "model": request["model"],
        "harness": request["harness"],
        "profile": request["profile"],
        "reasoning": request["reasoning"],
        "harness_release": request["harness_release"],
        "agent_mode": request["agent_mode"],
        "brief_version": request["brief_version"],
        "understanding_policy": request["understanding_policy"],
        "toolchain_epoch": request["toolchain_epoch"],
        "context_digest": "1111111111111111111111111111111111111111111111111111111111111111",
        "skill_digest": "2222222222222222222222222222222222222222222222222222222222222222",
        "attempt_receipt_digest": "3333333333333333333333333333333333333333333333333333333333333333",
        "understanding": {
            "initial_status": "aligned",
            "sol_verdict": "accept",
            "rebrief_count": 0,
            "mismatch_categories": [],
            "repair_kind": "none",
            "initial_receipt_digest": "4444444444444444444444444444444444444444444444444444444444444444",
            "final_receipt_digest": "5555555555555555555555555555555555555555555555555555555555555555",
            "packet_digest": "6666666666666666666666666666666666666666666666666666666666666666",
            "task_role": request["task_role"],
            "logical_parent_packet_id": "fixture-parent",
            "runtime_host_route_id": request["runtime_host_route_id"],
        },
        "outcome": "accepted_first_pass",
        "gate_covered": true,
        "gate_name": "fixture gate",
        "critic_covered": false,
        "critic_findings_accepted": 0,
        "critic_findings_rejected": 0,
        "escaped_defects": 0,
    })
}

struct MutatingPreflight {
    source: PathBuf,
    calls: Rc<Cell<usize>>,
}
impl ExecutionProvider for MutatingPreflight {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        fs::write(self.source.join("input.txt"), "changed during preflight\n").unwrap();
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/root/controlled-provider".into(),
            claude_version: "2.1.220 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: "claude-opus-5-5".into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: chrono::Utc::now().to_rfc3339(),
                source: "Root fixture".into(),
                billing_mode: "claude.ai_subscription".into(),
                subscription_type: "max".into(),
                subscription_confirmed: true,
                five_hour: UsageWindow {
                    utilization: 0.0,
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
                maximum_relevant_utilization: 0.0,
            },
        })
    }
    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        Err(BridgeError::internal(
            "Root witness: provider was invoked on the wrong source epoch",
        ))
    }
}

fn git(source: &Path, args: &[&str]) {
    let result = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn root_actual_snapshot_must_match_the_prepared_epoch_after_preflight() {
    let temp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    let source = base.join("source");
    fs::create_dir(&source).unwrap();
    let source = fs::canonicalize(source).unwrap();
    git(&source, &["init", "-q"]);
    fs::write(source.join("input.txt"), "original\n").unwrap();
    let skills_root = source.join(".skills");
    let mut skills = Vec::new();
    for name in ["ponytail", "orch-worker"] {
        let rel = format!(".skills/{name}/SKILL.md");
        let path = source.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes = format!("# {name}\nRoot test fixture\n");
        fs::write(&path, &bytes).unwrap();
        skills.push(json!({"relative_path":rel,"sha256":brief::sha256_bytes(bytes.as_bytes())}));
    }
    git(&source, &["add", "."]);
    git(
        &source,
        &[
            "-c",
            "user.name=Root Fixture",
            "-c",
            "user.email=root-fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let epoch = capture_git_source_epoch(&source).unwrap();
    let cycle = LearningCycle::new(base.join("learning"));
    cycle.record(&ledger_event()).unwrap();
    let packet =
        packet(json!({"source_epoch":epoch,"skills":skills,"writable_paths":["input.txt"]}));
    let outcome = cycle
        .prepare(
            &packet,
            &selection_request(),
            &manifest(),
            ROUTE,
            &["ponytail".into(), "orch-worker".into()],
            &json!({}),
            &skills_root,
            None,
            Some(NOW),
            &observed(&selection_request()),
        )
        .unwrap();
    let PrepareOutcome::Ready(prepared) = outcome else {
        panic!("fixture preparation blocked")
    };
    let args = json!({"task":"scalens-b-fixture","cwd":source,"model":"claude-opus-5-5","effort":"xhigh","filesystem_access":"isolated-worktree","claude_workflow":"none","fanout":"none","phase":"understanding","prepared_delegation":prepared.into_value()});
    let calls = Rc::new(Cell::new(0));
    let store = ProfileStore::new(base.join("bridge"));
    store.initialize().unwrap();
    let error = ExecutionService::with_provider(
        store,
        MutatingPreflight {
            source,
            calls: calls.clone(),
        },
    )
    .execute(args.as_object().unwrap())
    .unwrap_err();
    assert_eq!(
        calls.get(),
        0,
        "preflight source drift must be refused before the model call"
    );
    assert_eq!(error.code, "phase_source_epoch_mismatch");
}

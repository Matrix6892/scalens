use std::collections::BTreeMap;

use serde_json::{Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudeRequest, ClaudeStreamGuard, ExtraUsage, MAX_CONCURRENT_SUBAGENTS,
    MAX_CONTROLLED_PROMPT_BYTES, MAX_SUBAGENTS, REQUIRED_MODEL, SubscriptionUsageSnapshot,
    UsageWindow, assert_prompt_within_context_budget, assert_quota_available,
    blocked_billing_environment, build_claude_args, build_claude_settings, build_claude_usage_args,
    combine_subscription_usage, credential_store_for_platform, enabled_claude_tools,
    parse_claude_usage_command, parse_subscription_usage, parse_version, sanitized_environment,
    validate_runtime_models, validate_subscription_auth, version_at_least,
};
use session_command_center_preview::opus::policy::{
    ClaudeWorkflow, EffortLevel, FanoutMode, FilesystemAccess,
};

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
        Some(&REQUIRED_MODEL.to_owned())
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

    let models = serde_json::from_value::<Value>(json!({"claude-opus-5": {}}))
        .unwrap()
        .as_object()
        .cloned()
        .unwrap();
    assert_eq!(
        validate_runtime_models(&models).unwrap(),
        vec!["claude-opus-5".to_owned()]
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
    assert_eq!(value_after("--model"), Some(REQUIRED_MODEL.to_owned()));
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
    let args = build_claude_args(&delegated);
    assert_eq!(
        args.iter().find_map(|arg| (arg == "--model")
            .then(|| args[args.iter().position(|value| value == "--model").unwrap() + 1].clone())),
        Some(REQUIRED_MODEL.to_owned())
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
    assert!(system_prompt.contains("Every subagent must use claude-opus-5"));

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
fn stream_guard_bounds_direct_workflow_and_model_activity() {
    let mut disabled = ClaudeStreamGuard::new(FanoutMode::None);
    assert_eq!(
        disabled
            .consume(json!({
                "type": "assistant",
                "message": {
                    "model": REQUIRED_MODEL,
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
                    "model": REQUIRED_MODEL,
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
                    "model": REQUIRED_MODEL,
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
                    "model": REQUIRED_MODEL,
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
            "message": {"model": REQUIRED_MODEL, "content": [{"type": "tool_use", "name": "Workflow", "id": "workflow"}]}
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

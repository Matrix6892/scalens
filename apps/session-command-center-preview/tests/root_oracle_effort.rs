//! Root hidden oracle for the effort-policy change (P3, 2026-09-24).
//!
//! A controlled provider runs through the real execution application, so its
//! preflight and call counts show whether anything reached Claude.ai. A 429
//! from the usage preflight or from the task call starts a durable pause in
//! the bridge state directory; every later request inside it is refused
//! before any provider operation, and the first request after it is the single
//! recovery probe. The controlled provider is test evidence, never live route
//! qualification.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use session_command_center_preview::opus::claude::{
    AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
    SubscriptionUsageSnapshot, UsageWindow,
};
use session_command_center_preview::opus::error::BridgeError;
use session_command_center_preview::opus::execution::{ExecutionProvider, ExecutionService};
use session_command_center_preview::opus::profile::ProfileStore;
use tempfile::TempDir;

const MODEL: &str = "claude-opus-5-5";

#[derive(Clone, Default)]
struct Calls {
    preflight: Rc<Cell<u32>>,
    call: Rc<Cell<u32>>,
    effort: Rc<std::cell::RefCell<Option<String>>>,
}

impl Calls {
    fn observed(&self) -> (u32, u32) {
        (self.preflight.get(), self.call.get())
    }
}

struct Controlled {
    calls: Calls,
}

fn usage() -> SubscriptionUsageSnapshot {
    let window = UsageWindow {
        utilization: 12.5,
        resets_at: None,
    };
    SubscriptionUsageSnapshot {
        checked_at: chrono::Utc::now().to_rfc3339(),
        source: "controlled-test-provider".into(),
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
    }
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        self.calls.preflight.set(self.calls.preflight.get() + 1);
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "2.1.280 (Claude Code)".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: MODEL.into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: usage(),
        })
    }

    fn call(
        &mut self,
        request: &ClaudeRequest,
        preflight: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.call.set(self.calls.call.get() + 1);
        *self.calls.effort.borrow_mut() = Some(request.effort.to_string());
        Ok(ClaudeResponse {
            result: "Controlled delivery.".into(),
            session_id: request.session_id.clone(),
            actual_models: vec![request.model.clone()],
            model_usage: Map::new(),
            duration_ms: Some(1200.0),
            duration_api_ms: Some(900.0),
            total_cost_usd_estimate: Some(0.12),
            usage: json!({"input_tokens": 41, "output_tokens": 19})
                .as_object()
                .cloned()
                .unwrap_or_default(),
            subscription_usage: preflight.subscription_usage.clone(),
            subagent_count: 0,
            max_concurrent_subagents: 0,
            permission_denial_count: 0,
        })
    }
}

fn run(state: &Path, calls: &Calls, arguments: Value) -> Result<Value, BridgeError> {
    let store = ProfileStore::new(state);
    store.initialize()?;
    let provider = Controlled {
        calls: calls.clone(),
    };
    ExecutionService::with_provider(store, provider).execute(arguments.as_object().expect("object"))
}

fn temporary() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&root).expect("fixture root");
    tempfile::tempdir_in(root).expect("tempdir")
}

fn long_complex_task() -> String {
    format!(
        "Design a critical security architecture migration. {}",
        "Keep every invariant. ".repeat(400)
    )
}

#[test]
fn root_oracle_low_is_refused_before_any_provider_operation() {
    let state = temporary();
    let calls = Calls::default();
    let error = run(
        state.path(),
        &calls,
        json!({"task": "Fix one typo.", "model": MODEL, "effort": "low"}),
    )
    .expect_err("low");
    assert_eq!(error.code, "effort_not_allowed");
    assert!(
        error.next_action.contains("medium"),
        "{}",
        error.next_action
    );
    assert_eq!(calls.observed(), (0, 0));
}

#[test]
fn root_oracle_explicit_effort_runs_exactly() {
    for (requested, task) in [
        ("medium", long_complex_task()),
        ("high", long_complex_task()),
        ("xhigh", "Fix one typo.".to_owned()),
    ] {
        let state = temporary();
        let calls = Calls::default();
        run(
            state.path(),
            &calls,
            json!({"task": task, "model": MODEL, "effort": requested}),
        )
        .expect("delivered");
        assert_eq!(
            calls.effort.borrow().as_deref(),
            Some(requested),
            "{requested}"
        );
    }
}

#[test]
fn root_oracle_auto_ignores_brief_length_and_never_selects_low() {
    let cases = [
        ("Summarize the controlled fixture. ".repeat(220), "high"),
        ("Fix one typo.".to_owned(), "medium"),
        (long_complex_task(), "xhigh"),
    ];
    for (task, expected) in cases {
        let state = temporary();
        let calls = Calls::default();
        run(state.path(), &calls, json!({"task": task, "model": MODEL})).expect("delivered");
        assert_eq!(
            calls.effort.borrow().as_deref(),
            Some(expected),
            "{}",
            &task[..30]
        );
    }
}

fn shipped() -> Value {
    serde_json::from_str(include_str!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .expect("manifest")
}

#[test]
fn root_oracle_manifest_tiers_bind_every_route_effort() {
    use session_command_center_preview::models::Registry;
    let manifest = shipped();
    let registry = Registry::from_manifest(&manifest).expect("shipped");
    assert_eq!(
        registry.effort_tier("opus").expect("opus").default(),
        "high"
    );
    assert_eq!(registry.effort_tier("luna").expect("luna").default(), "max");
    assert!(
        !registry
            .effort_tier("luna")
            .unwrap()
            .allowed()
            .iter()
            .any(|l| l == "medium")
    );
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut manifest = shipped();
        edit(&mut manifest);
        Registry::from_manifest(&manifest).is_err()
    };
    assert!(refused(
        &|m| m["modelTargets"]["anthropic-opus-5-high"]["reasoning"] = json!("max")
    ));
    assert!(refused(
        &|m| m["modelTargets"]["openai-luna-max"]["reasoning"] = json!("medium")
    ));
    assert!(refused(
        &|m| m["modelFamilies"]["opus"]["effortTier"] = json!("gold")
    ));
    assert!(refused(
        &|m| m["effortTiers"]["cheap"]["default"] = json!("medium")
    ));
    assert!(!refused(
        &|m| m["modelTargets"]["anthropic-opus-5-high"]["reasoning"] = json!("medium")
    ));
}

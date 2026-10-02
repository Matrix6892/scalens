//! Root-selected variants, absent from the implementation Workers' copies.
use serde_json::{Value, json};
use session_command_center_preview::{
    models,
    opus::{
        admission_refusal,
        claude::{
            AuthStatus, ClaudePreflight, ClaudeRequest, ClaudeResponse, ExtraUsage,
            SubscriptionUsageSnapshot, UsageWindow,
        },
        error::BridgeError,
        execution::{ExecutionProvider, ExecutionService},
        profile::ProfileStore,
    },
};
use std::{cell::Cell, fs, rc::Rc};

struct Controlled {
    early: bool,
    code: &'static str,
    calls: Rc<Cell<u32>>,
}

impl ExecutionProvider for Controlled {
    fn preflight(&mut self) -> Result<ClaudePreflight, BridgeError> {
        if self.early {
            return Err(BridgeError::new(
                self.code,
                "Controlled preflight refusal",
                "Inspect it.",
            ));
        }
        let window = UsageWindow {
            utilization: 10.0,
            resets_at: None,
        };
        Ok(ClaudePreflight {
            ok: true,
            harness: None,
            claude_path: "/controlled/claude".into(),
            claude_version: "controlled-fixture".into(),
            auth: AuthStatus {
                logged_in: true,
                auth_method: "claude.ai".into(),
                api_provider: "firstParty".into(),
                subscription_type: "max".into(),
            },
            required_model: models::latest(models::OPUS).into(),
            billing_mode: "claude.ai_subscription".into(),
            subscription_usage: SubscriptionUsageSnapshot {
                checked_at: chrono::Utc::now().to_rfc3339(),
                source: "controlled-fixture".into(),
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
                maximum_relevant_utilization: 10.0,
            },
        })
    }

    fn call(
        &mut self,
        _: &ClaudeRequest,
        _: &ClaudePreflight,
    ) -> Result<ClaudeResponse, BridgeError> {
        self.calls.set(self.calls.get() + 1);
        Err(BridgeError::new(
            self.code,
            "Controlled task-call refusal",
            "Inspect it.",
        ))
    }
}

#[test]
fn root_same_error_code_is_only_early_evidence_at_the_proven_producer_site() {
    for code in [
        "internal_error",
        "subscription_quota_reserve",
        "phase_source_epoch_mismatch",
        "provider_cooldown_active",
    ] {
        for early in [true, false] {
            let temp = tempfile::tempdir().unwrap();
            let state = temp.path().canonicalize().unwrap();
            let store = ProfileStore::new(&state);
            store.initialize().unwrap();
            let calls = Rc::new(Cell::new(0));
            let provider = Controlled {
                early,
                code,
                calls: calls.clone(),
            };
            let args = json!({"task":"Root holdout task", "model":models::latest(models::OPUS), "effort":"high"});
            let error = ExecutionService::with_provider(store, provider)
                .execute(args.as_object().unwrap())
                .unwrap_err();
            assert_eq!(error.code, code);
            let handle = error
                .details
                .as_ref()
                .and_then(|details| details.get("admission_refusal"));
            if early {
                assert_eq!(calls.get(), 0);
                let receipt = admission_refusal::read(std::path::Path::new(
                    handle.unwrap()["path"].as_str().unwrap(),
                ))
                .unwrap();
                assert_eq!(
                    receipt.stage,
                    admission_refusal::Stage::SubscriptionPreflight
                );
                assert!(!receipt.task_provider_call_attempted);
                assert!(!state.join("invocations").exists());
            } else {
                assert_eq!(calls.get(), 1);
                assert!(
                    handle.is_none(),
                    "post-call code cannot prove an early refusal: {error:?}"
                );
                assert!(!state.join(admission_refusal::DIRECTORY).exists());
                assert!(error.details.as_ref().unwrap()["invocation_evidence"].is_object());
            }
        }
    }
}

#[test]
fn root_occupied_refusal_store_preserves_the_original_generic_preflight_error() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().canonicalize().unwrap();
    let store = ProfileStore::new(&state);
    store.initialize().unwrap();
    let occupied = state.join(admission_refusal::DIRECTORY);
    fs::write(&occupied, b"root-owned existing bytes").unwrap();
    let calls = Rc::new(Cell::new(0));
    let args = json!({"task":"Root holdout task", "model":models::latest(models::OPUS)});
    let error = ExecutionService::with_provider(
        store,
        Controlled {
            early: true,
            code: "internal_error",
            calls: calls.clone(),
        },
    )
    .execute(args.as_object().unwrap())
    .unwrap_err();
    assert_eq!(error.code, "internal_error");
    assert_eq!(error.message, "Controlled preflight refusal");
    assert_eq!(error.next_action, "Inspect it.");
    assert_eq!(calls.get(), 0);
    let details = error.details.as_ref().unwrap();
    assert!(details.get("admission_refusal").is_none());
    assert!(details["admission_refusal_persistence_error"].is_string());
    assert_eq!(fs::read(occupied).unwrap(), b"root-owned existing bytes");
    assert!(!state.join("invocations").exists());
    assert!(matches!(
        details.get("observed_cost"),
        None | Some(Value::Null)
    ));
}

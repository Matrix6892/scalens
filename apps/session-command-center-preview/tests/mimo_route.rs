//! MiMo reviewer selection and the OpenCode configuration guard.
//! All subprocesses are native fakes; no model or network call is made.

#[path = "fixtures/fake_harness.rs"]
mod fake_harness;

use std::fs;
use std::process::Command;
use std::time::Duration;

use fake_harness::{NativeCli, OpenCodeExtras, opencode_responses};
use rusqlite::Connection;
use serde_json::{Value, json};
use session_command_center_preview::models;
use session_command_center_preview::profiles;
use session_command_center_preview::routing::{self, CheapRouteOffer, SelectionRequest, WorkClass};
use session_command_center_preview::worker::opencode::{
    OpenCodeError, RecoveryRequest, check_effective_config, observed_catalog, recover,
};
use tempfile::TempDir;

fn manifest() -> Value {
    serde_json::from_str(models::SHIPPED_MANIFEST).unwrap()
}

fn review(route: &str, family: &str) -> routing::Selection {
    routing::select(&SelectionRequest {
        work_class: WorkClass::IndependentReview,
        cheap_route: Some(CheapRouteOffer {
            route_id: route.into(),
            model: family.into(),
            reasoning: "high".into(),
            preferred: true,
            reason: "reviewer_requested_by_caller".into(),
        }),
        stated_untested_threat: false,
    })
}

#[test]
fn shipped_routes_validate_and_only_opencode_go_mimo_is_explicitly_selectable() {
    let manifest = manifest();
    profiles::validate_document(&manifest).unwrap();
    let go = &manifest["routes"][routing::REVIEW_MIMO_ROUTE_ID];
    let router = &manifest["routes"]["openrouter-mimo-review-high"];
    assert_eq!(go["selectionEnabled"], true);
    assert_eq!(go["status"], "declared_unproven");
    assert_eq!(go["agentModeId"], "opencode-cli-plan-readonly");
    assert_eq!(go["capabilityProfileId"], "read-only-worker");
    assert_eq!(router["selectionEnabled"], false);
    assert_eq!(router["status"], "declared_unproven");
    assert_eq!(
        router["fallbackAxes"],
        "provider=openrouter,harness=opencode-cli"
    );
    assert_eq!(manifest["modelFamilies"]["mimo"]["effortTier"], "cheap");
    assert_eq!(
        manifest["modelTargets"]["opencode-go-mimo-high"]["reasoning"],
        "high"
    );
    assert_eq!(
        models::registry()
            .family("mimo-openrouter")
            .unwrap()
            .resolve_opencode_catalog("openrouter/xiaomi/mimo-v2.6-pro\n")
            .unwrap(),
        "xiaomi/mimo-v2.6-pro"
    );

    let selected = review(routing::REVIEW_MIMO_ROUTE_ID, models::MIMO);
    assert_eq!(
        selected.route_id.as_deref(),
        Some(routing::REVIEW_MIMO_ROUTE_ID)
    );
    assert_eq!(
        selected.model.as_deref(),
        Some(models::latest(models::MIMO))
    );
    assert_eq!(selected.reasoning.as_deref(), Some("high"));
    assert_eq!(
        routing::select(&SelectionRequest {
            work_class: WorkClass::IndependentReview,
            cheap_route: None,
            stated_untested_threat: false,
        })
        .route_id
        .as_deref(),
        Some(routing::REVIEW_LUNA_MAX_ROUTE_ID)
    );
    // A failed Go check cannot turn the disabled OpenRouter declaration into
    // an automatic or explicit fallback identity.
    assert_eq!(
        review("openrouter-mimo-review-high", "mimo-openrouter")
            .route_id
            .as_deref(),
        Some(routing::REVIEW_LUNA_MAX_ROUTE_ID)
    );
}

#[test]
fn route_select_cli_accepts_the_explicit_mimo_family() {
    let dir = TempDir::new().unwrap();
    let request = dir.path().join("request.json");
    fs::write(
        &request,
        json!({"work_class":"independent_review","reviewer":{
            "route_id": routing::REVIEW_MIMO_ROUTE_ID, "model":models::MIMO,"reasoning":"high"
        }})
        .to_string(),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_scalens"))
        .args(["route", "select", "--request"])
        .arg(&request)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let selection: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        selection["selection"]["route_id"],
        routing::REVIEW_MIMO_ROUTE_ID
    );
    assert_eq!(selection["selection"]["reasoning"], "high");
}

fn listing(documents: Value) -> String {
    documents.to_string()
}

fn code(error: OpenCodeError) -> &'static str {
    match error {
        OpenCodeError::Config { code, .. } => code,
        other => panic!("expected typed config refusal, got {other}"),
    }
}

#[test]
fn layered_config_requires_the_variant_and_model_level_openrouter_deny() {
    assert_eq!(
        code(
            check_effective_config("not JSON", "opencode-go", "mimo-v2.6-pro", "high", true)
                .unwrap_err()
        ),
        "opencode_config_unreadable"
    );
    let merged = listing(json!([
        {"type":"directory","path":"/home/.config/opencode"},
        {"type":"document","path":"first","info":{"providers":{
            "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[
                {"id":"low","settings":{"reasoningEffort":"low"}}
            ]}}},
            "openrouter":{"models":{"xiaomi/mimo-v2.6-pro":{
                "settings":{"provider":{"data_collection":"deny","other":"keep"}},
                "variants":[{"id":"high","settings":{"reasoning":{"effort":"high"}}}]
            }}}
        }}},
        {"type":"document","path":"second","info":{"providers":{
            "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[
                {"id":"high","settings":{"reasoningEffort":"high"}}
            ]}}},
            "openrouter":{"models":{"xiaomi/mimo-v2.6-pro":{
                "settings":{"provider":{"another":"value"}}
            }}}
        }}},
        {"type":"document","path":"third","info":{"providers":{
            "openrouter":{"apiKey":"secret-token"}
        }}}
    ]));
    check_effective_config(&merged, "opencode-go", "mimo-v2.6-pro", "high", true).unwrap();
    check_effective_config(&merged, "openrouter", "xiaomi/mimo-v2.6-pro", "high", false).unwrap();
    check_effective_config(&merged, "openrouter", "xiaomi/mimo-v2.6-pro", "", false).unwrap();
    let missing = listing(json!([{"type":"document","info":{"providers":{
        "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[
            {"id":"low","settings":{"reasoningEffort":"low"}}
        ]}}}
    }}}]));
    assert_eq!(
        code(
            check_effective_config(&missing, "opencode-go", "mimo-v2.6-pro", "high", true)
                .unwrap_err()
        ),
        "opencode_variant_undefined"
    );

    let variant_only = listing(json!([{"type":"document","info":{"providers":{
        "openrouter":{"models":{"xiaomi/mimo-v2.6-pro":{"variants":[
            {"id":"high","settings":{"provider":{"data_collection":"deny"}}}
        ]}}}
    }}}]));
    assert_eq!(
        code(
            check_effective_config(
                &variant_only,
                "openrouter",
                "xiaomi/mimo-v2.6-pro",
                "high",
                false
            )
            .unwrap_err()
        ),
        "openrouter_data_collection_not_denied"
    );

    let overridden = listing(json!([
        {"type":"document","info":{"providers":{"openrouter":{"models":{"xiaomi/mimo-v2.6-pro":{
            "settings":{"provider":{"data_collection":"deny"}},
            "variants":[{"id":"high","settings":{}}]
        }}}}}},
        {"type":"document","info":{"providers":{"openrouter":{"models":{"xiaomi/mimo-v2.6-pro":{
            "settings":{"provider":{"data_collection":"allow"}}
        }}}}}}
    ]));
    assert_eq!(
        code(
            check_effective_config(
                &overridden,
                "openrouter",
                "xiaomi/mimo-v2.6-pro",
                "high",
                false
            )
            .unwrap_err()
        ),
        "openrouter_data_collection_not_denied"
    );
}

fn fake_request(
    dir: &TempDir,
    config: &str,
    catalog: &str,
    standalone: bool,
) -> (NativeCli, RecoveryRequest) {
    let mut responses = opencode_responses(
        OpenCodeExtras {
            standalone,
            variant_flag: false,
            variant_suffix: true,
        },
        catalog,
    );
    responses.push((
        "debug --help".into(),
        "Commands:\n  config  Show effective config\n".into(),
    ));
    responses.push(("debug config".into(), config.into()));
    responses.push((
        format!(
            "run --session session-1 --format json --model opencode-go/{}#high --agent plan Review",
            models::latest(models::MIMO)
        ),
        String::new(),
    ));
    let fake = NativeCli::build(dir.path(), "opencode", "2.0.16", &responses);
    let db = dir.path().join("opencode.db");
    Connection::open(&db)
        .unwrap()
        .execute_batch(
            "CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT);",
        )
        .unwrap();
    let request = RecoveryRequest {
        opencode_binary: fake.path.clone(),
        database: db,
        session_id: "session-1".into(),
        prompt: "Review".into(),
        receipt: dir.path().join("receipt.json"),
        failure_receipt: None,
        timeout: Duration::from_secs(30),
        route: vec![
            ("family".into(), models::MIMO.into()),
            ("variant".into(), "high".into()),
            ("agent".into(), "plan".into()),
        ],
        harness_state: dir.path().join("harness-state"),
    };
    (fake, request)
}

#[test]
fn runner_checks_effective_config_before_spawning_the_pinned_mimo_variant() {
    let dir = TempDir::new().unwrap();
    let absent = listing(
        json!([{"type":"document","info":{"apiKey":"secret-token","providers":{
            "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[]}}}
        }}}]),
    );
    let (fake, mut request) = fake_request(
        &dir,
        &absent,
        &format!("opencode-go/{}\n", models::latest(models::MIMO)),
        false,
    );
    request.failure_receipt = Some(dir.path().join("failed.json"));
    let error = recover(&request).unwrap_err();
    assert!(!error.to_string().contains("secret-token"));
    assert_eq!(code(error), "opencode_variant_undefined");
    assert!(fake.received("debug config"));
    assert!(
        !fake
            .calls()
            .lines()
            .any(|line| line.starts_with("run --session "))
    );
    assert!(!request.receipt.exists());
    let failed: Value =
        serde_json::from_slice(&fs::read(request.failure_receipt.as_ref().unwrap()).unwrap())
            .unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error_code"], "opencode_variant_undefined");
    assert_eq!(failed["dispatch"]["worker_process_launched"], false);
    assert!(!failed.to_string().contains("secret-token"));

    let dir = TempDir::new().unwrap();
    let present = listing(json!([{"type":"document","info":{"providers":{
        "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[
            {"id":"high","settings":{"reasoningEffort":"high"}}
        ]}}}
    }}}]));
    let (fake, mut request) = fake_request(
        &dir,
        &present,
        &format!("opencode-go/{}\n", models::latest(models::MIMO)),
        false,
    );
    request.failure_receipt = Some(dir.path().join("failed.json"));
    let error = recover(&request).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected at least one new assistant message"),
        "{error}"
    );
    assert!(fake.received(&format!(
        "run --session session-1 --format json --model opencode-go/{}#high --agent plan Review",
        models::latest(models::MIMO)
    )));
    let failed: Value =
        serde_json::from_slice(&fs::read(request.failure_receipt.as_ref().unwrap()).unwrap())
            .unwrap();
    assert_eq!(failed["dispatch"]["worker_process_launched"], true);
    assert_eq!(failed["launch"]["count"], 1);
}

#[test]
fn busy_baseline_keeps_its_typed_refusal_and_exit_code_when_receipt_is_lost() {
    let dir = TempDir::new().unwrap();
    let present = listing(json!([{"type":"document","info":{"providers":{
        "opencode-go":{"models":{"mimo-v2.6-pro":{"variants":[
            {"id":"high","settings":{"reasoningEffort":"high"}}
        ]}}}
    }}}]));
    let (fake, mut request) = fake_request(
        &dir,
        &present,
        &format!("opencode-go/{}\n", models::latest(models::MIMO)),
        false,
    );
    request.failure_receipt = Some(std::path::PathBuf::new());
    let connection = Connection::open(&request.database).unwrap();
    connection.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let refusal = recover(&request).unwrap_err();
    assert_eq!(refusal.exit_code(), 2);
    assert!(refusal.to_string().contains("failure receipt lost"));
    match refusal {
        OpenCodeError::FailureReceiptLost { cause, .. } => {
            assert!(matches!(*cause, OpenCodeError::Busy(_)))
        }
        other => panic!("baseline refusal lost: {other}"),
    }
    assert!(
        !fake
            .calls()
            .lines()
            .any(|line| line.starts_with("run --session "))
    );
}

#[test]
fn an_empty_opencode_catalog_refuses_status_and_family_launch() {
    for catalog in [
        "",
        "  \n\t\n",
        "no models available\nother\n",
        "opencode-go model/name\n",
    ] {
        let dir = TempDir::new().unwrap();
        let (fake, request) = fake_request(&dir, "", catalog, true);
        let reason = observed_catalog(&manifest(), &fake.path, &request.harness_state).unwrap_err();
        assert!(
            reason.starts_with("opencode_catalog_empty: OpenCode 2.0.16"),
            "{reason}"
        );
        let refusal = recover(&request).unwrap_err();
        assert!(
            refusal
                .to_string()
                .starts_with("opencode_catalog_empty: OpenCode 2.0.16"),
            "{refusal}"
        );
        assert_eq!(
            fake.calls()
                .lines()
                .filter(|call| call.starts_with("models") && *call != "models --help")
                .collect::<Vec<_>>(),
            vec!["models"; if catalog.trim().is_empty() { 4 } else { 2 }]
        );
        assert!(
            !fake
                .calls()
                .lines()
                .any(|line| line.starts_with("run ") && line != "run --help")
        );
    }
}

#[test]
fn mimo_refuses_when_the_observed_binary_does_not_offer_debug_config() {
    let dir = TempDir::new().unwrap();
    let responses = opencode_responses(
        OpenCodeExtras {
            standalone: false,
            variant_flag: false,
            variant_suffix: true,
        },
        &format!("opencode-go/{}\n", models::latest(models::MIMO)),
    );
    let fake = NativeCli::build(dir.path(), "opencode", "2.0.16", &responses);
    let db = dir.path().join("opencode.db");
    fs::write(&db, b"").unwrap();
    let request = RecoveryRequest {
        opencode_binary: fake.path.clone(),
        database: db,
        session_id: "session-1".into(),
        prompt: "Review".into(),
        receipt: dir.path().join("receipt.json"),
        failure_receipt: None,
        timeout: Duration::from_secs(30),
        route: vec![
            ("family".into(), models::MIMO.into()),
            ("variant".into(), "high".into()),
            ("agent".into(), "plan".into()),
        ],
        harness_state: dir.path().join("harness-state"),
    };
    assert_eq!(
        code(recover(&request).unwrap_err()),
        "opencode_config_unreadable"
    );
    assert!(!fake.received("debug config"));
    assert!(
        !fake
            .calls()
            .lines()
            .any(|line| line.starts_with("run --session "))
    );
}

#[test]
fn built_in_flash_variant_does_not_inspect_effective_config() {
    let dir = TempDir::new().unwrap();
    let model = models::latest(models::DEEPSEEK_FLASH);
    let mut responses = opencode_responses(
        OpenCodeExtras {
            standalone: true,
            variant_flag: false,
            variant_suffix: true,
        },
        &format!("opencode-go/{model}\n"),
    );
    let run = format!(
        "run --standalone --session session-1 --format json --model opencode-go/{model}#max --agent plan Review"
    );
    responses.push((run.clone(), String::new()));
    let fake = NativeCli::build(dir.path(), "opencode", "2.0.16", &responses);
    let db = dir.path().join("opencode.db");
    Connection::open(&db)
        .unwrap()
        .execute_batch(
            "CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT);",
        )
        .unwrap();
    let request = RecoveryRequest {
        opencode_binary: fake.path.clone(),
        database: db,
        session_id: "session-1".into(),
        prompt: "Review".into(),
        receipt: dir.path().join("receipt.json"),
        failure_receipt: None,
        timeout: Duration::from_secs(30),
        route: vec![
            ("family".into(), models::DEEPSEEK_FLASH.into()),
            ("variant".into(), "max".into()),
            ("agent".into(), "plan".into()),
        ],
        harness_state: dir.path().join("harness-state"),
    };
    let error = recover(&request).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected at least one new assistant message"),
        "{error}"
    );
    assert!(!fake.received("debug config"));
    assert_eq!(
        fake.calls()
            .lines()
            .filter(|call| call.starts_with("models") && *call != "models --help")
            .collect::<Vec<_>>(),
        ["models"]
    );
    assert!(fake.received(&run));
}

use serde_json::{Value, json};
use session_command_center_preview::opus::redact::error_value;

#[test]
fn bridge_error_redacts_nested_detail_strings_only() {
    let mut error = json!({
        "code": "claude_request_failed",
        "message": "Bearer message-secret",
        "next_action": "Inspect token=unchanged",
        "details": {
            "retry_after": "2026-09-24T18:00:00Z",
            "nested": [{
                "inner": {"stderr": "api_key=abc and https://user:pass@host/path?token=xyz"},
                "number": 42,
                "boolean": true,
                "none": null
            }]
        }
    });
    error_value(&mut error);
    assert_eq!(error["code"], "claude_request_failed");
    assert_eq!(error["message"], "Bearer [REDACTED]");
    assert_eq!(error["next_action"], "Inspect token=unchanged");
    assert_eq!(error["details"]["retry_after"], "2026-09-24T18:00:00Z");
    assert_eq!(
        error["details"]["nested"][0]["inner"]["stderr"],
        "api_key=[REDACTED] and https://[REDACTED]@host/path?[REDACTED]"
    );
    assert_eq!(error["details"]["nested"][0]["number"], 42);
    assert_eq!(error["details"]["nested"][0]["boolean"], true);
    assert_eq!(error["details"]["nested"][0]["none"], Value::Null);
    assert_eq!(error["details"]["nested"][0].as_object().unwrap().len(), 4);

    let mut scalar = json!("Bearer still-raw");
    error_value(&mut scalar);
    assert_eq!(scalar, "Bearer still-raw");
}

#[test]
fn sensitive_detail_keys_redact_string_descendants_but_keep_scalar_diagnostics() {
    let mut error = json!({
        "code": "claude_request_failed",
        "message": "request failed",
        "next_action": "inspect status",
        "details": {
            "nested": {
                "list": [{
                    "cookie": "session=s3cr3tc00kie",
                    "api_token": [{"note": "hidden"}, 42, true, null],
                    "input_tokens": "812",
                    "token_usage": {"input_tokens": 812, "output_tokens": 44}
                }]
            }
        }
    });
    error_value(&mut error);
    let item = &error["details"]["nested"]["list"][0];
    assert_eq!(item["cookie"], "[REDACTED]");
    assert_eq!(item["api_token"][0]["note"], "[REDACTED]");
    assert_eq!(item["api_token"][1], 42);
    assert_eq!(item["api_token"][2], true);
    assert_eq!(item["api_token"][3], Value::Null);
    assert_eq!(item["input_tokens"], "812");
    assert_eq!(item["token_usage"]["input_tokens"], 812);
    assert_eq!(item["token_usage"]["output_tokens"], 44);
    assert_eq!(error["message"], "request failed");
    assert_eq!(error["code"], "claude_request_failed");
    assert_eq!(error["next_action"], "inspect status");
}

//! Errors exposed by the legacy subscription bridge.
//!
//! The TypeScript bridge deliberately gave callers two things for a known
//! failure: a stable machine-readable code and a human-readable next action.
//! This module keeps that contract provider-neutral so the future Rust MCP
//! transport can use the same response shape.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use serde_json::{Map, Value, json};

/// A bridge failure that is safe to return to an MCP caller.
#[derive(Clone, Debug, PartialEq)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
    pub next_action: String,
    pub details: Option<Map<String, Value>>,
}

impl BridgeError {
    /// Construct a stable, actionable bridge error.
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        next_action: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            next_action: next_action.into(),
            details: None,
        }
    }

    /// Attach structured diagnostic data without changing the public error
    /// code.  A map is used because the old bridge exposed JSON object
    /// details, not an arbitrary JSON scalar.
    pub fn with_details(mut self, details: Map<String, Value>) -> Self {
        self.details = Some(details);
        self
    }

    /// Convenience constructor for a known failure with JSON details.
    pub fn with_detail_values<I, K>(
        code: impl Into<String>,
        message: impl Into<String>,
        next_action: impl Into<String>,
        details: I,
    ) -> Self
    where
        I: IntoIterator<Item = (K, Value)>,
        K: Into<String>,
    {
        Self::new(code, message, next_action).with_details(
            details
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    }

    /// Convert an ordinary Rust error to the same fallback used by the
    /// TypeScript bridge for unexpected failures.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(
            "internal_error",
            message,
            "Inspect the local MCP server log and retry only after the underlying error is understood.",
        )
    }

    /// Render the error object without the outer `{ ok: false }` envelope.
    pub fn as_json(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".into(), Value::String(self.code.clone()));
        error.insert("message".into(), Value::String(self.message.clone()));
        error.insert(
            "next_action".into(),
            Value::String(self.next_action.clone()),
        );
        if let Some(details) = &self.details {
            error.insert("details".into(), Value::Object(details.clone()));
        }
        Value::Object(error)
    }
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl Error for BridgeError {}

/// Wrap a known or unexpected error in the stable MCP result shape.
///
/// `E: 'static` is intentional: it lets us preserve `BridgeError` fields when
/// the caller passes one, while still accepting `std::io::Error`, `anyhow`
/// errors, and errors from future Claude/OpenCode adapters.
pub fn actionable_error<E>(error: &E) -> Value
where
    E: Error + 'static,
{
    if let Some(bridge) = (error as &dyn Error).downcast_ref::<BridgeError>() {
        json!({ "ok": false, "error": bridge.as_json() })
    } else {
        json!({
            "ok": false,
            "error": {
                "code": "internal_error",
                "message": error.to_string(),
                "next_action": "Inspect the local MCP server log and retry only after the underlying error is understood."
            }
        })
    }
}

/// Return a bridge error's fields as a map for transports that build their
/// own response envelope.
pub fn actionable_error_map(error: &BridgeError) -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    result.insert("ok".into(), Value::Bool(false));
    result.insert("error".into(), error.as_json());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_error_matches_legacy_shape() {
        let error = BridgeError::with_detail_values(
            "quota",
            "quota is too high",
            "retry later",
            [("percent", Value::from(91))],
        );
        assert_eq!(
            actionable_error(&error),
            json!({
                "ok": false,
                "error": {
                    "code": "quota",
                    "message": "quota is too high",
                    "next_action": "retry later",
                    "details": {"percent": 91}
                }
            })
        );
    }

    #[test]
    fn unexpected_error_uses_internal_fallback() {
        let error = std::io::Error::other("disk is unavailable");
        assert_eq!(
            actionable_error(&error),
            json!({
                "ok": false,
                "error": {
                    "code": "internal_error",
                    "message": "disk is unavailable",
                    "next_action": "Inspect the local MCP server log and retry only after the underlying error is understood."
                }
            })
        );
    }
}

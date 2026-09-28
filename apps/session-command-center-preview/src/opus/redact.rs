//! Redact provider failure text before it enters a durable error.

use regex::{Captures, Regex};
use serde_json::Value;
use std::sync::LazyLock;

/// Upper bound, in chars, of one redacted provider text.
pub const MAX_PROVIDER_TEXT_CHARS: usize = 4096;
/// Marker that replaces every redacted secret.
pub const REDACTED: &str = "[REDACTED]";

static URL_USERINFO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z][A-Za-z0-9+.-]*://)[^/?#\s"'<>)]+@"#).expect("URL userinfo regex")
});
static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[A-Za-z][A-Za-z0-9+.-]*://[^\s"'<>)]*"#).expect("URL regex"));
static AUTH_SCHEME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(Bearer|Basic)([ \t]+)(?:"([^"\s]+)"|'([^'\s]+)'|([^\s,;"'<>)]+))"#)
        .expect("authorization scheme regex")
});
static KEY_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    let names = SENSITIVE_KEYS
        .iter()
        .map(|name| regex::escape(name).replace('_', "[_-]?"))
        .collect::<Vec<_>>()
        .join("|");
    Regex::new(&format!(
        r#"(?P<key>["']?[A-Za-z0-9_-]*(?i:{names})[A-Za-z0-9_-]*["']?)(?P<sep>\s*[:=]\s*)(?P<value>(?i:Bearer|Basic)[ \t]+["']?\[REDACTED\]["']?|\[REDACTED\]|"[^"]*"|'[^']*'|[^\s,;&"'}}\]]+)"#,
    ))
    .expect("key/value regex")
});
static BARE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:sk-ant-[A-Za-z0-9_-]{8,}|sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,})\b")
        .expect("provider key regex")
});

/// Key fragments whose value is a secret. `_` stands for an optional `_` or
/// `-`, so `api_key` also covers `api-key`, `apikey` and `apiKey`.
const SENSITIVE_KEYS: &[&str] = &[
    "api_key",
    "token",
    "secret",
    "password",
    "passwd",
    "authorization",
    "cookie",
    "credential",
    "session_key",
    "private_key",
];

/// Plural `tokens` keys that hold credentials rather than a usage count.
const CREDENTIAL_TOKEN_LISTS: &[&str] = &[
    "accesstokens",
    "refreshtokens",
    "authtokens",
    "apitokens",
    "sessiontokens",
    "bearertokens",
    "idtokens",
];

/// A key is sensitive when it names a secret. A plural `tokens` key is a usage
/// count (`max_tokens`, `input_tokens`) unless it names credentials, such as
/// `access_tokens`. `_` and `-` are ignored, so camelCase keys match too.
fn sensitive_key(key: &str) -> bool {
    let name = key
        .trim_matches(['"', '\''])
        .to_ascii_lowercase()
        .replace(['_', '-'], "");
    if name.contains("tokens")
        && !CREDENTIAL_TOKEN_LISTS
            .iter()
            .any(|list| name.contains(list))
    {
        return false;
    }
    SENSITIVE_KEYS
        .iter()
        .any(|part| name.contains(&part.replace('_', "")))
}

fn redact_pairs(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut search = 0;
    while let Some(captures) = KEY_VALUE.captures_at(text, search) {
        let whole = captures.get(0).expect("whole pair capture");
        let key = captures.name("key").expect("key capture").as_str();
        let value = captures.name("value").expect("value capture");
        if !sensitive_key(key) {
            // A plural token count can contain a sensitive pair as its value.
            search = value.start();
            continue;
        }
        result.push_str(&text[copied..whole.start()]);
        let content = value.as_str();
        let name = key.trim_matches(['"', '\'']).to_ascii_lowercase();
        if name.contains("authorization")
            && (content.to_ascii_lowercase().starts_with("bearer ")
                || content.to_ascii_lowercase().starts_with("basic "))
            && content.trim_end_matches(['"', '\'']).ends_with(REDACTED)
        {
            result.push_str(whole.as_str());
        } else {
            let replacement = if content.starts_with('"') && content.ends_with('"') {
                format!("\"{REDACTED}\"")
            } else if content.starts_with('\'') && content.ends_with('\'') {
                format!("'{REDACTED}'")
            } else {
                REDACTED.to_owned()
            };
            result.push_str(&format!("{key}{}{replacement}", &captures["sep"]));
        }
        copied = whole.end();
        search = copied;
    }
    result.push_str(&text[copied..]);
    result
}

/// Redact known credential forms on the whole input, then bound its length.
pub fn provider_text(text: &str) -> String {
    let text = URL_USERINFO.replace_all(text, |captures: &Captures<'_>| {
        format!("{}{}@", &captures[1], REDACTED)
    });
    let text = URL.replace_all(&text, |captures: &Captures<'_>| {
        let url = &captures[0];
        match url.find(['?', '#']) {
            Some(index) => format!("{}?{REDACTED}", &url[..index]),
            None => url.to_owned(),
        }
    });
    let text = AUTH_SCHEME.replace_all(&text, |captures: &Captures<'_>| {
        // A quoted credential keeps its quotes around the marker.
        let quote = if captures.get(3).is_some() {
            "\""
        } else if captures.get(4).is_some() {
            "'"
        } else {
            ""
        };
        format!("{}{}{quote}{REDACTED}{quote}", &captures[1], &captures[2])
    });
    let text = redact_pairs(&text);
    let text = BARE_KEY.replace_all(&text, REDACTED);
    let text = text
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>();
    let mut chars = text.chars();
    let mut bounded = chars
        .by_ref()
        .take(MAX_PROVIDER_TEXT_CHARS)
        .collect::<String>();
    if chars.next().is_some() {
        bounded.pop();
        bounded.push('…');
    }
    bounded
}

/// Redact the human-readable leaves of a bridge error JSON object in place.
pub fn error_value(error: &mut Value) {
    let Value::Object(fields) = error else {
        return;
    };
    if let Some(Value::String(message)) = fields.get_mut("message") {
        *message = provider_text(message);
    }
    if let Some(details) = fields.get_mut("details") {
        redact_details(details, false);
    }
}

fn redact_details(value: &mut Value, under_sensitive_key: bool) {
    match value {
        Value::String(text) => {
            *text = if under_sensitive_key {
                REDACTED.to_owned()
            } else {
                provider_text(text)
            };
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| redact_details(item, under_sensitive_key)),
        Value::Object(fields) => {
            for (key, item) in fields {
                redact_details(item, under_sensitive_key || sensitive_key(key));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_userinfo_and_query_are_redacted_in_order() {
        assert_eq!(
            provider_text("git+ssh://user:pass@host/repo?token=hidden#part"),
            "git+ssh://[REDACTED]@host/repo?[REDACTED]"
        );
        assert_eq!(
            provider_text("custom://token@host/path#secret"),
            "custom://[REDACTED]@host/path?[REDACTED]"
        );
        assert_eq!(
            provider_text("https://user:p@ss@host/path"),
            "https://[REDACTED]@host/path"
        );
        assert_eq!(
            provider_text("url=https://host/path?private=yes) next"),
            "url=https://host/path?[REDACTED]) next"
        );
    }

    #[test]
    fn authorization_schemes_preserve_case_without_leaking_tokens() {
        assert_eq!(
            provider_text("Authorization: bEaReR abc.def\nproxy: BASIC Zm9vOmJhcg=="),
            "Authorization: bEaReR [REDACTED]\nproxy: BASIC [REDACTED]"
        );
        assert_eq!(
            provider_text("authorization: Bearer [REDACTED]"),
            "authorization: Bearer [REDACTED]"
        );
        // A quoted credential is redacted, not just its scheme (DS Flash review).
        assert_eq!(
            provider_text("Authorization: Bearer \"eyJhbGciOiJIUzI1NiJ9.e30.Zm9v\""),
            "Authorization: Bearer \"[REDACTED]\""
        );
        assert_eq!(
            provider_text("{\"Authorization\": \"Bearer eyJhbGciOiJIUzI1NiJ9.e30.Zm9v\"}"),
            "{\"Authorization\": \"[REDACTED]\"}"
        );
    }

    #[test]
    fn sensitive_pairs_keep_keys_separators_and_quotes() {
        let cases = [
            ("api_key=abc", "api_key=[REDACTED]"),
            ("API-KEY: abc", "API-KEY: [REDACTED]"),
            ("someApiKey=abc", "someApiKey=[REDACTED]"),
            ("access_token=abc&next=1", "access_token=[REDACTED]&next=1"),
            (
                "client_secret: abc, code=1",
                "client_secret: [REDACTED], code=1",
            ),
            ("password: abc; retry", "password: [REDACTED]; retry"),
            ("passwd=abc", "passwd=[REDACTED]"),
            ("cookie: abc", "cookie: [REDACTED]"),
            ("credential=abc", "credential=[REDACTED]"),
            ("session_key=abc", "session_key=[REDACTED]"),
            ("private_key=abc", "private_key=[REDACTED]"),
            ("\"token\": \"abc def\"", "\"token\": \"[REDACTED]\""),
            ("'Secret': 'abc def'", "'Secret': '[REDACTED]'"),
            ("privateKey=abc", "privateKey=[REDACTED]"),
            ("sessionKey: abc", "sessionKey: [REDACTED]"),
            (
                "access_tokens=eyJhbGciOiJIUzI1NiJ9.payload.signature",
                "access_tokens=[REDACTED]",
            ),
            ("refreshTokens: abc", "refreshTokens: [REDACTED]"),
            // An unquoted value stops before a JSON closing bracket.
            ("{\"api_key\": null}", "{\"api_key\": [REDACTED]}"),
            ("[token=abc]", "[token=[REDACTED]]"),
        ];
        for (input, expected) in cases {
            assert_eq!(provider_text(input), expected, "{input}");
        }
    }

    #[test]
    fn ordinary_pairs_do_not_swallow_adjacent_secrets() {
        assert_eq!(
            provider_text("X-Forwarded: token=t0k3nt0k3n"),
            "X-Forwarded: token=[REDACTED]"
        );
        assert_eq!(
            provider_text("env:GITHUB_TOKEN=abc123abc123"),
            "env:GITHUB_TOKEN=[REDACTED]"
        );
        assert_eq!(
            provider_text("max_tokens: api_token=hidden"),
            "max_tokens: api_token=[REDACTED]"
        );
    }

    #[test]
    fn plural_token_counts_remain_diagnostics() {
        for text in [
            "max_tokens: 64001 > 64000, which is the maximum allowed",
            "{\"input_tokens\":812,\"output_tokens\":44}",
        ] {
            assert_eq!(provider_text(text), text);
        }
        assert_eq!(
            provider_text("token_usage=secret"),
            "token_usage=[REDACTED]"
        );
        assert_eq!(provider_text("api_token=secret"), "api_token=[REDACTED]");
    }

    #[test]
    fn bare_provider_keys_are_redacted() {
        assert_eq!(
            provider_text(
                "sk-ant-abcdefgh_12345678 sk-abcdefghijklmnop ghp_12345678901234567890 gho_12345678901234567890"
            ),
            "[REDACTED] [REDACTED] [REDACTED] [REDACTED]"
        );
    }

    #[test]
    fn controls_are_removed_and_safe_diagnostics_survive() {
        assert_eq!(provider_text("a\r\0b\n\tc"), "ab\n\tc");
        let survivors = [
            "/tmp/scalens/output.raw",
            "2026-09-24T18:00:00Z",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "550e8400-e29b-41d4-a716-446655440000",
            "exit code 42",
            "https://api.anthropic.com/v1/messages",
            "claude_timeout",
            "max tokens exceeded",
            "token budget",
        ];
        for input in survivors {
            assert_eq!(provider_text(input), input, "{input}");
        }
    }

    #[test]
    fn redacts_before_bounding_multibyte_text_and_is_idempotent() {
        let multibyte = "界".repeat(MAX_PROVIDER_TEXT_CHARS + 20);
        let bounded = provider_text(&multibyte);
        assert_eq!(bounded.chars().count(), MAX_PROVIDER_TEXT_CHARS);
        assert!(bounded.ends_with('…'));
        assert_eq!(provider_text(&bounded), bounded);

        let straddling = format!("{} sk-ant-abcdefghijklmnop", "x".repeat(4090));
        let bounded = provider_text(&straddling);
        assert_eq!(bounded.chars().count(), MAX_PROVIDER_TEXT_CHARS);
        assert!(!bounded.contains("abcdefgh"));
        assert_eq!(provider_text(&bounded), bounded);

        for sample in [
            "Authorization: Bearer abc",
            "token=abc",
            "https://user:pass@host/path?token=abc",
            "sk-ant-abcdefgh_12345678",
        ] {
            let once = provider_text(sample);
            assert_eq!(provider_text(&once), once, "{sample}");
        }
    }
}

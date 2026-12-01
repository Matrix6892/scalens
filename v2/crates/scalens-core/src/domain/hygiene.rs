use super::brief::Diagnostic;

#[derive(Default)]
pub struct HygieneConfig {
    pub strict_public: bool,
    pub allow_network_ip: bool,
    pub extra_terms: Vec<String>,
}

const SENDER_DUMP_MARKERS: &[&str] = &[
    "earlier the user",
    "the user previously",
    "user just asked",
    "in our previous chat",
    "as i mentioned earlier",
    "in the last wave we tried",
    "earlier we discussed",
    "as discussed earlier",
    "user said",
    "my thinking is",
    "ранее пользователь",
    "пользователь сказал",
    "пользователь попросил",
    "в прошлой волне мы пробовали",
    "как мы обсуждали ранее",
    "в предыдущем чате",
    "я сначала подумал",
    "выше пользователь",
];

const PERSONAL_DEVICES: &[&str] = &[
    "macbook air",
    "macbook pro",
    "my macbook",
    "my laptop",
    "мой ноутбук",
    "мой макбук",
    "макбук",
];

const HOME_PLACEHOLDERS: &[&str] = &[
    "fixture", "user", "runner", "ubuntu", "agent", "root", "example", "test", "owner",
    "operator", "<user>", "<name>", "<you>",
];

const EMAIL_PLACEHOLDERS: &[&str] = &[
    "example.com",
    "example.org",
    "example.net",
    "localhost",
    "users.noreply.github.com",
];

fn has_personal_home(text: &str) -> bool {
    for prefix in ["/users/", "/home/", "c:\\users\\"] {
        let mut rest = text;
        while let Some((_, after)) = rest.split_once(prefix) {
            let seg = after
                .split(['/', '\\', ' ', '`', '"', '\'', ')', ',', ';'])
                .next()
                .unwrap_or("");
            if !seg.is_empty() && !HOME_PLACEHOLDERS.contains(&seg) {
                return true;
            }
            rest = after;
        }
    }
    false
}

fn has_host_path(text: &str) -> bool {
    ["/users/", "/home/", "/srv/", "/mnt/", "c:\\users\\"]
        .iter()
        .any(|p| text.contains(p))
}

fn is_external_ipv4(tok: &str) -> bool {
    if tok.starts_with('v') {
        return false;
    }
    let parts: Vec<&str> = tok.split('.').collect();
    let [p0, p1, p2, p3] = parts.as_slice() else {
        return false;
    };
    if [p0, p1, p2, p3].iter().any(|p| p.is_empty() || p.len() > 3) {
        return false;
    }
    let (Ok(a), Ok(b), Ok(c), Ok(d)) = (
        p0.parse::<u8>(),
        p1.parse::<u8>(),
        p2.parse::<u8>(),
        p3.parse::<u8>(),
    ) else {
        return false;
    };
    let safe = a == 127
        || (a == 0 && b == 0 && c == 0 && d == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113);
    !safe
}

fn has_external_ipv4(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .map(|s| s.trim_matches('.'))
        .any(is_external_ipv4)
}

fn has_uid(words: &[&str]) -> bool {
    for (i, raw) in words.iter().enumerate() {
        let w = raw.trim_matches(['`', '"', '\'', '(', ')', ',', ';']);
        let (label, tail) = match w.split_once([':', '=']) {
            Some((k, v)) if !v.is_empty() => (k, Some(v)),
            Some((k, _)) => (k, words.get(i + 1).copied()),
            None => (w, words.get(i + 1).copied()),
        };
        if !matches!(label, "uid" | "okx_uid" | "binance_uid" | "account_id" | "chat_id") {
            continue;
        }
        if let Some(val) = tail {
            let digits = val.trim_matches(['`', '"', '\'', '(', ')', ',', ';', '-', '=']);
            if digits.len() >= 5 && digits.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

fn has_email(words: &[&str]) -> bool {
    words.iter().any(|raw| {
        let w = raw.trim_matches(['`', '"', '\'', '(', ')', '<', '>', ',', ';']);
        let Some((local, domain)) = w.split_once('@') else {
            return false;
        };
        if local.is_empty()
            || local == "git"
            || local.contains('/')
            || !domain.contains('.')
            || domain.contains('/')
            || domain.contains(':')
        {
            return false;
        }
        !EMAIL_PLACEHOLDERS.iter().any(|p| domain == *p || domain.ends_with(&format!(".{p}")))
    })
}

fn matched_extra_terms(text: &str, terms: &[String]) -> Vec<String> {
    if terms.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let mut hits = Vec::new();
    for raw in terms {
        let term = raw.trim().to_lowercase();
        if term.len() < 3 {
            continue;
        }
        let found = if term.contains(|c: char| !c.is_alphanumeric()) {
            text.contains(&term)
        } else {
            tokens.iter().any(|tok| *tok == term)
        };
        if found && !hits.contains(&term) {
            hits.push(term);
        }
    }
    hits
}

pub fn check(
    kind: &str,
    file: &str,
    body: &str,
    cfg: &HygieneConfig,
    out: &mut Vec<Diagnostic>,
) {
    let text = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let strict = cfg.strict_public || matches!(kind, "fast-fleet" | "public-only");
    let allow_ip = !strict && (cfg.allow_network_ip || text.contains("network-ip-required"));
    let mut pii = Vec::new();
    let extra = matched_extra_terms(&text, &cfg.extra_terms);
    if !extra.is_empty() {
        pii.push(format!("custom privacy terms {extra:?}"));
    }
    if strict && has_host_path(&text) {
        pii.push("host/home absolute path in public/fast-fleet brief (use repo-relative paths)".into());
    } else if !strict && has_personal_home(&text) {
        pii.push("personal OS home path (/Users/<name> or /home/<name>)".into());
    }
    if PERSONAL_DEVICES.iter().any(|d| text.contains(d)) {
        pii.push("personal device name".into());
    }
    if has_uid(&words) {
        pii.push("account/exchange UID".into());
    }
    if has_email(&words) {
        pii.push("email address".into());
    }
    if !allow_ip && has_external_ipv4(&text) {
        pii.push("external IPv4 address".into());
    }
    if !pii.is_empty() {
        out.push(Diagnostic {
            file: file.into(),
            rule: "pragmatic-pii-hygiene",
            message: format!(
                "Remove unnecessary PII/host identifiers ({}); keep domain tickers, test sizes, and repo-relative paths.",
                pii.join(", ")
            ),
        });
    }
    check_receiver_first((kind, file, body, &text), words.len(), strict, out);
}

fn check_receiver_first(
    (kind, file, body, text): (&str, &str, &str, &str),
    word_count: usize,
    strict: bool,
    out: &mut Vec<Diagnostic>,
) {
    let dumps: Vec<&str> = SENDER_DUMP_MARKERS
        .iter()
        .copied()
        .filter(|m| text.contains(m))
        .collect();
    let has_heading = body.lines().any(|l| l.trim_start().starts_with('#'));
    let bloated = if strict {
        word_count > 1000
    } else {
        matches!(kind, "t3-delegate" | "t3-review" | "ambition-wave")
            && (word_count > 2500 || (word_count > 1200 && !has_heading))
    };
    if !dumps.is_empty() || bloated {
        let mut reasons = Vec::new();
        if !dumps.is_empty() {
            reasons.push(format!("sender chat-replay phrases {dumps:?}"));
        }
        if bloated {
            reasons.push(format!(
                "bloated prompt ({word_count} words; pass bulky logs/specs via file paths or broxy)"
            ));
        }
        out.push(Diagnostic {
            file: file.into(),
            rule: "receiver-first-hygiene",
            message: format!(
                "Write from the receiver's perspective with minimum-necessary signal: {}.",
                reasons.join("; ")
            ),
        });
    }
}

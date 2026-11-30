use super::rules::{is_path_sep, Hit};
use super::{items::matching_close, lexer::Token, report::Principle};

const IO_STD_MODULES: &[&str] = &["fs", "net", "env", "process", "io", "thread"];
const IO_CRATES: &[&str] = &[
    "tokio",
    "async_std",
    "smol",
    "reqwest",
    "hyper",
    "ureq",
    "sqlx",
    "rusqlite",
    "diesel",
    "redis",
    "mongodb",
    "rand",
    "fastrand",
    "getrandom",
    "tempfile",
];
const CLOCKS: &[&str] = &["SystemTime", "Instant", "Utc", "Local", "OffsetDateTime"];
const PRINT_MACROS: &[&str] = &["println", "eprintln", "print", "eprint", "dbg"];

// ---------- P6: ввод-вывод и недетерминизм в чистом коде ----------

pub(super) fn pure_io(tokens: &[Token]) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some(name) = token.ident() else {
            continue;
        };
        for effect in effects_at(tokens, index, name) {
            hits.push(Hit {
                line: token.line,
                rule: "pure-io",
                principle: Principle::P6,
                hint: format!("`{effect}` в чистом коде → получи данные аргументом, эффект исполни в вызывающем коде"),
            });
        }
    }
    hits
}

/// Эффекты, на которые указывает идентификатор `name` на позиции `at`.
fn effects_at(tokens: &[Token], at: usize, name: &str) -> Vec<String> {
    let next_ident = |offset: usize| tokens.get(at + offset).and_then(Token::ident);
    let followed_by_path = is_path_sep(tokens, at + 1);
    let is_path_root = at == 0 || !tokens.get(at - 1).is_some_and(|t| t.is_punct(':') || t.is_punct('.'));

    if name == "std" && followed_by_path {
        return std_effects(tokens, at + 3);
    }
    if IO_CRATES.contains(&name) && followed_by_path && is_path_root {
        return vec![name.to_string()];
    }
    if CLOCKS.contains(&name) && followed_by_path && next_ident(3).is_some_and(|m| m.starts_with("now")) {
        return vec![format!("{name}::now")];
    }
    if name == "Uuid" && followed_by_path {
        if let Some(method) = next_ident(3).filter(|m| matches!(*m, "new_v4" | "now_v7")) {
            return vec![format!("Uuid::{method}")];
        }
    }
    if PRINT_MACROS.contains(&name) && tokens.get(at + 1).is_some_and(|t| t.is_punct('!')) {
        return vec![format!("{name}!")];
    }
    Vec::new()
}

/// `at` — позиция после `std::`: либо имя модуля, либо группа `{fs, env}`.
fn std_effects(tokens: &[Token], at: usize) -> Vec<String> {
    let Some(first) = tokens.get(at) else {
        return Vec::new();
    };
    if let Some(module) = first.ident() {
        let is_io = IO_STD_MODULES.contains(&module);
        return if is_io {
            vec![format!("std::{module}")]
        } else {
            Vec::new()
        };
    }
    if !first.is_punct('{') {
        return Vec::new();
    }
    let close = matching_close(tokens, at);
    let group = tokens.get(at..close).unwrap_or(&[]);
    // Имя модуля в группе стоит сразу после `{` или запятой.
    group
        .windows(2)
        .filter(|pair| pair.first().is_some_and(|t| t.is_punct('{') || t.is_punct(',')))
        .filter_map(|pair| pair.get(1).and_then(Token::ident))
        .filter(|module| IO_STD_MODULES.contains(module))
        .map(|module| format!("std::{module}"))
        .collect()
}

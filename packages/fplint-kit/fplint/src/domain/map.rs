//! Компактная карта типов и сигнатур файла без тел функций и тестов.
//! Позволяет агенту увидеть контракты модуля, не загружая реализации в контекст.

use super::items::{matching_close, without_test_code};
use super::lexer::{lex, Token};

/// Извлекает карту определений (`struct`, `enum`, `trait`, `type`, `impl`, `fn`) для одного файла.
pub fn extract(path: &str, src: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let tokens = without_test_code(lex(src));
    let entries = collect_entries(&tokens, &lines);
    if entries.is_empty() {
        return String::new();
    }
    let mut out = Vec::with_capacity(entries.len() + 1);
    out.push(format!("=== {path} ({} строк) ===", lines.len()));
    out.extend(entries);
    out.join("\n")
}

fn collect_entries(tokens: &[Token], lines: &[&str]) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        let Some(keyword) = token.ident() else {
            at += 1;
            continue;
        };
        if let Some((entry, next_at)) = parse_item(tokens, lines, at, keyword) {
            entries.push(entry);
            at = next_at;
        } else {
            at += 1;
        }
    }
    entries
}

fn parse_item(tokens: &[Token], lines: &[&str], at: usize, keyword: &str) -> Option<(String, usize)> {
    let is_named = matches!(keyword, "struct" | "enum" | "trait" | "type" | "fn");
    let is_impl = keyword == "impl" && is_impl_block_start(tokens, at);
    if is_named && tokens.get(at + 1).and_then(Token::ident).is_none() {
        return None;
    }
    if !(is_named || is_impl) {
        return None;
    }

    let start_line = tokens.get(at)?.line;
    let end_pos = find_header_end(tokens, at + 1)?;
    let end_token = tokens.get(end_pos)?;
    let is_block = end_token.is_punct('{');
    let signature = format_signature(lines, start_line, end_token.line, is_block);
    let entry = format!("  {start_line}: {signature}");

    let skip_body = is_block && matches!(keyword, "fn" | "struct" | "enum");
    let next_at = if skip_body {
        matching_close(tokens, end_pos) + 1
    } else {
        end_pos + 1
    };
    Some((entry, next_at))
}

/// Отличает блок `impl Foo` от типа `impl Trait` в параметрах или алиасах.
fn is_impl_block_start(tokens: &[Token], at: usize) -> bool {
    if at == 0 {
        return true;
    }
    let prev = tokens.get(at - 1);
    !prev.is_some_and(|t| matches!(t.punct(), Some(':' | '(' | ',' | '<' | '+' | '>' | '=')))
}

/// Ищет `{` или `;`, завершающий заголовок объявления, пропуская вложенные `(...)` и `<...>`.
fn find_header_end(tokens: &[Token], from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('{' | ';') => return Some(at),
            Some('(' | '[' | '<') => at = matching_close(tokens, at) + 1,
            Some(_) | None => at += 1,
        }
    }
    None
}

fn format_signature(lines: &[&str], start_line: usize, end_line: usize, is_block: bool) -> String {
    let from = start_line.saturating_sub(1);
    let to = end_line.min(lines.len());
    let joined: Vec<&str> = lines.get(from..to).unwrap_or(&[]).iter().map(|l| l.trim()).collect();
    let merged = joined.join(" ");
    let compact = collapse_spaces(&merged);
    if is_block {
        let head = compact.split('{').next().unwrap_or(&compact).trim_end();
        format!("{head} {{ … }}")
    } else {
        compact
    }
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_types_and_signatures_without_bodies_or_tests() {
        let src = "\
pub struct Order {
    id: u64,
}

impl Order {
    pub fn total(
        &self,
        tax: u64,
    ) -> u64 {
        let hidden = 42;
        self.id + tax + hidden
    }
}

#[cfg(test)]
mod tests {
    fn helper() {}
}
";
        let rendered = extract("src/domain/order.rs", src);
        assert!(rendered.contains("=== src/domain/order.rs (18 строк) ==="));
        assert!(rendered.contains("1: pub struct Order { … }"));
        assert!(rendered.contains("5: impl Order { … }"));
        assert!(
            rendered.contains("6: pub fn total( &self, tax: u64, ) -> u64 { … }")
                || rendered.contains("6: pub fn total(&self, tax: u64,) -> u64 { … }")
        );
        assert!(!rendered.contains("hidden"));
        assert!(!rendered.contains("helper"));
    }

    #[test]
    fn skips_fn_pointer_types_and_keeps_trait_methods() {
        let src = "\
pub type Hook = fn(u8) -> u8;
pub trait Store {
    fn load(&self, id: u64) -> Option<String>;
}
";
        let rendered = extract("src/store.rs", src);
        assert!(rendered.contains("1: pub type Hook = fn(u8) -> u8;"));
        assert!(rendered.contains("2: pub trait Store { … }"));
        assert!(rendered.contains("3: fn load(&self, id: u64) -> Option<String>;"));
    }
}

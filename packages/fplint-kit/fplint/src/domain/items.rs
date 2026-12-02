use super::lexer::Token;

/// Индекс скобки, закрывающей ту, что стоит на позиции `open`. Для `<` стрелки `->` и `=>` не считаются.
pub(crate) fn matching_close(tokens: &[Token], open: usize) -> usize {
    let (opening, closing) = match tokens.get(open).and_then(Token::punct) {
        Some('(') => ('(', ')'),
        Some('[') => ('[', ']'),
        Some('{') => ('{', '}'),
        Some('<') => ('<', '>'),
        Some(_) | None => return open,
    };
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        let prev = if index > 0 { tokens.get(index - 1) } else { None };
        let is_arrow = closing == '>' && prev.is_some_and(|t| t.is_punct('-') || t.is_punct('='));
        if token.is_punct(opening) {
            depth += 1;
        } else if token.is_punct(closing) && !is_arrow {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return index;
            }
        }
    }
    tokens.len().saturating_sub(1)
}

/// Длина атрибута `#[cfg(test)]`, `#[test]`, `#[tokio::test]`, `#[async_std::test]` или `#[rstest]`.
fn test_attr_len(tokens: &[Token], at: usize) -> Option<usize> {
    let punct = |offset: usize, ch: char| tokens.get(at + offset).is_some_and(|t| t.is_punct(ch));
    let ident = |offset: usize, name: &str| tokens.get(at + offset).is_some_and(|t| t.is_ident(name));
    if !(punct(0, '#') && punct(1, '[')) {
        return None;
    }
    let close = matching_close(tokens, at + 1);
    let inner = tokens.get(at + 2..close)?;
    let is_plain_test = (ident(2, "test") || ident(2, "rstest")) && punct(3, ']');
    let is_cfg_test = ident(2, "cfg") && punct(3, '(') && requires_test(inner.get(2..inner.len().saturating_sub(1))?);
    let known = ["tokio", "async_std", "actix_rt", "sqlx"]
        .iter()
        .any(|name| ident(2, name));
    let is_scoped_test = known
        && punct(3, ':')
        && punct(4, ':')
        && ident(5, "test")
        && (punct(6, ']') || punct(6, '(') && matching_close(tokens, at + 6) + 1 == close);
    if is_plain_test || is_cfg_test || is_scoped_test {
        Some(close - at + 1)
    } else {
        None
    }
}

/// Only a mandatory positive test predicate makes an item test-only.
fn requires_test(expr: &[Token]) -> bool {
    if let [flag] = expr {
        return flag.is_ident("test");
    }
    let is_all = expr.first().is_some_and(|t| t.is_ident("all"));
    let is_any = expr.first().is_some_and(|t| t.is_ident("any"));
    if !(is_all || is_any) || !expr.get(1).is_some_and(|t| t.is_punct('(')) {
        return false;
    }
    let end = matching_close(expr, 1);
    let mut at = 2;
    let mut start = at;
    let mut count = 0usize;
    let mut matched = 0usize;
    while at <= end {
        if at == end || expr.get(at).is_some_and(|t| t.is_punct(',')) {
            if start < at {
                count += 1;
                if expr.get(start..at).is_some_and(requires_test) {
                    matched += 1;
                }
            }
            start = at + 1;
        } else if expr.get(at).is_some_and(|t| t.is_punct('(')) {
            at = matching_close(expr, at);
        }
        at += 1;
    }
    if is_all {
        matched > 0
    } else {
        count > 0 && matched == count
    }
}

/// Убирает элементы под `#[cfg(test)]` и тестовыми атрибутами: к тестам правила не применяются.
pub(crate) fn without_test_code(tokens: Vec<Token>) -> Vec<Token> {
    let mut kept: Vec<Token> = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let start = at;
        let mut is_test = false;
        while let Some(close) = attribute_close(&tokens, at) {
            is_test |= test_attr_len(&tokens, at).is_some();
            at = close + 1;
        }
        if is_test {
            at = item_end(&tokens, at);
        } else {
            at = at.max(start + 1);
            if let Some(kept_tokens) = tokens.get(start..at) {
                kept.extend_from_slice(kept_tokens);
            }
        }
    }
    kept
}

pub(super) fn attribute_close(tokens: &[Token], at: usize) -> Option<usize> {
    let opens = tokens.get(at)?.is_punct('#') && tokens.get(at + 1)?.is_punct('[');
    opens.then(|| matching_close(tokens, at + 1))
}

/// Позиция после элемента, начинающегося на `from`: для объявлений верхнего уровня —
/// после `{…}` или `;`, для полей/вариантов — после `,`/`;` или перед закрывающей скобкой.
fn item_end(tokens: &[Token], from: usize) -> usize {
    let head = skip_attrs_and_vis(tokens, from);
    let looks_like_member = tokens
        .get(head + 1)
        .is_some_and(|t| matches!(t.punct(), Some(':' | ',' | '}' | '(')));
    if is_item_keyword(tokens.get(head)) && !looks_like_member {
        return top_item_end(tokens, head);
    }
    member_end(tokens, head)
}

pub(super) fn skip_attrs_and_vis(tokens: &[Token], mut at: usize) -> usize {
    loop {
        if let Some(close) = attribute_close(tokens, at) {
            at = close + 1;
            continue;
        }
        if tokens.get(at).is_some_and(|t| t.is_ident("pub")) {
            at += 1;
            if tokens.get(at).is_some_and(|t| t.is_punct('(')) {
                at = matching_close(tokens, at) + 1;
            }
            continue;
        }
        return at;
    }
}

fn is_item_keyword(token: Option<&Token>) -> bool {
    const KEYWORDS: &[&str] = &[
        "fn", "struct", "enum", "trait", "impl", "mod", "type", "const", "static", "use",
        "extern", "macro_rules", "async", "unsafe",
    ];
    token.and_then(Token::ident).is_some_and(|word| KEYWORDS.contains(&word))
}

fn top_item_end(tokens: &[Token], mut at: usize) -> usize {
    let semicolon_item = tokens.get(at).and_then(Token::ident).is_some_and(|word| {
        matches!(word, "type" | "static" | "use")
            || word == "const" && !tokens.get(at + 1).is_some_and(|next| next.is_ident("fn"))
    });
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('(' | '[') => at = matching_close(tokens, at),
            Some('{') if semicolon_item => at = matching_close(tokens, at),
            Some('{') => return matching_close(tokens, at) + 1,
            Some(';') => return at + 1,
            _ => {}
        }
        at += 1;
    }
    tokens.len()
}

fn member_end(tokens: &[Token], mut at: usize) -> usize {
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('(' | '[' | '{') => at = matching_close(tokens, at),
            Some(',' | ';') => return at + 1,
            Some(')' | ']' | '}') => return at,
            _ => {}
        }
        at += 1;
    }
    tokens.len()
}

/// Имена внешних модулей, объявленных как `#[cfg(test)] mod name;`.
pub fn external_test_modules(tokens: &[Token]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let Some(attr_len) = test_attr_len(tokens, at) else {
            at += 1;
            continue;
        };
        let head = skip_attrs_and_vis(tokens, at + attr_len);
        let is_ext_mod = tokens.get(head).is_some_and(|t| t.is_ident("mod"))
            && tokens.get(head + 2).is_some_and(|t| t.is_punct(';'));
        if is_ext_mod {
            if let Some(name) = tokens.get(head + 1).and_then(Token::ident) {
                found.push(name.to_owned());
            }
        }
        at = item_end(tokens, at + attr_len);
    }
    found
}

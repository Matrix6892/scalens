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
    if !expr.first().is_some_and(|t| t.is_ident("all")) || !expr.get(1).is_some_and(|t| t.is_punct('(')) {
        return false;
    }
    let end = matching_close(expr, 1);
    let mut at = 2;
    let mut start = at;
    while at <= end {
        if at == end || expr.get(at).is_some_and(|t| t.is_punct(',')) {
            if expr.get(start..at).is_some_and(requires_test) {
                return true;
            }
            start = at + 1;
        } else if expr.get(at).is_some_and(|t| t.is_punct('(')) {
            at = matching_close(expr, at);
        }
        at += 1;
    }
    false
}

/// Убирает элементы под `#[cfg(test)]` и тестовыми атрибутами: к тестам правила не применяются.
pub(crate) fn without_test_code(tokens: Vec<Token>) -> Vec<Token> {
    let mut kept: Vec<Token> = Vec::new();
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        match test_attr_len(&tokens, at) {
            Some(attr_len) => at = item_end(&tokens, at + attr_len),
            None => {
                kept.push(token.clone());
                at += 1;
            }
        }
    }
    kept
}

/// Позиция после элемента, начинающегося на `from`: после его блока `{…}` либо после `;`.
fn item_end(tokens: &[Token], from: usize) -> usize {
    let mut at = from;
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('(' | '[') => at = matching_close(tokens, at),
            Some('{') => return matching_close(tokens, at) + 1,
            Some(';') => return at + 1,
            _ => {}
        }
        at += 1;
    }
    tokens.len()
}

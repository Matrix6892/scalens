use super::{
    items::matching_close,
    lexer::Token,
    syntax::{ident, punct},
};
use std::{collections::BTreeMap, ops::Range};

pub(super) type Parameters = BTreeMap<String, Vec<Range<usize>>>;

pub(super) fn parameters(tokens: &[Token]) -> Parameters {
    let mut parameters = Parameters::new();
    for (at, token) in tokens.iter().enumerate() {
        let open = match token.ident() {
            Some("impl") => at + 1,
            Some("fn" | "struct" | "enum" | "trait" | "type")
                if ident(tokens, at + 1).is_some() =>
            {
                at + 2
            }
            _ => continue,
        };
        if !punct(tokens, open, '<') {
            continue;
        }
        let Some(close) = generic_close(tokens, open) else {
            continue;
        };
        let end = item_end(tokens, close + 1, token.is_ident("type"));
        let mut first = open + 1;
        while first < close {
            let mut name_at = first;
            while let Some(attribute) = super::items::attribute_close(tokens, name_at) {
                name_at = attribute + 1;
            }
            if let Some(name) = ident(tokens, name_at).filter(|name| *name != "const") {
                parameters
                    .entry(name.to_owned())
                    .or_default()
                    .push(open..end);
            }
            first = next_parameter(tokens, first, close);
        }
    }
    parameters
}

fn next_parameter(tokens: &[Token], mut at: usize, close: usize) -> usize {
    while at < close {
        match tokens.get(at).and_then(Token::punct) {
            Some(',') => return at + 1,
            Some('(' | '[' | '{') => at = matching_close(tokens, at),
            Some('<') => at = generic_close(tokens, at).unwrap_or(close),
            _ => {}
        }
        at += 1;
    }
    close
}

fn generic_close(tokens: &[Token], mut at: usize) -> Option<usize> {
    let mut depth = 0usize;
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('(' | '[' | '{') => at = matching_close(tokens, at),
            Some('<') => depth += 1,
            Some('>') if !punct(tokens, at.saturating_sub(1), '-') => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            Some(';' | '}') => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

fn item_end(tokens: &[Token], mut at: usize, type_alias: bool) -> usize {
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some(';') => return at + 1,
            Some('}') => return at,
            Some('{') if !type_alias => return matching_close(tokens, at) + 1,
            Some('(' | '[' | '{') => at = matching_close(tokens, at),
            Some('<') => at = generic_close(tokens, at).unwrap_or(at),
            _ => {}
        }
        at += 1;
    }
    tokens.len()
}

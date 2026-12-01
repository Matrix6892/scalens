use super::{
    items::{attribute_close, matching_close, skip_attrs_and_vis},
    lexer::{Tok, Token},
    report::Principle,
    rules::{is_path_sep, Hit},
    syntax::{ident, path, punct, Scopes, Uses},
};
use std::collections::{BTreeMap, BTreeSet};

type Aliases<'a> = BTreeMap<(usize, &'a str), &'a [&'a str]>;

pub(super) fn serde_bypass(
    tokens: &[Token],
    scopes: &Scopes,
    uses: &Uses<'_>,
    pure: bool,
) -> Vec<Hit> {
    let aliases = type_aliases(scopes, uses);
    let mut try_from = BTreeSet::new();
    let mut validated = BTreeSet::new();
    for (at, token) in tokens.iter().enumerate() {
        if !token.is_ident("impl") {
            continue;
        }
        let Some((target, body, converts)) = impl_target(tokens, at + 1) else {
            continue;
        };
        let Some(key) = scopes
            .at(at)
            .and_then(|scope| resolve_type(scopes, &aliases, scope, &target))
        else {
            continue;
        };
        if converts {
            try_from.insert(key);
        } else if pure && has_validation(tokens, body) {
            validated.insert(key);
        }
    }

    derived_without_try_from(tokens)
        .into_iter()
        .filter_map(|(at, name)| {
            let key = (scopes.at(at)?, name);
            let constructor = if try_from.contains(&key) {
                "`TryFrom`"
            } else if validated.contains(&key) {
                "проверяющий конструктор или метод"
            } else {
                return None;
            };
            Some(Hit {
                line: tokens.get(at)?.line,
                rule: "serde-bypass",
                principle: Principle::P3,
                hint: format!(
                    "`Deserialize` создаёт `{name}` в обход ({constructor}) → `#[serde(try_from = \"…\")]`"
                ),
            })
        })
        .collect()
}

fn type_aliases<'a>(scopes: &Scopes, uses: &'a Uses<'a>) -> Aliases<'a> {
    let mut aliases = Aliases::new();
    for (at, (_, leaves)) in uses {
        if let Some(scope) = scopes.at(*at) {
            for (parts, alias) in leaves {
                if !matches!(*alias, "*" | "_") {
                    aliases.insert((scope, *alias), parts.as_slice());
                }
            }
        }
    }
    aliases
}

fn resolve_type<'a>(
    scopes: &Scopes,
    aliases: &Aliases<'a>,
    mut scope: usize,
    target: &[&'a str],
) -> Option<(usize, &'a str)> {
    let (&name, prefix) = target.split_last()?;
    let (&root, tail) = target.split_first()?;
    loop {
        if let Some(path) = aliases.get(&(scope, root)) {
            let path = [*path, tail].concat();
            let (&name, prefix) = path.split_last()?;
            return Some((scopes.type_scope(scope, prefix, name)?, name));
        }
        if !prefix.is_empty() || scopes.has_type(scope, name) {
            return Some((scopes.type_scope(scope, prefix, name)?, name));
        }
        scope = scopes.enclosing(scope)?;
    }
}

fn skip_generics(tokens: &[Token], at: usize) -> usize {
    if punct(tokens, at, '<') {
        matching_close(tokens, at) + 1
    } else {
        at
    }
}

/// Recognize an inherent impl or a TryFrom trait impl. Other traits cannot define inherent validators.
fn impl_target(tokens: &[Token], start: usize) -> Option<(Vec<&str>, usize, bool)> {
    let start = skip_generics(tokens, start);
    let (head, end) = path(tokens, skip_absolute(tokens, start));
    let after_head = skip_generics(tokens, end);
    let converts = ident(tokens, after_head) == Some("for");
    let (target, end) = if converts {
        if head.last().copied() != Some("TryFrom") || end == after_head {
            return None;
        }
        path(tokens, skip_absolute(tokens, after_head + 1))
    } else {
        (head, end)
    };
    let after_target = skip_generics(tokens, end);
    let prefix = tokens.get(after_target)?;
    let body = if prefix.is_ident("where") {
        signature_end(tokens, after_target + 1)?
    } else {
        after_target
    };
    punct(tokens, body, '{').then_some((target, body, converts))
}

fn skip_absolute(tokens: &[Token], at: usize) -> usize {
    if is_path_sep(tokens, at) {
        at + 2
    } else {
        at
    }
}

fn signature_end(tokens: &[Token], mut at: usize) -> Option<usize> {
    let mut in_initializer = false;
    while let Some(token) = tokens.get(at) {
        match token.punct() {
            Some('(' | '[') => at = matching_close(tokens, at),
            Some('<') if !in_initializer => at = matching_close(tokens, at),
            Some('=') => in_initializer = true,
            Some('{' | ';') => return Some(at),
            Some('}') => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

fn has_validation(tokens: &[Token], body: usize) -> bool {
    let end = matching_close(tokens, body);
    let mut at = body + 1;
    while at < end {
        let head = skip_attrs_and_vis(tokens, at);
        let mut method = head;
        while matches!(
            ident(tokens, method),
            Some("async" | "const" | "unsafe" | "extern")
        ) {
            let extern_abi = ident(tokens, method) == Some("extern")
                && tokens
                    .get(method + 1)
                    .is_some_and(|token| token.tok == Tok::Literal);
            method += 1;
            if extern_abi {
                method += 1;
            }
        }
        if ident(tokens, method) == Some("fn") {
            match ident(tokens, method + 1) {
                Some("validate" | "compile" | "verify" | "check") => return true,
                Some("new")
                    if is_public(tokens, at, head) && returns_result(tokens, method + 2) =>
                {
                    return true
                }
                _ => {}
            }
        }
        let Some(stop) = signature_end(tokens, method) else {
            break;
        };
        at = if punct(tokens, stop, '{') {
            matching_close(tokens, stop) + 1
        } else {
            stop + 1
        };
    }
    false
}

fn is_public(tokens: &[Token], start: usize, head: usize) -> bool {
    ident(tokens, head.saturating_sub(1)) == Some("pub") && head > start
}

fn returns_result(tokens: &[Token], at: usize) -> bool {
    let params = skip_generics(tokens, at);
    if !punct(tokens, params, '(') {
        return false;
    }
    let arrow = matching_close(tokens, params) + 1;
    if !(punct(tokens, arrow, '-') && punct(tokens, arrow + 1, '>')) {
        return false;
    }
    let (result, _) = path(tokens, skip_absolute(tokens, arrow + 2));
    result.last().copied() == Some("Result")
}

fn derived_without_try_from(tokens: &[Token]) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let start = at;
        let mut derives = false;
        let mut converts = false;
        while let Some(close) = attribute_close(tokens, at) {
            if let Some(arguments) = tokens
                .get(at + 4..close.saturating_sub(1))
                .filter(|_| punct(tokens, at + 3, '('))
            {
                match ident(tokens, at + 2) {
                    Some("derive") => derives |= has_derive(arguments),
                    Some("serde") => converts |= has_conversion(arguments),
                    _ => {}
                }
            }
            at = close + 1;
        }
        if derives && !converts {
            let head = skip_attrs_and_vis(tokens, at);
            if matches!(ident(tokens, head), Some("struct" | "enum")) {
                if let Some(name) = ident(tokens, head + 1) {
                    found.push((head, name));
                }
            }
        }
        at = at.max(start + 1);
    }
    found
}

fn has_derive(tokens: &[Token]) -> bool {
    tokens.split(|token| token.is_punct(',')).any(|entry| {
        let (derive, end) = path(entry, skip_absolute(entry, 0));
        end == entry.len() && derive.last().copied() == Some("Deserialize")
    })
}

fn has_conversion(tokens: &[Token]) -> bool {
    let mut at = 0;
    while at < tokens.len() {
        if ident(tokens, at) == Some("try_from") && punct(tokens, at + 1, '=') {
            return true;
        }
        while !punct(tokens, at, ',') && at < tokens.len() {
            if tokens.get(at).and_then(Token::punct) == Some('(') {
                at = matching_close(tokens, at);
            }
            at += 1;
        }
        at += 1;
    }
    false
}

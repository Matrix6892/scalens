use super::{
    imports::{Imports, Resolved},
    items::{attribute_close, matching_close, skip_attrs_and_vis},
    lexer::{Tok, Token},
    report::Principle,
    rules::{is_path_sep, Hit},
    syntax::{ident, path, punct, Scopes},
};
use std::collections::BTreeMap;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum TypeKey {
    Module(Vec<String>),
    Block(String, usize, Vec<String>),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Constructor {
    Validating,
    TryFrom,
}

#[derive(Default)]
pub struct Index(BTreeMap<TypeKey, Constructor>);

fn type_key(
    file: &str,
    module: &[String],
    scopes: &Scopes,
    resolved: Resolved<'_>,
) -> Option<TypeKey> {
    let key = match resolved {
        Resolved::External(_) => return None,
        Resolved::Crate(parts) => TypeKey::Module(parts.into_iter().map(str::to_owned).collect()),
        Resolved::Local(scope, parts) => match scopes.module_path(scope) {
            Some(inline) => {
                let mut key = module.to_vec();
                key.extend(inline.into_iter().map(str::to_owned));
                key.extend(parts.into_iter().map(str::to_owned));
                TypeKey::Module(key)
            }
            None => TypeKey::Block(
                file.to_owned(),
                scope,
                parts.into_iter().map(str::to_owned).collect(),
            ),
        },
    };
    Some(key)
}

// fplint: allow(struct-lifetime): this analysis view shares one file’s immutable parse and location across rules.
pub(super) struct File<'a> {
    pub(super) path: &'a str,
    pub(super) module: &'a [String],
    pub(super) scopes: &'a Scopes,
    pub(super) imports: &'a Imports<'a>,
}

impl File<'_> {
    pub(super) fn collect(&self, tokens: &[Token], pure: bool, index: &mut Index) {
        for (at, token) in tokens.iter().enumerate() {
            if !token.is_ident("impl") {
                continue;
            }
            let Some((target, body, target_start, converts)) = impl_target(tokens, at + 1) else {
                continue;
            };
            let constructor = if converts {
                Constructor::TryFrom
            } else if pure && has_validation(tokens, body) {
                Constructor::Validating
            } else {
                continue;
            };
            let Some(resolved) =
                self.imports
                    .resolve(body, &target, is_path_sep(tokens, target_start))
            else {
                continue;
            };
            let paths = match &resolved {
                Resolved::External(parts) if parts == &target && target.len() == 1 => {
                    self.glob_targets(at, &target)
                }
                Resolved::External(_) | Resolved::Crate(_) | Resolved::Local(..) => vec![resolved],
            };
            for path in paths {
                if let Some(key) = type_key(self.path, self.module, self.scopes, path) {
                    let existing = index.0.entry(key).or_insert(constructor);
                    *existing = (*existing).max(constructor);
                }
            }
        }
    }

    fn glob_targets<'a>(&'a self, at: usize, target: &[&'a str]) -> Vec<Resolved<'a>> {
        self.imports
            .glob_paths(at)
            .into_iter()
            .filter_map(|path| match path {
                Resolved::Local(scope, mut parts) => {
                    parts.extend_from_slice(target);
                    Some(Resolved::Local(scope, parts))
                }
                Resolved::Crate(mut parts) => {
                    parts.extend_from_slice(target);
                    Some(Resolved::Crate(parts))
                }
                Resolved::External(_) => None,
            })
            .collect()
    }

    pub(super) fn findings(&self, tokens: &[Token], index: &Index) -> Vec<Hit> {
        let mut hits = Vec::new();
        for (at, name) in derived_without_try_from(tokens, self.imports) {
            let Some(scope) = self.scopes.at(at) else {
                continue;
            };
            let resolved = Resolved::Local(scope, vec![name]);
            let Some(key) = type_key(self.path, self.module, self.scopes, resolved) else {
                continue;
            };
            let constructor = match index.0.get(&key) {
                Some(Constructor::TryFrom) => "`TryFrom`",
                Some(Constructor::Validating) => "проверяющий конструктор или метод",
                None => continue,
            };
            let Some(token) = tokens.get(at) else {
                continue;
            };
            hits.push(Hit {
                line: token.line,
                rule: "serde-bypass",
                principle: Principle::P3,
                hint: format!(
                    "`Deserialize` создаёт `{name}` в обход ({constructor}) → `#[serde(try_from = \"…\")]`"
                ),
            });
        }
        hits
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
fn impl_target(tokens: &[Token], start: usize) -> Option<(Vec<&str>, usize, usize, bool)> {
    let start = skip_generics(tokens, start);
    let (head, end) = path(tokens, skip_absolute(tokens, start));
    let after_head = skip_generics(tokens, end);
    let converts = ident(tokens, after_head) == Some("for");
    let target_start = if converts {
        if head.last().copied() != Some("TryFrom") || end == after_head {
            return None;
        }
        after_head + 1
    } else {
        start
    };
    let (target, end) = path(tokens, skip_absolute(tokens, target_start));
    let after_target = skip_generics(tokens, end);
    let prefix = tokens.get(after_target)?;
    let body = if prefix.is_ident("where") {
        signature_end(tokens, after_target + 1)?
    } else {
        after_target
    };
    punct(tokens, body, '{').then_some((target, body, target_start, converts))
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

fn derived_without_try_from<'a>(
    tokens: &'a [Token],
    imports: &Imports<'a>,
) -> Vec<(usize, &'a str)> {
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
                    Some("derive") => derives |= has_derive(arguments, imports, at),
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

fn has_derive<'a>(tokens: &'a [Token], imports: &Imports<'a>, at: usize) -> bool {
    tokens.split(|token| token.is_punct(',')).any(|entry| {
        let start = skip_absolute(entry, 0);
        let (derive, end) = path(entry, start);
        if end != entry.len() {
            return false;
        }
        matches!(imports.resolve(at, &derive, start != 0), Some(Resolved::External(parts))
            if matches!(parts.as_slice(), ["Deserialize"] | ["serde" | "serde_derive", "Deserialize"]))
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

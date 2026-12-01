use super::{lexer::Token, rules::is_path_sep};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn ident(tokens: &[Token], at: usize) -> Option<&str> {
    tokens.get(at).and_then(Token::ident)
}

pub(super) fn punct(tokens: &[Token], at: usize, ch: char) -> bool {
    tokens.get(at).is_some_and(|token| token.is_punct(ch))
}

pub(super) fn path(tokens: &[Token], mut at: usize) -> (Vec<&str>, usize) {
    let mut parts = Vec::new();
    while let Some(name) = ident(tokens, at) {
        parts.push(name);
        at += 1;
        if !is_path_sep(tokens, at) || ident(tokens, at + 2).is_none() {
            break;
        }
        at += 2;
    }
    (parts, at)
}

struct Scope {
    parent: usize,
    name: Option<String>,
}

/// Braces bound local names. Named module braces also bound unqualified imports.
pub(super) struct Scopes {
    at: Vec<usize>,
    scopes: Vec<Scope>,
    modules: BTreeMap<usize, BTreeMap<String, usize>>,
    external_modules: BTreeMap<usize, BTreeSet<String>>,
    types: BTreeMap<usize, BTreeSet<String>>,
    generics: super::generics::Parameters,
}

impl Scopes {
    pub(super) fn new(tokens: &[Token]) -> Self {
        let mut result = Self {
            at: Vec::with_capacity(tokens.len()),
            scopes: vec![Scope {
                parent: 0,
                name: None,
            }],
            modules: BTreeMap::new(),
            external_modules: BTreeMap::new(),
            types: BTreeMap::new(),
            generics: super::generics::parameters(tokens),
        };
        let mut scope = 0;
        for (at, token) in tokens.iter().enumerate() {
            result.at.push(scope);
            result.record_name(tokens, at, scope);
            if token.is_punct('{') {
                let parent = scope;
                scope = result.scopes.len();
                let module = at
                    .checked_sub(2)
                    .filter(|index| ident(tokens, *index) == Some("mod"));
                let name = module.and_then(|index| ident(tokens, index + 1));
                result.scopes.push(Scope {
                    parent,
                    name: name.map(str::to_owned),
                });
                if let Some(name) = name {
                    result
                        .modules
                        .entry(parent)
                        .or_default()
                        .insert(name.to_owned(), scope);
                }
            } else if token.is_punct('}') {
                scope = result.scopes.get(scope).map_or(0, |entry| entry.parent);
            }
        }
        result
    }

    fn record_name(&mut self, tokens: &[Token], at: usize, scope: usize) {
        let names = match ident(tokens, at) {
            Some("mod") if punct(tokens, at + 2, ';') => &mut self.external_modules,
            Some("struct" | "enum" | "type" | "union") => &mut self.types,
            _ => return,
        };
        if let Some(name) = ident(tokens, at + 1) {
            names.entry(scope).or_default().insert(name.to_owned());
        }
    }

    pub(super) fn at(&self, index: usize) -> Option<usize> {
        self.at.get(index).copied()
    }

    pub(super) fn enclosing(&self, scope: usize) -> Option<usize> {
        let entry = self.scopes.get(scope)?;
        (scope != 0 && entry.name.is_none()).then_some(entry.parent)
    }

    pub(super) fn module(&self, mut scope: usize) -> usize {
        while let Some(parent) = self.enclosing(scope) {
            scope = parent;
        }
        scope
    }

    pub(super) fn has_type(&self, scope: usize, name: &str) -> bool {
        self.types
            .get(&scope)
            .is_some_and(|types| types.contains(name))
    }

    pub(super) fn has_external_module(&self, scope: usize, name: &str) -> bool {
        self.external_modules
            .get(&scope)
            .is_some_and(|names| names.contains(name))
    }

    pub(super) fn child_module(&self, scope: usize, name: &str) -> Option<usize> {
        self.modules.get(&scope)?.get(name).copied()
    }

    pub(super) fn module_path(&self, mut scope: usize) -> Option<Vec<&str>> {
        let mut parts = Vec::new();
        while scope != 0 {
            let entry = self.scopes.get(scope)?;
            parts.push(entry.name.as_deref()?);
            scope = entry.parent;
        }
        parts.reverse();
        Some(parts)
    }

    pub(super) fn parent_module(&self, scope: usize) -> Option<usize> {
        (scope != 0).then_some(self.module(self.scopes.get(scope)?.parent))
    }

    pub(super) fn is_generic(&self, at: usize, name: &str) -> bool {
        self.generics
            .get(name)
            .is_some_and(|ranges| ranges.iter().any(|range| range.contains(&at)))
    }
}
/// Collect leaves of a Rust use tree, retaining their full paths and aliases.
fn use_tree<'a>(
    tokens: &'a [Token],
    mut at: usize,
    prefix: &mut Vec<&'a str>,
    leaves: &mut Vec<UseLeaf<'a>>,
) -> Option<usize> {
    let depth = prefix.len();
    while let Some(name) = ident(tokens, at) {
        prefix.push(name);
        at += 1;
        if !is_path_sep(tokens, at) {
            break;
        }
        at += 2;
    }
    if punct(tokens, at, '{') {
        at += 1;
        while !punct(tokens, at, '}') {
            at = use_tree(tokens, at, prefix, leaves)?;
            if punct(tokens, at, ',') {
                at += 1;
            } else if !punct(tokens, at, '}') {
                return None;
            }
        }
        at += 1;
    } else if punct(tokens, at, '*') {
        leaves.push((prefix.clone(), "*"));
        at += 1;
    } else if prefix.len() > depth {
        if prefix.last() == Some(&"self") && prefix.len() > 1 {
            prefix.pop();
        }
        let alias = if ident(tokens, at) == Some("as") {
            at += 2;
            ident(tokens, at - 1)?
        } else {
            *prefix.last()?
        };
        leaves.push((prefix.clone(), alias));
    } else {
        return None;
    }
    // A grouped self import may have removed its own `self` segment.
    prefix.truncate(depth);
    Some(at)
}

type UseLeaf<'a> = (Vec<&'a str>, &'a str);
// fplint: allow(struct-lifetime): use trees refer to the original identifier tokens for the duration of analysis.
pub(super) struct UseItem<'a> {
    pub(super) end: usize,
    pub(super) absolute: bool,
    pub(super) leaves: Vec<UseLeaf<'a>>,
}
pub(super) type Uses<'a> = BTreeMap<usize, UseItem<'a>>;

pub(super) fn use_items(tokens: &[Token]) -> Uses<'_> {
    let mut items = BTreeMap::new();
    for (at, token) in tokens.iter().enumerate() {
        if !token.is_ident("use") {
            continue;
        }
        let start = at + 1;
        let absolute = is_path_sep(tokens, start);
        let start = if absolute { start + 2 } else { start };
        let mut leaves = Vec::new();
        if let Some(end) = use_tree(tokens, start, &mut Vec::new(), &mut leaves) {
            if punct(tokens, end, ';') {
                items.insert(
                    at,
                    UseItem {
                        end: end + 1,
                        absolute,
                        leaves,
                    },
                );
            }
        }
    }
    items
}

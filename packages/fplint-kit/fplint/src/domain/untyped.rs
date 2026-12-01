use super::{
    lexer::Token,
    report::Principle,
    rules::{is_path_sep, Hit},
    syntax::{ident, path, punct, Scopes, Uses},
};
use std::collections::BTreeMap;

const RULE: &str = "pure-untyped-container";
const SOURCES: &[&str] = &["serde_json", "toml", "serde_yaml", "serde_yml"];

#[derive(Clone, Copy)]
enum Binding {
    Container,
    Macro,
    Source(&'static str),
    Other,
}

type Imports = BTreeMap<usize, BTreeMap<String, Binding>>;

pub(super) fn pure_untyped(tokens: &[Token], scopes: &Scopes, uses: &Uses<'_>) -> Vec<Hit> {
    let imports = read_imports(scopes, uses);
    let mut hits = Vec::new();
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        if let Some((end, _)) = uses.get(&at) {
            at = *end;
            continue;
        }
        if let Some(name) = token.ident().filter(|_| is_path_start(tokens, at)) {
            let scope = scopes.at(at);
            let absolute = at >= 2 && is_path_sep(tokens, at - 2);
            let binding = (!absolute)
                .then(|| scope.and_then(|scope| lookup(&imports, scopes, scope, name)))
                .flatten();
            let source = match binding {
                Some(Binding::Source(source)) => Some(source),
                None if SOURCES.contains(&name) => Some(name),
                _ => None,
            };
            if let Some(name) = dynamic_use(tokens, at, name, binding, source) {
                hits.push(Hit {
                    line: token.line,
                    rule: RULE,
                    principle: Principle::P3,
                    hint: format!(
                        "`{name}` в чистом коде → преобразуй данные на границе в доменный тип"
                    ),
                });
            }
        }
        at += 1;
    }
    hits
}

fn is_path_start(tokens: &[Token], at: usize) -> bool {
    if at > 0 && punct(tokens, at - 1, '.') && !(at > 1 && punct(tokens, at - 2, '.')) {
        return false;
    }
    if at < 3 || !is_path_sep(tokens, at - 2) {
        return true;
    }
    matches!(
        ident(tokens, at - 3),
        None | Some(
            "return" | "as" | "in" | "break" | "match" | "if" | "while" | "for" | "dyn" | "impl"
        )
    )
}

fn dynamic_use(
    tokens: &[Token],
    at: usize,
    name: &str,
    binding: Option<Binding>,
    source: Option<&str>,
) -> Option<String> {
    let bang = punct(tokens, at + 1, '!');
    if bang && (name == "json" || matches!(binding, Some(Binding::Macro))) {
        return Some(format!("{name}!"));
    }
    if !bang && matches!(binding, Some(Binding::Container)) {
        return Some(name.to_owned());
    }
    let source = source?;
    if !is_path_sep(tokens, at + 1) {
        return None;
    }
    let (suffix, end) = path(tokens, at + 3);
    if source == "serde_json" && suffix == ["json"] && punct(tokens, end, '!') {
        return Some(format!("{name}::json!"));
    }
    let (container, used) = match suffix.as_slice() {
        ["value", value @ "Value", ..] | ["map", value @ "Map", ..] => (*value, 2),
        [value, ..] => (*value, 1),
        [] => return None,
    };
    if is_container(source, container) {
        let segments = suffix.get(..used)?;
        Some(format!("{name}::{}", segments.join("::")))
    } else {
        None
    }
}

fn is_container(source: &str, name: &str) -> bool {
    name == "Value" || source == "serde_json" && name == "Map"
}

fn lookup(imports: &Imports, scopes: &Scopes, mut scope: usize, name: &str) -> Option<Binding> {
    loop {
        if scopes.has_type(scope, name) {
            return Some(Binding::Other);
        }
        if let Some(binding) = imports.get(&scope).and_then(|names| names.get(name)) {
            return Some(*binding);
        }
        scope = scopes.enclosing(scope)?;
    }
}

fn record_import(imports: &mut BTreeMap<String, Binding>, parts: &[&str], alias: &str) {
    let source = parts
        .first()
        .and_then(|head| SOURCES.iter().copied().find(|source| source == head));
    let Some((source, rest)) = source.zip(parts.get(1..)) else {
        if alias != "*" && alias != "_" {
            imports.insert(alias.to_owned(), Binding::Other);
        }
        return;
    };
    if alias == "*" {
        if matches!(rest, [] | ["value"]) {
            imports.entry("Value".into()).or_insert(Binding::Container);
        }
        if source == "serde_json" && matches!(rest, [] | ["map"]) {
            imports.entry("Map".into()).or_insert(Binding::Container);
        }
        return;
    }
    if alias == "_" {
        return;
    }
    let binding = match rest {
        [] => Binding::Source(source),
        [value] | ["value", value @ "Value"] | ["map", value @ "Map"]
            if is_container(source, value) =>
        {
            Binding::Container
        }
        ["json"] if source == "serde_json" => Binding::Macro,
        _ => Binding::Other,
    };
    imports.insert(alias.to_owned(), binding);
}

fn read_imports(scopes: &Scopes, uses: &Uses<'_>) -> Imports {
    let mut imports = Imports::new();
    for (at, (_, leaves)) in uses {
        if let Some(scope) = scopes.at(*at) {
            for (parts, alias) in leaves {
                record_import(imports.entry(scope).or_default(), parts, alias);
            }
        }
    }
    imports
}

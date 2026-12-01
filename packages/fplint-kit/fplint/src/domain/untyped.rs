use super::{
    imports::{Imports, Resolved},
    lexer::Token,
    report::Principle,
    rules::{is_path_sep, Hit},
    syntax::{ident, path, punct, Uses},
};

const RULE: &str = "pure-untyped-container";
const SOURCES: &[&str] = &["serde_json", "toml", "serde_yaml", "serde_yml"];

pub(super) fn pure_untyped(tokens: &[Token], imports: &Imports<'_>, uses: &Uses<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        if let Some(item) = uses.get(&at) {
            at = item.end;
            continue;
        }
        if token.ident().is_some() && is_path_start(tokens, at) {
            let (parts, end) = path(tokens, at);
            let absolute = at >= 2 && is_path_sep(tokens, at - 2);
            if let Some(name) = dynamic_use(imports, at, &parts, absolute, punct(tokens, end, '!'))
            {
                hits.push(Hit {
                    line: token.line,
                    rule: RULE,
                    principle: Principle::P3,
                    hint: format!(
                        "`{name}` в чистом коде → преобразуй данные на границе в доменный тип"
                    ),
                });
            }
            at = end;
        } else {
            at += 1;
        }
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

fn dynamic_use<'a>(
    imports: &Imports<'a>,
    at: usize,
    written: &[&'a str],
    absolute: bool,
    bang: bool,
) -> Option<String> {
    let Resolved::External(resolved) = imports.resolve(at, written, absolute)? else {
        return None;
    };
    if bang && (resolved == ["serde_json", "json"] || written == ["json"]) {
        return Some(format!("{}!", written.join("::")));
    }
    if !bang && (container(&resolved) || glob_container(imports, at, written, &resolved, absolute))
    {
        return Some(written.join("::"));
    }
    None
}

fn container(parts: &[&str]) -> bool {
    match parts {
        [source, "Value", ..] | [source, "value", "Value", ..] => SOURCES.contains(source),
        ["serde_json", "Map", ..] | ["serde_json", "map", "Map", ..] => true,
        _ => false,
    }
}

fn glob_container(
    imports: &Imports<'_>,
    at: usize,
    written: &[&str],
    resolved: &[&str],
    absolute: bool,
) -> bool {
    if absolute || written != resolved || !matches!(written.first(), Some(&("Map" | "Value"))) {
        return false;
    }
    imports.glob_paths(at).into_iter().any(|scope| match scope {
        Resolved::External(mut parts) => {
            parts.extend_from_slice(written);
            container(&parts)
        }
        Resolved::Crate(_) | Resolved::Local(..) => false,
    })
}

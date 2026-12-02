//! Собственные правила: то, чего нет в clippy.
//! Работают по токенам и общему индексу крейта, тестовый код пропускают.

use super::items::{matching_close, without_test_code};
use super::lexer::{scan, Token};
use super::report::{Finding, Principle};
use super::{
    imports::Imports,
    serde_checks,
    syntax::{self, Scopes},
    Index,
};
use std::collections::BTreeSet;

pub struct Options {
    /// Имена каталогов (или модулей), код в которых обязан быть чистым.
    pub pure_names: Vec<String>,
    /// Сколько адаптеров допустимо в одной цепочке.
    pub chain_limit: usize,
    /// Предел нетестовых строк кода на файл (0 — не проверять).
    pub max_lines: usize,
}

/// Срабатывание правила до привязки к файлу и учёта исключений.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Hit {
    pub(super) line: usize,
    pub(super) rule: &'static str,
    pub(super) principle: Principle,
    pub(super) hint: String,
}

/// Комментарий `// fplint: allow(правило): причина` на строке нарушения или строкой выше.
struct Allow {
    line: usize,
    rule: String,
    has_reason: bool,
}

const ALLOW_MARK: &str = "fplint: allow(";

const ADAPTERS: &[&str] = &[
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "fold",
    "scan",
    "zip",
    "chain",
    "enumerate",
    "skip",
    "take",
    "skip_while",
    "take_while",
    "map_while",
    "rev",
    "inspect",
    "step_by",
    "cloned",
    "copied",
    "peekable",
    "and_then",
    "or_else",
    "map_err",
    "map_or",
    "map_or_else",
    "ok_or_else",
    "unwrap_or_else",
    "then",
];

pub struct Source {
    tokens: Vec<Token>,
    scopes: Scopes,
    allows: Vec<Allow>,
}

impl Source {
    pub fn new(src: &str) -> Self {
        let mut allows = Vec::new();
        let tokens = scan(src, |line, comment| {
            if let Some(allow) = allow_directive(line, &comment) {
                allows.push(allow);
            }
        });
        let tokens = without_test_code(tokens);
        let scopes = Scopes::new(&tokens);
        Self {
            tokens,
            scopes,
            allows,
        }
    }

    pub fn declares_root_module(&self, name: &str) -> bool {
        self.scopes.child_module(0, name).is_some() || self.scopes.has_external_module(0, name)
    }

    pub fn collect(&self, path: &str, module: &[String], options: &Options, index: &mut Index) {
        let uses = syntax::use_items(&self.tokens);
        let imports = Imports::new(&self.scopes, &uses, module);
        let file = serde_checks::File {
            path,
            module,
            scopes: &self.scopes,
            imports: &imports,
        };
        file.collect(&self.tokens, is_pure_path(path, &options.pure_names), index);
    }
}

#[cfg(test)]
pub fn check(path: &str, src: &str, options: &Options) -> Vec<Finding> {
    let src = Source::new(src);
    let mut index = Index::default();
    src.collect(path, &[], options, &mut index);
    check_with_index(path, &[], &src, options, &index)
}

pub fn check_with_index(
    path: &str,
    module: &[String],
    src: &Source,
    options: &Options,
    index: &Index,
) -> Vec<Finding> {
    let tokens = &src.tokens;
    let allows = &src.allows;
    let mut hits: Vec<Hit> = Vec::new();
    hits.extend(struct_lifetimes(tokens));
    hits.extend(long_chains(tokens, options.chain_limit));
    hits.extend(file_too_long(tokens, options.max_lines));
    let pure = is_pure_path(path, &options.pure_names);
    let uses = syntax::use_items(tokens);
    let imports = Imports::new(&src.scopes, &uses, module);
    let file = serde_checks::File {
        path,
        module,
        scopes: &src.scopes,
        imports: &imports,
    };
    hits.extend(file.findings(tokens, index));
    if pure {
        hits.extend(super::effects::pure_io(tokens));
        hits.extend(super::untyped::pure_untyped(tokens, &imports, &uses));
    }
    hits.extend(
        allows
            .iter()
            .filter(|allow| !allow.has_reason)
            .map(|allow| Hit {
                line: allow.line,
                rule: "allow",
                principle: Principle::Exception,
                hint: "исключение без причины → допиши причину после `)`".to_string(),
            }),
    );
    hits.sort();
    hits.dedup();

    hits.into_iter()
        .filter(|hit| !is_allowed(hit, allows))
        .map(|hit| Finding {
            file: path.to_string(),
            line: hit.line,
            principle: hit.principle,
            rule: hit.rule.to_string(),
            hint: hit.hint,
        })
        .collect()
}

fn is_allowed(hit: &Hit, allows: &[Allow]) -> bool {
    allows.iter().any(|allow| {
        let covers_line = allow.line == hit.line || allow.line + 1 == hit.line;
        allow.has_reason && allow.rule == hit.rule && covers_line
    })
}

fn allow_directive(line: usize, comment: &str) -> Option<Allow> {
    let body = comment.trim_start().strip_prefix(ALLOW_MARK)?;
    let (rule, tail) = body.split_once(')')?;
    let has_reason = tail
        .trim_start()
        .strip_prefix(':')
        .is_some_and(|why| !why.trim().is_empty());
    Some(Allow {
        line,
        rule: rule.trim().to_string(),
        has_reason,
    })
}

/// Каталог `domain/` и модуль `domain.rs` считаются чистыми, если `domain` есть в настройках.
pub fn is_pure_path(path: &str, pure_names: &[String]) -> bool {
    path.split(['/', '\\']).any(|part| {
        let module = part.strip_suffix(".rs").unwrap_or(part);
        pure_names.iter().any(|name| name == module)
    })
}

// ---------- общие помощники по токенам ----------

pub(super) fn is_path_sep(tokens: &[Token], at: usize) -> bool {
    let colon = |index: usize| tokens.get(index).is_some_and(|t| t.is_punct(':'));
    colon(at) && colon(at + 1)
}

// ---------- P7: слишком длинный файл ----------

fn file_too_long(tokens: &[Token], max_lines: usize) -> Vec<Hit> {
    if max_lines == 0 {
        return Vec::new();
    }
    let code_lines: BTreeSet<usize> = tokens.iter().map(|t| t.line).collect();
    if code_lines.len() > max_lines {
        vec![Hit {
            line: 1,
            rule: "file-too-long",
            principle: Principle::P7,
            hint: format!(
                "в файле {} строк кода (предел {max_lines}) → разбей на доменные модули, чтобы файл целиком помещался в контекст",
                code_lines.len()
            ),
        }]
    } else {
        Vec::new()
    }
}

// ---------- P5: структура хранит заимствование ----------

fn struct_lifetimes(tokens: &[Token]) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let is_type_item = token.is_ident("struct") || token.is_ident("enum");
        let has_generics = tokens.get(index + 2).is_some_and(|t| t.is_punct('<'));
        if !(is_type_item && has_generics) {
            continue;
        }
        let close = matching_close(tokens, index + 2);
        let generics = tokens.get(index + 2..close).unwrap_or(&[]);
        if generics.iter().any(Token::is_lifetime) {
            hits.push(Hit {
                line: token.line,
                rule: "struct-lifetime",
                principle: Principle::P5,
                hint: "тип хранит заимствование → храни значение во владении (`String`, а не `&str`)".to_string(),
            });
        }
    }
    hits
}

// ---------- P7: длинная цепочка адаптеров ----------

/// Вызов метода `.name(` или `.name::<T>(` на позиции `at`: имя и индекс открывающей скобки.
fn method_call_at(tokens: &[Token], at: usize) -> Option<(&str, usize)> {
    if !tokens.get(at)?.is_punct('.') {
        return None;
    }
    let name = tokens.get(at + 1)?.ident()?;
    let has_turbofish = is_path_sep(tokens, at + 2) && tokens.get(at + 4).is_some_and(|t| t.is_punct('<'));
    let paren = if has_turbofish {
        matching_close(tokens, at + 4) + 1
    } else {
        at + 2
    };
    tokens.get(paren)?.is_punct('(').then_some((name, paren))
}

/// Счётчик адаптеров ведётся отдельно для каждого уровня вложенности скобок.
fn long_chains(tokens: &[Token], limit: usize) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let mut counts: Vec<usize> = vec![0];
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        if let Some((name, paren)) = method_call_at(tokens, at) {
            let count = counts.last_mut();
            if let (Some(count), true) = (count, ADAPTERS.contains(&name)) {
                *count += 1;
                if *count == limit + 1 {
                    hits.push(Hit {
                        line: token.line,
                        rule: "long-chain",
                        principle: Principle::P7,
                        hint: format!("в цепочке больше {limit} адаптеров → именованные стадии или `for`"),
                    });
                }
            }
            at = paren;
            continue;
        }
        match token.punct() {
            Some('(' | '[' | '{') => counts.push(0),
            Some(')' | ']') => close_level(&mut counts, false),
            Some('}') => close_level(&mut counts, true),
            Some('.' | '?') | None => {}
            Some(_) => reset_top(&mut counts),
        }
        at += 1;
    }
    hits
}

fn reset_top(counts: &mut [usize]) {
    if let Some(count) = counts.last_mut() {
        *count = 0;
    }
}

/// После `}` цепочка считается законченной: блок завершает оператор.
fn close_level(counts: &mut Vec<usize>, ends_chain: bool) {
    if counts.len() > 1 {
        counts.pop();
    }
    if ends_chain {
        reset_top(counts);
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;

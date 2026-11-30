//! Directory grants include descendants. Compare glob languages without touching the filesystem.
use std::collections::BTreeSet;
use std::path::Path;

fn names_overlap(left: &str, right: &str) -> bool {
    let a: Vec<_> = left.chars().collect();
    let b: Vec<_> = right.chars().collect();
    let mut pending = vec![(0, 0)];
    let mut seen = BTreeSet::new();
    while let Some((i, j)) = pending.pop() {
        if !seen.insert((i, j)) {
            continue;
        }
        let (x, y) = (a.get(i), b.get(j));
        if x.is_none() && y.is_none() {
            return true;
        }
        if x == Some(&'*') {
            pending.push((i + 1, j));
        }
        if y == Some(&'*') {
            pending.push((i, j + 1));
        }
        if let (Some(x), Some(y)) = (x, y)
            && (x == y || matches!(x, '*' | '?') || matches!(y, '*' | '?'))
        {
            pending.push((i + usize::from(*x != '*'), j + usize::from(*y != '*')));
        }
    }
    false
}

pub fn overlaps(a: &Path, b: &Path) -> bool {
    let a: Vec<_> = a.iter().map(|p| p.to_string_lossy()).collect();
    let b: Vec<_> = b.iter().map(|p| p.to_string_lossy()).collect();
    let mut pending = vec![(0, 0)];
    let mut seen = BTreeSet::new();
    while let Some((i, j)) = pending.pop() {
        if !seen.insert((i, j)) {
            continue;
        }
        let (Some(x), Some(y)) = (a.get(i), b.get(j)) else {
            return true;
        };
        if x == "**" {
            pending.push((i + 1, j));
        }
        if y == "**" {
            pending.push((i, j + 1));
        }
        if names_overlap(x, y) {
            pending.push((i + usize::from(x != "**"), j + usize::from(y != "**")));
        }
    }
    false
}

pub fn paths(body: &str) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut list = false;
    for line in body.lines() {
        let clean = line.trim().trim_start_matches("**").trim();
        let header = clean.split_once(':').filter(|(key, _)| {
            matches!(
                key.split('(')
                    .next()
                    .unwrap_or(key)
                    .trim_end_matches("**")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "writable" | "exclusive writable paths"
            )
        });
        let values = if let Some((_, tail)) = header {
            list = true;
            tail.trim_start_matches("**")
        } else if list && clean.is_empty() {
            continue;
        } else if list
            && let Some(item) = clean
                .strip_prefix("- ")
                .or_else(|| clean.strip_prefix("* "))
        {
            item
        } else {
            list = false;
            continue;
        };
        push_paths(values, &mut result)?;
    }
    Ok(result)
}
fn push_paths(values: &str, result: &mut Vec<String>) -> Result<(), String> {
    let mut quote = None;
    let mut token = String::new();
    for c in values.chars().chain([' ']) {
        if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && matches!(c, '`' | '"' | '\'') {
            quote = Some(c);
        } else if quote.is_none() && (c.is_whitespace() || matches!(c, ',' | ';')) {
            if !token.is_empty() {
                result.push(std::mem::take(&mut token));
            }
        } else {
            token.push(c);
        }
    }
    if quote.is_some() {
        return Err("unterminated writable path quote".into());
    }
    Ok(())
}

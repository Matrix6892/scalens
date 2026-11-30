fn delimiters(tag: &str) -> (String, String) {
    (
        format!("<!-- {tag}:start -->"),
        format!("<!-- {tag}:end -->"),
    )
}

fn span(text: &str, tag: &str) -> Result<Option<(usize, usize)>, String> {
    let (a, b) = delimiters(tag);
    match (
        text.matches(&a[..]).count(),
        text.matches(&b[..]).count(),
        text.find(&a),
        text.find(&b),
    ) {
        (0, 0, None, None) => Ok(None),
        (1, 1, Some(i), Some(j)) if i < j => Ok(Some((i, j + b.len()))),
        _ => Err(format!("ambiguous or incomplete {tag} markers")),
    }
}

fn marked(tag: &str, body: &str) -> String {
    let (a, b) = delimiters(tag);
    format!("{a}\n{}\n{b}", body.trim_end())
}

fn update(text: &str, tag: &str, body: Option<&str>, default: &str) -> Result<String, String> {
    if let Some((i, j)) = span(text, tag)? {
        return Ok(match body {
            Some(source) => format!("{}{}{}", &text[..i], marked(tag, source), &text[j..]),
            None => text.to_owned(),
        });
    }
    let join = if text.is_empty() || text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    Ok(format!(
        "{text}{join}{}\n",
        marked(tag, body.unwrap_or(default))
    ))
}

fn legacy(text: &str) -> Option<(usize, usize)> {
    let start = text
        .match_indices("# Rust: правила работы")
        .find(|(i, _)| *i == 0 || text[..*i].ends_with('\n'))?
        .0;
    let rest = &text[start..];
    let h1_end = rest.find("\n# ").unwrap_or(rest.len());
    let block = &rest[..h1_end];
    if !block.contains("fplint") {
        return None;
    }
    let end = first_local_subsection(block).unwrap_or(h1_end);
    Some((start, start + rest[..end].trim_end().len()))
}

fn is_subheading(line: &str) -> bool {
    let trimmed = line.trim_start();
    let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
    hashes >= 2 && trimmed.as_bytes().get(hashes) == Some(&b' ')
}

fn first_local_subsection(block: &str) -> Option<usize> {
    const KNOWN: &[&str] = &[
        "## Порядок",
        "## Принципы",
        "## Чего анализатор не видит",
        "## Состав",
        "## Установка и запуск",
        "## Что проверяется",
        "## Настройка",
        "## Ограничения",
    ];
    block.match_indices('\n').find_map(|(pos, _)| {
        let heading = block[pos + 1..].lines().next().unwrap_or("").trim();
        (is_subheading(heading) && !KNOWN.contains(&heading)).then_some(pos)
    })
}

pub fn template<'a>(source: &'a str, tags: &[&str]) -> Result<&'a str, String> {
    for tag in tags {
        if let Some((i, j)) = span(source, tag)? {
            let (a, b) = delimiters(tag);
            return Ok(source[i + a.len()..j - b.len()].trim());
        }
    }
    Ok(source)
}

pub fn agents(
    text: &str,
    rust: bool,
    local: bool,
    source: Option<&str>,
    guidance: Option<&str>,
) -> Result<(String, &'static str), String> {
    let source = source
        .map(|s| template(s, &["fplint-kit-v2", "fplint-kit"]))
        .transpose()?;
    let guidance = guidance
        .map(|s| template(s, &["engineering-discipline"]))
        .transpose()?;
    let engineering =
        "Record the baseline, preserve local project rules, and verify observable outcomes.";
    let old = span(text, "fplint-kit")?;
    let current = span(text, "fplint-kit-v2")?;
    if old.is_some() && current.is_some() {
        return Err("two active fplint blocks".into());
    }
    let tag = if current.is_some() {
        "fplint-kit-v2"
    } else {
        "fplint-kit"
    };
    let fallback = "Run fplint and the project's tests before accepting Rust changes.";
    let (migrated, layout) = if local {
        (
            update(
                text,
                tag,
                Some("Follow docs/engineering/RUST_FPLINT_RULES.md. Local rules take precedence."),
                fallback,
            )?,
            "standalone",
        )
    } else if old.is_some() || current.is_some() {
        (update(text, tag, source, fallback)?, "marked")
    } else if let Some((i, j)) = legacy(text) {
        (
            format!(
                "{}{}{}",
                &text[..i],
                marked(tag, source.unwrap_or(&text[i..j])),
                &text[j..]
            ),
            "inline",
        )
    } else if rust {
        (update(text, tag, source, fallback)?, "new")
    } else {
        (text.into(), "none")
    };
    Ok((
        update(&migrated, "engineering-discipline", guidance, engineering)?,
        layout,
    ))
}

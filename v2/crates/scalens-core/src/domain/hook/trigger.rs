//! Match the leading Scalens command and ambition word in a user prompt.

const QUOTES_AND_BRACKETS: &str = "«»\"'“”‘’`([{<>}])";
const SEPARATORS: &str = "-‐‑–—,;:_/.";
const MIN_SCALENS: usize = 5;
const MAX_SCALENS: usize = 9;
const MAX_AMBITION: usize = 16;

pub fn is_ambition_trigger(text: &str) -> bool {
    let text = text.trim_start();
    let text = if text.starts_with("<t3_code_instructions>") || text.starts_with("<user_request>") {
        let Some((_, request)) = text.split_once("<user_request>") else {
            return false;
        };
        request.split("</user_request>").next().unwrap_or_default()
    } else {
        text
    };
    let text = text.trim_start();
    let text = if text.starts_with("[T3 Code:") {
        let Some((_, request)) = text.split_once('\n') else {
            return false;
        };
        request.trim_start()
    } else {
        text
    };

    let prefix = text.trim_start_matches(|c: char| separator(c) || "$@".contains(c));
    let Some((first, rest)) = word(prefix, MAX_SCALENS + MAX_AMBITION) else {
        return false;
    };
    if matches_spelling(first, scalens) {
        let next = rest.trim_start_matches(separator);
        if let Some((mode, tail)) = word(next, MAX_AMBITION)
            && matches_spelling(mode, ambition)
            && !question_mark(tail)
        {
            return true;
        }
    }
    // A joined spelling can split only at a character boundary, with both
    // halves subject to the same spelling rules as the two-word command.
    !question_mark(rest)
        && first
            .char_indices()
            .take(MAX_SCALENS + 1)
            .skip(MIN_SCALENS)
            .any(|(split, _)| {
                let (name, mode) = first.split_at(split);
                matches_spelling(mode, ambition) && matches_spelling(name, scalens)
            })
}

fn separator(c: char) -> bool {
    c.is_whitespace() || SEPARATORS.contains(c) || QUOTES_AND_BRACKETS.contains(c)
}

fn question_mark(tail: &str) -> bool {
    tail.trim_start_matches(|c: char| c.is_whitespace() || QUOTES_AND_BRACKETS.contains(c))
        .starts_with(['?', '？'])
}

fn word(text: &str, max_chars: usize) -> Option<(&str, &str)> {
    let mut end = 0;
    for (index, (offset, c)) in text.char_indices().take(max_chars + 1).enumerate() {
        // A comma is also the ЙЦУКЕН key for б in fv, (амб).
        let layout_comma = c == ','
            && offset >= 2
            && text
                .get(offset - 2..offset)
                .is_some_and(|keys| keys.eq_ignore_ascii_case("fv"));
        if !c.is_alphanumeric() && !layout_comma {
            break;
        }
        if index == max_chars {
            return None;
        }
        end = offset + c.len_utf8();
    }
    (end > 0).then(|| text.split_at(end))
}

fn matches_spelling(word: &str, matches: fn(&str) -> bool) -> bool {
    let lower = word.to_lowercase();
    let phonetic = transliterate(&lower);
    if matches(&phonetic) {
        return true;
    }
    let visual = remap(&lower, "асеорхуктвмн", "aceopxyktbmh");
    if visual != phonetic && matches(&visual) {
        return true;
    }
    const QWERTY: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.";
    const JCUKEN: &str = "йцукенгшщзхъфывапролджэячсмитьбю";
    let latin_keys = remap(&lower, JCUKEN, QWERTY);
    if latin_keys != lower && matches(&latin_keys) {
        return true;
    }
    let russian_keys = remap(&lower, QWERTY, JCUKEN);
    russian_keys != lower && matches(&transliterate(&russian_keys))
}

fn remap(word: &str, from: &str, to: &str) -> String {
    word.chars()
        .map(|c| {
            from.chars()
                .zip(to.chars())
                .find_map(|(key, mapped)| (key == c).then_some(mapped))
                .unwrap_or(c)
        })
        .collect()
}

fn transliterate(word: &str) -> String {
    remap(word, "абвгдезийклмнопрстуфхцыэ", "abvgdezijklmnoprstufhcye").replace('я', "ya")
}

fn scalens(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_lowercase())
        && (MIN_SCALENS..=MAX_SCALENS).contains(&word.len())
        && (matches!(word, "skajlens" | "skalenz" | "skalenc")
            || ["scalens", "skalens"]
                .iter()
                .any(|name| within_distance(word, name, 2)))
}

fn ambition(word: &str) -> bool {
    const SHORT: &[&str] = &["amb", "amp", "ambi", "ambit", "ambic"];
    const FULL: &[&str] = &[
        "ambition",
        "ambitions",
        "ambitious",
        "ambitiously",
        "ambiciozno",
        "ambicioznyj",
        "ambicioznaya",
        "ambicioznye",
        "ambicioznee",
        "ambiciya",
        "ambicii",
        "ambicij",
    ];
    // "Ambiguous" is two substitutions from "ambitious".
    if word.len() > MAX_AMBITION
        || word.starts_with("ambigu")
        || !word.bytes().all(|b| b.is_ascii_lowercase())
    {
        return false;
    }
    if SHORT.contains(&word) || FULL.contains(&word) {
        return true;
    }
    match word.len() {
        4..=5 => ["ambi", "ambit", "ambic"]
            .iter()
            .any(|stem| within_distance(word, stem, 1)),
        6.. => FULL.iter().any(|full| within_distance(word, full, 2)),
        _ => false,
    }
}

fn within_distance(word: &str, target: &str, limit: usize) -> bool {
    word == target
        || (word.len().abs_diff(target.len()) <= limit
            && damerau_levenshtein(word.as_bytes(), target.as_bytes())
                .is_some_and(|distance| distance <= limit))
}

// Full Damerau–Levenshtein distance, including transpositions across edits.
// Callers use bounded ASCII words, so the matrix fits on the stack.
fn damerau_levenshtein(word: &[u8], target: &[u8]) -> Option<usize> {
    let sentinel = word.len() + target.len();
    let mut distance = [[sentinel; MAX_AMBITION + 2]; MAX_AMBITION + 2];
    for (row, line) in distance.get_mut(1..=word.len() + 1)?.iter_mut().enumerate() {
        line[1] = row;
    }
    for (col, cell) in distance[1]
        .get_mut(1..=target.len() + 1)?
        .iter_mut()
        .enumerate()
    {
        *cell = col;
    }
    let mut last_row = [0; 128];
    for (row, &left) in word.iter().enumerate() {
        let mut last_col = 0;
        for (col, &right) in target.iter().enumerate() {
            let previous_row = *last_row.get(usize::from(right))?;
            let upper_line = distance.get(row + 1)?;
            let substitution = upper_line.get(col + 1)? + usize::from(left != right);
            let deletion = upper_line.get(col + 2)? + 1;
            let transposition = distance.get(previous_row)?.get(last_col)?
                + (row - previous_row)
                + 1
                + (col - last_col);
            let line = distance.get_mut(row + 2)?;
            let insertion = line.get(col + 1)? + 1;
            *line.get_mut(col + 2)? = substitution.min(insertion).min(deletion).min(transposition);
            if left == right {
                last_col = col + 1;
            }
        }
        *last_row.get_mut(usize::from(left))? = row + 1;
    }
    distance.get(word.len() + 1)?.get(target.len() + 1).copied()
}

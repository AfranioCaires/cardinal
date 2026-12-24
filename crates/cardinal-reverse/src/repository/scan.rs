//! Just enough lexing of Python and JavaScript to read model declarations: comments out, brackets matched, commas
//! split.

/// `text` without JavaScript comments, keeping its line breaks.
pub(super) fn strip_js(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(current) = chars.next() {
        if let Some(open) = quote {
            out.push(current);
            if current == '\\' {
                out.extend(chars.next());
            } else if current == open || (current == '\n' && open != '`') {
                quote = None;
            }
            continue;
        }
        match (current, chars.peek()) {
            ('/', Some('/')) => {
                while chars.peek().is_some_and(|next| *next != '\n') {
                    chars.next();
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut previous = ' ';
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                    }
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
                out.push(' ');
            }
            _ => {
                if matches!(current, '"' | '\'' | '`') {
                    quote = Some(current);
                }
                out.push(current);
            }
        }
    }
    out
}

/// `text` without Python comments, with every triple-quoted string emptied.
pub(super) fn strip_python(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut quote: Option<char> = None;
    while let Some(current) = rest.chars().next() {
        let tail = rest.get(current.len_utf8()..).unwrap_or_default();
        if let Some(open) = quote {
            out.push(current);
            rest = tail;
            if current == '\\' {
                if let Some(escaped) = rest.chars().next() {
                    out.push(escaped);
                    rest = rest.get(escaped.len_utf8()..).unwrap_or_default();
                }
            } else if current == open || current == '\n' {
                quote = None;
            }
            continue;
        }
        if let Some(end) = ["\"\"\"", "'''"]
            .into_iter()
            .find(|end| rest.starts_with(end))
        {
            let body = rest.get(end.len()..).unwrap_or_default();
            let length = body.find(end).unwrap_or(body.len());
            out.push_str("\"\"");
            let skipped = body.get(..length).unwrap_or_default();
            out.extend(skipped.chars().filter(|c| *c == '\n'));
            rest = body.get(length + end.len()..).unwrap_or_default();
            continue;
        }
        if current == '#' {
            rest = rest.find('\n').and_then(|at| rest.get(at..)).unwrap_or("");
            continue;
        }
        if matches!(current, '"' | '\'') {
            quote = Some(current);
        }
        out.push(current);
        rest = tail;
    }
    out
}

/// Byte offsets of `text` outside strings, with the bracket depth before the character at each one.
pub(super) fn code_chars(text: &str) -> impl Iterator<Item = (usize, char, usize)> + '_ {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut depth = 0usize;
    text.char_indices().filter_map(move |(at, current)| {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if current == '\\' {
                escaped = true;
            } else if current == open {
                quote = None;
            }
            return None;
        }
        if matches!(current, '"' | '\'' | '`') {
            quote = Some(current);
        }
        let before = depth;
        match current {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        Some((at, current, before))
    })
}

/// The text inside the bracket that opens at byte `open`, and the offset just past the closing one.
pub(super) fn enclosed(text: &str, open: usize) -> Option<(&str, usize)> {
    let rest = text.get(open..)?;
    let (close, _, _) = code_chars(rest)
        .find(|(_, current, depth)| matches!(current, ')' | ']' | '}') && *depth == 1)?;
    Some((rest.get(1..close)?, open + close + 1))
}

/// `text` split at the commas outside any bracket or string, trimmed, without empty parts.
pub(super) fn split_top(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, current, depth) in code_chars(text) {
        if current == ',' && depth == 0 {
            parts.extend(text.get(start..at));
            start = at + 1;
        }
    }
    parts.extend(text.get(start..));
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// The two sides of the first `separator` outside any bracket or string, trimmed.
pub(super) fn split_pair(text: &str, separator: char) -> Option<(&str, &str)> {
    let (at, _, _) = code_chars(text).find(|(_, c, depth)| *c == separator && *depth == 0)?;
    Some((
        text.get(..at)?.trim(),
        text.get(at + separator.len_utf8()..)?.trim(),
    ))
}

/// The contents of a string literal.
pub(super) fn unquote(text: &str) -> Option<&str> {
    let text = text.trim();
    ['"', '\'', '`']
        .into_iter()
        .find_map(|quote| text.strip_prefix(quote)?.strip_suffix(quote))
}

/// The callee and arguments of the first call in `text`, such as `a.b` and `1, 2` for `a.b(1, 2).c()`.
pub(super) fn call(text: &str) -> Option<(&str, &str)> {
    let open = text.find('(')?;
    let (arguments, _) = enclosed(text, open)?;
    Some((text.get(..open)?.trim(), arguments))
}

/// The entries of an object literal, `{ key: value }`; a shorthand entry has an empty value.
pub(super) fn entries(object: &str) -> Vec<(&str, &str)> {
    let object = object.trim();
    let inner = object
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or_default();
    split_top(inner)
        .into_iter()
        .map(|entry| {
            let (key, value) = split_pair(entry, ':').unwrap_or((entry, ""));
            (unquote(key).unwrap_or(key), value)
        })
        .collect()
}

/// The value of `key` in an object literal.
pub(super) fn entry<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    entries(object)
        .into_iter()
        .find_map(|(name, value)| (name == key).then_some(value))
}

/// The strings of a list or tuple literal, or the one string that `text` is.
pub(super) fn strings(text: &str) -> Vec<String> {
    let text = text.trim();
    if let Some(one) = unquote(text) {
        return vec![one.to_string()];
    }
    let inner = text
        .get(1..text.len().saturating_sub(1))
        .unwrap_or_default();
    split_top(inner)
        .into_iter()
        .filter_map(unquote)
        .map(str::to_string)
        .collect()
}

pub(super) fn is_word(current: char) -> bool {
    current.is_alphanumeric() || current == '_' || current == '$'
}

/// The identifier `text` starts with.
pub(super) fn leading_word(text: &str) -> &str {
    let end = text.find(|c| !is_word(c)).unwrap_or(text.len());
    text.get(..end).unwrap_or_default()
}

/// The identifier `text` ends with.
pub(super) fn trailing_word(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(text.len(), |(at, _)| at);
    text.get(start..).unwrap_or_default()
}

/// `userAccount` and `UserAccount` as `user_account`.
pub(super) fn snake_case(name: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, current) in characters.iter().enumerate() {
        let previous = i.checked_sub(1).and_then(|i| characters.get(i));
        let next_lower = characters.get(i + 1).is_some_and(|c| c.is_lowercase());
        if current.is_uppercase()
            && previous.is_some_and(|p| {
                p.is_lowercase() || p.is_ascii_digit() || (p.is_uppercase() && next_lower)
            })
        {
            out.push('_');
        }
        out.extend(current.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_and_commas_inside_strings_do_not_count() {
        let text = r#"f("a)(,", [1, 2], {x: ")"}) tail"#;
        let (inner, end) = enclosed(text, 1).expect("closes");
        assert_eq!(split_top(inner).len(), 3);
        assert_eq!(text.get(end..), Some(" tail"));
    }

    #[test]
    fn comments_go_and_strings_stay() {
        assert_eq!(strip_js("a('//x') // y\n/* z\n */b"), "a('//x') \n\n b");
        assert_eq!(
            strip_python("a = '#' # b\n\"\"\"c\n\"\"\"\n"),
            "a = '#' \n\"\"\n\n"
        );
    }

    #[test]
    fn names_become_snake_case() {
        assert_eq!(snake_case("UserAccount"), "user_account");
        assert_eq!(snake_case("HTTPLog"), "http_log");
    }
}

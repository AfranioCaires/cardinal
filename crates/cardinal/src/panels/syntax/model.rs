//! Lexer for the text format and Mermaid ER diagrams.
//!
//! Keywords are matched through [`cardinal_interop::dsl::keyword`], so translated spellings highlight like the canonical ones.
//! A word directly followed by `:`, `;`, `{` or `(` is treated as a name rather than a keyword, except for the statement-ending words in `DSL_STATEMENT_ENDS`.
use super::*;

pub(super) const DSL_KEYWORDS: &[&str] = &[
    "model",
    "conceptual",
    "logical",
    "entity",
    "relationship",
    "associative",
    "specialization",
    "union",
    "of",
    "total",
    "partial",
    "exclusive",
    "overlapping",
    "label",
    "table",
    "link",
    "text",
    "title",
    "legend",
    "color",
    "note",
    "description",
    "author",
    "as",
    "attribute",
    "separator",
    "constraints",
    "explicit",
    "no",
    "on",
    "delete",
    "update",
    "name",
    "cardinality",
    "complement",
];

pub(super) const DSL_STATEMENT_ENDS: &[&str] =
    &["separator", "constraints", "explicit", "pk", "fk", "unique"];

pub(super) const DSL_KEYS: &[&str] = &["pk", "fk", "unique"];

pub(super) const MERMAID_KEYWORDS: &[&str] =
    &["erDiagram", "title", "direction", "TB", "BT", "LR", "RL"];

pub(super) const MERMAID_KEYS: &[&str] = &["PK", "FK", "UK"];

pub(super) fn model_spans(text: &str, mermaid: bool) -> Vec<(Range<usize>, Kind)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth = 0usize;
    let mut line_start = true;
    let mut after_colon = false;
    while i < b.len() {
        let rest = &text[i..];
        let Some(c) = rest.chars().next() else {
            break;
        };
        let n = c.len_utf8();
        if c == '\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += n;
            continue;
        }
        let comment = if mermaid {
            rest.starts_with("%%")
        } else {
            rest.starts_with("//")
        };
        if comment {
            let end = rest.find('\n').map_or(b.len(), |e| i + e);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        if !mermaid && rest.starts_with("/*") {
            let end = rest[2..].find("*/").map_or(b.len(), |e| i + 2 + e + 2);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        let first = std::mem::replace(&mut line_start, false);
        if c == '"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' && b[j] != b'\n' {
                j += if b[j] == b'\\' && !mermaid { 2 } else { 1 };
            }
            let end = (j + 1).min(b.len());
            out.push((i..end, Kind::Str));
            i = end;
            continue;
        }
        if is_word(c) {
            let len = rest.find(|ch: char| !is_word(ch)).unwrap_or(rest.len());
            let w = &rest[..len];
            let mut end = i + len;
            let kind = if mermaid {
                let listed = classify(
                    w,
                    &[(MERMAID_KEYWORDS, Kind::Keyword), (MERMAID_KEYS, Kind::Key)],
                );
                match listed {
                    None if depth > 0 && first => {
                        end += text[end..]
                            .find(|ch: char| ch.is_whitespace())
                            .unwrap_or(text.len() - end);
                        Some(Kind::Type)
                    }
                    other => other,
                }
            } else {
                let is_type = std::mem::take(&mut after_colon);
                if is_type {
                    end += text[end..]
                        .find(|ch: char| ch.is_whitespace() || ch == ';' || ch == '{')
                        .unwrap_or(text.len() - end);
                    Some(Kind::Type)
                } else {
                    let f = cardinal_interop::dsl::keyword(w);
                    let next = text[end..].trim_start().chars().next();
                    let as_name = matches!(next, Some(':' | ';' | '{' | '('))
                        && !DSL_STATEMENT_ENDS.contains(&f.as_str());
                    if as_name {
                        None
                    } else {
                        classify(&f, &[(DSL_KEYWORDS, Kind::Keyword), (DSL_KEYS, Kind::Key)])
                    }
                }
            };
            if let Some(k) = kind {
                out.push((i..end, k));
            }
            i = end;
            continue;
        }
        if mermaid && (c == '|' || c == '}') {
            let len = rest
                .find(|ch: char| !"|o}{.-".contains(ch))
                .unwrap_or(rest.len());
            let run = &rest[..len];
            if run.contains("--") || run.contains("..") {
                out.push((i..i + len, Kind::Card));
                i += len;
                continue;
            }
        }
        if !mermaid && c == '(' {
            let close = rest.find(')').filter(|e| *e <= 6);
            if let Some(e) = close.filter(|e| rest[1..*e].contains(',')) {
                out.push((i..i + e + 1, Kind::Card));
                i += e + 1;
                continue;
            }
        }
        if !mermaid && (rest.starts_with("->") || rest.starts_with("--")) {
            out.push((i..i + 2, Kind::Card));
            i += 2;
            continue;
        }
        if !mermaid && (c == '*' || c == '?') {
            out.push((i..i + 1, Kind::Key));
            i += 1;
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if !mermaid => after_colon = true,
            _ => {}
        }
        i += n;
    }
    out
}

pub(super) fn folds(text: &str) -> Vec<FoldRange> {
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for (line, l) in text.lines().enumerate() {
        for c in l.chars() {
            match c {
                '{' => stack.push(line),
                '}' => {
                    if let Some(start) = stack.pop().filter(|s| *s < line) {
                        out.push(FoldRange::new(start, line));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

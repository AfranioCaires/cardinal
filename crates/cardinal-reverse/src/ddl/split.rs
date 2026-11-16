//! Splits a SQL script into statements.
//!
//! A plain split on `;` breaks on semicolons inside string literals, quoted
//! identifiers, bracketed names, comments and PostgreSQL dollar-quoted bodies, so this
//! scanner skips over all of those. A line holding only `GO` also ends a statement
//! (SQL Server batches). Each [`Chunk`] remembers the line where its first non-blank
//! character appears so that warnings can point at it.

/// One statement of the script, trimmed, without its terminator.
pub(super) struct Chunk {
    pub(super) text: String,
    /// 1-based line of the first character that is neither whitespace nor part of a comment.
    pub(super) line: usize,
}

/// Splits `sql` into [`Chunk`]s, dropping empty ones.
///
/// Comments before a statement stay in its text; a comment with no statement after it is dropped.
pub(super) fn split(sql: &str) -> Vec<Chunk> {
    let chars: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut line = 1usize;
    let mut start: Option<usize> = None;
    let mut i = 0;
    let push = |cur: &mut String, start: &mut Option<usize>, out: &mut Vec<Chunk>| {
        if let Some(first_line) = start.take() {
            let text = cur.trim().to_string();
            if !text.is_empty() {
                out.push(Chunk {
                    text,
                    line: first_line,
                });
            }
        }
        cur.clear();
    };
    let mut at_line_start = true;
    while i < chars.len() {
        let current = chars[i];
        if at_line_start {
            let rest: String = chars[i..].iter().take_while(|c| **c != '\n').collect();
            if rest.trim().eq_ignore_ascii_case("go") {
                push(&mut cur, &mut start, &mut out);
                i += rest.chars().count();
                continue;
            }
        }
        at_line_start = false;
        let next = chars.get(i + 1).copied();
        let take_until = |cur: &mut String, i: &mut usize, line: &mut usize, end: &str| {
            let end: Vec<char> = end.chars().collect();
            while *i < chars.len() {
                if chars[*i..].starts_with(&end) {
                    cur.extend(&end);
                    *i += end.len();
                    return;
                }
                if chars[*i] == '\n' {
                    *line += 1;
                }
                cur.push(chars[*i]);
                *i += 1;
            }
        };
        match current {
            '-' if next == Some('-') => {
                while i < chars.len() && chars[i] != '\n' {
                    cur.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            '/' if next == Some('*') => {
                cur.push_str("/*");
                i += 2;
                take_until(&mut cur, &mut i, &mut line, "*/");
                continue;
            }
            '\'' | '"' | '`' | '[' => {
                start.get_or_insert(line);
                let close = if current == '[' { ']' } else { current };
                cur.push(current);
                i += 1;
                take_until(&mut cur, &mut i, &mut line, &close.to_string());
                continue;
            }
            '$' => {
                let tag: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || **c == '_')
                    .collect();
                if chars.get(i + 1 + tag.chars().count()) == Some(&'$') {
                    start.get_or_insert(line);
                    let delim = format!("${tag}$");
                    cur.push_str(&delim);
                    i += delim.chars().count();
                    take_until(&mut cur, &mut i, &mut line, &delim);
                    continue;
                }
            }
            ';' => {
                push(&mut cur, &mut start, &mut out);
                i += 1;
                continue;
            }
            '\n' => {
                line += 1;
                at_line_start = true;
            }
            _ => {}
        }
        if !current.is_whitespace() {
            start.get_or_insert(line);
        }
        cur.push(current);
        i += 1;
    }
    push(&mut cur, &mut start, &mut out);
    out
}

/// First one or two words of a statement, upper-cased and skipping comments, for warnings such as `CREATE VIEW`.
pub(super) fn keyword_of(text: &str) -> String {
    let mut text = text.trim_start();
    while let Some(rest) = text.strip_prefix("/*") {
        text = rest
            .split_once("*/")
            .map(|x| x.1)
            .unwrap_or("")
            .trim_start();
    }
    let words: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("--") && !l.is_empty())
        .flat_map(|l| l.split_whitespace())
        .take(2)
        .collect();
    words.join(" ").to_uppercase()
}

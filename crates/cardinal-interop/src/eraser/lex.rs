use cardinal_i18n::tr;

use crate::dsl::ParseError;

/// One statement of Eraser text, with the statements of its `{ }` block when it opens one.
pub(super) struct Node {
    /// Line number from 1.
    pub(super) number: usize,
    pub(super) text: String,
    pub(super) body: Option<Vec<Node>>,
}

/// A piece of a line: a statement, the header of a block it opens, or the end of a block.
enum Piece {
    Line(String),
    Open(String),
    Close,
}

/// Where a scan of a line stands: inside quotes, and how deep inside `[ ]`.
#[derive(Default)]
struct Scan {
    quoted: bool,
    escaped: bool,
    depth: usize,
}

impl Scan {
    /// Moves past `c` and says whether it stood outside quotes and brackets.
    fn step(&mut self, c: char) -> bool {
        if self.quoted {
            match (self.escaped, c) {
                (true, _) => self.escaped = false,
                (false, '\\') => self.escaped = true,
                (false, '"') => self.quoted = false,
                _ => {}
            }
            return false;
        }
        match c {
            '"' => self.quoted = true,
            '[' => self.depth += 1,
            ']' => self.depth = self.depth.saturating_sub(1),
            _ => return self.depth == 0,
        }
        false
    }
}

/// The pieces of one line, past its `//` comment.
fn pieces(line: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut scan = Scan::default();
    let mut start = 0;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !scan.step(c) {
            continue;
        }
        let rest = line.get(start..i).unwrap_or("").trim();
        match c {
            '/' if chars.peek().is_some_and(|(_, next)| *next == '/') => {
                if !rest.is_empty() {
                    out.push(Piece::Line(rest.to_string()));
                }
                return out;
            }
            '{' => {
                out.push(Piece::Open(rest.to_string()));
                start = i + 1;
            }
            '}' => {
                if !rest.is_empty() {
                    out.push(Piece::Line(rest.to_string()));
                }
                out.push(Piece::Close);
                start = i + 1;
            }
            _ => {}
        }
    }
    let rest = line.get(start..).unwrap_or("").trim();
    if !rest.is_empty() {
        out.push(Piece::Line(rest.to_string()));
    }
    out
}

/// The statements of Eraser `text` as a tree of blocks. A `}` with no block to close, and a block left open at the
/// end, are reported in `warnings`.
pub(super) fn tree(text: &str, warnings: &mut Vec<ParseError>) -> Vec<Node> {
    let mut stack: Vec<Node> = vec![Node {
        number: 0,
        text: String::new(),
        body: Some(Vec::new()),
    }];
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let number = i + 1;
        for piece in pieces(line) {
            match piece {
                Piece::Line(text) => push(
                    &mut stack,
                    Node {
                        number,
                        text,
                        body: None,
                    },
                ),
                Piece::Open(text) => stack.push(Node {
                    number,
                    text,
                    body: Some(Vec::new()),
                }),
                Piece::Close if stack.len() > 1 => {
                    if let Some(done) = stack.pop() {
                        push(&mut stack, done);
                    }
                }
                Piece::Close => warnings.push(ParseError::new(
                    number,
                    1,
                    tr!("interop.eraser.unmatched_brace"),
                )),
            }
        }
    }
    while stack.len() > 1 {
        let Some(done) = stack.pop() else { break };
        warnings.push(ParseError::new(
            done.number,
            1,
            tr!("interop.eraser.unclosed_block", line = done.text),
        ));
        push(&mut stack, done);
    }
    stack.pop().and_then(|root| root.body).unwrap_or_default()
}

fn push(stack: &mut [Node], node: Node) {
    if let Some(body) = stack.last_mut().and_then(|n| n.body.as_mut()) {
        body.push(node);
    }
}

/// Byte offsets of the characters of `text` that stand outside quotes and brackets.
fn outside(text: &str) -> Vec<(usize, char)> {
    let mut scan = Scan::default();
    text.char_indices().filter(|(_, c)| scan.step(*c)).collect()
}

/// Splits `text` at every `separator` outside quotes and brackets.
pub(super) fn split(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, c) in outside(text) {
        if c == separator {
            parts.push(text.get(start..i).unwrap_or(""));
            start = i + c.len_utf8();
        }
    }
    parts.push(text.get(start..).unwrap_or(""));
    parts
}

/// Splits `text` at its first `separator` outside quotes and brackets.
pub(super) fn split_once(text: &str, separator: char) -> Option<(&str, &str)> {
    let (i, _) = outside(text).into_iter().find(|(_, c)| *c == separator)?;
    Some((text.get(..i)?, text.get(i + separator.len_utf8()..)?))
}

/// Splits `name [props] rest` into the text before the properties, the text inside the brackets and the rest.
pub(super) fn bracketed(text: &str) -> (&str, Option<&str>, &str) {
    let mut scan = Scan::default();
    let mut open = None;
    for (i, c) in text.char_indices() {
        let quoted = scan.quoted;
        scan.step(c);
        match (c, quoted, open) {
            ('[', false, None) if scan.depth == 1 => open = Some(i),
            (']', false, Some(at)) if scan.depth == 0 => {
                return (
                    text.get(..at).unwrap_or(""),
                    text.get(at + 1..i),
                    text.get(i + 1..).unwrap_or(""),
                );
            }
            _ => {}
        }
    }
    match open {
        Some(at) => (
            text.get(..at).unwrap_or(""),
            None,
            text.get(at..).unwrap_or(""),
        ),
        None => (text, None, ""),
    }
}

/// The `key: value` pairs inside a property list, values unquoted.
pub(super) fn props(inner: &str) -> Vec<(String, String)> {
    split(inner, ',')
        .into_iter()
        .filter_map(|pair| {
            let (key, value) = split_once(pair, ':')?;
            let key = key.trim();
            (!key.is_empty()).then(|| (key.to_string(), unquote(value)))
        })
        .collect()
}

/// `text` trimmed, with its quotes taken off and `\n` made a line break.
pub(super) fn unquote(text: &str) -> String {
    let text = text.trim();
    let Some(inner) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else {
        return text.to_string();
    };
    inner.replace("\\n", "\n").replace("\\\"", "\"")
}

/// A name in a statement, with the properties written right after it.
pub(super) struct Named {
    /// The name as written, quotes included.
    pub(super) raw: String,
    pub(super) props: Vec<(String, String)>,
}

impl Named {
    pub(super) fn name(&self) -> String {
        unquote(&self.raw)
    }
}

/// A connection statement: groups of names separated by connectors, and the label and properties after `:`.
pub(super) struct Connection {
    pub(super) stops: Vec<Vec<Named>>,
    pub(super) connectors: Vec<String>,
    pub(super) label: String,
    pub(super) props: Vec<(String, String)>,
}

/// What a statement that is not a keyword says.
pub(super) enum Statement {
    /// Names declared, with their properties.
    Names(Vec<Named>),
    Connection(Connection),
}

/// Every connector, as Eraser spells them.
pub(super) const CONNECTORS: &[&str] = &["<-->", "<--", "-->", "<>", "--", ">", "<", "-"];

/// The connectors of `text`, outside quotes and brackets, as byte ranges. A `-` or `--` is a connector only between
/// spaces, so names such as `web-01` keep theirs. `None` when a run of `<`, `>` and `-` is no connector.
fn connectors(text: &str) -> Option<Vec<(usize, usize)>> {
    let marks: Vec<(usize, char)> = outside(text);
    let mut found = Vec::new();
    let mut k = 0;
    while let Some(&(start, c)) = marks.get(k) {
        if !matches!(c, '<' | '>' | '-') {
            k += 1;
            continue;
        }
        let mut end = start;
        let mut j = k;
        while let Some(&(at, next)) = marks.get(j) {
            if !matches!(next, '<' | '>' | '-') || at != end {
                break;
            }
            end = at + 1;
            j += 1;
        }
        k = j;
        let run = text.get(start..end).unwrap_or("");
        let spaced = text
            .get(..start)
            .is_some_and(|t| t.ends_with(char::is_whitespace))
            && text
                .get(end..)
                .is_some_and(|t| t.starts_with(char::is_whitespace));
        if !run.contains(['<', '>']) && !spaced {
            continue;
        }
        if !CONNECTORS.contains(&run) {
            return None;
        }
        found.push((start, end));
    }
    Some(found)
}

/// The names of a comma-separated list, each with its properties; `None` when one is empty or has text after
/// its properties.
fn names(text: &str) -> Option<Vec<Named>> {
    split(text, ',')
        .into_iter()
        .map(|part| {
            let (name, props, rest) = bracketed(part);
            let raw = name.trim();
            (!raw.is_empty() && rest.trim().is_empty()).then(|| Named {
                raw: raw.to_string(),
                props: props.map(self::props).unwrap_or_default(),
            })
        })
        .collect()
}

/// Reads a declaration or a connection; `None` when `text` is neither.
pub(super) fn statement(text: &str) -> Option<Statement> {
    let (left, after) = match split_once(text, ':') {
        Some((left, after)) => (left, Some(after)),
        None => (text, None),
    };
    let found = connectors(left)?;
    if found.is_empty() {
        return match after {
            None => names(text).map(Statement::Names),
            Some(_) => None,
        };
    }
    let mut stops = Vec::new();
    let mut operators = Vec::new();
    let mut start = 0;
    for (from, to) in found {
        stops.push(names(left.get(start..from)?)?);
        operators.push(left.get(from..to)?.to_string());
        start = to;
    }
    stops.push(names(left.get(start..)?)?);
    let (label, props, rest) = bracketed(after.unwrap_or(""));
    if !rest.trim().is_empty() {
        return None;
    }
    Some(Statement::Connection(Connection {
        stops,
        connectors: operators,
        label: unquote(label),
        props: props.map(self::props).unwrap_or_default(),
    }))
}

/// The first word of `text` and what follows it, trimmed.
pub(super) fn keyword(text: &str) -> (&str, &str) {
    let text = text.trim();
    match text.split_once(char::is_whitespace) {
        Some((word, rest)) => (word, rest.trim()),
        None => (text, ""),
    }
}

/// The words of `text`, split at spaces outside quotes.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut scan = Scan::default();
    let mut start = None;
    for (i, c) in text.char_indices() {
        let quoted = scan.quoted;
        scan.step(c);
        let space = c.is_whitespace() && !quoted && !scan.quoted;
        match (space, start) {
            (true, Some(from)) => {
                out.push(unquote(text.get(from..i).unwrap_or("")));
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
    }
    if let Some(from) = start {
        out.push(unquote(text.get(from..).unwrap_or("")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyphens_inside_names_are_not_connectors() {
        let Some(Statement::Connection(connection)) =
            statement("web-01 > db-main: GET [color: red]")
        else {
            panic!("a connection");
        };
        assert_eq!(connection.stops[0][0].name(), "web-01");
        assert_eq!(connection.stops[1][0].name(), "db-main");
        assert_eq!(connection.connectors, [">"]);
        assert_eq!(connection.label, "GET");
        assert_eq!(connection.props, [("color".into(), "red".into())]);
    }

    #[test]
    fn brackets_and_quotes_hide_braces_and_comments() {
        let mut warnings = Vec::new();
        let nodes = tree(
            "\"a{b}\" [link: \"https://x.io\"] { // c\n  x\n}\n",
            &mut warnings,
        );
        assert!(warnings.is_empty());
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].text, "\"a{b}\" [link: \"https://x.io\"]");
        assert_eq!(nodes[0].body.as_ref().map(Vec::len), Some(1));
    }
}

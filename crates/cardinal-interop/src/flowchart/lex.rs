use super::FORMS;

/// An edge operator read between two nodes.
pub(super) struct Op {
    pub(super) dashed: bool,
    /// A head at the start node (`<--`, `o--`, `x--`).
    pub(super) tail: bool,
    /// A head at the end node.
    pub(super) head: bool,
    /// How the start end is drawn when it has a head: `<` an arrowhead, `o` a circle, `x` a cross.
    pub(super) tail_mark: char,
    /// How the end node's head is drawn: `>`, `o` or `x`.
    pub(super) head_mark: char,
    /// `==`: a thick link.
    pub(super) thick: bool,
    pub(super) label: String,
    /// `~~~`: a layout-only link Mermaid does not draw.
    pub(super) invisible: bool,
}

/// Characters an edge body is made of: solid `-`, thick `=` and dotted `.`.
fn is_body(character: char) -> bool {
    matches!(character, '-' | '=' | '.')
}

/// Splits a node id off the start of `text`. A `-` belongs to the id only when a letter, digit or `_` follows it.
pub(super) fn id(text: &str) -> (&str, &str) {
    let mut end = 0;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    for (i, character) in text.char_indices() {
        let dash_in_id = character == '-' && text[i + 1..].chars().next().is_some_and(word);
        if !(word(character) || dash_in_id) {
            break;
        }
        end = i + character.len_utf8();
    }
    text.split_at(end)
}

/// Reads the `{ key: value, ... }` properties of a modern `id@{ ... }` declaration at the start of `text`.
///
/// Values may be quoted, in which case they may hold commas and braces. Returns the pairs and the text after `}`.
pub(super) fn props(text: &str) -> Option<(Vec<(String, String)>, &str)> {
    let inner = text.strip_prefix('{')?;
    let mut quoted = false;
    let end = inner.char_indices().find_map(|(i, c)| match c {
        '"' => {
            quoted = !quoted;
            None
        }
        '}' if !quoted => Some(i),
        _ => None,
    })?;
    let mut pairs = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut fields = Vec::new();
    for c in inner[..end].chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                field.push(c);
            }
            ',' if !in_quotes => fields.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    fields.push(field);
    for field in fields {
        if let Some((key, value)) = field.split_once(':') {
            pairs.push((key.trim().to_string(), decode(value, false)));
        }
    }
    Some((pairs, &inner[end + 1..]))
}

/// Index into [`FORMS`] of the bracket form that stands for the modern shape `name`; unknown names read as a rectangle.
pub(super) fn modern_form(name: &str) -> usize {
    let (open, close) = match name {
        "rounded" | "event" => ("(", ")"),
        "stadium" | "terminal" | "pill" => ("([", "])"),
        "fr-rect" | "subproc" | "subprocess" | "subroutine" | "framed-rectangle" => ("[[", "]]"),
        "cyl" | "cylinder" | "database" | "db" => ("[(", ")]"),
        "circle" | "circ" | "sm-circ" | "small-circle" | "start" | "f-circ" | "filled-circle"
        | "fr-circ" | "framed-circle" | "stop" => ("((", "))"),
        "dbl-circ" | "double-circle" => ("(((", ")))"),
        "diam" | "diamond" | "decision" | "question" => ("{", "}"),
        "hex" | "hexagon" | "prepare" => ("{{", "}}"),
        "cloud" => (">", "]"),
        "lean-r" | "parallelogram" | "in-out" => ("[/", "/]"),
        "lean-l" | "out-in" => ("[\\", "\\]"),
        "trap-t" | "trap-b" | "trapezoid" | "manual" => ("[\\", "/]"),
        _ => ("[", "]"),
    };
    FORMS
        .iter()
        .position(|f| f.open == open && f.close == close)
        .unwrap_or(0)
}

/// Reads a bracketed label at the start of `text`: `(label, form index, rest)`.
///
/// Longer openers win (`((` over `(`); among forms sharing an opener, the closer found first wins. An
/// unquoted label may not contain the last character of its own closer.
pub(super) fn shape(text: &str) -> Option<(String, usize, &str)> {
    let mut opens: Vec<&str> = FORMS.iter().map(|f| f.open).collect();
    opens.sort_by_key(|o| std::cmp::Reverse(o.len()));
    opens.dedup();
    for open in opens.into_iter().filter(|o| text.starts_with(*o)) {
        let inner = &text[open.len()..];
        let best = FORMS
            .iter()
            .enumerate()
            .filter(|(_, f)| f.open == open)
            .filter_map(|(i, f)| closed(inner, f.close).map(|(lab, end)| (end, i, lab)))
            .min_by_key(|(end, i, _)| (*end, *i));
        if let Some((end, i, lab)) = best {
            return Some((lab, i, &inner[end..]));
        }
    }
    None
}

/// Finds `close` after a label at the start of `inner`: the decoded label and the byte offset past `close`.
fn closed(inner: &str, close: &str) -> Option<(String, usize)> {
    let lead = inner.len() - inner.trim_start().len();
    if let Some(text) = inner[lead..].strip_prefix('"') {
        let qend = text.find('"')?;
        let after = &text[qend + 1..];
        let gap = after.len() - after.trim_start().len();
        if !after[gap..].starts_with(close) {
            return None;
        }
        let end = inner.len() - after.len() + gap + close.len();
        return Some((decode(&text[..qend], true), end));
    }
    let at = inner.find(close)?;
    let raw = &inner[..at];
    let last = close.chars().last()?;
    if raw.contains(last) {
        return None;
    }
    Some((decode(raw, false), at + close.len()))
}

/// Splits the `id@` that names an edge off the front of its operator, as in `e1@-->`.
pub(super) fn split_edge_id(input: &str) -> (Option<&str>, &str) {
    let (name, rest) = id(input);
    match rest.strip_prefix('@') {
        Some(after) if !name.is_empty() && !after.starts_with('{') => (Some(name), after),
        _ => (None, input),
    }
}

/// Reads an edge operator, with its `|label|` or `-- label -->` text, at the start of `input`.
pub(super) fn op(input: &str) -> Option<(Op, &str)> {
    if let Some(remaining) = input.strip_prefix("~~~") {
        let invisible = Op {
            dashed: false,
            tail: false,
            head: false,
            tail_mark: '<',
            head_mark: '>',
            thick: false,
            label: String::new(),
            invisible: true,
        };
        return Some((invisible, remaining.trim_start_matches('~')));
    }
    let mut remaining = input;
    let marked = |candidate: &str| {
        let mut chars = candidate.chars();
        matches!(chars.next(), Some('o' | 'x')) && chars.next().is_some_and(is_body)
    };
    let tail = remaining.starts_with('<') || marked(remaining);
    let tail_mark = match remaining.chars().next() {
        Some(mark @ ('o' | 'x')) if tail => mark,
        _ => '<',
    };
    if tail {
        remaining = &remaining[1..];
    }
    let body_len = remaining
        .find(|c: char| !is_body(c))
        .unwrap_or(remaining.len());
    let body = &remaining[..body_len];
    if body.len() < 2 {
        return None;
    }
    remaining = &remaining[body_len..];
    let (mut head, mut head_mark, rest) = end_head(remaining);
    remaining = rest;
    let mut label = String::new();
    let closer = match body {
        "--" => Some("--"),
        "-." => Some(".-"),
        "==" => Some("=="),
        _ => None,
    };
    let texty = !head && remaining.starts_with(char::is_whitespace);
    if let Some(at) = closer.filter(|_| texty).and_then(|c| remaining.find(c)) {
        label = decode(remaining[..at].trim(), false);
        let after = &remaining[at..];
        let body_end = after.find(|c: char| !is_body(c)).unwrap_or(after.len());
        (head, head_mark, remaining) = end_head(&after[body_end..]);
    }
    let text = remaining.trim_start();
    if let Some(after_bar) = text.strip_prefix('|') {
        let close = after_bar.find('|')?;
        label = decode(after_bar[..close].trim(), false);
        remaining = &after_bar[close + 1..];
    }
    let op = Op {
        dashed: body.contains('.'),
        tail,
        head,
        tail_mark,
        head_mark,
        thick: body.contains('='),
        label,
        invisible: false,
    };
    Some((op, remaining))
}

/// Reads the head closing an edge body: `>`, or `o` / `x` when no id character follows. Returns whether there is
/// one, its character (`>` when there is none) and the rest.
fn end_head(text: &str) -> (bool, char, &str) {
    if let Some(rest) = text.strip_prefix('>') {
        return (true, '>', rest);
    }
    let mut chars = text.chars();
    let mark = chars.next().filter(|c| matches!(c, 'o' | 'x'));
    let alone = chars.next().is_none_or(|n| n.is_whitespace() || n == '|');
    match mark {
        Some(mark) if alone => (true, mark, &text[1..]),
        _ => (false, '>', text),
    }
}

/// Turns label text back into plain text: quotes, Markdown backticks, `<br>` and `#code;` entities.
///
/// `quoted` labels keep their spaces; unquoted ones are trimmed and lose a surrounding pair of quotes.
pub(super) fn decode(raw: &str, quoted: bool) -> String {
    let mut label = raw;
    if !quoted {
        label = label.trim();
        if label.len() >= 2 && label.starts_with('"') && label.ends_with('"') {
            label = &label[1..label.len() - 1];
        }
    }
    if label.len() >= 2 && label.starts_with('`') && label.ends_with('`') {
        label = &label[1..label.len() - 1];
    }
    if !label.is_empty() && label.trim().is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(label.len());
    let mut rest = label;
    while let Some(i) = rest.find(['<', '#']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let (text, used) = token(rest);
        out.push_str(&text);
        rest = &rest[used..];
    }
    out.push_str(rest);
    out
}

/// Decodes one `<br>` variant or `#name;` / `#123;` entity at the start of `text`, or passes one character through.
fn token(text: &str) -> (String, usize) {
    for br in ["<br>", "<br/>", "<br />"] {
        if text.len() >= br.len() && text[..br.len()].eq_ignore_ascii_case(br) {
            return ("\n".into(), br.len());
        }
    }
    let first = text.chars().next().map_or(1, char::len_utf8);
    let Some(end) = text.find(';').filter(|e| *e > 1 && text.starts_with('#')) else {
        return (text[..first].to_string(), first);
    };
    let name = &text[1..end];
    let named = match name {
        "quot" => Some('"'),
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        _ => None,
    };
    let decoded = named.or_else(|| name.parse::<u32>().ok().and_then(char::from_u32));
    match decoded {
        Some(character) => (character.to_string(), end + 1),
        None => (text[..first].to_string(), first),
    }
}

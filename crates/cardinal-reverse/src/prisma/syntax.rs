//! Data types and string helpers for the Prisma parser.
//!
//! Attributes are kept as raw text split at top level: values such as
//! `dbgenerated("now()")` or `[a, b]` are not interpreted here.

/// One attribute argument; `key` is `None` for positional ones.
#[derive(Clone, Debug, Default)]
pub(super) struct Arg {
    pub(super) key: Option<String>,
    pub(super) value: String,
}

/// An attribute such as `@id`, `@@unique([a, b])` or `@db.VarChar(50)`; `name` has no leading `@`.
#[derive(Clone, Debug, Default)]
pub(super) struct Attr {
    pub(super) name: String,
    pub(super) args: Vec<Arg>,
}

impl Attr {
    /// Value of the argument called `key`, or else the `pos`-th positional argument when `pos` is given.
    pub(super) fn arg(&self, key: &str, pos: Option<usize>) -> Option<&str> {
        self.args
            .iter()
            .find(|a| a.key.as_deref() == Some(key))
            .or_else(|| pos.and_then(|p| self.args.iter().filter(|a| a.key.is_none()).nth(p)))
            .map(|a| a.value.as_str())
    }
}

/// A model field.
#[derive(Clone, Debug)]
pub(super) struct PField {
    pub(super) name: String,
    /// Type as written, without the `?` and `[]` markers.
    pub(super) ty: String,
    /// Marked `?`.
    pub(super) optional: bool,
    /// Marked `[]`.
    pub(super) list: bool,
    pub(super) attrs: Vec<Attr>,
    /// Text of the `///` lines above it.
    pub(super) doc: String,
    /// 1-based source line.
    pub(super) line: usize,
}

impl PField {
    pub(super) fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }
    /// Column name: the `@map` value when present, else the field name.
    pub(super) fn db_name(&self) -> String {
        self.attr("map")
            .and_then(|a| a.arg("name", Some(0)))
            .map(unquote)
            .unwrap_or_else(|| self.name.clone())
    }
}

/// A `model` block.
#[derive(Clone, Debug)]
pub(super) struct PModel {
    pub(super) name: String,
    pub(super) fields: Vec<PField>,
    /// Block-level attributes (`@@id`, `@@unique`, `@@map`).
    pub(super) block: Vec<Attr>,
    pub(super) doc: String,
    /// Source file name; empty for text imported without a name.
    pub(super) file: String,
    /// Declared in Prisma 8 syntax.
    pub(super) next: bool,
}

impl PModel {
    /// Table name: the `@@map` value when present, else the model name.
    pub(super) fn db_name(&self) -> String {
        self.block
            .iter()
            .find(|a| a.name == "map")
            .and_then(|a| a.arg("name", Some(0)))
            .map(unquote)
            .unwrap_or_else(|| self.name.clone())
    }
    pub(super) fn field(&self, name: &str) -> Option<&PField> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// An `enum` block.
#[derive(Clone, Debug)]
pub(super) struct PEnum {
    pub(super) name: String,
    pub(super) values: Vec<String>,
    /// Member names, parallel to `values`, which `@default` refers to.
    pub(super) members: Vec<String>,
    /// Source file name; empty for text imported without a name.
    pub(super) file: String,
}

/// Prefixes `message` with the name of the file it comes from; text imported without a name is returned as is.
pub(super) fn located(file: &str, message: impl Into<String>) -> String {
    let message = message.into();
    if file.is_empty() {
        message
    } else {
        format!("{file}: {message}")
    }
}

/// Removes surrounding double quotes and unescapes `\"`; other text is only trimmed.
pub(super) fn unquote(raw: &str) -> String {
    let text = raw.trim();
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        text[1..text.len() - 1].replace("\\\"", "\"")
    } else {
        text.to_string()
    }
}

/// Tracks the `"..."` strings and Prisma 8 backtick literals of a line, fed one character at a time.
#[derive(Default)]
pub(super) struct Quotes {
    open: Option<char>,
    escaped: bool,
}

impl Quotes {
    /// Whether `character` belongs to a literal, delimiters included.
    pub(super) fn covers(&mut self, character: char) -> bool {
        let Some(open) = self.open else {
            if matches!(character, '"' | '`') {
                self.open = Some(character);
            }
            return self.open.is_some();
        };
        if !self.escaped && character == open {
            self.open = None;
        }
        self.escaped = !self.escaped && character == '\\';
        true
    }

    /// Whether a literal is still open.
    pub(super) fn open(&self) -> bool {
        self.open.is_some()
    }
}

/// Splits `text` where `sep` matches at nesting depth zero, outside string literals; parts are trimmed and empty ones dropped.
pub(super) fn split_top(text: &str, sep: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quotes = Quotes::default();
    for character in text.chars() {
        match character {
            _ if quotes.covers(character) => cur.push(character),
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(character);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(character);
            }
            _ if depth == 0 && sep(character) => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(character),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Cuts a trailing `//` comment, ignoring `//` inside literals.
pub(super) fn strip_comment(line: &str) -> &str {
    let mut quotes = Quotes::default();
    let mut chars = line.char_indices().peekable();
    while let Some((i, character)) = chars.next() {
        if !quotes.covers(character) && character == '/' && matches!(chars.peek(), Some((_, '/'))) {
            return line.get(..i).unwrap_or(line);
        }
    }
    line
}

/// How many `(` and `[` of `code` are still open, not counting those inside literals.
pub(super) fn open_brackets(code: &str) -> i64 {
    let mut quotes = Quotes::default();
    code.chars()
        .filter(|c| !quotes.covers(*c))
        .map(|c| match c {
            '(' | '[' => 1,
            ')' | ']' => -1,
            _ => 0,
        })
        .sum()
}

/// Parses `@name(args)`; an argument is named only when it has the shape `ident: value`.
pub(super) fn parse_attr(tok: &str) -> Attr {
    let tok = tok.trim_start_matches('@');
    let (name, args) = match tok.find('(') {
        Some(paren) if tok.ends_with(')') => (&tok[..paren], &tok[paren + 1..tok.len() - 1]),
        _ => (tok, ""),
    };
    let args = split_top(args, |c| c == ',')
        .into_iter()
        .map(|a| {
            let parts = split_top(&a, |c| c == ':');
            if parts.len() == 2 && parts[0].chars().all(|c| c.is_alphanumeric() || c == '_') {
                Arg {
                    key: Some(parts[0].clone()),
                    value: parts[1].clone(),
                }
            } else {
                Arg {
                    key: None,
                    value: a,
                }
            }
        })
        .collect();
    Attr {
        name: name.trim().to_string(),
        args,
    }
}

/// Items of a Prisma list such as `[a, b(sort: Desc)]`, with argument lists removed.
pub(super) fn list_items(v: &str) -> Vec<String> {
    let v = v.trim().trim_start_matches('[').trim_end_matches(']');
    split_top(v, |c| c == ',')
        .into_iter()
        .map(|s| s.split('(').next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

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
    /// The field attribute called `name`.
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
    /// The field called `name`.
    pub(super) fn field(&self, name: &str) -> Option<&PField> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// An `enum` block.
#[derive(Clone, Debug)]
pub(super) struct PEnum {
    pub(super) name: String,
    pub(super) values: Vec<String>,
}

/// Removes surrounding double quotes and unescapes `\"`; other text is only trimmed.
pub(super) fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].replace("\\\"", "\"")
    } else {
        s.to_string()
    }
}

/// Splits `s` where `sep` matches at nesting depth zero, outside string literals; parts are trimmed and empty ones dropped.
pub(super) fn split_top(s: &str, sep: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut depth, mut quote) = (0i32, false);
    let mut prev = '\0';
    for c in s.chars() {
        match c {
            _ if quote => {
                cur.push(c);
                if c == '"' && prev != '\\' {
                    quote = false;
                }
            }
            '"' => {
                quote = true;
                cur.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(c);
            }
            _ if depth == 0 && sep(c) => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
        prev = c;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Cuts a trailing `//` comment, ignoring `//` inside double quotes.
pub(super) fn strip_comment(line: &str) -> &str {
    let mut quote = false;
    let b = line.as_bytes();
    for i in 0..b.len() {
        match b[i] {
            b'"' => quote = !quote,
            b'/' if !quote && b.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Parses `@name(args)`; an argument is named only when it has the shape `ident: value`.
pub(super) fn parse_attr(tok: &str) -> Attr {
    let tok = tok.trim_start_matches('@');
    let (name, args) = match tok.find('(') {
        Some(p) if tok.ends_with(')') => (&tok[..p], &tok[p + 1..tok.len() - 1]),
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

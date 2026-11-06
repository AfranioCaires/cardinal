//! Small string helpers shared by the exporters: identifier sanitizing, unique naming,
//! crow's-foot markers and escaping.

use std::collections::{HashMap, HashSet};

use cardinal_core::Card;

/// Turns `s` into an ASCII identifier: accents are folded, other characters become `_`
/// and edge underscores are trimmed.
///
/// Never returns an empty string (falls back to `x`) and never starts with a digit
/// (a `_` is prepended), so the result is valid in SQL, DBML, Prisma and Mermaid.
pub(crate) fn ascii_ident(s: &str) -> String {
    let mut out = cardinal_core::convert::sanitize(s)
        .trim_matches('_')
        .to_string();
    if out.is_empty() {
        out = "x".into();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// Hands out unique names within one output scope, suffixing collisions with `2`, `3`, ...
///
/// With [`Namer::fold`] set, uniqueness is case-insensitive.
#[derive(Default)]
pub(crate) struct Namer {
    used: HashSet<String>,
    /// /// Compare names case-insensitively when checking for collisions.
    pub fold: bool,
}

impl Namer {
    /// Creates a case-insensitive namer.
    pub fn folding() -> Self {
        Self {
            used: HashSet::new(),
            fold: true,
        }
    }
    /// Returns `base`, or `base2`, `base3`, ... for the first variant not yet used, and records it.
    pub fn unique(&mut self, base: &str) -> String {
        let key = |s: &str, fold: bool| {
            if fold {
                s.to_lowercase()
            } else {
                s.to_string()
            }
        };
        let mut name = base.to_string();
        let mut n = 1;
        while self.used.contains(&key(&name, self.fold)) {
            n += 1;
            name = format!("{base}{n}");
        }
        self.used.insert(key(&name, self.fold));
        name
    }
    /// Marks `s` as used without returning it, so later [`Namer::unique`] calls avoid it.
    pub fn reserve(&mut self, s: &str) {
        let k = if self.fold {
            s.to_lowercase()
        } else {
            s.to_string()
        };
        self.used.insert(k);
    }
}

/// Maps each element id to a unique ASCII identifier derived from its name, in iteration order.
///
/// The first element with a given sanitized name keeps it; later ones get numeric suffixes.
pub(crate) fn ident_map<'a>(
    names: impl Iterator<Item = (cardinal_core::ElementId, &'a str)>,
) -> HashMap<cardinal_core::ElementId, String> {
    let mut namer = Namer::default();
    names
        .map(|(id, n)| (id, namer.unique(&ascii_ident(n))))
        .collect()
}

/// Mermaid crow's-foot marker for the left end of a relationship line (`|o`, `||`, `}o`, `}|`).
pub(crate) fn crow_left(c: Card) -> &'static str {
    match c {
        Card::ZeroOne => "|o",
        Card::OneOne => "||",
        Card::ZeroMany => "}o",
        Card::OneMany => "}|",
    }
}

/// Mermaid crow's-foot marker for the right end of a relationship line, the mirror of [`crow_left`].
pub(crate) fn crow_right(c: Card) -> &'static str {
    match c {
        Card::ZeroOne => "o|",
        Card::OneOne => "||",
        Card::ZeroMany => "o{",
        Card::OneMany => "|{",
    }
}

/// Makes `s` safe inside a double-quoted label: `"` becomes `'` and line breaks become spaces.
pub(crate) fn plain_quote(s: &str) -> String {
    s.replace('"', "'").replace(['\n', '\r'], " ")
}

/// Escapes `& < > " '` for HTML text and attribute values.
pub(crate) fn html_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idents() {
        assert_eq!(ascii_ident("Pessoa Física"), "Pessoa_Fisica");
        assert_eq!(ascii_ident("1º"), "_1");
        assert_eq!(ascii_ident("!!"), "x");
        let mut n = Namer::default();
        assert_eq!(n.unique("A"), "A");
        assert_eq!(n.unique("A"), "A2");
    }
}

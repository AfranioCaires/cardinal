//! Small string helpers shared by the exporters: identifier sanitizing, unique naming,
//! crow's-foot markers, quoting and title headers.

use std::collections::{HashMap, HashSet};

use cardinal_core::codec::unique_name;
use cardinal_core::Card;

/// Turns `text` into an ASCII identifier: accents are folded, other characters become `_`
/// and edge underscores are trimmed.
///
/// Never returns an empty string (falls back to `x`) and never starts with a digit
/// (a `_` is prepended), so the result is valid in SQL, DBML, Prisma and Mermaid.
pub(crate) fn ascii_ident(text: &str) -> String {
    let mut out = cardinal_core::convert::sanitize(text)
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
/// With [`Namer::fold`] set, uniqueness is case-insensitive; [`Namer::sep`] goes between a name and its number.
#[derive(Default)]
pub(crate) struct Namer {
    used: HashSet<String>,
    /// Compare names case-insensitively when checking for collisions.
    pub fold: bool,
    /// Text between a colliding name and its number.
    pub sep: &'static str,
}

impl Namer {
    /// Creates a case-insensitive namer.
    pub fn folding() -> Self {
        Self {
            fold: true,
            ..Self::default()
        }
    }

    /// Creates a namer that puts `sep` between a colliding name and its number.
    pub fn separated(sep: &'static str) -> Self {
        Self {
            sep,
            ..Self::default()
        }
    }

    fn key(&self, text: &str) -> String {
        match self.fold {
            true => text.to_lowercase(),
            false => text.to_string(),
        }
    }

    /// Returns `base`, or `base2`, `base3`, ... for the first variant not yet used, and records it.
    pub fn unique(&mut self, base: &str) -> String {
        let name = unique_name(base, self.sep, |n| self.used.contains(&self.key(n)));
        self.reserve(&name);
        name
    }

    /// Marks `name` as used without returning it, so later [`Namer::unique`] calls avoid it.
    pub fn reserve(&mut self, name: &str) {
        let text = self.key(name);
        self.used.insert(text);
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
pub(crate) fn crow_left(card: Card) -> &'static str {
    match card {
        Card::ZeroOne => "|o",
        Card::OneOne => "||",
        Card::ZeroMany => "}o",
        Card::OneMany => "}|",
    }
}

/// Mermaid crow's-foot marker for the right end of a relationship line, the mirror of [`crow_left`].
pub(crate) fn crow_right(card: Card) -> &'static str {
    match card {
        Card::ZeroOne => "o|",
        Card::OneOne => "||",
        Card::ZeroMany => "o{",
        Card::OneMany => "|{",
    }
}

/// Makes `text` safe inside a double-quoted label: `"` becomes `'` and line breaks become spaces.
pub(crate) fn plain_quote(text: &str) -> String {
    text.replace('"', "'").replace(['\n', '\r'], " ")
}

pub(crate) use cardinal_core::codec::one_line;

/// The front matter and directives that open the Mermaid text of `diagram`: its title and the configuration kept
/// from the text it was read from, with the sketch mode as `look: handDrawn`.
pub(crate) fn mermaid_title(diagram: &cardinal_core::Diagram) -> String {
    cardinal_core::extra::mermaid::write_preamble(&diagram.name, &diagram.extra)
}

/// The PlantUML `title` line, or nothing when `title` is blank.
pub(crate) fn plantuml_title(title: &str) -> String {
    match title.trim() {
        "" => String::new(),
        _ => format!("title {}\n", plain_quote(title)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idents() {
        assert_eq!(ascii_ident("Pessoa Física"), "Pessoa_Fisica");
        assert_eq!(ascii_ident("1º"), "_1");
        assert_eq!(ascii_ident("!!"), "x");
        let mut namer = Namer::default();
        assert_eq!(namer.unique("A"), "A");
        assert_eq!(namer.unique("A"), "A2");
    }
}

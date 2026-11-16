//! The free-text complement of a field: everything after its type, such as `NOT NULL`,
//! `DEFAULT x`, `AUTO_INCREMENT` or `GENERATED ... AS IDENTITY`.
//!
//! [`Complement`] is the one reader and writer of that text, so importers, validation rules
//! and SQL generators agree on what a complement says.

/// The recognised parts of a field's complement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Complement {
    /// `Some(true)` for `NOT NULL`, `Some(false)` for an explicit `NULL`, `None` when unspecified.
    pub not_null: Option<bool>,
    /// Expression after `DEFAULT`, verbatim (one token, so a parenthesised expression or quoted string stays whole).
    pub default: Option<String>,
    /// Set by `AUTO_INCREMENT`, `AUTOINCREMENT`, `IDENTITY[(...)]` or `GENERATED ... AS IDENTITY`.
    pub auto_increment: bool,
    /// Tokens that were not recognised, in order.
    pub rest: Vec<String>,
}

/// The type a column that references a key of type `ty` takes: the `SERIAL` family becomes its plain integer
/// (`SMALLSERIAL`/`SERIAL2` to `SMALLINT`, `SERIAL`/`SERIAL4` to `INTEGER`, `BIGSERIAL`/`SERIAL8` to `BIGINT`),
/// since only the key itself numbers rows. Any other type is returned unchanged.
///
/// # Examples
///
/// ```
/// use cardinal_core::model::referencing_type;
///
/// assert_eq!(referencing_type("bigserial"), "BIGINT");
/// assert_eq!(referencing_type("VARCHAR(10)"), "VARCHAR(10)");
/// ```
pub fn referencing_type(ty: &str) -> String {
    match ty.trim().to_ascii_uppercase().as_str() {
        "SMALLSERIAL" | "SERIAL2" => "SMALLINT".into(),
        "SERIAL" | "SERIAL4" => "INTEGER".into(),
        "BIGSERIAL" | "SERIAL8" => "BIGINT".into(),
        _ => ty.to_string(),
    }
}

/// Splits `text` on whitespace, keeping quoted strings and parenthesised groups as single tokens.
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for character in text.chars() {
        match quote {
            Some(open) => {
                cur.push(character);
                if character == open {
                    quote = None;
                }
            }
            None => match character {
                '\'' | '"' | '`' => {
                    quote = Some(character);
                    cur.push(character);
                }
                '[' => {
                    quote = Some(']');
                    cur.push(character);
                }
                '(' => {
                    depth += 1;
                    cur.push(character);
                }
                ')' => {
                    depth -= 1;
                    cur.push(character);
                }
                character if character.is_whitespace() && depth <= 0 => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                character => cur.push(character),
            },
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Complement {
    /// Parses the complement text, ignoring case for keywords.
    ///
    /// # Examples
    ///
    /// ```
    /// use cardinal_core::model::Complement;
    ///
    /// let c = Complement::parse("NOT NULL DEFAULT 0 CHECK (x > 0)");
    /// assert_eq!(c.not_null, Some(true));
    /// assert_eq!(c.default.as_deref(), Some("0"));
    /// assert!(!c.auto_increment);
    /// assert_eq!(c.rest, ["CHECK", "(x > 0)"]);
    /// ```
    pub fn parse(source: &str) -> Complement {
        let toks = tokens(source);
        let mut complement = Complement::default();
        let mut i = 0;
        let up = |i: usize| {
            toks.get(i)
                .map(|t| t.to_ascii_uppercase())
                .unwrap_or_default()
        };
        while i < toks.len() {
            let text = up(i);
            match text.as_str() {
                "NOT" if up(i + 1) == "NULL" => {
                    complement.not_null = Some(true);
                    i += 2;
                }
                "NULL" => {
                    complement.not_null = Some(false);
                    i += 1;
                }
                "DEFAULT" if i + 1 < toks.len() => {
                    complement.default = Some(toks[i + 1].clone());
                    i += 2;
                }
                _ => match auto_clause_len(&toks, i) {
                    Some(len) => {
                        complement.auto_increment = true;
                        i += len;
                    }
                    None => {
                        complement.rest.push(toks[i].clone());
                        i += 1;
                    }
                },
            }
        }
        complement
    }

    /// Removes the auto-increment clauses from `text` and returns the rest, so the generators can express them through the type instead (`SERIAL`, `AUTOINCREMENT`).
    ///
    /// Returns `text` trimmed when there is nothing to remove.
    pub fn strip_auto(text: &str) -> String {
        let complement = Complement::parse(text);
        if !complement.auto_increment {
            return text.trim().to_string();
        }
        let toks = tokens(text);
        let mut out = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            match auto_clause_len(&toks, i) {
                Some(len) => i += len,
                None => {
                    out.push(toks[i].clone());
                    i += 1;
                }
            }
        }
        out.join(" ")
    }

    /// Writes the complement as text: `NOT NULL` (or `NULL`), `DEFAULT x`, `AUTO_INCREMENT`, then the other clauses.
    ///
    /// Blank parts are left out, so the result is empty when nothing is set.
    ///
    /// # Examples
    ///
    /// ```
    /// use cardinal_core::model::Complement;
    ///
    /// let c = Complement {
    ///     not_null: Some(true),
    ///     default: Some("0".into()),
    ///     ..Complement::default()
    /// };
    /// assert_eq!(c.write(), "NOT NULL DEFAULT 0");
    /// ```
    pub fn write(&self) -> String {
        let null = self.not_null.map(|n| if n { "NOT NULL" } else { "NULL" });
        let default = self
            .default
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(|d| format!("DEFAULT {d}"));
        null.map(str::to_string)
            .into_iter()
            .chain(default)
            .chain(self.auto_increment.then(|| "AUTO_INCREMENT".to_string()))
            .chain(self.rest.iter().map(|r| r.trim().to_string()))
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Number of tokens in the auto-increment clause starting at `toks[i]`, or `None` when none starts there.
///
/// Recognises `AUTO_INCREMENT`, `AUTOINCREMENT`, `IDENTITY[(...)]` and
/// `GENERATED { ALWAYS | BY DEFAULT [ON NULL] } AS IDENTITY [(...)]`; a `GENERATED` that
/// reaches no `IDENTITY` within a few tokens is not an auto-increment clause.
fn auto_clause_len(toks: &[String], i: usize) -> Option<usize> {
    let up = |i: usize| {
        toks.get(i)
            .map(|t| t.to_ascii_uppercase())
            .unwrap_or_default()
    };
    let text = up(i);
    if matches!(
        text.as_str(),
        "AUTO_INCREMENT" | "AUTOINCREMENT" | "IDENTITY"
    ) || text.starts_with("IDENTITY(")
    {
        return Some(1);
    }
    if text != "GENERATED" {
        return None;
    }
    let mut j = i + 1;
    while j < toks.len() && !up(j).starts_with("IDENTITY") && j < i + 6 {
        j += 1;
    }
    if !up(j).starts_with("IDENTITY") {
        return None;
    }
    let paren = toks.get(j + 1).is_some_and(|t| t.starts_with('('));
    Some(j + 1 - i + usize::from(paren))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clauses_are_recognised_whatever_their_spelling() {
        let complement = Complement::parse("not null DEFAULT 'a b' CHECK (x IS NOT NULL)");
        assert_eq!(complement.not_null, Some(true));
        assert_eq!(complement.default.as_deref(), Some("'a b'"));
        assert_eq!(complement.rest, vec!["CHECK", "(x IS NOT NULL)"]);
        assert_eq!(Complement::parse("NULL").not_null, Some(false));
        assert_eq!(Complement::parse("CHECK (x IS NOT NULL)").not_null, None);
        assert_eq!(Complement::parse("DEFAULT 'NOT NULL'").not_null, None);
        assert!(Complement::parse("AUTO_INCREMENT").auto_increment);
        assert!(Complement::parse("IDENTITY(1,1) NOT NULL").auto_increment);
        assert!(Complement::parse("GENERATED BY DEFAULT AS IDENTITY").auto_increment);
        assert!(!Complement::parse("GENERATED ALWAYS AS (a + b) STORED").auto_increment);
    }

    #[test]
    fn auto_increment_can_be_stripped() {
        assert_eq!(
            Complement::strip_auto("NOT NULL AUTO_INCREMENT"),
            "NOT NULL"
        );
        assert_eq!(Complement::strip_auto("IDENTITY(1,1) NOT NULL"), "NOT NULL");
        assert_eq!(Complement::strip_auto("GENERATED ALWAYS AS IDENTITY"), "");
        assert_eq!(Complement::strip_auto("  DEFAULT 0 "), "DEFAULT 0");
    }

    #[test]
    fn written_text_reads_back_the_same() {
        let complement = Complement::parse("default now() null auto_increment CHECK (x > 0)");
        assert_eq!(
            complement.write(),
            "NULL DEFAULT now() AUTO_INCREMENT CHECK (x > 0)"
        );
        assert_eq!(Complement::parse(&complement.write()), complement);
        assert_eq!(Complement::default().write(), "");
    }
}

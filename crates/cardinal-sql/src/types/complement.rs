//! Parser for the free-text complement of a field.
//!
//! The complement holds everything after the type: `NOT NULL`, `DEFAULT x`,
//! `AUTO_INCREMENT`, `GENERATED ... AS IDENTITY`, and any other clause. [`Complement`]
//! extracts the parts the generators and the migration code need to reason about and
//! keeps the rest verbatim.

use serde::{Deserialize, Serialize};

/// The recognised parts of a field's complement.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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

/// Splits `s` on whitespace, keeping quoted strings and parenthesised groups as single tokens.
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' | '`' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '[' => {
                    quote = Some(']');
                    cur.push(c);
                }
                '(' => {
                    depth += 1;
                    cur.push(c);
                }
                ')' => {
                    depth -= 1;
                    cur.push(c);
                }
                c if c.is_whitespace() && depth <= 0 => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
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
    /// use cardinal_sql::Complement;
    ///
    /// let c = Complement::parse("NOT NULL DEFAULT 0 CHECK (x > 0)");
    /// assert_eq!(c.not_null, Some(true));
    /// assert_eq!(c.default.as_deref(), Some("0"));
    /// assert!(!c.auto_increment);
    /// assert_eq!(c.rest, ["CHECK", "(x > 0)"]);
    /// ```
    pub fn parse(s: &str) -> Complement {
        let toks = tokens(s);
        let mut c = Complement::default();
        let mut i = 0;
        let up = |i: usize| {
            toks.get(i)
                .map(|t| t.to_ascii_uppercase())
                .unwrap_or_default()
        };
        while i < toks.len() {
            let t = up(i);
            match t.as_str() {
                "NOT" if up(i + 1) == "NULL" => {
                    c.not_null = Some(true);
                    i += 2;
                }
                "NULL" => {
                    c.not_null = Some(false);
                    i += 1;
                }
                "DEFAULT" if i + 1 < toks.len() => {
                    c.default = Some(toks[i + 1].clone());
                    i += 2;
                }
                _ => match auto_clause_len(&toks, i) {
                    Some(n) => {
                        c.auto_increment = true;
                        i += n;
                    }
                    None => {
                        c.rest.push(toks[i].clone());
                        i += 1;
                    }
                },
            }
        }
        c
    }

    /// Removes the auto-increment clauses from `s` and returns the rest, so the generators can express them through the type instead (`SERIAL`, `AUTOINCREMENT`).
    ///
    /// Returns `s` trimmed when there is nothing to remove.
    pub fn strip_auto(s: &str) -> String {
        let c = Complement::parse(s);
        if !c.auto_increment {
            return s.trim().to_string();
        }
        let toks = tokens(s);
        let mut out = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            match auto_clause_len(&toks, i) {
                Some(n) => i += n,
                None => {
                    out.push(toks[i].clone());
                    i += 1;
                }
            }
        }
        out.join(" ")
    }

    /// Upper-cased form of [`Complement::rest`], used to compare unrecognised clauses between two versions of a field.
    pub(crate) fn rest_key(&self) -> String {
        self.rest.join(" ").to_uppercase()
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
    let t = up(i);
    if matches!(t.as_str(), "AUTO_INCREMENT" | "AUTOINCREMENT" | "IDENTITY")
        || t.starts_with("IDENTITY(")
    {
        return Some(1);
    }
    if t != "GENERATED" {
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

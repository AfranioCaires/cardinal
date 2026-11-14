//! Column definitions.
//!
//! Turns a [`Field`] into the text of one column inside `CREATE TABLE`: name, type,
//! complement clauses and inline `PRIMARY KEY` or `UNIQUE`. Type problems found on
//! the way are reported to the caller.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::{problem, problem_fix, Ctx};
use crate::types::SqlType;
use crate::{Dialect, Fix, Problem, Severity};

/// Whether a key is written inline on its column, and under which name.
#[derive(Clone, Copy)]
pub(crate) enum Inline<'a> {
    No,
    Unnamed,
    Named(&'a str),
}

impl<'a> Inline<'a> {
    /// [`Inline::Unnamed`] when `yes`, otherwise [`Inline::No`].
    pub fn unnamed_if(yes: bool) -> Self {
        Self::named_if(yes, None)
    }

    /// [`Inline::No`] unless `yes`; then named when `name` is.
    pub fn named_if(yes: bool, name: Option<&'a str>) -> Self {
        match (yes, name) {
            (false, _) => Inline::No,
            (true, None) => Inline::Unnamed,
            (true, Some(n)) => Inline::Named(n),
        }
    }

    /// ` [CONSTRAINT name] kw`, or nothing for [`Inline::No`].
    fn clause(self, kw: &str) -> String {
        match self {
            Inline::No => String::new(),
            Inline::Unnamed => format!(" {kw}"),
            Inline::Named(n) => format!(" CONSTRAINT {n} {kw}"),
        }
    }
}

impl Ctx<'_> {
    /// Resolves the type of `f` for the target dialect.
    ///
    /// Returns the parsed type, its rendered text and the complement with auto-increment
    /// clauses removed (the type carries that information, for example `SERIAL`). In
    /// `Generic` the user's text is returned as typed.
    pub fn field_type(&self, f: &Field) -> (SqlType, String, String) {
        if self.generic() {
            return (
                SqlType::parse(&f.data_type),
                f.data_type.trim().to_string(),
                f.complement.trim().to_string(),
            );
        }
        let t = SqlType::of(f);
        let text = t.render(self.d);
        (t, text, Complement::strip_auto(&f.complement))
    }

    /// Renders one column: `name type complement [CONSTRAINT n] PRIMARY KEY [CONSTRAINT n] UNIQUE`.
    ///
    /// Reports a missing type as an error with a [`Fix::SetType`], dialect notes on the type, and SQLite
    /// auto-increment columns that are not the primary key, which SQLite cannot honour.
    pub fn column_def(
        &self,
        e: &Element,
        f: &Field,
        pk: Inline,
        unique: Inline,
        problems: &mut Vec<Problem>,
    ) -> String {
        if crate::checks::untyped(f) {
            problem_fix(
                problems,
                e.id,
                Severity::Error,
                tr!("sql.problem.field_no_type", table = e.text, field = f.name),
                Fix::SetType {
                    field: f.name.clone(),
                },
            );
        }
        let (ty, ty_text, comp) = self.field_type(f);
        if !self.generic() {
            if let Some((sev, msg)) = ty.note(self.d) {
                problem(
                    problems,
                    e.id,
                    sev,
                    tr!(
                        "sql.problem.field_note",
                        table = e.text,
                        field = f.name,
                        note = msg
                    ),
                );
            }
        }
        let mut l = if self.generic() {
            f.name.clone()
        } else {
            self.col(&f.name)
        };
        for part in [ty_text.as_str(), comp.as_str()] {
            if !part.is_empty() {
                l.push(' ');
                l.push_str(part);
            }
        }
        let sqlite_auto = self.d == Dialect::Sqlite && ty.is_auto();
        match pk {
            Inline::No if sqlite_auto => problem(
                problems,
                e.id,
                Severity::Warning,
                tr!(
                    "sql.problem.sqlite_autoincrement",
                    table = e.text,
                    field = f.name
                ),
            ),
            Inline::No => {}
            _ => {
                l.push_str(&pk.clause("PRIMARY KEY"));
                if sqlite_auto {
                    l.push_str(" AUTOINCREMENT");
                }
            }
        }
        l.push_str(&unique.clause("UNIQUE"));
        if self.d == Dialect::MySql && self.opts.include_comments && !f.dictionary.trim().is_empty()
        {
            l.push_str(&format!(" COMMENT {}", self.literal(&f.dictionary)));
        }
        l
    }
}

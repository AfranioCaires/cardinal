//! Column definitions.
//!
//! Turns a [`Field`] into the text of one column inside `CREATE TABLE`: name, type,
//! complement clauses and inline `PRIMARY KEY` or `UNIQUE`. Type problems found on
//! the way are reported to the caller.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::{problem, problem_fix, Ctx};
use crate::types::{Complement, SqlType};
use crate::{Dialect, Fix, Problem, Severity};

impl Ctx<'_> {
    /// Resolves the type of `f` for the target dialect.
    ///
    /// Returns the parsed type, its rendered text and the complement with auto-increment
    /// clauses removed (the type carries that information, for example `SERIAL`). In
    /// `Generic` the user's text is returned as typed.
    pub fn field_type(&self, f: &Field) -> (SqlType, String, String) {
        let t = SqlType::parse(&f.data_type);
        if self.generic() {
            return (
                t,
                f.data_type.trim().to_string(),
                f.complement.trim().to_string(),
            );
        }
        let comp = Complement::parse(&f.complement);
        let t = if comp.auto_increment {
            t.with_auto()
        } else {
            t
        };
        let text = t.render(self.d);
        (t, text, Complement::strip_auto(&f.complement))
    }

    /// Dialect-independent type of `f`, with auto-increment folded into the type.
    pub fn canonical(f: &Field) -> SqlType {
        let t = SqlType::parse(&f.data_type);
        if Complement::parse(&f.complement).auto_increment {
            t.with_auto()
        } else {
            t
        }
    }

    /// Renders one column: `name type complement [CONSTRAINT n] PRIMARY KEY [CONSTRAINT n] UNIQUE`.
    ///
    /// `pk` and `unique` are `None` when the column does not carry that inline constraint,
    /// and `Some(name)` when it does (with `Some(None)` meaning unnamed). Reports a missing
    /// type as an error with a [`Fix::SetType`], dialect notes on the type, and SQLite
    /// auto-increment columns that are not the primary key, which SQLite cannot honour.
    pub fn column_def(
        &self,
        e: &Element,
        f: &Field,
        pk: Option<Option<&str>>,
        unique: Option<Option<&str>>,
        problems: &mut Vec<Problem>,
    ) -> String {
        if f.data_type.trim().is_empty() {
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
        let named = |kw: &str, n: Option<&str>| match n {
            Some(n) => format!(" CONSTRAINT {n} {kw}"),
            None => format!(" {kw}"),
        };
        let sqlite_auto = self.d == Dialect::Sqlite && ty.is_auto();
        match pk {
            Some(n) => {
                l.push_str(&named("PRIMARY KEY", n));
                if sqlite_auto {
                    l.push_str(" AUTOINCREMENT");
                }
            }
            None if sqlite_auto => problem(
                problems,
                e.id,
                Severity::Warning,
                tr!(
                    "sql.problem.sqlite_autoincrement",
                    table = e.text,
                    field = f.name
                ),
            ),
            None => {}
        }
        if let Some(n) = unique {
            l.push_str(&named("UNIQUE", n));
        }
        if self.d == Dialect::MySql && self.opts.include_comments && !f.dictionary.trim().is_empty()
        {
            l.push_str(&format!(" COMMENT {}", self.literal(&f.dictionary)));
        }
        l
    }
}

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
            (true, Some(name)) => Inline::Named(name),
        }
    }

    /// ` [CONSTRAINT name] kw`, or nothing for [`Inline::No`].
    fn clause(self, kw: &str) -> String {
        match self {
            Inline::No => String::new(),
            Inline::Unnamed => format!(" {kw}"),
            Inline::Named(name) => format!(" CONSTRAINT {name} {kw}"),
        }
    }
}

impl Ctx<'_> {
    /// Resolves the type of `field` for the target dialect.
    ///
    /// Returns the parsed type, its rendered text and the complement with auto-increment
    /// clauses removed (the type carries that information, for example `SERIAL`). In
    /// `Generic` the user's text is returned as typed.
    pub fn field_type(&self, field: &Field) -> (SqlType, String, String) {
        if self.generic() {
            return (
                SqlType::parse(&field.data_type),
                field.data_type.trim().to_string(),
                field.complement.trim().to_string(),
            );
        }
        let sql_type = SqlType::of(field);
        let text = sql_type.render(self.dialect);
        (sql_type, text, Complement::strip_auto(&field.complement))
    }

    /// Renders one column: `name type complement [CONSTRAINT n] PRIMARY KEY [CONSTRAINT n] UNIQUE`.
    ///
    /// Reports a missing type as an error with a [`Fix::SetType`], dialect notes on the type, and SQLite
    /// auto-increment columns that are not the primary key, which SQLite cannot honour.
    pub fn column_def(
        &self,
        element: &Element,
        field: &Field,
        pk: Inline,
        unique: Inline,
        problems: &mut Vec<Problem>,
    ) -> String {
        if crate::checks::untyped(field) {
            problem_fix(
                problems,
                element.id,
                Severity::Error,
                tr!(
                    "sql.problem.field_no_type",
                    table = element.text,
                    field = field.name
                ),
                Fix::SetType {
                    field: field.name.clone(),
                },
            );
        }
        let (ty, ty_text, comp) = self.field_type(field);
        if !self.generic() {
            if let Some((sev, msg)) = ty.note(self.dialect) {
                problem(
                    problems,
                    element.id,
                    sev,
                    tr!(
                        "sql.problem.field_note",
                        table = element.text,
                        field = field.name,
                        note = msg
                    ),
                );
            }
        }
        let mut text = if self.generic() {
            field.name.clone()
        } else {
            self.col(&field.name)
        };
        for part in [ty_text.as_str(), comp.as_str()] {
            if !part.is_empty() {
                text.push(' ');
                text.push_str(part);
            }
        }
        let sqlite_auto = self.dialect == Dialect::Sqlite && ty.is_auto();
        match pk {
            Inline::No if sqlite_auto => problem(
                problems,
                element.id,
                Severity::Warning,
                tr!(
                    "sql.problem.sqlite_autoincrement",
                    table = element.text,
                    field = field.name
                ),
            ),
            Inline::No => {}
            _ => {
                text.push_str(&pk.clause("PRIMARY KEY"));
                if sqlite_auto {
                    text.push_str(" AUTOINCREMENT");
                }
            }
        }
        text.push_str(&unique.clause("UNIQUE"));
        if self.dialect == Dialect::MySql
            && self.opts.include_comments
            && !field.dictionary.trim().is_empty()
        {
            text.push_str(&format!(" COMMENT {}", self.literal(&field.dictionary)));
        }
        text
    }
}

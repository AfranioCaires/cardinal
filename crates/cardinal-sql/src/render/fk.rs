//! Foreign keys and referential actions.
//!
//! [`Ctx::fk_parts`] resolves a constraint into its referenced table, column
//! lists and `ON DELETE` / `ON UPDATE` clauses, translating actions the dialect does
//! not support and reporting what it had to change. [`FkParts`] is the result, which
//! callers lay out inline or as `ALTER TABLE`.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::{problem, Ctx};
use crate::{Dialect, Problem, Severity};

/// A foreign key broken into pieces so callers can lay it out inline or as an `ALTER TABLE`.
#[derive(Clone, Debug)]
pub(crate) struct FkParts {
    /// Constraint name, already quoted.
    pub name: String,
    /// Parenthesised local column list.
    pub cols: String,
    /// Referenced table and column list, as `table (cols)`.
    pub refs: String,
    /// Rendered `ON DELETE` / `ON UPDATE` clauses; empty when the dialect or the constraint has none.
    pub actions: Vec<String>,
    /// The key points at no table and `refs` is a `??? (???)` placeholder, which only the generic script prints.
    pub dangling: bool,
}

impl FkParts {
    /// Joins the key into `FOREIGN KEY (...) REFERENCES t (...) [actions]`, separating the parts with `joiner` (a space inline, a newline and indent for `ALTER TABLE`).
    pub fn body(&self, joiner: &str) -> String {
        let mut s = format!("FOREIGN KEY {}{joiner}REFERENCES {}", self.cols, self.refs);
        if !self.actions.is_empty() {
            s.push_str(joiner);
            s.push_str(&self.actions.join(" "));
        }
        s
    }

    /// The key as an `ALTER TABLE tref ADD CONSTRAINT` statement, its parts separated by `joiner`.
    pub fn alter(&self, tref: &str, joiner: &str) -> String {
        format!(
            "ALTER TABLE {tref} ADD CONSTRAINT {}{joiner}{}",
            self.name,
            self.body(joiner)
        )
    }
}

/// The `ON DELETE` and `ON UPDATE` clauses of `c` exactly as typed, as the generic dialect writes them.
fn verbatim_actions(c: &Constraint) -> Vec<String> {
    [("DELETE", &c.on_delete), ("UPDATE", &c.on_update)]
        .into_iter()
        .filter(|(_, a)| !a.trim().is_empty())
        .map(|(which, a)| format!("ON {which} {}", a.trim()))
        .collect()
}

impl Ctx<'_> {
    /// Renders one referential action for a dialect other than the generic one, or `None` when the clause must be
    /// omitted.
    ///
    /// `which` is `DELETE` or `UPDATE`. The action is normalised and checked against `CASCADE`, `SET NULL`,
    /// `SET DEFAULT`, `RESTRICT` and `NO ACTION`; unknown actions are kept with a warning. Dialect gaps
    /// are patched and reported: Oracle has no `ON UPDATE` and no `SET DEFAULT`, SQL Server
    /// has no `RESTRICT` (written as `NO ACTION`), and MySQL's `SET DEFAULT` is kept with a warning.
    fn action(
        &self,
        e: &Element,
        which: &str,
        raw: &str,
        problems: &mut Vec<Problem>,
    ) -> Option<String> {
        let a = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase();
        if a.is_empty() {
            return None;
        }
        let known = matches!(
            a.as_str(),
            "CASCADE" | "SET NULL" | "SET DEFAULT" | "RESTRICT" | "NO ACTION"
        );
        if !known {
            problem(
                problems,
                e.id,
                Severity::Warning,
                tr!(
                    "sql.problem.unknown_action",
                    which = which,
                    action = raw.trim(),
                    table = e.text
                ),
            );
            return Some(format!("ON {which} {}", raw.trim()));
        }
        match self.d {
            Dialect::Oracle if which == "UPDATE" => {
                if !matches!(a.as_str(), "NO ACTION" | "RESTRICT") {
                    problem(
                        problems,
                        e.id,
                        Severity::Warning,
                        tr!("sql.problem.oracle_on_update", action = a, table = e.text),
                    );
                }
                None
            }
            Dialect::Oracle => match a.as_str() {
                "CASCADE" | "SET NULL" => Some(format!("ON DELETE {a}")),
                "SET DEFAULT" => {
                    problem(
                        problems,
                        e.id,
                        Severity::Warning,
                        tr!("sql.problem.oracle_set_default", table = e.text),
                    );
                    None
                }
                _ => None,
            },
            Dialect::SqlServer if a == "RESTRICT" => {
                problem(
                    problems,
                    e.id,
                    Severity::Info,
                    tr!("sql.problem.sqlserver_restrict", table = e.text),
                );
                Some(format!("ON {which} NO ACTION"))
            }
            Dialect::MySql if a == "SET DEFAULT" => {
                problem(
                    problems,
                    e.id,
                    Severity::Warning,
                    tr!(
                        "sql.problem.mysql_set_default",
                        which = which,
                        table = e.text
                    ),
                );
                Some(format!("ON {which} {a}"))
            }
            _ => Some(format!("ON {which} {a}")),
        }
    }

    /// Resolves constraint `c` (position `ci` in `t`) into [`FkParts`].
    ///
    /// When the constraint points at no table an error is reported and the result is `None`, except in the
    /// generic dialect, which still writes the key with a `??? (???)` placeholder for the target.
    /// A column count mismatch is reported as an error, and incompatible types between
    /// paired columns as a warning, but the key is still produced.
    pub fn fk_parts(
        &self,
        e: &Element,
        t: &Table,
        ci: usize,
        c: &Constraint,
        problems: &mut Vec<Problem>,
    ) -> Option<FkParts> {
        let name = self.fk_name(&e.text, ci, c);
        let Some((r, rt)) = crate::checks::fk_target(self.diagram, c) else {
            problem(
                problems,
                e.id,
                Severity::Error,
                tr!("sql.problem.fk_no_table", table = e.text),
            );
            return self.generic().then(|| FkParts {
                name,
                cols: self.cols(t, &c.fields),
                refs: "??? (???)".into(),
                actions: verbatim_actions(c),
                dangling: true,
            });
        };
        if c.fields.len() != c.referenced_fields.len() {
            problem(
                problems,
                e.id,
                Severity::Error,
                tr!(
                    "sql.problem.fk_field_count",
                    table = e.text,
                    referenced = r.text
                ),
            );
        }
        for (fa, fb) in crate::checks::fk_type_mismatches(t, rt, c) {
            problem(
                problems,
                e.id,
                Severity::Warning,
                tr!(
                    "sql.problem.fk_type_mismatch",
                    table = e.text,
                    field = fa.name,
                    field_type = fa.data_type,
                    ref_table = r.text,
                    ref_field = fb.name,
                    ref_type = fb.data_type
                ),
            );
        }
        let actions = if self.generic() {
            verbatim_actions(c)
        } else {
            let delete = self.action(e, "DELETE", &c.on_delete, problems);
            let update = self.action(e, "UPDATE", &c.on_update, problems);
            delete.into_iter().chain(update).collect()
        };
        Some(FkParts {
            name,
            cols: self.cols(t, &c.fields),
            refs: format!(
                "{} {}",
                self.table(&r.text),
                self.cols(rt, &c.referenced_fields)
            ),
            actions,
            dangling: false,
        })
    }
}

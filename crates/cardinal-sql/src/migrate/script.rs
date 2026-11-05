//! Entry point of migration script generation.
//!
//! [`migration_script`] picks the strategy for the dialect, runs it into an
//! [`Out`] buffer and joins the statements with the resolved separator. It also
//! reports the data-loss warnings (`destructive`), independent of the dialect.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::alter::alter_script;
use super::analysis::analyze;
use super::change::{name_of, Change};
use super::sqlite::sqlite_script;
use crate::render::{problem, Ctx};
use crate::types::Complement;
use crate::{Ddl, Dialect, Options, Problem, Severity};

/// Accumulates statements and problems while a script is built.
pub(super) struct Out {
    pub(super) stmts: Vec<String>,
    pub(super) problems: Vec<Problem>,
}

impl Out {
    /// Appends one statement, without terminator.
    pub(super) fn push(&mut self, s: String) {
        self.stmts.push(s);
    }
}

/// Builds the SQL that applies `changes` to a database shaped like `old` so that it matches `new`.
///
/// `opts` is applied to the new diagram, and the schema prefix and separator it resolves
/// to are reused for the old one so both sides name tables alike. SQLite takes a
/// separate path that rebuilds tables when `ALTER` is not enough. Warnings for dropped
/// tables and columns, narrowing types and new `NOT NULL` constraints come back in
/// [`Ddl::problems`].
///
/// Statement order is significant: foreign keys and keys are dropped before the columns
/// and tables they touch, and re-created last.
pub fn migration_script(
    changes: &[Change],
    old: &Diagram,
    new: &Diagram,
    dialect: Dialect,
    opts: &Options,
) -> Ddl {
    let cn = Ctx::new(new, dialect, opts);
    let resolved = Options {
        schema_prefix: Some(cn.pre.clone()),
        statement_separator: Some(cn.sep.clone()),
        ..opts.clone()
    };
    let co = Ctx::new(old, dialect, &resolved);
    let a = analyze(old, new);
    let mut out = Out {
        stmts: Vec::new(),
        problems: Vec::new(),
    };
    destructive(changes, old, new, dialect, &mut out.problems);
    if dialect == Dialect::Sqlite {
        sqlite_script(changes, &a, &co, &cn, &mut out);
    } else {
        alter_script(changes, &a, &co, &cn, &mut out);
    }
    let mut text = String::new();
    for s in &out.stmts {
        text.push_str(s);
        text.push_str(&cn.sep);
        text.push('\n');
    }
    Ddl {
        text,
        problems: out.problems,
    }
}

/// Reports a warning for each change that can lose data or fail on existing rows.
///
/// SQLite is exempt from the narrowing warning when both types render to the same
/// affinity, since nothing changes there.
pub(super) fn destructive(
    changes: &[Change],
    old: &Diagram,
    new: &Diagram,
    dialect: Dialect,
    problems: &mut Vec<Problem>,
) {
    let same_on_sqlite = |a: &str, b: &str| {
        dialect == Dialect::Sqlite
            && crate::SqlType::parse(a).render(dialect) == crate::SqlType::parse(b).render(dialect)
    };
    for c in changes {
        match c {
            Change::TableRemoved { table } => problem(
                problems,
                *table,
                Severity::Warning,
                tr!("sql.problem.table_dropped", table = name_of(old, *table)),
            ),
            Change::ColumnRemoved { table, column } => problem(
                problems,
                table.new,
                Severity::Warning,
                tr!(
                    "sql.problem.column_dropped",
                    table = name_of(new, table.new),
                    column = column
                ),
            ),
            Change::ColumnTypeChanged {
                table,
                column,
                from,
                to,
            } if c.is_destructive() && !same_on_sqlite(from, to) => problem(
                problems,
                table.new,
                Severity::Warning,
                tr!(
                    "sql.problem.column_narrowed",
                    table = name_of(new, table.new),
                    column = column,
                    from = from,
                    to = to
                ),
            ),
            Change::ColumnComplementChanged {
                table,
                column,
                from,
                to,
            } => {
                let (o, n) = (Complement::parse(from), Complement::parse(to));
                if n.not_null == Some(true) && o.not_null != Some(true) {
                    problem(
                        problems,
                        table.new,
                        Severity::Warning,
                        tr!(
                            "sql.problem.column_not_null",
                            table = name_of(new, table.new),
                            column = column
                        ),
                    );
                }
            }
            _ => {}
        }
    }
}

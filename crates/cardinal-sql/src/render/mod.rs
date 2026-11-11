//! Rendering of tables, columns and foreign keys into SQL text.
//!
//! [`Ctx`] carries the diagram, the dialect and the resolved options, and its
//! methods are split by concern across the sub-modules: `names` (quoting and
//! prefixes), `column`, `table` (`CREATE TABLE` and comments), `fk` (foreign keys
//! and referential actions) and `order` (dependency order). Everything that can go
//! wrong is reported through [`problem`] and [`problem_fix`] instead of failing, so
//! a script is always produced. [`crate::generate`] and the migration code are the
//! callers.

mod column;
mod fk;
mod names;
mod order;
mod table;

pub(crate) use fk::FkParts;
pub(crate) use order::table_order;

use cardinal_core::model::*;

use crate::{Dialect, Fix, Options, Problem, Severity};

/// Everything a renderer needs: the diagram, the target dialect and the resolved options.
pub(crate) struct Ctx<'a> {
    /// Target dialect (named `d` because it is used everywhere).
    pub d: Dialect,
    pub diagram: &'a Diagram,
    /// Resolved schema/name prefix: [`Options::schema_prefix`], else the diagram's own, else empty.
    pub pre: String,
    /// Resolved statement terminator.
    pub sep: String,
    pub opts: &'a Options,
}

/// Statements produced for one table, grouped by where [`crate::generate`] places them.
#[derive(Default)]
pub(crate) struct TableDdl {
    /// Comment lines that precede the `CREATE TABLE`.
    pub before: Vec<String>,
    /// The `CREATE TABLE` statement, without terminator.
    pub create: String,
    /// Statements that must follow the `CREATE`, such as `COMMENT ON` or SQL Server extended properties.
    pub after: Vec<String>,
    /// Foreign keys as `ALTER TABLE ... ADD CONSTRAINT`, emitted after all tables exist. Empty for SQLite, which declares them inline.
    pub fks: Vec<String>,
    /// `CREATE INDEX` statements for the foreign keys no key covers, when the diagram asks for them.
    pub indexes: Vec<String>,
}
/// Records a problem without a suggested repair.
pub(crate) fn problem(
    problems: &mut Vec<Problem>,
    element: ElementId,
    severity: Severity,
    message: String,
) {
    problems.push(Problem {
        element,
        severity,
        message,
        fix: None,
    });
}

/// Records a problem together with the [`Fix`] that resolves it.
pub(crate) fn problem_fix(
    problems: &mut Vec<Problem>,
    element: ElementId,
    severity: Severity,
    message: String,
    fix: Fix,
) {
    problems.push(Problem {
        element,
        severity,
        message,
        fix: Some(fix),
    });
}

/// Reads a string entry from the diagram's free-form `extra` map.
fn extra(diagram: &Diagram, key: &str) -> Option<String> {
    diagram.extra.get(key).cloned()
}

/// Collapses all whitespace runs, newlines included, to single spaces so text fits in a one-line comment or literal.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
impl<'a> Ctx<'a> {
    /// Resolves the prefix and separator: explicit option first, then the diagram's own `extra` entry, then the default (empty prefix and `;`).
    pub fn new(diagram: &'a Diagram, d: Dialect, opts: &'a Options) -> Self {
        let pre = opts
            .schema_prefix
            .clone()
            .or_else(|| extra(diagram, cardinal_core::extra::SCHEMA_PREFIX))
            .unwrap_or_default();
        let sep = opts
            .statement_separator
            .clone()
            .or_else(|| extra(diagram, cardinal_core::extra::STATEMENT_SEPARATOR))
            .unwrap_or_else(|| ";".into());
        Self {
            d,
            diagram,
            pre,
            sep,
            opts,
        }
    }

    /// Whether the target is [`Dialect::Generic`].
    pub fn generic(&self) -> bool {
        self.d == Dialect::Generic
    }
}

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

pub(crate) use column::Inline;
pub(crate) use fk::FkParts;
pub(crate) use order::table_order;

use cardinal_core::model::*;

use crate::{Dialect, Fix, Options, Problem, Severity};

/// Everything a renderer needs: the diagram, the target dialect and the resolved options.
pub(crate) struct Ctx<'a> {
    /// Target dialect (named `d` because it is used everywhere).
    pub dialect: Dialect,
    pub diagram: &'a Diagram,
    /// Schema or name prefix from the diagram's settings, empty when unset.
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
    /// Foreign keys to add with `ALTER TABLE` once all tables exist. Empty for SQLite, which declares them inline.
    pub fks: Vec<FkParts>,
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

use cardinal_core::codec::one_line;

impl<'a> Ctx<'a> {
    /// Reads the prefix and separator from the diagram's settings, defaulting to no prefix and `;`.
    pub fn new(diagram: &'a Diagram, dialect: Dialect, opts: &'a Options) -> Self {
        let pre = cardinal_core::extra::schema_prefix(&diagram.extra).to_string();
        let sep = cardinal_core::extra::statement_separator(&diagram.extra).to_string();
        Self {
            dialect,
            diagram,
            pre,
            sep,
            opts,
        }
    }

    pub fn generic(&self) -> bool {
        self.dialect == Dialect::Generic
    }
}

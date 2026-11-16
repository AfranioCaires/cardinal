//! The [`Change`] type: one difference between two versions of a diagram.

use cardinal_core::model::*;
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

/// The same table in the old and in the new diagram.
///
/// A table keeps its identity across a rename, but its element id can differ between
/// versions (for example after an import), so both ids are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TablePair {
    pub old: ElementId,
    pub new: ElementId,
}

/// One difference between an old and a new diagram, as found by [`diff`].
///
/// Serialised with a `change` tag in snake case. Constraint changes refer to the
/// constraint by its `index` in the table's constraint list (old index for removals,
/// new index for additions).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// Element id in the new diagram.
    TableAdded {
        table: ElementId,
    },
    /// Element id in the old diagram.
    TableRemoved {
        table: ElementId,
    },
    TableRenamed {
        table: TablePair,
        from: String,
        to: String,
    },
    ColumnAdded {
        table: TablePair,
        column: String,
    },
    ColumnRemoved {
        table: TablePair,
        column: String,
    },
    ColumnRenamed {
        table: TablePair,
        from: String,
        to: String,
    },
    /// `from` and `to` are the trimmed data type text of each version.
    ColumnTypeChanged {
        table: TablePair,
        column: String,
        from: String,
        to: String,
    },
    /// `from` and `to` are the trimmed complement text of each version.
    ColumnComplementChanged {
        table: TablePair,
        column: String,
        from: String,
        to: String,
    },
    ConstraintAdded {
        table: TablePair,
        kind: ConstraintKind,
        index: usize,
    },
    ConstraintRemoved {
        table: TablePair,
        kind: ConstraintKind,
        index: usize,
    },
}

/// Translated name of a constraint kind, for change descriptions.
pub(super) fn kind_label(constraint_kind: ConstraintKind) -> &'static str {
    match constraint_kind {
        ConstraintKind::PrimaryKey => tr!("sql.constraint.primary_key"),
        ConstraintKind::Unique => tr!("sql.constraint.unique"),
        ConstraintKind::ForeignKey => tr!("sql.constraint.foreign_key"),
    }
}

/// Table name of element `id`, or `?` when the element is gone.
pub(super) fn name_of(diagram: &Diagram, id: ElementId) -> &str {
    diagram.get(id).map(|e| e.text.as_str()).unwrap_or("?")
}

impl Change {
    /// One-line, translated description of the change, with names looked up in `old` and `new` as appropriate.
    pub fn describe(&self, old: &Diagram, new: &Diagram) -> String {
        match self {
            Change::TableAdded { table } => {
                tr!("sql.change.table_added", table = name_of(new, *table))
            }
            Change::TableRemoved { table } => {
                tr!("sql.change.table_removed", table = name_of(old, *table))
            }
            Change::TableRenamed { from, to, .. } => {
                tr!("sql.change.table_renamed", from = from, to = to)
            }
            Change::ColumnAdded { table, column } => tr!(
                "sql.change.column_added",
                table = name_of(new, table.new),
                column = column
            ),
            Change::ColumnRemoved { table, column } => {
                tr!(
                    "sql.change.column_removed",
                    table = name_of(new, table.new),
                    column = column
                )
            }
            Change::ColumnRenamed { table, from, to } => tr!(
                "sql.change.column_renamed",
                table = name_of(new, table.new),
                from = from,
                to = to
            ),
            Change::ColumnTypeChanged {
                table,
                column,
                from,
                to,
            } => tr!(
                "sql.change.column_type_changed",
                table = name_of(new, table.new),
                column = column,
                from = from,
                to = to
            ),
            Change::ColumnComplementChanged {
                table,
                column,
                from,
                to,
            } => {
                tr!(
                    "sql.change.column_complement_changed",
                    table = name_of(new, table.new),
                    column = column,
                    from = from,
                    to = to
                )
            }
            Change::ConstraintAdded { table, kind, .. } => tr!(
                "sql.change.constraint_added",
                kind = kind_label(*kind),
                table = name_of(new, table.new)
            ),
            Change::ConstraintRemoved { table, kind, .. } => tr!(
                "sql.change.constraint_removed",
                kind = kind_label(*kind),
                table = name_of(new, table.new)
            ),
        }
    }

    /// Whether applying the change can lose data: dropping a table or column, or narrowing a column type (see [`SqlType::is_narrowing`]).
    pub fn is_destructive(&self) -> bool {
        match self {
            Change::TableRemoved { .. } | Change::ColumnRemoved { .. } => true,
            Change::ColumnTypeChanged { from, to, .. } => {
                crate::types::SqlType::parse(from).is_narrowing(&crate::types::SqlType::parse(to))
            }
            _ => false,
        }
    }
}

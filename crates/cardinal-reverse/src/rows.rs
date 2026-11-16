//! Catalogue rows to [`Schema`].
//!
//! Live introspection reads three result sets (tables, columns, key columns), whatever the
//! server. The row types here are the common shape those queries are mapped onto, and
//! [`schema_from_rows`] assembles them. It is public so other front ends can feed catalogue
//! data read by their own means.

use cardinal_core::model::referential_action;

use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};

/// One row of the tables result set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRow {
    pub name: String,
    pub comment: String,
}

/// One column of one table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnRow {
    /// Name of the owning table.
    pub table: String,
    pub name: String,
    pub data_type: String,
    /// Whether the column accepts `NULL`.
    pub nullable: bool,
    /// Default expression; `None` or blank means none.
    pub default: Option<String>,
    /// Other clauses, such as `AUTO_INCREMENT`.
    pub extra: String,
    pub comment: String,
    /// Ordinal position in the table; columns are sorted by it.
    pub position: i64,
}

/// Kind of constraint a [`ConstraintRow`] belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyKind {
    #[default]
    Primary,
    Unique,
    Foreign,
}

/// One column of one constraint: a multi-column key is several rows with the same `name`.
///
/// Foreign key rows also carry the referenced table and column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstraintRow {
    pub table: String,
    pub name: String,
    pub kind: KeyKind,
    pub column: String,
    /// Ordinal of the column within its constraint.
    pub position: i64,
    /// Referenced table, for foreign keys only.
    pub ref_table: Option<String>,
    pub ref_column: Option<String>,
    /// Referential action as the server reports it (normalised with [`referential_action`]).
    pub on_delete: String,
    pub on_update: String,
}

/// Assembles a [`Schema`] named `name` from catalogue rows.
///
/// Tables are sorted by name and columns by position. Constraint rows are grouped by name and
/// kind into one key each, with columns in position order. MySQL's constant primary key name
/// `PRIMARY` is dropped so the SQL generator emits an inline key.
pub fn schema_from_rows(
    name: &str,
    tables: &[TableRow],
    columns: &[ColumnRow],
    constraints: &[ConstraintRow],
) -> Schema {
    let mut tables_sorted: Vec<&TableRow> = tables.iter().collect();
    tables_sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut schema = Schema {
        name: name.to_string(),
        tables: Vec::new(),
    };
    for table_row in tables_sorted {
        let mut cols: Vec<&ColumnRow> = columns
            .iter()
            .filter(|c| c.table == table_row.name)
            .collect();
        cols.sort_by_key(|c| c.position);
        let mut st = SchemaTable {
            name: table_row.name.clone(),
            comment: table_row.comment.clone(),
            ..Default::default()
        };
        for column in cols {
            st.columns.push(SchemaColumn {
                name: column.name.clone(),
                data_type: column.data_type.clone(),
                nullable: column.nullable,
                default: column.default.clone().filter(|d| !d.trim().is_empty()),
                extra: column.extra.trim().to_string(),
                comment: column.comment.clone(),
            });
        }
        let mut cons: Vec<&ConstraintRow> = constraints
            .iter()
            .filter(|c| c.table == table_row.name)
            .collect();
        cons.sort_by(|a, b| a.name.cmp(&b.name).then(a.position.cmp(&b.position)));
        let mut names: Vec<(&str, KeyKind)> = Vec::new();
        for constraint in &cons {
            if !names
                .iter()
                .any(|n| n.0 == constraint.name && n.1 == constraint.kind)
            {
                names.push((&constraint.name, constraint.kind));
            }
        }
        for (cname, kind) in names {
            let rows: Vec<&&ConstraintRow> = cons
                .iter()
                .filter(|c| c.name == cname && c.kind == kind)
                .collect();
            let columns: Vec<String> = rows.iter().map(|c| c.column.clone()).collect();
            let public_name = if kind == KeyKind::Primary && cname.eq_ignore_ascii_case("PRIMARY") {
                String::new()
            } else {
                cname.to_string()
            };
            match kind {
                KeyKind::Primary => {
                    st.primary_key = Some(KeyDef {
                        name: public_name,
                        columns,
                    })
                }
                KeyKind::Unique => st.uniques.push(KeyDef {
                    name: public_name,
                    columns,
                }),
                KeyKind::Foreign => st.foreign_keys.push(ForeignKeyDef {
                    name: public_name,
                    columns,
                    ref_table: rows[0].ref_table.clone().unwrap_or_default(),
                    ref_columns: rows.iter().filter_map(|c| c.ref_column.clone()).collect(),
                    on_delete: referential_action(&rows[0].on_delete),
                    on_update: referential_action(&rows[0].on_update),
                }),
            }
        }
        schema.tables.push(st);
    }
    schema
}

#[cfg(test)]
mod tests;

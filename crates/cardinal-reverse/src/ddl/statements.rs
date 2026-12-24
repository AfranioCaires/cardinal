//! Folds parsed SQL statements into a [`Schema`].
//!
//! Handles `CREATE TABLE` (columns, inline and table constraints, table comment),
//! `ALTER TABLE ADD CONSTRAINT` and `ADD COLUMN`, `CREATE UNIQUE INDEX` and
//! `COMMENT ON TABLE/COLUMN`, plus the drops, renames and column changes of migrations (`changes`). Everything else is reported as ignored. Names are
//! reduced to their last part, so `public.users` and `users` are the same table.

use sqlparser::ast::{
    AlterTableOperation, ColumnOption, CommentObject, CreateIndex, CreateTable, Expr, IndexColumn,
    ObjectName, ReferentialAction, Statement, TableConstraint,
};

use super::changes;
use super::split::keyword_of;
use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};
use cardinal_i18n::tr;

/// Last component of a possibly schema-qualified name, without quotes.
pub(super) fn ident_of(name: &ObjectName) -> String {
    name.0
        .last()
        .and_then(|p| p.as_ident())
        .map(|i| i.value.clone())
        .unwrap_or_else(|| name.to_string())
}

/// Column name of an index entry; expressions are kept as their SQL text.
fn index_col(index_column: &IndexColumn) -> String {
    match &index_column.column.expr {
        Expr::Identifier(ident) => ident.value.clone(),
        Expr::CompoundIdentifier(parts) => {
            parts.last().map(|i| i.value.clone()).unwrap_or_default()
        }
        expr => expr.to_string(),
    }
}

/// Text of a referential action, empty when none was given or it is the default `NO ACTION`.
fn action(referential: &Option<ReferentialAction>) -> String {
    referential
        .as_ref()
        .map(|a| cardinal_core::model::referential_action(&a.to_string()))
        .unwrap_or_default()
}

/// Applies one statement to `schema`, adding to `warnings` when it is unknown, refers to a missing table, or is only partly supported. `line` is where the statement starts.
pub(super) fn apply(schema: &mut Schema, st: Statement, line: usize, warnings: &mut Vec<String>) {
    match st {
        Statement::CreateTable(ct) => create_table(schema, ct, line, warnings),
        Statement::AlterTable(at) => {
            let name = ident_of(&at.name);
            let Some(ti) = schema.find(&name) else {
                warnings.push(tr!(
                    "reverse.ddl.alter_unknown_table",
                    line = line,
                    name = name
                ));
                return;
            };
            for op in at.operations {
                match op {
                    AlterTableOperation::AddConstraint { constraint, .. } => {
                        table_constraint(&mut schema.tables[ti], constraint, line, warnings)
                    }
                    AlterTableOperation::AddColumn {
                        column_def,
                        if_not_exists,
                        ..
                    } => {
                        let table = &mut schema.tables[ti];
                        if !(if_not_exists && table.column(&column_def.name.value).is_some()) {
                            column(table, column_def);
                        }
                    }
                    other => {
                        if let Some(other) = changes::alter(schema, ti, other) {
                            warnings.push(tr!(
                                "reverse.ddl.alter_ignored",
                                line = line,
                                operation = short(&other.to_string()),
                                name = name
                            ));
                        }
                    }
                }
            }
        }
        Statement::CreateIndex(CreateIndex {
            unique: true,
            table_name,
            columns,
            name,
            ..
        }) => {
            let tname = ident_of(&table_name);
            if let Some(ti) = schema.find(&tname) {
                let cols = columns.iter().map(index_col).collect();
                schema.tables[ti].uniques.push(KeyDef {
                    name: name.map(|n| ident_of(&n)).unwrap_or_default(),
                    columns: cols,
                });
            }
        }
        Statement::CreateIndex(_) => {}
        Statement::Comment {
            object_type,
            object_name,
            comment,
            ..
        } => {
            let text = comment.unwrap_or_default();
            let parts: Vec<String> = object_name
                .0
                .iter()
                .filter_map(|p| p.as_ident())
                .map(|i| i.value.clone())
                .collect();
            match object_type {
                CommentObject::Table => {
                    if let Some(ti) = parts.last().and_then(|n| schema.find(n)) {
                        schema.tables[ti].comment = text;
                    }
                }
                CommentObject::Column if parts.len() >= 2 => {
                    if let Some(ti) = schema.find(&parts[parts.len() - 2]) {
                        let schema_table = &mut schema.tables[ti];
                        if let Some(ci) = schema_table.column(&parts[parts.len() - 1]) {
                            schema_table.columns[ci].comment = text;
                        }
                    }
                }
                _ => {}
            }
        }
        other => {
            let Some(other) = changes::statement(schema, other) else {
                return;
            };
            let text = other.to_string();
            warnings.push(tr!(
                "reverse.ddl.statement_ignored",
                line = line,
                keyword = keyword_of(&text)
            ));
        }
    }
}

/// Truncates `message` to 60 characters for use in warnings.
fn short(message: &str) -> String {
    let text: String = message.chars().take(60).collect();
    text
}

/// Adds a table; a second table with the same name (ignoring case) is skipped with a warning.
fn create_table(schema: &mut Schema, ct: CreateTable, line: usize, warnings: &mut Vec<String>) {
    let name = ident_of(&ct.name);
    if schema
        .find(&name)
        .and_then(|i| schema.tables.get(i))
        .is_some_and(|table| table.name.eq_ignore_ascii_case(&name))
    {
        if ct.if_not_exists {
            return;
        }
        warnings.push(tr!("reverse.ddl.duplicate_table", line = line, name = name));
        return;
    }
    let mut schema_table = SchemaTable {
        name,
        ..Default::default()
    };
    if let Some(comment_def) = &ct.comment {
        schema_table.comment = comment_def.to_string();
    }
    for column_def in ct.columns {
        column(&mut schema_table, column_def);
    }
    for constraint in ct.constraints {
        table_constraint(&mut schema_table, constraint, line, warnings);
    }
    schema.tables.push(schema_table);
}

/// Adds a column, translating its options: `NOT NULL`, `DEFAULT`, inline primary key, unique and references, and comment. Options without a model counterpart are kept as text in `extra`.
pub(super) fn column(schema_table: &mut SchemaTable, column_def: sqlparser::ast::ColumnDef) {
    let mut col = SchemaColumn::new(
        column_def.name.value.clone(),
        column_def.data_type.to_string(),
    );
    let mut extra: Vec<String> = Vec::new();
    for od in column_def.options {
        let cname = od
            .name
            .as_ref()
            .map(|n| n.value.clone())
            .unwrap_or_default();
        match od.option {
            ColumnOption::Null => col.nullable = true,
            ColumnOption::NotNull => col.nullable = false,
            ColumnOption::Default(expr) => col.default = Some(expr.to_string()),
            ColumnOption::PrimaryKey(_) => {
                col.nullable = false;
                schema_table.primary_key = Some(KeyDef {
                    name: cname,
                    columns: vec![col.name.clone()],
                });
            }
            ColumnOption::Unique(_) => schema_table.uniques.push(KeyDef {
                name: cname,
                columns: vec![col.name.clone()],
            }),
            ColumnOption::ForeignKey(fk) => schema_table.foreign_keys.push(ForeignKeyDef {
                name: cname,
                columns: vec![col.name.clone()],
                ref_table: ident_of(&fk.foreign_table),
                ref_columns: fk
                    .referred_columns
                    .iter()
                    .map(|i| i.value.clone())
                    .collect(),
                on_delete: action(&fk.on_delete),
                on_update: action(&fk.on_update),
            }),
            ColumnOption::Comment(comment) => col.comment = comment,
            other => extra.push(other.to_string()),
        }
    }
    col.extra = extra.join(" ");
    schema_table.columns.push(col);
}

/// Records a primary key, unique or foreign key constraint on `schema_table`. A primary key makes its columns not null; a second primary key replaces the first with a warning. Other constraint kinds (such as `CHECK`) are ignored.
fn table_constraint(
    schema_table: &mut SchemaTable,
    table_constraint: TableConstraint,
    line: usize,
    warnings: &mut Vec<String>,
) {
    match table_constraint {
        TableConstraint::PrimaryKey(pk) => {
            let cols: Vec<String> = pk.columns.iter().map(index_col).collect();
            for column_name in &cols {
                if let Some(i) = schema_table.column(column_name) {
                    schema_table.columns[i].nullable = false;
                }
            }
            if schema_table.primary_key.is_some() {
                warnings.push(tr!(
                    "reverse.ddl.multiple_pk",
                    line = line,
                    name = schema_table.name
                ));
            }
            schema_table.primary_key = Some(KeyDef {
                name: pk.name.map(|n| n.value).unwrap_or_default(),
                columns: cols,
            });
        }
        TableConstraint::Unique(unique) => schema_table.uniques.push(KeyDef {
            name: unique
                .name
                .or(unique.index_name)
                .map(|n| n.value)
                .unwrap_or_default(),
            columns: unique.columns.iter().map(index_col).collect(),
        }),
        TableConstraint::ForeignKey(fk) => schema_table.foreign_keys.push(ForeignKeyDef {
            name: fk.name.map(|n| n.value).unwrap_or_default(),
            columns: fk.columns.iter().map(|i| i.value.clone()).collect(),
            ref_table: ident_of(&fk.foreign_table),
            ref_columns: fk
                .referred_columns
                .iter()
                .map(|i| i.value.clone())
                .collect(),
            on_delete: action(&fk.on_delete),
            on_update: action(&fk.on_update),
        }),
        _ => {}
    }
}

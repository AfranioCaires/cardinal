//! Folds parsed SQL statements into a [`Schema`].
//!
//! Handles `CREATE TABLE` (columns, inline and table constraints, table comment),
//! `ALTER TABLE ADD CONSTRAINT` and `ADD COLUMN`, `CREATE UNIQUE INDEX` and
//! `COMMENT ON TABLE/COLUMN`. Everything else is reported as ignored. Names are
//! reduced to their last part, so `public.users` and `users` are the same table.

use sqlparser::ast::{
    AlterTableOperation, ColumnOption, CommentObject, CreateIndex, CreateTable, Expr, IndexColumn,
    ObjectName, ReferentialAction, Statement, TableConstraint,
};

use super::split::keyword_of;
use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};
use cardinal_i18n::tr;

/// Last component of a possibly schema-qualified name, without quotes.
fn ident_of(name: &ObjectName) -> String {
    name.0
        .last()
        .and_then(|p| p.as_ident())
        .map(|i| i.value.clone())
        .unwrap_or_else(|| name.to_string())
}

/// Column name of an index entry; expressions are kept as their SQL text.
fn index_col(c: &IndexColumn) -> String {
    match &c.column.expr {
        Expr::Identifier(i) => i.value.clone(),
        Expr::CompoundIdentifier(v) => v.last().map(|i| i.value.clone()).unwrap_or_default(),
        e => e.to_string(),
    }
}

/// Text of a referential action, empty when none was given or it is the default `NO ACTION`.
fn action(a: &Option<ReferentialAction>) -> String {
    a.as_ref()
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
                    AlterTableOperation::AddColumn { column_def, .. } => {
                        let t = &mut schema.tables[ti];
                        column(t, column_def);
                    }
                    other => warnings.push(tr!(
                        "reverse.ddl.alter_ignored",
                        line = line,
                        operation = short(&other.to_string()),
                        name = name
                    )),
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
                        let t = &mut schema.tables[ti];
                        if let Some(ci) = t.column(&parts[parts.len() - 1]) {
                            t.columns[ci].comment = text;
                        }
                    }
                }
                _ => {}
            }
        }
        other => {
            let s = other.to_string();
            warnings.push(tr!(
                "reverse.ddl.statement_ignored",
                line = line,
                keyword = keyword_of(&s)
            ));
        }
    }
}

/// Truncates `s` to 60 characters for use in warnings.
fn short(s: &str) -> String {
    let s: String = s.chars().take(60).collect();
    s
}

/// Adds a table; a second table with the same name (ignoring case) is skipped with a warning.
fn create_table(schema: &mut Schema, ct: CreateTable, line: usize, warnings: &mut Vec<String>) {
    let name = ident_of(&ct.name);
    if schema
        .find(&name)
        .is_some_and(|i| schema.tables[i].name.eq_ignore_ascii_case(&name))
    {
        warnings.push(tr!("reverse.ddl.duplicate_table", line = line, name = name));
        return;
    }
    let mut t = SchemaTable {
        name,
        ..Default::default()
    };
    if let Some(c) = &ct.comment {
        t.comment = c.to_string();
    }
    for c in ct.columns {
        column(&mut t, c);
    }
    for c in ct.constraints {
        table_constraint(&mut t, c, line, warnings);
    }
    schema.tables.push(t);
}

/// Adds a column, translating its options: `NOT NULL`, `DEFAULT`, inline primary key, unique and references, and comment. Options without a model counterpart are kept as text in `extra`.
fn column(t: &mut SchemaTable, c: sqlparser::ast::ColumnDef) {
    let mut col = SchemaColumn::new(c.name.value.clone(), c.data_type.to_string());
    let mut extra: Vec<String> = Vec::new();
    for od in c.options {
        let cname = od
            .name
            .as_ref()
            .map(|n| n.value.clone())
            .unwrap_or_default();
        match od.option {
            ColumnOption::Null => col.nullable = true,
            ColumnOption::NotNull => col.nullable = false,
            ColumnOption::Default(e) => col.default = Some(e.to_string()),
            ColumnOption::PrimaryKey(_) => {
                col.nullable = false;
                t.primary_key = Some(KeyDef {
                    name: cname,
                    columns: vec![col.name.clone()],
                });
            }
            ColumnOption::Unique(_) => t.uniques.push(KeyDef {
                name: cname,
                columns: vec![col.name.clone()],
            }),
            ColumnOption::ForeignKey(fk) => t.foreign_keys.push(ForeignKeyDef {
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
            ColumnOption::Comment(s) => col.comment = s,
            other => extra.push(other.to_string()),
        }
    }
    col.extra = extra.join(" ");
    t.columns.push(col);
}

/// Records a primary key, unique or foreign key constraint on `t`. A primary key makes its columns not null; a second primary key replaces the first with a warning. Other constraint kinds (such as `CHECK`) are ignored.
fn table_constraint(
    t: &mut SchemaTable,
    c: TableConstraint,
    line: usize,
    warnings: &mut Vec<String>,
) {
    match c {
        TableConstraint::PrimaryKey(pk) => {
            let cols: Vec<String> = pk.columns.iter().map(index_col).collect();
            for c in &cols {
                if let Some(i) = t.column(c) {
                    t.columns[i].nullable = false;
                }
            }
            if t.primary_key.is_some() {
                warnings.push(tr!("reverse.ddl.multiple_pk", line = line, name = t.name));
            }
            t.primary_key = Some(KeyDef {
                name: pk.name.map(|n| n.value).unwrap_or_default(),
                columns: cols,
            });
        }
        TableConstraint::Unique(u) => t.uniques.push(KeyDef {
            name: u.name.or(u.index_name).map(|n| n.value).unwrap_or_default(),
            columns: u.columns.iter().map(index_col).collect(),
        }),
        TableConstraint::ForeignKey(fk) => t.foreign_keys.push(ForeignKeyDef {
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

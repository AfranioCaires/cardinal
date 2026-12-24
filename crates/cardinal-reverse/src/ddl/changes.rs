//! The statements by which a migration changes tables made earlier: drops, renames and column changes.

use sqlparser::ast::{
    AlterColumnOperation, AlterTableOperation, ColumnDef, ColumnOption, ColumnOptionDef, DataType,
    Ident, ObjectType, RenameTableNameKind, Statement,
};

use super::statements::{column, ident_of};
use crate::schema::{Schema, SchemaTable};

/// Applies a statement outside `CREATE`, `ALTER TABLE` and `COMMENT`; returns it when it is not supported.
pub(super) fn statement(schema: &mut Schema, statement: Statement) -> Option<Statement> {
    match statement {
        Statement::Drop {
            object_type: ObjectType::Table,
            names,
            ..
        } => {
            for name in &names {
                drop_table(schema, &ident_of(name));
            }
            None
        }
        Statement::Drop {
            object_type: ObjectType::Index,
            names,
            ..
        } => {
            for name in &names {
                drop_key(schema, &ident_of(name));
            }
            None
        }
        Statement::RenameTable(renames) => {
            for rename in &renames {
                rename_table(
                    schema,
                    &ident_of(&rename.old_name),
                    &ident_of(&rename.new_name),
                );
            }
            None
        }
        other => Some(other),
    }
}

/// Applies one `ALTER TABLE` operation to table `index`; returns it when it is not supported.
pub(super) fn alter(
    schema: &mut Schema,
    index: usize,
    operation: AlterTableOperation,
) -> Option<AlterTableOperation> {
    let Some(table_name) = schema.tables.get(index).map(|table| table.name.clone()) else {
        return Some(operation);
    };
    match operation {
        AlterTableOperation::DropColumn { column_names, .. } => {
            for name in &column_names {
                drop_column(schema, index, &name.value);
            }
        }
        AlterTableOperation::DropConstraint { name, .. }
        | AlterTableOperation::DropForeignKey { name, .. }
        | AlterTableOperation::DropIndex { name } => {
            if let Some(table) = schema.tables.get_mut(index) {
                drop_named(table, &name.value);
            }
        }
        AlterTableOperation::DropPrimaryKey { .. } => {
            if let Some(table) = schema.tables.get_mut(index) {
                table.primary_key = None;
            }
        }
        AlterTableOperation::RenameColumn {
            old_column_name,
            new_column_name,
        } => rename_column(schema, index, &old_column_name.value, new_column_name.value),
        AlterTableOperation::RenameTable { table_name: target } => {
            let (RenameTableNameKind::As(target) | RenameTableNameKind::To(target)) = target;
            rename_table(schema, &table_name, &ident_of(&target));
        }
        AlterTableOperation::AlterColumn { column_name, op } => {
            let table = schema.tables.get_mut(index)?;
            let position = table.column(&column_name.value)?;
            let changed = table.columns.get_mut(position)?;
            match op {
                AlterColumnOperation::SetNotNull => changed.nullable = false,
                AlterColumnOperation::DropNotNull => changed.nullable = true,
                AlterColumnOperation::SetDefault { value } => {
                    changed.default = Some(value.to_string())
                }
                AlterColumnOperation::DropDefault => changed.default = None,
                AlterColumnOperation::SetDataType { data_type, .. } => {
                    changed.data_type = data_type.to_string()
                }
                other => {
                    return Some(AlterTableOperation::AlterColumn {
                        column_name,
                        op: other,
                    })
                }
            }
        }
        AlterTableOperation::ModifyColumn {
            col_name,
            data_type,
            options,
            ..
        } => {
            let old = col_name.value.clone();
            redefine(schema, index, &old, col_name, data_type, options);
        }
        AlterTableOperation::ChangeColumn {
            old_name,
            new_name,
            data_type,
            options,
            ..
        } => redefine(schema, index, &old_name.value, new_name, data_type, options),
        other => return Some(other),
    }
    None
}

/// MySQL's `MODIFY` and `CHANGE`: the column takes a whole new definition and keeps its position and keys.
fn redefine(
    schema: &mut Schema,
    index: usize,
    old: &str,
    name: Ident,
    data_type: DataType,
    options: Vec<ColumnOption>,
) {
    rename_column(schema, index, old, name.value.clone());
    let Some(table) = schema.tables.get_mut(index) else {
        return;
    };
    let Some(position) = table.column(&name.value) else {
        return;
    };
    let definition = ColumnDef {
        name,
        data_type,
        options: options
            .into_iter()
            .map(|option| ColumnOptionDef { name: None, option })
            .collect(),
    };
    column(table, definition);
    if let Some(changed) = table.columns.pop() {
        if let Some(slot) = table.columns.get_mut(position) {
            *slot = changed;
        }
    }
}

fn same(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

fn drop_table(schema: &mut Schema, name: &str) {
    let Some(index) = schema.find(name) else {
        return;
    };
    let removed = schema.tables.remove(index);
    for table in &mut schema.tables {
        table
            .foreign_keys
            .retain(|key| !same(&key.ref_table, &removed.name));
    }
}

fn drop_column(schema: &mut Schema, index: usize, name: &str) {
    let Some(table) = schema.tables.get_mut(index) else {
        return;
    };
    let Some(position) = table.column(name) else {
        return;
    };
    table.columns.remove(position);
    let uses = |columns: &[String]| columns.iter().any(|column| same(column, name));
    if table
        .primary_key
        .as_ref()
        .is_some_and(|key| uses(&key.columns))
    {
        table.primary_key = None;
    }
    table.uniques.retain(|key| !uses(&key.columns));
    table.foreign_keys.retain(|key| !uses(&key.columns));
    let table_name = table.name.clone();
    for table in &mut schema.tables {
        table
            .foreign_keys
            .retain(|key| !(same(&key.ref_table, &table_name) && uses(&key.ref_columns)));
    }
}

fn drop_named(table: &mut SchemaTable, name: &str) {
    if table
        .primary_key
        .as_ref()
        .is_some_and(|key| same(&key.name, name))
    {
        table.primary_key = None;
    }
    table.uniques.retain(|key| !same(&key.name, name));
    table.foreign_keys.retain(|key| !same(&key.name, name));
}

fn drop_key(schema: &mut Schema, name: &str) {
    for table in &mut schema.tables {
        table.uniques.retain(|key| !same(&key.name, name));
    }
}

fn rename_table(schema: &mut Schema, old: &str, new: &str) {
    let Some(index) = schema.find(old) else {
        return;
    };
    let Some(table) = schema.tables.get_mut(index) else {
        return;
    };
    let previous = std::mem::replace(&mut table.name, new.to_string());
    for table in &mut schema.tables {
        for key in &mut table.foreign_keys {
            if same(&key.ref_table, &previous) {
                key.ref_table = new.to_string();
            }
        }
    }
}

fn rename_column(schema: &mut Schema, index: usize, old: &str, new: String) {
    let Some(table) = schema.tables.get_mut(index) else {
        return;
    };
    let Some(position) = table.column(old) else {
        return;
    };
    if let Some(renamed) = table.columns.get_mut(position) {
        renamed.name.clone_from(&new);
    }
    let rename = |columns: &mut Vec<String>| {
        for column in columns.iter_mut().filter(|column| same(column, old)) {
            column.clone_from(&new);
        }
    };
    if let Some(key) = &mut table.primary_key {
        rename(&mut key.columns);
    }
    for key in &mut table.uniques {
        rename(&mut key.columns);
    }
    for key in &mut table.foreign_keys {
        rename(&mut key.columns);
    }
    let table_name = table.name.clone();
    for table in &mut schema.tables {
        for key in &mut table.foreign_keys {
            if same(&key.ref_table, &table_name) {
                rename(&mut key.ref_columns);
            }
        }
    }
}

use cardinal_core::{edit, extra, Diagram, ElementId, ElementKind};
use cardinal_i18n::tr;

use super::Fix;

/// Data types offered for a field that has none, the same ones the SQL panel offers.
pub const FIELD_TYPES: [&str; 4] = ["INTEGER", "VARCHAR(100)", "DATE", "DECIMAL(10,2)"];

impl Fix {
    /// What the undo history and the fix button call this repair.
    pub fn label(self) -> &'static str {
        match self {
            Fix::AddPrimaryKey => tr!("check.fix_add_pk"),
            Fix::AddField => tr!("check.fix_add_field"),
            Fix::AddIdentifier => tr!("check.fix_add_identifier"),
            Fix::IndexForeignKeys => tr!("check.fix_index_fks"),
            Fix::SetFieldType { .. } => tr!("sql_panel.edit_set_type"),
        }
    }
}

/// Applies `fix` to `target`, the main element of its finding; a field without a type gets `data_type`.
pub fn repair(diagram: &mut Diagram, target: ElementId, fix: Fix, data_type: &str) {
    match fix {
        Fix::AddPrimaryKey => {
            edit::add_field(diagram, target, true, false);
        }
        Fix::AddField => {
            edit::add_field(diagram, target, false, false);
        }
        Fix::AddIdentifier => {
            edit::add_attribute(diagram, target, "*id");
        }
        Fix::IndexForeignKeys => {
            extra::set_indexes_foreign_keys(&mut diagram.extra, true);
        }
        Fix::SetFieldType { field } => {
            let column = diagram.get_mut(target).and_then(|e| match &mut e.kind {
                ElementKind::Table(table) => table.fields.get_mut(field),
                _ => None,
            });
            if let Some(field) = column {
                field.data_type = data_type.into();
            }
        }
    }
}

//! Keys and foreign keys declared with `@@id`, `@@unique` and `@relation`.

use super::native::referential;
use super::parse::Parsed;
use super::syntax::{list_items, unquote, PModel};
use crate::schema::{ForeignKeyDef, KeyDef, SchemaTable};

/// Adds the block-level keys of `p_model` to `schema_table`, and a foreign key for each relation field that names its
/// `fields`.
///
/// Only the owning side of a relation (the one with `fields:` and `references:`) yields a key.
/// Field names are translated to column names through `@map`.
pub(super) fn add_keys_and_relations(
    parsed: &Parsed,
    p_model: &PModel,
    schema_table: &mut SchemaTable,
) {
    let model = |name: &str| parsed.models.iter().find(|m| m.name == name);
    let col_of = |field: &str| {
        p_model
            .field(field)
            .map(|f| f.db_name())
            .unwrap_or_else(|| field.to_string())
    };
    for attr in &p_model.block {
        match attr.name.as_str() {
            "id" => {
                let cols = list_items(attr.arg("fields", Some(0)).unwrap_or(""))
                    .iter()
                    .map(|c| col_of(c))
                    .collect();
                schema_table.primary_key = Some(KeyDef {
                    name: attr.arg("map", None).map(unquote).unwrap_or_default(),
                    columns: cols,
                });
            }
            "unique" => {
                let cols = list_items(attr.arg("fields", Some(0)).unwrap_or(""))
                    .iter()
                    .map(|c| col_of(c))
                    .collect();
                schema_table.uniques.push(KeyDef {
                    name: attr.arg("map", None).map(unquote).unwrap_or_default(),
                    columns: cols,
                });
            }
            _ => {}
        }
    }
    for p_field in &p_model.fields {
        let Some(target) = model(&p_field.ty) else {
            continue;
        };
        let Some(rel) = p_field.attr("relation") else {
            continue;
        };
        let Some(fields) = rel.arg("fields", None) else {
            continue;
        };
        let refs = list_items(rel.arg("references", None).unwrap_or(""));
        schema_table.foreign_keys.push(ForeignKeyDef {
            name: rel.arg("map", None).map(unquote).unwrap_or_default(),
            columns: list_items(fields).iter().map(|c| col_of(c)).collect(),
            ref_table: target.db_name(),
            ref_columns: refs
                .iter()
                .map(|r| {
                    target
                        .field(r)
                        .map(|x| x.db_name())
                        .unwrap_or_else(|| r.clone())
                })
                .collect(),
            on_delete: rel
                .arg("onDelete", None)
                .map(referential)
                .unwrap_or_default(),
            on_update: rel
                .arg("onUpdate", None)
                .map(referential)
                .unwrap_or_default(),
        });
    }
}

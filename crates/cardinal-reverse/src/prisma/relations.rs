//! Keys and foreign keys declared with `@@id`, `@@unique` and `@relation`.

use super::native::referential;
use super::parse::Parsed;
use super::syntax::{list_items, unquote, PModel};
use crate::schema::{ForeignKeyDef, KeyDef, SchemaTable};

/// Adds the block-level keys of `m` to `t`, and a foreign key for each relation field that names its `fields`.
///
/// Only the owning side of a relation (the one with `fields:` and `references:`) yields a key.
/// Field names are translated to column names through `@map`.
pub(super) fn add_keys_and_relations(p: &Parsed, m: &PModel, t: &mut SchemaTable) {
    let model = |name: &str| p.models.iter().find(|m| m.name == name);
    let col_of = |field: &str| {
        m.field(field)
            .map(|f| f.db_name())
            .unwrap_or_else(|| field.to_string())
    };
    for a in &m.block {
        match a.name.as_str() {
            "id" => {
                let cols = list_items(a.arg("fields", Some(0)).unwrap_or(""))
                    .iter()
                    .map(|c| col_of(c))
                    .collect();
                t.primary_key = Some(KeyDef {
                    name: a.arg("map", None).map(unquote).unwrap_or_default(),
                    columns: cols,
                });
            }
            "unique" => {
                let cols = list_items(a.arg("fields", Some(0)).unwrap_or(""))
                    .iter()
                    .map(|c| col_of(c))
                    .collect();
                t.uniques.push(KeyDef {
                    name: a.arg("map", None).map(unquote).unwrap_or_default(),
                    columns: cols,
                });
            }
            _ => {}
        }
    }
    for f in m.fields.iter().filter(|f| model(&f.ty).is_some()) {
        let Some(rel) = f.attr("relation") else {
            continue;
        };
        let Some(fields) = rel.arg("fields", None) else {
            continue;
        };
        let target = model(&f.ty).unwrap();
        let refs = list_items(rel.arg("references", None).unwrap_or(""));
        t.foreign_keys.push(ForeignKeyDef {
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

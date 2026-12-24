//! Join tables for implicit many-to-many relations.

use std::collections::BTreeMap;

use super::parse::Parsed;
use super::syntax::{located, unquote, PField, PModel};
use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};
use cardinal_i18n::tr;

/// Adds the hidden `_<Relation>` table Prisma creates for each implicit many-to-many relation.
///
/// A relation is implicit when two list fields point at each other with no `fields:` on either
/// side. The table has columns `A` and `B` (the ids of the models in alphabetical order),
/// a composite primary key and cascading foreign keys, following Prisma's own layout. Models
/// without a single `@id` field cannot take part; that is reported as a warning.
pub(super) fn add_implicit_joins(parsed: &Parsed, schema: &mut Schema, warnings: &mut Vec<String>) {
    let model = |name: &str| parsed.models.iter().find(|m| m.name == name);
    let rel_name = |f: &PField| {
        f.attr("relation")
            .and_then(|a| a.arg("name", Some(0)))
            .map(unquote)
    };
    let mut joins: BTreeMap<String, (String, String)> = BTreeMap::new();
    // Prisma 8 has no implicit many-to-many relations.
    for p_model in parsed.models.iter().filter(|m| !m.next) {
        for p_field in p_model.fields.iter().filter(|p_field| {
            p_field.list
                && p_field
                    .attr("relation")
                    .and_then(|a| a.arg("fields", None))
                    .is_none()
        }) {
            let Some(other) = model(&p_field.ty) else {
                continue;
            };
            let name = rel_name(p_field);
            let back = other.fields.iter().find(|g| {
                g.list
                    && g.ty == p_model.name
                    && rel_name(g) == name
                    && !(other.name == p_model.name && g.name == p_field.name)
            });
            if back.is_none() {
                continue;
            }
            let (first, second) = if p_model.name <= other.name {
                (p_model.name.clone(), other.name.clone())
            } else {
                (other.name.clone(), p_model.name.clone())
            };
            let rname = name.unwrap_or_else(|| format!("{first}To{second}"));
            joins.entry(rname).or_insert((first, second));
        }
    }
    for (rname, (first, second)) in joins {
        let (Some(ma), Some(mb)) = (model(&first), model(&second)) else {
            continue;
        };
        let id_of = |p_model: &PModel| -> Option<(String, String)> {
            let p_field = p_model.fields.iter().find(|f| f.attr("id").is_some())?;
            let schema_table = schema.tables.iter().find(|t| t.name == p_model.db_name())?;
            let index = schema_table.column(&p_field.db_name())?;
            Some((
                schema_table.columns[index].name.clone(),
                cardinal_core::model::referencing_type(&schema_table.columns[index].data_type),
            ))
        };
        let (Some((ida, ta)), Some((idb, tb))) = (id_of(ma), id_of(mb)) else {
            warnings.push(located(
                &ma.file,
                tr!("reverse.prisma.implicit_needs_id", name = rname),
            ));
            continue;
        };
        let name = format!("_{rname}");
        warnings.push(located(
            &ma.file,
            tr!(
                "reverse.prisma.implicit_join",
                a = first,
                b = second,
                name = name
            ),
        ));
        schema.tables.push(SchemaTable {
            name: name.clone(),
            columns: vec![
                SchemaColumn {
                    nullable: false,
                    ..SchemaColumn::new("A", ta)
                },
                SchemaColumn {
                    nullable: false,
                    ..SchemaColumn::new("B", tb)
                },
            ],
            primary_key: Some(KeyDef {
                name: format!("{name}_AB_pkey"),
                columns: vec!["A".into(), "B".into()],
            }),
            foreign_keys: vec![
                ForeignKeyDef {
                    name: format!("{name}_A_fkey"),
                    columns: vec!["A".into()],
                    ref_table: ma.db_name(),
                    ref_columns: vec![ida],
                    on_delete: "CASCADE".into(),
                    on_update: "CASCADE".into(),
                },
                ForeignKeyDef {
                    name: format!("{name}_B_fkey"),
                    columns: vec!["B".into()],
                    ref_table: mb.db_name(),
                    ref_columns: vec![idb],
                    on_delete: "CASCADE".into(),
                    on_update: "CASCADE".into(),
                },
            ],
            ..Default::default()
        });
    }
}

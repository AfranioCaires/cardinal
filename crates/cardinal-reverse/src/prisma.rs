//! Prisma schema importer.
//!
//! [`import_prisma`] parses the `.prisma` text with a small hand-written parser (`parse`
//! and `syntax`; no Prisma engine is involved), then builds a [`Schema`](crate::Schema): `columns`
//! maps scalar fields and defaults to SQL types for the datasource provider, `relations`
//! turns `@relation(fields: ...)` into foreign keys and `@@id` / `@@unique` into keys, `joins`
//! adds the hidden join tables of implicit many-to-many relations, and `native` holds the
//! type and action tables. Constructs without an SQL equivalent (enums, scalar lists on
//! databases that lack them, MongoDB) are approximated and reported as warnings.

mod columns;
mod joins;
mod native;
mod parse;
mod relations;
mod syntax;

use crate::schema::{schema_to_imported, Schema, SchemaTable};
use crate::{Imported, ReverseError};
use cardinal_i18n::tr;

/// Imports the models of a Prisma schema as a logical diagram.
///
/// Fails with [`ReverseError::Syntax`] for text that is not a valid block structure and
/// [`ReverseError::NoTables`] when there is no `model`. Names follow `@map` and `@@map`.
pub fn import_prisma(text: &str) -> Result<Imported, ReverseError> {
    let mut warnings = Vec::new();
    let parsed = parse::parse(text, &mut warnings)?;
    if parsed.models.is_empty() {
        return Err(ReverseError::NoTables);
    }
    if parsed.provider == "mongodb" {
        warnings.push(tr!("reverse.prisma.mongodb").into());
    }
    let mut used_enums: Vec<&str> = Vec::new();

    let mut schema = Schema {
        name: tr!("reverse.prisma.model_name").into(),
        tables: Vec::new(),
    };
    for p_model in &parsed.models {
        let mut schema_table = SchemaTable {
            name: p_model.db_name(),
            comment: p_model.doc.clone(),
            ..Default::default()
        };
        columns::add_columns(
            &parsed,
            p_model,
            &mut schema_table,
            &mut used_enums,
            &mut warnings,
        );
        relations::add_keys_and_relations(&parsed, p_model, &mut schema_table);
        schema.tables.push(schema_table);
    }
    for enum_name in used_enums {
        warnings.push(tr!("reverse.prisma.enum_as_varchar", name = enum_name));
    }

    joins::add_implicit_joins(&parsed, &mut schema, &mut warnings);

    let mut imp = schema_to_imported(&schema);
    warnings.append(&mut imp.warnings);
    imp.warnings = warnings;
    Ok(imp)
}

#[cfg(test)]
mod tests;

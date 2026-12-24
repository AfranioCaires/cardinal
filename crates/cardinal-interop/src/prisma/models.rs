//! Builds the Prisma model list from logical tables: names, scalar fields, keys, uniques and defaults.

use std::collections::HashMap;
use std::collections::HashSet;

use cardinal_core::*;

use super::naming::{field_ident, pascal, quote, singular, RESERVED_MODELS};
use super::schema::{Model, Scalar};
use super::types::map_type;
use super::PrismaProvider;
use crate::dbml::{default_of, is_increment};
use crate::graph;
use crate::util::Namer;

/// Creates one [`Model`] per table that has at least one real field.
///
/// Returns the models, the names of skipped tables (separators only) and a map from table element to model index.
/// Model and field names are made unique and Prisma-safe; a field is optional unless it is not-null or a key.
pub(super) fn build_models<'a>(
    diagram: &'a Diagram,
    provider: PrismaProvider,
    reserved_too: &[&str],
) -> (Vec<Model<'a>>, Vec<String>, HashMap<ElementId, usize>) {
    let mut model_namer = Namer::folding();
    for reserved in RESERVED_MODELS.iter().chain(reserved_too) {
        model_namer.reserve(reserved);
    }
    let mut models: Vec<Model> = Vec::new();
    let mut skipped = Vec::new();
    let mut index_of: HashMap<ElementId, usize> = HashMap::new();
    for (element, table) in graph::tables(diagram) {
        if table.fields.iter().all(|f| f.separator) {
            skipped.push(element.text.clone());
            continue;
        }
        let name = model_namer.unique(&singular(&pascal(&element.text)));
        let mut namer = Namer::folding();
        let mut scalars = Vec::new();
        let mut of_field = Vec::new();
        for (i, field) in table.fields.iter().enumerate() {
            if field.separator {
                of_field.push(None);
                continue;
            }
            let fname = namer.unique(&field_ident(&field.name));
            let ty = map_type(&field.data_type, provider);
            let optional = !graph::not_null(table, i) && !graph::pk_fields(table).contains(&i);
            let comment = if ty.unknown {
                cardinal_i18n::tr!("interop.prisma_original_type", ty = field.data_type.trim())
            } else {
                String::new()
            };
            of_field.push(Some(scalars.len()));
            scalars.push(Scalar {
                name: fname,
                column: field.name.clone(),
                ty,
                optional,
                attrs: Vec::new(),
                doc: graph::describe(&field.dictionary, &field.notes),
                comment,
            });
        }
        index_of.insert(element.id, models.len());
        models.push(Model {
            el: element,
            table,
            name,
            scalars,
            of_field,
            block: Vec::new(),
            has_unique: false,
            ignored: false,
        });
    }
    (models, skipped, index_of)
}

/// Adds `@id` / `@@id`, `@unique` / `@@unique` and `@default` to each model, and records whether it has any unique criterion.
///
/// `native_names` allows `map:` names on keys, which only PostgreSQL and SQL Server support.
/// Defaults are translated only when the literal fits the Prisma type (numbers, quoted strings, booleans, now()).
pub(super) fn add_keys_and_defaults(models: &mut [Model], native_names: bool) {
    for model in models.iter_mut() {
        let table = model.table;
        let pk: Vec<usize> = graph::pk_fields(table)
            .into_iter()
            .filter_map(|i| model.of_field.get(i).copied().flatten())
            .collect();
        let pk_name = table
            .constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::PrimaryKey)
            .map(|c| c.name.trim().to_string())
            .filter(|n| !n.is_empty() && native_names);
        let map = |n: &Option<String>| n.as_ref().map(|n| format!("map: {}", quote(n)));
        match pk.len() {
            0 => {}
            1 => {
                let scalar = &mut model.scalars[pk[0]];
                scalar.attrs.push(match map(&pk_name) {
                    Some(mp) => format!("@id({mp})"),
                    None => "@id".into(),
                });
                let field = &table.fields[table
                    .fields
                    .iter()
                    .enumerate()
                    .position(|(i, _)| model.of_field[i] == Some(pk[0]))
                    .unwrap_or(0)];
                if (is_increment(field) || scalar.ty.serial)
                    && matches!(scalar.ty.base, "Int" | "BigInt")
                {
                    scalar.attrs.push("@default(autoincrement())".into());
                }
                model.has_unique = true;
            }
            _ => {
                let names: Vec<&str> = pk.iter().map(|&i| model.scalars[i].name.as_str()).collect();
                let mp = map(&pk_name).map(|x| format!(", {x}")).unwrap_or_default();
                model
                    .block
                    .push(format!("@@id([{}]{mp})", names.join(", ")));
                model.has_unique = true;
            }
        }
        let mut done: HashSet<Vec<usize>> = HashSet::new();
        done.insert({
            let mut sorted = pk;
            sorted.sort_unstable();
            sorted
        });
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique)
        {
            let mut cols: Vec<usize> = constraint
                .fields
                .iter()
                .filter_map(|&i| model.of_field.get(i).copied().flatten())
                .collect();
            if cols.is_empty() {
                continue;
            }
            let mut key = cols.clone();
            key.sort_unstable();
            if !done.insert(key) {
                continue;
            }
            cols.dedup();
            let mp = if constraint.name.trim().is_empty() {
                None
            } else {
                Some(format!("map: {}", quote(constraint.name.trim())))
            };
            if cols.len() == 1 {
                model.scalars[cols[0]].attrs.push(
                    mp.map(|x| format!("@unique({x})"))
                        .unwrap_or_else(|| "@unique".into()),
                );
            } else {
                let names: Vec<&str> = cols
                    .iter()
                    .map(|&i| model.scalars[i].name.as_str())
                    .collect();
                model.block.push(format!(
                    "@@unique([{}]{})",
                    names.join(", "),
                    mp.map(|x| format!(", {x}")).unwrap_or_default()
                ));
            }
            model.has_unique = true;
        }
        for (i, field) in table.fields.iter().enumerate() {
            if let Some(scalar_index) = model.of_field[i] {
                if field.unique && done.insert(vec![scalar_index]) {
                    model.scalars[scalar_index].attrs.push("@unique".into());
                    model.has_unique = true;
                }
            }
        }
        for (i, field) in table.fields.iter().enumerate() {
            let Some(scalar_index) = model.of_field[i] else {
                continue;
            };
            let sc = &mut model.scalars[scalar_index];
            if sc.attrs.iter().any(|a| a.starts_with("@default")) {
                continue;
            }
            if let Some(text) = default_of(&field.complement) {
                let up = text.to_uppercase();
                let val = match sc.ty.base {
                    "Int" | "BigInt" | "Float" | "Decimal" if text.parse::<f64>().is_ok() => {
                        Some(text)
                    }
                    "String" if text.starts_with('\'') => Some(quote(text.trim_matches('\''))),
                    "Boolean" if up == "TRUE" || up == "1" => Some("true".into()),
                    "Boolean" if up == "FALSE" || up == "0" => Some("false".into()),
                    "DateTime"
                        if up.starts_with("CURRENT_TIMESTAMP")
                            || up.starts_with("NOW")
                            || up.starts_with("GETDATE")
                            || up.starts_with("SYSDATE") =>
                    {
                        Some("now()".into())
                    }
                    _ => None,
                };
                if let Some(val) = val {
                    sc.attrs.push(format!("@default({val})"));
                }
            }
        }
    }
}

//! Builds a logical [`Diagram`] from a [`Schema`].
//!
//! Each table becomes a table element with its constraints; foreign keys are added
//! in a second pass, once every table has an id. Arranging the tables is left to the caller. Problems
//! (a key column that does not exist, a foreign key to an unknown table) are
//! warnings: the offending constraint is skipped and the rest imported.

use cardinal_core::geom::Rect;
use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::{Schema, SchemaTable};
use crate::Imported;
use cardinal_core::edit::add_foreign_key;

/// Converts `schema` to a logical diagram, not yet laid out, and the warnings found on the way.
///
/// A primary key makes its columns `primary_key` fields; a single-column unique key
/// sets `unique`. A unique key that repeats an existing constraint on the same columns is
/// dropped. Column complements are rebuilt as `NOT NULL`, `DEFAULT x` and the `extra`
/// text. A foreign key with no referenced columns points at the primary key of the parent,
/// and is skipped with a warning if the parent has none or the column counts differ.
pub fn schema_to_imported(schema: &Schema) -> Imported {
    let mut warnings = Vec::new();
    let mut diagram = Diagram::new(
        DiagramKind::Logical,
        if schema.name.is_empty() {
            tr!("reverse.imported_model").to_string()
        } else {
            schema.name.clone()
        },
    );
    let mut ids: Vec<ElementId> = Vec::new();
    let resolve = |table: &SchemaTable,
                   cols: &[String],
                   what: &str,
                   warnings: &mut Vec<String>|
     -> Option<Vec<usize>> {
        let mut out = Vec::new();
        for column in cols {
            match table.column(column) {
                Some(i) => out.push(i),
                None => {
                    warnings.push(tr!(
                        "reverse.schema.missing_column",
                        table = table.name,
                        what = what,
                        column = column
                    ));
                    return None;
                }
            }
        }
        (!out.is_empty()).then_some(out)
    };

    for table in &schema.tables {
        let pk: Vec<usize> = table
            .primary_key
            .as_ref()
            .and_then(|k| {
                resolve(
                    table,
                    &k.columns,
                    tr!("reverse.schema.what_pk"),
                    &mut warnings,
                )
            })
            .unwrap_or_default();
        let mut constraints = Vec::new();
        if !pk.is_empty() {
            constraints.push(Constraint {
                kind: ConstraintKind::PrimaryKey,
                name: table
                    .primary_key
                    .as_ref()
                    .map(|k| k.name.clone())
                    .unwrap_or_default(),
                fields: pk.clone(),
                ..Default::default()
            });
        }
        let mut single_unique = Vec::new();
        for unique in &table.uniques {
            let Some(cols) = resolve(
                table,
                &unique.columns,
                tr!("reverse.schema.what_unique"),
                &mut warnings,
            ) else {
                continue;
            };
            if constraints.iter().any(|c: &Constraint| c.fields == cols) {
                continue;
            }
            if cols.len() == 1 {
                single_unique.push(cols[0]);
            }
            constraints.push(Constraint {
                kind: ConstraintKind::Unique,
                name: unique.name.clone(),
                fields: cols,
                ..Default::default()
            });
        }
        let fields: Vec<Field> = table
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let complement = Complement {
                    not_null: (!c.nullable && !pk.contains(&i)).then_some(true),
                    default: c.default.clone(),
                    auto_increment: false,
                    rest: vec![c.extra.clone()],
                };
                Field {
                    name: c.name.clone(),
                    data_type: c.data_type.clone(),
                    complement: complement.write(),
                    primary_key: pk.contains(&i),
                    foreign_key: false,
                    unique: single_unique.contains(&i),
                    dictionary: c.comment.clone(),
                    ..Field::default()
                }
            })
            .collect();
        let (w, h) = cardinal_core::convert::estimate_table_size(&table.name, &fields);
        let id = diagram.add(
            ElementKind::Table(Table {
                fields,
                constraints,
                show_constraints: true,
            }),
            Rect::new(0.0, 0.0, w, h),
            table.name.clone(),
        );
        if let Some(element) = diagram.get_mut(id) {
            element.dictionary = table.comment.clone();
        }
        ids.push(id);
    }

    for (ti, schema_table) in schema.tables.iter().enumerate() {
        for fk in &schema_table.foreign_keys {
            let Some(pi) = schema.find(&fk.ref_table) else {
                warnings.push(tr!(
                    "reverse.schema.fk_unknown_table",
                    table = schema_table.name,
                    referenced = fk.ref_table
                ));
                continue;
            };
            let parent = &schema.tables[pi];
            let Some(local) = resolve(
                schema_table,
                &fk.columns,
                tr!("reverse.schema.what_fk"),
                &mut warnings,
            ) else {
                continue;
            };
            let referenced = if fk.ref_columns.is_empty() {
                let pk = parent
                    .primary_key
                    .as_ref()
                    .map(|k| k.columns.clone())
                    .unwrap_or_default();
                if pk.is_empty() {
                    warnings.push(tr!(
                        "reverse.schema.fk_no_columns",
                        table = schema_table.name,
                        referenced = parent.name
                    ));
                    continue;
                }
                pk
            } else {
                fk.ref_columns.clone()
            };
            let Some(remote) = resolve(
                parent,
                &referenced,
                &tr!("reverse.schema.what_fk_from", table = schema_table.name),
                &mut warnings,
            ) else {
                continue;
            };
            if remote.len() != local.len() {
                warnings.push(tr!(
                    "reverse.schema.fk_column_count",
                    table = schema_table.name,
                    referenced = parent.name
                ));
                continue;
            }
            let constraint = Constraint {
                name: fk.name.clone(),
                fields: local,
                referenced_fields: remote,
                on_update: fk.on_update.clone(),
                on_delete: fk.on_delete.clone(),
                ..Default::default()
            };
            add_foreign_key(&mut diagram, ids[ti], ids[pi], constraint, None);
        }
    }
    Imported { diagram, warnings }
}

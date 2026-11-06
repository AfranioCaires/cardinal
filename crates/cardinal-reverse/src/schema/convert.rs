//! Builds a logical [`Diagram`] from a [`Schema`].
//!
//! Each table becomes a table element with its constraints; foreign keys are added
//! in a second pass, once every table has an id, and a layout is applied last. Problems
//! (a key column that does not exist, a foreign key to an unknown table) are
//! warnings: the offending constraint is skipped and the rest imported.

use cardinal_core::geom::Rect;
use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::foreign_key::add_foreign_key;
use super::{Schema, SchemaTable};
use crate::Imported;

/// The diagram of [`schema_to_imported`], dropping the warnings.
pub fn schema_to_diagram(schema: &Schema) -> Diagram {
    schema_to_imported(schema).diagram
}

/// Converts `schema` to a laid-out logical diagram and the warnings found on the way.
///
/// A primary key makes its columns `primary_key` fields; a single-column unique key
/// sets `unique`. A unique key that repeats an existing constraint on the same columns is
/// dropped. Column complements are rebuilt as `NOT NULL`, `DEFAULT x` and the `extra`
/// text. A foreign key with no referenced columns points at the primary key of the parent,
/// and is skipped with a warning if the parent has none or the column counts differ.
pub fn schema_to_imported(schema: &Schema) -> Imported {
    let mut warnings = Vec::new();
    let mut d = Diagram::new(
        DiagramKind::Logical,
        if schema.name.is_empty() {
            tr!("reverse.imported_model").to_string()
        } else {
            schema.name.clone()
        },
    );
    let mut ids: Vec<ElementId> = Vec::new();
    let resolve = |t: &SchemaTable,
                   cols: &[String],
                   what: &str,
                   warnings: &mut Vec<String>|
     -> Option<Vec<usize>> {
        let mut out = Vec::new();
        for c in cols {
            match t.column(c) {
                Some(i) => out.push(i),
                None => {
                    warnings.push(tr!(
                        "reverse.schema.missing_column",
                        table = t.name,
                        what = what,
                        column = c
                    ));
                    return None;
                }
            }
        }
        (!out.is_empty()).then_some(out)
    };

    for t in &schema.tables {
        let pk: Vec<usize> = t
            .primary_key
            .as_ref()
            .and_then(|k| resolve(t, &k.columns, tr!("reverse.schema.what_pk"), &mut warnings))
            .unwrap_or_default();
        let mut constraints = Vec::new();
        if !pk.is_empty() {
            constraints.push(Constraint {
                kind: ConstraintKind::PrimaryKey,
                name: t
                    .primary_key
                    .as_ref()
                    .map(|k| k.name.clone())
                    .unwrap_or_default(),
                fields: pk.clone(),
                ..Default::default()
            });
        }
        let mut single_unique = Vec::new();
        for u in &t.uniques {
            let Some(cols) = resolve(
                t,
                &u.columns,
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
                name: u.name.clone(),
                fields: cols,
                ..Default::default()
            });
        }
        let fields: Vec<Field> = t
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut parts: Vec<String> = Vec::new();
                if !c.nullable && !pk.contains(&i) {
                    parts.push("NOT NULL".into());
                }
                if let Some(def) = c.default.as_deref().filter(|s| !s.trim().is_empty()) {
                    parts.push(format!("DEFAULT {}", def.trim()));
                }
                if !c.extra.trim().is_empty() {
                    parts.push(c.extra.trim().to_string());
                }
                Field {
                    name: c.name.clone(),
                    data_type: c.data_type.clone(),
                    complement: parts.join(" "),
                    primary_key: pk.contains(&i),
                    foreign_key: false,
                    unique: single_unique.contains(&i),
                    dictionary: c.comment.clone(),
                    ..Field::default()
                }
            })
            .collect();
        let (w, h) = cardinal_core::convert::estimate_table_size(&t.name, &fields);
        let id = d.add(
            ElementKind::Table(Table {
                fields,
                constraints,
                show_constraints: true,
                ..Default::default()
            }),
            Rect::new(0.0, 0.0, w, h),
            t.name.clone(),
        );
        if let Some(e) = d.get_mut(id) {
            e.dictionary = t.comment.clone();
        }
        ids.push(id);
    }

    for (ti, t) in schema.tables.iter().enumerate() {
        for fk in &t.foreign_keys {
            let Some(pi) = schema.find(&fk.ref_table) else {
                warnings.push(tr!(
                    "reverse.schema.fk_unknown_table",
                    table = t.name,
                    referenced = fk.ref_table
                ));
                continue;
            };
            let parent = &schema.tables[pi];
            let Some(local) = resolve(t, &fk.columns, tr!("reverse.schema.what_fk"), &mut warnings)
            else {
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
                        table = t.name,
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
                &tr!("reverse.schema.what_fk_from", table = t.name),
                &mut warnings,
            ) else {
                continue;
            };
            if remote.len() != local.len() {
                warnings.push(tr!(
                    "reverse.schema.fk_column_count",
                    table = t.name,
                    referenced = parent.name
                ));
                continue;
            }
            add_foreign_key(&mut d, ids[ti], ids[pi], local, remote, fk);
        }
    }
    cardinal_layout::layout_logical(&mut d, &cardinal_layout::LayoutOptions::default());
    Imported {
        diagram: d,
        warnings,
    }
}

//! Dictionary content for logical diagrams: one section per table with its fields and constraints.

use cardinal_core::*;
use cardinal_i18n::tr;

use super::{Grid, Part, Section};
use crate::graph;

/// Key markers for field `i` as `PK, FK, UQ`, from the field flags and the table constraints.
fn keys_of(table: &Table, i: usize, field: &Field) -> String {
    let mut k = Vec::new();
    if field.primary_key || graph::in_pk(table, i) {
        k.push("PK");
    }
    if field.foreign_key
        || table
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&i))
    {
        k.push("FK");
    }
    if graph::is_unique_col(table, i)
        || table
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Unique && c.fields.contains(&i))
    {
        k.push("UQ");
    }
    k.join(", ")
}

/// Builds one section per table, with a field grid (including the referenced `table.column` of foreign keys)
/// and the table constraints as bullets.
pub(super) fn build_logical(diagram: &Diagram) -> Vec<Part> {
    let mut sections = Vec::new();
    for (e, table) in graph::tables(diagram) {
        let mut rows = Vec::new();
        for (i, field) in table
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
        {
            let refs: Vec<String> = table
                .constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .filter_map(|c| {
                    let pos = c.fields.iter().position(|&x| x == i)?;
                    let element = c.references.and_then(|r| diagram.get(r))?;
                    let col = c
                        .referenced_fields
                        .get(pos)
                        .and_then(|&j| element.table()?.fields.get(j))
                        .map(|f| f.name.clone())
                        .unwrap_or_else(|| "?".into());
                    Some(format!("{}.{}", element.text, col))
                })
                .collect();
            rows.push(vec![
                field.name.clone(),
                field.data_type.trim().to_string(),
                keys_of(table, i, field),
                field.complement.trim().to_string(),
                refs.join(", "),
                graph::describe(&field.dictionary, &field.notes),
            ]);
        }
        let mut bullets = Vec::new();
        for c in &table.constraints {
            let cols = graph::col_names(table, &c.fields).join(", ");
            let name = if c.name.trim().is_empty() {
                String::new()
            } else {
                format!(" «{}»", c.name.trim())
            };
            match c.kind {
                ConstraintKind::PrimaryKey => {
                    bullets.push(tr!("interop.dict.primary_key", name = name, cols = cols))
                }
                ConstraintKind::Unique => {
                    bullets.push(tr!("interop.dict.unique", name = name, cols = cols))
                }
                ConstraintKind::ForeignKey => {
                    let target = c
                        .references
                        .and_then(|r| diagram.get(r))
                        .map(|p| {
                            let rc = p
                                .table()
                                .map(|pt| graph::col_names(pt, &c.referenced_fields).join(", "))
                                .unwrap_or_default();
                            format!("{} ({rc})", p.text)
                        })
                        .unwrap_or_else(|| tr!("interop.dict.undefined_table").into());
                    let mut text = tr!(
                        "interop.dict.foreign_key",
                        name = name,
                        cols = cols,
                        target = target
                    );
                    if !c.on_delete.trim().is_empty() {
                        text.push_str(&tr!("interop.dict.on_delete", action = c.on_delete.trim()));
                    }
                    if !c.on_update.trim().is_empty() {
                        text.push_str(&tr!("interop.dict.on_update", action = c.on_update.trim()));
                    }
                    bullets.push(text);
                }
            }
        }
        sections.push(Section {
            title: e.text.clone(),
            tag: None,
            desc: graph::describe(&e.dictionary, &e.notes),
            facts: Vec::new(),
            grid: Some(Grid {
                headers: vec![
                    tr!("interop.dict.col_field"),
                    tr!("interop.dict.col_type"),
                    tr!("interop.dict.col_key"),
                    tr!("interop.dict.col_modifiers"),
                    tr!("interop.dict.col_reference"),
                    tr!("interop.dict.col_description"),
                ],
                rows,
            }),
            bullets,
            bullets_title: tr!("interop.dict.constraints"),
        });
    }
    vec![Part {
        title: tr!("interop.dict.tables"),
        sections,
    }]
}

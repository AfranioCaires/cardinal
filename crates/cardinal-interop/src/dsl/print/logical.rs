//! Printing of logical diagrams.

use std::collections::HashSet;

use super::*;
use crate::graph;

/// Constraints that field flags imply: one primary key over the flagged fields and one unique per flagged field.
///
/// Separator rows are ignored. A table whose constraints equal these is printed with flags on its fields and no constraint lines, and the builder recreates them.
pub(crate) fn derived_constraints(fields: &[Field]) -> Vec<Constraint> {
    let mut v = Vec::new();
    let pk: Vec<usize> = fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.primary_key && !f.separator)
        .map(|(i, _)| i)
        .collect();
    if !pk.is_empty() {
        v.push(Constraint {
            kind: ConstraintKind::PrimaryKey,
            fields: pk,
            ..Default::default()
        });
    }
    for (i, field) in fields.iter().enumerate() {
        if field.unique && !field.separator {
            v.push(Constraint {
                kind: ConstraintKind::Unique,
                fields: vec![i],
                ..Default::default()
            });
        }
    }
    v
}

/// Writes field `i` by name, or as `#i` when the name is empty, a separator or not unique in the table.
fn col_ref(table: &Table, i: usize) -> String {
    match table.fields.get(i) {
        Some(f)
            if !f.separator
                && !f.name.is_empty()
                && table
                    .fields
                    .iter()
                    .filter(|x| !x.separator && x.name == f.name)
                    .count()
                    == 1 =>
        {
            field_name(&f.name)
        }
        _ => format!("#{i}"),
    }
}

/// Writes a parenthesized list of field references.
fn cols(table: &Table, idx: &[usize]) -> String {
    format!(
        "({})",
        idx.iter()
            .map(|&i| col_ref(table, i))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Ids of the lines that already belong to a foreign key, so they are not printed as free `link`s.
fn fk_lines(diagram: &Diagram) -> HashSet<ElementId> {
    graph::tables(diagram)
        .flat_map(|(_, t)| {
            t.constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .filter_map(|c| c.line)
        })
        .collect()
}

/// Prints a logical diagram: tables, then links between tables not explained by a foreign key.
pub(super) fn logical(diagram: &Diagram) -> String {
    let mut text = String::new();
    header(&mut text, diagram, "logical");
    for (e, t) in graph::tables(diagram) {
        text.push('\n');
        text.push_str(&format!("table {}", name(&e.text)));
        clauses(&mut text, &e.notes, &e.dictionary);
        let derived = t.constraints == derived_constraints(&t.fields);
        if t.fields.is_empty() && derived {
            text.push_str(";\n");
            continue;
        }
        text.push_str(" {\n");
        let covered = |i: usize, k: ConstraintKind| {
            !derived
                && t.constraints
                    .iter()
                    .any(|c| c.kind == k && c.fields.contains(&i))
        };
        for (i, field) in t.fields.iter().enumerate() {
            if field.separator {
                text.push_str("  separator;\n");
                continue;
            }
            text.push_str(&format!("  {}", field_name(&field.name)));
            if !field.data_type.is_empty() {
                text.push_str(&format!(": {}", ty(&field.data_type)));
            }
            if field.primary_key && !covered(i, ConstraintKind::PrimaryKey) {
                text.push_str(" pk");
            }
            if field.foreign_key && !covered(i, ConstraintKind::ForeignKey) {
                text.push_str(" fk");
            }
            if field.unique && !covered(i, ConstraintKind::Unique) {
                text.push_str(" unique");
            }
            if !field.complement.is_empty() {
                text.push_str(&format!(" complement {}", quote(&field.complement)));
            }
            clauses(&mut text, &field.notes, &field.dictionary);
            text.push_str(";\n");
        }
        if !derived {
            let has_pk = t
                .constraints
                .iter()
                .any(|c| c.kind == ConstraintKind::PrimaryKey);
            let derives = t.fields.iter().enumerate().any(|(i, f)| {
                !f.separator
                    && ((f.primary_key && !has_pk)
                        || (f.unique && !covered(i, ConstraintKind::Unique)))
            });
            if t.constraints.is_empty() {
                text.push_str("  no constraints;\n");
            }
            if !t.constraints.is_empty() && derives {
                text.push_str("  explicit constraints;\n");
            }
            for c in &t.constraints {
                match c.kind {
                    ConstraintKind::PrimaryKey => {
                        text.push_str(&format!("  pk {}", cols(t, &c.fields)))
                    }
                    ConstraintKind::Unique => {
                        text.push_str(&format!("  unique {}", cols(t, &c.fields)))
                    }
                    ConstraintKind::ForeignKey => {
                        text.push_str(&format!("  fk {}", cols(t, &c.fields)));
                        let target = c.references.and_then(|r| diagram.get(r));
                        if let Some((p, pt)) = target.and_then(|p| Some((p, p.table()?))) {
                            text.push_str(&format!(" -> {}", name(&p.text)));
                            if !c.referenced_fields.is_empty() {
                                text.push_str(&format!(" {}", cols(pt, &c.referenced_fields)));
                            }
                        }
                        if !c.on_delete.is_empty() {
                            text.push_str(&format!(" on delete {}", quote(&c.on_delete)));
                        }
                        if !c.on_update.is_empty() {
                            text.push_str(&format!(" on update {}", quote(&c.on_update)));
                        }
                    }
                }
                if !c.name.is_empty() {
                    text.push_str(&format!(" name {}", quote(&c.name)));
                }
                if c.kind == ConstraintKind::ForeignKey {
                    if let Some(element_id) = c
                        .references
                        .filter(|r| diagram.get(*r).is_some_and(|x| x.table().is_some()))
                    {
                        if element_id != e.id {
                            let has_line = c
                                .line
                                .and_then(|l| diagram.get(l))
                                .is_some_and(|l| l.line().is_some());
                            if !has_line {
                                text.push_str(" no link");
                            } else {
                                let (a, b) = graph::fk_cards(diagram, e.id, c);
                                if (a, b) != (Card::ZeroMany, Card::OneOne) {
                                    text.push_str(&format!(" cardinality {} {}", card(a), card(b)));
                                }
                            }
                        }
                    }
                }
                text.push_str(";\n");
            }
        }
        text.push_str("}\n");
    }
    let used = fk_lines(diagram);
    let mut first = true;
    for le in diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some() && !used.contains(&e.id))
    {
        let Some(line) = le.line() else { continue };
        let (Some(a), Some(element)) = (
            line.a.element.and_then(|x| diagram.get(x)),
            line.line_end.element.and_then(|x| diagram.get(x)),
        ) else {
            continue;
        };
        if a.table().is_none() || element.table().is_none() {
            continue;
        }
        if first {
            text.push('\n');
            first = false;
        }
        text.push_str(&format!(
            "link {} -- {}",
            name(&a.text),
            name(&element.text)
        ));
        let (ca, cb) = graph::line_cards(diagram, le.id, a.id);
        if ca.is_some() || cb.is_some() {
            text.push_str(&format!(
                " cardinality {} {}",
                card(ca.unwrap_or(Card::ZeroMany)),
                card(cb.unwrap_or(Card::OneOne))
            ));
        }
        text.push_str(";\n");
    }
    accessories(&mut text, diagram);
    text
}

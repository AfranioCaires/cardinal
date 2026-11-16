//! Printing of logical diagrams.

use std::collections::HashSet;

use super::*;
use crate::graph;

/// Constraints that field flags imply: one primary key over the flagged fields and one unique per flagged field.
///
/// Separator rows are ignored. A table whose constraints equal these is printed with flags on its fields and no constraint lines, and the builder recreates them.
pub(crate) fn derived_constraints(fields: &[Field]) -> Vec<Constraint> {
    let mut constraints = Vec::new();
    let pk: Vec<usize> = fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.primary_key && !f.separator)
        .map(|(i, _)| i)
        .collect();
    if !pk.is_empty() {
        constraints.push(Constraint {
            kind: ConstraintKind::PrimaryKey,
            fields: pk,
            ..Default::default()
        });
    }
    for (i, field) in fields.iter().enumerate() {
        if field.unique && !field.separator {
            constraints.push(Constraint {
                kind: ConstraintKind::Unique,
                fields: vec![i],
                ..Default::default()
            });
        }
    }
    constraints
}

/// Writes field `i` by name, or as `#i` when the name is empty, a separator or not unique in the table.
fn col_ref(table: &Table, i: usize) -> String {
    match table.fields.get(i) {
        Some(field)
            if !field.separator
                && !field.name.is_empty()
                && table
                    .fields
                    .iter()
                    .filter(|x| !x.separator && x.name == field.name)
                    .count()
                    == 1 =>
        {
            field_name(&field.name)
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
    for (element, table) in graph::tables(diagram) {
        text.push('\n');
        text.push_str(&format!("table {}", name(&element.text)));
        clauses(&mut text, &element.notes, &element.dictionary);
        let derived = table.constraints == derived_constraints(&table.fields);
        if table.fields.is_empty() && derived {
            text.push_str(";\n");
            continue;
        }
        text.push_str(" {\n");
        let covered = |i: usize, kind: ConstraintKind| {
            !derived
                && table
                    .constraints
                    .iter()
                    .any(|c| c.kind == kind && c.fields.contains(&i))
        };
        for (i, field) in table.fields.iter().enumerate() {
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
            let has_pk = table
                .constraints
                .iter()
                .any(|c| c.kind == ConstraintKind::PrimaryKey);
            let derives = table.fields.iter().enumerate().any(|(i, field)| {
                !field.separator
                    && ((field.primary_key && !has_pk)
                        || (field.unique && !covered(i, ConstraintKind::Unique)))
            });
            if table.constraints.is_empty() {
                text.push_str("  no constraints;\n");
            }
            if !table.constraints.is_empty() && derives {
                text.push_str("  explicit constraints;\n");
            }
            for constraint in &table.constraints {
                match constraint.kind {
                    ConstraintKind::PrimaryKey => {
                        text.push_str(&format!("  pk {}", cols(table, &constraint.fields)))
                    }
                    ConstraintKind::Unique => {
                        text.push_str(&format!("  unique {}", cols(table, &constraint.fields)))
                    }
                    ConstraintKind::ForeignKey => {
                        text.push_str(&format!("  fk {}", cols(table, &constraint.fields)));
                        let target = constraint.references.and_then(|r| diagram.get(r));
                        if let Some((referenced, pt)) = target.and_then(|p| Some((p, p.table()?))) {
                            text.push_str(&format!(" -> {}", name(&referenced.text)));
                            if !constraint.referenced_fields.is_empty() {
                                text.push_str(&format!(
                                    " {}",
                                    cols(pt, &constraint.referenced_fields)
                                ));
                            }
                        }
                        if !constraint.on_delete.is_empty() {
                            text.push_str(&format!(" on delete {}", quote(&constraint.on_delete)));
                        }
                        if !constraint.on_update.is_empty() {
                            text.push_str(&format!(" on update {}", quote(&constraint.on_update)));
                        }
                    }
                }
                if !constraint.name.is_empty() {
                    text.push_str(&format!(" name {}", quote(&constraint.name)));
                }
                if constraint.kind == ConstraintKind::ForeignKey {
                    if let Some(element_id) = constraint
                        .references
                        .filter(|r| diagram.get(*r).is_some_and(|x| x.table().is_some()))
                    {
                        if element_id != element.id {
                            let has_line = constraint
                                .line
                                .and_then(|l| diagram.get(l))
                                .is_some_and(|l| l.line().is_some());
                            if !has_line {
                                text.push_str(" no link");
                            } else {
                                let (child_card, parent_card) =
                                    graph::fk_cards(diagram, element.id, constraint);
                                if (child_card, parent_card) != (Card::ZeroMany, Card::OneOne) {
                                    text.push_str(&format!(
                                        " cardinality {} {}",
                                        card(child_card),
                                        card(parent_card)
                                    ));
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
        let (Some(from), Some(to)) = (
            line.a.element.and_then(|x| diagram.get(x)),
            line.line_end.element.and_then(|x| diagram.get(x)),
        ) else {
            continue;
        };
        if from.table().is_none() || to.table().is_none() {
            continue;
        }
        if first {
            text.push('\n');
            first = false;
        }
        text.push_str(&format!("link {} -- {}", name(&from.text), name(&to.text)));
        let (ca, cb) = graph::line_cards(diagram, le.id, from.id);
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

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
    for (i, f) in fields.iter().enumerate() {
        if f.unique && !f.separator {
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
fn col_ref(t: &Table, i: usize) -> String {
    match t.fields.get(i) {
        Some(f)
            if !f.separator
                && !f.name.is_empty()
                && t.fields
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
fn cols(t: &Table, idx: &[usize]) -> String {
    format!(
        "({})",
        idx.iter()
            .map(|&i| col_ref(t, i))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Ids of the lines that already belong to a foreign key, so they are not printed as free `link`s.
fn fk_lines(d: &Diagram) -> HashSet<ElementId> {
    graph::tables(d)
        .flat_map(|(_, t)| {
            t.constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .filter_map(|c| c.line)
        })
        .collect()
}

/// Prints a logical diagram: tables, then links between tables not explained by a foreign key.
pub(super) fn logical(d: &Diagram) -> String {
    let mut o = String::new();
    header(&mut o, d, "logical");
    for (e, t) in graph::tables(d) {
        o.push('\n');
        o.push_str(&format!("table {}", name(&e.text)));
        clauses(&mut o, &e.notes, &e.dictionary);
        let derived = t.constraints == derived_constraints(&t.fields);
        if t.fields.is_empty() && derived {
            o.push_str(";\n");
            continue;
        }
        o.push_str(" {\n");
        let covered = |i: usize, k: ConstraintKind| {
            !derived
                && t.constraints
                    .iter()
                    .any(|c| c.kind == k && c.fields.contains(&i))
        };
        for (i, f) in t.fields.iter().enumerate() {
            if f.separator {
                o.push_str("  separator;\n");
                continue;
            }
            o.push_str(&format!("  {}", field_name(&f.name)));
            if !f.data_type.is_empty() {
                o.push_str(&format!(": {}", ty(&f.data_type)));
            }
            if f.primary_key && !covered(i, ConstraintKind::PrimaryKey) {
                o.push_str(" pk");
            }
            if f.foreign_key && !covered(i, ConstraintKind::ForeignKey) {
                o.push_str(" fk");
            }
            if f.unique && !covered(i, ConstraintKind::Unique) {
                o.push_str(" unique");
            }
            if !f.complement.is_empty() {
                o.push_str(&format!(" complement {}", quote(&f.complement)));
            }
            clauses(&mut o, &f.notes, &f.dictionary);
            o.push_str(";\n");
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
                o.push_str("  no constraints;\n");
            }
            if !t.constraints.is_empty() && derives {
                o.push_str("  explicit constraints;\n");
            }
            for c in &t.constraints {
                match c.kind {
                    ConstraintKind::PrimaryKey => {
                        o.push_str(&format!("  pk {}", cols(t, &c.fields)))
                    }
                    ConstraintKind::Unique => {
                        o.push_str(&format!("  unique {}", cols(t, &c.fields)))
                    }
                    ConstraintKind::ForeignKey => {
                        o.push_str(&format!("  fk {}", cols(t, &c.fields)));
                        let target = c
                            .references
                            .and_then(|r| d.get(r))
                            .filter(|r| r.table().is_some());
                        if let Some(p) = target {
                            let pt = p.table().unwrap();
                            o.push_str(&format!(" -> {}", name(&p.text)));
                            if !c.referenced_fields.is_empty() {
                                o.push_str(&format!(" {}", cols(pt, &c.referenced_fields)));
                            }
                        }
                        if !c.on_delete.is_empty() {
                            o.push_str(&format!(" on delete {}", quote(&c.on_delete)));
                        }
                        if !c.on_update.is_empty() {
                            o.push_str(&format!(" on update {}", quote(&c.on_update)));
                        }
                    }
                }
                if !c.name.is_empty() {
                    o.push_str(&format!(" name {}", quote(&c.name)));
                }
                if c.kind == ConstraintKind::ForeignKey {
                    if let Some(p) = c
                        .references
                        .filter(|r| d.get(*r).is_some_and(|x| x.table().is_some()))
                    {
                        if p != e.id {
                            let has_line = c
                                .line
                                .and_then(|l| d.get(l))
                                .is_some_and(|l| l.line().is_some());
                            if !has_line {
                                o.push_str(" no link");
                            } else {
                                let (a, b) = graph::fk_cards(d, e.id, c);
                                if (a, b) != (Card::ZeroMany, Card::OneOne) {
                                    o.push_str(&format!(" cardinality {} {}", card(a), card(b)));
                                }
                            }
                        }
                    }
                }
                o.push_str(";\n");
            }
        }
        o.push_str("}\n");
    }
    let used = fk_lines(d);
    let mut first = true;
    for le in d
        .elements
        .iter()
        .filter(|e| e.line().is_some() && !used.contains(&e.id))
    {
        let l = le.line().unwrap();
        let (Some(a), Some(b)) = (
            l.a.element.and_then(|x| d.get(x)),
            l.b.element.and_then(|x| d.get(x)),
        ) else {
            continue;
        };
        if a.table().is_none() || b.table().is_none() {
            continue;
        }
        if first {
            o.push('\n');
            first = false;
        }
        o.push_str(&format!("link {} -- {}", name(&a.text), name(&b.text)));
        let (ca, cb) = graph::line_cards(d, le.id, a.id);
        if ca.is_some() || cb.is_some() {
            o.push_str(&format!(
                " cardinality {} {}",
                card(ca.unwrap_or(Card::ZeroMany)),
                card(cb.unwrap_or(Card::OneOne))
            ));
        }
        o.push_str(";\n");
    }
    accessories(&mut o, d);
    o
}

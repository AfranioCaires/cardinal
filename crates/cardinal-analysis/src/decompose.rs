//! Applies a normalization result to a logical diagram.
//!
//! [`apply_decomposition`] takes the relations from [`crate::normalize`] and rewrites one table: the relation that contains the original primary key keeps the original element (so its incoming lines stay valid), and every other relation becomes a new table placed to the right. Then each relation gets a primary key, the original constraints move to whichever relation still holds their columns, references from other tables follow, and foreign keys with their lines link the pieces. Constraints whose columns no longer share a relation are dropped together with their lines.

use cardinal_i18n::tr;
use std::collections::BTreeSet;

use cardinal_core::convert::estimate_table_size;
use cardinal_core::edit;
use cardinal_core::{
    Card, Constraint, ConstraintKind, Diagram, Element, ElementId, ElementKind, Field, Rect, Table,
};

use crate::normalize::Relation;

const GAP: f32 = 140.0;

struct Planned {
    id: ElementId,
    names: Vec<String>,
    key: BTreeSet<String>,
}

fn names_of(t: &Table) -> Vec<String> {
    t.fields.iter().map(|f| f.name.clone()).collect()
}

fn indexes(names: &[String], want: &[String]) -> Option<Vec<usize>> {
    want.iter()
        .map(|w| names.iter().position(|n| n == w))
        .collect()
}

fn table_mut(d: &mut Diagram, id: ElementId) -> Option<&mut Table> {
    match &mut d.get_mut(id)?.kind {
        ElementKind::Table(t) => Some(t),
        _ => None,
    }
}

fn table_name(d: &Diagram, key: &BTreeSet<String>) -> String {
    let base = key.iter().cloned().collect::<Vec<_>>().join("_");
    let taken = |n: &str| {
        d.elements
            .iter()
            .any(|e| e.table().is_some() && e.text.eq_ignore_ascii_case(n))
    };
    let mut name = base.clone();
    let mut n = 1;
    while taken(&name) {
        n += 1;
        name = format!("{base}_{n}");
    }
    name
}

fn repoint_line(d: &mut Diagram, line: Option<ElementId>, from: ElementId, to: ElementId) {
    let Some(l) = line.and_then(|l| d.get_mut(l)).and_then(Element::line_mut) else {
        return;
    };
    for end in [&mut l.a, &mut l.b] {
        if end.element == Some(from) {
            end.element = Some(to);
        }
    }
}

/// Splits `table` into one table per entry of `rels` and returns the ids of the tables it created.
///
/// Column names are matched by text. Fails, leaving the diagram unchanged, when `table` does not exist or is not a table, when `rels` has fewer than two relations (the table is already normalized), or when a relation mentions a column the table does not have. The main relation is the first whose attributes include the whole primary key, or else the largest.
pub fn apply_decomposition(
    d: &mut Diagram,
    table: ElementId,
    rels: &[Relation],
) -> Result<Vec<ElementId>, String> {
    let orig = d
        .get(table)
        .ok_or(tr!("analysis.decompose.missing_table"))?
        .clone();
    let Some(t0) = orig.table().cloned() else {
        return Err(tr!("analysis.decompose.select_table").into());
    };
    if rels.len() < 2 {
        return Err(tr!("analysis.decompose.already_3nf").into());
    }
    let old_names = names_of(&t0);
    for a in rels.iter().flat_map(|r| r.attrs.iter()) {
        if !old_names.contains(a) {
            return Err(tr!(
                "analysis.decompose.unknown_column",
                column = a,
                table = orig.text
            ));
        }
    }
    let pk: BTreeSet<String> = t0
        .fields
        .iter()
        .filter(|f| f.primary_key)
        .map(|f| f.name.clone())
        .collect();
    let main = rels
        .iter()
        .position(|r| !pk.is_empty() && pk.is_subset(&r.attrs))
        .or_else(|| {
            rels.iter()
                .enumerate()
                .max_by_key(|(_, r)| r.attrs.len())
                .map(|(i, _)| i)
        })
        .unwrap_or(0);
    let fields_for = |r: &Relation| -> Vec<Field> {
        t0.fields
            .iter()
            .filter(|f| !f.separator && r.attrs.contains(&f.name))
            .map(|f| Field {
                primary_key: r.key.contains(&f.name),
                foreign_key: false,
                ..f.clone()
            })
            .collect()
    };

    let mut planned = Vec::new();
    let mut created = Vec::new();
    let mut y = orig.bounds.y;
    let x = orig.bounds.right() + GAP;
    for (i, r) in rels.iter().enumerate() {
        let fields = fields_for(r);
        let names: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
        if i == main {
            let (w, h) = estimate_table_size(&orig.text, &fields);
            let e = d
                .get_mut(table)
                .ok_or(tr!("analysis.decompose.missing_table"))?;
            e.bounds = Rect::new(e.bounds.x, e.bounds.y, e.bounds.w.max(w), h);
            if let ElementKind::Table(t) = &mut e.kind {
                t.fields = fields;
                t.constraints.clear();
            }
            planned.push(Planned {
                id: table,
                names,
                key: r.key.clone(),
            });
            continue;
        }
        let name = table_name(d, &r.key);
        let (w, h) = estimate_table_size(&name, &fields);
        let id = d.add(
            ElementKind::Table(Table {
                fields,
                ..Table::default()
            }),
            Rect::new(x, y, w, h),
            name,
        );
        y += h + GAP / 2.0;
        created.push(id);
        planned.push(Planned {
            id,
            names,
            key: r.key.clone(),
        });
    }

    for p in &planned {
        let fields: Vec<usize> =
            indexes(&p.names, &p.key.iter().cloned().collect::<Vec<_>>()).unwrap_or_default();
        if let (Some(t), false) = (table_mut(d, p.id), fields.is_empty()) {
            t.constraints.push(Constraint {
                kind: ConstraintKind::PrimaryKey,
                fields,
                ..Default::default()
            });
        }
    }

    let holder = |cols: &[String]| {
        let main_first = std::iter::once(main).chain((0..planned.len()).filter(|&i| i != main));
        main_first
            .into_iter()
            .find(|&i| indexes(&planned[i].names, cols).is_some())
    };
    let mut dead_lines = Vec::new();
    for c in t0
        .constraints
        .iter()
        .filter(|c| c.kind != ConstraintKind::PrimaryKey)
    {
        let cols: Vec<String> = c
            .fields
            .iter()
            .filter_map(|&i| old_names.get(i).cloned())
            .collect();
        let Some(i) = holder(&cols) else {
            dead_lines.extend(c.line);
            continue;
        };
        let target = planned[i].id;
        let fields = indexes(&planned[i].names, &cols).unwrap_or_default();
        if c.kind == ConstraintKind::ForeignKey {
            repoint_line(d, c.line, table, target);
        }
        if let Some(t) = table_mut(d, target) {
            for &f in &fields {
                if c.kind == ConstraintKind::ForeignKey {
                    t.fields[f].foreign_key = true;
                }
            }
            t.constraints.push(Constraint {
                fields,
                ..c.clone()
            });
        }
    }

    let others: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| e.id != table && !created.contains(&e.id) && e.table().is_some())
        .map(|e| e.id)
        .collect();
    for oid in others {
        let Some(t) = table_mut(d, oid) else { continue };
        let mut moves = Vec::new();
        t.constraints.retain_mut(|c| {
            if c.references != Some(table) {
                return true;
            }
            let cols: Vec<String> = c
                .referenced_fields
                .iter()
                .filter_map(|&i| old_names.get(i).cloned())
                .collect();
            match holder(&cols) {
                Some(i) => {
                    c.references = Some(planned[i].id);
                    c.referenced_fields = indexes(&planned[i].names, &cols).unwrap_or_default();
                    moves.push((c.line, planned[i].id));
                    true
                }
                None => {
                    dead_lines.extend(c.line);
                    false
                }
            }
        });
        for (line, to) in moves {
            repoint_line(d, line, table, to);
        }
    }

    for a in 0..planned.len() {
        for b in 0..planned.len() {
            if a == b || planned[b].key.is_empty() || planned[a].key == planned[b].key {
                continue;
            }
            let key: Vec<String> = planned[b].key.iter().cloned().collect();
            let (Some(local), Some(remote)) = (
                indexes(&planned[a].names, &key),
                indexes(&planned[b].names, &key),
            ) else {
                continue;
            };
            let (child, parent) = (planned[a].id, planned[b].id);
            let line = edit::add_line(d, child, parent, true);
            if let Some(l) = d.get_mut(line).and_then(Element::line_mut) {
                l.b.arrow = true;
            }
            edit::add_card(d, line, Card::ZeroMany, false);
            edit::add_card(d, line, Card::OneOne, true);
            if let Some(t) = table_mut(d, child) {
                for &f in &local {
                    t.fields[f].foreign_key = true;
                }
                t.constraints.push(Constraint {
                    kind: ConstraintKind::ForeignKey,
                    fields: local,
                    references: Some(parent),
                    referenced_fields: remote,
                    line: Some(line),
                    ..Default::default()
                });
            }
        }
    }
    if !dead_lines.is_empty() {
        edit::delete(d, &dead_lines);
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::{parse, synthesize_3nf};
    use cardinal_core::{DiagramKind, Point};

    fn field(name: &str, pk: bool) -> Field {
        Field {
            name: name.into(),
            data_type: "INTEGER".into(),
            primary_key: pk,
            ..Field::default()
        }
    }

    fn sample() -> (Diagram, ElementId) {
        let mut d = Diagram::new(DiagramKind::Logical, "test");
        let id = edit::create(
            &mut d,
            ElementKind::Table(Table {
                fields: vec![
                    field("emp_id", true),
                    field("name", false),
                    field("dept_id", false),
                    field("dept_name", false),
                ],
                ..Table::default()
            }),
            Point::new(100.0, 100.0),
        );
        d.get_mut(id).unwrap().text = "Employee".into();
        (d, id)
    }

    #[test]
    fn splits_transitive_dependency_with_a_foreign_key() {
        let (mut d, id) = sample();
        let s = parse(
            "Employee(emp_id, name, dept_id, dept_name)\n\
             emp_id -> name, dept_id\n\
             dept_id -> dept_name",
        )
        .unwrap();
        let rels = synthesize_3nf(&s.attrs, &s.fds).unwrap();
        let new = apply_decomposition(&mut d, id, &rels).unwrap();
        assert_eq!(new.len(), 1);

        let main = d.get(id).unwrap();
        assert_eq!(main.text, "Employee");
        let mt = main.table().unwrap();
        assert_eq!(names_of(mt), ["emp_id", "name", "dept_id"]);
        assert!(mt.fields[0].primary_key && mt.fields[2].foreign_key);

        let dep = d.get(new[0]).unwrap();
        assert_eq!(dep.text, "dept_id");
        let dt = dep.table().unwrap();
        assert_eq!(names_of(dt), ["dept_id", "dept_name"]);
        assert!(dt.fields[0].primary_key);
        assert!(dep.bounds.x > main.bounds.right());

        let fk = mt
            .constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::ForeignKey)
            .unwrap();
        assert_eq!(fk.references, Some(new[0]));
        assert_eq!(fk.fields, [2]);
        assert_eq!(fk.referenced_fields, [0]);
        assert!(fk.line.and_then(|l| d.get(l)).is_some());
    }

    #[test]
    fn rejects_unknown_columns_and_nothing_to_do() {
        let (mut d, id) = sample();
        let s = parse("a -> b\nb -> c").unwrap();
        let rels = synthesize_3nf(&s.attrs, &s.fds).unwrap();
        assert!(apply_decomposition(&mut d, id, &rels)
            .unwrap_err()
            .contains("does not exist"));
        let one = parse("Employee(emp_id, name)\nemp_id -> name").unwrap();
        let rels = synthesize_3nf(&one.attrs, &one.fds).unwrap();
        assert!(apply_decomposition(&mut d, id, &rels).is_err());
    }
}

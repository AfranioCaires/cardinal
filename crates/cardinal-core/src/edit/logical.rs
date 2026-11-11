//! Logical-table editing that keeps field indices, constraints and foreign keys consistent.

use super::*;
use crate::model::*;
use cardinal_i18n::tr;

fn table_mut(d: &mut Diagram, id: ElementId) -> Option<&mut Table> {
    match d.get_mut(id).map(|e| &mut e.kind) {
        Some(ElementKind::Table(t)) => Some(t),
        _ => None,
    }
}

/// Appends a field with a unique name and a default type (`INTEGER` for keys, `VARCHAR(100)` otherwise; `ObjectId`
/// named `_id` and `String` in document diagrams), returning its index or `None` when `table` is not a table. A
/// primary-key field is also added to the key constraint.
pub fn add_field(d: &mut Diagram, table: ElementId, pk: bool, fk: bool) -> Option<usize> {
    let document = d.kind == DiagramKind::Document;
    let t = table_mut(d, table)?;
    let field = tr!("core.new_name.field");
    let base = [[field, field], ["id", "_id"]][pk as usize][document as usize];
    let types = [["VARCHAR(100)", "INTEGER"], ["String", super::OBJECT_ID]];
    let name = crate::names::unique_suffixed(base, "", |c| {
        t.fields.iter().any(|f| f.name.eq_ignore_ascii_case(c))
    });
    t.fields.push(Field {
        name,
        data_type: types[document as usize][pk as usize].into(),
        primary_key: pk,
        foreign_key: fk,
        ..Field::default()
    });
    let i = t.fields.len() - 1;
    if pk {
        set_primary_key(d, table, i, true);
    }
    Some(i)
}

/// Sets or clears the primary-key flag of `field` and keeps the table's single primary-key constraint in sync, creating or removing it as needed. Out-of-range indices are ignored.
pub fn set_primary_key(d: &mut Diagram, table: ElementId, field: usize, on: bool) {
    let Some(t) = table_mut(d, table) else { return };
    let Some(f) = t.fields.get_mut(field) else {
        return;
    };
    f.primary_key = on;
    let idx = t
        .constraints
        .iter()
        .position(|c| c.kind == ConstraintKind::PrimaryKey);
    match (idx, on) {
        (Some(i), true) => {
            if !t.constraints[i].fields.contains(&field) {
                t.constraints[i].fields.push(field);
                t.constraints[i].fields.sort_unstable();
            }
        }
        (None, true) => t.constraints.insert(
            0,
            Constraint {
                kind: ConstraintKind::PrimaryKey,
                fields: vec![field],
                ..Default::default()
            },
        ),
        (Some(i), false) => {
            t.constraints[i].fields.retain(|&x| x != field);
            if t.constraints[i].fields.is_empty() {
                t.constraints.remove(i);
            }
        }
        (None, false) => {}
    }
}

/// Sets or clears the unique flag of `field` and adds or removes its single-column unique constraint.
pub fn set_unique(d: &mut Diagram, table: ElementId, field: usize, on: bool) {
    let Some(t) = table_mut(d, table) else { return };
    let Some(f) = t.fields.get_mut(field) else {
        return;
    };
    f.unique = on;
    if on {
        if !t
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Unique && c.fields == [field])
        {
            t.constraints.push(Constraint {
                kind: ConstraintKind::Unique,
                fields: vec![field],
                ..Default::default()
            });
        }
    } else {
        t.constraints
            .retain(|c| !(c.kind == ConstraintKind::Unique && c.fields == [field]));
    }
}

/// Removes a field, with the fields nested under it, and repairs everything that indexed them.
///
/// Constraints on the table lose the field and are dropped when empty. Foreign keys in
/// other tables that referenced the removed field lose that column pair; indices above
/// `field` shift down everywhere.
pub fn remove_field(d: &mut Diagram, table: ElementId, field: usize) {
    let end = match d.get(table).and_then(|e| e.table()) {
        Some(t) => super::subtree_end(&t.fields, field),
        None => return,
    };
    for i in (field..=end).rev() {
        remove_one_field(d, table, i);
    }
}

fn remove_one_field(d: &mut Diagram, table: ElementId, field: usize) {
    let fix = |v: &mut Vec<usize>| {
        v.retain(|&x| x != field);
        for x in v.iter_mut() {
            if *x > field {
                *x -= 1;
            }
        }
    };
    if let Some(t) = table_mut(d, table) {
        if field >= t.fields.len() {
            return;
        }
        t.fields.remove(field);
        for c in &mut t.constraints {
            fix(&mut c.fields);
        }
        t.constraints.retain(|c| !c.fields.is_empty());
    }
    for e in d.elements.iter_mut() {
        if let ElementKind::Table(t) = &mut e.kind {
            for c in t
                .constraints
                .iter_mut()
                .filter(|c| c.references == Some(table))
            {
                let pairs: Vec<(usize, usize)> = c
                    .fields
                    .iter()
                    .copied()
                    .zip(c.referenced_fields.iter().copied())
                    .filter(|p| p.1 != field)
                    .map(|(a, b)| (a, if b > field { b - 1 } else { b }))
                    .collect();
                c.fields = pairs.iter().map(|p| p.0).collect();
                c.referenced_fields = pairs.iter().map(|p| p.1).collect();
            }
            t.constraints.retain(|c| !c.fields.is_empty());
        }
    }
}

/// Swaps a field with its neighbor above or below, updating constraints and foreign keys that refer to either position. Does nothing at the ends.
pub fn move_field(d: &mut Diagram, table: ElementId, field: usize, up: bool) {
    let Some(t) = table_mut(d, table) else { return };
    let other = if up {
        field.checked_sub(1)
    } else {
        Some(field + 1).filter(|&o| o < t.fields.len())
    };
    let Some(o) = other else { return };
    t.fields.swap(field, o);
    let sw = |x: &mut usize| match *x {
        i if i == field => *x = o,
        i if i == o => *x = field,
        _ => {}
    };
    for c in &mut t.constraints {
        c.fields.iter_mut().for_each(sw);
    }
    for e in d.elements.iter_mut() {
        if let ElementKind::Table(t) = &mut e.kind {
            for c in t
                .constraints
                .iter_mut()
                .filter(|c| c.references == Some(table))
            {
                c.referenced_fields.iter_mut().for_each(sw);
            }
        }
    }
}

/// Creates a foreign key from `child` to `parent`.
///
/// Adds a line with `(0,n)` at the child and `(1,1)` at the parent, a `fk_<parent>_<field>`
/// column for each parent primary-key field, and the foreign-key constraint (omitted
/// when the parent has no key). Returns the line and its two labels, or a localized
/// error when an end is not a table or both are the same.
pub fn connect_tables(
    d: &mut Diagram,
    child: ElementId,
    parent: ElementId,
) -> Result<Vec<ElementId>, String> {
    let (ce, pe) = (
        d.get(child).ok_or(tr!("core.link.missing_table"))?,
        d.get(parent).ok_or(tr!("core.link.missing_table"))?,
    );
    let (Some(_), Some(pt)) = (ce.table(), pe.table()) else {
        return Err(tr!("core.link.logical_tables").into());
    };
    if child == parent {
        return Err(tr!("core.link.recursive_key").into());
    }
    let pname = pe.text.clone();
    let keys: Vec<(usize, Field)> = pt
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.primary_key)
        .map(|(i, f)| (i, f.clone()))
        .collect();
    let line = add_line(d, child, parent, true);
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        l.b.arrow = true;
    }
    let c1 = add_card(d, line, Card::ZeroMany, false);
    let c2 = add_card(d, line, Card::OneOne, true);
    let t = table_mut(d, child).unwrap();
    let mut local = Vec::new();
    for (_, f) in &keys {
        let base = format!("fk_{}_{}", pname, f.name);
        let name = crate::names::unique_suffixed(&base, "_", |c| {
            t.fields.iter().any(|x| x.name.eq_ignore_ascii_case(c))
        });
        t.fields.push(Field {
            name,
            data_type: f.data_type.clone(),
            foreign_key: true,
            ..Field::default()
        });
        local.push(t.fields.len() - 1);
    }
    if !keys.is_empty() {
        t.constraints.push(Constraint {
            kind: ConstraintKind::ForeignKey,
            fields: local,
            references: Some(parent),
            referenced_fields: keys.iter().map(|k| k.0).collect(),
            line: Some(line),
            ..Default::default()
        });
    }
    Ok(vec![line, c1, c2])
}

/// Deletes elements the way the editor must in any diagram kind.
///
/// Selecting a cardinality label deletes its line instead. After the structural removal,
/// foreign-key constraints whose line or referenced table vanished are dropped
/// (clearing the field's FK flag unless another constraint still uses it) and
/// specializations forget a deleted general entity.
pub fn delete(d: &mut Diagram, ids: &[ElementId]) {
    let mut ids: Vec<ElementId> = ids
        .iter()
        .map(|id| match d.get(*id).map(|e| &e.kind) {
            Some(ElementKind::Cardinality(c)) => c.line.unwrap_or(*id),
            _ => *id,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let before: std::collections::HashSet<ElementId> = d.elements.iter().map(|e| e.id).collect();
    d.remove(&ids);
    let alive: std::collections::HashSet<ElementId> = d.elements.iter().map(|e| e.id).collect();
    let gone: std::collections::HashSet<ElementId> = before.difference(&alive).copied().collect();
    for e in d.elements.iter_mut() {
        if let ElementKind::Table(t) = &mut e.kind {
            let dropped: Vec<Vec<usize>> = t
                .constraints
                .iter()
                .filter(|c| {
                    c.kind == ConstraintKind::ForeignKey
                        && (c.line.is_some_and(|l| gone.contains(&l))
                            || c.references.is_some_and(|r| gone.contains(&r)))
                })
                .map(|c| c.fields.clone())
                .collect();
            t.constraints.retain(|c| {
                !(c.kind == ConstraintKind::ForeignKey
                    && (c.line.is_some_and(|l| gone.contains(&l))
                        || c.references.is_some_and(|r| gone.contains(&r))))
            });
            for fs in dropped {
                for f in fs {
                    let still = t
                        .constraints
                        .iter()
                        .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&f));
                    if let Some(x) = t.fields.get_mut(f) {
                        x.foreign_key = still;
                    }
                }
            }
        }
        if let ElementKind::Specialization(s) | ElementKind::Union(s) = &mut e.kind {
            if s.general.is_some_and(|g| gone.contains(&g)) {
                s.general = None;
            }
        }
    }
}

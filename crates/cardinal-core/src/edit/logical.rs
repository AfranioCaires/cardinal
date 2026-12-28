//! Logical-table editing that keeps field indices, constraints and foreign keys consistent.

use super::*;
use crate::model::*;
use cardinal_i18n::tr;

fn table_mut(diagram: &mut Diagram, id: ElementId) -> Option<&mut Table> {
    match diagram.get_mut(id).map(|e| &mut e.kind) {
        Some(ElementKind::Table(table)) => Some(table),
        _ => None,
    }
}

/// Appends a field with a unique name and a default type (`INTEGER` for keys, `VARCHAR(100)` otherwise; `ObjectId`
/// named `_id` and `String` in document diagrams), returning its index or `None` when `table` is not a table. A
/// primary-key field is also added to the key constraint.
pub fn add_field(diagram: &mut Diagram, table: ElementId, pk: bool, fk: bool) -> Option<usize> {
    let document = diagram.kind == DiagramKind::Document;
    let target = table_mut(diagram, table)?;
    let field = tr!("core.new_name.field");
    let base = [[field, field], ["id", "_id"]][pk as usize][document as usize];
    let types = [["VARCHAR(100)", "INTEGER"], ["String", super::OBJECT_ID]];
    let name = crate::codec::unique_name(base, "", |c| {
        target.fields.iter().any(|f| f.name.eq_ignore_ascii_case(c))
    });
    target.fields.push(Field {
        name,
        data_type: types[document as usize][pk as usize].into(),
        primary_key: pk,
        foreign_key: fk,
        ..Field::default()
    });
    let i = target.fields.len() - 1;
    if pk {
        set_primary_key(diagram, table, i, true);
    }
    Some(i)
}

/// `field` as one line of text, `name: TYPE`, or the name alone without a type.
pub fn field_text(field: &Field) -> String {
    if field.data_type.is_empty() {
        return field.name.clone();
    }
    format!("{}: {}", field.name, field.data_type)
}

/// Gives field `i` of `table` the name and type of `text`, written as [`field_text`] writes it; without a colon the
/// type stays. A text without a name changes nothing.
pub fn write_field(diagram: &mut Diagram, table: ElementId, i: usize, text: &str) {
    let (name, data_type) = match text.split_once(':') {
        Some((name, data_type)) => (name.trim(), Some(data_type.trim())),
        None => (text.trim(), None),
    };
    let Some(field) = table_mut(diagram, table).and_then(|t| t.fields.get_mut(i)) else {
        return;
    };
    if name.is_empty() {
        return;
    }
    field.name = name.to_string();
    if let Some(data_type) = data_type {
        field.data_type = data_type.to_string();
    }
}

/// Sets or clears the primary-key flag of `field` and keeps the table's single primary-key constraint in sync, creating or removing it as needed. Out-of-range indices are ignored.
pub fn set_primary_key(diagram: &mut Diagram, table: ElementId, field: usize, on: bool) {
    let Some(target) = table_mut(diagram, table) else {
        return;
    };
    let Some(column) = target.fields.get_mut(field) else {
        return;
    };
    column.primary_key = on;
    let idx = target
        .constraints
        .iter()
        .position(|c| c.kind == ConstraintKind::PrimaryKey);
    match (idx, on) {
        (Some(i), true) => {
            if !target.constraints[i].fields.contains(&field) {
                target.constraints[i].fields.push(field);
                target.constraints[i].fields.sort_unstable();
            }
        }
        (None, true) => target.constraints.insert(
            0,
            Constraint {
                kind: ConstraintKind::PrimaryKey,
                fields: vec![field],
                ..Default::default()
            },
        ),
        (Some(i), false) => {
            target.constraints[i].fields.retain(|&x| x != field);
            if target.constraints[i].fields.is_empty() {
                target.constraints.remove(i);
            }
        }
        (None, false) => {}
    }
}

/// Sets or clears the unique flag of `field` and adds or removes its single-column unique constraint.
pub fn set_unique(diagram: &mut Diagram, table: ElementId, field: usize, on: bool) {
    let Some(target) = table_mut(diagram, table) else {
        return;
    };
    let Some(column) = target.fields.get_mut(field) else {
        return;
    };
    column.unique = on;
    let is_own_unique = |c: &Constraint| c.kind == ConstraintKind::Unique && c.fields == [field];
    if !on {
        target.constraints.retain(|c| !is_own_unique(c));
        return;
    }
    if target.constraints.iter().any(is_own_unique) {
        return;
    }
    target.constraints.push(Constraint {
        kind: ConstraintKind::Unique,
        fields: vec![field],
        ..Default::default()
    });
}

/// Removes a field, with the fields nested under it, and repairs everything that indexed them.
///
/// Constraints on the table lose the field and are dropped when empty. Foreign keys in
/// other tables that referenced the removed field lose that column pair; indices above
/// `field` shift down everywhere.
pub fn remove_field(diagram: &mut Diagram, table: ElementId, field: usize) {
    let end = match diagram.get(table).and_then(|e| e.table()) {
        Some(target) => super::subtree_end(&target.fields, field),
        None => return,
    };
    for i in (field..=end).rev() {
        remove_one_field(diagram, table, i);
    }
}

fn remove_one_field(diagram: &mut Diagram, table: ElementId, field: usize) {
    let fix = |indices: &mut Vec<usize>| {
        indices.retain(|&x| x != field);
        for x in indices.iter_mut() {
            if *x > field {
                *x -= 1;
            }
        }
    };
    if let Some(target) = table_mut(diagram, table) {
        if field >= target.fields.len() {
            return;
        }
        target.fields.remove(field);
        for constraint in &mut target.constraints {
            fix(&mut constraint.fields);
        }
        target.constraints.retain(|c| !c.fields.is_empty());
    }
    for element in diagram.elements.iter_mut() {
        if let ElementKind::Table(referencing) = &mut element.kind {
            for constraint in referencing
                .constraints
                .iter_mut()
                .filter(|c| c.references == Some(table))
            {
                let pairs: Vec<(usize, usize)> = constraint
                    .fields
                    .iter()
                    .copied()
                    .zip(constraint.referenced_fields.iter().copied())
                    .filter(|p| p.1 != field)
                    .map(|(a, b)| (a, if b > field { b - 1 } else { b }))
                    .collect();
                constraint.fields = pairs.iter().map(|p| p.0).collect();
                constraint.referenced_fields = pairs.iter().map(|p| p.1).collect();
            }
            referencing.constraints.retain(|c| !c.fields.is_empty());
        }
    }
}

/// Moves field `i` of `table` one place up or down the way the diagram's kind orders fields: a document's field
/// moves with the fields nested under it ([`move_field_block`]), any other table's swaps with its neighbor
/// ([`move_field`]). Returns the field's new index, or `None` at either end.
pub fn reorder_field(diagram: &mut Diagram, table: ElementId, i: usize, up: bool) -> Option<usize> {
    if diagram.kind == DiagramKind::Document {
        move_field_block(diagram, table, i, up)
    } else {
        move_field(diagram, table, i, up)
    }
}

/// Swaps a field with its neighbor above or below, updating constraints and foreign keys that refer to either
/// position. Returns the field's new index, or `None` at the ends, where nothing changes.
pub fn move_field(
    diagram: &mut Diagram,
    table: ElementId,
    field: usize,
    up: bool,
) -> Option<usize> {
    let target = table_mut(diagram, table)?;
    let other = if up {
        field.checked_sub(1)
    } else {
        Some(field + 1).filter(|&o| o < target.fields.len())
    };
    let neighbor = other?;
    target.fields.swap(field, neighbor);
    let sw = |x: &mut usize| match *x {
        i if i == field => *x = neighbor,
        i if i == neighbor => *x = field,
        _ => {}
    };
    for constraint in &mut target.constraints {
        constraint.fields.iter_mut().for_each(sw);
    }
    for element in diagram.elements.iter_mut() {
        if let ElementKind::Table(referencing) = &mut element.kind {
            for constraint in referencing
                .constraints
                .iter_mut()
                .filter(|c| c.references == Some(table))
            {
                constraint.referenced_fields.iter_mut().for_each(sw);
            }
        }
    }
    Some(neighbor)
}

/// Creates a foreign key from `child` to `parent`.
///
/// Adds a line with `(0,n)` at the child and `(1,1)` at the parent, a `fk_<parent>_<field>`
/// column for each parent primary-key field, and the foreign-key constraint (omitted
/// when the parent has no key). Returns the line and its two labels, or a localized
/// error when an end is not a table or both are the same.
pub fn connect_tables(
    diagram: &mut Diagram,
    child: ElementId,
    parent: ElementId,
) -> Result<Vec<ElementId>, String> {
    let (ce, pe) = (
        diagram.get(child).ok_or(tr!("core.link.missing_table"))?,
        diagram.get(parent).ok_or(tr!("core.link.missing_table"))?,
    );
    let (Some(_), Some(pt)) = (ce.table(), pe.table()) else {
        return Err(tr!("core.link.logical_tables").into());
    };
    if child == parent {
        return Err(tr!("core.link.recursive_key").into());
    }
    let pname = pe.text.clone();
    let keys: Vec<(usize, Field)> = pt
        .primary_key()
        .into_iter()
        .map(|i| (i, pt.fields[i].clone()))
        .collect();
    if keys.is_empty() {
        return Ok(add_link(diagram, child, parent, Card::ZeroMany, Card::OneOne).to_vec());
    }
    let table = table_mut(diagram, child).ok_or(tr!("core.link.missing_table"))?;
    let mut local = Vec::new();
    for (_, field) in &keys {
        let base = format!("fk_{}_{}", pname, field.name);
        let name = crate::codec::unique_name(&base, "_", |c| {
            table.fields.iter().any(|x| x.name.eq_ignore_ascii_case(c))
        });
        table.fields.push(Field {
            name,
            data_type: crate::model::referencing_type(&field.data_type),
            foreign_key: true,
            ..Field::default()
        });
        local.push(table.fields.len() - 1);
    }
    let fk = Constraint {
        fields: local,
        referenced_fields: keys.iter().map(|k| k.0).collect(),
        ..Default::default()
    };
    let ids = add_foreign_key(
        diagram,
        child,
        parent,
        fk,
        Some((Card::ZeroMany, Card::OneOne)),
    );
    Ok(ids.map_or_else(Vec::new, |i| i.to_vec()))
}

/// Adds the foreign key `fk` from `child` to `parent` the way the editor would, with its line and cardinality labels.
///
/// `fk.fields` are field indices in `child` and `fk.referenced_fields` in `parent`; its kind, target and line are
/// filled in here and the local fields get their foreign-key flag. The line runs from child to parent with its
/// arrow at the parent, labelled `cards` (child end, parent end), or [`Table::foreign_key_cards`] of the local
/// fields when `None`. A self reference gets the constraint but no line. Returns the line and its two labels.
pub fn add_foreign_key(
    diagram: &mut Diagram,
    child: ElementId,
    parent: ElementId,
    fk: Constraint,
    cards: Option<(Card, Card)>,
) -> Option<[ElementId; 3]> {
    let (child_card, parent_card) = cards.unwrap_or_else(|| {
        diagram
            .get(child)
            .and_then(|e| e.table())
            .map_or((Card::ZeroMany, Card::OneOne), |t| {
                t.foreign_key_cards(&fk.fields)
            })
    });
    let ids = (child != parent).then(|| add_link(diagram, child, parent, child_card, parent_card));
    if let Some(table) = table_mut(diagram, child) {
        for &i in &fk.fields {
            if let Some(field) = table.fields.get_mut(i) {
                field.foreign_key = true;
            }
        }
        table.constraints.push(Constraint {
            kind: ConstraintKind::ForeignKey,
            references: Some(parent),
            line: ids.map(|i| i[0]),
            ..fk
        });
    }
    ids
}

/// Deletes elements the way the editor must in any diagram kind.
///
/// Selecting a cardinality label deletes its line instead. After the structural removal,
/// foreign-key constraints whose line or referenced table vanished are dropped
/// (clearing the field's FK flag unless another constraint still uses it) and
/// specializations forget a deleted general entity.
pub fn delete(diagram: &mut Diagram, ids: &[ElementId]) {
    let mut ids: Vec<ElementId> = ids
        .iter()
        .map(|id| match diagram.get(*id).map(|e| &e.kind) {
            Some(ElementKind::Cardinality(card_label)) => card_label.line.unwrap_or(*id),
            _ => *id,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let before: std::collections::HashSet<ElementId> =
        diagram.elements.iter().map(|e| e.id).collect();
    diagram.remove(&ids);
    let alive: std::collections::HashSet<ElementId> =
        diagram.elements.iter().map(|e| e.id).collect();
    let gone: std::collections::HashSet<ElementId> = before.difference(&alive).copied().collect();
    for element in diagram.elements.iter_mut() {
        if let ElementKind::Table(table) = &mut element.kind {
            let dropped: Vec<Vec<usize>> = table
                .constraints
                .iter()
                .filter(|c| {
                    c.kind == ConstraintKind::ForeignKey
                        && (c.line.is_some_and(|l| gone.contains(&l))
                            || c.references.is_some_and(|r| gone.contains(&r)))
                })
                .map(|c| c.fields.clone())
                .collect();
            table.constraints.retain(|c| {
                !(c.kind == ConstraintKind::ForeignKey
                    && (c.line.is_some_and(|l| gone.contains(&l))
                        || c.references.is_some_and(|r| gone.contains(&r))))
            });
            for fields in dropped {
                for index in fields {
                    let still = table
                        .constraints
                        .iter()
                        .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&index));
                    if let Some(field) = table.fields.get_mut(index) {
                        field.foreign_key = still;
                    }
                }
            }
        }
        if let ElementKind::Specialization(specialization) | ElementKind::Union(specialization) =
            &mut element.kind
        {
            if specialization.general.is_some_and(|g| gone.contains(&g)) {
                specialization.general = None;
            }
        }
    }
}

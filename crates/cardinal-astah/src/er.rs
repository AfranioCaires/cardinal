//! Astah ER diagrams as Cardinal logical diagrams: entities become tables, relationships foreign keys.
//!
//! An `EREntity` holds its columns as `ERAttribute`s. Each attribute carries its data type in `type` (a
//! classifier named after the type, such as `VARCHAR`), the length or precision in the `jude.modifier` tagged
//! value, and column constraints as `UConstraint`s named `PRIMARY KEY`, `NOT NULL` or `UNIQUE`. Keys are also
//! listed as `ERIndex`es of the entity (`isKey`, `isUnique`). An `ERRelationship` lists the child's foreign key
//! columns in `foreignKeys`; each of those points to the parent column through `referencedPrimaryKey`.

use std::collections::HashMap;

use cardinal_core::{Constraint, ConstraintKind, ElementId, Field, Table};
use cardinal_readers::javaser::{Handle, Obj};

use crate::model::{definition, list, name, tagged_values, text, type_name};

/// Names of the `UConstraint`s on `object`, upper-cased.
fn constraint_names(object: Obj) -> Vec<String> {
    list(object, "constraint")
        .into_iter()
        .map(|c| name(c).trim().to_ascii_uppercase())
        .collect()
}

/// The indexes of `entity` that make `attr` part of a key (`isKey`) or a unique set (`isUnique`).
fn in_index(entity: Obj, attr: Obj, flag: &str, single: bool) -> bool {
    list(entity, "erIndexes").into_iter().any(|index| {
        let cols = list(index, "erAttributes");
        index.bool_field(flag) == Some(true)
            && (!single || cols.len() == 1)
            && cols.iter().any(|a| a.handle == attr.handle)
    })
}

/// The columns of `entity`, in Astah's order.
pub fn columns(entity: Obj) -> Vec<Obj> {
    list(entity, "structuralFeature")
}

/// The data type of an attribute with its length, such as `VARCHAR(30)`.
fn data_type(attr: Obj) -> String {
    let text = type_name(attr).trim();
    let len = tagged_values(attr)
        .into_iter()
        .find(|(k, _)| *k == "jude.modifier")
        .map(|(_, v)| v.trim())
        .unwrap_or("");
    if len.is_empty() || text.is_empty() || text.contains('(') {
        text.to_string()
    } else {
        format!("{text}({len})")
    }
}

fn column(entity: Obj, attr: Obj) -> Field {
    let cons = constraint_names(attr);
    let has = |c: &str| cons.iter().any(|n| n == c);
    let primary_key = has("PRIMARY KEY") || in_index(entity, attr, "isKey", false);
    let mut complement = Vec::new();
    if has("NOT NULL") && !primary_key {
        complement.push("NOT NULL".to_string());
    }
    let default = text(attr, "initialValue");
    if !default.trim().is_empty() {
        complement.push(format!("DEFAULT {}", default.trim()));
    }
    Field {
        name: name(attr).to_string(),
        data_type: data_type(attr),
        complement: complement.join(" "),
        primary_key,
        foreign_key: attr.obj_field("referencedPrimaryKey").is_some(),
        unique: !primary_key && (has("UNIQUE") || in_index(entity, attr, "isUnique", true)),
        notes: definition(attr).to_string(),
        ..Field::default()
    }
}

/// The table drawn for entity `entity`: its columns, the primary key and composite unique keys. Foreign keys
/// need the other tables and are added by [`foreign_keys`].
pub fn table(entity: Obj) -> Table {
    let cols = columns(entity);
    let fields: Vec<Field> = cols.iter().map(|a| column(entity, *a)).collect();
    let pos = |a: Obj| cols.iter().position(|c| c.handle == a.handle);
    let mut constraints = Vec::new();
    let pk: Vec<usize> = (0..fields.len())
        .filter(|i| fields[*i].primary_key)
        .collect();
    if !pk.is_empty() {
        constraints.push(Constraint {
            kind: ConstraintKind::PrimaryKey,
            fields: pk,
            ..Constraint::default()
        });
    }
    for index in list(entity, "erIndexes") {
        let idx: Vec<usize> = list(index, "erAttributes")
            .into_iter()
            .filter_map(pos)
            .collect();
        if index.bool_field("isUnique") == Some(true)
            && index.bool_field("isKey") != Some(true)
            && idx.len() > 1
        {
            constraints.push(Constraint {
                kind: ConstraintKind::Unique,
                name: name(index).to_string(),
                fields: idx,
                ..Constraint::default()
            });
        }
    }
    Table {
        fields,
        constraints,
        show_constraints: false,
    }
}

/// The foreign key constraint of relationship `rel`, with the handle of the child entity it belongs to.
///
/// `tables` maps each entity's model handle to its table element; `line` is the element drawn for the
/// relationship, if any. Columns are matched by identity, so renamed or reordered columns still line up.
pub fn foreign_key(
    rel: Obj,
    tables: &HashMap<Handle, ElementId>,
    line: Option<ElementId>,
) -> Option<(Handle, Constraint)> {
    let fks = list(rel, "foreignKeys");
    let child = fks.first()?.obj_field("owner")?;
    let parent = fks
        .iter()
        .find_map(|a| a.obj_field("referencedPrimaryKey"))?
        .obj_field("owner")?;
    let child_cols = columns(child);
    let parent_cols = columns(parent);
    let mut fields = Vec::new();
    let mut referenced = Vec::new();
    for key_column in &fks {
        let (Some(i), Some(j)) = (
            child_cols
                .iter()
                .position(|c| c.handle == key_column.handle),
            key_column
                .obj_field("referencedPrimaryKey")
                .and_then(|r| parent_cols.iter().position(|c| c.handle == r.handle)),
        ) else {
            continue;
        };
        fields.push(i);
        referenced.push(j);
    }
    if fields.is_empty() {
        return None;
    }
    let constraint = Constraint {
        kind: ConstraintKind::ForeignKey,
        name: name(rel).to_string(),
        fields,
        references: tables.get(&parent.handle).copied(),
        referenced_fields: referenced,
        line,
        ..Constraint::default()
    };
    Some((child.handle, constraint))
}

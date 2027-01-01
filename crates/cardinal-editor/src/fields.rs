//! The field list of the one selected table, as the inspector edits it: adding, picking, moving and removing fields,
//! and writing the picked one.

use cardinal_core::{edit, DiagramKind, ElementId, ElementKind, Field, Table};
use cardinal_i18n::tr;

use crate::doc::Document;

/// A text of the picked field the inspector writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Name,
    Type,
    Complement,
    Dictionary,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Name, Part::Type, Part::Complement, Part::Dictionary];

    /// The name the web's inspector calls it by.
    pub fn name(self) -> &'static str {
        match self {
            Part::Name => "name",
            Part::Type => "type",
            Part::Complement => "complement",
            Part::Dictionary => "dictionary",
        }
    }
}

/// The one selected element when it is a table, with its id.
pub fn table(doc: &Document) -> Option<(ElementId, &Table)> {
    let [id] = doc.selection.as_slice() else {
        return None;
    };
    let table = doc.diagram.get(*id)?.table()?;
    Some((*id, table))
}

/// The index of the picked field of the selected table, if it still has it.
pub fn picked(doc: &Document) -> Option<usize> {
    let (id, table) = table(doc)?;
    doc.field
        .filter(|(owner, i)| *owner == id && *i < table.fields.len())
        .map(|(_, i)| i)
}

/// Whether the diagram is a document (NoSQL) model, whose fields have no keys or constraints.
pub fn documents(doc: &Document) -> bool {
    doc.diagram.kind == DiagramKind::Document
}

/// Adds a field, a key one when `key` is set, to the selected table and picks it.
pub fn add(doc: &mut Document, key: bool) -> Option<usize> {
    let (id, _) = table(doc)?;
    let label = if key {
        tr!("inspector.edit.add_key")
    } else {
        tr!("inspector.edit.add_field")
    };
    let mut added = None;
    doc.edit(label, |diagram| {
        added = edit::add_field(diagram, id, key, false)
    });
    doc.field = added.map(|i| (id, i));
    added
}

/// Picks field `i` of the selected table, or unpicks it when it already is.
pub fn pick(doc: &mut Document, i: usize) -> bool {
    let Some((id, table)) = table(doc) else {
        return false;
    };
    if i >= table.fields.len() {
        return false;
    }
    doc.field = if doc.field == Some((id, i)) {
        None
    } else {
        Some((id, i))
    };
    true
}

/// Moves the picked field one place up or down, keeping it picked. Does nothing at either end.
pub fn shift(doc: &mut Document, up: bool) -> bool {
    let (Some((id, _)), Some(i)) = (table(doc), picked(doc)) else {
        return false;
    };
    let mut moved = doc.diagram.clone();
    let Some(index) = edit::reorder_field(&mut moved, id, i, up) else {
        return false;
    };
    doc.edit(tr!("inspector.edit.move_field"), |diagram| *diagram = moved);
    doc.field = Some((id, index));
    true
}

/// Removes the picked field and picks none.
pub fn remove(doc: &mut Document) -> bool {
    let (Some((id, _)), Some(i)) = (table(doc), picked(doc)) else {
        return false;
    };
    doc.edit(tr!("inspector.delete_field"), |diagram| {
        edit::remove_field(diagram, id, i)
    });
    doc.field = None;
    true
}

/// Makes the picked field a key, or not.
pub fn set_key(doc: &mut Document, on: bool) -> bool {
    let (Some((id, _)), Some(i)) = (table(doc), picked(doc)) else {
        return false;
    };
    doc.edit(tr!("inspector.primary_key"), |diagram| {
        edit::set_primary_key(diagram, id, i, on)
    });
    true
}

/// Makes the picked field unique, or not.
pub fn set_unique(doc: &mut Document, on: bool) -> bool {
    let (Some((id, _)), Some(i)) = (table(doc), picked(doc)) else {
        return false;
    };
    doc.edit(tr!("inspector.unique"), |diagram| {
        edit::set_unique(diagram, id, i, on)
    });
    true
}

/// Writes `text` as part `part` of the picked field; a run of writes to one part is one undo step.
pub fn write(doc: &mut Document, part: Part, text: &str) -> bool {
    let (Some((id, _)), Some(i)) = (table(doc), picked(doc)) else {
        return false;
    };
    let label = match part {
        Part::Name => tr!("inspector.edit.rename_field"),
        _ => tr!("inspector.edit.edit_property"),
    };
    let key = format!("field-{}-{i}-{}", id.0, part.name());
    let text = text.to_string();
    doc.edit_coalesced(&key, label, |diagram| {
        let Some(ElementKind::Table(table)) = diagram.get_mut(id).map(|e| &mut e.kind) else {
            return;
        };
        let Some(field) = table.fields.get_mut(i) else {
            return;
        };
        *slot(field, part) = text;
    });
    true
}

fn slot(field: &mut Field, part: Part) -> &mut String {
    match part {
        Part::Name => &mut field.name,
        Part::Type => &mut field.data_type,
        Part::Complement => &mut field.complement,
        Part::Dictionary => &mut field.dictionary,
    }
}

#[cfg(test)]
mod tests;

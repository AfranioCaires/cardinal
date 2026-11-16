use super::*;
use crate::model::*;
use cardinal_i18n::tr;

/// The type of a document's identifier and of the fields that reference one.
pub const OBJECT_ID: &str = "ObjectId";
/// The type of a field that holds one embedded document.
pub const OBJECT: &str = "Object";
/// The type of a field that holds a list.
pub const ARRAY: &str = "Array";

/// The field types of document diagrams, in menu order: MongoDB's BSON types.
pub const DOCUMENT_TYPES: [&str; 12] = [
    "String",
    "Int32",
    "Int64",
    "Double",
    "Decimal128",
    "Boolean",
    "Date",
    OBJECT_ID,
    OBJECT,
    ARRAY,
    "Binary",
    "Null",
];

/// Whether fields of type `ty` hold nested fields.
pub fn nests(ty: &str) -> bool {
    ty.eq_ignore_ascii_case(OBJECT) || ty.eq_ignore_ascii_case(ARRAY)
}

/// The last index of the fields nested under field `i`, or `i` itself when nothing is nested under it.
pub fn subtree_end(fields: &[Field], i: usize) -> usize {
    let Some(depth) = fields.get(i).map(|f| f.depth) else {
        return i;
    };
    fields[i + 1..]
        .iter()
        .position(|f| f.depth <= depth)
        .map_or(fields.len() - 1, |n| i + n)
}

fn table_mut(diagram: &mut Diagram, id: ElementId) -> Option<&mut Table> {
    match diagram.get_mut(id).map(|e| &mut e.kind) {
        Some(ElementKind::Table(table)) => Some(table),
        _ => None,
    }
}

/// Adds a field nested under field `parent` of collection `table`, after the fields already nested there, and
/// returns its index. The parent opens and becomes an `Object` if it held no nested fields.
pub fn add_nested_field(diagram: &mut Diagram, table: ElementId, parent: usize) -> Option<usize> {
    let target = table_mut(diagram, table)?;
    let field = target.fields.get_mut(parent)?;
    field.collapsed = false;
    if !nests(&field.data_type) {
        field.data_type = OBJECT.into();
    }
    let depth = field.depth.saturating_add(1);
    let at = subtree_end(&target.fields, parent) + 1;
    let name = crate::codec::unique_name(tr!("core.new_name.field"), "", |c| {
        target.fields.iter().any(|f| f.name.eq_ignore_ascii_case(c))
    });
    target.fields.push(Field {
        name,
        data_type: "String".into(),
        depth,
        ..Field::default()
    });
    let mut i = target.fields.len() - 1;
    while i > at {
        move_field(diagram, table, i, true);
        i -= 1;
    }
    Some(at)
}

/// Moves field `i` of `table`, with everything nested under it, one level deeper (under the field above it) or one
/// level out. Does nothing when there is no field above to nest under or the field is already at the top.
pub fn indent_field(diagram: &mut Diagram, table: ElementId, i: usize, deeper: bool) {
    let Some(target) = table_mut(diagram, table) else {
        return;
    };
    let Some(depth) = target.fields.get(i).map(|f| f.depth) else {
        return;
    };
    let above = i.checked_sub(1).map(|j| target.fields[j].depth);
    let possible = [depth > 0, above.is_some_and(|a| a >= depth)][deeper as usize];
    if !possible {
        return;
    }
    let end = subtree_end(&target.fields, i);
    for field in &mut target.fields[i..=end] {
        field.depth =
            [field.depth.saturating_sub(1), field.depth.saturating_add(1)][deeper as usize];
    }
    let parent = (0..i).rev().find(|&j| target.fields[j].depth < depth + 1);
    if let Some(index) = parent.filter(|_| deeper) {
        let field = &mut target.fields[index];
        field.collapsed = false;
        if !nests(&field.data_type) {
            field.data_type = OBJECT.into();
        }
    }
}

/// Moves field `i` of `table`, with the fields nested under it, past its neighbor at the same level above or below
/// (and everything nested under that one). Returns the field's new index, or `None` when there is no such neighbor.
pub fn move_field_block(
    diagram: &mut Diagram,
    table: ElementId,
    i: usize,
    up: bool,
) -> Option<usize> {
    let target = diagram.get(table)?.table()?;
    let depth = target.fields.get(i)?.depth;
    let end = subtree_end(&target.fields, i);
    let sibling_above = (0..i)
        .rev()
        .take_while(|&j| target.fields[j].depth >= depth)
        .find(|&j| target.fields[j].depth == depth);
    let sibling_below =
        Some(end + 1).filter(|&n| target.fields.get(n).is_some_and(|f| f.depth == depth));
    let (block, before) = if up {
        (i, sibling_above?)
    } else {
        (sibling_below?, i)
    };
    let block_end = subtree_end(&target.fields, block);
    for k in 0..=(block_end - block) {
        let mut at = block + k;
        while at > before + k {
            move_field(diagram, table, at, true);
            at -= 1;
        }
    }
    Some([i + (block_end - block + 1), before][up as usize])
}

/// Shows or hides the fields nested under field `i` of `table`.
pub fn toggle_collapsed(diagram: &mut Diagram, table: ElementId, i: usize) {
    if let Some(field) = table_mut(diagram, table).and_then(|t| t.fields.get_mut(i)) {
        field.collapsed = !field.collapsed;
    }
}

/// References collection `parent` from collection `child`: a dashed arrow to `parent` and a `<parent>_id` field
/// of type `ObjectId` in `child`, kept as a foreign key so the reference survives renames. Returns the line, or a
/// localized error when an end is not a collection or both are the same.
pub fn connect_collections(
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
    let keys: Vec<usize> = pt.primary_key().into_iter().collect();
    let line = add_line(diagram, child, parent, true);
    let table = table_mut(diagram, child).ok_or(tr!("core.link.missing_table"))?;
    let base = format!("{pname}_id");
    let name = crate::codec::unique_name(&base, "_", |c| {
        table.fields.iter().any(|x| x.name.eq_ignore_ascii_case(c))
    });
    table.fields.push(Field {
        name,
        data_type: OBJECT_ID.into(),
        foreign_key: true,
        ..Field::default()
    });
    let local = table.fields.len() - 1;
    table.constraints.push(Constraint {
        kind: ConstraintKind::ForeignKey,
        fields: vec![local],
        references: Some(parent),
        referenced_fields: keys.into_iter().take(1).collect(),
        line: Some(line),
        ..Default::default()
    });
    set_embedded(diagram, line, false);
    Ok(vec![line])
}

/// Whether the line between two collections embeds the documents of the collection it points to instead of
/// referencing them.
pub fn is_embedded(line: &Line) -> bool {
    line.a.marker == Marker::FilledDiamond
}

/// Makes `line` an embedding, drawn solid with a filled diamond on the collection that holds the documents, or a
/// reference, drawn as a dashed arrow to the referenced collection. The field the line stands for becomes an
/// `Object` or an `ObjectId` to match.
pub fn set_embedded(diagram: &mut Diagram, line: ElementId, on: bool) {
    let Some(child) = diagram
        .get(line)
        .and_then(|e| e.line())
        .and_then(|l| l.a.element)
    else {
        return;
    };
    if let Some(link) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        link.dashed = !on;
        link.open_arrow = true;
        link.line_end.arrow = !on;
        link.a.marker = [Marker::None, Marker::FilledDiamond][on as usize];
    }
    let Some(table) = table_mut(diagram, child) else {
        return;
    };
    let field = table
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey && c.line == Some(line))
        .and_then(|c| c.fields.first().copied());
    if let Some(column) = field.and_then(|i| table.fields.get_mut(i)) {
        column.data_type = [OBJECT_ID, OBJECT][on as usize].into();
    }
}

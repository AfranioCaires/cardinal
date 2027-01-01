//! Adding a shape from the phone's sheet of shapes: what it offers for a diagram's kind, and where a tap on one puts
//! it.

use cardinal_core::{edit, layout, Diagram, DiagramKind, ElementId, ElementKind, Rect};
use cardinal_i18n::tr;

use crate::tools::Tool;

/// What stays free under a new note for the lines it will have, in diagram units.
const TO_WRITE: f32 = 48.0;
/// What a tool of the sheet added to a diagram.
pub struct Added {
    /// The element to select, new or the table a field was added to.
    pub id: ElementId,
    /// The new field of the table, when that is what was added.
    pub field: Option<usize>,
    /// Whether it is written right away, since its text is what it was added for.
    pub named: bool,
}

/// Whether the phone's sheet of shapes offers `tool`: what one tap makes on its own or on the selected element.
pub fn offered(tool: Tool) -> bool {
    let joins = matches!(
        tool,
        Tool::Attribute | Tool::Identifier | Tool::Specialization | Tool::Field | Tool::KeyField
    );
    (joins || tool.places()) && tool != Tool::Text
}

/// The table a new field goes to: the selected one, or the only one of the diagram.
fn field_table(diagram: &Diagram, selected: Option<ElementId>) -> Option<ElementId> {
    let is_table = |id: &ElementId| diagram.get(*id).is_some_and(|e| e.table().is_some());
    if let Some(table) = selected.filter(is_table) {
        return Some(table);
    }
    let mut tables = diagram.elements.iter().filter(|e| e.table().is_some());
    let only = tables.next().filter(|_| tables.next().is_none());
    only.map(|e| e.id)
}

/// Adds what `tool` makes to `diagram`: joined to the `selected` element when it belongs to one, as an attribute does,
/// and otherwise in the free place of `view` nearest to its middle.
pub fn add(
    diagram: &mut Diagram,
    tool: Tool,
    selected: Option<ElementId>,
    view: Rect,
) -> Option<Added> {
    let middle = view.center();
    let mut named = false;
    let mut field = None;
    let id = match tool {
        Tool::Attribute | Tool::Identifier => {
            named = true;
            let identifier = tool == Tool::Identifier;
            let owner = selected.and_then(|id| edit::attribute_owner(diagram, id));
            let mark = if identifier { "*" } else { "" };
            let name = format!("{mark}{}", tr!("core.new_name.attribute"));
            let joined = owner.map(|owner| edit::add_attribute(diagram, owner, &name));
            if let Some(id) = joined.and_then(|made| made.first().copied()) {
                return Some(Added { id, field, named });
            }
            let made = edit::attach_attribute(diagram, None, middle, identifier);
            made.first().copied()?
        }
        Tool::Specialization => {
            let general = selected.filter(|id| {
                diagram
                    .get(*id)
                    .is_some_and(|e| matches!(e.kind, ElementKind::Entity))
            });
            if let Some(general) = general {
                let id = edit::specialize(diagram, general).first().copied()?;
                return Some(Added { id, field, named });
            }
            edit::create(
                diagram,
                ElementKind::Specialization(Default::default()),
                middle,
            )
        }
        Tool::Field | Tool::KeyField => {
            named = true;
            let key = tool == Tool::KeyField;
            if let Some(id) = field_table(diagram, selected) {
                field = edit::add_field(diagram, id, key, false);
                return Some(Added { id, field, named });
            }
            let id = edit::create(diagram, ElementKind::Table(Default::default()), middle);
            field = edit::add_field(diagram, id, key, false);
            id
        }
        tool => tool.place(diagram, middle)?,
    };
    if let Some(note) = diagram
        .get_mut(id)
        .filter(|e| matches!(e.kind, ElementKind::Text))
    {
        note.text.clear();
        named = true;
    }
    let mut bounds = layout::drawn_bounds(diagram.get(id)?);
    if tool == Tool::Text {
        bounds.h += TO_WRITE;
    }
    let spot = edit::free_spot(diagram, &[id], (bounds.w, bounds.h), middle, view);
    let from = bounds.center();
    layout::move_elements(
        diagram,
        &[id],
        (spot.x - from.x).round(),
        (spot.y - from.y).round(),
    );
    Some(Added { id, field, named })
}

/// The tools of diagrams of kind `kind` the sheet offers, in the desktop rail's order. The note is left out: it has
/// its own button in the bar.
pub fn offered_for(kind: DiagramKind) -> Vec<Tool> {
    Tool::for_kind(kind)
        .into_iter()
        .filter(|tool| offered(*tool))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 390.0,
        h: 640.0,
    };

    #[test]
    fn everything_the_desktop_makes_with_one_tool_is_offered() {
        let missing: Vec<Tool> = Tool::for_kind(DiagramKind::Conceptual)
            .into_iter()
            .chain(Tool::for_kind(DiagramKind::Logical))
            .filter(|tool| !offered(*tool))
            .filter(|tool| {
                !matches!(
                    tool,
                    Tool::Select
                        | Tool::Hand
                        | Tool::Link
                        | Tool::Text
                        | Tool::FreeText
                        | Tool::Comment
                )
            })
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn attributes_join_the_selected_entity_and_the_next_one_joins_it_too() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let entity = add(&mut diagram, Tool::Entity, None, VIEW).unwrap().id;
        let first = add(&mut diagram, Tool::Identifier, Some(entity), VIEW).unwrap();
        let second = add(&mut diagram, Tool::Attribute, Some(first.id), VIEW).unwrap();
        assert!(first.named && second.named);
        assert_eq!(diagram.neighbors(entity).len(), 2);
        let ElementKind::Attribute(attribute) = &diagram.get(first.id).unwrap().kind else {
            panic!("an identifier is an attribute");
        };
        assert!(attribute.identifier);
    }

    #[test]
    fn a_field_goes_to_the_only_table_or_brings_its_own() {
        let mut diagram = Diagram::new(DiagramKind::Logical, "t");
        let first = add(&mut diagram, Tool::KeyField, None, VIEW).unwrap();
        let second = add(&mut diagram, Tool::Field, None, VIEW).unwrap();
        assert_eq!(first.id, second.id);
        let table = diagram.get(first.id).unwrap().table().unwrap();
        assert_eq!(second.field, Some(table.fields.len() - 1));
        assert!(table.fields[first.field.unwrap()].primary_key);
    }

    #[test]
    fn shapes_added_one_after_the_other_do_not_cover_each_other() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let mut placed: Vec<Rect> = Vec::new();
        for tool in [Tool::Entity, Tool::Relationship, Tool::Entity] {
            let id = add(&mut diagram, tool, None, VIEW).unwrap().id;
            let bounds = diagram.get(id).unwrap().bounds;
            assert!(placed.iter().all(|other| !other.intersects(&bounds)));
            placed.push(bounds);
        }
    }
}

//! Commands over the selection that the desktop and the web run alike: arranging part of a diagram, containers,
//! turning, views, and what the inspector lists about an element.

use std::collections::HashSet;

use cardinal_core::project::View;
use cardinal_core::{layout, Diagram, Element, ElementId, ElementKind};
use cardinal_i18n::tr;

use crate::doc::Document;

/// Aligns or spreads the selected top-level shapes as `how` says, as one edit named after `how`. When fewer shapes
/// are selected than `how` needs, changes nothing and returns how many it needs.
pub fn arrange(doc: &mut Document, how: layout::guides::Arrange) -> Result<(), usize> {
    let shapes: Vec<(ElementId, cardinal_core::Rect)> = doc
        .diagram
        .elements
        .iter()
        .filter(|e| e.is_top_box() && doc.selection.contains(&e.id))
        .map(|e| (e.id, layout::drawn_bounds(e)))
        .collect();
    if shapes.len() < how.needs() {
        return Err(how.needs());
    }
    let rects: Vec<_> = shapes.iter().map(|shape| shape.1).collect();
    let moves = layout::guides::arrange(&rects, how);
    doc.edit(how.label(), |diagram| {
        for ((id, _), (dx, dy)) in shapes.iter().zip(moves) {
            layout::move_elements(diagram, &[*id], dx, dy);
        }
    });
    Ok(())
}

/// Closes `members` over attributes attached to a member, lines whose two ends are both in the set, and cardinality
/// labels on those lines.
pub fn expand(diagram: &Diagram, members: &[ElementId]) -> HashSet<ElementId> {
    let mut set: HashSet<ElementId> = members.iter().copied().collect();
    let is_attr = |id: ElementId| {
        diagram
            .get(id)
            .is_some_and(|e| matches!(e.kind, ElementKind::Attribute(_)))
    };
    let ends = |e: &Element| {
        e.line()
            .and_then(|l| Some((l.a.element?, l.line_end.element?)))
    };
    loop {
        let before = set.len();
        for (from, to) in diagram.elements.iter().filter_map(ends) {
            let (has_a, has_b) = (set.contains(&from), set.contains(&to));
            if has_a && !has_b && is_attr(to) {
                set.insert(to);
            }
            if !has_a && has_b && is_attr(from) {
                set.insert(from);
            }
        }
        if set.len() == before {
            break;
        }
    }
    let lines: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| ends(e).is_some_and(|(a, b)| set.contains(&a) && set.contains(&b)))
        .map(|e| e.id)
        .collect();
    set.extend(lines);
    let cards: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| match &e.kind {
            ElementKind::Cardinality(cardinality) => {
                cardinality.line.is_some_and(|l| set.contains(&l))
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect();
    set.extend(cards);
    set
}

/// How many of `ids` are top-level boxes, which [`organize_part`] arranges when there are two or more.
pub fn top_boxes(diagram: &Diagram, ids: &[ElementId]) -> usize {
    ids.iter()
        .filter(|id| diagram.get(**id).is_some_and(Element::is_top_box))
        .count()
}

/// Arranges the whole diagram with the engine for its kind, handing the positions back to the layout.
pub fn organize_all(diagram: &mut Diagram) {
    cardinal_core::extra::set_manual_layout(&mut diagram.extra, false);
    cardinal_layout::arrange(diagram, &cardinal_layout::LayoutOptions::default());
}

/// Lays out the elements in the closure of `sel` as a separate diagram and moves the result back to where the group
/// was, then untangles the whole diagram.
pub fn organize_part(diagram: &mut Diagram, sel: &[ElementId]) {
    let keep = expand(diagram, sel);
    let inside = |e: &Element| keep.contains(&e.id) || e.parent.is_some_and(|p| keep.contains(&p));
    let bounds = |d: &Diagram| {
        d.elements
            .iter()
            .filter(|e| inside(e) && cardinal_layout::is_node(e))
            .map(layout::drawn_bounds)
            .reduce(|a, b| a.union(&b))
    };
    let Some(before) = bounds(diagram) else {
        return;
    };
    let mut part = diagram.clone();
    part.elements.retain(|e| inside(e));
    cardinal_layout::arrange(&mut part, &cardinal_layout::LayoutOptions::default());
    let Some(after) = bounds(&part) else { return };
    let ids: Vec<ElementId> = part
        .elements
        .iter()
        .filter(|e| cardinal_layout::is_node(e))
        .map(|e| e.id)
        .collect();
    layout::move_elements(&mut part, &ids, before.x - after.x, before.y - after.y);
    for element in part.elements {
        if let Some(slot) = diagram.get_mut(element.id) {
            *slot = element;
        }
    }
    cardinal_layout::tidy(diagram, &ids);
}

/// Whether the one element `id` can be made a container: a box with no parent. `Some` holds whether it is one.
pub fn container(diagram: &Diagram, id: ElementId) -> Option<bool> {
    let element = diagram.get(id)?;
    (element.kind.is_box() && element.parent.is_none()).then_some(element.container)
}

/// Turns the container flag of the boxes among `ids` on or off. A new container adopts the free shapes already
/// sitting inside it; one turned off frees what it held.
pub fn set_container(diagram: &mut Diagram, ids: &[ElementId], on: bool) {
    for id in ids {
        let freed: Vec<ElementId> = diagram
            .elements
            .iter()
            .filter(|e| e.owner == Some(*id))
            .map(|e| e.id)
            .collect();
        let Some(element) = diagram.get_mut(*id) else {
            continue;
        };
        if !element.kind.is_box() || element.parent.is_some() {
            continue;
        }
        element.container = on;
        let inside = element.bounds;
        if !on {
            for element in diagram
                .elements
                .iter_mut()
                .filter(|e| freed.contains(&e.id))
            {
                element.owner = None;
            }
            continue;
        }
        let loose: Vec<ElementId> = diagram
            .elements
            .iter()
            .filter(|e| e.id != *id && e.owner.is_none() && inside.contains(e.bounds.center()))
            .map(|e| e.id)
            .collect();
        diagram.adopt(&loose);
    }
}

/// The elements of `ids` that can turn and are not locked.
pub fn turnable(diagram: &Diagram, ids: &[ElementId]) -> Vec<ElementId> {
    ids.iter()
        .copied()
        .filter(|id| {
            diagram
                .get(*id)
                .is_some_and(|e| layout::turns(e) && !e.locked)
        })
        .collect()
}

/// Turns `ids` by `degrees` clockwise, or straightens them with `None`.
pub fn rotate(diagram: &mut Diagram, ids: &[ElementId], degrees: Option<f32>) {
    for id in ids {
        if let Some(element) = diagram.get_mut(*id) {
            element.rotation = degrees.map_or(0.0, |by| (element.rotation + by).rem_euclid(360.0));
        }
    }
}

/// Makes a view of the selected elements that are not lines, named after the first two labels, and shows it.
/// Returns its name, or `None` when nothing usable is selected.
pub fn add_view(doc: &mut Document) -> Option<String> {
    let members: Vec<ElementId> = doc
        .selection
        .iter()
        .copied()
        .filter(|id| doc.diagram.get(*id).is_some_and(|e| !e.kind.is_line()))
        .collect();
    if members.is_empty() {
        return None;
    }
    let names: Vec<String> = members
        .iter()
        .filter_map(|id| doc.diagram.get(*id))
        .filter(|e| !matches!(e.kind, ElementKind::Attribute(_)))
        .map(|e| e.text.replace('\n', " "))
        .filter(|s| !s.trim().is_empty())
        .take(2)
        .collect();
    let name = match names.as_slice() {
        [] => tr!("shell.view_default").to_string(),
        [one] => one.clone(),
        [first, second, ..] => format!("{first}, {second}…"),
    };
    let model = doc.active_model.clone();
    let mut new_id = String::new();
    doc.edit_project(|project| {
        let Some(target) = project.model_mut(&model) else {
            return;
        };
        let number = (1..)
            .find(|n| !target.views.iter().any(|v| v.id == format!("v{n}")))
            .unwrap_or(1);
        new_id = format!("v{number}");
        target.views.push(View {
            id: new_id.clone(),
            name: name.clone(),
            members,
            positions: Default::default(),
        });
    });
    doc.view = Some(new_id);
    Some(name)
}

/// How many elements of each kind the diagram has, lines left out, in the order they first appear.
pub fn count_summary(diagram: &Diagram) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for element in &diagram.elements {
        if element.kind.is_connector() {
            continue;
        }
        let text = element.kind.label().to_string();
        match counts.iter_mut().find(|x| x.0 == text) {
            Some(x) => x.1 += 1,
            None => counts.push((text, 1)),
        }
    }
    counts
}

/// The name the inspector gives an element: its text, or "unnamed".
pub fn display_name(element: &Element) -> String {
    if element.text.is_empty() {
        tr!("inspector.unnamed").into()
    } else {
        element.text.clone()
    }
}

/// What element `id` is linked to, as `kind · name`, leaving out the attributes of what takes attributes.
pub fn linked_to(diagram: &Diagram, id: ElementId) -> Vec<(ElementId, String)> {
    let Some(element) = diagram.get(id) else {
        return Vec::new();
    };
    diagram
        .neighbors(id)
        .into_iter()
        .filter_map(|n| diagram.get(n))
        .filter(|x| {
            !(element.kind.takes_attributes() && matches!(x.kind, ElementKind::Attribute(_)))
        })
        .map(|x| {
            let name = display_name(x);
            let name = name.lines().next().unwrap_or_default();
            (x.id, format!("{} · {}", x.kind.label(), name))
        })
        .collect()
}

#[cfg(test)]
mod tests;

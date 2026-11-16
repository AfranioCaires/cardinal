//! Default sizes and text-driven width heuristics for new and renamed elements.

use crate::model::*;

/// Height of an attribute, in diagram units.
pub const ATTRIBUTE_H: f32 = 14.0;
/// Vertical step between stacked attributes, in diagram units.
pub const ATTRIBUTE_ROW: f32 = 20.0;
/// Gap between an entity and the attributes beside it, in diagram units.
pub const ATTRIBUTE_GAP: f32 = 28.0;

/// Width and height in diagram units of a freshly created element of `kind`.
pub fn default_size(kind: &ElementKind) -> (f32, f32) {
    match kind {
        ElementKind::Entity => (120.0, 58.0),
        ElementKind::AssociativeEntity => (158.0, 64.0),
        ElementKind::Relationship => (110.0, 50.0),
        ElementKind::Attribute(_) => (72.0, ATTRIBUTE_H),
        ElementKind::Specialization(_) | ElementKind::Union(_) => (40.0, 32.0),
        ElementKind::Table(_) => (170.0, 100.0),
        ElementKind::Text => (150.0, 36.0),
        _ => (120.0, 58.0),
    }
}

/// Width an attribute needs for `text`, at least 40, estimated at 6.4 units per character plus padding and the circle.
pub fn attribute_width(text: &str) -> f32 {
    (text.chars().count() as f32 * 6.4 + 14.0 + 8.0).max(40.0)
}

/// Width of a relationship diamond that fits `text`, never smaller than `current`.
///
/// The text must fit in the inscribed rectangle, hence the division by 0.7.
pub fn diamond_width(text: &str, current: f32) -> f32 {
    let needed = (text.chars().count() as f32 * 6.6 + 12.0) / 0.7;
    current.max(needed).round()
}

/// Renames a relationship and widens its diamond to fit.
///
/// The extra width grows toward the side with fewer connected neighbors, so lines on
/// the busier side keep their attachment points.
pub fn rename_relationship(diagram: &mut Diagram, id: ElementId, name: String) {
    let pull: Vec<f32> = diagram
        .neighbors(id)
        .iter()
        .filter_map(|n| diagram.get(*n))
        .map(|n| n.bounds.center().x)
        .collect();
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let w = diamond_width(&name, element.bounds.w);
    let grow = w - element.bounds.w;
    let cx = element.bounds.center().x;
    let left = pull.iter().filter(|x| **x < cx).count();
    let right = pull.len() - left;
    element.bounds.x -= match left.cmp(&right) {
        std::cmp::Ordering::Greater => 0.0,
        std::cmp::Ordering::Less => grow,
        std::cmp::Ordering::Equal => grow / 2.0,
    };
    element.bounds.w = w;
    element.set_text(name);
}

/// Whether text element `e` of `d` is bare text, with no note box around it: its `text_kind` extra is `0`, or it has
/// none on an Excalidraw board, where text is always bare.
pub fn bare_text(diagram: &Diagram, element: &Element) -> bool {
    crate::extra::TextBox::of(&element.extra).map_or(diagram.kind.spec().whiteboard, |b| {
        b == crate::extra::TextBox::None
    })
}

/// Size in diagram units of a bare text box holding `text` at font `size`, with the padding the renderer leaves.
///
/// Characters are estimated at 0.6 of the font size, as for other widths here.
pub fn text_size(text: &str, size: f32) -> (f32, f32) {
    let lines = text.lines().count().max(1) as f32;
    let widest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    let w = (widest * size * 0.6 + 16.0).max(24.0).round();
    let h = (lines * 16.0 * size / 12.0 + 12.0).round();
    (w, h)
}

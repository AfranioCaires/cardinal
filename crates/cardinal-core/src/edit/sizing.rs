//! Default sizes and text-driven width heuristics for new and renamed elements.

use crate::model::*;

/// Width and height in diagram units of a freshly created element of `kind`.
pub fn default_size(kind: &ElementKind) -> (f32, f32) {
    match kind {
        ElementKind::Entity => (120.0, 58.0),
        ElementKind::AssociativeEntity => (158.0, 64.0),
        ElementKind::Relationship => (110.0, 50.0),
        ElementKind::Attribute(_) => (72.0, 14.0),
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
pub fn rename_relationship(d: &mut Diagram, id: ElementId, name: String) {
    let pull: Vec<f32> = d
        .neighbors(id)
        .iter()
        .filter_map(|n| d.get(*n))
        .map(|n| n.bounds.center().x)
        .collect();
    let Some(e) = d.get_mut(id) else { return };
    let w = diamond_width(&name, e.bounds.w);
    let grow = w - e.bounds.w;
    let cx = e.bounds.center().x;
    let left = pull.iter().filter(|x| **x < cx).count();
    let right = pull.len() - left;
    e.bounds.x -= match left.cmp(&right) {
        std::cmp::Ordering::Greater => 0.0,
        std::cmp::Ordering::Less => grow,
        std::cmp::Ordering::Equal => grow / 2.0,
    };
    e.bounds.w = w;
    e.set_text(name);
}

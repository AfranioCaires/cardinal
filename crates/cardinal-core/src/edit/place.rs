//! Where a new element goes when nobody points at a place for it.

use crate::geom::{Point, Rect};
use crate::layout;
use crate::model::{Diagram, ElementId, ElementKind};
use crate::shapes;

/// What stays free around a new element, in diagram units.
const APART: f32 = 24.0;
/// The distance between two places tried, and how many are tried to each side.
const STEP: f32 = 12.0;
const TRIES: i32 = 40;
/// How much farther a place beside counts than one above or below: views are taller than wide where this is used.
const SIDEWAYS: f32 = 1.3;

/// The center nearest to `at` where a box `size` big fits inside `within` clear of every other box but `ignored`. When
/// `within` is full, it is the nearest such place outside, and when there is none near either, `at` or, if another box
/// is centered there, a step down and to the right of it.
pub fn free_spot(
    diagram: &Diagram,
    ignored: &[ElementId],
    size: (f32, f32),
    at: Point,
    within: Rect,
) -> Point {
    let taken: Vec<Rect> = diagram
        .elements
        .iter()
        .filter(|e| e.kind.is_box() && !shapes::holds_others(e) && !ignored.contains(&e.id))
        .map(|e| layout::element_rect(diagram, e))
        .collect();
    let around = |center: Point| {
        Rect::new(
            center.x - size.0 / 2.0,
            center.y - size.1 / 2.0,
            size.0,
            size.1,
        )
    };
    let inside = |center: &Point| {
        let rect = around(*center);
        rect.x >= within.x
            && rect.y >= within.y
            && rect.right() <= within.right()
            && rect.bottom() <= within.bottom()
    };
    let clear = |center: &Point| {
        let clear = around(*center).inflate(APART);
        !taken.iter().any(|other| other.intersects(&clear))
    };
    let far = |center: &Point| ((center.x - at.x) * SIDEWAYS).hypot(center.y - at.y);
    let offset = |i: i32| i as f32 * STEP;
    let free: Vec<Point> = (-TRIES..=TRIES)
        .flat_map(|j| (-TRIES..=TRIES).map(move |i| (i, j)))
        .map(|(i, j)| Point::new(at.x + offset(i), at.y + offset(j)))
        .filter(clear)
        .collect();
    // On a tie the place below comes before the one above, as a reader goes on.
    let nearest = |a: &&Point, b: &&Point| far(a).total_cmp(&far(b)).then(b.y.total_cmp(&a.y));
    free.iter()
        .filter(|spot| inside(spot))
        .min_by(nearest)
        .or_else(|| free.iter().min_by(nearest))
        .copied()
        .unwrap_or_else(|| {
            let mut spot = at;
            while taken
                .iter()
                .any(|other| other.center().distance(spot) < STEP / 2.0)
            {
                spot = Point::new(spot.x + APART, spot.y + APART);
            }
            spot
        })
}

/// The element a new attribute belongs to when `selected` is selected: itself when it is an entity or a relationship,
/// and the owner of the attribute when it is one, so attributes added one after the other end up side by side.
pub fn attribute_owner(diagram: &Diagram, selected: ElementId) -> Option<ElementId> {
    let element = diagram.get(selected)?;
    if !element.kind.takes_attributes() {
        return None;
    }
    if !matches!(element.kind, ElementKind::Attribute(_)) {
        return Some(selected);
    }
    diagram.neighbors(selected).into_iter().find(|id| {
        diagram.get(*id).is_some_and(|e| {
            e.kind.takes_attributes() && !matches!(e.kind, ElementKind::Attribute(_))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit;
    use crate::model::DiagramKind;

    const VIEW: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 390.0,
        h: 700.0,
    };

    fn boxed(diagram: &mut Diagram, at: Point) -> Rect {
        let id = edit::create(diagram, ElementKind::Entity, at);
        diagram.get(id).unwrap().bounds
    }

    #[test]
    fn elements_added_to_the_middle_of_a_view_do_not_cover_each_other() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let middle = VIEW.center();
        let mut placed: Vec<Rect> = Vec::new();
        for i in 0..12 {
            let at = free_spot(&diagram, &[], (120.0, 58.0), middle, VIEW);
            if i == 0 {
                assert_eq!(at, middle);
            }
            let rect = boxed(&mut diagram, at);
            assert!(placed.iter().all(|other| !other.intersects(&rect)));
            placed.push(rect);
        }
    }

    #[test]
    fn a_new_element_goes_outside_a_full_view_rather_than_over_another() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let small = Rect::new(0.0, 0.0, 140.0, 80.0);
        let taken = boxed(&mut diagram, small.center());
        let at = free_spot(&diagram, &[], (120.0, 58.0), small.center(), small);
        let made = boxed(&mut diagram, at);
        assert!(!made.intersects(&taken));
        assert!(at.distance(small.center()) < 160.0, "{at:?}");
    }

    #[test]
    fn an_attribute_passes_the_next_one_on_to_its_entity() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let entity = edit::create(&mut diagram, ElementKind::Entity, Point::new(200.0, 200.0));
        let made = edit::add_attribute(&mut diagram, entity, "name");
        assert_eq!(attribute_owner(&diagram, entity), Some(entity));
        assert_eq!(attribute_owner(&diagram, made[0]), Some(entity));
        let alone = edit::create(&mut diagram, ElementKind::Text, Point::new(0.0, 0.0));
        assert_eq!(attribute_owner(&diagram, alone), None);
    }
}

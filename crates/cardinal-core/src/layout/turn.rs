use super::geometry::{clip, contains, drawn_bounds, outline};
use crate::geom::{Point, Rect};
use crate::model::{Element, ElementKind};

/// Whether `element` can be turned on the canvas: catalogue shapes that don't hold other elements and don't show a
/// picture.
///
/// Other kinds keep a [`Element::rotation`] read from a file but are drawn and hit upright, since their text and
/// pictures can't be painted turned.
pub fn turns(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Shape { .. })
        && element.picture.is_none()
        && !crate::shapes::is_container(element)
}

/// The turn of `element` in radians, clockwise, or zero when it is drawn upright.
pub fn turn(element: &Element) -> f32 {
    [0.0, element.rotation.to_radians()][(turns(element) && element.rotation != 0.0) as usize]
}

/// `point` turned by `angle` radians clockwise about `center`.
pub fn spin(point: Point, center: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    let (dx, dy) = (point.x - center.x, point.y - center.y);
    Point::new(
        center.x + dx * cos - dy * sin,
        center.y + dx * sin + dy * cos,
    )
}

/// A point of the page in the upright frame of `element`, where its outline is axis aligned.
pub fn to_local(element: &Element, point: Point) -> Point {
    spin(point, drawn_bounds(element).center(), -turn(element))
}

/// A point of the upright frame of `element` back on the page.
pub fn to_world(element: &Element, point: Point) -> Point {
    spin(point, drawn_bounds(element).center(), turn(element))
}

/// The box around `rect` once turned by `angle` radians about its center.
pub fn turned_box(rect: Rect, angle: f32) -> Rect {
    if angle == 0.0 {
        return rect;
    }
    let point = rect.center();
    let corners = [
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ]
    .map(|p| spin(p, point, angle));
    let (mut lo, mut hi) = (corners[0], corners[0]);
    for corner in corners {
        lo = Point::new(lo.x.min(corner.x), lo.y.min(corner.y));
        hi = Point::new(hi.x.max(corner.x), hi.y.max(corner.y));
    }
    Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
}

/// The four corners of `rect` turned with `element`, clockwise from the top left.
pub fn turned_corners(element: &Element, rect: Rect) -> [Point; 4] {
    [
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ]
    .map(|p| to_world(element, p))
}

/// Like [`clip`] on the outline of `element`, with the outline turned as drawn.
pub fn clip_on(element: &Element, from: Point, toward: Point) -> Point {
    to_world(
        element,
        clip(
            &outline(element),
            to_local(element, from),
            to_local(element, toward),
        ),
    )
}

/// Like [`contains`] on the outline of `element`, with the outline turned as drawn.
pub fn contains_on(element: &Element, point: Point) -> bool {
    contains(&outline(element), to_local(element, point))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ElementId;

    fn bar(rotation: f32) -> Element {
        let mut element = Element::new(
            ElementId(1),
            ElementKind::Shape {
                shape: "free_rectangle".into(),
            },
            Rect::new(0.0, 40.0, 100.0, 20.0),
            "",
        );
        element.rotation = rotation;
        element
    }

    #[test]
    fn a_quarter_turned_bar_stands_upright() {
        let element = bar(90.0);
        assert!(contains_on(&element, Point::new(50.0, 5.0)));
        assert!(!contains_on(&element, Point::new(5.0, 50.0)));
        let bounds = turned_box(element.bounds, turn(&element));
        assert!((bounds.x - 40.0).abs() < 1e-3 && (bounds.h - 100.0).abs() < 1e-3);
        let point = clip_on(&element, Point::new(50.0, 50.0), Point::new(50.0, -100.0));
        assert!((point.y - 0.0).abs() < 1e-3, "{point:?}");
    }

    #[test]
    fn kinds_that_cant_turn_stay_upright() {
        let mut element = bar(45.0);
        element.kind = ElementKind::Text;
        assert_eq!(turn(&element), 0.0);
        assert!(contains_on(&element, Point::new(5.0, 50.0)));
    }
}

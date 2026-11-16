use super::geometry::{clip, contains, drawn_bounds, outline};
use crate::geom::{Point, Rect};
use crate::model::{Element, ElementKind};

/// Whether `e` can be turned on the canvas: catalogue shapes that don't hold other elements and don't show a picture.
///
/// Other kinds keep a [`Element::rotation`] read from a file but are drawn and hit upright, since their text and
/// pictures can't be painted turned.
pub fn turns(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Shape { .. })
        && element.picture.is_none()
        && !crate::shapes::is_container(element)
}

/// The turn of `e` in radians, clockwise, or zero when it is drawn upright.
pub fn turn(element: &Element) -> f32 {
    [0.0, element.rotation.to_radians()][(turns(element) && element.rotation != 0.0) as usize]
}

/// `p` turned by `angle` radians clockwise about `c`.
pub fn spin(p: Point, point: Point, angle: f32) -> Point {
    let (s, k) = angle.sin_cos();
    let (dx, dy) = (p.x - point.x, p.y - point.y);
    Point::new(point.x + dx * k - dy * s, point.y + dx * s + dy * k)
}

/// A point of the page in the upright frame of `e`, where its outline is axis aligned.
pub fn to_local(element: &Element, point: Point) -> Point {
    spin(point, drawn_bounds(element).center(), -turn(element))
}

/// A point of the upright frame of `e` back on the page.
pub fn to_world(element: &Element, point: Point) -> Point {
    spin(point, drawn_bounds(element).center(), turn(element))
}

/// The box around `r` once turned by `angle` radians about its center.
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
    for p in corners {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
}

/// The four corners of `r` turned with `e`, clockwise from the top left.
pub fn turned_corners(e: &Element, r: Rect) -> [Point; 4] {
    [
        Point::new(r.x, r.y),
        Point::new(r.right(), r.y),
        Point::new(r.right(), r.bottom()),
        Point::new(r.x, r.bottom()),
    ]
    .map(|p| to_world(e, p))
}

/// Like [`clip`] on the outline of `e`, with the outline turned as drawn.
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

/// Like [`contains`] on the outline of `e`, with the outline turned as drawn.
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

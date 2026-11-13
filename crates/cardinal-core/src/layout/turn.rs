use super::geometry::{clip, contains, drawn_bounds, outline};
use crate::geom::{Point, Rect};
use crate::model::{Element, ElementKind};

/// Whether `e` can be turned on the canvas: catalogue shapes that don't hold other elements and don't show a picture.
///
/// Other kinds keep a [`Element::rotation`] read from a file but are drawn and hit upright, since their text and
/// pictures can't be painted turned.
pub fn turns(e: &Element) -> bool {
    matches!(e.kind, ElementKind::Shape { .. })
        && e.picture.is_none()
        && !crate::shapes::is_container(e)
}

/// The turn of `e` in radians, clockwise, or zero when it is drawn upright.
pub fn turn(e: &Element) -> f32 {
    [0.0, e.rotation.to_radians()][(turns(e) && e.rotation != 0.0) as usize]
}

/// `p` turned by `angle` radians clockwise about `c`.
pub fn spin(p: Point, c: Point, angle: f32) -> Point {
    let (s, k) = angle.sin_cos();
    let (dx, dy) = (p.x - c.x, p.y - c.y);
    Point::new(c.x + dx * k - dy * s, c.y + dx * s + dy * k)
}

/// A point of the page in the upright frame of `e`, where its outline is axis aligned.
pub fn to_local(e: &Element, p: Point) -> Point {
    spin(p, drawn_bounds(e).center(), -turn(e))
}

/// A point of the upright frame of `e` back on the page.
pub fn to_world(e: &Element, p: Point) -> Point {
    spin(p, drawn_bounds(e).center(), turn(e))
}

/// The box around `r` once turned by `angle` radians about its center.
pub fn turned_box(r: Rect, angle: f32) -> Rect {
    if angle == 0.0 {
        return r;
    }
    let c = r.center();
    let corners = [
        Point::new(r.x, r.y),
        Point::new(r.right(), r.y),
        Point::new(r.right(), r.bottom()),
        Point::new(r.x, r.bottom()),
    ]
    .map(|p| spin(p, c, angle));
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
pub fn clip_on(e: &Element, from: Point, toward: Point) -> Point {
    to_world(e, clip(&outline(e), to_local(e, from), to_local(e, toward)))
}

/// Like [`contains`] on the outline of `e`, with the outline turned as drawn.
pub fn contains_on(e: &Element, p: Point) -> bool {
    contains(&outline(e), to_local(e, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ElementId;

    fn bar(rotation: f32) -> Element {
        let mut e = Element::new(
            ElementId(1),
            ElementKind::Shape {
                shape: "free_rectangle".into(),
            },
            Rect::new(0.0, 40.0, 100.0, 20.0),
            "",
        );
        e.rotation = rotation;
        e
    }

    #[test]
    fn a_quarter_turned_bar_stands_upright() {
        let e = bar(90.0);
        assert!(contains_on(&e, Point::new(50.0, 5.0)));
        assert!(!contains_on(&e, Point::new(5.0, 50.0)));
        let b = turned_box(e.bounds, turn(&e));
        assert!((b.x - 40.0).abs() < 1e-3 && (b.h - 100.0).abs() < 1e-3);
        let p = clip_on(&e, Point::new(50.0, 50.0), Point::new(50.0, -100.0));
        assert!((p.y - 0.0).abs() < 1e-3, "{p:?}");
    }

    #[test]
    fn kinds_that_cant_turn_stay_upright() {
        let mut e = bar(45.0);
        e.kind = ElementKind::Text;
        assert_eq!(turn(&e), 0.0);
        assert!(contains_on(&e, Point::new(5.0, 50.0)));
    }
}

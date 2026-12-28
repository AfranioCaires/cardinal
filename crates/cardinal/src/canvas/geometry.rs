//! Pure geometry for selection handles, link ports and selection outlines, in diagram units.
//!
//! Handle and port sizes are expressed in screen pixels and divided by the zoom where they are
//! used, so they keep the same on-screen size at every zoom level.

use cardinal_core::layout::{self};
use cardinal_core::{Element, ElementKind, Point, Rect};
use gpui::CursorStyle;

use crate::render::scene::{Prim, Stroke};

/// How far from an element a click still hits it, in screen pixels.
pub(crate) const HIT_PX: f32 = 5.0;

/// Side of a resize handle, in pixels.
pub(crate) const HANDLE: f32 = 7.0;

/// The eight resize handles of `rect`, clockwise from the top-left corner: corners at even indices
/// 0, 2, 4, 6 and edge midpoints at odd ones. [`resize_cursor`] and the resize drag rely on this order.
pub(crate) fn handles(rect: Rect) -> [Point; 8] {
    let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    [
        Point::new(rect.x, rect.y),
        Point::new(cx, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), cy),
        Point::new(rect.right(), rect.bottom()),
        Point::new(cx, rect.bottom()),
        Point::new(rect.x, rect.bottom()),
        Point::new(rect.x, cy),
    ]
}

/// Index of the rotation knob among the handles [`handle_points`] gives, after the eight resize handles.
pub(crate) const KNOB: usize = 8;
/// How far above the top edge the rotation knob sits, in pixels.
const KNOB_OUT: f32 = 22.0;

/// The eight resize handles of `element` turned with it, as [`handles`] orders them, then for shapes that turn the
/// rotation knob above the middle of the top edge.
pub(crate) fn handle_points(element: &Element, zoom: f32) -> Vec<Point> {
    let rect = layout::drawn_bounds(element);
    let mut out: Vec<Point> = handles(rect)
        .iter()
        .map(|&p| layout::to_world(element, p))
        .collect();
    if layout::turns(element) {
        out.push(layout::to_world(
            element,
            Point::new(rect.x + rect.w / 2.0, rect.y - KNOB_OUT / zoom),
        ));
    }
    out
}

/// Mouse cursor for the handle at `handle`, an index into [`handle_points`], on a shape turned `degrees` clockwise.
pub(super) fn handle_cursor(handle: usize, degrees: f32) -> CursorStyle {
    if handle == KNOB {
        return CursorStyle::PointingHand;
    }
    let steps = (degrees / 45.0).round().rem_euclid(8.0) as usize;
    resize_cursor((handle + steps) % 8)
}

/// Mouse cursor for the handle at `handle`, an index into [`handles`].
fn resize_cursor(handle: usize) -> CursorStyle {
    match handle {
        0 | 4 => CursorStyle::ResizeUpLeftDownRight,
        2 | 6 => CursorStyle::ResizeUpRightDownLeft,
        1 | 5 => CursorStyle::ResizeUpDown,
        _ => CursorStyle::ResizeLeftRight,
    }
}

/// The edges `(left, top, right, bottom)` a drag of `handle` gives a box that was `orig`, changed so the box keeps
/// the proportions of `orig`: a corner grows both sides by the larger change, with the opposite corner staying put;
/// a side handle grows the other side to match, around its middle.
fn keep_ratio(
    orig: Rect,
    handle: usize,
    (left, top, right, bottom): (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    let (ow, oh) = (orig.w.max(1.0), orig.h.max(1.0));
    let scale = match handle {
        1 | 5 => (bottom - top) / oh,
        3 | 7 => (right - left) / ow,
        _ => ((right - left) / ow).max((bottom - top) / oh),
    };
    let (w, h) = (ow * scale, oh * scale);
    let (mx, my) = (orig.x + ow / 2.0, orig.y + oh / 2.0);
    match handle {
        0 => (
            orig.right() - w,
            orig.bottom() - h,
            orig.right(),
            orig.bottom(),
        ),
        2 => (orig.x, orig.bottom() - h, orig.x + w, orig.bottom()),
        4 => (orig.x, orig.y, orig.x + w, orig.y + h),
        6 => (orig.right() - w, orig.y, orig.right(), orig.y + h),
        1 | 5 => (mx - w / 2.0, top, mx + w / 2.0, bottom),
        _ => (left, my - h / 2.0, right, my + h / 2.0),
    }
}

/// The edges `(left, top, right, bottom)` of box `orig` once handle `handle` is dragged by `(dx, dy)`.
pub(super) fn dragged_edges(orig: Rect, handle: usize, dx: f32, dy: f32) -> (f32, f32, f32, f32) {
    let (mut left, mut top, mut right, mut bottom) = (orig.x, orig.y, orig.right(), orig.bottom());
    match handle {
        0 => {
            left += dx;
            top += dy
        }
        1 => top += dy,
        2 => {
            right += dx;
            top += dy
        }
        3 => right += dx,
        4 => {
            right += dx;
            bottom += dy
        }
        5 => bottom += dy,
        6 => {
            left += dx;
            bottom += dy
        }
        _ => left += dx,
    }
    (left, top, right, bottom)
}

/// Radius of a link port, in pixels.
pub(crate) const PORT_R: f32 = 4.5;
const PORT_OUT: f32 = 14.0;

/// True for the element kinds that can be an end of a link and therefore show ports.
pub(crate) fn connectable(kind: &ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Table(_)
            | ElementKind::Specialization(_)
            | ElementKind::Union(_)
            | ElementKind::Shape { .. }
    )
}

/// Below this many pixels on screen, across its narrower side, a shape shows no link ports or resize handles: the
/// eight handles' grab squares, [`HANDLE`] pixels each way, would cover all of it, and its ports would sit on top of
/// one another.
const GRIPS_FROM_PX: f32 = 16.0;

/// Whether a shape whose drawn bounds are `rect` is big enough at `zoom` to show its ports and handles.
pub(crate) fn grips_fit(rect: Rect, zoom: f32) -> bool {
    rect.w.min(rect.h) * zoom >= GRIPS_FROM_PX
}

/// The four link ports (top, right, bottom, left) placed just outside `rect`, at a fixed screen distance from it regardless of `zoom`.
pub(crate) fn ports(rect: Rect, zoom: f32) -> [Point; 4] {
    let offset = PORT_OUT / zoom;
    let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    [
        Point::new(cx, rect.y - offset),
        Point::new(rect.right() + offset, cy),
        Point::new(cx, rect.bottom() + offset),
        Point::new(rect.x - offset, cy),
    ]
}

/// How the ring around a selected shape is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ring {
    /// The width of its line, in screen pixels.
    pub line: f32,
    /// How far outside the shape it runs, and the radius of its corners.
    pub out: f32,
    pub radius: f32,
    /// Whether `out` and `radius` are in diagram units, growing with the zoom, instead of screen pixels.
    pub grows: bool,
    /// Whether the outline of a line covers its arrowheads too.
    pub heads: bool,
}

impl Ring {
    /// The ring with every length but its line's in diagram units at `zoom`.
    pub(crate) fn at(self, zoom: f32) -> Ring {
        if self.grows {
            return self;
        }
        Ring {
            out: self.out / zoom,
            radius: self.radius / zoom,
            ..self
        }
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self {
            line: 1.25,
            out: 3.0,
            radius: 3.0,
            grows: true,
            heads: false,
        }
    }
}

/// Appends the selection outline of `element` to `over`: a rounded rectangle as far out and as round as `ring` says,
/// or for a line a thicker stroke along its routed path.
///
/// `base` is the base stroke; its width is scaled by 2.4 for lines so a thin line stays easy to see.
pub(crate) fn push_outline(
    over: &mut Vec<Prim>,
    diagram: &cardinal_core::Diagram,
    element: &cardinal_core::Element,
    base: Stroke,
    ring: Ring,
) {
    match &element.kind {
        ElementKind::Line(_) => {
            let pts = layout::drawn_route(diagram, element);
            // A whiteboard's arrow stops short of its shape, so its head is not at the end of the route.
            if ring.heads && !diagram.kind.spec().whiteboard {
                over.extend(crate::render::scene::arrowheads(element, &pts, base));
            }
            over.push(Prim::Path {
                pts,
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    width: base.width * 2.4,
                    ..base
                }),
            });
        }
        _ if layout::turn(element) != 0.0 => {
            let pts =
                layout::turned_corners(element, layout::drawn_bounds(element).inflate(ring.out))
                    .to_vec();
            over.push(Prim::Path {
                pts,
                closed: true,
                fill: None,
                stroke: Some(base),
            });
        }
        _ => {
            let rect = layout::element_rect(diagram, element).inflate(ring.out);
            over.push(Prim::Rect {
                r: rect,
                fill: None,
                stroke: Some(base),
                radius: ring.radius,
            });
        }
    }
}

/// The smallest side a drag gives a shape.
pub(crate) const LEAST_SIDE: f32 = 14.0;

/// The bounds of `element`, which was `orig`, once its resize handle `handle` is dragged from `start` to `point`:
/// never narrower than [`LEAST_SIDE`], in the proportions of `orig` when `ratio`, and with the handle across from the
/// dragged one staying where it is on the page.
pub(crate) fn resized(
    element: &Element,
    orig: Rect,
    handle: usize,
    (start, point): (Point, Point),
    ratio: bool,
) -> Rect {
    let angle = layout::turn(element);
    let center = orig.center();
    let (here, from) = (
        layout::spin(point, center, -angle),
        layout::spin(start, center, -angle),
    );
    let (mut left, mut top, mut right, mut bottom) =
        dragged_edges(orig, handle, here.x - from.x, here.y - from.y);
    if right - left < LEAST_SIDE {
        if matches!(handle, 0 | 6 | 7) {
            left = right - LEAST_SIDE
        } else {
            right = left + LEAST_SIDE
        }
    }
    if bottom - top < LEAST_SIDE {
        if matches!(handle, 0..=2) {
            top = bottom - LEAST_SIDE
        } else {
            bottom = top + LEAST_SIDE
        }
    }
    if ratio {
        (left, top, right, bottom) = keep_ratio(orig, handle, (left, top, right, bottom));
    }
    let mut bounds = Rect::new(left, top, right - left, bottom - top);
    if angle != 0.0 {
        let opposite = (handle + 4) % 8;
        let corner = |rect: Rect| handles(rect).get(opposite).copied().unwrap_or_default();
        let was = layout::spin(corner(orig), center, angle);
        let now = layout::spin(corner(bounds), bounds.center(), angle);
        bounds.x += was.x - now.x;
        bounds.y += was.y - now.y;
    }
    Rect::new(
        bounds.x.round(),
        bounds.y.round(),
        bounds.w.round(),
        bounds.h.round(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_a_few_pixels_big_shows_no_ports_or_handles() {
        let shape = Rect::new(0.0, 0.0, 100.0, 60.0);
        assert!(grips_fit(shape, 1.0));
        assert!(grips_fit(shape, 0.27));
        assert!(!grips_fit(shape, 0.26));
        assert!(!grips_fit(Rect::new(0.0, 0.0, 300.0, 10.0), 1.0));
    }
}

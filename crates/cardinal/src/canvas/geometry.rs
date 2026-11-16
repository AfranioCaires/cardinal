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

/// The eight resize handles of `r`, clockwise from the top-left corner: corners at even indices
/// 0, 2, 4, 6 and edge midpoints at odd ones. [`resize_cursor`] and the resize drag rely on this order.
pub(crate) fn handles(r: Rect) -> [Point; 8] {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    [
        Point::new(r.x, r.y),
        Point::new(cx, r.y),
        Point::new(r.right(), r.y),
        Point::new(r.right(), cy),
        Point::new(r.right(), r.bottom()),
        Point::new(cx, r.bottom()),
        Point::new(r.x, r.bottom()),
        Point::new(r.x, cy),
    ]
}

/// Index of the rotation knob among the handles [`handle_points`] gives, after the eight resize handles.
pub(crate) const KNOB: usize = 8;
/// How far above the top edge the rotation knob sits, in pixels.
const KNOB_OUT: f32 = 22.0;

/// The eight resize handles of `e` turned with it, as [`handles`] orders them, then for shapes that turn the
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
pub(super) fn keep_ratio(
    orig: Rect,
    handle: usize,
    (l, t, r, b): (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    let (ow, oh) = (orig.w.max(1.0), orig.h.max(1.0));
    let k = match handle {
        1 | 5 => (b - t) / oh,
        3 | 7 => (r - l) / ow,
        _ => ((r - l) / ow).max((b - t) / oh),
    };
    let (w, h) = (ow * k, oh * k);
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
        1 | 5 => (mx - w / 2.0, t, mx + w / 2.0, b),
        _ => (l, my - h / 2.0, r, my + h / 2.0),
    }
}

/// The edges `(left, top, right, bottom)` of box `orig` once handle `handle` is dragged by `(dx, dy)`.
pub(super) fn dragged_edges(orig: Rect, handle: usize, dx: f32, dy: f32) -> (f32, f32, f32, f32) {
    let (mut l, mut t, mut r, mut b) = (orig.x, orig.y, orig.right(), orig.bottom());
    match handle {
        0 => {
            l += dx;
            t += dy
        }
        1 => t += dy,
        2 => {
            r += dx;
            t += dy
        }
        3 => r += dx,
        4 => {
            r += dx;
            b += dy
        }
        5 => b += dy,
        6 => {
            l += dx;
            b += dy
        }
        _ => l += dx,
    }
    (l, t, r, b)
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

/// The four link ports (top, right, bottom, left) placed just outside `r`, at a fixed screen distance from it regardless of `zoom`.
pub(crate) fn ports(r: Rect, zoom: f32) -> [Point; 4] {
    let o = PORT_OUT / zoom;
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    [
        Point::new(cx, r.y - o),
        Point::new(r.right() + o, cy),
        Point::new(cx, r.bottom() + o),
        Point::new(r.x - o, cy),
    ]
}

/// Appends the selection outline of `e` to `over`: a padded rounded rectangle, or for a line a thicker stroke along its routed path.
///
/// `s` is the base stroke; its width is scaled by 2.4 for lines so a thin line stays easy to see.
pub(crate) fn push_outline(
    over: &mut Vec<Prim>,
    diagram: &cardinal_core::Diagram,
    element: &cardinal_core::Element,
    s: Stroke,
) {
    match &element.kind {
        ElementKind::Line(_) => {
            let pts = layout::drawn_route(diagram, element);
            over.push(Prim::Path {
                pts,
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    width: s.width * 2.4,
                    ..s
                }),
            });
        }
        _ if layout::turn(element) != 0.0 => {
            let pts = layout::turned_corners(element, layout::drawn_bounds(element).inflate(3.0))
                .to_vec();
            over.push(Prim::Path {
                pts,
                closed: true,
                fill: None,
                stroke: Some(s),
            });
        }
        _ => {
            let rect = layout::element_rect(diagram, element).inflate(3.0);
            over.push(Prim::Rect {
                r: rect,
                fill: None,
                stroke: Some(s),
                radius: 3.0,
            });
        }
    }
}

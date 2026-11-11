//! Pure geometry for selection handles, link ports and selection outlines, in diagram units.
//!
//! Handle and port sizes are expressed in screen pixels and divided by the zoom where they are
//! used, so they keep the same on-screen size at every zoom level.

use cardinal_core::layout::{self};
use cardinal_core::{ElementKind, Point, Rect};
use gpui::CursorStyle;

use crate::render::scene::{Prim, Stroke};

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

/// Mouse cursor for the handle at `handle`, an index into [`handles`].
pub(super) fn resize_cursor(handle: usize) -> CursorStyle {
    match handle {
        0 | 4 => CursorStyle::ResizeUpLeftDownRight,
        2 | 6 => CursorStyle::ResizeUpRightDownLeft,
        1 | 5 => CursorStyle::ResizeUpDown,
        _ => CursorStyle::ResizeLeftRight,
    }
}

/// Radius of a link port, in pixels.
pub(crate) const PORT_R: f32 = 4.5;
const PORT_OUT: f32 = 14.0;

/// True for the element kinds that can be an end of a link and therefore show ports.
pub(crate) fn connectable(k: &ElementKind) -> bool {
    matches!(
        k,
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

/// False for lines and cardinality labels, whose size comes from their endpoints.
pub(crate) fn resizable(k: &ElementKind) -> bool {
    !matches!(
        k,
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group
    )
}

/// Appends the selection outline of `e` to `over`: a padded rounded rectangle, or for a line a thicker stroke along its routed path.
///
/// `s` is the base stroke; its width is scaled by 2.4 for lines so a thin line stays easy to see.
pub(crate) fn push_outline(
    over: &mut Vec<Prim>,
    d: &cardinal_core::Diagram,
    e: &cardinal_core::Element,
    s: Stroke,
) {
    match &e.kind {
        ElementKind::Line(_) => {
            let pts = layout::drawn_route(d, e);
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
        _ => {
            let r = layout::element_rect(d, e).inflate(3.0);
            over.push(Prim::Rect {
                r,
                fill: None,
                stroke: Some(s),
                radius: 3.0,
            });
        }
    }
}

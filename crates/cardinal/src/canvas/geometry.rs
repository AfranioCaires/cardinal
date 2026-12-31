//! The selection outline drawn over the canvas, and the pointer each resize handle shows. The geometry itself is in
//! [`cardinal_editor::geometry`].

use cardinal_core::layout;
use cardinal_core::ElementKind;
use gpui::CursorStyle;

pub(crate) use cardinal_editor::geometry::*;

use crate::render::scene::{Prim, Stroke};

/// Mouse cursor for the handle at `handle`, an index into [`handle_points`], on a shape turned `degrees` clockwise.
pub(super) fn handle_cursor_style(handle: usize, degrees: f32) -> CursorStyle {
    match handle_cursor(handle, degrees) {
        HandleCursor::Turn => CursorStyle::PointingHand,
        HandleCursor::Falling => CursorStyle::ResizeUpLeftDownRight,
        HandleCursor::Rising => CursorStyle::ResizeUpRightDownLeft,
        HandleCursor::Vertical => CursorStyle::ResizeUpDown,
        HandleCursor::Horizontal => CursorStyle::ResizeLeftRight,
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

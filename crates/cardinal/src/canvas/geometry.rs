//! The pointer each resize handle shows. The geometry itself, and the selection outline, are in
//! [`cardinal_editor::geometry`].

use gpui::CursorStyle;

pub(crate) use cardinal_editor::geometry::*;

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

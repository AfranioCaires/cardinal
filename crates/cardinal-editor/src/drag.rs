use cardinal_core::{ElementId, Point, Rect};

use crate::bends::Bend;

#[derive(Clone, Debug)]
/// The mouse gesture in progress on the canvas.
/// Coordinates are in diagram units unless a field says pixels.
pub enum Drag {
    None,
    /// Dragging the background; `ox` and `oy` are the view offset when the drag began and `start` is the pointer position in window pixels.
    Pan {
        start: Point,
        ox: f32,
        oy: f32,
    },
    /// Moving the selection. `moved` is the total displacement applied so far, after snapping, and `recorded` tells whether the undo entry was already taken for this gesture.
    /// `then_pick` is what a release without moving selects: the next level into a group that was already selected.
    Move {
        start: Point,
        moved: Point,
        recorded: bool,
        then_pick: Option<ElementId>,
    },
    /// Rubber-band selection; `add` keeps the existing selection (Shift held).
    Band {
        start: Point,
        cur: Point,
        add: bool,
    },
    /// Resizing element `id` by `handle` (an index into the eight handles); `orig` is its rectangle before the drag.
    Resize {
        id: ElementId,
        handle: usize,
        orig: Rect,
        start: Point,
        recorded: bool,
    },
    /// Turning shape `id` about `center` with the knob above it; `recorded` tells whether the undo entry was already taken.
    Rotate {
        id: ElementId,
        center: Point,
        recorded: bool,
    },
    /// Drawing a connection out of `from`. `left` is set once the pointer has left the source element; `armed` is set when the button was released on the source without leaving it, so the next click picks the target.
    Link {
        from: ElementId,
        cur: Point,
        left: bool,
        armed: bool,
    },
    /// Dragging bend `bend` of line `id`; `recorded` tells whether the undo entry was already taken.
    Bend {
        id: ElementId,
        bend: Bend,
        recorded: bool,
    },
    /// Drawing a freehand stroke with the pen through `pts`.
    Pen {
        pts: Vec<Point>,
    },
    /// Dragging the eraser through `pts`; `doomed` is what it passed over, removed on release.
    Erase {
        pts: Vec<Point>,
        doomed: Vec<ElementId>,
    },
    /// Drawing a lasso through `pts` that selects what it surrounds; `add` keeps the existing selection.
    Lasso {
        pts: Vec<Point>,
        add: bool,
    },
    /// Drawing a line with the arrow or line tool from `from`, glued to `start`, to `cur`.
    Draw {
        from: Point,
        start: Option<ElementId>,
        cur: Point,
        arrow: bool,
    },
    /// Dragging comment pin `id` from `from` to `cur`; `moved` is set once the pointer has actually moved.
    Pin {
        id: u32,
        grab: Point,
        from: Point,
        cur: Point,
        moved: bool,
    },
}

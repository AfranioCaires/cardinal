use cardinal_core::Point;
use cardinal_editor::gesture;
use gpui::Context;

use crate::workspace::{Drag, Workspace};

impl Workspace {
    /// Adds `point` to the stroke being drawn, unless it is too close to the last point.
    pub(crate) fn extend_stroke(&mut self, point: Point, cx: &mut Context<Self>) {
        let zoom = self.doc().map_or(1.0, |d| d.zoom);
        let Drag::Pen { pts } = &mut self.drag else {
            return;
        };
        if gesture::extend_trail(pts, point, zoom).is_some() {
            cx.notify();
        }
    }

    /// Turns a finished pen stroke into a freehand line in the active layer. The pen stays the active tool.
    pub(crate) fn finish_stroke(&mut self, pts: Vec<Point>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if gesture::finish_stroke(doc, pts) {
            cx.notify();
        }
    }
}

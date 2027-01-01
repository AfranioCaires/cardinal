use cardinal_core::{ElementId, Point};
use cardinal_editor::gesture;
use gpui::Context;

use crate::tools::Tool;
use crate::workspace::Workspace;

impl Workspace {
    /// The shape an arrow end at `point` glues to: the topmost element under the pointer that lines can attach to.
    pub(crate) fn glue_target(&self, point: Point) -> Option<ElementId> {
        gesture::glue_target(self.doc()?, point)
    }

    /// Ends a drag of the arrow or line tool at `to`: draws the line from `from`, glued to `start` and to the shape
    /// under `to`, and selects it. The tool goes back to Select unless `keep` (Ctrl) is held.
    pub(crate) fn finish_draw(
        &mut self,
        from: Point,
        start: Option<ElementId>,
        to: Point,
        arrow: bool,
        keep: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        if !gesture::finish_draw(doc, (from, start), to, arrow) {
            return;
        }
        if !keep {
            self.tool = Tool::Select;
        }
        self.inspector.invalidate();
        cx.notify();
    }
}

use cardinal_core::layout;
use cardinal_core::{edit, DiagramKind, ElementId, Point};
use cardinal_i18n::tr;
use gpui::Context;

use crate::tools::Tool;
use crate::workspace::Workspace;

/// Pointer travel, in pixels, below which releasing the arrow or line tool draws nothing.
const MIN_DRAG_PX: f32 = 4.0;

/// Whether diagrams of kind `k` draw lines with the arrow and line tools, Excalidraw style, instead of linking
/// shapes through the ports around them.
pub(crate) fn draws_lines(k: DiagramKind) -> bool {
    matches!(k, DiagramKind::Free | DiagramKind::Excalidraw)
}

impl Workspace {
    /// The shape an arrow end at `p` glues to: the topmost element under the pointer that lines can attach to.
    pub(crate) fn glue_target(&self, p: Point) -> Option<ElementId> {
        let d = self.doc()?;
        let id = layout::hit(&d.diagram, p, 5.0 / d.zoom)?.id();
        d.diagram
            .get(id)
            .filter(|e| super::connectable(&e.kind))
            .map(|e| e.id)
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
        let zoom = self.doc().map_or(1.0, |d| d.zoom);
        if (to.x - from.x).hypot(to.y - from.y) * zoom < MIN_DRAG_PX {
            return;
        }
        let end = self.glue_target(to);
        let label = [tr!("canvas.edit.draw_line"), tr!("canvas.edit.draw_arrow")][arrow as usize];
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
        let mut made = None;
        doc.edit(label, |d| {
            made = edit::draw_line(d, (from, start), (to, end), arrow);
            if let Some(e) = made.and_then(|id| d.get_mut(id)) {
                e.layer = layer;
            }
        });
        doc.select(made.into_iter().collect());
        if !keep {
            self.tool = Tool::Select;
        }
        self.inspector.invalidate();
        cx.notify();
    }
}

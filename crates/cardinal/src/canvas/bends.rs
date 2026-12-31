use cardinal_core::{Diagram, Element, ElementId, Point};
use cardinal_editor::bends;
pub use cardinal_editor::bends::{handles, Bend};

use crate::tools::Tool;
use crate::workspace::{Drag, Workspace};

impl Workspace {
    /// The lone selected line, when the Select tool is active and it can be bent: not a routed foreign key or a UML message.
    fn bendable(&self) -> Option<(&Diagram, &Element)> {
        if self.tool != Tool::Select {
            return None;
        }
        bends::bendable(self.doc()?)
    }

    /// Bend handles to draw for the selection.
    pub(crate) fn bend_handles(&self) -> Vec<(Point, Bend)> {
        self.bendable()
            .map(|(d, e)| handles(d, e))
            .unwrap_or_default()
    }

    /// The bend handle under `point`, within 6 pixels.
    pub(crate) fn bend_at(&self, point: Point) -> Option<(ElementId, Bend)> {
        let (diagram, element) = self.bendable()?;
        bends::bend_at(diagram, element, self.doc()?.zoom, point)
    }

    /// Starts dragging bend `bend` of line `id`, or removes the bend on a double click.
    pub(crate) fn press_bend(&mut self, id: ElementId, bend: Bend, double: bool) {
        if let Bend::At(i) = bend {
            if double {
                let Some(doc) = self.doc_mut() else { return };
                bends::remove_bend(doc, id, i);
                return;
            }
        }
        self.drag = Drag::Bend {
            id,
            bend,
            recorded: false,
        };
    }

    /// Moves the dragged bend to `target`, lining it up with a neighbour within 6 pixels. The first move records the undo step and adds the point for a split.
    pub(crate) fn drag_bend(&mut self, id: ElementId, bend: Bend, recorded: bool, target: Point) {
        let Some(doc) = self.doc_mut() else { return };
        let Some(bend) = bends::drag_bend(doc, id, bend, recorded, target) else {
            return;
        };
        self.drag = Drag::Bend {
            id,
            bend,
            recorded: true,
        };
    }
}

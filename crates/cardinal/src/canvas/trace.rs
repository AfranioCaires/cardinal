use cardinal_core::layout::{self};
use cardinal_core::{ElementId, Point};
use cardinal_editor::gesture;
use gpui::Context;

use crate::render::scene::{Prim, Stroke, DASH};
use crate::render::ToScene as _;
use crate::theme::Tokens;
use crate::workspace::{Drag, Workspace};

impl Workspace {
    /// Starts erasing at `point`, catching whatever is under it.
    pub(crate) fn begin_erase(&mut self, point: Point) {
        let mut doomed = Vec::new();
        if let Some(doc) = self.doc() {
            gesture::catch_at(doc, point, &mut doomed);
        }
        self.drag = Drag::Erase {
            pts: vec![point],
            doomed,
        };
    }

    /// Extends the eraser or lasso trail to `point`. The eraser catches what lies along the way since the last point.
    pub(crate) fn extend_trace(&mut self, point: Point, cx: &mut Context<Self>) {
        // The document and the gesture are separate fields, so the trail can grow while the document is read.
        let doc = self
            .active
            .filter(|_| self.home.is_none())
            .and_then(|i| self.docs.get(i));
        let Some(doc) = doc else {
            return;
        };
        let grew = match &mut self.drag {
            Drag::Erase { pts, doomed } => gesture::extend_erase(doc, pts, doomed, point),
            Drag::Lasso { pts, .. } => gesture::extend_trail(pts, point, doc.zoom).is_some(),
            _ => false,
        };
        if grew {
            cx.notify();
        }
    }

    /// Removes what the eraser caught, as one undo step.
    pub(crate) fn finish_erase(&mut self, doomed: Vec<ElementId>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if gesture::finish_erase(doc, &doomed) {
            self.inspector.invalidate();
            cx.notify();
        }
    }

    /// Selects what the closed lasso `pts` surrounds, adding to the selection when `add` is set.
    pub(crate) fn finish_lasso(&mut self, pts: Vec<Point>, add: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if gesture::finish_lasso(doc, &pts, add) {
            self.inspector.invalidate();
        }
        cx.notify();
    }

    /// The eraser trail with what it caught washed out, or the lasso outline.
    pub(super) fn trace_prims(&self, over: &mut Vec<Prim>, tokens: &Tokens, zoom: f32) {
        match &self.drag {
            Drag::Erase { pts, doomed } => {
                let Some(doc) = self.doc() else { return };
                let mut wash = tokens.sheet;
                wash.a = 0.7;
                for element in doomed.iter().filter_map(|id| doc.diagram.get(*id)) {
                    over.push(Prim::Rect {
                        r: layout::element_rect(&doc.diagram, element).inflate(2.0),
                        fill: Some(wash.to_scene()),
                        stroke: None,
                        radius: 2.0,
                    });
                }
                let mut ink = tokens.text_muted;
                ink.a = 0.5;
                over.push(Prim::Path {
                    pts: pts.clone(),
                    closed: false,
                    fill: None,
                    stroke: Some(Stroke {
                        color: ink.to_scene(),
                        width: 5.0 / zoom,
                        dash: None,
                    }),
                });
            }
            Drag::Lasso { pts, .. } => {
                over.push(Prim::Path {
                    pts: pts.clone(),
                    closed: true,
                    fill: Some(tokens.selection_wash.to_scene()),
                    stroke: Some(Stroke {
                        color: tokens.selection.to_scene(),
                        width: 1.0 / zoom,
                        dash: Some(DASH.map(|d| d / zoom)),
                    }),
                });
            }
            _ => {}
        }
    }
}

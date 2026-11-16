use cardinal_core::{extra, Element, ElementKind, Line, Point, Rect};
use cardinal_i18n::tr;
use gpui::Context;

use crate::workspace::{Drag, Workspace};

/// Points of a stroke closer than this many pixels to the previous one are dropped while drawing.
const MIN_STEP_PX: f32 = 2.0;

impl Workspace {
    /// Adds `point` to the stroke being drawn, unless it is too close to the last point.
    pub(crate) fn extend_stroke(&mut self, point: Point, cx: &mut Context<Self>) {
        let zoom = self.doc().map_or(1.0, |d| d.zoom);
        let Drag::Pen { pts } = &mut self.drag else {
            return;
        };
        let far = pts
            .last()
            .is_none_or(|q| (point.x - q.x).hypot(point.y - q.y) * zoom >= MIN_STEP_PX);
        if far {
            pts.push(point);
            cx.notify();
        }
    }

    /// Turns a finished pen stroke into a freehand line in the active layer. The pen stays the active tool.
    pub(crate) fn finish_stroke(&mut self, pts: Vec<Point>, cx: &mut Context<Self>) {
        if pts.len() < 2 {
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
        doc.edit(tr!("canvas.edit.draw"), |diagram| {
            let id = diagram.next_id();
            let bounds = pts
                .iter()
                .skip(1)
                .fold(Rect::from_points(pts[0], pts[0]), |r, p| {
                    r.union(&Rect::from_points(*p, *p))
                });
            let line = Line {
                points: pts,
                smart: false,
                width: 1.5,
                ..Line::default()
            };
            let mut element = Element::new(id, ElementKind::Line(line), bounds, "");
            element.extra.insert(extra::FREEHAND.into(), "1".into());
            element.layer = layer;
            diagram.elements.push(element);
        });
        cx.notify();
    }
}

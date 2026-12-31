use cardinal_core::layout::{self};
use cardinal_core::{edit, Diagram, ElementId, ElementKind, Point};
use cardinal_i18n::tr;
use gpui::Context;

use crate::render::scene::{Prim, Stroke, DASH};
use crate::render::ToScene as _;
use crate::theme::Tokens;
use crate::workspace::{Drag, Workspace};

/// Points of an eraser or lasso trail closer than this many pixels to the previous one are dropped.
const MIN_STEP_PX: f32 = 2.0;
/// How close to the eraser trail an element is caught, in pixels.
const ERASE_REACH_PX: f32 = 6.0;

impl Workspace {
    /// Starts erasing at `point`, catching whatever is under it.
    pub(crate) fn begin_erase(&mut self, point: Point) {
        self.drag = Drag::Erase {
            pts: vec![point],
            doomed: Vec::new(),
        };
        self.catch_at(point);
    }

    /// Extends the eraser or lasso trail to `point`. The eraser catches what lies along the way since the last point.
    pub(crate) fn extend_trace(&mut self, point: Point, cx: &mut Context<Self>) {
        let zoom = self.doc().map_or(1.0, |d| d.zoom);
        let (Drag::Erase { pts, .. } | Drag::Lasso { pts, .. }) = &mut self.drag else {
            return;
        };
        let Some(&last) = pts.last() else { return };
        let step = (point.x - last.x).hypot(point.y - last.y) * zoom;
        if step < MIN_STEP_PX {
            return;
        }
        pts.push(point);
        if matches!(self.drag, Drag::Erase { .. }) {
            let samples = (step / ERASE_REACH_PX).ceil().max(1.0) as usize;
            for i in 1..=samples {
                let progress = i as f32 / samples as f32;
                self.catch_at(Point::new(
                    last.x + (point.x - last.x) * progress,
                    last.y + (point.y - last.y) * progress,
                ));
            }
        }
        cx.notify();
    }

    /// Adds the element under `point` to what the eraser will remove: the whole group when it belongs to one.
    fn catch_at(&mut self, point: Point) {
        let Some(doc) = self.doc() else { return };
        let diagram = &doc.diagram;
        let hit = layout::hit(diagram, point, ERASE_REACH_PX / doc.zoom)
            .map(|h| diagram.pick_target(h.id(), &[]));
        if let (Some(id), Drag::Erase { doomed, .. }) = (hit, &mut self.drag) {
            if !doomed.contains(&id) {
                doomed.push(id);
            }
        }
    }

    /// Removes what the eraser caught, as one undo step.
    pub(crate) fn finish_erase(&mut self, doomed: Vec<ElementId>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if doomed.is_empty() {
            return;
        }
        doc.edit(tr!("canvas.edit.erase"), |diagram| {
            edit::delete(diagram, &doomed);
            cardinal_layout::keep_arranged(diagram);
        });
        doc.selection.retain(|id| !doomed.contains(id));
        self.inspector.invalidate();
        cx.notify();
    }

    /// Selects what the closed lasso `pts` surrounds, adding to the selection when `add` is set.
    pub(crate) fn finish_lasso(&mut self, pts: Vec<Point>, add: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if pts.len() < 3 {
            if !add {
                doc.select(Vec::new());
            }
            cx.notify();
            return;
        }
        let mut ids: Vec<ElementId> = Vec::new();
        for id in surrounded(&doc.diagram, &pts) {
            let top = doc.diagram.pick_target(id, &[]);
            if !ids.contains(&top) {
                ids.push(top);
            }
        }
        if add {
            ids.retain(|id| !doc.selection.contains(id));
            doc.selection.extend(ids);
        } else {
            doc.select(ids);
        }
        self.inspector.invalidate();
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

/// The pickable elements of `diagram` inside the polygon `pts`: shapes whose middle it surrounds, lines whose whole
/// route it does. Cardinality labels follow their line and groups their members.
fn surrounded(diagram: &Diagram, pts: &[Point]) -> Vec<ElementId> {
    cardinal_core::route::with_routes(diagram, || {
        diagram
            .elements
            .iter()
            .filter(|e| diagram.selectable(e))
            .filter(|e| match &e.kind {
                ElementKind::Line(_) => {
                    let route = layout::drawn_route(diagram, e);
                    !route.is_empty() && route.iter().all(|p| inside(pts, *p))
                }
                _ => inside(pts, layout::element_rect(diagram, e).center()),
            })
            .map(|e| e.id)
            .collect()
    })
}

/// Whether `point` is inside the polygon `poly`, by even-odd ray casting.
fn inside(poly: &[Point], point: Point) -> bool {
    let mut on = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (from, to) = (poly[i], poly[j]);
        if (from.y > point.y) != (to.y > point.y)
            && point.x < (to.x - from.x) * (point.y - from.y) / (to.y - from.y) + from.x
        {
            on = !on;
        }
        j = i;
    }
    on
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{DiagramKind, Rect};

    #[test]
    fn the_lasso_takes_what_it_surrounds() {
        let mut diagram = Diagram::new(DiagramKind::Excalidraw, "t");
        let shape = || ElementKind::Shape {
            shape: "sketch_rectangle".into(),
        };
        let element_id = diagram.add(shape(), Rect::new(10.0, 10.0, 20.0, 20.0), "");
        diagram.add(shape(), Rect::new(200.0, 10.0, 20.0, 20.0), "");
        let loop_ = [
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
            Point::new(0.0, 100.0),
        ];
        assert_eq!(surrounded(&diagram, &loop_), vec![element_id]);
    }
}

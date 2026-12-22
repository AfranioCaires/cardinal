//! Mouse-move and mouse-up handling: advances and finishes the gesture started in `down`.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::layout::{self, guides};
use cardinal_core::{Point, Rect};
use gpui::{Context, MouseMoveEvent, MouseUpEvent, Window};

use crate::tools::Tool;
use crate::workspace::{Drag, Tone, Workspace};

impl Workspace {
    /// Remembers where the pointer is and runs the hover tests just before the next frame is drawn, so a mouse that
    /// reports a thousand moves a second costs one set of tests per frame, which shows on that same frame.
    fn queue_hover(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let waiting = self.hover_pending.replace(position).is_some();
        if waiting {
            return;
        }
        let this = cx.weak_entity();
        window.on_next_frame(move |_, cx| {
            if let Some(workspace) = this.upgrade() {
                workspace.update(cx, |workspace, cx| workspace.settle_hover(cx));
            }
        });
    }

    /// Runs the hover tests for the pointer position that [`Self::queue_hover`] holds, if any. A press calls it first,
    /// so it acts on what the pointer is over.
    pub(crate) fn settle_hover(&mut self, cx: &mut Context<Self>) {
        let Some(position) = self.hover_pending.take() else {
            return;
        };
        if self.docs.is_empty() || !matches!(self.drag, Drag::None) {
            return;
        }
        #[cfg(feature = "perf")]
        let began = std::time::Instant::now();
        let point = self.to_diagram(position);
        self.update_hover(point, cx);
        #[cfg(feature = "perf")]
        {
            self.hover_spent += began.elapsed();
        }
    }

    /// Runs the hit tests behind hover feedback at `point` and redraws when any of them changed.
    fn update_hover(&mut self, point: Point, cx: &mut Context<Self>) {
        let hovered = self.doc().and_then(|d| {
            d.hit_index()
                .hit(&d.diagram, point, crate::canvas::HIT_PX / d.zoom)
        });
        let handle = self.handle_at(point).map(|(_, i, _)| i);
        let ports = self.port_owner_near(point);
        let changed =
            hovered != self.hover || handle != self.hover_handle || ports != self.port_owner;
        self.hover = hovered;
        self.hover_handle = handle;
        self.port_owner = ports;
        let on = self.port_at(point).is_some();
        let link = self.link_badge_at(point).is_some();
        if changed || on != self.over_port || link != self.over_link {
            self.over_port = on;
            self.over_link = link;
            cx.notify();
        }
    }

    /// Updates hover feedback when idle, or advances the active drag.
    ///
    /// A move snaps the selection to other shapes and shows guides unless snapping is bypassed (Alt toggles the
    /// `snap_off` setting for the duration of the drag). A resize keeps shapes at least 14 units wide and high and rounds to whole units. A link drag records whether the pointer has left its source
    /// shape, which separates a drag from a click that arms the link.
    ///
    /// It runs under [`crate::canvas::deferring`], so a diagram whose routing changed is routed off the UI thread.
    pub fn mouse_move(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        crate::canvas::deferring(|| self.mouse_move_now(ev, window, cx));
        self.route_in_background(cx);
    }

    fn mouse_move_now(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.docs.is_empty() {
            return;
        }
        let point = self.to_diagram(ev.position);
        match self.drag.clone() {
            Drag::Pen { .. } => self.extend_stroke(point, cx),
            Drag::Erase { .. } | Drag::Lasso { .. } => self.extend_trace(point, cx),
            Drag::Draw {
                from, start, arrow, ..
            } => {
                self.drag = Drag::Draw {
                    from,
                    start,
                    cur: point,
                    arrow,
                };
                self.hover = self
                    .doc()
                    .and_then(|d| layout::hit(&d.diagram, point, crate::canvas::HIT_PX / d.zoom));
                cx.notify();
            }
            Drag::None => {
                if self.tool == Tool::Hand || self.space_down {
                    crate::cursor::open_hand();
                }
                self.queue_hover(ev.position, window, cx);
            }
            Drag::Pan { start, ox, oy } => {
                crate::cursor::closed_hand();
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                doc.ox = ox + f32::from(ev.position.x - start.x);
                doc.oy = oy + f32::from(ev.position.y - start.y);
                cx.notify();
            }
            Drag::Move {
                start,
                moved,
                recorded,
                then_pick,
            } => {
                let raw = Point::new(point.x - start.x, point.y - start.y);
                let free = ev.modifiers.alt != self.settings.snap_off;
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let ids = doc.selection.clone();
                let mut travelling = ids.clone();
                travelling.extend(doc.diagram.held_by(&ids));
                let snap = guides::selection_bounds(&doc.diagram, &ids)
                    .filter(|_| !free)
                    .map(|now| {
                        let at = now.translate(raw.x - moved.x, raw.y - moved.y);
                        let others = guides::other_bounds(&doc.diagram, &travelling);
                        let straight = guides::linked_bounds(&doc.diagram, &travelling);
                        guides::snap_straight(at, &others, &straight, 6.0 / doc.zoom)
                    })
                    .unwrap_or_default();
                let total = Point::new(raw.x + snap.dx, raw.y + snap.dy);
                let (dx, dy) = (total.x - moved.x, total.y - moved.y);
                let shown = snap.guides;
                if dx.abs() + dy.abs() < 0.01 {
                    if shown != self.guides {
                        self.guides = shown;
                        cx.notify();
                    }
                    return;
                }
                self.guides = shown;
                if !recorded {
                    self.begin_travel();
                }
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let from = doc.rev;
                if !recorded {
                    doc.record(if ids.len() == 1 {
                        tr!("canvas.edit.move_element")
                    } else {
                        tr!("canvas.edit.move_elements")
                    });
                }
                layout::move_elements(&mut doc.diagram, &ids, dx, dy);
                doc.touch();
                self.travel_stepped(from);
                self.drag = Drag::Move {
                    start,
                    moved: total,
                    recorded: true,
                    then_pick,
                };
                cx.notify();
            }
            Drag::Band { start, add, .. } => {
                self.drag = Drag::Band {
                    start,
                    cur: point,
                    add,
                };
                cx.notify();
            }
            Drag::Resize {
                id,
                handle,
                orig,
                start,
                recorded,
            } => {
                if self.crop_target() == Some(id) {
                    if !recorded {
                        if let Some(doc) = self.doc_mut() {
                            doc.record(tr!("canvas.edit.crop"));
                        }
                    }
                    self.drag_crop(id, handle, orig, start, point);
                    self.drag = Drag::Resize {
                        id,
                        handle,
                        orig,
                        start,
                        recorded: true,
                    };
                    cx.notify();
                    return;
                }
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                if !recorded {
                    doc.record(tr!("canvas.edit.resize"));
                }
                let angle = doc.diagram.get(id).map_or(0.0, layout::turn);
                let c0 = orig.center();
                let (here, from) = (
                    layout::spin(point, c0, -angle),
                    layout::spin(start, c0, -angle),
                );
                let (dx, dy) = (here.x - from.x, here.y - from.y);
                let (mut left, mut top, mut right, mut bottom) =
                    super::super::geometry::dragged_edges(orig, handle, dx, dy);
                let min = 14.0;
                if right - left < min {
                    if matches!(handle, 0 | 6 | 7) {
                        left = right - min
                    } else {
                        right = left + min
                    }
                }
                if bottom - top < min {
                    if matches!(handle, 0..=2) {
                        top = bottom - min
                    } else {
                        bottom = top + min
                    }
                }
                let picture = doc.diagram.get(id).is_some_and(|e| e.picture.is_some());
                if picture && !ev.modifiers.shift {
                    (left, top, right, bottom) = super::super::geometry::keep_ratio(
                        orig,
                        handle,
                        (left, top, right, bottom),
                    );
                }
                let mut nb = Rect::new(left, top, right - left, bottom - top);
                if angle != 0.0 {
                    // The handle across from the dragged one stays where it is on the page.
                    let opposite = (handle + 4) % 8;
                    let was =
                        layout::spin(super::super::geometry::handles(orig)[opposite], c0, angle);
                    let now = layout::spin(
                        super::super::geometry::handles(nb)[opposite],
                        nb.center(),
                        angle,
                    );
                    nb = Rect::new(nb.x + was.x - now.x, nb.y + was.y - now.y, nb.w, nb.h);
                }
                let nb = Rect::new(nb.x.round(), nb.y.round(), nb.w.round(), nb.h.round());
                if let Some(element) = doc.diagram.get_mut(id) {
                    element.bounds = nb;
                }
                doc.touch();
                self.drag = Drag::Resize {
                    id,
                    handle,
                    orig,
                    start,
                    recorded: true,
                };
                cx.notify();
            }
            Drag::Rotate {
                id,
                center,
                recorded,
            } => {
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                if !recorded {
                    doc.record(tr!("canvas.edit.rotate"));
                }
                let raw = (point.y - center.y).atan2(point.x - center.x).to_degrees() + 90.0;
                let step = [1.0, 15.0][ev.modifiers.shift as usize];
                let degrees = ((raw / step).round() * step).rem_euclid(360.0);
                if let Some(element) = doc.diagram.get_mut(id) {
                    element.rotation = degrees;
                }
                doc.touch();
                self.drag = Drag::Rotate {
                    id,
                    center,
                    recorded: true,
                };
                cx.notify();
            }
            Drag::Pin { .. } => self.drag_pin(point, cx),
            Drag::Bend { id, bend, recorded } => {
                self.drag_bend(id, bend, recorded, point);
                cx.notify();
            }
            Drag::Link {
                from, left, armed, ..
            } => {
                let outside = self
                    .doc()
                    .and_then(|d| d.diagram.get(from))
                    .is_some_and(|e| !layout::drawn_bounds(e).contains(point));
                self.drag = Drag::Link {
                    from,
                    cur: point,
                    left: left || outside,
                    armed,
                };
                self.hover = self
                    .doc()
                    .and_then(|d| layout::hit(&d.diagram, point, crate::canvas::HIT_PX / d.zoom));
                cx.notify();
            }
        }
    }

    /// Ends a move that already changed the diagram: the selection joins the containers it was dropped on and stays
    /// where it was put. Part of the move's undo step.
    pub(crate) fn finish_move(&mut self) {
        let Some(doc) = self.doc_mut() else {
            return;
        };
        let ids = doc.selection.clone();
        doc.diagram.adopt(&ids);
        // A node dragged by hand stays where it was dropped instead of snapping back into the layout.
        cardinal_layout::placed_by_hand(&mut doc.diagram);
        doc.touch();
    }

    /// Ends the active drag.
    ///
    /// A rubber band selects what it covers (adding with Shift or Ctrl) unless it is smaller than 2 units, which counts as a plain click. A link released
    /// on its source shape without having left it becomes armed: the next click picks the target. Otherwise the link is finished on whatever is under the pointer.
    ///
    /// It runs under [`crate::canvas::deferring`], so a diagram whose routing changed is routed off the UI thread.
    pub fn mouse_up(&mut self, ev: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        crate::canvas::deferring(|| self.mouse_up_now(ev, window, cx));
        self.route_in_background(cx);
    }

    fn mouse_up_now(&mut self, ev: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        self.guides.clear();
        if matches!(drag, Drag::Pan { .. }) {
            // GPUI only restores its cursor on the next move and Windows may ask before GPUI has redrawn: set it now and again after the next frame.
            let restore = if self.tool == Tool::Hand || self.space_down {
                crate::cursor::open_hand
            } else {
                crate::cursor::arrow
            };
            restore();
            window.on_next_frame(move |_, _| restore());
        }
        let point = self.to_diagram(ev.position);
        match drag {
            Drag::Pin { id, cur, moved, .. } => self.drop_pin(id, cur, moved, window, cx),
            Drag::Pen { mut pts } => {
                pts.push(point);
                self.finish_stroke(pts, cx);
            }
            Drag::Erase { doomed, .. } => self.finish_erase(doomed, cx),
            Drag::Lasso { pts, add } => self.finish_lasso(pts, add, cx),
            Drag::Draw {
                from, start, arrow, ..
            } => self.finish_draw(from, start, point, arrow, ev.modifiers.control, cx),
            Drag::Band { start, cur, add } => {
                let rect = Rect::from_points(start, cur);
                if rect.w > 2.0 || rect.h > 2.0 {
                    let Some(doc) = self.doc_mut() else {
                        return;
                    };
                    let mut ids: Vec<ElementId> = Vec::new();
                    for id in layout::in_rect(&doc.diagram, rect) {
                        let top = doc.diagram.pick_target(id, &[]);
                        if !ids.contains(&top) {
                            ids.push(top);
                        }
                    }
                    if add {
                        for id in ids {
                            if !doc.selection.contains(&id) {
                                doc.selection.push(id);
                            }
                        }
                    } else {
                        doc.select(ids);
                    }
                    self.inspector.invalidate();
                }
            }
            Drag::Move { recorded: true, .. } => self.finish_move(),
            Drag::Move {
                then_pick: Some(id),
                ..
            } => {
                if let Some(doc) = self.doc_mut() {
                    doc.select(vec![id]);
                }
                self.inspector.invalidate();
            }
            Drag::Link {
                from, left, armed, ..
            } => {
                let shape = self
                    .doc()
                    .and_then(|d| d.diagram.get(from))
                    .map(layout::drawn_bounds);
                // Released on the port it started from: a click, which adds a linked copy on that side.
                let click = !armed && !ev.modifiers.shift && self.port_at(point) == Some(from);
                if let Some(rect) = shape.filter(|_| click) {
                    self.port_click(
                        from,
                        crate::canvas::sprout::port_side(rect, point),
                        window,
                        cx,
                    );
                    cx.notify();
                    return;
                }
                let target = self
                    .doc()
                    .and_then(|d| layout::hit(&d.diagram, point, crate::canvas::HIT_PX / d.zoom))
                    .map(|h| h.id());
                if target == Some(from) && !left && !armed {
                    self.drag = Drag::Link {
                        from,
                        cur: point,
                        left: false,
                        armed: true,
                    };
                    self.say(
                        crate::workspace::said!(tr!("canvas.link_pick_target")),
                        Tone::Info,
                    );
                    cx.notify();
                    return;
                }
                self.finish_link(from, point, left, ev.modifiers.control);
            }
            _ => {}
        }
        cx.notify();
    }
}

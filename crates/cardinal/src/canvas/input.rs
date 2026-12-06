//! Pointer and keyboard input for the canvas, implemented as methods on [`Workspace`].
//!
//! The interaction is a small state machine stored in `Workspace::drag` ([`crate::workspace::Drag`]).
//! `down` starts a gesture from a mouse press according to the active tool, `motion` advances it on
//! move and finishes it on release, and this module holds scrolling, keyboard shortcuts and the hit
//! tests they share. Hit tolerances are given in pixels and divided by the zoom, so they feel the
//! same at any scale. Every mutation of the diagram goes through the document so that it lands in the undo history; during a move or resize only the first motion records a step (`recorded`).

use super::*;
use cardinal_i18n::tr;

use cardinal_core::layout::{self};
use cardinal_core::{edit, ElementId, ElementKind, Point, Rect};
use gpui::{px, Context, KeyDownEvent, Pixels, ScrollEvent, Window};

use crate::render::paint::View;
use crate::tools::Tool;
use crate::workspace::{Tone, Workspace};

mod down;
mod motion;

/// Unit vector for an arrow key name (`left`, `right`, `up`; anything else is down), in screen axes where y grows downward.
pub(crate) fn arrow(text: &str) -> (f32, f32) {
    match text {
        "left" => (-1.0, 0.0),
        "right" => (1.0, 0.0),
        "up" => (0.0, -1.0),
        _ => (0.0, 1.0),
    }
}

impl Workspace {
    /// The viewport mapping of the active document in window coordinates, or `None` when no document is open.
    pub(crate) fn view(&self) -> Option<View> {
        let bounds = self.canvas_bounds.get();
        let doc = self.doc()?;
        Some(View {
            ox: f32::from(bounds.origin.x) + doc.ox,
            oy: f32::from(bounds.origin.y) + doc.oy,
            zoom: doc.zoom,
        })
    }

    /// Converts a window position to diagram coordinates; the origin when there is no document.
    pub(crate) fn to_diagram(&self, point: gpui::Point<Pixels>) -> Point {
        self.view().map(|v| v.to_diagram(point)).unwrap_or_default()
    }

    /// The resize handle under `point`, as (element, handle index, original bounds), or `None`.
    ///
    /// Only a lone selected, resizable element shows handles, and only while the Select tool is active. The grab area is
    /// the handle size or 4 pixels, whichever is larger.
    pub(crate) fn handle_at(&self, point: Point) -> Option<(ElementId, usize, Rect)> {
        let doc = self.doc()?;
        if doc.selection.len() != 1 || self.tool != Tool::Select {
            return None;
        }
        let element = doc.diagram.get(doc.selection[0])?;
        if !element.kind.is_box() {
            return None;
        }
        let tol = (HANDLE / doc.zoom).max(4.0);
        handle_points(element, doc.zoom)
            .iter()
            .position(|h| (h.x - point.x).abs() <= tol && (h.y - point.y).abs() <= tol)
            .map(|i| (element.id, i, element.bounds))
    }

    /// Handles the wheel and trackpad.
    ///
    /// With Ctrl the wheel zooms around the pointer by up to 2x per event. Otherwise it pans; Shift turns a purely vertical scroll into a horizontal one.
    pub fn scroll(&mut self, ev: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.docs.is_empty() {
            return;
        }
        let delta = ev.delta.pixel_delta(px(20.0));
        if ev.modifiers.control {
            let factor = (1.0 + f32::from(delta.y) / 400.0).clamp(0.5, 2.0);
            self.zoom_by(factor, Some(ev.position), cx);
            return;
        }
        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
        let (dx, dy) = if ev.modifiers.shift && dx.abs() < 0.01 {
            (dy, 0.0)
        } else {
            (dx, dy)
        };
        let notched = matches!(ev.delta, gpui::ScrollDelta::Lines(_));
        if notched && !self.settings.accessibility.reduces_motion() {
            self.glide.0 += dx;
            self.glide.1 += dy;
            self.start_glide(cx);
            return;
        }
        let Some(doc) = self.doc_mut() else {
            return;
        };
        doc.ox += dx;
        doc.oy += dy;
        cx.notify();
    }

    /// Glides the canvas through the pan the wheel asked for, a share of what is left each frame, so a wheel notch
    /// scrolls smoothly instead of jumping.
    fn start_glide(&mut self, cx: &mut Context<Self>) {
        if self.glide.2 {
            return;
        }
        self.glide.2 = true;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(16))
                .await;
            let Some(entity) = this.upgrade() else {
                return;
            };
            let gliding = entity.update(cx, |this, cx| this.glide_step(cx));
            if !gliding {
                return;
            }
        })
        .detach();
    }

    /// Moves the canvas one frame of the glide; returns whether there is more to go.
    fn glide_step(&mut self, cx: &mut Context<Self>) -> bool {
        /// The share of the remaining pan covered each frame: about 100 ms to settle at 60 frames a second.
        const SHARE: f32 = 0.35;
        let (left_x, left_y, _) = self.glide;
        let done = left_x.abs() < 0.5 && left_y.abs() < 0.5;
        let (step_x, step_y) = if done {
            (left_x, left_y)
        } else {
            (left_x * SHARE, left_y * SHARE)
        };
        self.glide = (left_x - step_x, left_y - step_y, !done);
        if let Some(doc) = self.doc_mut() {
            doc.ox += step_x;
            doc.oy += step_y;
        }
        cx.notify();
        !done
    }

    /// Canvas keyboard shortcuts, active only while the canvas has focus.
    ///
    /// Arrow keys nudge the selection by 3 units (10 with Shift, 1 with Ctrl) and Space holds the temporary pan mode. A plain letter selects the tool whose shortcut it is;
    /// for the attribute tools, if an entity, relationship or attribute is selected the key instead jumps
    /// to a new attribute field in the inspector.
    pub fn key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.canvas_focus.is_focused(window) {
            return;
        }
        let keystroke = &ev.keystroke;
        let modifiers = keystroke.modifiers;
        if keystroke.key == "space" {
            self.space_down = true;
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.platform {
            if modifiers.control
                && matches!(keystroke.key.as_str(), "left" | "right" | "up" | "down")
            {
                let (dx, dy) = arrow(&keystroke.key);
                self.nudge(dx, dy, cx);
                cx.stop_propagation();
            }
            return;
        }
        if matches!(keystroke.key.as_str(), "left" | "right" | "up" | "down") {
            let (dx, dy) = arrow(&keystroke.key);
            let step = if modifiers.shift { 10.0 } else { 3.0 };
            self.nudge(dx * step, dy * step, cx);
            cx.stop_propagation();
            return;
        }
        if modifiers.shift {
            return;
        }
        let Some(kind) = self.doc().map(|d| d.diagram.kind) else {
            return;
        };
        if keystroke.key == "/" || keystroke.key_char.as_deref() == Some("/") {
            self.open_insert_menu(window, cx);
            cx.stop_propagation();
            return;
        }
        if let Some(tool) = Tool::from_key(kind, &keystroke.key) {
            let attr = matches!(tool, Tool::Attribute | Tool::Identifier);
            if attr && self.attribute_owner_selected() {
                self.inspector
                    .focus_new_attr(tool == Tool::Identifier, window, cx);
                cx.stop_propagation();
                cx.notify();
                return;
            }
            self.set_tool(tool, cx);
            cx.stop_propagation();
        }
    }

    fn finish_link(&mut self, from: ElementId, point: Point, deliberate: bool, ctrl: bool) {
        let Some(current) = self.doc() else {
            return;
        };
        let target = layout::hit(
            &current.diagram,
            point,
            crate::canvas::HIT_PX / current.zoom,
        )
        .map(|h| h.id());
        let Some(to) = target else {
            self.say(tr!("canvas.link_drop_on_shape"), Tone::Info);
            return;
        };
        if to == from && !deliberate {
            return;
        }
        let line_like = self
            .doc()
            .and_then(|d| d.diagram.get(to))
            .is_some_and(|e| e.kind.is_connector());
        if line_like {
            self.say(tr!("canvas.links_between_shapes"), Tone::Info);
            return;
        }
        let Some(doc) = self.doc_mut() else {
            return;
        };
        let mut probe = doc.diagram.clone();
        let res = edit::connect(&mut probe, from, to);
        // A message lands at the height it was dropped at.
        if let (Ok(made), cardinal_core::DiagramKind::Sequence) = (&res, probe.kind) {
            if let Some(element) = made.first().and_then(|id| probe.get_mut(*id)) {
                cardinal_core::uml::set_message_height(element, point.y);
            }
        }
        if res.is_ok() {
            cardinal_layout::keep_arranged(&mut probe);
        }
        match res {
            Ok(made) => {
                doc.commit(tr!("canvas.edit.link"), probe);
                let first = made
                    .iter()
                    .copied()
                    .find(|id| {
                        doc.diagram
                            .get(*id)
                            .is_some_and(|e| matches!(e.kind, ElementKind::Relationship))
                    })
                    .or(made.first().copied());
                doc.select(first.into_iter().collect());
                self.inspector.invalidate();
                if !ctrl && self.tool == Tool::Link {
                    self.tool = Tool::Select;
                }
                self.clear_hint();
                if to == from {
                    self.say(tr!("canvas.self_relationship"), Tone::Ok);
                }
            }
            Err(msg) => self.say(msg, Tone::Error),
        }
    }

    /// The connectable, unlocked top-level element whose neighborhood (22 pixels around it) contains `point`, topmost first. This decides whose link ports appear. Only in Select mode.
    pub(crate) fn port_owner_near(&self, point: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        if self.tool != Tool::Select || doc.diagram.kind.spec().free_lines {
            return None;
        }
        let reach = 22.0 / doc.zoom;
        doc.diagram
            .elements
            .iter()
            .rev()
            .filter(|e| {
                crate::canvas::connectable(&e.kind) && e.parent.is_none() && doc.diagram.pickable(e)
            })
            .find(|e| layout::drawn_bounds(e).inflate(reach).contains(point))
            .map(|e| e.id)
    }

    /// The element whose link port lies under `point`, if the ports are currently shown and `point` is within a port plus 2 pixels.
    pub(crate) fn port_at(&self, point: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        let id = self.port_owner.or_else(|| self.port_owner_near(point))?;
        let element = doc.diagram.get(id)?;
        let tol = (crate::canvas::PORT_R + 2.0) / doc.zoom;
        crate::canvas::ports(layout::drawn_bounds(element), doc.zoom)
            .iter()
            .map(|&q| layout::to_world(element, q))
            .any(|q| (q.x - point.x).abs() <= tol && (q.y - point.y).abs() <= tol)
            .then_some(id)
    }

    fn attribute_owner_selected(&self) -> bool {
        let Some(doc) = self.doc() else { return false };
        let [id] = doc.selection[..] else {
            return false;
        };
        doc.diagram
            .get(id)
            .is_some_and(|e| e.kind.takes_attributes())
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::Cmd;
    use crate::io::MotionPreference;
    use crate::shell::modal::tests::{settle, window};
    use cardinal_core::DiagramKind;
    use gpui::{point, px, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase};

    #[gpui::test]
    fn a_wheel_notch_glides_the_canvas_to_the_full_distance(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.settings.accessibility.motion = MotionPreference::Full;
                this.run_cmd(Cmd::New(DiagramKind::Flowchart), window, cx);
            })
        });
        settle(cx);
        let oy = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, _| this.doc().map_or(0.0, |doc| doc.oy))
        };
        let before = oy(cx);
        let notch = ScrollEvent {
            position: point(px(400.0), px(300.0)),
            delta: ScrollDelta::Lines(point(0.0, -3.0)),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        };
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.scroll(&notch, window, cx)));
        assert_eq!(oy(cx), before, "nothing jumps at once");
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        settle(cx);
        let moved = before - oy(cx);
        assert!(moved > 0.0 && moved < 60.0, "{moved}");
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(1000));
        settle(cx);
        assert!((before - oy(cx) - 60.0).abs() < 0.01);
    }
}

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
pub(crate) fn arrow(k: &str) -> (f32, f32) {
    match k {
        "left" => (-1.0, 0.0),
        "right" => (1.0, 0.0),
        "up" => (0.0, -1.0),
        _ => (0.0, 1.0),
    }
}

impl Workspace {
    /// The viewport mapping of the active document in window coordinates, or `None` when no document is open.
    pub(crate) fn view(&self) -> Option<View> {
        let b = self.canvas_bounds.get();
        let d = self.doc()?;
        Some(View {
            ox: f32::from(b.origin.x) + d.ox,
            oy: f32::from(b.origin.y) + d.oy,
            zoom: d.zoom,
        })
    }

    /// Converts a window position to diagram coordinates; the origin when there is no document.
    pub(crate) fn to_diagram(&self, p: gpui::Point<Pixels>) -> Point {
        self.view().map(|v| v.to_diagram(p)).unwrap_or_default()
    }

    /// The resize handle under `p`, as (element, handle index, original bounds), or `None`.
    ///
    /// Only a lone selected, resizable element shows handles, and only while the Select tool is active. The grab area is
    /// the handle size or 4 pixels, whichever is larger.
    pub(crate) fn handle_at(&self, p: Point) -> Option<(ElementId, usize, Rect)> {
        let d = self.doc()?;
        if d.selection.len() != 1 || self.tool != Tool::Select {
            return None;
        }
        let e = d.diagram.get(d.selection[0])?;
        if !resizable(&e.kind) {
            return None;
        }
        let r = layout::drawn_bounds(e);
        let tol = (HANDLE / d.zoom).max(4.0);
        handles(r)
            .iter()
            .position(|h| (h.x - p.x).abs() <= tol && (h.y - p.y).abs() <= tol)
            .map(|i| (e.id, i, e.bounds))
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
            let f = (1.0 + f32::from(delta.y) / 400.0).clamp(0.5, 2.0);
            self.zoom_by(f, Some(ev.position), cx);
            return;
        }
        let doc = self.doc_mut().unwrap();
        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
        if ev.modifiers.shift && dx.abs() < 0.01 {
            doc.ox += dy;
        } else {
            doc.ox += dx;
            doc.oy += dy;
        }
        cx.notify();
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
        let k = &ev.keystroke;
        let m = k.modifiers;
        if k.key == "space" {
            self.space_down = true;
            return;
        }
        if m.control || m.alt || m.platform {
            if m.control && matches!(k.key.as_str(), "left" | "right" | "up" | "down") {
                let (dx, dy) = arrow(&k.key);
                self.nudge(dx, dy, cx);
                cx.stop_propagation();
            }
            return;
        }
        if matches!(k.key.as_str(), "left" | "right" | "up" | "down") {
            let (dx, dy) = arrow(&k.key);
            let s = if m.shift { 10.0 } else { 3.0 };
            self.nudge(dx * s, dy * s, cx);
            cx.stop_propagation();
            return;
        }
        if m.shift {
            return;
        }
        let Some(kind) = self.doc().map(|d| d.diagram.kind) else {
            return;
        };
        if let Some(tool) = Tool::from_key(kind, &k.key) {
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

    fn finish_link(&mut self, from: ElementId, p: Point, deliberate: bool, ctrl: bool) {
        let zoom = self.doc().map(|d| d.zoom).unwrap_or(1.0);
        let target = layout::hit(&self.doc().unwrap().diagram, p, 5.0 / zoom).map(|h| h.id());
        let Some(to) = target else {
            self.say(tr!("canvas.link_drop_on_shape"), Tone::Info);
            return;
        };
        if to == from && !deliberate {
            return;
        }
        let line_like =
            self.doc().unwrap().diagram.get(to).is_some_and(|e| {
                matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
            });
        if line_like {
            self.say(tr!("canvas.links_between_shapes"), Tone::Info);
            return;
        }
        let doc = self.doc_mut().unwrap();
        let mut probe = doc.diagram.clone();
        let res = match doc.diagram.kind {
            cardinal_core::DiagramKind::Logical => edit::connect_tables(&mut probe, from, to),
            cardinal_core::DiagramKind::Document => {
                edit::connect_collections(&mut probe, from, to)
            }
            cardinal_core::DiagramKind::Conceptual => {
                edit::connect_conceptual(&mut probe, from, to)
            }
            cardinal_core::DiagramKind::Sequence => edit::connect_shapes(&mut probe, from, to)
                .inspect(|made| {
                    if let Some(e) = made.first().and_then(|id| probe.get_mut(*id)) {
                        cardinal_core::uml::set_message_height(e, p.y);
                    }
                }),
            _ => edit::connect_shapes(&mut probe, from, to),
        };
        if res.is_ok() {
            cardinal_layout::keep_arranged(&mut probe);
        }
        match res {
            Ok(made) => {
                doc.history.record(tr!("canvas.edit.link"), &doc.diagram);
                doc.diagram = probe;
                doc.touch();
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

    /// The connectable, unlocked top-level element whose neighborhood (22 pixels around it) contains `p`, topmost first. This decides whose link ports appear. Only in Select mode.
    pub(crate) fn port_owner_near(&self, p: Point) -> Option<ElementId> {
        let d = self.doc()?;
        if self.tool != Tool::Select || crate::canvas::draws_lines(d.diagram.kind) {
            return None;
        }
        let reach = 22.0 / d.zoom;
        d.diagram
            .elements
            .iter()
            .rev()
            .filter(|e| {
                crate::canvas::connectable(&e.kind) && e.parent.is_none() && d.diagram.pickable(e)
            })
            .find(|e| layout::drawn_bounds(e).inflate(reach).contains(p))
            .map(|e| e.id)
    }

    /// The element whose link port lies under `p`, if the ports are currently shown and `p` is within a port plus 2 pixels.
    pub(crate) fn port_at(&self, p: Point) -> Option<ElementId> {
        let d = self.doc()?;
        let id = self.port_owner.or_else(|| self.port_owner_near(p))?;
        let e = d.diagram.get(id)?;
        let tol = (crate::canvas::PORT_R + 2.0) / d.zoom;
        crate::canvas::ports(layout::drawn_bounds(e), d.zoom)
            .iter()
            .any(|q| (q.x - p.x).abs() <= tol && (q.y - p.y).abs() <= tol)
            .then_some(id)
    }

    fn attribute_owner_selected(&self) -> bool {
        let Some(doc) = self.doc() else { return false };
        let [id] = doc.selection[..] else {
            return false;
        };
        doc.diagram.get(id).is_some_and(|e| {
            matches!(
                e.kind,
                ElementKind::Entity
                    | ElementKind::AssociativeEntity
                    | ElementKind::Relationship
                    | ElementKind::Attribute(_)
            )
        })
    }
}

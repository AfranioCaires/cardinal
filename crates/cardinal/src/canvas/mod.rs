//! The drawing surface of a [`crate::workspace::Workspace`].
//!
//! [`Workspace::render_canvas`] builds the diagram's primitives with
//! [`crate::render::scene::build`], paints them through [`crate::render::paint`], and layers
//! selection outlines, resize handles, link ports, the rubber band and snap guides on top as a
//! second list of primitives in the same diagram coordinates (`overlay` builds both lists and
//! picks the cursor). The sub-modules split the rest: `input` turns pointer and keyboard events into edits, `guides` computes snapping and
//! alignment, `pins` draws the comment markers, `minimap` the overview, and `geometry` and
//! `grid` hold the pure helpers for handles, ports and the background pattern.
//!
//! The scene is cached per document revision, so any code that changes a diagram without going through
//! [`crate::doc::Document::edit`] or `touch` leaves a stale picture.

/// The arrow and line tools of free boards.
mod arrows;
/// The color, look and line buttons of the format bar and the lists they open.
mod bar_style;
/// Dragging the bends of the selected line.
pub mod bends;
/// Cropping images: the part of the image an image shape shows.
mod crop;
/// The find bar: Ctrl F searches element text and steps through the matches.
mod find;
/// The quick formatting bar floating over the selection.
pub(crate) mod format_bar;
pub mod guides;
pub mod input;
mod minimap;
/// What the quick actions offer for each kind of element.
pub(crate) mod offer;
mod overlay;
/// Freehand drawing with the pen tool.
mod pen;
pub mod pins;
/// Replacing the searched text from the find bar, Ctrl H.
mod replace;
/// The eraser and the lasso: trails dragged over the canvas that remove or select what they pass.
mod trace;
pub(crate) use arrows::draws_lines;
/// Clicking a port to add a linked copy of the shape on that side.
pub(crate) mod sprout;
/// Writing text straight on the canvas.
pub(crate) mod text_edit;

use cardinal_i18n::tr;
use std::collections::HashSet;

use gpui::{
    canvas, div, prelude::*, px, Context, DispatchPhase, HitboxBehavior, IntoElement,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, ScrollEvent, Styled, Window,
};

use crate::render::paint::{self, View};
use crate::theme::Tokens;
use crate::workspace::{fit, Drag, Workspace};

mod geometry;
mod grid;

pub use find::FindState;
pub(crate) use geometry::*;
pub(crate) use grid::*;

impl Workspace {
    /// Builds the canvas element for the active document, or an empty filler when none is open.
    ///
    /// On the first paint with a real size it fits the diagram into view, as requested by
    /// `Document::needs_fit`. The scene is rebuilt only when [`scene_key`] changes, and always during a drag.
    /// Mouse and scroll listeners are registered at paint time and ignore events outside the canvas,
    /// except moves and releases while a drag is active so a drag can leave the window.
    pub fn render_canvas(
        &mut self,
        t: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entity = cx.entity();
        let bounds_cell = self.canvas_bounds.clone();
        let resized = entity.clone();
        let b = self.canvas_bounds.get();
        if let Some(doc) = self.doc_mut() {
            if doc.needs_fit && f32::from(b.size.width) > 50.0 {
                fit(doc, f32::from(b.size.width), f32::from(b.size.height));
            }
        }
        let Some(doc) = self.doc() else {
            return div().flex_1().into_any_element();
        };
        let needs_fit = doc.needs_fit;
        let view = self.find_set().or_else(|| self.view_set());
        let key = scene_key(doc, t, view.as_ref());
        let prims = self.scene_prims(doc, t, view.as_ref(), key);
        let over = self.overlay_prims(doc, t);

        let background = self.settings.background();
        let (sheet, grid_c) = (t.sheet, t.grid);
        let (dox, doy, zoom) = (doc.ox, doc.oy, doc.zoom);
        let cursor = self.canvas_cursor();

        div()
            .id("canvas")
            .key_context("Canvas")
            .track_focus(&self.canvas_focus)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .relative()
            .overflow_hidden()
            .bg(sheet)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(|this, ev: &gpui::KeyUpEvent, _, cx| {
                if ev.keystroke.key == "space" {
                    this.space_down = false;
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if bounds_cell.replace(bounds).size != bounds.size {
                            let e = resized.clone();
                            cx.defer(move |cx| e.update(cx, |_, cx| cx.notify()));
                        }
                        window.insert_hitbox(bounds, HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        window.set_cursor_style(cursor, &hitbox);
                        let view = View {
                            ox: f32::from(bounds.origin.x) + dox,
                            oy: f32::from(bounds.origin.y) + doy,
                            zoom,
                        };
                        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                            paint_background(background, &view, bounds, grid_c, window);
                            paint::paint(&prims, &view, window, cx);
                            paint::paint(&over, &view, window, cx);
                        });
                        if needs_fit {
                            let e = entity.clone();
                            cx.defer(move |cx| e.update(cx, |_, cx| cx.notify()));
                        }
                        register_mouse_listeners(window, &entity, hitbox, bounds);
                    },
                )
                .size_full(),
            )
            .child(self.render_canvas_empty_hint(t))
            .child(self.render_minimap(t, cx))
            .children(self.render_lint_badge(t, cx))
            .children(self.render_pins(t, cx))
            .children(self.render_format_bar(t, cx))
            .children(self.render_text_edit(t, cx))
            .children(self.render_sprout_menu(t, cx))
            .into_any_element()
    }

    /// The hint shown at the bottom of an empty diagram, worded for the logical model or the others. Renders nothing once there are elements.
    pub(crate) fn render_canvas_empty_hint(&self, t: &Tokens) -> impl IntoElement {
        let empty = self.doc().is_some_and(|d| d.diagram.elements.is_empty());
        let kind = self.doc().map(|d| d.diagram.kind);
        div().when(empty, |d| {
            let msg = match kind {
                Some(cardinal_core::DiagramKind::Logical) => tr!("canvas.hint_table"),
                Some(cardinal_core::DiagramKind::Document) => tr!("canvas.hint_collection"),
                Some(cardinal_core::DiagramKind::OrgChart) => tr!("canvas.hint_org_chart"),
                Some(cardinal_core::DiagramKind::Tree) => tr!("canvas.hint_tree"),
                Some(cardinal_core::DiagramKind::MindMap) => tr!("canvas.hint_mind_map"),
                Some(cardinal_core::DiagramKind::Network) => tr!("canvas.hint_network"),
                Some(cardinal_core::DiagramKind::C4) => tr!("canvas.hint_c4"),
                Some(cardinal_core::DiagramKind::Dfd) => tr!("canvas.hint_dfd"),
                Some(cardinal_core::DiagramKind::EventStorming) => {
                    tr!("canvas.hint_event_storming")
                }
                Some(cardinal_core::DiagramKind::Bpmn) => tr!("canvas.hint_bpmn"),
                Some(cardinal_core::DiagramKind::Conceptual) => tr!("canvas.hint_entity"),
                Some(k) if crate::canvas::draws_lines(k) => tr!("canvas.hint_board"),
                _ => tr!("canvas.hint_shapes"),
            };
            d.absolute()
                .bottom(px(20.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(t.panel)
                        .border_1()
                        .border_color(t.hairline)
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(msg),
                )
        })
    }
}

/// Paints the sheet's background pattern for `background` over `bounds`.
fn paint_background(
    background: crate::io::Background,
    view: &View,
    bounds: gpui::Bounds<gpui::Pixels>,
    color: gpui::Rgba,
    window: &mut Window,
) {
    match background {
        crate::io::Background::Dots => paint_grid(view, bounds, color, window),
        crate::io::Background::Grid => paint_lines(view, bounds, color, window),
        crate::io::Background::Plain => {}
    }
}

/// Registers the pointer listeners of one painted frame on `window`.
///
/// Presses and scrolls only count while `hitbox` is hovered; moves and releases also count during a drag so it can leave the canvas.
fn register_mouse_listeners(
    window: &mut Window,
    entity: &gpui::Entity<Workspace>,
    hitbox: gpui::Hitbox,
    bounds: gpui::Bounds<gpui::Pixels>,
) {
    let hb = hitbox.clone();
    let e = entity.clone();
    window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && hb.is_hovered(window) {
            e.update(cx, |this, cx| this.mouse_down(ev, window, cx));
        }
    });
    let e = entity.clone();
    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            e.update(cx, |this, cx| {
                if !matches!(this.drag, Drag::None) || bounds.contains(&ev.position) {
                    this.mouse_move(ev, window, cx)
                }
            });
        }
    });
    let e = entity.clone();
    window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            e.update(cx, |this, cx| {
                if !matches!(this.drag, Drag::None) {
                    this.mouse_up(ev, window, cx)
                }
            });
        }
    });
    let e = entity.clone();
    window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
            e.update(cx, |this, cx| this.scroll(ev, window, cx));
        }
    });
}

/// Hash that identifies a rendered scene: document, revision, active model, element count, theme and the highlighted view.
///
/// Two calls return the same key only when the cached primitives are still valid.
fn scene_key(
    doc: &crate::doc::Document,
    t: &Tokens,
    view: Option<&HashSet<cardinal_core::ElementId>>,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    doc.id.hash(&mut h);
    doc.rev.hash(&mut h);
    doc.active_model.hash(&mut h);
    doc.diagram.elements.len().hash(&mut h);
    format!("{t:?}").hash(&mut h);
    // Order-independent: xor of the members' own hashes.
    let members = view.into_iter().flatten().fold(0u64, |acc, id| {
        let mut one = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut one);
        acc ^ one.finish()
    });
    (view.is_some(), members).hash(&mut h);
    h.finish()
}

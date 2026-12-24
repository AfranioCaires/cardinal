//! The drawing surface of a [`crate::workspace::Workspace`].
//!
//! [`Workspace::render_canvas`] builds the diagram's primitives with
//! [`crate::render::scene::build`] and the selection outlines over them, which cached views (`layer`) paint through
//! [`crate::render::paint`], and layers resize handles, link ports, the rubber band and snap guides on top as a
//! third list of primitives in the same diagram coordinates (`overlay` builds the lists and
//! picks the cursor). The sub-modules split the rest: `input` turns pointer and keyboard events into edits (snapping and alignment
//! come from [`cardinal_core::layout::guides`]), `pins` draws the comment markers, `minimap` the overview, and `geometry` and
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
mod empty;
/// The find bar: Ctrl F searches element text and steps through the matches.
mod find;
/// The quick formatting bar floating over the selection.
pub(crate) mod format_bar;
pub mod input;
pub(crate) mod insert;
pub(crate) mod layer;
pub(crate) mod minimap;
/// Moving the selection while painting the scene once.
pub(crate) mod moving;
/// What the quick actions offer for each kind of element.
pub(crate) mod offer;
mod overlay;
/// Freehand drawing with the pen tool.
mod pen;
pub mod pins;
/// Replacing the searched text from the find bar, Ctrl H.
mod replace;
/// Clicking a port to add a linked copy of the shape on that side.
pub(crate) mod sprout;
/// Writing text straight on the canvas.
pub(crate) mod text_edit;
/// The eraser and the lasso: trails dragged over the canvas that remove or select what they pass.
mod trace;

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
    /// `Document::needs_fit`. The scene is rebuilt only when [`scene_key`] changes; while the selection moves it is
    /// split once and shifted instead (see [`moving`]).
    /// Mouse and scroll listeners are registered at paint time and ignore events outside the canvas,
    /// except moves and releases while a drag is active so a drag can leave the window.
    /// Lines whose routing changed are drawn as they were until it arrives from another thread ([`deferring`]).
    pub fn render_canvas(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let element = deferring(|| self.render_canvas_now(tokens, window, cx));
        self.route_in_background(cx);
        element
    }

    fn render_canvas_now(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let entity = cx.entity();
        let bounds_cell = self.canvas_bounds.clone();
        let resized = entity.clone();
        let last_bounds = self.canvas_bounds.get();
        if let Some(doc) = self.doc_mut() {
            if doc.needs_fit && f32::from(last_bounds.size.width) > 50.0 {
                fit(
                    doc,
                    f32::from(last_bounds.size.width),
                    f32::from(last_bounds.size.height),
                );
            }
        }
        let Some(doc) = self.doc() else {
            return div().flex_1().into_any_element();
        };
        let needs_fit = doc.needs_fit;
        let over = self.overlay_prims(doc, tokens);
        let (dox, doy, zoom) = (doc.ox, doc.oy, doc.zoom);
        let cursor = self.canvas_cursor();
        let background = Some((self.settings.background(), tokens.grid));
        let layers = match self.travel_layers(tokens, background, cx) {
            Some(layers) => layers,
            None => self.scene_layers(tokens, background, cx),
        };

        div()
            .id("canvas")
            .key_context("Canvas")
            .track_focus(&self.canvas_focus)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .relative()
            .overflow_hidden()
            .bg(tokens.sheet)
            .on_key_down(cx.listener(Self::key_down))
            .on_drop(
                cx.listener(|this, drag: &crate::panels::icons::IconDrag, window, cx| {
                    this.drop_icon(drag.0.clone(), window, cx)
                }),
            )
            .on_action(cx.listener(
                |this, _: &gpui_component::menu::ShowContextMenu, window, cx| {
                    let bounds = this.canvas_bounds.get();
                    let pointer = window.mouse_position();
                    let at = if bounds.contains(&pointer) {
                        pointer
                    } else {
                        bounds.origin + gpui::point(px(32.0), px(32.0))
                    };
                    let hit = this.doc().and_then(|doc| match doc.selection[..] {
                        [id] => Some(id),
                        _ => None,
                    });
                    this.open_canvas_menu(at, hit, window, cx);
                },
            ))
            .on_key_up(cx.listener(|this, ev: &gpui::KeyUpEvent, _, cx| {
                if ev.keystroke.key == "space" {
                    this.space_down = false;
                    cx.notify();
                }
            }))
            .children(layers.into_iter().map(layer::cached))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if bounds_cell.replace(bounds).size != bounds.size {
                            let workspace = resized;
                            cx.defer(move |cx| workspace.update(cx, |_, cx| cx.notify()));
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
                            paint::paint(&over, &view, window, cx);
                        });
                        if needs_fit {
                            let workspace = entity.clone();
                            cx.defer(move |cx| workspace.update(cx, |_, cx| cx.notify()));
                        }
                        register_mouse_listeners(window, &entity, hitbox, bounds);
                    },
                )
                .size_full(),
            )
            .child(self.render_canvas_empty_state(tokens, window, cx))
            .child(self.render_minimap(tokens, cx))
            .children(self.render_lint_badge(tokens, cx))
            .children(self.render_pins(tokens, cx))
            .children(self.render_format_bar(tokens, cx))
            .children(self.render_text_edit(tokens, cx))
            .children(self.render_sprout_menu(tokens, cx))
            .into_any_element()
    }
}

impl Workspace {
    /// The cached layers of the scene with `background` under it, then of the selection over it.
    fn scene_layers(
        &mut self,
        tokens: &Tokens,
        background: Option<(crate::settings::Background, gpui::Rgba)>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::Entity<layer::SceneLayer>> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let view = self.find_set().or_else(|| self.view_set());
        let key = scene_key(doc, tokens, view.as_ref(), &self.settings.accessibility);
        let prims = self.scene_prims(doc, tokens, view.as_ref(), key);
        let (ox, oy, zoom) = (doc.ox, doc.oy, doc.zoom);
        let moving = self.motion.frame(zoom, cardinal_core::Point::new(ox, oy));
        if moving {
            self.rest_after_motion(cx);
        }
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let selection_prims = self.selection_prims(doc, tokens, key, moving);
        // Above zoom 1 the whole scene seldom fits on screen, and a cached path is binned whole rather than cut to
        // the screen: a large one off to the side would cost more than painting it cut.
        let reuse = moving && zoom < 1.0;
        let [scene_paths, selection_paths] = &mut self.moving_paths;
        let paths = layer::moving_paths(scene_paths, &prims, reuse);
        let outline_paths = layer::moving_paths(selection_paths, &selection_prims, reuse);
        let sheet = layer::Sheet {
            prims,
            ox,
            oy,
            zoom,
            background,
            paths,
        };
        let selection = layer::Sheet {
            prims: selection_prims,
            background: None,
            ox: sheet.ox,
            oy: sheet.oy,
            zoom: sheet.zoom,
            paths: outline_paths,
        };
        let scene_layer = layer::layer_for(self.scene_layer.as_ref(), sheet, cx);
        self.scene_layer = Some(scene_layer.clone());
        let selection_layer = layer::layer_for(self.selection_layer.as_ref(), selection, cx);
        self.selection_layer = Some(selection_layer.clone());
        vec![scene_layer, selection_layer]
    }
}

/// How long the view stays still before a scene panned or zoomed, painted with shifted and scaled paths and the
/// selection outlines of an earlier zoom, is painted afresh.
const MOTION_REST: std::time::Duration = std::time::Duration::from_millis(150);

impl Workspace {
    /// Paints the scene and the selection afresh once the view has not moved for [`MOTION_REST`]. Shifted and scaled
    /// paths can differ from fresh ones by a level of antialiasing, scaled strokes are a little off in width, and
    /// the outlines were sized for another zoom, so a view at rest is always painted the plain way.
    fn rest_after_motion(&mut self, cx: &mut Context<Self>) {
        self.motion_rest = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MOTION_REST).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.motion.rest() {
                        cx.notify();
                    }
                });
            }
        }));
    }
}

/// Paints the sheet's background pattern for `background` over `bounds`.
fn paint_background(
    background: crate::settings::Background,
    view: &View,
    bounds: gpui::Bounds<gpui::Pixels>,
    color: gpui::Rgba,
    window: &mut Window,
) {
    match background {
        crate::settings::Background::Dots => paint_grid(view, bounds, color, window),
        crate::settings::Background::Grid => paint_lines(view, bounds, color, window),
        crate::settings::Background::Plain => {}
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
    let workspace = entity.clone();
    window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && hb.is_hovered(window) {
            workspace.update(cx, |this, cx| this.mouse_down(ev, window, cx));
        }
    });
    let workspace = entity.clone();
    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            workspace.update(cx, |this, cx| {
                if !matches!(this.drag, Drag::None) || bounds.contains(&ev.position) {
                    this.mouse_move(ev, window, cx)
                }
            });
        }
    });
    let workspace = entity.clone();
    window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            workspace.update(cx, |this, cx| {
                if !matches!(this.drag, Drag::None) {
                    this.mouse_up(ev, window, cx)
                }
            });
        }
    });
    let workspace = entity.clone();
    window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
            workspace.update(cx, |this, cx| this.scroll(ev, window, cx));
        }
    });
}

/// Runs `run` with the routing the diagram needs computed off the UI thread, and the lines drawn as they were
/// meanwhile ([`cardinal_core::route::deferred`]); [`Workspace::route_in_background`] starts it. The web build has no
/// thread to give it to, so it routes on the spot.
pub(crate) fn deferring<R>(run: impl FnOnce() -> R) -> R {
    #[cfg(target_arch = "wasm32")]
    return run();
    #[cfg(not(target_arch = "wasm32"))]
    cardinal_core::route::deferred(run)
}

impl Workspace {
    /// Routes the diagram that [`deferring`] asked for on a background thread, and draws the canvas again with the
    /// routes once they arrive, unless the diagram changed meanwhile. One routing runs at a time.
    pub(crate) fn route_in_background(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else {
            return;
        };
        let (id, model) = (doc.id, doc.active_model.clone());
        let Some(job) = cardinal_core::route::next_job() else {
            return;
        };
        let task = cx.background_spawn(async move { job.run() });
        cx.spawn(async move |this, cx| {
            let routed = task.await;
            this.update(cx, |this, cx| {
                let diagram = this
                    .docs
                    .iter()
                    .find(|doc| doc.id == id && doc.active_model == model)
                    .map(|doc| &doc.diagram);
                if cardinal_core::route::settle(routed, diagram) {
                    cx.notify();
                }
                this.route_in_background(cx);
            })
        })
        .detach_and_log_err(cx);
    }
}

/// Hash that identifies a rendered scene: document, revision, active model, element count, theme and the highlighted view,
/// and the routings that arrived since.
///
/// Two calls return the same key only when the cached primitives are still valid.
fn scene_key(
    doc: &crate::doc::Document,
    tokens: &Tokens,
    view: Option<&HashSet<cardinal_core::ElementId>>,
    access: &crate::settings::Accessibility,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut default_hasher = std::collections::hash_map::DefaultHasher::new();
    doc.id.hash(&mut default_hasher);
    doc.rev.hash(&mut default_hasher);
    doc.active_model.hash(&mut default_hasher);
    doc.diagram.elements.len().hash(&mut default_hasher);
    cardinal_core::route::settled().hash(&mut default_hasher);
    format!("{tokens:?}").hash(&mut default_hasher);
    (access.thick_lines, access.color_vision).hash(&mut default_hasher);
    let members = view.into_iter().flatten().fold(0u64, |acc, id| {
        let mut one = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut one);
        acc ^ one.finish()
    });
    (view.is_some(), members).hash(&mut default_hasher);
    default_hasher.finish()
}

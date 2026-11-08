//! The overview in the bottom-right corner of the canvas.
//!
//! The minimap shows every shape (not lines, attributes or cardinalities) scaled into a
//! fixed 112x72 box, together with the visible viewport as an outlined rectangle. Its world is the
//! union of the diagram extent and the viewport, so the viewport rectangle never leaves the box.
//! Left click or drag recenters the view; right click opens a menu to hide it, and the choice
//! is stored in `Settings::hide_minimap`.

use cardinal_core::layout;
use cardinal_core::{ElementKind, Rect};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    Point, Styled,
};

use crate::theme::Tokens;
use crate::workspace::Workspace;

const W: f32 = 112.0;
const H: f32 = 72.0;
const MARGIN: f32 = 12.0;
const PAD: f32 = 5.0;

/// Mapping between diagram coordinates and minimap pixels for one frame: uniform scale, centered in the box with padding.
struct Map {
    world: Rect,
    scale: f32,
    ox: f32,
    oy: f32,
}

impl Map {
    fn new(world: Rect) -> Map {
        let scale = ((W - PAD * 2.0) / world.w.max(1.0)).min((H - PAD * 2.0) / world.h.max(1.0));
        Map {
            world,
            scale,
            ox: (W - world.w * scale) / 2.0,
            oy: (H - world.h * scale) / 2.0,
        }
    }

    fn to_map(&self, r: Rect) -> Rect {
        Rect::new(
            (r.x - self.world.x) * self.scale + self.ox,
            (r.y - self.world.y) * self.scale + self.oy,
            r.w * self.scale,
            r.h * self.scale,
        )
    }

    fn to_world(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.ox) / self.scale + self.world.x,
            (y - self.oy) / self.scale + self.world.y,
        )
    }
}

impl Workspace {
    fn viewport(&self) -> Option<Rect> {
        let doc = self.doc()?;
        let b = self.canvas_bounds.get();
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        Some(Rect::new(
            -doc.ox / doc.zoom,
            -doc.oy / doc.zoom,
            w / doc.zoom,
            h / doc.zoom,
        ))
    }

    fn minimap(&self) -> Option<Map> {
        if self.settings.hide_minimap {
            return None;
        }
        let extent = layout::extent(&self.doc()?.diagram)?;
        let view = self.viewport()?;
        Some(Map::new(extent.union(&view)))
    }

    /// Shows or hides the minimap, persists the choice and, when hiding, reports it in the status bar.
    pub fn toggle_minimap(&mut self, cx: &mut Context<Self>) {
        self.settings.hide_minimap = !self.settings.hide_minimap;
        self.settings.save();
        self.minimap_menu = false;
        if self.settings.hide_minimap {
            self.say(tr!("canvas.minimap_hidden"), crate::workspace::Tone::Info);
        }
        cx.notify();
    }

    fn minimap_jump(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(map) = self.minimap() else { return };
        let b = self.canvas_bounds.get();
        let left = f32::from(b.origin.x + b.size.width) - MARGIN - W;
        let top = f32::from(b.origin.y + b.size.height) - MARGIN - H;
        let (wx, wy) = map.to_world(f32::from(pos.x) - left, f32::from(pos.y) - top);
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let Some(doc) = self.doc_mut() else { return };
        doc.ox = w / 2.0 - wx * doc.zoom;
        doc.oy = h / 2.0 - wy * doc.zoom;
        cx.notify();
    }

    /// Builds the minimap overlay, or an empty element when it is hidden or there is nothing to show.
    pub(crate) fn render_minimap(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let (Some(map), Some(doc), Some(view)) = (self.minimap(), self.doc(), self.viewport())
        else {
            return div().into_any_element();
        };
        let mut shape = t.ink_muted;
        shape.a *= 0.55;
        let mut wash = t.accent;
        wash.a = 0.1;
        let shapes = doc
            .diagram
            .elements
            .iter()
            .filter(|e| {
                !matches!(
                    e.kind,
                    ElementKind::Line(_) | ElementKind::Attribute(_) | ElementKind::Cardinality(_)
                )
            })
            .map(|e| {
                let r = map.to_map(layout::drawn_bounds(e));
                div()
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w.max(2.0)))
                    .h(px(r.h.max(2.0)))
                    .rounded(px(1.0))
                    .bg(shape)
            });
        let v = map.to_map(view);
        let menu = self.minimap_menu.then(|| {
            let hov = t.hover;
            div()
                .absolute()
                .right(px(MARGIN))
                .bottom(px(MARGIN + H + 4.0))
                .p(px(4.0))
                .rounded(px(6.0))
                .bg(t.raised)
                .border_1()
                .border_color(t.hairline)
                .shadow_md()
                .occlude()
                .child(
                    div()
                        .id("minimap-hide")
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(4.0))
                        .text_size(px(12.5))
                        .text_color(t.text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hov))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_minimap(cx)))
                        .child(tr!("canvas.hide_minimap")),
                )
        });
        let map_box = div()
            .id("minimap")
            .absolute()
            .right(px(MARGIN))
            .bottom(px(MARGIN))
            .w(px(W))
            .h(px(H))
            .overflow_hidden()
            .rounded(px(6.0))
            .bg(t.panel)
            .border_1()
            .border_color(t.hairline)
            .occlude()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.minimap_menu = false;
                    this.minimap_jump(ev.position, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.minimap_menu = !this.minimap_menu;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    this.minimap_jump(ev.position, cx)
                }
            }))
            .children(shapes)
            .child(
                div()
                    .absolute()
                    .left(px(v.x))
                    .top(px(v.y))
                    .w(px(v.w))
                    .h(px(v.h))
                    .rounded(px(2.0))
                    .border_1()
                    .border_color(t.accent)
                    .bg(wash),
            );
        div().child(map_box).children(menu).into_any_element()
    }
}

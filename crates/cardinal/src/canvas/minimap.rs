//! The overview in the bottom-right corner of the canvas.
//!
//! The minimap shows every shape (not lines, attributes or cardinalities) scaled into a
//! fixed 112x72 box, together with the visible viewport as an outlined rectangle. Its world is the
//! union of the diagram extent and the viewport, so the viewport rectangle never leaves the box.
//! Left click or drag recenters the view; right click (or Shift+F10) opens a menu to hide it, and the choice
//! is stored in `Settings::hide_minimap`.
//!
//! The extent and the shape rectangles are computed once per document revision and painted in one pass.

use crate::ui;
use std::cell::RefCell;
use std::rc::Rc;

use cardinal_core::layout;
use cardinal_core::{ElementKind, Rect};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Styled,
};

use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};

use super::moving::Travel;
use crate::theme::tokens::inset;
use crate::theme::Tokens;
use crate::workspace::Workspace;

pub(crate) const W: f32 = 112.0;
const H: f32 = 72.0;
pub(crate) const MARGIN: f32 = inset::OVERLAY;
const PAD: f32 = inset::ICON;

/// Mapping between diagram coordinates and minimap pixels for one frame: uniform scale, centered in the box with padding.
#[derive(Clone, Copy)]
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

    fn to_map(self, rect: Rect) -> Rect {
        Rect::new(
            (rect.x - self.world.x) * self.scale + self.ox,
            (rect.y - self.world.y) * self.scale + self.oy,
            rect.w * self.scale,
            rect.h * self.scale,
        )
    }

    fn to_world(self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.ox) / self.scale + self.world.x,
            (y - self.oy) / self.scale + self.world.y,
        )
    }
}

/// What the minimap knows about a diagram revision: its extent and the bounds of the shapes it draws.
struct Outline {
    key: (u64, u64, String, bool, u64),
    extent: Option<Rect>,
    shapes: Rc<Vec<Rect>>,
}

thread_local! {
    static OUTLINE: RefCell<Option<Outline>> = const { RefCell::new(None) };
}

/// The outline of the active diagram, computed again only when the document, its revision or its model changed.
///
/// While the selection moves the revision changes on every frame, so the extent comes from `travel`, the move's
/// split of the diagram: measuring the whole of flowchart-800 took 6 ms of every frame with its lines routed, and
/// 3.9 ms on their plain routes.
fn outline(
    doc: &crate::doc::Document,
    travel: Option<(&Travel, cardinal_core::Point)>,
) -> (Option<Rect>, Rc<Vec<Rect>>) {
    let key = (
        doc.id,
        doc.rev,
        doc.active_model.0.clone(),
        travel.is_some(),
        cardinal_core::route::settled(),
    );
    OUTLINE.with(|o| {
        let mut ref_mut = o.borrow_mut();
        if let Some(hit) = ref_mut.as_ref().filter(|h| h.key == key) {
            return (hit.extent, hit.shapes.clone());
        }
        let diagram = &doc.diagram;
        let shapes: Vec<Rect> = diagram
            .elements
            .iter()
            .filter(|e| {
                !matches!(
                    e.kind,
                    ElementKind::Line(_) | ElementKind::Attribute(_) | ElementKind::Cardinality(_)
                )
            })
            .map(layout::drawn_bounds)
            .collect();
        let extent = match travel {
            Some((travel, moved)) => travel.extent(diagram, moved),
            None => layout::extent(diagram),
        };
        let made = Outline {
            key,
            extent,
            shapes: Rc::new(shapes),
        };
        let out = (made.extent, made.shapes.clone());
        *ref_mut = Some(made);
        out
    })
}

impl Workspace {
    fn viewport(&self) -> Option<Rect> {
        let doc = self.doc()?;
        let bounds = self.canvas_bounds.get();
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        Some(Rect::new(
            -doc.ox / doc.zoom,
            -doc.oy / doc.zoom,
            w / doc.zoom,
            h / doc.zoom,
        ))
    }

    /// The split of the move of the selection in progress and how far it went, if one is.
    fn travel(&self) -> Option<(&Travel, cardinal_core::Point)> {
        match self.drag {
            crate::workspace::Drag::Move {
                recorded: true,
                moved,
                ..
            } => Some((self.surface.travel()?, moved)),
            _ => None,
        }
    }

    /// Whether the minimap shows in the canvas's bottom right corner.
    pub(crate) fn minimap_shown(&self) -> bool {
        self.minimap().is_some()
    }

    fn minimap(&self) -> Option<Map> {
        if self.settings.hide_minimap {
            return None;
        }
        let extent = outline(self.doc()?, self.travel()).0?;
        let view = self.viewport()?;
        Some(Map::new(extent.union(&view)))
    }

    /// Shows or hides the minimap, persists the choice and, when hiding, reports it in the status bar.
    pub fn toggle_minimap(&mut self, cx: &mut Context<Self>) {
        self.settings.hide_minimap = !self.settings.hide_minimap;
        self.settings.save();
        if self.settings.hide_minimap {
            self.say(
                crate::workspace::said!(tr!("canvas.minimap_hidden")),
                crate::workspace::Tone::Info,
            );
        }
        cx.notify();
    }

    fn minimap_jump(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(map) = self.minimap() else { return };
        let bounds = self.canvas_bounds.get();
        let left = f32::from(bounds.origin.x + bounds.size.width) - MARGIN - W;
        let top = f32::from(bounds.origin.y + bounds.size.height) - MARGIN - H;
        let (wx, wy) = map.to_world(f32::from(pos.x) - left, f32::from(pos.y) - top);
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let Some(doc) = self.doc_mut() else { return };
        doc.ox = w / 2.0 - wx * doc.zoom;
        doc.oy = h / 2.0 - wy * doc.zoom;
        cx.notify();
    }

    /// Builds the minimap overlay, or an empty element when it is hidden or there is nothing to show.
    pub(crate) fn render_minimap(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (Some(map), Some(doc), Some(view)) = (self.minimap(), self.doc(), self.viewport())
        else {
            return div().into_any_element();
        };
        let mut shape = tokens.ink_muted;
        shape.a *= 0.55;
        let mut wash = tokens.text;
        wash.a = 0.06;
        let rects = outline(doc, self.travel()).1;
        let shapes = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                // The shapes share one color, so one layer draws them as painted, and GPUI places it once
                // instead of each of flowchart-800's shapes against the others.
                window.paint_layer(|window| {
                    for rect in rects.iter() {
                        let mapped = map.to_map(*rect);
                        let at = gpui::point(
                            bounds.origin.x + px(mapped.x),
                            bounds.origin.y + px(mapped.y),
                        );
                        let size = gpui::size(px(mapped.w.max(2.0)), px(mapped.h.max(2.0)));
                        window.paint_quad(
                            gpui::fill(gpui::Bounds::new(at, size), shape).corner_radii(px(1.0)),
                        );
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let rect = map.to_map(view);
        let workspace = cx.entity().downgrade();
        let map_box = div()
            .id("minimap")
            .size_full()
            .overflow_hidden()
            .rounded(ui::radius(ui::Component::ListRow))
            .bg(tokens.panel)
            .border_1()
            .border_color(tokens.hairline)
            .occlude()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.minimap_drag = true;
                    this.minimap_jump(ev.position, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button != Some(MouseButton::Left) {
                    this.minimap_drag = false;
                } else if this.minimap_drag {
                    this.minimap_jump(ev.position, cx)
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &gpui::MouseUpEvent, _, _| this.minimap_drag = false),
            )
            .child(shapes)
            .child(
                div()
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .rounded(ui::radius(ui::Component::Chip))
                    .border_1()
                    .border_color(tokens.text_muted)
                    .bg(wash),
            )
            .context_menu(move |menu, _, _| {
                let workspace = workspace.clone();
                menu.item(PopupMenuItem::new(tr!("canvas.hide_minimap")).on_click(
                    move |_, _, cx| {
                        if let Some(workspace) = workspace.upgrade() {
                            workspace.update(cx, |this, cx| this.toggle_minimap(cx));
                        }
                    },
                ))
            });
        div()
            .absolute()
            .right(px(MARGIN))
            .bottom(px(MARGIN))
            .w(px(W))
            .h(px(H))
            .child(map_box)
            .into_any_element()
    }
}

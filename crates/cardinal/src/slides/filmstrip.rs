//! The filmstrip: the numbered thumbnails of every slide. A click shows a slide, the "+" adds one of a chosen
//! layout, a right click offers duplicating and removing it, and dragging a thumbnail moves the slide, with a line
//! where it would land.

use crate::theme::tokens::{inset, space, FOCUS_RING};
use cardinal_core::presentation::{SlideId, SlideLayout};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, relative, AnyElement, Context, DragMoveEvent, FontWeight,
    MouseButton, SharedString, Styled, Window,
};
use gpui_component::popover::Popover;
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use super::stage::Mode;
use crate::paper::ring;
use crate::shell::appmenu::Which;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

/// Width of the filmstrip and of a thumbnail in it.
const STRIP_W: f32 = 196.0;
const THUMB_W: f32 = 148.0;
/// Thickness of the line that marks where a dragged thumbnail drops.
const DROP_LINE: f32 = 2.0;
/// The width of the slide number beside each thumbnail.
const NUMBER_W: f32 = 14.0;
/// The room between the text lines drawn in a layout picture.
const PICTURE_LINE_GAP: f32 = 2.0;
/// The margin drawn inside a layout picture.
const PICTURE_PAD: f32 = 6.0;
/// Width of a layout's picture in the "+" grid.
const LAYOUT_W: f32 = 72.0;

/// Payload of a dragged thumbnail.
#[derive(Clone)]
pub(crate) struct SlideDrag {
    pub slide: SlideId,
    number: usize,
}

/// What follows the pointer while a thumbnail is dragged.
struct SlideGhost {
    number: usize,
    tokens: Tokens,
}

impl Render for SlideGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(THUMB_W * 0.6))
            .h(px(THUMB_W * 0.6 * 9.0 / 16.0))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(self.tokens.raised)
            .border(px(FOCUS_RING))
            .border_color(self.tokens.accent)
            .opacity(0.85)
            .flex()
            .items_center()
            .justify_center()
            .font_family(MONO_FONT)
            .text_size(ui::text_size(ui::TextRole::Control))
            .text_color(self.tokens.text_muted)
            .child(SharedString::from(self.number.to_string()))
    }
}

/// A small picture of `layout`: where its title, text and diagram sit.
fn layout_picture(layout: SlideLayout, tokens: &Tokens) -> impl IntoElement {
    let bar = |w: f32, h: f32| {
        div()
            .w(relative(w))
            .h(px(h))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.text_muted)
    };
    let line = |w: f32| {
        div()
            .w(relative(w))
            .h(px(2.0))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.hairline_strong)
    };
    let figure = || {
        div()
            .flex_1()
            .min_h(px(0.0))
            .rounded(ui::radius(ui::Component::Chip))
            .border_1()
            .border_color(tokens.hairline_strong)
    };
    let lines = || {
        div().flex().flex_col().gap(px(PICTURE_LINE_GAP)).children([
            line(1.0),
            line(0.9),
            line(0.7),
        ])
    };
    let frame = div()
        .w(px(LAYOUT_W))
        .h(px(LAYOUT_W * 9.0 / 16.0))
        .p(px(PICTURE_PAD))
        .rounded(ui::radius(ui::Component::Chip))
        .bg(tokens.sheet)
        .border_1()
        .border_color(tokens.hairline)
        .flex()
        .flex_col()
        .gap(px(space::TIGHT));
    match layout {
        SlideLayout::Title => frame.justify_center().child(bar(0.7, 5.0)),
        SlideLayout::TitleText => frame.child(bar(0.6, 4.0)).child(lines()),
        SlideLayout::DiagramTitle => frame.child(bar(0.6, 4.0)).child(figure()),
        SlideLayout::TwoColumns => frame.child(bar(0.6, 4.0)).child(
            div()
                .flex_1()
                .flex()
                .gap(px(space::TIGHT))
                .child(div().flex_1().child(lines()))
                .child(figure()),
        ),
        SlideLayout::Blank => frame,
    }
}

impl Workspace {
    /// The "+" of the filmstrip and the grid of layouts it opens; picking one adds a slide of it.
    fn render_layout_picker(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let picker_tokens = *tokens;
        Popover::new("slides-add-picker")
            .anchor(gpui::Anchor::TopLeft)
            .open(self.slides.layout_picker)
            .on_open_change({
                let workspace = workspace.clone();
                move |open, _, cx| {
                    let open = *open;
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            if open {
                                this.slides_commit(cx);
                            }
                            this.slides.layout_picker = open;
                            cx.notify();
                        });
                    }
                }
            })
            .trigger(
                ui::icon_button(tokens, "slides-add", IconName::Plus, false)
                    .debug_selector(|| "slides-add".into())
                    .tooltip(tr!("slides.add")),
            )
            .content(move |_, _, _| {
                let tokens = picker_tokens;
                let cells = SlideLayout::ALL.into_iter().map(|layout| {
                    let workspace = workspace.clone();
                    let name = layout.label();
                    ui::plain_button(SharedString::from(format!("slide-layout-{name}")))
                        .debug_selector(move || format!("slide-layout-{layout:?}"))
                        .p(px(inset::ICON))
                        .rounded(ui::radius(ui::Component::Chip))
                        .accessibility_label(name)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(space::LABEL))
                                .child(layout_picture(layout, &tokens))
                                .child(
                                    div()
                                        .text_size(ui::text_size(ui::TextRole::Label))
                                        .text_color(tokens.text)
                                        .child(name),
                                ),
                        )
                        .on_click(move |_, _, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| {
                                    this.slides.layout_picker = false;
                                    this.add_slide(layout, cx);
                                });
                            }
                        })
                });
                div()
                    .p(px(inset::CONTROL))
                    .flex()
                    .flex_col()
                    .gap(px(space::RELATED))
                    .child(
                        div()
                            .px(px(inset::POPOVER))
                            .text_size(ui::text_size(ui::TextRole::Label))
                            .text_color(tokens.text_muted)
                            .child(tr!("slides.new_layout")),
                    )
                    .child(
                        div()
                            .w(px((LAYOUT_W + 8.0) * 3.0 + 16.0))
                            .flex()
                            .flex_wrap()
                            .gap(px(space::RELATED))
                            .children(cells),
                    )
            })
            .into_any_element()
    }

    /// Where a thumbnail dragged to window height `y` lands, as a position in showing order.
    fn drop_position(&self, y: gpui::Pixels) -> usize {
        let bounds = self.slides.thumb_bounds.borrow();
        bounds
            .iter()
            .position(|b| y < b.origin.y + b.size.height / 2.0)
            .unwrap_or(bounds.len())
    }

    /// The column of thumbnails under the "Slides" header with its "+" button.
    pub(crate) fn render_filmstrip(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !cx.has_active_drag() {
            self.slides.drop_at = None;
            self.slides.dragging = None;
        }
        let count = self.presentation().map_or(0, |p| p.slides.len());
        let selected = self.slide_id();
        let header = div()
            .h(px(40.0))
            .flex_none()
            .px(px(inset::PANEL))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("slides.slides")),
            )
            .child(
                div()
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(count.to_string())),
            )
            .child(div().flex_1())
            .child(self.render_layout_picker(tokens, cx));
        self.slides
            .thumb_bounds
            .borrow_mut()
            .resize(count, Default::default());
        let line = |tokens: &Tokens| {
            div()
                .h(px(DROP_LINE))
                .ml(px(NUMBER_W + space::RELATED))
                .w(px(THUMB_W))
                .rounded(ui::radius(ui::Component::Chip))
                .bg(tokens.accent)
        };
        let dragged = self.slides.dragging;
        let motion = ui::motion::tokens(cx);
        let drop_at = self.slides.drop_at;
        // The gap a drop opens takes the line and the list's gap, so the thumbnails under it slide down by both; a
        // closed gap pulls the list's gap back so the list rests as if it were not there.
        let gap = |at: usize, window: &mut Window, cx: &mut Context<Self>| {
            let target = if drop_at == Some(at) { 1.0 } else { 0.0 };
            let (curve, glide) = (motion.easing_enter, ui::motion::glide);
            let open = glide(
                ("slides-drop-gap", at),
                0.0,
                target,
                motion.slide,
                curve,
                window,
                cx,
            );
            let shown = glide(
                ("slides-drop-line", at),
                0.0,
                target,
                motion.glide,
                curve,
                window,
                cx,
            );
            let closed = 1.0 - open;
            (open > 0.0 || shown > 0.0).then(|| {
                line(tokens)
                    .h(px(DROP_LINE * open))
                    .mt(px(-space::RELATED * closed))
                    .opacity(shown)
                    .into_any_element()
            })
        };
        let workspace = cx.entity().downgrade();
        let mut rows: Vec<AnyElement> = Vec::with_capacity(count + 1);
        for index in 0..count {
            let Some(view) = self.slide_view(index, Mode::Thumbnail, None) else {
                continue;
            };
            let slide = view.slide;
            let scale = THUMB_W / view.width;
            let on = Some(slide) == selected;
            rows.extend(gap(index, window, cx));
            let cell = self.slides.thumb_bounds.clone();
            let (ghost_tokens, workspace) = (*tokens, workspace.clone());
            let thumbnail = self
                .render_slide_view(view, scale, Mode::Thumbnail, tokens, cx)
                .rounded(ui::radius(ui::Component::Chip))
                .shadow(vec![if on {
                    ring(tokens.text, 2.0)
                } else {
                    ring(tokens.hairline, 1.0)
                }]);
            let hover_ring = ring(ui::pick_hover_edge(tokens), 1.0);
            let thumbnail = thumbnail.when(!on, move |thumbnail| {
                thumbnail.group_hover("slide-thumb", move |style| style.shadow(vec![hover_ring]))
            });
            let number = index + 1;
            let row = div()
                .id(("slide-thumb", index))
                .group("slide-thumb")
                .debug_selector(move || format!("slide-thumb-{index}"))
                .relative()
                .flex()
                .items_start()
                .gap(px(space::RELATED))
                .py(px(inset::POPOVER))
                .cursor_pointer()
                .when(dragged == Some(slide), |row| row.opacity(0.3))
                .child(
                    div()
                        .w(px(NUMBER_W))
                        .flex_none()
                        .text_right()
                        .font_family(MONO_FONT)
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .text_color(if on { tokens.text } else { tokens.text_muted })
                        .child(SharedString::from(number.to_string())),
                )
                .child(thumbnail)
                .child(
                    canvas(
                        move |area, _, _| {
                            if let Some(slot) = cell.borrow_mut().get_mut(index) {
                                *slot = area;
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.select_slide(slide, cx);
                        this.slides.focus.focus(window, cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        this.select_slide(slide, cx);
                        this.show_menu(Which::SlideActions, event.position, window, cx);
                    }),
                )
                .on_drag(SlideDrag { slide, number }, move |drag, _, _, cx| {
                    let slide = drag.slide;
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, _| this.slides.dragging = Some(slide));
                    }
                    cx.new(|_| SlideGhost {
                        number: drag.number,
                        tokens: ghost_tokens,
                    })
                });
            rows.push(row.into_any_element());
        }
        rows.extend(gap(count, window, cx));
        let list = div()
            .id("slides-filmstrip")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scrollbar()
            .px(px(inset::CONTROL))
            .pb(px(space::ROWS))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<SlideDrag>, _, cx| {
                    let at = this.drop_position(event.event.position.y);
                    if this.slides.drop_at != Some(at) {
                        this.slides.drop_at = Some(at);
                        cx.notify();
                    }
                }),
            )
            .on_drop(cx.listener(|this, drag: &SlideDrag, window, cx| {
                let at = match this.slides.drop_at.take() {
                    Some(at) => at,
                    None => this.drop_position(window.mouse_position().y),
                };
                this.slides.dragging = None;
                this.move_slide(drag.slide, at, cx);
            }))
            .children(rows);
        div()
            .id("slides-strip")
            .w(px(STRIP_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(tokens.panel)
            .border_r_1()
            .border_color(tokens.hairline)
            .child(header)
            .child(list)
            .into_any_element()
    }
}

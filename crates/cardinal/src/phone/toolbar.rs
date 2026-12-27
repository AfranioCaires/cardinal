//! The bar under the canvas: select, add a shape, link two shapes, write text; and the sheet of shapes it opens.

use cardinal_i18n::tr;
use gpui::{canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, SharedString, Window};
use gpui_kit_assets::IconName;

use super::board::Board;
use super::sheet::Glide;
use crate::theme::tokens::{space, Control, TextRole};
use crate::tools::Tool;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// What a button of the bar shows over its name.
#[derive(Clone, Copy)]
enum Face {
    /// The tool's glyph, drawn as on the desktop's rail.
    Tool(Tool),
    Icon(IconName),
}

/// The side of a tool's drawn glyph in the bar and in the sheet.
const GLYPH: f32 = 20.0;

impl Board {
    /// The tools of the diagram's kind that one tap places on their own, in the desktop rail's order. The note is
    /// left out: it has its own button in the bar.
    pub(super) fn placeable(&self) -> Vec<Tool> {
        Tool::for_kind(self.doc().diagram.kind)
            .into_iter()
            .filter(|tool| tool.places() && *tool != Tool::Text)
            .collect()
    }

    /// Places `tool`'s element in the middle of the view, selects it and closes the sheet.
    pub(super) fn place(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.shapes_open = false;
        let at = self.view_center();
        let mut made = None;
        self.doc.edit(&tool.place_label(), |diagram| {
            made = tool.place(diagram, at)
        });
        self.doc.select(made.into_iter().collect());
        cx.emit(super::board::Edited);
        cx.notify();
    }

    /// A note in the middle of the view, with the keyboard up to write it.
    fn write_new(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.place(Tool::Text, cx);
        self.start_writing(window, cx);
    }

    fn tool_button(
        &self,
        id: &'static str,
        face: Face,
        label: SharedString,
        on: bool,
    ) -> gpui_component::button::Button {
        let color = if on {
            self.tokens.accent_text
        } else {
            self.tokens.text_muted
        };
        let wash = self.tokens.accent_wash;
        ui::control(id, ButtonVariant::Ghost, ButtonSize::Default)
            .flex_1()
            .min_w(px(0.0))
            .px(px(0.0))
            .when(on, |button| button.bg(wash))
            .h(ui::height(Control::TouchRow))
            .accessibility_label(label.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::INSIDE))
                    .child(match face {
                        Face::Tool(tool) => canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                crate::tools::paint_glyph(tool, bounds, color, window, cx)
                            },
                        )
                        .size(px(GLYPH))
                        .into_any_element(),
                        Face::Icon(icon) => div()
                            .size(px(GLYPH))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(ui::icon_sized(icon, color, ui::Region::Rail))
                            .into_any_element(),
                    })
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(ui::text_size(TextRole::Label))
                            .text_color(color)
                            .child(label),
                    ),
            )
    }

    /// How much of its slot the properties button takes this frame: it slides in when something is selected and out
    /// when nothing is, instead of sitting there disabled.
    fn props_share(&self, window: &Window, cx: &Context<Self>) -> f32 {
        let now = ui::motion::now(cx);
        let wanted = !self.doc.selection.is_empty();
        let (shown, glide) = self.props_slot.get();
        let target = |shown: bool| if shown { 1.0 } else { 0.0 };
        let glide = if shown == wanted {
            glide
        } else {
            let from = glide.at(target(shown), now);
            let glide = Glide::new(from, now, cx.reduce_motion());
            self.props_slot.set((wanted, glide));
            glide
        };
        if glide.moving(now) {
            window.request_animation_frame();
        }
        glide.at(target(wanted), now)
    }

    /// The bar of tools docked under the canvas.
    pub(super) fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let selecting = !self.link_tool;
        let props = self.props_share(window, cx);
        let slot = (f32::from(window.viewport_size().width) - 2.0 * space::RELATED) / 5.0;
        div()
            .flex()
            .px(px(space::RELATED))
            .bg(self.tokens.chrome)
            .border_t_1()
            .border_color(self.tokens.hairline)
            .child(
                self.tool_button(
                    "phone-tool-select",
                    Face::Tool(Tool::Select),
                    tr!("tools.label.select").into(),
                    selecting,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.link_tool = false;
                    this.linking = None;
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-shape",
                    Face::Icon(IconName::Square),
                    tr!("phone.shape").into(),
                    self.shapes_open,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.shapes_open = !this.shapes_open;
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-link",
                    Face::Tool(Tool::Link),
                    tr!("tools.label.link").into(),
                    self.link_tool,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.link_tool = !this.link_tool;
                    this.linking = None;
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-text",
                    Face::Tool(Tool::Text),
                    tr!("tools.label.text").into(),
                    false,
                )
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.write_new(window, cx)),
                ),
            )
            .when(props > 0.0, |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .w(px(slot * props))
                        .when(props < 1.0, |slot| slot.overflow_hidden())
                        .opacity(props)
                        .child(
                            div().w(px(slot)).flex().child(
                                self.tool_button(
                                    "phone-tool-props",
                                    Face::Icon(IconName::SlidersHorizontal),
                                    tr!("side.properties").into(),
                                    self.props.is_some(),
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        if this.props.take().is_none() {
                                            this.open_props(window, cx);
                                        }
                                        cx.notify();
                                    },
                                )),
                            ),
                        ),
                )
            })
            .into_any_element()
    }

    /// The sheet of the kind's shapes, over the bottom of the canvas.
    pub(super) fn render_shapes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.shapes_open {
            return None;
        }
        let tokens = self.tokens;
        let color = tokens.text_muted;
        let cells = self.placeable().into_iter().enumerate().map(|(i, tool)| {
            ui::plain_button(SharedString::from(format!("phone-place-{i}")))
                .w(px(88.0))
                .px(px(space::INSIDE))
                .h(ui::height(Control::TouchRow))
                .accessibility_label(tool.label())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.place(tool, cx)))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(space::INSIDE))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    crate::tools::paint_glyph(tool, bounds, color, window, cx)
                                },
                            )
                            .size(px(GLYPH)),
                        )
                        .child(
                            div()
                                .text_size(ui::text_size(TextRole::Label))
                                .text_color(tokens.text)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .w_full()
                                .text_center()
                                .child(tool.label()),
                        ),
                )
        });
        Some(
            div()
                .id("phone-shapes")
                .occlude()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .max_h(px(320.0))
                .overflow_y_scroll()
                .p(px(space::RELATED))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(space::TIGHT))
                .bg(tokens.raised)
                .rounded_t(ui::radius(ui::Component::Dialog))
                .shadow(ui::shadow(
                    &tokens,
                    crate::theme::tokens::Elevation::Floating,
                ))
                .children(cells)
                .into_any_element(),
        )
    }
}

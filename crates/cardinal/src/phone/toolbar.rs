//! The bar floating over the bottom of the canvas: select, add a shape, link two shapes, write text; and the sheet of shapes it opens.
//! The properties of the selection open from the row of actions over it, not from this bar.

use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString,
};

use super::board::Board;
use super::look;
use super::sheet::{self, Drawer};
use crate::theme::tokens::{space, Control};
use crate::tools::Tool;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// What a button of the bar shows over its name.
#[derive(Clone, Copy)]
enum Face {
    /// The tool's glyph, drawn as on the desktop's rail.
    Tool(Tool),
    /// One of the phone's own icons, by name.
    Own(&'static str),
}

/// The width of a shape in the sheet, four across a phone.
const CELL: f32 = 84.0;
/// The tallest the sheet of shapes gets before it scrolls.
const SHAPES_MOST: f32 = 380.0;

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
        self.close_shapes(cx);
        self.stop_linking();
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
            .px_0()
            .h_full()
            .rounded(px(look::canvas::TOOL_RADIUS))
            .when(on, |button| button.bg(wash))
            .accessibility_label(label.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(look::canvas::TOOL_GAP))
                    .child(match face {
                        Face::Tool(tool) => canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                crate::tools::paint_glyph(tool, bounds, color, window, cx)
                            },
                        )
                        .size(px(look::canvas::ICON))
                        .into_any_element(),
                        Face::Own(name) => {
                            look::canvas::icon(look::canvas::own(name), color, look::canvas::ICON)
                                .into_any_element()
                        }
                    })
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(look::canvas::TOOL_TEXT))
                            .line_height(px(look::canvas::TOOL_LINE))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color)
                            .child(label),
                    ),
            )
    }

    /// The bar of tools floating over the bottom of the canvas.
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let picking = self.shapes.as_ref().is_some_and(|sheet| !sheet.closing());
        let selecting = !self.link_tool && !picking;
        let bar = look::canvas::float(&self.tokens, look::canvas::DOCK_RADIUS)
            .bg(self.tokens.raised)
            .occlude()
            .w_full()
            .max_w(px(look::canvas::DOCK_MOST))
            .h_full()
            .p(px(space::INSIDE))
            .flex()
            .gap(px(look::canvas::TOOLS_APART))
            .child(
                self.tool_button(
                    "phone-tool-select",
                    Face::Own("select"),
                    tr!("tools.label.select").into(),
                    selecting,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.stop_linking();
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-shape",
                    Face::Own("shape"),
                    tr!("phone.shape").into(),
                    picking,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.props = None;
                    this.stop_linking();
                    this.shapes = Some(Drawer::opening(ui::motion::now(cx), cx.reduce_motion()));
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-link",
                    Face::Own("link"),
                    tr!("tools.label.link").into(),
                    self.link_tool,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_link(cx))),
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
            );
        div()
            .absolute()
            .left(px(space::GROUPS))
            .right(px(space::GROUPS))
            .bottom(px(self.covered.1 - look::canvas::DOCK))
            .h(px(look::canvas::DOCK))
            .flex()
            .justify_center()
            .child(bar)
            .into_any_element()
    }

    /// Lowers the sheet of shapes, and drops it once it is down.
    fn close_shapes(&mut self, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(sheet) = self.shapes.as_mut().filter(|sheet| !sheet.closing()) else {
            return;
        };
        let number = sheet.close(now, reduced);
        let duration = sheet.duration();
        Self::after_shapes_close(duration, number, cx);
    }

    fn after_shapes_close(duration: std::time::Duration, number: u64, cx: &mut Context<Self>) {
        sheet::after_close(
            duration,
            move |this: &Self| this.shapes.as_ref().is_some_and(|sheet| sheet.gone(number)),
            |this, cx| {
                this.shapes = None;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_shapes(&mut self, phase: gpui::TouchPhase, y: f32, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(sheet) = &mut self.shapes else {
            return;
        };
        let closed = sheet.follow(phase, y, now, reduced);
        let duration = sheet.duration();
        match closed {
            Some(number) => Self::after_shapes_close(duration, number, cx),
            None => cx.notify(),
        }
    }

    /// The sheet of the kind's shapes, over the bottom of the canvas.
    pub(super) fn render_shapes(
        &self,
        bottom: gpui::Pixels,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.shapes.as_ref()?;
        let tokens = self.tokens;
        let color = tokens.text_muted;
        let cells: Vec<_> = self
            .placeable()
            .into_iter()
            .enumerate()
            .map(|(i, tool)| {
                ui::plain_button(SharedString::from(format!("phone-place-{i}")))
                    .w(px(CELL))
                    .px(px(space::INSIDE))
                    .h(ui::height(Control::TouchRow))
                    .rounded(px(look::canvas::TOOL_RADIUS))
                    .accessibility_label(tool.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.place(tool, cx)))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(look::canvas::TOOL_GAP))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        crate::tools::paint_glyph(tool, bounds, color, window, cx)
                                    },
                                )
                                .size(px(look::canvas::ICON)),
                            )
                            .child(
                                div()
                                    .text_size(px(look::canvas::LABEL_TEXT))
                                    .line_height(px(look::canvas::LABEL_LINE))
                                    .text_color(tokens.text)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .w_full()
                                    .text_center()
                                    .child(tool.label()),
                            ),
                    )
            })
            .collect();
        let closing = sheet.closing();
        let (offset, scrim) = sheet::sample(sheet, window, cx);
        let panel = div()
            .id("phone-shapes")
            .occlude()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(-offset))
            .pb(bottom + px(space::RELATED))
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .rounded_t(px(look::canvas::DOCK_RADIUS))
            .shadow(look::canvas::sheet_shadow(&tokens))
            .child(sheet.measure())
            .child(sheet::below(tokens.raised))
            .child(sheet::grip(sheet.grasp(), cx.entity(), Self::pull_shapes))
            .child(look::canvas::grab_bar(&tokens))
            .child(look::canvas::sheet_header(
                &tokens,
                tr!("phone.shape"),
                None,
                "phone-shapes-close",
                Self::close_shapes,
                cx,
            ))
            .child(
                div()
                    .id("phone-shapes-list")
                    .max_h(px(SHAPES_MOST))
                    .overflow_y_scroll()
                    .track_scroll(sheet.grasp().content())
                    .px(px(space::GROUPS))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(space::INSIDE))
                    .children(cells),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-shapes-scrim")
                        .absolute()
                        .inset_0()
                        .bg(gpui::black()
                            .opacity(scrim * look::canvas::scrim(&tokens) / sheet::SCRIM))
                        .when(!closing, |scrim| {
                            // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                            scrim.occlude().on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.close_shapes(cx)
                                }),
                            )
                        }),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}

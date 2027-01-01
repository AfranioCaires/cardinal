//! The bar floating over the bottom of the canvas: select, add a shape, link two shapes, write text; and the sheet of shapes it opens.
//! The properties of the selection open from the row of actions over it, not from this bar.

use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString,
    TouchPhase, Window,
};

use super::board::Board;
use super::look;
use super::sheet::{self, Drawer};
use crate::theme::tokens::{space, Control};
use crate::tools::Tool;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The least width of a shape in the sheet: four across a phone.
const CELL: f32 = 84.0;
/// What a cell leaves around its longest word: its border on both sides and a pixel of rounding.
const WORD_ROOM: f32 = 4.0;
/// The share of the sheet still under the edge when it starts to take taps.
const RISEN: f32 = 0.1;
/// The tallest the sheet of shapes gets before it scrolls.
const SHAPES_MOST: f32 = 380.0;

impl Board {
    /// The tools of the diagram's kind offered in the sheet, in the desktop rail's order. The note is left out: it has
    /// its own button in the bar.
    pub(super) fn placeable(&self) -> Vec<Tool> {
        cardinal_editor::place::offered_for(self.doc().diagram.kind)
    }

    /// Adds what `tool` makes where it shows, selects it and closes the sheet. A note, an attribute or a field
    /// opens the keyboard to write it; a note starts blank.
    pub(super) fn place(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_writing(cx);
        self.close_shapes(cx);
        self.stop_linking();
        self.gathering = false;
        if self.doc.read_only {
            return;
        }
        let selected = match self.doc.selection.as_slice() {
            [only] => Some(*only),
            _ => None,
        };
        let mut next = self.doc.diagram.clone();
        let Some(added) = cardinal_editor::place::add(&mut next, tool, selected, self.free_view())
        else {
            return;
        };
        let label = tool.place_label();
        let before = std::mem::replace(&mut self.doc.diagram, next);
        self.doc.touch();
        self.doc.select(vec![added.id]);
        self.doc.field = added.field.map(|i| (added.id, i));
        self.reveal_selection();
        if added.named {
            self.write(Some((before, label)), window, cx);
            return;
        }
        let next = std::mem::replace(&mut self.doc.diagram, before);
        self.doc.commit(&label, next);
        cx.emit(super::board::Edited);
        cx.notify();
    }

    fn tool_button(
        &self,
        id: &'static str,
        icon: &'static str,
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
                    .child(look::canvas::icon(
                        look::canvas::own(icon),
                        color,
                        look::canvas::ICON,
                    ))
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
        let adding = self.shapes.as_ref().is_some_and(|sheet| !sheet.closing());
        let selecting = !self.link_tool && !adding;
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
                    "select",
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
                    "shape",
                    tr!("phone.shape").into(),
                    adding,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_shapes(cx);
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-link",
                    "link",
                    tr!("tools.label.link").into(),
                    self.link_tool,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_link(cx))),
            )
            .child(
                self.tool_button("phone-tool-text", "text", tr!("phone.text").into(), false)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.place(Tool::Text, window, cx)
                    })),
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

    fn toggle_shapes(&mut self, cx: &mut Context<Self>) {
        if self.shapes.as_ref().is_some_and(|sheet| !sheet.closing()) {
            self.close_shapes(cx);
            return;
        }
        self.props = None;
        self.stop_linking();
        self.shapes = Some(Drawer::opening(ui::motion::now(cx), cx.reduce_motion()));
        cx.notify();
    }

    /// Lowers the sheet of shapes, and drops it once it is down.
    pub(super) fn close_shapes(&mut self, cx: &mut Context<Self>) {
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

    fn pull_shapes(&mut self, phase: TouchPhase, y: f32, cx: &mut Context<Self>) {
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
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.shapes.as_ref()?;
        let closing = sheet.closing();
        let (offset, scrim) = sheet::sample(sheet, window, cx);
        let room = f32::from(self.bounds.get().size.width) - 2.0 * space::GROUPS;
        let tools = self.placeable();
        let longest = tools
            .iter()
            .flat_map(|tool| tool.label().split_whitespace())
            .map(|word| {
                let size = look::canvas::LABEL_TEXT;
                super::board::text_width(word, size, FontWeight::NORMAL, window) + WORD_ROOM
            })
            .fold(CELL, f32::max);
        let across = (room / longest).floor().max(1.0);
        let tokens = self.tokens;
        let color = tokens.text_muted;
        let cells: Vec<_> = tools
            .into_iter()
            .enumerate()
            .map(|(i, tool)| {
                ui::plain_button(SharedString::from(format!("phone-place-{i}")))
                    .w(gpui::relative(1.0 / across))
                    .px_0()
                    .py(px(space::INSIDE))
                    .h_auto()
                    .min_h(ui::height(Control::TouchRow))
                    .items_start()
                    .rounded(px(look::canvas::TOOL_RADIUS))
                    .accessibility_label(tool.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        // The second tap of a double one on the button lands on the sheet as it rises.
                        let now = ui::motion::now(cx);
                        let sheet = this.shapes.as_ref();
                        if sheet.is_some_and(|sheet| sheet.hidden(now) < RISEN) {
                            this.place(tool, window, cx)
                        }
                    }))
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
                                    .whitespace_normal()
                                    .line_clamp(2)
                                    .w_full()
                                    .text_center()
                                    .child(tool.label()),
                            ),
                    )
            })
            .collect();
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
                    .items_start()
                    .gap_y(px(space::INSIDE))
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

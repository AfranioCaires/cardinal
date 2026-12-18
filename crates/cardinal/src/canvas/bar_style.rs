use crate::theme::tokens::{inset, space};
use cardinal_core::{Color, Style};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, Rgba, SharedString, Styled};
use gpui_kit_assets::IconName;

use super::format_bar::ColorPop;
use super::offer::Offer;
use crate::inspector::colors::{rgba, swatch, Slot, LOOKS};
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Line widths offered, in diagram units.
const WIDTHS: [f32; 4] = [1.0, 1.5, 2.5, 4.0];

/// Rough width of one button of the style group.
const BUTTON_W: f32 = 42.0;
/// Rough width of the looks button, which shows its name.
const LOOKS_W: f32 = 70.0;

/// Rough width of the style group offering `offer`.
pub(super) fn group_width(offer: &Offer) -> f32 {
    let buttons = [
        offer.fill,
        offer.border,
        offer.line,
        offer.corners.is_some(),
        offer.service.is_some(),
    ];
    buttons.iter().filter(|b| **b).count() as f32 * BUTTON_W + [0.0, LOOKS_W][offer.looks as usize]
}

/// A plain bar button showing `face`, running `act` on click.
fn act_button(
    tokens: &Tokens,
    id: &'static str,
    tip: &'static str,
    face: AnyElement,
    cx: &Context<Workspace>,
    act: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
) -> AnyElement {
    ui::face_button(tokens, id, tip, false)
        .px(px(inset::CONTROL))
        .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
        .child(face)
        .into_any_element()
}

/// A square with sharp or `round` corners, the face of the corners button.
fn corner(tokens: &Tokens, round: bool) -> AnyElement {
    div()
        .size(px(14.0))
        .border_2()
        .border_color(tokens.text)
        .rounded(px([1.0, 5.0][round as usize]))
        .into_any_element()
}

/// A bar button opening the list `which` under the bar, showing `face` and a caret.
pub(super) fn pop_button(
    tokens: &Tokens,
    which: ColorPop,
    open: Option<ColorPop>,
    tip: &'static str,
    face: AnyElement,
    cx: &Context<Workspace>,
) -> AnyElement {
    ui::face_button(
        tokens,
        SharedString::from(format!("fmt-pop-{which:?}")),
        tip,
        open == Some(which),
    )
    .px(px(inset::ICON))
    .gap(px(space::TIGHT))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.format_pop = (open != Some(which)).then_some(which);
        cx.notify();
    }))
    .child(face)
    .child(ui::icon_sized(
        IconName::ChevronDown,
        tokens.text_muted,
        ui::Region::Indicator,
    ))
    .into_any_element()
}

/// A round chip filled with `fill`.
fn dot(tokens: &Tokens, fill: Rgba) -> AnyElement {
    div()
        .size(px(16.0))
        .rounded_full()
        .border_1()
        .border_color(tokens.hairline_strong)
        .bg(fill)
        .into_any_element()
}

fn ring(color: Rgba) -> AnyElement {
    div()
        .size(px(16.0))
        .rounded_full()
        .border_2()
        .border_color(color)
        .into_any_element()
}

/// The room between the strokes drawn on the line weight button.
const WEIGHT_GAP: f32 = 2.0;
/// The room between the dashes drawn on the solid and dashed line samples.
const DASH_GAP: [f32; 2] = [0.0, 3.0];

/// Three strokes of growing weight, the face of the line look button.
fn weights(tokens: &Tokens) -> AnyElement {
    div()
        .w(px(16.0))
        .flex()
        .flex_col()
        .gap(px(WEIGHT_GAP))
        .children([1.0, 2.0, 3.0].map(|h| div().h(px(h)).w_full().bg(tokens.text)))
        .into_any_element()
}

/// A row of option buttons with the one at `on` raised.
fn options(
    tokens: &Tokens,
    id: &str,
    faces: Vec<(SharedString, AnyElement)>,
    on: Option<usize>,
    cx: &Context<Workspace>,
    pick: fn(&mut Workspace, usize, &mut Context<Workspace>),
) -> AnyElement {
    let cells = faces.into_iter().enumerate().map(|(i, (name, face))| {
        ui::face_button(
            tokens,
            SharedString::from(format!("{id}-{i}")),
            name,
            on == Some(i),
        )
        .h(ui::height(ui::Control::Button))
        .min_w(px(34.0))
        .px(px(inset::CONTROL))
        .border_1()
        .border_color([tokens.hairline_strong, tokens.accent][(on == Some(i)) as usize])
        .on_click(cx.listener(move |this, _, _, cx| pick(this, i, cx)))
        .child(face)
    });
    div()
        .flex()
        .gap(px(space::TIGHT))
        .children(cells)
        .into_any_element()
}

impl Workspace {
    /// The buttons of what the selection takes, as `offer` says: fill, border or line color, the pen of lines, looks,
    /// the corners of images and the service of a system design shape.
    pub(super) fn style_buttons(
        &self,
        tokens: &Tokens,
        style: &Style,
        offer: &Offer,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let open = self.format_pop;
        let border = style.border.map_or(tokens.ink, rgba);
        let mut out = Vec::new();
        if offer.fill {
            out.push(pop_button(
                tokens,
                ColorPop::Fill,
                open,
                Slot::Fill.label(false),
                dot(tokens, style.fill.map_or(tokens.shape_fill, rgba)),
                cx,
            ));
        }
        if offer.border {
            out.push(pop_button(
                tokens,
                ColorPop::Border,
                open,
                Slot::Border.label(offer.line),
                ring(border),
                cx,
            ));
        }
        if offer.line {
            out.push(pop_button(
                tokens,
                ColorPop::Line,
                open,
                tr!("canvas.format.line"),
                weights(tokens),
                cx,
            ));
        }
        if offer.looks {
            let looks = div()
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(tr!("menu.looks"))
                .into_any_element();
            out.push(pop_button(
                tokens,
                ColorPop::Looks,
                open,
                tr!("menu.looks"),
                looks,
                cx,
            ));
        }
        if let Some(round) = offer.corners {
            out.push(act_button(
                tokens,
                "fmt-corners",
                tr!("canvas.format.corners"),
                corner(tokens, round),
                cx,
                move |this, cx| this.round_corners(!round, cx),
            ));
        }
        if let Some(id) = offer.service {
            out.push(act_button(
                tokens,
                "fmt-service",
                tr!("inspector.service_pick"),
                ui::icon_sized(IconName::Server, tokens.text, ui::Region::Toolbar)
                    .into_any_element(),
                cx,
                move |this, cx| this.pick_service(id, cx),
            ));
        }
        out
    }

    /// Rounds the corners of every selected image when `round`, else makes them sharp, as one undoable edit.
    pub(crate) fn round_corners(&mut self, round: bool, cx: &mut Context<Self>) {
        let Some(ids) = self.doc().map(|d| d.selection.clone()) else {
            return;
        };
        self.edit_doc(tr!("inspector.edit.look"), cx, move |diagram| {
            for id in &ids {
                let Some(element) = diagram.get_mut(*id) else {
                    continue;
                };
                element.style.corner_radius = None;
                cardinal_core::extra::set_rounded(&mut element.extra, round);
            }
        });
    }

    /// The list `which` opens under the bar for the selection styled `style`, or `None` when it is a text list.
    pub(super) fn style_pop(
        &self,
        tokens: &Tokens,
        which: ColorPop,
        style: &Style,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let slot_row = |slot: Slot| {
            let cells = std::iter::once(None)
                .chain(slot.palette().iter().copied().map(Some))
                .enumerate()
                .map(|(i, c): (usize, Option<Color>)| {
                    swatch(
                        tokens,
                        format!("fmt-{slot:?}-{i}"),
                        c,
                        None,
                        c == slot.get(style),
                        18.0,
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_color(slot, c, cx)))
                    .into_any_element()
                });
            div()
                .flex()
                .gap(px(space::TIGHT))
                .children(cells)
                .into_any_element()
        };
        match which {
            ColorPop::Fill => Some(slot_row(Slot::Fill)),
            ColorPop::Border => Some(slot_row(Slot::Border)),
            ColorPop::Looks => {
                let cells = std::iter::once(None)
                    .chain(LOOKS.iter().copied().map(Some))
                    .enumerate()
                    .map(|(i, look)| {
                        let on = match look {
                            Some(look) => {
                                (Some(look.0), Some(look.1)) == (style.fill, style.border)
                            }
                            None => style.fill.is_none() && style.border.is_none(),
                        };
                        swatch(
                            tokens,
                            format!("fmt-look-{i}"),
                            look.map(|l| l.0),
                            look.map(|l| l.1),
                            on,
                            18.0,
                            true,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_look(look, cx)))
                        .into_any_element()
                    });
                Some(
                    div()
                        .flex()
                        .gap(px(space::TIGHT))
                        .children(cells)
                        .into_any_element(),
                )
            }
            ColorPop::Line => Some(self.line_pop(tokens, cx)),
            ColorPop::Text | ColorPop::Highlight => None,
        }
    }

    /// Width, dash and arrow choices for the selected lines, showing those of the first.
    fn line_pop(&self, tokens: &Tokens, cx: &Context<Self>) -> AnyElement {
        let first = self
            .doc()
            .and_then(|d| d.selection.iter().find_map(|id| d.diagram.get(*id)?.line()))
            .cloned();
        let width = first.as_ref().map_or(1.0, |l| l.width);
        let dashed = first.as_ref().is_some_and(|l| l.dashed);
        let arrow = first.as_ref().is_some_and(|l| l.line_end.arrow);
        let on_width = WIDTHS.iter().position(|w| (w - width).abs() < 0.01);
        let bars = WIDTHS
            .iter()
            .map(|w| {
                let bar = div()
                    .w(px(20.0))
                    .h(px(w.max(1.0)))
                    .bg(tokens.text)
                    .into_any_element();
                (
                    SharedString::from(format!("{} {w}", tr!("canvas.format.width"))),
                    bar,
                )
            })
            .collect();
        let dash = |gap: bool| {
            div()
                .flex()
                .gap(px(DASH_GAP[gap as usize]))
                .children((0..[1, 3][gap as usize]).map(|_| {
                    div()
                        .w(px([20.0, 5.0][gap as usize]))
                        .h(px(1.5))
                        .bg(tokens.text)
                }))
                .into_any_element()
        };
        let label = |s: &'static str| {
            div()
                .w(px(52.0))
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(s)
        };
        let ends = vec![
            (
                SharedString::from(tr!("canvas.format.arrow_none")),
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child("—")
                    .into_any_element(),
            ),
            (
                SharedString::from(tr!("canvas.format.arrow_end")),
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child("→")
                    .into_any_element(),
            ),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(label(tr!("canvas.format.width")))
                    .child(options(
                        tokens,
                        "fmt-width",
                        bars,
                        on_width,
                        cx,
                        |this, i, cx| this.edit_lines(cx, move |l| l.width = WIDTHS[i]),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(label(tr!("canvas.format.dash")))
                    .child(options(
                        tokens,
                        "fmt-dash",
                        vec![
                            (
                                SharedString::from(tr!("canvas.format.dash_solid")),
                                dash(false),
                            ),
                            (
                                SharedString::from(tr!("canvas.format.dash_dashed")),
                                dash(true),
                            ),
                        ],
                        Some(dashed as usize),
                        cx,
                        |this, i, cx| this.edit_lines(cx, move |l| l.dashed = i == 1),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(label(tr!("canvas.format.arrow")))
                    .child(options(
                        tokens,
                        "fmt-arrow",
                        ends,
                        Some(arrow as usize),
                        cx,
                        |this, i, cx| this.edit_lines(cx, move |l| l.line_end.arrow = i == 1),
                    )),
            )
            .into_any_element()
    }

    /// Runs `apply` on every selected line, as one undoable edit.
    fn edit_lines(
        &mut self,
        cx: &mut Context<Self>,
        apply: impl Fn(&mut cardinal_core::Line) + 'static,
    ) {
        let Some(ids) = self.doc().map(|d| d.selection.clone()) else {
            return;
        };
        self.edit_doc(tr!("canvas.format.line"), cx, move |diagram| {
            for id in &ids {
                if let Some(line) = diagram.get_mut(*id).and_then(|e| e.line_mut()) {
                    apply(line);
                }
            }
        });
    }
}

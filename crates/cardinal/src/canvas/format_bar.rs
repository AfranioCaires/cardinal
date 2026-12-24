use crate::theme::tokens::{inset, space};
use cardinal_core::layout::drawn_bounds;
use cardinal_core::{rgb, Color, Flag, TextAlign};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, MouseButton, SharedString, Styled};
use gpui_kit_assets::IconName;

use super::bar_style::pop_button;
use crate::inspector::colors::rgba;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::{Drag, TextLook, Workspace};

/// Text colors offered after the theme's own.
pub(crate) const TEXT_COLORS: [Color; 7] = [
    rgb(0x1a1a1a),
    rgb(0x6c8ebf),
    rgb(0x82b366),
    rgb(0xd79b00),
    rgb(0xb85450),
    rgb(0x9673a6),
    rgb(0x888888),
];

/// Highlighter colors.
pub(crate) const HIGHLIGHTS: [Color; 5] = [
    rgb(0xfff2a8),
    rgb(0xc9f2c7),
    rgb(0xcfe3ff),
    rgb(0xffd6d1),
    rgb(0xe8d9f5),
];

/// Which list is open under the format bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColorPop {
    Fill,
    /// The border of a shape or the color of a line.
    Border,
    /// The ready-made looks.
    Looks,
    /// Width, dash and arrow of a line.
    Line,
    Text,
    Highlight,
}

const BAR_H: f32 = 34.0;
/// Room left between the selection and the bar, enough to keep the link port above a shape clickable.
const BAR_GAP: f32 = 32.0;

/// A thin divider between groups of buttons.
fn divider(tokens: &Tokens) -> AnyElement {
    div()
        .w(px(1.0))
        .h(px(18.0))
        .mx(px(space::TIGHT))
        .bg(tokens.hairline)
        .into_any_element()
}

/// The bold, italic, underline and strikethrough toggles showing `look`, with element ids that start with `prefix`.
pub(crate) fn flag_buttons(
    tokens: &Tokens,
    prefix: &str,
    look: &TextLook,
    cx: &Context<Workspace>,
) -> Vec<AnyElement> {
    let flags = [
        (
            Flag::Bold,
            IconName::Bold,
            look.bold,
            tr!("canvas.format.bold"),
        ),
        (
            Flag::Italic,
            IconName::Italic,
            look.italic,
            tr!("canvas.format.italic"),
        ),
        (
            Flag::Underline,
            IconName::Underline,
            look.underline,
            tr!("canvas.format.underline"),
        ),
        (
            Flag::Strike,
            IconName::Strikethrough,
            look.strike,
            tr!("canvas.format.strike"),
        ),
    ];
    flags
        .into_iter()
        .map(|(flag, icon, on, tip)| {
            ui::icon_button(
                tokens,
                SharedString::from(format!("{prefix}-{flag:?}")),
                icon,
                on,
            )
            .tooltip(tip)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_format(flag, cx)))
            .into_any_element()
        })
        .collect()
}

/// A row of color swatches: the theme's own color first, then `colors`. Picking one colors the text, or with
/// `highlight` paints behind it.
pub(crate) fn swatches(
    tokens: &Tokens,
    prefix: &str,
    colors: &[Color],
    current: Option<Color>,
    highlight: bool,
    cx: &Context<Workspace>,
) -> AnyElement {
    let swatch = crate::inspector::colors::swatch;
    let theme = swatch(
        tokens,
        format!("{prefix}-none"),
        None,
        None,
        current.is_none(),
        18.0,
        false,
    )
    .tooltip(tr!("canvas.format.theme_color"))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.format_pop = None;
        this.format_color(None, highlight, cx)
    }));
    let picks = colors.iter().enumerate().map(|(i, &color)| {
        swatch(
            tokens,
            format!("{prefix}-{i}"),
            Some(color),
            None,
            current == Some(color),
            18.0,
            false,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.format_pop = None;
            this.format_color(Some(color), highlight, cx)
        }))
        .into_any_element()
    });
    div()
        .flex()
        .gap(px(space::TIGHT))
        .child(theme)
        .children(picks)
        .into_any_element()
}

/// The size buttons around the current size: smaller, the size, bigger.
pub(crate) fn size_buttons(
    tokens: &Tokens,
    prefix: &str,
    look: &TextLook,
    cx: &Context<Workspace>,
) -> Vec<AnyElement> {
    let step = |up: bool, icon: IconName, tip: &'static str| {
        ui::icon_button(
            tokens,
            SharedString::from(format!("{prefix}-size-{up}")),
            icon,
            false,
        )
        .tooltip(tip)
        .on_click(cx.listener(move |this, _, _, cx| this.step_font_size(up, cx)))
        .into_any_element()
    };
    vec![
        step(false, IconName::AArrowDown, tr!("canvas.format.smaller")),
        div()
            .min_w(px(22.0))
            .text_size(ui::text_size(ui::TextRole::Control))
            .text_color(tokens.text_muted)
            .flex()
            .justify_center()
            .child(SharedString::from(format!("{}", look.size.round())))
            .into_any_element(),
        step(true, IconName::AArrowUp, tr!("canvas.format.bigger")),
    ]
}

/// The left, center and right buttons, with the current alignment of `look` raised, then the wrap toggle.
pub(crate) fn align_buttons(
    tokens: &Tokens,
    prefix: &str,
    look: &TextLook,
    cx: &Context<Workspace>,
) -> Vec<AnyElement> {
    let options = [
        (
            TextAlign::Left,
            IconName::TextAlignStart,
            tr!("canvas.format.align_left"),
        ),
        (
            TextAlign::Center,
            IconName::TextAlignCenter,
            tr!("canvas.format.align_center"),
        ),
        (
            TextAlign::Right,
            IconName::TextAlignEnd,
            tr!("canvas.format.align_right"),
        ),
    ];
    let wrap = look.wrap;
    let wrap_button = ui::icon_button(
        tokens,
        SharedString::from(format!("{prefix}-wrap")),
        IconName::TextWrap,
        wrap,
    )
    .tooltip(tr!("canvas.format.wrap"))
    .on_click(cx.listener(move |this, _, _, cx| this.set_text_wrap(!wrap, cx)))
    .into_any_element();
    options
        .into_iter()
        .map(|(align, icon, tip)| {
            ui::icon_button(
                tokens,
                SharedString::from(format!("{prefix}-{align:?}")),
                icon,
                look.align == Some(align),
            )
            .tooltip(tip)
            .on_click(cx.listener(move |this, _, _, cx| this.set_text_align(align, cx)))
            .into_any_element()
        })
        .chain([wrap_button])
        .collect()
}

/// The button that takes the stretch styles off.
pub(crate) fn clear_button(tokens: &Tokens, prefix: &str, cx: &Context<Workspace>) -> AnyElement {
    ui::icon_button(
        tokens,
        SharedString::from(format!("{prefix}-clear")),
        IconName::RemoveFormatting,
        false,
    )
    .tooltip(tr!("canvas.format.clear"))
    .on_click(cx.listener(|this, _, _, cx| this.clear_format(cx)))
    .into_any_element()
}

impl Workspace {
    /// The quick formatting bar floating over the selection, with the list under it when one is open.
    ///
    /// It shows while nothing is being dragged, above the selection or below it when there is no room above: what
    /// every selected element takes first (see [`super::offer::Offer`]), then the text controls when the selection
    /// has text to format. A selection with neither gets no bar.
    pub(crate) fn render_format_bar(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !matches!(self.drag, Drag::None) {
            return Vec::new();
        }
        let Some((style, _)) = self.selection_style() else {
            return Vec::new();
        };
        let Some(offer) = self.quick_offer() else {
            return Vec::new();
        };
        let look = self.text_look(cx);
        if !offer.any() && look.is_none() {
            return Vec::new();
        }
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let Some(rect) = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .map(drawn_bounds)
            .reduce(|a, b| a.union(&b))
        else {
            return Vec::new();
        };
        let bounds = self.canvas_bounds.get();
        let (cw, ch) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let (x0, y0) = (doc.ox + rect.x * doc.zoom, doc.oy + rect.y * doc.zoom);
        let (x1, y1) = (
            doc.ox + rect.right() * doc.zoom,
            doc.oy + rect.bottom() * doc.zoom,
        );
        if x1 < 0.0 || y1 < 0.0 || x0 > cw || y0 > ch {
            return Vec::new();
        }
        let text_w = look
            .as_ref()
            .map_or(0.0, |l| [330.0, 455.0][l.alignable as usize]);
        let measured = self.format_bar_width.get();
        let width = if measured > 0.0 {
            measured
        } else {
            super::bar_style::group_width(&offer) + text_w
        };
        let x = ((x0 + x1) / 2.0 - width / 2.0).clamp(8.0, (cw - width - 8.0).max(8.0));
        let above = y0 - BAR_GAP - BAR_H;
        let y = if above >= 8.0 {
            above
        } else {
            (y1 + BAR_GAP).min(ch - BAR_H - 8.0)
        };
        let pop = self.format_pop;
        let mut row = self.style_buttons(tokens, &style, &offer, cx);
        if let Some(look) = &look {
            if !row.is_empty() {
                row.push(divider(tokens));
            }
            row.extend(flag_buttons(tokens, "fmt", look, cx));
            let tint = look.color.map(rgba).unwrap_or(tokens.text);
            row.push(divider(tokens));
            row.push(pop_button(
                tokens,
                ColorPop::Text,
                pop,
                tr!("canvas.format.color"),
                ui::icon_sized(IconName::Baseline, tint, ui::Region::Toolbar).into_any_element(),
                cx,
            ));
            row.push(pop_button(
                tokens,
                ColorPop::Highlight,
                pop,
                tr!("canvas.format.highlight"),
                ui::icon_sized(
                    IconName::Highlighter,
                    tokens.text_muted,
                    ui::Region::Toolbar,
                )
                .into_any_element(),
                cx,
            ));
            row.push(divider(tokens));
            row.extend(size_buttons(tokens, "fmt", look, cx));
            if look.alignable {
                row.push(divider(tokens));
                row.extend(align_buttons(tokens, "fmt", look, cx));
            }
            row.push(divider(tokens));
            row.push(clear_button(tokens, "fmt", cx));
        }
        let shell = |d: gpui::Div| {
            d.absolute()
                .left(px(x))
                .rounded(ui::radius(ui::Component::Control))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline_strong)
                .shadow(ui::shadow(tokens, ui::Elevation::Floating))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let width_cell = self.format_bar_width.clone();
        let entity = cx.entity();
        let mut out = vec![shell(div())
            .id("format-bar")
            .top(px(y))
            .h(px(BAR_H))
            .px(px(inset::POPOVER))
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .children(row)
            .child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        let width = f32::from(bounds.size.width);
                        if (width_cell.replace(width) - width).abs() > 0.5 {
                            cx.defer(move |cx| entity.update(cx, |_, cx| cx.notify()));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()];
        let list = pop.and_then(|which| {
            let text = |colors: &[Color], current, highlight| {
                swatches(tokens, "fmt-sw", colors, current, highlight, cx)
            };
            match which {
                ColorPop::Text => Some(text(&TEXT_COLORS, look.as_ref()?.color, false)),
                ColorPop::Highlight => look.as_ref().map(|_| text(&HIGHLIGHTS, None, true)),
                _ => self.style_pop(tokens, which, &style, cx),
            }
        });
        if let Some(list) = list {
            out.push(
                shell(div())
                    .top(px(y + BAR_H + 4.0))
                    .p(px(inset::CONTROL))
                    .child(list)
                    .into_any_element(),
            );
        }
        out
    }
}

use cardinal_core::layout::drawn_bounds;
use cardinal_core::{Color, Flag, TextAlign};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, MouseButton, SharedString, Styled};
use gpui_kit_assets::IconName;

use super::bar_style::pop_button;
use crate::inspector::colors::rgba;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::{Drag, TextLook, Workspace};

const fn hex(v: u32) -> Color {
    Color((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

/// Text colors offered after the theme's own.
pub(crate) const TEXT_COLORS: [Color; 7] = [
    hex(0x1a1a1a),
    hex(0x6c8ebf),
    hex(0x82b366),
    hex(0xd79b00),
    hex(0xb85450),
    hex(0x9673a6),
    hex(0x888888),
];

/// Highlighter colors.
pub(crate) const HIGHLIGHTS: [Color; 5] = [
    hex(0xfff2a8),
    hex(0xc9f2c7),
    hex(0xcfe3ff),
    hex(0xffd6d1),
    hex(0xe8d9f5),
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
const BAR_GAP: f32 = 30.0;

/// A thin divider between groups of buttons.
fn divider(t: &Tokens) -> AnyElement {
    div()
        .w(px(1.0))
        .h(px(18.0))
        .mx(px(3.0))
        .bg(t.hairline)
        .into_any_element()
}

/// The bold, italic, underline and strikethrough toggles showing `look`, with element ids that start with `prefix`.
pub(crate) fn flag_buttons(
    t: &Tokens,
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
                t,
                SharedString::from(format!("{prefix}-{flag:?}")),
                icon,
                on,
            )
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_format(flag, cx)))
            .into_any_element()
        })
        .collect()
}

/// A row of color swatches: the theme's own color first, then `colors`. Picking one colors the text, or with
/// `highlight` paints behind it.
pub(crate) fn swatches(
    t: &Tokens,
    prefix: &str,
    colors: &[Color],
    current: Option<Color>,
    highlight: bool,
    cx: &Context<Workspace>,
) -> AnyElement {
    let hov = t.hover;
    let cell = |id: SharedString| {
        div()
            .id(id)
            .size(px(20.0))
            .flex_none()
            .rounded(px(4.0))
            .border_1()
            .border_color(t.hairline_strong)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
    };
    let theme = cell(SharedString::from(format!("{prefix}-none")))
        .bg(t.sheet)
        .hover(move |s| s.bg(hov))
        .when(current.is_none(), |d| d.border_2().border_color(t.accent))
        .tooltip(|w, cx| {
            gpui_component::tooltip::Tooltip::new(tr!("canvas.format.theme_color")).build(w, cx)
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.format_pop = None;
            this.format_color(None, highlight, cx)
        }))
        .child(ui::icon(IconName::X, t.text_muted, 11.0));
    let picks = colors.iter().enumerate().map(|(i, &c)| {
        cell(SharedString::from(format!("{prefix}-{i}")))
            .bg(rgba(c))
            .when(current == Some(c), |d| d.border_2().border_color(t.accent))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.format_pop = None;
                this.format_color(Some(c), highlight, cx)
            }))
            .into_any_element()
    });
    div()
        .flex()
        .gap(px(5.0))
        .child(theme)
        .children(picks)
        .into_any_element()
}

/// The size buttons around the current size: smaller, the size, bigger.
pub(crate) fn size_buttons(
    t: &Tokens,
    prefix: &str,
    look: &TextLook,
    cx: &Context<Workspace>,
) -> Vec<AnyElement> {
    let step = |up: bool, icon: IconName, tip: &'static str| {
        ui::icon_button(
            t,
            SharedString::from(format!("{prefix}-size-{up}")),
            icon,
            false,
        )
        .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
        .on_click(cx.listener(move |this, _, _, cx| this.step_font_size(up, cx)))
        .into_any_element()
    };
    vec![
        step(false, IconName::AArrowDown, tr!("canvas.format.smaller")),
        div()
            .min_w(px(22.0))
            .text_size(px(12.0))
            .text_color(t.text_muted)
            .flex()
            .justify_center()
            .child(SharedString::from(format!("{}", look.size.round())))
            .into_any_element(),
        step(true, IconName::AArrowUp, tr!("canvas.format.bigger")),
    ]
}

/// The left, center and right buttons, with the current alignment of `look` raised.
pub(crate) fn align_buttons(
    t: &Tokens,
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
    options
        .into_iter()
        .map(|(a, icon, tip)| {
            ui::icon_button(
                t,
                SharedString::from(format!("{prefix}-{a:?}")),
                icon,
                look.align == Some(a),
            )
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.set_text_align(a, cx)))
            .into_any_element()
        })
        .collect()
}

/// The button that takes the stretch styles off.
pub(crate) fn clear_button(t: &Tokens, prefix: &str, cx: &Context<Workspace>) -> AnyElement {
    ui::icon_button(
        t,
        SharedString::from(format!("{prefix}-clear")),
        IconName::RemoveFormatting,
        false,
    )
    .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new(tr!("canvas.format.clear")).build(w, cx))
    .on_click(cx.listener(|this, _, _, cx| this.clear_format(cx)))
    .into_any_element()
}

impl Workspace {
    /// The quick formatting bar floating over the selection, with the list under it when one is open.
    ///
    /// It shows for any selection while nothing is being dragged, above the selection or below it when there is
    /// no room above: colors and looks first, then the text controls when the selection has text to format.
    pub(crate) fn render_format_bar(&self, t: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !matches!(self.drag, Drag::None) {
            return Vec::new();
        }
        let Some((style, line)) = self.selection_style() else {
            return Vec::new();
        };
        let look = self.text_look(cx);
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let Some(r) = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .map(drawn_bounds)
            .reduce(|a, b| a.union(&b))
        else {
            return Vec::new();
        };
        let b = self.canvas_bounds.get();
        let (cw, ch) = (f32::from(b.size.width), f32::from(b.size.height));
        let (x0, y0) = (doc.ox + r.x * doc.zoom, doc.oy + r.y * doc.zoom);
        let (x1, y1) = (
            doc.ox + r.right() * doc.zoom,
            doc.oy + r.bottom() * doc.zoom,
        );
        if x1 < 0.0 || y1 < 0.0 || x0 > cw || y0 > ch {
            return Vec::new();
        }
        let text_w = look
            .as_ref()
            .map_or(0.0, |l| [330.0, 425.0][l.alignable as usize]);
        let width = super::bar_style::group_width(line) + text_w;
        let x = ((x0 + x1) / 2.0 - width / 2.0).clamp(8.0, (cw - width - 8.0).max(8.0));
        let above = y0 - BAR_GAP - BAR_H;
        let y = if above >= 8.0 {
            above
        } else {
            (y1 + BAR_GAP).min(ch - BAR_H - 8.0)
        };
        let pop = self.format_pop;
        let mut row = self.style_buttons(t, &style, line, cx);
        if let Some(look) = &look {
            row.push(divider(t));
            row.extend(flag_buttons(t, "fmt", look, cx));
            let tint = look.color.map(rgba).unwrap_or(t.text);
            row.push(divider(t));
            row.push(pop_button(
                t,
                ColorPop::Text,
                pop,
                tr!("canvas.format.color"),
                ui::icon(IconName::Baseline, tint, 15.0).into_any_element(),
                cx,
            ));
            row.push(pop_button(
                t,
                ColorPop::Highlight,
                pop,
                tr!("canvas.format.highlight"),
                ui::icon(IconName::Highlighter, t.text_muted, 15.0).into_any_element(),
                cx,
            ));
            row.push(divider(t));
            row.extend(size_buttons(t, "fmt", look, cx));
            if look.alignable {
                row.push(divider(t));
                row.extend(align_buttons(t, "fmt", look, cx));
            }
            row.push(divider(t));
            row.push(clear_button(t, "fmt", cx));
        }
        let shell = |d: gpui::Div| {
            d.absolute()
                .left(px(x))
                .rounded(px(8.0))
                .bg(t.raised)
                .border_1()
                .border_color(t.hairline_strong)
                .shadow_md()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let mut out = vec![shell(div())
            .id("format-bar")
            .top(px(y))
            .h(px(BAR_H))
            .px(px(3.0))
            .flex()
            .items_center()
            .gap(px(1.0))
            .children(row)
            .into_any_element()];
        let list = pop.and_then(|which| {
            let text = |colors: &[Color], current, highlight| {
                swatches(t, "fmt-sw", colors, current, highlight, cx)
            };
            match which {
                ColorPop::Text => Some(text(&TEXT_COLORS, look.as_ref()?.color, false)),
                ColorPop::Highlight => look.as_ref().map(|_| text(&HIGHLIGHTS, None, true)),
                _ => self.style_pop(t, which, &style, cx),
            }
        });
        if let Some(list) = list {
            out.push(
                shell(div())
                    .top(px(y + BAR_H + 4.0))
                    .p(px(8.0))
                    .child(list)
                    .into_any_element(),
            );
        }
        out
    }
}

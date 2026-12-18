use crate::theme::tokens::optical;
use crate::ui;
use cardinal_core::{Color, Style};
use gpui::{div, prelude::*, px, Context, Rgba, SharedString, Styled};
use gpui_component::button::Button;

use crate::theme::Tokens;
use crate::workspace::Workspace;

const fn hex(v: u32) -> Color {
    Color((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

/// Ready-made looks as fill, border and text, the same pairs draw.io offers.
pub(crate) const LOOKS: [(Color, Color, Color); 8] = [
    (hex(0xdae8fc), hex(0x6c8ebf), hex(0x1a1a1a)),
    (hex(0xd5e8d4), hex(0x82b366), hex(0x1a1a1a)),
    (hex(0xffe6cc), hex(0xd79b00), hex(0x1a1a1a)),
    (hex(0xfff2cc), hex(0xd6b656), hex(0x1a1a1a)),
    (hex(0xf8cecc), hex(0xb85450), hex(0x1a1a1a)),
    (hex(0xe1d5e7), hex(0x9673a6), hex(0x1a1a1a)),
    (hex(0xf5f5f5), hex(0x666666), hex(0x333333)),
    (hex(0x232f3e), hex(0x232f3e), hex(0xffffff)),
];

const FILLS: [Color; 8] = [
    LOOKS[0].0, LOOKS[1].0, LOOKS[2].0, LOOKS[3].0, LOOKS[4].0, LOOKS[5].0, LOOKS[6].0, LOOKS[7].0,
];

const INKS: [Color; 8] = [
    hex(0x1a1a1a),
    hex(0x6c8ebf),
    hex(0x82b366),
    hex(0xd79b00),
    hex(0xb85450),
    hex(0x9673a6),
    hex(0x666666),
    hex(0xffffff),
];

/// One color of an element's style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    Fill,
    Border,
    Text,
}

impl Slot {
    /// The slots a shape has; a line only has [`Slot::Border`] (its stroke) and [`Slot::Text`].
    pub(crate) fn of(line: bool) -> &'static [Slot] {
        if line {
            &[Slot::Border, Slot::Text]
        } else {
            &[Slot::Fill, Slot::Border, Slot::Text]
        }
    }

    pub(crate) fn get(self, style: &Style) -> Option<Color> {
        match self {
            Slot::Fill => style.fill,
            Slot::Border => style.border,
            Slot::Text => style.text_color,
        }
    }

    fn set(self, style: &mut Style, color: Option<Color>) {
        match self {
            Slot::Fill => style.fill = color,
            Slot::Border => style.border = color,
            Slot::Text => style.text_color = color,
        }
    }

    /// The color an element that leaves this slot unset is drawn with; `line` tells a line's stroke from an outline.
    pub(crate) fn drawn(self, line: bool, tokens: &crate::theme::Tokens) -> Color {
        let color = match self {
            Slot::Fill => tokens.shape_fill,
            Slot::Border if line => tokens.edge,
            Slot::Border | Slot::Text => tokens.ink,
        };
        let channel = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        Color(channel(color.r), channel(color.g), channel(color.b), 255)
    }

    /// The colors offered for this slot, after the theme default.
    pub(crate) fn palette(self) -> &'static [Color] {
        match self {
            Slot::Fill => &FILLS,
            Slot::Border | Slot::Text => &INKS,
        }
    }

    /// The name of the slot; the border of a line is its line color.
    pub(crate) fn label(self, line: bool) -> &'static str {
        match self {
            Slot::Fill => cardinal_i18n::tr!("inspector.color_fill"),
            Slot::Border if line => cardinal_i18n::tr!("inspector.color_line"),
            Slot::Border => cardinal_i18n::tr!("inspector.color_border"),
            Slot::Text => cardinal_i18n::tr!("inspector.color_text"),
        }
    }
}

/// `color` as `#RRGGBB`.
pub(crate) fn to_hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2)
}

/// `color` as the kit's color type.
pub(crate) fn hsla(color: Color) -> gpui::Hsla {
    rgba(color).into()
}

/// The opaque color closest to `color`.
pub(crate) fn from_hsla(color: gpui::Hsla) -> Color {
    let rgba = Rgba::from(color);
    let channel = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    Color(channel(rgba.r), channel(rgba.g), channel(rgba.b), 255)
}

pub(crate) fn rgba(color: Color) -> Rgba {
    gpui::rgb(u32::from(color.0) << 16 | u32::from(color.1) << 8 | u32::from(color.2))
}

/// A color swatch of `size` pixels: round when `round`, a rounded square otherwise.
///
/// `fill` is drawn inside an outline of `edge`; `None` is the theme default, shown crossed out. `on` rings it in the
/// accent. It is a kit button named after its color, so Tab reaches it and Enter or Space picks it.
pub(crate) fn swatch(
    tokens: &Tokens,
    id: impl Into<gpui::ElementId>,
    fill: Option<Color>,
    edge: Option<Color>,
    on: bool,
    size: f32,
    round: bool,
) -> Button {
    let accent = tokens.accent;
    let radius = if round { size / 2.0 } else { 5.0 };
    let face = div()
        .size(px(size))
        .rounded(px(radius))
        .flex()
        .items_center()
        .justify_center()
        .border_color(edge.map_or(tokens.hairline_strong, rgba))
        .when(edge.is_some(), |d| d.border_2())
        .when(edge.is_none(), |d| d.border_1())
        .when_some(fill, |d, c| d.bg(rgba(c)))
        .when(fill.is_none() && edge.is_none(), |d| {
            d.child(crate::ui::icon_sized(
                gpui_kit_assets::IconName::X,
                tokens.text_muted,
                crate::ui::Region::Indicator,
            ))
        });
    let name = fill.or(edge).map_or_else(
        || cardinal_i18n::tr!("inspector.color_default").to_string(),
        to_hex,
    );
    let name = SharedString::from(name);
    ui::plain_button(id)
        .accessibility_label(name.clone())
        .tooltip(name)
        .p(px(optical::SWATCH_RING))
        .rounded(px(radius + optical::SWATCH_RING))
        .border_1()
        .border_color(if on {
            accent
        } else {
            gpui::transparent_black().into()
        })
        .child(face)
}

impl Workspace {
    /// The style of the first selected element and whether it is a line, or `None` without a selection.
    pub(crate) fn selection_style(&self) -> Option<(Style, bool)> {
        let doc = self.doc()?;
        let element = doc.selection.iter().find_map(|id| doc.diagram.get(*id))?;
        Some((element.style.clone(), element.line().is_some()))
    }

    /// Runs `change` on the style of every selected element, as one undoable edit.
    fn restyle(&mut self, cx: &mut Context<Self>, change: impl Fn(&mut Style) + 'static) {
        let Some(ids) = self.doc().map(|d| d.selection.clone()) else {
            return;
        };
        self.edit_doc(
            cardinal_i18n::tr!("inspector.edit.colors"),
            cx,
            move |diagram| {
                for id in &ids {
                    if let Some(element) = diagram.get_mut(*id) {
                        change(&mut element.style);
                    }
                }
            },
        );
    }

    /// Sets one color of the selection from the color picker. A drag across the picker is one undo step.
    pub(crate) fn pick_color(&mut self, slot: Slot, color: Color, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        let key = format!("color:{slot:?}:{ids:?}");
        doc.edit_coalesced(
            &key,
            cardinal_i18n::tr!("inspector.edit.colors"),
            |diagram| {
                for id in &ids {
                    if let Some(element) = diagram.get_mut(*id) {
                        slot.set(&mut element.style, Some(color));
                    }
                }
            },
        );
        cx.notify();
    }

    /// Sets one color of the selection; `None` returns it to the theme default.
    pub(crate) fn set_color(&mut self, slot: Slot, color: Option<Color>, cx: &mut Context<Self>) {
        self.restyle(cx, move |s| slot.set(s, color));
    }

    /// Applies a ready-made look to the selection; `None` returns every color to the theme default.
    pub(crate) fn set_look(&mut self, look: Option<(Color, Color, Color)>, cx: &mut Context<Self>) {
        self.restyle(cx, move |s| {
            s.fill = look.map(|l| l.0);
            s.border = look.map(|l| l.1);
            s.text_color = look.map(|l| l.2);
        });
    }
}

//! The type, sizes and controls of the phone's approved screens, one place for every screen to take them from. The
//! desktop's scale (`theme::tokens`) is drawn for a pointer and a dense window; the phone's is a step larger.

/// The canvas screen and its sheets.
pub(super) mod canvas;
/// The pages of a document and the slides while they are read or shown.
pub(super) mod reader;

use gpui::{
    div, point, prelude::*, px, svg, AnyElement, App, BoxShadow, Div, ElementId, FontWeight, Hsla,
    Rgba, SharedString, StyledText,
};
use gpui_component::button::Button;
use gpui_component::tab::{RaisedSegment, SegmentedStyle};
use gpui_kit_assets::IconName;

use super::TAP;
use crate::render::scene::mix;
use crate::settings::Accessibility;
use crate::theme::tokens::{optical, space, Component, Control};
use crate::theme::{Tokens, DISPLAY_FONT, MONO_FONT};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The family of every text of the phone's interface.
pub(super) const FONT: &str = DISPLAY_FONT;

/// The height of a file in the start screen's list.
pub(super) const FILE_ROW: f32 = 72.0;
/// The side of a file's picture in that list.
pub(super) const THUMB: f32 = 56.0;
/// The corner radius of a file's picture.
pub(super) const THUMB_RADIUS: f32 = 7.0;
/// The height of a row of settings, or of a sheet of actions.
pub(super) const ROW: f32 = 52.0;
/// The height of the picture of a tile in the sheet of new files.
pub(super) const TILE: f32 = 76.0;
/// The room between a bar at the bottom and the home indicator.
pub(super) const ABOVE_HOME: f32 = 8.0;
/// From the top of a sheet to its handle.
pub(super) const OVER_HANDLE: f32 = 6.0;
/// Between an icon and the word beside it in a small control, and between a tile's picture and its name.
pub(super) const OPTION_GAP: f32 = 6.0;
/// Between the icon of an action in a sheet and its name.
pub(super) const ACTION_GAP: f32 = 14.0;
/// Between a name and the line under it.
pub(super) const UNDER_NAME: f32 = 2.0;
/// Between a line of text and the meter under it.
pub(super) const OVER_METER: f32 = 10.0;
/// Between the placeholder of a name and the one of the line under it.
pub(super) const BONE_GAP: f32 = 9.0;
/// The room over the placeholders of a row, which sit lower than its text would.
pub(super) const OVER_BONES: f32 = 5.0;
/// The height of a meter's bar.
pub(super) const METER: f32 = 4.0;

/// A role in the phone's type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Text {
    /// The title of a screen.
    Screen,
    /// The name of the app beside its mark.
    Brand,
    /// The title of a sheet, and of an empty screen.
    Sheet,
    /// The name of a row, and what is typed in a field.
    Row,
    /// The label of a button and the title of a notice.
    Button,
    /// Running text.
    Body,
    /// The value at the end of a row.
    Value,
    /// The line under a screen's title, and the options of a segmented control.
    Support,
    /// The title of a group and the line under a row's name.
    Label,
}

impl Text {
    /// Size, line height and weight, in pixels.
    const fn style(self) -> (f32, f32, FontWeight) {
        match self {
            Text::Screen => (28.0, 34.0, FontWeight::SEMIBOLD),
            Text::Brand => (18.0, 20.0, FontWeight::SEMIBOLD),
            Text::Sheet => (17.0, 20.0, FontWeight::SEMIBOLD),
            Text::Row => (16.0, 22.0, FontWeight::NORMAL),
            Text::Button => (15.0, 20.0, FontWeight::SEMIBOLD),
            Text::Body => (15.0, 22.0, FontWeight::NORMAL),
            Text::Value => (15.0, 20.0, FontWeight::NORMAL),
            Text::Support => (14.0, 20.0, FontWeight::NORMAL),
            Text::Label => (13.0, 18.0, FontWeight::NORMAL),
        }
    }
}

/// Sets an element's text to a [`Text`] role.
pub(super) trait PhoneText: Styled + Sized {
    fn phone_text(self, role: Text) -> Self {
        let (size, line_height, weight) = role.style();
        self.font_family(FONT)
            .text_size(px(size))
            .line_height(px(line_height))
            .font_weight(weight)
    }
}

impl<T: Styled> PhoneText for T {}

/// The step an icon of the phone is drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Icon {
    /// An option of a segmented control.
    Segment,
    /// Buttons, fields, rows and notices.
    Control,
    /// The actions of a screen's top bar.
    Bar,
    /// The arrow back to the screen before.
    Back,
}

impl Icon {
    const fn side(self) -> f32 {
        match self {
            Icon::Segment => 18.0,
            Icon::Control => 20.0,
            Icon::Bar => 22.0,
            Icon::Back => 24.0,
        }
    }
}

/// The icon served at `path` in `color`.
pub(super) fn icon_at(path: &str, color: Rgba, step: Icon) -> impl IntoElement {
    svg()
        .path(crate::assets::raw_path(path))
        .size(px(step.side()))
        .flex_none()
        .text_color(color)
}

/// Icon `name` in `color`.
pub(super) fn icon(name: IconName, color: Rgba, step: Icon) -> impl IntoElement {
    icon_at(&name.path(), color, step)
}

/// A square button a finger taps, holding icon `name` alone. Callers add a `tooltip`, which is also the name a screen
/// reader announces.
pub(super) fn icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    color: Rgba,
    step: Icon,
) -> Button {
    ui::control(id, ButtonVariant::Icon, ButtonSize::Default)
        .size(ui::height(Control::Touch))
        .child(icon(name, color, step))
}

/// A text button a finger taps, with an icon before `label` when it has one.
pub(super) fn button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    variant: ButtonVariant,
    name: Option<IconName>,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    let color = match variant {
        ButtonVariant::Primary | ButtonVariant::Danger => tokens.on_primary,
        _ => tokens.text,
    };
    ui::control(id, variant, ButtonSize::Default)
        .h(ui::height(Control::Touch))
        .accessibility_label(label.clone())
        .when(variant == ButtonVariant::Secondary, |button| {
            button.bg(tokens.raised)
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::RELATED))
                .phone_text(Text::Button)
                .children(name.map(|name| icon(name, color, Icon::Control)))
                .child(label),
        )
}

/// The color of the handle at the top of a sheet.
pub(super) fn handle(tokens: &Tokens) -> Rgba {
    if tokens.dark {
        mix(tokens.hairline_strong, tokens.text, 0.08)
    } else {
        tokens.hairline_strong
    }
}

/// The color of the placeholders of a list that is loading.
pub(super) fn placeholder(tokens: &Tokens) -> Rgba {
    mix(
        tokens.chrome,
        tokens.text,
        if tokens.dark { 0.07 } else { 0.065 },
    )
}

/// A placeholder bar `w` by `h` for a line of text that is loading.
pub(super) fn bone(tokens: &Tokens, w: f32, h: f32) -> Div {
    div()
        .w(px(w))
        .h(px(h))
        .flex_none()
        .rounded(ui::radius(Component::Chip))
        .bg(placeholder(tokens))
}

/// A meter filled up to `share`, from 0 to 1, in `ink` on `track`.
pub(super) fn meter(share: f32, ink: Rgba, track: Rgba) -> Div {
    div()
        .w_full()
        .h(px(METER))
        .rounded(px(METER / 2.0))
        .bg(track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(share.clamp(0.0, 1.0)))
                .rounded(px(METER / 2.0))
                .bg(ink),
        )
}

/// `text` with each of `values` found in it set in the mono family, as every number of the phone's interface is.
pub(super) fn with_values(text: String, values: &[&str]) -> AnyElement {
    let mut ranges = Vec::new();
    let mut from = 0;
    for value in values {
        let Some(at) = text.get(from..).and_then(|rest| rest.find(value)) else {
            continue;
        };
        ranges.push(from + at..from + at + value.len());
        from += at + value.len();
    }
    // The family applies to whole runs, so each value is first made a run of its own.
    StyledText::new(text)
        .with_highlights(
            ranges
                .iter()
                .map(|range| (range.clone(), gpui::HighlightStyle::default())),
        )
        .with_font_family_overrides(ranges.iter().map(|range| (range.clone(), MONO_FONT.into())))
        .into_any_element()
}

/// The accent edge and its wash around the field that is typed in.
pub(super) fn focus_ring(tokens: &Tokens) -> Vec<BoxShadow> {
    let ring = |spread: f32, color: Rgba| {
        BoxShadow::new(px(0.0), px(0.0), color.into()).spread_radius(px(spread))
    };
    vec![ring(3.0, tokens.accent_wash), ring(1.0, tokens.accent)]
}

/// The two soft layers under the raised option of a segmented control on a light track.
fn raised_shadow() -> Vec<BoxShadow> {
    [(1.0, 2.0), (2.0, 6.0)]
        .map(|(y, blur)| {
            // GPUI takes the gaussian's deviation, half of the blur CSS writes.
            BoxShadow::new(px(0.0), px(y), gpui::hsla(0.0, 0.0, 0.0, 0.05))
                .blur_radius(px(blur / 2.0))
        })
        .to_vec()
}

/// Installs `tokens` as [`crate::theme::apply`] does, with the kit's segmented control as tall as a finger's tap.
pub(super) fn apply(tokens: &Tokens, access: &Accessibility, cx: &mut App) {
    crate::theme::apply(tokens, access, cx);
    let inset = optical::SEGMENTED_INSET;
    let (fill, shadow): (Rgba, fn() -> Vec<BoxShadow>) = if tokens.dark {
        (mix(tokens.raised, tokens.text, 0.075), Vec::new)
    } else {
        (tokens.raised, raised_shadow)
    };
    cx.set_global(SegmentedStyle {
        radius: ui::radius(Component::Control),
        item_radius: ui::radius(Component::SegmentedItem),
        item_height: px(TAP - 2.0 * inset),
        padding: px(inset),
        item_padding: px(space::INSIDE),
        text_size: px(Text::Support.style().0),
        font_family: FONT,
        font_weight: Text::Support.style().2,
        raised: Some(RaisedSegment {
            fill: fill.into(),
            shadow,
        }),
    });
}

/// `dark` on a dark palette, `light` on a light one.
pub(in crate::phone) fn either<T>(tokens: &Tokens, light: T, dark: T) -> T {
    if tokens.dark {
        dark
    } else {
        light
    }
}

/// The surface of what floats over the canvas or a page: a step above a sheet in the dark, where a shadow does not show.
pub(in crate::phone) fn floating(tokens: &Tokens) -> Rgba {
    either(tokens, tokens.raised, tokens.recessed)
}

/// One layer of a shadow with CSS's blur, which is twice the deviation GPUI takes.
pub(in crate::phone) fn layer(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.0), px(y)),
        blur_radius: px(blur / 2.0),
        spread_radius: px(spread),
        inset: false,
    }
}

/// The shadow of what floats over the canvas or a page.
pub(in crate::phone) fn float_shadow(tokens: &Tokens) -> Vec<BoxShadow> {
    let (black, white) = (gpui::black(), gpui::white());
    either(
        tokens,
        vec![
            layer(8.0, 24.0, 0.0, black.opacity(0.10)),
            layer(1.0, 2.0, 0.0, black.opacity(0.06)),
        ],
        vec![
            layer(8.0, 24.0, 0.0, black.opacity(0.6)),
            layer(0.0, 0.0, 1.0, white.opacity(0.04)),
        ],
    )
}

/// The width of the menu under a bar's last button.
pub(in crate::phone) const MENU: f32 = 232.0;

//! The measures of the approved boards for the canvas screen and its sheets, and the small pieces drawn with them. Colours come from [`Tokens`].

use gpui::{
    div, point, prelude::*, px, svg, AnyElement, BoxShadow, ClickEvent, Context, FontWeight, Hsla,
    IntoElement, Rgba, SharedString,
};
use gpui_component::button::Button;
use gpui_kit_assets::IconName;

use crate::theme::tokens::{space, Component, Control, FOCUS_RING};
use crate::theme::Tokens;

pub(in crate::phone) use super::{FONT, ROW};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The name of a tool in the bar under the canvas, and its line.
pub(in crate::phone) const TOOL_TEXT: f32 = 11.5;
pub(in crate::phone) const TOOL_LINE: f32 = 14.0;
/// The label over a field, and the kind beside a sheet's title.
pub(in crate::phone) const LABEL_TEXT: f32 = 13.0;
pub(in crate::phone) const LABEL_LINE: f32 = 18.0;
/// The words of a floating row and of a segmented track.
pub(in crate::phone) const ACTION_TEXT: f32 = 14.0;
/// A bar's title, a menu row and what is typed in a field.
pub(in crate::phone) const ROW_TEXT: f32 = 16.0;
pub(in crate::phone) const ROW_LINE: f32 = 22.0;
/// A sheet's title.
pub(in crate::phone) const SHEET_TITLE: f32 = 17.0;
/// The zoom percentage.
pub(in crate::phone) const ZOOM_TEXT: f32 = 15.0;

/// An icon beside a word or alone in a 44 px button.
pub(in crate::phone) const ICON: f32 = 22.0;
/// The chevron that leaves a screen.
pub(in crate::phone) const ICON_BACK: f32 = 24.0;
/// An icon inside a field-like control: a segmented option or a stepper.
pub(in crate::phone) const ICON_FIELD: f32 = 20.0;

/// From a row's edge to its icon in a sheet and in a menu, less the clear border that shows the keyboard's focus.
pub(in crate::phone) const ROW_INSET: f32 = space::GROUPS - FOCUS_RING;
pub(in crate::phone) const MENU_INSET: f32 = space::ROWS - FOCUS_RING;
/// From a row's icon to its word.
pub(in crate::phone) const ROW_GAP: f32 = 14.0;

/// The floating bar of tools: its height, its corners, those of a tool in it, and its distance from the home
/// indicator.
pub(in crate::phone) const DOCK: f32 = 60.0;
/// The widest the bar gets, on a phone on its side.
pub(in crate::phone) const DOCK_MOST: f32 = 412.0;
pub(in crate::phone) const DOCK_RADIUS: f32 = 14.0;
pub(in crate::phone) const TOOL_RADIUS: f32 = 10.0;
pub(in crate::phone) const DOCK_LIFT: f32 = space::RELATED;
/// From a tool's icon to its name, and between two tools.
pub(in crate::phone) const TOOL_GAP: f32 = 3.0;
pub(in crate::phone) const TOOLS_APART: f32 = 2.0;

/// The zoom chip, a pill.
pub(in crate::phone) const ZOOM: f32 = 36.0;

/// The button that ends typing, in the bar over the keyboard.
pub(in crate::phone) const DONE: f32 = 36.0;

/// The handle at the top of a sheet: from the sheet's edge, and its own thickness.
pub(in crate::phone) const GRAB_TOP: f32 = 6.0;
pub(in crate::phone) const GRAB: f32 = 5.0;

/// The ring around a selected shape: its distance from the shape, its corners and its line.
pub(in crate::phone) const RING_OUT: f32 = 4.0;
pub(in crate::phone) const RING_RADIUS: f32 = 11.0;
pub(in crate::phone) const RING_LINE: f32 = 1.5;
/// A line being dragged out of a shape: its width, and its dashes and the gaps between them.
pub(in crate::phone) const NEW_LINE: f32 = 2.0;
pub(in crate::phone) const NEW_LINE_DASH: f32 = 6.0;
pub(in crate::phone) const NEW_LINE_GAP: f32 = 4.0;
/// A handle of the ring: its side with its line, half of which runs outside a 12 px square, and its corners.
pub(in crate::phone) const HANDLE: f32 = 12.0 + RING_LINE;
pub(in crate::phone) const HANDLE_RADIUS: f32 = 3.0;

/// `dark` on a dark palette, `light` on a light one.
fn either<T>(tokens: &Tokens, light: T, dark: T) -> T {
    if tokens.dark {
        dark
    } else {
        light
    }
}

/// The surface of what floats over the canvas: a step above a sheet in the dark, where a shadow does not show.
pub(in crate::phone) fn floating(tokens: &Tokens) -> Rgba {
    either(tokens, tokens.raised, tokens.recessed)
}

/// The chosen option of a segmented track.
pub(in crate::phone) fn chosen(tokens: &Tokens) -> Rgba {
    either(tokens, tokens.raised, gpui::rgb(0x262626))
}

/// The line between the parts of a floating row.
pub(in crate::phone) fn floating_line(tokens: &Tokens) -> Rgba {
    either(tokens, tokens.hairline, tokens.hairline_strong)
}

/// The line around a color swatch, which shows on any color.
pub(in crate::phone) fn swatch_edge(tokens: &Tokens) -> Hsla {
    either(
        tokens,
        gpui::black().opacity(0.10),
        gpui::white().opacity(0.12),
    )
}

/// The handle of a sheet.
pub(in crate::phone) fn grab(tokens: &Tokens) -> Rgba {
    either(tokens, tokens.hairline_strong, gpui::rgb(0x3A3A3A))
}

/// How dark the canvas gets behind a sheet that takes the screen.
pub(in crate::phone) fn scrim(tokens: &Tokens) -> f32 {
    either(tokens, 0.32, 0.6)
}

/// One layer of a shadow with CSS's blur, which is twice the deviation GPUI takes.
fn layer(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.0), px(y)),
        blur_radius: px(blur / 2.0),
        spread_radius: px(spread),
        inset: false,
    }
}

/// The shadow of what floats over the canvas.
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

/// The shadow of the chosen option of a segmented track.
pub(in crate::phone) fn chosen_shadow(tokens: &Tokens) -> Vec<BoxShadow> {
    let black = gpui::black();
    either(
        tokens,
        vec![
            layer(1.0, 2.0, 0.0, black.opacity(0.05)),
            layer(2.0, 6.0, 0.0, black.opacity(0.05)),
        ],
        Vec::new(),
    )
}

/// The edge and shadow of a sheet over the canvas.
pub(in crate::phone) fn sheet_shadow(tokens: &Tokens) -> Vec<BoxShadow> {
    either(
        tokens,
        vec![
            layer(-1.0, 0.0, 0.0, tokens.hairline.into()),
            layer(-8.0, 32.0, 0.0, gpui::black().opacity(0.12)),
        ],
        vec![layer(0.0, 0.0, 1.0, tokens.hairline_strong.into())],
    )
}

/// An icon of the phone's own, from `assets/phone-icons`.
pub(in crate::phone) fn own(name: &str) -> SharedString {
    SharedString::from(format!("phone/{name}.svg"))
}

/// The icon at `path`, `size` pixels wide as the boards draw it: whole, with no optical correction.
pub(in crate::phone) fn icon(
    path: impl Into<SharedString>,
    color: Rgba,
    size: f32,
) -> impl IntoElement {
    svg()
        .path(crate::assets::raw_path(&path.into()))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A square button a finger taps that holds one icon; `name` is what a screen reader announces.
pub(in crate::phone) fn icon_button(
    id: impl Into<gpui::ElementId>,
    path: impl Into<SharedString>,
    color: Rgba,
    size: f32,
    name: &'static str,
) -> Button {
    ui::control(id, ButtonVariant::Icon, ButtonSize::Default)
        .size(ui::height(Control::Touch))
        .accessibility_label(name)
        .tooltip(name)
        .child(icon(path, color, size))
}

/// The handle at the top of a sheet over the canvas.
pub(in crate::phone) fn grab_bar(tokens: &Tokens) -> gpui::Div {
    div().pt(px(GRAB_TOP)).flex().justify_center().child(
        div()
            .w(px(36.0))
            .h(px(GRAB))
            .rounded_full()
            .bg(grab(tokens)),
    )
}

/// The header of a sheet: `title`, the kind it is about, and the cross that closes it.
pub(in crate::phone) fn sheet_header<T: 'static>(
    tokens: &Tokens,
    title: impl Into<SharedString>,
    kind: Option<&str>,
    close_id: &'static str,
    close: fn(&mut T, &mut Context<T>),
    cx: &mut Context<T>,
) -> AnyElement {
    div()
        .flex_none()
        .h(px(ROW))
        .pl(px(space::GROUPS))
        .pr(px(space::INSIDE))
        .flex()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_baseline()
                .gap(px(space::INSIDE))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(SHEET_TITLE))
                        .line_height(px(ROW_LINE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.text)
                        .child(title.into()),
                )
                .when_some(kind, |row, kind| {
                    row.child(
                        div()
                            .flex_none()
                            .text_size(px(LABEL_TEXT))
                            .text_color(tokens.text_muted)
                            .child(format!("· {kind}")),
                    )
                }),
        )
        .child(
            icon_button(
                close_id,
                IconName::X.path(),
                tokens.text_muted,
                ICON,
                cardinal_i18n::tr!("phone.close"),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx))),
        )
        .into_any_element()
}

/// A row of a sheet or menu, `height` tall: an icon and a word.
pub(in crate::phone) fn row(
    id: impl Into<gpui::ElementId>,
    path: impl Into<SharedString>,
    label: impl Into<SharedString>,
    (icon_color, text_color): (Rgba, Rgba),
    height: f32,
    gap: f32,
) -> Button {
    let label = label.into();
    ui::plain_button(id)
        .w_full()
        .h(px(height))
        .justify_start()
        .accessibility_label(label.clone())
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(gap))
                .child(icon(path, icon_color, ICON))
                .child(
                    div()
                        .text_size(px(ROW_TEXT))
                        .line_height(px(ROW_LINE))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(text_color)
                        .child(label),
                ),
        )
}

/// The frame of something that floats over the canvas and takes its own taps.
pub(in crate::phone) fn float(tokens: &Tokens, radius: f32) -> gpui::Div {
    div()
        .bg(floating(tokens))
        .rounded(px(radius))
        .shadow(float_shadow(tokens))
}

/// The corner radius of a menu or a floating row.
pub(in crate::phone) const FLOAT_RADIUS: f32 = Component::Menu.radius();

/// The width of the menu under a bar's last button.
pub(in crate::phone) const MENU: f32 = 232.0;

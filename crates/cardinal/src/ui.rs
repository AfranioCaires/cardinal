//! Small stateless widgets shared by the panels, built from [`Tokens`].
//!
//! Each function takes the palette explicitly so the widgets repaint with the active
//! theme. Sizes are fixed (26 to 28 pixels high) to keep the dense inspector layout aligned;
//! change them here rather than overriding at call sites.

use gpui::{
    div, prelude::*, px, svg, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, IntoElement,
    ParentElement, Rgba, SharedString, Stateful, Styled, Window,
};
use gpui_kit_assets::IconName;

use crate::theme::{Tokens, MONO_FONT};

/// An SVG icon of `size` pixels tinted `color`; never shrinks inside a flex row.
pub fn icon(name: IconName, color: Rgba, size: f32) -> impl IntoElement {
    svg()
        .path(name.path())
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A keyboard shortcut label such as `Ctrl+S`, in the monospace font.
pub fn kbd(tokens: &Tokens, keys: &str) -> impl IntoElement {
    div()
        .font_family(MONO_FONT)
        .text_size(px(11.0))
        .text_color(tokens.text_muted)
        .whitespace_nowrap()
        .child(SharedString::from(keys.to_string()))
}

/// Visual weight of a button.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Filled with the accent; the main action of a dialog.
    Primary,
    /// Outlined, for secondary actions.
    Quiet,
    /// Outlined in the danger color, for destructive actions.
    Danger,
}

/// Opacity of a control that can't be used right now.
const DISABLED: f32 = 0.45;

/// A text button. The caller attaches `on_click` to the returned element.
pub fn button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Stateful<Div> {
    button_if(tokens, id, label, kind, true)
}

/// A text button that, unless `enabled`, is dimmed with no hover or pointer; the caller attaches `on_click` only
/// when enabled.
pub fn button_if(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
    enabled: bool,
) -> Stateful<Div> {
    let label = label.into();
    styled_button(tokens, id, kind, enabled, |d| {
        d.child(div().min_w(px(0.0)).truncate().child(label))
    })
}

/// A button whose content `content` adds to the styled base, for labels with a key cap or an icon.
pub fn button_with(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    kind: Kind,
    content: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Stateful<Div> {
    styled_button(tokens, id, kind, true, content)
}

fn styled_button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    kind: Kind,
    enabled: bool,
    content: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .h(px(26.0))
        .px(px(10.0))
        .max_w_full()
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded(px(5.0))
        .text_size(px(12.5))
        .whitespace_nowrap()
        .when(enabled, |d| d.cursor_pointer())
        .when(!enabled, |d| d.opacity(DISABLED));
    let base = content(base);
    let (hov, base) = match kind {
        Kind::Primary => (
            tokens.accent_hover,
            base.bg(tokens.accent)
                .text_color(tokens.on_accent)
                .font_weight(FontWeight::MEDIUM),
        ),
        Kind::Quiet => (
            tokens.hover,
            base.text_color(tokens.text)
                .border_1()
                .border_color(tokens.hairline_strong),
        ),
        Kind::Danger => (
            tokens.danger_wash,
            base.text_color(tokens.danger)
                .border_1()
                .border_color(tokens.hairline_strong),
        ),
    };
    base.when(enabled, |d| d.hover(move |s| s.bg(hov)))
}

/// A square icon button, highlighted when `active` (for toggled tools and panels).
pub fn icon_button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
) -> Stateful<Div> {
    icon_button_if(tokens, id, name, active, true)
}

/// An [`icon_button`] that, unless `enabled`, is dimmed with no hover or pointer.
pub fn icon_button_if(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
    enabled: bool,
) -> Stateful<Div> {
    let hov = tokens.hover;
    div()
        .id(id)
        .size(px(28.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .when(active, |d| d.bg(tokens.accent_wash))
        .when(enabled, |d| d.cursor_pointer().hover(move |s| s.bg(hov)))
        .when(!enabled, |d| d.opacity(DISABLED))
        .child(icon(
            name,
            if active {
                tokens.accent_text
            } else {
                tokens.text_muted
            },
            15.0,
        ))
}

/// The surface of every floating menu and popover: raised, with a strong hairline and a soft shadow.
pub fn popover(tokens: &Tokens) -> Div {
    div()
        .rounded(px(8.0))
        .bg(tokens.raised)
        .border_1()
        .border_color(tokens.hairline_strong)
        .shadow_md()
}

/// A text button sized for a dialog's footer, 30 pixels high.
pub fn dialog_button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Stateful<Div> {
    button(tokens, id, label, kind).h(px(30.0)).px(px(14.0))
}

/// A small heading that separates groups of fields in a panel.
pub fn section_label(tokens: &Tokens, text: &str) -> impl IntoElement {
    div()
        .pt(px(14.0))
        .pb(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text_muted)
        .child(SharedString::from(text.to_string()))
}

/// The track and knob of a switch.
fn track(tokens: &Tokens, on: bool, enabled: bool) -> Div {
    let track = if on {
        tokens.accent
    } else {
        tokens.hairline_strong
    };
    let knob = if on { tokens.on_accent } else { tokens.raised };
    div()
        .flex_none()
        .w(px(26.0))
        .h(px(15.0))
        .rounded(px(8.0))
        .bg(track)
        .when(!enabled, |d| d.opacity(0.5))
        .flex()
        .items_center()
        .px(px(2.0))
        .when(on, |d| d.justify_end())
        .child(div().size(px(11.0)).rounded(px(6.0)).bg(knob))
}

/// A bare on/off switch that runs `handler` on click, for rows that bring their own label.
pub fn switch(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    on: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .on_click(handler)
        .child(track(tokens, on, true))
        .into_any_element()
}

/// A labelled on/off switch row. `on` is the current state; `handler` runs on click and is not attached when `enabled` is false, in which case the row is dimmed.
pub fn toggle(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    enabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hov = tokens.hover;
    div()
        .id(id)
        .h(px(28.0))
        .px(px(6.0))
        .mx(px(-6.0))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .text_size(px(12.5))
        .text_color(if enabled {
            tokens.text
        } else {
            tokens.text_faint
        })
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hov))
                .on_click(handler)
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(SharedString::from(label.to_string())),
        )
        .child(track(tokens, on, enabled))
        .into_any_element()
}

/// A full-width segmented control showing `options` with the one at `selected` raised.
///
/// `on_pick` receives the clicked index, including when it is the current one. `id` must be
/// unique per control on screen since the segments derive their element ids from it.
pub fn segmented(
    tokens: &Tokens,
    id: &str,
    options: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_pick = std::rc::Rc::new(on_pick);
    let hov = tokens.hover;
    let symbolic = options.iter().all(|o| !o.chars().any(char::is_alphabetic));
    div()
        .flex()
        .w_full()
        .h(px(26.0))
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(6.0))
        .bg(tokens.chrome)
        .border_1()
        .border_color(tokens.hairline)
        .children(options.iter().enumerate().map(|(i, o)| {
            let pick = on_pick.clone();
            let sel = i == selected;
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex_1()
                .min_w(px(0.0))
                .px(px(4.0))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .text_size(px(12.0))
                .when(symbolic, |d| d.font_family(MONO_FONT))
                .cursor_pointer()
                .when(sel, |d| {
                    d.bg(tokens.raised).text_color(tokens.text).shadow_xs()
                })
                .when(!sel, |d| {
                    d.text_color(tokens.text_muted).hover(move |s| s.bg(hov))
                })
                .on_click(move |_, w, cx| pick(i, w, cx))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .child(SharedString::from(o.to_string())),
                )
        }))
        .into_any_element()
}

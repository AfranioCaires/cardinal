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
pub fn kbd(t: &Tokens, keys: &str) -> impl IntoElement {
    div()
        .font_family(MONO_FONT)
        .text_size(px(11.0))
        .text_color(t.text_muted)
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
    t: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Stateful<Div> {
    button_if(t, id, label, kind, true)
}

/// A text button that, unless `enabled`, is dimmed with no hover or pointer; the caller attaches `on_click` only
/// when enabled.
pub fn button_if(
    t: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
    enabled: bool,
) -> Stateful<Div> {
    let label = label.into();
    styled_button(t, id, kind, enabled, |d| {
        d.child(div().min_w(px(0.0)).truncate().child(label))
    })
}

/// A button whose content `content` adds to the styled base, for labels with a key cap or an icon.
pub fn button_with(
    t: &Tokens,
    id: impl Into<ElementId>,
    kind: Kind,
    content: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Stateful<Div> {
    styled_button(t, id, kind, true, content)
}

fn styled_button(
    t: &Tokens,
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
            t.accent_hover,
            base.bg(t.accent)
                .text_color(t.on_accent)
                .font_weight(FontWeight::MEDIUM),
        ),
        Kind::Quiet => (
            t.hover,
            base.text_color(t.text)
                .border_1()
                .border_color(t.hairline_strong),
        ),
        Kind::Danger => (
            t.danger_wash,
            base.text_color(t.danger)
                .border_1()
                .border_color(t.hairline_strong),
        ),
    };
    base.when(enabled, |d| d.hover(move |s| s.bg(hov)))
}

/// A square icon button, highlighted when `active` (for toggled tools and panels).
pub fn icon_button(
    t: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
) -> Stateful<Div> {
    icon_button_if(t, id, name, active, true)
}

/// An [`icon_button`] that, unless `enabled`, is dimmed with no hover or pointer.
pub fn icon_button_if(
    t: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
    enabled: bool,
) -> Stateful<Div> {
    let hov = t.hover;
    div()
        .id(id)
        .size(px(28.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .when(active, |d| d.bg(t.accent_wash))
        .when(enabled, |d| d.cursor_pointer().hover(move |s| s.bg(hov)))
        .when(!enabled, |d| d.opacity(DISABLED))
        .child(icon(
            name,
            if active { t.accent_text } else { t.text_muted },
            15.0,
        ))
}

/// The surface of every floating menu and popover: raised, with a strong hairline and a soft shadow.
pub fn popover(t: &Tokens) -> Div {
    div()
        .rounded(px(8.0))
        .bg(t.raised)
        .border_1()
        .border_color(t.hairline_strong)
        .shadow_md()
}

/// A text button sized for a dialog's footer, 30 pixels high.
pub fn dialog_button(
    t: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Stateful<Div> {
    button(t, id, label, kind).h(px(30.0)).px(px(14.0))
}

/// A small heading that separates groups of fields in a panel.
pub fn section_label(t: &Tokens, text: &str) -> impl IntoElement {
    div()
        .pt(px(14.0))
        .pb(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_muted)
        .child(SharedString::from(text.to_string()))
}

/// A labelled on/off switch row. `on` is the current state; `f` runs on click and is not attached when `enabled` is false, in which case the row is dimmed.
pub fn toggle(
    t: &Tokens,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    enabled: bool,
    f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hov = t.hover;
    let track = if on { t.accent } else { t.hairline_strong };
    let knob = if on { t.on_accent } else { t.raised };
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
        .text_color(if enabled { t.text } else { t.text_faint })
        .when(enabled, |d| {
            d.cursor_pointer().hover(move |s| s.bg(hov)).on_click(f)
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(SharedString::from(label.to_string())),
        )
        .child(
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
                .child(div().size(px(11.0)).rounded(px(6.0)).bg(knob)),
        )
        .into_any_element()
}

/// A full-width segmented control showing `options` with the one at `selected` raised.
///
/// `on_pick` receives the clicked index, including when it is the current one. `id` must be
/// unique per control on screen since the segments derive their element ids from it.
pub fn segmented(
    t: &Tokens,
    id: &str,
    options: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_pick = std::rc::Rc::new(on_pick);
    let hov = t.hover;
    let symbolic = options.iter().all(|o| !o.chars().any(char::is_alphabetic));
    div()
        .flex()
        .w_full()
        .h(px(26.0))
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(6.0))
        .bg(t.chrome)
        .border_1()
        .border_color(t.hairline)
        .children(options.iter().enumerate().map(|(i, o)| {
            let f = on_pick.clone();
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
                .when(sel, |d| d.bg(t.raised).text_color(t.text).shadow_xs())
                .when(!sel, |d| {
                    d.text_color(t.text_muted).hover(move |s| s.bg(hov))
                })
                .on_click(move |_, w, cx| f(i, w, cx))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .child(SharedString::from(o.to_string())),
                )
        }))
        .into_any_element()
}

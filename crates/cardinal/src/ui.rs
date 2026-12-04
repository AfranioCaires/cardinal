//! Small stateless widgets shared by the panels, built from [`Tokens`].
//!
//! Each function takes the palette explicitly so the widgets repaint with the active
//! theme. Sizes are fixed (26 to 28 pixels high) to keep the dense inspector layout aligned;
//! change them here rather than overriding at call sites.

use std::rc::Rc;

use gpui::{
    div, px, svg, AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement, Rgba, Role,
    SharedString, Styled, Window,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::switch::Switch;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{Disableable, Icon, Selectable, Sizable};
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
    /// Filled with the primary color; the main action of a dialog.
    Primary,
    /// Outlined, for secondary actions.
    Quiet,
    /// Outlined in the danger color, for destructive actions.
    Danger,
}

fn styled(button: Button, kind: Kind) -> Button {
    match kind {
        Kind::Primary => button.primary(),
        Kind::Quiet => button.outline(),
        Kind::Danger => button.danger().outline(),
    }
    .small()
    .h(px(26.0))
    .max_w_full()
}

/// A text button. The caller attaches `on_click` to the returned button.
pub fn button(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Button {
    styled(Button::new(id).label(label), kind)
}

/// A text button that, unless `enabled`, is disabled; the caller attaches `on_click` only when enabled.
pub fn button_if(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
    enabled: bool,
) -> Button {
    button(tokens, id, label, kind).disabled(!enabled)
}

/// A button whose content `content` adds to the base, for labels with a key cap or an icon.
pub fn button_with(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    kind: Kind,
    content: impl FnOnce(Button) -> Button,
) -> Button {
    content(styled(Button::new(id), kind))
}

/// A square icon button, pressed when `active` (for toggled tools and panels). Callers add a
/// `tooltip`, which is also the name a screen reader announces.
pub fn icon_button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
) -> Button {
    icon_button_if(tokens, id, name, active, true)
}

/// An [`icon_button`] that is disabled unless `enabled`.
pub fn icon_button_if(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
    enabled: bool,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(Icon::new(name))
        .size(px(28.0))
        .flex_none()
        .selected(active)
        .toggled(active)
        .disabled(!enabled)
}

/// A text button sized for a dialog's footer.
pub fn dialog_button(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Button {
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

/// A bare on/off switch that runs `handler` with the requested value, for rows that bring their own label.
/// `name` is what a screen reader announces.
pub fn switch(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    name: &str,
    on: bool,
    handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Switch::new(id)
        .small()
        .checked(on)
        .accessibility_label(SharedString::from(name.to_string()))
        .on_change(handler)
        .into_any_element()
}

/// A labelled on/off switch row: the label on the left, the switch on the right, and a click on the label flips
/// the switch. `on` is the current state; `handler` runs with the requested value and the row is dimmed and inert
/// when `enabled` is false.
pub fn toggle(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    enabled: bool,
    handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id = id.into();
    let label = SharedString::from(label.to_string());
    let on_row = Rc::new(handler);
    Button::new(id.clone())
        .ghost()
        .w_full()
        .h(px(28.0))
        .px(px(0.0))
        .disabled(!enabled)
        .role(Role::Switch)
        .accessibility_label(label.clone())
        .toggled(on)
        .on_click(move |_, window, cx| on_row(&!on, window, cx))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_left()
                .text_size(px(12.5))
                .text_color(if enabled {
                    tokens.text
                } else {
                    tokens.text_faint
                })
                .child(label),
        )
        .child(
            Switch::new((id, "switch"))
                .small()
                .checked(on)
                .disabled(!enabled)
                .tab_stop(false),
        )
        .into_any_element()
}

/// A full-width segmented control showing `options` with the one at `selected` raised.
///
/// `on_pick` receives the clicked index, including when it is the current one.
pub fn segmented(
    _tokens: &Tokens,
    id: &str,
    options: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let symbolic = options.iter().all(|o| !o.chars().any(char::is_alphabetic));
    TabBar::new(SharedString::from(id.to_string()))
        .segmented()
        .small()
        .w_full()
        .selected_index(selected)
        .on_click(move |index, window, cx| on_pick(*index, window, cx))
        .children(options.iter().map(|o| {
            let tab = Tab::new().label(SharedString::from(o.to_string()));
            if symbolic {
                tab.font_family(MONO_FONT)
            } else {
                tab
            }
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, InteractiveElement as _, Render, TestAppContext, VisualTestContext};
    use std::{cell::Cell, rc::Rc};

    thread_local! {
        static FLIPS: Cell<u32> = const { Cell::new(0) };
    }

    struct Panel {
        tokens: Tokens,
        toggled: Rc<Cell<bool>>,
    }

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let toggled = self.toggled.clone();
            div()
                .id("panel")
                .tab_group()
                .size(px(400.0))
                .flex()
                .flex_col()
                .child(button(&self.tokens, "first", "First", Kind::Quiet))
                .child(icon_button(&self.tokens, "second", IconName::Copy, false).tooltip("Second"))
                .child(button_if(
                    &self.tokens,
                    "skipped",
                    "Off",
                    Kind::Quiet,
                    false,
                ))
                .child(toggle(
                    &self.tokens,
                    "third",
                    "Third",
                    false,
                    true,
                    move |on, _, _| {
                        FLIPS.with(|flips| flips.set(flips.get() + 1));
                        toggled.set(*on)
                    },
                ))
                .child(button(&self.tokens, "fourth", "Fourth", Kind::Primary))
        }
    }

    fn panel(cx: &mut TestAppContext) -> (&mut VisualTestContext, Rc<Cell<bool>>) {
        cx.update(gpui_component::init);
        let toggled = Rc::new(Cell::new(false));
        let (_, cx) = cx.add_window_view({
            let toggled = toggled.clone();
            move |_, _| Panel {
                tokens: Tokens::light(),
                toggled,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, toggled)
    }

    /// What the Tab key does: GPUI moves focus to the next tab stop of the painted frame.
    fn tab(cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
    }

    fn focused(cx: &mut VisualTestContext, id: &'static str) -> Option<bool> {
        cx.update(|window, _| {
            gpui_base::test_support::find(window, &[], &ElementId::from(id))
                .and_then(|element| element.focused())
        })
    }

    #[gpui::test]
    fn tab_walks_the_controls_of_a_panel_in_order_and_skips_disabled_ones(cx: &mut TestAppContext) {
        let (cx, _) = panel(cx);
        for id in ["first", "second", "third", "fourth"] {
            tab(cx);
            assert_eq!(focused(cx, id), Some(true), "{id} takes focus on Tab");
        }
        assert_ne!(focused(cx, "skipped"), Some(true));
    }

    #[gpui::test]
    fn space_flips_a_focused_toggle_row(cx: &mut TestAppContext) {
        let (cx, toggled) = panel(cx);
        for _ in 0..3 {
            tab(cx);
        }
        let space = gpui::Keystroke::parse("space").unwrap();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: space.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke: space });
        assert!(toggled.get());
    }

    fn row_bounds(cx: &mut VisualTestContext, id: &'static str) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, _| {
            gpui_base::test_support::find(window, &[], &ElementId::from(id))
                .map(|element| element.bounds())
        })
        .expect("the row draws its switch")
    }

    #[gpui::test]
    fn clicking_the_label_side_of_a_toggle_row_flips_it(cx: &mut TestAppContext) {
        let (cx, toggled) = panel(cx);
        let row = row_bounds(cx, "third");
        cx.simulate_click(
            gpui::point(row.left() + px(12.0), row.center().y),
            gpui::Modifiers::none(),
        );
        assert!(toggled.get());
    }

    #[gpui::test]
    fn clicking_the_switch_of_a_toggle_row_flips_it_once(cx: &mut TestAppContext) {
        let (cx, toggled) = panel(cx);
        FLIPS.with(|flips| flips.set(0));
        let row = row_bounds(cx, "third");
        cx.simulate_click(
            gpui::point(row.right() - px(12.0), row.center().y),
            gpui::Modifiers::none(),
        );
        assert!(toggled.get());
        assert_eq!(FLIPS.with(Cell::get), 1);
    }

    #[gpui::test]
    fn a_toggle_row_spans_the_panel_so_its_label_stays_left_of_its_switch(cx: &mut TestAppContext) {
        let (cx, _) = panel(cx);
        let row = row_bounds(cx, "third");
        assert!(row.left() < px(8.0));
        assert!(row.right() > px(392.0));
    }

    #[gpui::test]
    fn a_bare_switch_is_named_for_a_screen_reader(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|_, _| Bare);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let name = cx.update(|window, _| {
            gpui_base::test_support::find(window, &[], &ElementId::from("bare"))
                .and_then(|element| element.label().map(str::to_string))
        });
        assert_eq!(name.as_deref(), Some("High contrast"));
    }

    struct Bare;

    impl Render for Bare {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size(px(200.0)).child(switch(
                &Tokens::light(),
                "bare",
                "High contrast",
                false,
                |_, _, _| {},
            ))
        }
    }
}

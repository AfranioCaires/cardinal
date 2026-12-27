//! Small stateless widgets shared by the panels, built from [`Tokens`].
//!
//! Each function takes the palette explicitly so the widgets repaint with the active
//! theme. Sizes are fixed (26 to 28 pixels high) to keep the dense inspector layout aligned;
//! change them here rather than overriding at call sites.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, px, svg, AnyElement, App, AppContext as _, BoxShadow, Div, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, Length, ParentElement, Pixels, RenderOnce,
    Rgba, Role, ScrollStrategy, SharedString, Styled, Subscription, Window,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState, NumberInput, Textarea, TextareaState};
use gpui_component::kbd::Kbd;
use gpui_component::list::{ListDelegate, ListState};
use gpui_component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_component::switch::Switch;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::IndexPath;
use gpui_component::{Disableable, FocusableExt as _, Icon, Selectable, Sizable};
use gpui_kit_assets::IconName;

use crate::theme::tokens::{inset, space, BORDER, FOCUS_RING};
pub use crate::theme::tokens::{Component, Control, Elevation, Region, TextRole};
use crate::theme::{Tokens, MONO_FONT};

pub mod dialog;
pub mod motion;

// The screens adopt these helpers batch by batch; until then some have no caller.
#[allow(dead_code)]
/// Sets an element's family, size, line height and weight to those of a [`TextRole`].
pub trait TextRoleExt: Styled + Sized {
    fn text_role(self, role: TextRole) -> Self {
        let style = role.style();
        self.font_family(style.family)
            .text_size(px(style.size))
            .line_height(px(style.line_height))
            .font_weight(style.weight)
    }
}

impl<T: Styled> TextRoleExt for T {}

/// The font size of `role`, for text whose family, weight and line height stay as they are.
/// Switches the app's language and the Kit's with it, so the Kit's own labels (the colour picker's tabs, the
/// calendar) follow the catalogs.
pub fn set_language(code: &str) {
    cardinal_i18n::set_language(code);
    gpui_component::set_locale(cardinal_i18n::language());
}

pub fn text_size(role: TextRole) -> Pixels {
    px(role.style().size)
}

/// The line height of `role`.
pub fn line_height(role: TextRole) -> Pixels {
    px(role.style().line_height)
}

// The screens adopt these helpers batch by batch; until then some have no caller.
#[allow(dead_code)]
/// The corner radius of `component`.
pub fn radius(component: Component) -> Pixels {
    px(component.radius())
}

// The screens adopt these helpers batch by batch; until then some have no caller.
#[allow(dead_code)]
/// The height of `control`.
pub fn height(control: Control) -> Pixels {
    px(control.height())
}

// The screens adopt these helpers batch by batch; until then some have no caller.
#[allow(dead_code)]
/// The shadow of a surface at `elevation`.
pub fn shadow(tokens: &Tokens, elevation: Elevation) -> Vec<BoxShadow> {
    elevation.shadows(tokens)
}

/// A kit button whose icon is drawn at the step of `region`.
pub(crate) fn icon_at(button: Button, region: Region) -> Button {
    button.with_size(icon_scale(region))
}

/// The size to give a kit button so its icon is drawn at the step of `region`: the kit draws the icon at three
/// quarters of it.
fn icon_scale(region: Region) -> gpui_component::Size {
    gpui_component::Size::Size(px(region.icon().px() / 0.75))
}

/// An icon at the step of the [`Region`] it sits in, tinted `color`; never shrinks inside a flex row.
///
/// The icon fills a square slot of that size, drawn at the slot times its [`crate::assets::Optics`] in whole pixels
/// and shifted so that its ink sits on the slot's centre.
pub fn icon_sized(name: IconName, color: Rgba, region: Region) -> impl IntoElement {
    mark_sized(&name.path(), color, region)
}

/// An [`icon_sized`] for any served SVG, such as a database's mark under `brands/`.
pub fn mark_sized(path: &str, color: Rgba, region: Region) -> impl IntoElement {
    let slot = region.icon().px();
    // A close cross sits beside a title and is sized to its x-height, so it is drawn as drawn rather than grown to
    // the weight of the icons beside it.
    let optics = match region {
        Region::Close => crate::assets::Optics::NONE,
        _ => crate::assets::optics(path),
    };
    let fitted = optics.fit(slot);
    div()
        .size(px(slot))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(crate::assets::raw_path(path))
                .size(px(fitted.side))
                .flex_none()
                .relative()
                .left(px(fitted.dx))
                .top(px(fitted.dy))
                .text_color(color),
        )
}

/// An [`icon_sized`] tinted with the text color it inherits, so it follows its control's idle, hovered, pressed and
/// disabled colors.
#[derive(IntoElement)]
pub struct Glyph {
    name: IconName,
    region: Region,
}

pub fn glyph(name: IconName, region: Region) -> Glyph {
    Glyph { name, region }
}

impl RenderOnce for Glyph {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = Rgba::from(window.text_style().color);
        icon_sized(self.name, color, self.region)
    }
}

/// The face of a text button: its label in the control type, and an icon before it at the button's step. The kit
/// sets a `small` button's text at 0.875 rem and its icon at 14 px, both off the type and icon scales, so the face is
/// drawn here as children.
pub trait Face: ParentElement + Sized {
    /// Sets the label, which is also what a screen reader announces.
    fn caption(self, label: impl Into<SharedString>) -> Self;
    /// Sets an icon and the label.
    fn icon_caption(self, name: IconName, label: impl Into<SharedString>) -> Self;
    /// Sets the label of a status bar button, in the label type.
    fn small_caption(self, label: impl Into<SharedString>) -> Self;
}

impl Face for Button {
    fn caption(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.accessibility_label(label.clone()).child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(text_size(TextRole::Control))
                .line_height(line_height(TextRole::Control))
                .font_weight(TextRole::Control.style().weight)
                .child(label),
        )
    }

    fn icon_caption(self, name: IconName, label: impl Into<SharedString>) -> Self {
        self.child(glyph(name, Region::Button)).caption(label)
    }

    fn small_caption(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.accessibility_label(label.clone()).child(
            div()
                .text_size(text_size(TextRole::Label))
                .line_height(line_height(TextRole::Label))
                .child(label),
        )
    }
}

/// Rows a PageUp or PageDown moves in a list.
const LIST_PAGE: usize = 8;

/// Key handler for the wrapper of a kit list that adds Home, End, PageUp and PageDown to the arrows and Enter the kit
/// binds. It moves the highlight only; Enter confirms it.
pub fn list_keys<D: ListDelegate>(
    list: &Entity<ListState<D>>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    let list = list.clone();
    move |event, window, cx| {
        let key = event.keystroke.key.as_str();
        if !matches!(key, "home" | "end" | "pageup" | "pagedown") {
            return;
        }
        list.update(cx, |state, cx| {
            let Some(last) = state.delegate().items_count(0, cx).checked_sub(1) else {
                return;
            };
            let at = state.selected_index().map_or(0, |ix| ix.row);
            let row = match key {
                "home" => 0,
                "end" => last,
                "pageup" => at.saturating_sub(LIST_PAGE),
                _ => (at + LIST_PAGE).min(last),
            };
            let ix = IndexPath::new(row);
            state.set_selected_index(Some(ix), window, cx);
            state.scroll_to_item(ix, ScrollStrategy::Top, window, cx);
            cx.notify();
        });
        cx.stop_propagation();
    }
}

/// A keyboard shortcut such as `Ctrl S` as the book's key chips (`.kbd`), one per key, or nothing when `keys` is empty.
/// Every shortcut shown next to a command comes from here, spelled by [`crate::workspace::actions::hint`].
pub fn kbd(tokens: &Tokens, keys: &str) -> Div {
    kbd_in(tokens.recessed, tokens.hairline, tokens.text_muted, keys)
}

/// The key chips in the given colors, for places that read them from the kit's theme instead of the tokens. Each key
/// is a chip of its own: a mono space inside one chip reads as a gap twice the chips' own.
pub fn kbd_in(fill: Rgba, edge: Rgba, text: Rgba, keys: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(space::TIGHT))
        .children(keys.split_whitespace().map(|key| {
            div()
                .h(height(Control::Chip))
                .min_w(px(20.0))
                .px(px(inset::ICON))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(radius(Component::Chip))
                .bg(fill)
                .border_1()
                .border_color(edge)
                .text_role(TextRole::Chip)
                .text_color(text)
                .whitespace_nowrap()
                .child(SharedString::from(key.to_string()))
        }))
}

/// A framed key cap such as "Enter", as tall as a chip.
pub fn keycap(tokens: &Tokens, keys: &str) -> Kbd {
    Kbd::label(SharedString::from(keys.to_string()))
        .h(height(Control::Chip))
        .min_w(px(20.0))
        .px(px(inset::ICON))
        .rounded(radius(Component::Chip))
        .bg(tokens.recessed)
        .border_1()
        .border_color(tokens.hairline)
        .font_family(MONO_FONT)
        .text_size(text_size(TextRole::Chip))
        .text_color(tokens.text_muted)
}

/// The kit size of a field whose text is the control type: the kit sets a custom-sized field's text at 0.875 of it.
fn field_size() -> gpui_component::Size {
    gpui_component::Size::Size(px(TextRole::Control.style().size / 0.875))
}

/// A single-line text field on `state`, as tall as a button, with the control type and the book's 8 px inset
/// (`.fi`).
///
/// The kit's `Input::h` only sizes a multi-line field and its sizes are in rems (19.5 px at `small`), so the height
/// goes through `Styled::h`, which the field applies after its own. Every text field of the app comes from here or
/// from [`textarea`].
pub fn input(state: &Entity<InputState>) -> Input {
    let input = Input::new(state).small();
    Styled::h(input, height(Control::Input))
        .px(px(inset::CONTROL))
        .text_size(text_size(TextRole::Control))
        .line_height(line_height(TextRole::Control))
}

/// The heights of a [`textarea`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    /// The height the Kit gives a text area, which grows with its text.
    Auto,
    /// About three lines, for a comment or a note.
    Short,
    /// About five lines, for a table of values.
    Regular,
    /// About eight lines, for the members of a class.
    Tall,
}

/// A multi-line text field on `state`, at one of the fixed heights.
pub fn textarea(state: &Entity<TextareaState>, lines: Lines) -> Textarea {
    let area = Textarea::new(state)
        .small()
        .text_size(text_size(TextRole::Control))
        .line_height(line_height(TextRole::Control));
    match lines {
        Lines::Auto => area,
        Lines::Short => area.h(px(72.0)),
        Lines::Regular => area.h(px(120.0)),
        Lines::Tall => area.h(px(160.0)),
    }
}

/// A [`textarea`] for a finger: at least [`Control::Touch`] tall, so one line lines up with a touch button beside it,
/// in the phone's list text; it grows with what is typed.
pub fn touch_textarea(state: &Entity<TextareaState>) -> Textarea {
    Textarea::new(state)
        .min_h(height(Control::Touch))
        .text_size(text_size(TextRole::Title))
        .line_height(line_height(TextRole::Title))
}

/// An [`input`] for a finger: [`Control::Touch`] tall, in the phone's list text.
pub fn touch_input(state: &Entity<InputState>) -> Input {
    Styled::h(Input::new(state), height(Control::Touch))
        .px(px(inset::CONTROL))
        .text_size(text_size(TextRole::Title))
        .line_height(line_height(TextRole::Title))
}

/// A multi-line editor without a frame, for text typed in place over a canvas, a page or a slide, inside a container
/// that draws the frame.
pub fn inline_textarea(state: &Entity<TextareaState>) -> Textarea {
    Textarea::new(state).appearance(false)
}

/// An [`inline_textarea`] typed in the size of the text it sits over, `size` pixels with lines `leading` times as
/// tall, for a text whose type scales with the page's zoom.
pub fn inline_textarea_sized(state: &Entity<TextareaState>, size: f32, leading: f32) -> Textarea {
    inline_textarea(state)
        .text_size(px(size))
        .line_height(px(size * leading))
}

/// A numeric field on `state`, as tall as a text field and in the same type.
pub fn number_input(state: &Entity<InputState>) -> NumberInput {
    NumberInput::new(state)
        .with_size(field_size())
        .h(height(Control::Input))
}

/// The looks a button can have. The set is closed: a screen picks one, and the size, the type and the corners follow
/// from it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Filled with the primary color; the main action of a dialog.
    Primary,
    /// Outlined, for secondary actions.
    Secondary,
    /// Filled with the danger color, for destructive actions.
    Danger,
    /// No frame until hovered, for actions inside a bar or a panel.
    Ghost,
    /// A square ghost button that holds one icon.
    Icon,
    /// A ghost button that grows with its content and takes its look from the caller, for cards, rows and chips.
    Surface,
}

/// The sizes a button can have.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Default,
    /// For the status bar, where a button is a line of text.
    Small,
    /// For the title bar: [`Control::Bar`] tall, its label inset as a field's.
    Bar,
}

/// The side of a [`ButtonVariant::Icon`] button at [`ButtonSize::Small`].
const ICON_BUTTON_SMALL: f32 = 24.0;

/// The one place a button is made: every button of the app comes from here or from a helper that calls it. Callers
/// add the content, the color and the layout, never a height, a text size or a corner radius.
///
/// Focus shows only when it came from the keyboard, as a 2 px ring in the focus color drawn on the button's own edge:
/// outlined buttons widen their border, the others carry a clear 2 px border that only takes the color. Their padding
/// makes up for it, so every text button keeps the same [`inset::BUTTON`].
pub fn control(id: impl Into<ElementId>, variant: ButtonVariant, size: ButtonSize) -> Button {
    let ring = crate::theme::live().ring;
    let button = Button::new(id).focus_ring(false);
    let (button, edge) = match variant {
        ButtonVariant::Primary => (button.primary(), 0.0),
        ButtonVariant::Secondary => (button.outline(), BORDER),
        ButtonVariant::Danger => (button.danger(), 0.0),
        ButtonVariant::Ghost | ButtonVariant::Icon | ButtonVariant::Surface => {
            (button.ghost(), 0.0)
        }
    };
    let button = if edge > 0.0 {
        button.focus_visible(move |style| style.border_2().border_color(ring))
    } else {
        button
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(move |style| style.border_color(ring))
    };
    let side = px(inset::BUTTON - if edge > 0.0 { edge } else { FOCUS_RING });
    let bar_side = px(inset::CONTROL - if edge > 0.0 { edge } else { FOCUS_RING });
    match (variant, size) {
        (ButtonVariant::Surface, _) => button.small().h_auto().flex_none(),
        (ButtonVariant::Icon, ButtonSize::Default) => button
            .with_size(icon_scale(Region::Button))
            .size(height(Control::IconButton))
            .flex_none(),
        (ButtonVariant::Icon, ButtonSize::Small) => button
            .with_size(icon_scale(Region::Close))
            .size(px(ICON_BUTTON_SMALL))
            .flex_none(),
        (_, ButtonSize::Default) => button
            .small()
            .h(height(Control::Button))
            .px(side)
            .text_size(text_size(TextRole::Control))
            .max_w_full(),
        (ButtonVariant::Icon, ButtonSize::Bar) => button
            .with_size(icon_scale(Region::TitleBar))
            .size(height(Control::Bar))
            .flex_none(),
        (_, ButtonSize::Bar) => button
            .small()
            .h(height(Control::Bar))
            .px(bar_side)
            .text_size(text_size(TextRole::Control))
            .max_w_full(),
        (_, ButtonSize::Small) => button.xsmall().compact(),
    }
}

/// Visual weight of a text button.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Quiet,
    Danger,
}

impl Kind {
    fn variant(self) -> ButtonVariant {
        match self {
            Kind::Primary => ButtonVariant::Primary,
            Kind::Quiet => ButtonVariant::Secondary,
            Kind::Danger => ButtonVariant::Danger,
        }
    }
}

/// A text button. The caller attaches `on_click` to the returned button.
pub fn button(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Button {
    control(id, kind.variant(), ButtonSize::Default).caption(label)
}

/// A text button of the title bar, as tall as the bar's other controls.
pub fn bar_button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind) -> Button {
    control(id, kind.variant(), ButtonSize::Bar).caption(label)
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
    content(control(id, kind.variant(), ButtonSize::Default))
}

/// A [`button_with`] of the title bar, as tall as the bar's other controls.
pub fn bar_button_with(
    id: impl Into<ElementId>,
    kind: Kind,
    content: impl FnOnce(Button) -> Button,
) -> Button {
    content(control(id, kind.variant(), ButtonSize::Bar))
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

/// An [`icon_button`] whose icon takes the step of `region`, for the title bar, a panel header or the rail.
pub fn region_icon_button(
    tokens: &Tokens,
    region: Region,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
) -> Button {
    tooltip_side(
        icon_button(tokens, id, name, active).with_size(icon_scale(region)),
        region,
    )
}

/// Puts a button's tooltip where it covers neither the button nor its neighbours in `region`: beside the rail's
/// column of tools, above or below a button elsewhere.
pub fn tooltip_side(button: Button, region: Region) -> Button {
    match region {
        Region::Rail => button.tooltip_placement(gpui_component::Placement::Right),
        _ => button,
    }
}

/// An [`icon_button`] that is disabled unless `enabled`.
pub fn icon_button_if(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    active: bool,
    enabled: bool,
) -> Button {
    control(id, ButtonVariant::Icon, ButtonSize::Default)
        .icon(Icon::new(name))
        .selected(active)
        .toggled(active)
        .disabled(!enabled)
}

/// An icon button of the title bar, as tall as the bar's other controls.
pub fn bar_icon_button(id: impl Into<ElementId>, name: IconName) -> Button {
    control(id, ButtonVariant::Icon, ButtonSize::Bar).icon(Icon::new(name))
}

/// A small close button for a corner of a panel or a card; its cross is drawn at the [`Region::Close`] step.
pub fn small_icon_button(id: impl Into<ElementId>, name: IconName) -> Button {
    control(id, ButtonVariant::Icon, ButtonSize::Small).icon(Icon::new(name))
}

/// A ghost button for a floating bar whose face the caller adds as children. `name` is both its tooltip and what a
/// screen reader announces; `active` raises it.
pub fn face_button(
    _tokens: &Tokens,
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    active: bool,
) -> Button {
    let name = name.into();
    control(id, ButtonVariant::Ghost, ButtonSize::Default)
        .flex_none()
        .selected(active)
        .toggled(active)
        .accessibility_label(name.clone())
        .tooltip(name)
}

/// How long a control's colors take to fade under the pointer; the kit's buttons fade over the same token.
pub fn hover_fade() -> std::time::Duration {
    crate::theme::tokens::Motion::new(false).fast
}

/// The one look of a borderless item the pointer can pick (a row, a tile, an option): the hover fill fading in under
/// the pointer, and the selected fill, at once, when `on`. Nothing moves.
pub fn pick_fill<E: gpui::InteractiveElement + Styled>(element: E, tokens: &Tokens, on: bool) -> E {
    let hover = tokens.hover;
    if on {
        element.bg(tokens.selected)
    } else {
        element
            .hover_transition(hover_fade())
            .hover(move |style| style.bg(hover))
    }
}

/// `button` as a pickable item: marked selected when `on`, which keeps its selected fill under the pointer instead
/// of the hover fill, and filled with the selected tint.
pub fn picked(button: Button, tokens: &Tokens, on: bool) -> Button {
    let button = button.selected(on);
    if on {
        button.bg(tokens.selected)
    } else {
        button
    }
}

/// The edge a bordered pickable item takes under the pointer: clearly darker than its resting hairline in both
/// themes, and lighter than the ink of a chosen one.
pub fn pick_hover_edge(tokens: &Tokens) -> Rgba {
    tokens.text_faint
}

/// The one look of a bordered item the pointer can pick (a picture choice, a card): its edge darkens under the
/// pointer and turns ink when `on`, never the accent. `group` names the element that takes the pointer when the
/// edge is drawn by a child of it.
pub fn pick_edge<E: gpui::InteractiveElement + Styled>(
    element: E,
    tokens: &Tokens,
    group: &'static str,
    on: bool,
) -> E {
    let hover = pick_hover_edge(tokens);
    if on {
        element.border_color(tokens.text)
    } else {
        element
            .border_color(tokens.hairline_strong)
            .group_hover(group, move |style| style.border_color(hover))
    }
}

/// A borderless ghost button whose content the caller adds as children and whose look the caller refines with
/// styles; for rows, chips and cells that must be reached with Tab and pressed with Enter or Space. Without a label
/// or `accessibility_label`, a screen reader reads its text content.
pub fn plain_button(id: impl Into<ElementId>) -> Button {
    control(id, ButtonVariant::Surface, ButtonSize::Default)
}

/// A [`plain_button`] for a card whose picture answers the pointer through [`pick_edge`]: it paints no fill of its
/// own under the pointer, so the card is not outlined twice.
pub fn card_button(id: impl Into<ElementId>, tokens: &Tokens, cx: &App) -> Button {
    use gpui_component::button::ButtonCustomVariant;
    plain_button(id).custom(ButtonCustomVariant::new(cx).foreground(tokens.text.into()))
}

/// Wraps a row of a lazily built list so it takes the width the list gives it, and its content wraps inside that width
/// instead of stretching the row.
pub fn list_row(row: AnyElement) -> AnyElement {
    div()
        .w_full()
        .min_w(px(0.0))
        .overflow_hidden()
        .child(row)
        .into_any_element()
}

/// The book's chip (`.chp`): a short code or count in the chip type on the recessed fill, or on the accent wash when
/// `on`.
pub fn chip(tokens: &Tokens, text: impl Into<SharedString>, on: bool) -> Div {
    div()
        .h(height(Control::Chip))
        .px(px(inset::CONTROL))
        .flex()
        .flex_none()
        .items_center()
        .rounded(radius(Component::Chip))
        .bg(if on {
            tokens.accent_wash
        } else {
            tokens.recessed
        })
        .text_color(if on {
            tokens.accent_text
        } else {
            tokens.text_muted
        })
        .text_role(TextRole::Chip)
        .whitespace_nowrap()
        .child(text.into())
}

/// The book's radio mark (`.rd`): a 16 px ring on the surface, filled with the primary ink around a surface dot when
/// `on`. The accent stays for selection and focus.
pub fn radio_mark(tokens: &Tokens, on: bool) -> Div {
    let mark = div()
        .size(px(RADIO_SIZE))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center();
    if on {
        return mark
            .bg(tokens.text)
            .child(div().size(px(RADIO_DOT)).rounded_full().bg(tokens.panel));
    }
    // The book draws a mark's ring in the hover border (`.ck`), not the hairline: on dark the hairline is lost.
    mark.bg(tokens.panel)
        .border_1()
        .border_color(tokens.border_hover)
}

/// Side of the radio mark, and of the surface dot left inside its 5 px ring when it is on.
const RADIO_SIZE: f32 = 16.0;
const RADIO_DOT: f32 = RADIO_SIZE - 2.0 * 5.0;

/// A small heading that separates groups of fields in a panel.
pub fn section_label(tokens: &Tokens, text: &str) -> impl IntoElement {
    div()
        .pt(px(space::ROWS))
        .pb(px(space::LABEL))
        .text_size(text_size(TextRole::Label))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text_muted)
        .child(SharedString::from(text.to_string()))
}

/// A bare on/off switch that runs `handler` with the requested value, for rows that bring their own label.
/// `name` is what a screen reader announces.
pub fn switch(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    name: &str,
    on: bool,
    handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Switch::new(id)
        .small()
        .color(tokens.text)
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
    switch_row(
        tokens,
        id,
        label,
        on,
        enabled,
        TextRole::Control,
        tokens.text,
        handler,
    )
}

/// A [`toggle`] among labelled fields: its label is set like the field captions beside it, so a panel of fields and
/// switches reads as one column of captions.
pub fn field_toggle(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    enabled: bool,
    handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    // The row reaches past the transparent focus ring on both sides, so its label and switch line up with the
    // captions and fields beside it.
    div()
        .mx(px(-FOCUS_RING))
        .pb(px(space::INSIDE))
        .child(switch_row(
            tokens,
            id,
            label,
            on,
            enabled,
            TextRole::Label,
            tokens.text_muted,
            handler,
        ))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)] // The two public rows differ only in the face of the label.
fn switch_row(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    enabled: bool,
    role: TextRole,
    color: Rgba,
    handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id = id.into();
    let label = SharedString::from(label.to_string());
    let on_row = Rc::new(handler);
    control(id.clone(), ButtonVariant::Ghost, ButtonSize::Default)
        .w_full()
        .px_0()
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
                .text_size(text_size(role))
                .text_color(if enabled { color } else { tokens.text_faint })
                .child(label),
        )
        .child(
            Switch::new((id, "switch"))
                .small()
                .color(tokens.text)
                .checked(on)
                .disabled(!enabled)
                .tab_stop(false),
        )
        .into_any_element()
}

/// A segmented control showing `options`, with the one at `selected` raised. The track hugs its options.
///
/// `on_pick` receives the clicked index, including when it is the current one.
pub fn segmented(
    _tokens: &Tokens,
    id: &str,
    options: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let track = TabBar::new(SharedString::from(id.to_string()))
        .segmented()
        .small()
        .selected_index(selected)
        .on_click(move |index, window, cx| on_pick(*index, window, cx))
        .children(
            options
                .iter()
                .map(|option| Tab::new().label(SharedString::from(option.to_string()))),
        );
    div().flex().child(track).into_any_element()
}

/// Segmented choices drawn as icons, each named by its label for screen readers, with `selected` raised.
pub fn segmented_icons(
    id: &'static str,
    icons: &[(gpui_kit_assets::IconName, &'static str)],
    selected: Option<usize>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    TabBar::new(id)
        .segmented()
        .small()
        .w_full()
        .when_some(selected, |bar, index| bar.selected_index(index))
        .on_click(move |index, window, cx| on_pick(*index, window, cx))
        .children(
            icons
                .iter()
                .map(|(icon, name)| Tab::new().icon(Icon::new(*icon)).aria_label(*name)),
        )
        .into_any_element()
}

/// One option of a [`select`]: its position in the list and what it shows.
#[derive(Clone)]
struct Choice {
    index: usize,
    label: SharedString,
}

impl SelectItem for Choice {
    type Value = usize;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &usize {
        &self.index
    }
}

type PickFn = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The Kit select behind a [`select`], kept across frames.
struct Picker {
    select: Entity<SelectState<Vec<Choice>>>,
    on_pick: PickFn,
    labels: Vec<SharedString>,
    chosen: Option<usize>,
    _confirm: Subscription,
}

fn choices(labels: &[SharedString]) -> Vec<Choice> {
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| Choice {
            index,
            label: label.clone(),
        })
        .collect()
}

/// A closed list of values, as the Kit's select: a field showing option `chosen` of `labels` that opens a menu of all
/// of them. `id` names the control across frames; `on_pick` gets the index of the option the user confirms.
pub fn select(
    window: &mut Window,
    cx: &mut App,
    id: &'static str,
    width: impl Into<Length> + Copy,
    name: impl Into<SharedString>,
    labels: Vec<SharedString>,
    chosen: Option<usize>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_pick: PickFn = Rc::new(on_pick);
    let picker = window.use_keyed_state(id, cx, |window, cx| {
        let select =
            cx.new(|cx| SelectState::new(choices(&labels), chosen.map(IndexPath::new), window, cx));
        let confirm = cx.subscribe_in(
            &select,
            window,
            |this: &mut Picker, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
                let SelectEvent::Confirm(Some(index)) = event else {
                    return;
                };
                let on_pick = this.on_pick.clone();
                on_pick(*index, window, cx);
            },
        );
        Picker {
            select,
            on_pick: on_pick.clone(),
            labels: labels.clone(),
            chosen,
            _confirm: confirm,
        }
    });
    picker.update(cx, |picker, cx| {
        picker.on_pick = on_pick;
        if picker.labels != labels {
            picker.labels = labels.clone();
            picker.select.update(cx, |select, cx| {
                select.set_items(choices(&labels), window, cx)
            });
        }
        if picker.chosen != chosen {
            picker.chosen = chosen;
            picker.select.update(cx, |select, cx| {
                select.set_selected_index(chosen.map(IndexPath::new), window, cx)
            });
        }
    });
    let state = picker.read(cx).select.clone();
    Select::new(&state)
        .id(id)
        .small()
        .w(width)
        .h(height(Control::Select))
        .text_size(text_size(TextRole::Control))
        .menu_width(width)
        .accessibility_label(name)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext};

    struct OneButton;

    impl Render for OneButton {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(control("one", ButtonVariant::Ghost, ButtonSize::Default).label("One"))
        }
    }

    /// Runs the frames `cx`'s window asked for, `after` later, and says how many callbacks they were.
    fn frame(cx: &mut VisualTestContext, after: std::time::Duration) -> usize {
        cx.executor().advance_clock(after);
        let ran = cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        ran
    }

    #[gpui::test]
    fn a_button_fades_under_the_pointer_and_then_asks_for_no_more_frames(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|_, _| OneButton);
        cx.run_until_parked();
        // The pointer starts at the origin, over the button.
        let away = gpui::point(px(400.0), px(400.0));
        cx.simulate_mouse_move(away, None, gpui::Modifiers::default());
        let tick = std::time::Duration::from_millis(16);
        while frame(cx, tick) > 0 {}
        for at in [gpui::point(px(10.0), px(10.0)), away] {
            cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
            assert!(frame(cx, tick) > 0, "the colors jumped at {at:?}");
            assert!(
                frame(cx, tick) > 0,
                "the fade ended after one frame at {at:?}"
            );
            frame(cx, hover_fade());
            frame(cx, tick);
            assert_eq!(frame(cx, tick), 0, "the fade never ended at {at:?}");
        }
    }

    /// Every source file of the crate, as its path under `src/` with `/` separators, and its text.
    fn sources() -> Vec<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root.clone()];
        let mut found = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let name = path
                        .strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    found.push((name, std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        assert!(found.len() > 100, "found only {} files", found.len());
        found
    }

    /// The files of `sources` that contain `needle` outside `allowed`.
    fn offenders(needle: &str, allowed: &[&str]) -> Vec<String> {
        sources()
            .into_iter()
            .filter(|(name, text)| !allowed.contains(&name.as_str()) && text.contains(needle))
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn every_dialog_is_framed_by_the_dialog_module() {
        let me = "ui.rs";
        assert_eq!(
            offenders("window.open_dialog(", &["shell/modal.rs", me]),
            Vec::<String>::new()
        );
        assert_eq!(
            offenders("gpui_component::dialog", &["ui/dialog.rs", me]),
            Vec::<String>::new()
        );
        assert_eq!(offenders("dialog_button(", &[me]), Vec::<String>::new());
    }

    #[test]
    fn icons_take_their_size_from_the_region_they_sit_in() {
        let allowed = ["ui.rs", "theme/tokens.rs", "assets/measure.rs"];
        assert_eq!(offenders("IconSize::", &allowed), Vec::<String>::new());
        assert_eq!(offenders("icon_scale(", &allowed), Vec::<String>::new());
        assert_eq!(
            offenders("with_icon_label(", &allowed),
            Vec::<String>::new()
        );
    }

    /// The gap, padding and margin calls of GPUI's builder.
    const SPACING_CALLS: [&str; 17] = [
        "gap", "gap_x", "gap_y", "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt",
        "mb", "ml", "mr",
    ];

    /// The text up to the parenthesis that closes the one just before `text`.
    fn argument(text: &str) -> &str {
        let mut depth = 1;
        for (at, c) in text.char_indices() {
            match c {
                '(' => depth += 1,
                ')' if depth == 1 => return &text[..at],
                ')' => depth -= 1,
                _ => {}
            }
        }
        text
    }

    /// Whether `argument` writes a number in place; halving or doubling a named size is a derivation, not a value.
    fn writes_a_number(argument: &str) -> bool {
        let argument = argument.replace("/ 2.0", "").replace("* 2.0", "");
        let mut previous = ' ';
        argument.chars().any(|c| {
            let number =
                c.is_ascii_digit() && !(previous.is_ascii_alphanumeric() || previous == '_');
            previous = c;
            number
        })
    }

    /// Whether `call` is one of GPUI's fixed spacing steps, such as `gap_2` or `mx_neg_1`, other than zero.
    fn is_spacing_step(call: &str) -> bool {
        SPACING_CALLS.iter().any(|base| {
            call.strip_prefix(base)
                .and_then(|rest| rest.strip_prefix('_'))
                .map(|step| step.strip_prefix("neg_").unwrap_or(step))
                .is_some_and(|step| step != "0" && step.starts_with(|c: char| c.is_ascii_digit()))
        })
    }

    #[test]
    fn spacing_comes_from_the_relation_tokens() {
        // A gap, padding or margin names a relation (`space::`, `inset::`), an optical exception (`optical::`) or a
        // size it derives from. A number in place, or a GPUI step such as `.gap_2()`, is a value with no relation
        // behind it. Slide content scales with the presentation (`* scale`): it is drawing, not spacing.
        let mut found = Vec::new();
        for (name, text) in sources() {
            if name.ends_with("tests.rs") || name.contains("/tests/") {
                continue;
            }
            let code = text
                .split("#[cfg(test)]\nmod tests {")
                .next()
                .unwrap_or_default();
            for (at, _) in code.match_indices('.') {
                let rest = &code[at + 1..];
                let length = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let (call, after) = rest.split_at(length);
                if let Some(open) = after.strip_prefix('(') {
                    let argument = argument(open);
                    let spacing = SPACING_CALLS.contains(&call);
                    if spacing && !argument.contains("scale") && writes_a_number(argument) {
                        found.push(format!("{name}: .{call}({argument})"));
                    }
                    if is_spacing_step(call) && argument.is_empty() {
                        found.push(format!("{name}: .{call}()"));
                    }
                }
            }
        }
        assert_eq!(found, Vec::<String>::new());
    }
    #[test]
    fn no_surface_carries_a_coloured_side_stripe() {
        // A thick border on one side of a card, toast, row or tab reads as a status stripe, which the design rules
        // never use. A side rule is a 1 px hairline; a state is a fill, an icon or a word.
        let mut found = Vec::new();
        for (name, text) in sources() {
            for side in ["l", "r", "t", "b"] {
                for width in 2..=8 {
                    let call = format!(".border_{side}_{width}(");
                    if text.contains(&call) {
                        found.push(format!("{name}: {call}"));
                    }
                }
            }
        }
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn hover_and_selection_come_from_the_pick_rule() {
        // A selected fill set by hand loses to the hover fill under the pointer, and a gliding or lifting hover is
        // not the app's: every pickable item goes through `picked`, `pick_fill` or `pick_edge`.
        let me = "ui.rs";
        assert_eq!(
            offenders("bg(tokens.selected)", &[me, "shell/titlebar.rs"]),
            Vec::<String>::new()
        );
        assert_eq!(offenders("ui::track", &[me]), Vec::<String>::new());
        assert_eq!(offenders("RowGlide", &[me]), Vec::<String>::new());
    }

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

    use gpui_component::list::{List, ListItem};
    use std::cell::RefCell;

    struct Thousand {
        drawn: Rc<RefCell<std::collections::BTreeSet<usize>>>,
    }

    impl ListDelegate for Thousand {
        type Item = ListItem;

        fn items_count(&self, _: usize, _: &App) -> usize {
            1_000
        }

        fn render_item(
            &mut self,
            ix: IndexPath,
            _: &mut Window,
            _: &mut Context<ListState<Self>>,
        ) -> Option<ListItem> {
            self.drawn.borrow_mut().insert(ix.row);
            Some(
                ListItem::new(ix.row)
                    .h(px(30.0))
                    .child(format!("row {}", ix.row)),
            )
        }

        fn set_selected_index(
            &mut self,
            _: Option<IndexPath>,
            _: &mut Window,
            _: &mut Context<ListState<Self>>,
        ) {
        }
    }

    struct Rows(Entity<ListState<Thousand>>);

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.0))
                .h(px(240.0))
                .on_key_down(list_keys(&self.0))
                .child(List::new(&self.0))
        }
    }

    fn thousand(
        cx: &mut TestAppContext,
    ) -> (
        &mut VisualTestContext,
        Entity<ListState<Thousand>>,
        Rc<RefCell<std::collections::BTreeSet<usize>>>,
    ) {
        cx.update(gpui_component::init);
        let drawn = Rc::new(RefCell::new(std::collections::BTreeSet::new()));
        let state = Rc::new(RefCell::new(None));
        let (_, cx) = cx.add_window_view({
            let drawn = drawn.clone();
            let state = state.clone();
            move |window, cx| {
                let list = cx.new(|cx| ListState::new(Thousand { drawn }, window, cx));
                *state.borrow_mut() = Some(list.clone());
                Rows(list)
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let list = state.borrow().clone().expect("the window built a list");
        cx.update(|window, cx| list.update(cx, |state, cx| state.focus(window, cx)));
        (cx, list, drawn)
    }

    #[gpui::test]
    fn a_list_of_a_thousand_rows_draws_only_the_visible_ones(cx: &mut TestAppContext) {
        let (_, _, drawn) = thousand(cx);
        let drawn = drawn.borrow();
        assert!(drawn.len() < 40, "{} rows were drawn", drawn.len());
        assert!(drawn.contains(&0));
    }

    #[gpui::test]
    fn arrows_home_and_end_move_the_highlight_of_a_list(cx: &mut TestAppContext) {
        let (cx, list, _) = thousand(cx);
        let row = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| list.read(cx).selected_index().map(|ix| ix.row))
        };
        cx.simulate_keystrokes("down down");
        assert_eq!(row(cx), Some(1));
        cx.simulate_keystrokes("end");
        assert_eq!(row(cx), Some(999));
        cx.simulate_keystrokes("pageup");
        assert_eq!(row(cx), Some(991));
        cx.simulate_keystrokes("home");
        assert_eq!(row(cx), Some(0));
    }
}

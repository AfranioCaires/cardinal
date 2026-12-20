//! The one frame of every modal dialog, on the kit's `Dialog` (the book's `.dlg`): fixed widths, a 20 px inset, the
//! title row with its close button (alone when the dialog has no title), a body that scrolls on its own while the footer stays, and a footer whose main
//! action is the last one on the right.
//!
//! `shell::modal` is the only caller of [`frame`]; a dialog's body and footer are built from the parts here.

use gpui::{
    div, px, AnyElement, App, Div, ElementId, IntoElement, ParentElement, SharedString, Styled,
    Window,
};
use gpui_component::button::Button;
use gpui_component::dialog::{Dialog, DialogEntrance};
use gpui_kit_assets::IconName;

use super::{Component, Control, Kind, Region, TextRole, TextRoleExt as _};
use crate::theme::tokens::{inset, optical, space};
use crate::theme::Tokens;

/// The widths a dialog can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    /// A question, a name or a notice.
    Small,
    /// A form, an export or a search.
    Medium,
    /// Settings, galleries and previews beside their options.
    Large,
}

impl Width {
    pub const fn px(self) -> f32 {
        match self {
            Width::Small => 400.0,
            Width::Medium => 560.0,
            Width::Large => 880.0,
        }
    }
}

/// How a dialog's content meets its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The inset, the title row and the footer of the frame.
    Form,
    /// No inset, title or footer: a window that lays out its own edges, such as Settings.
    Bare,
    /// As [`Layout::Bare`], for a search whose height follows its results: its top edge stays put while it changes.
    Search,
}

/// What a dialog shows around its body.
pub struct Spec {
    pub title: Option<SharedString>,
    pub width: Width,
    pub layout: Layout,
}

/// Puts `body` in `dialog` with the frame of `spec`, a close button in the title row that runs `close`, and `footer`
/// under the scrolling body.
pub fn frame(
    tokens: &Tokens,
    dialog: Dialog,
    spec: &Spec,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> Dialog {
    // The kit's default entrance drops the dialog from the window's top edge; it settles a few pixels into place
    // as it fades instead, the way every other surface arrives.
    let dialog = dialog
        .entrance(DialogEntrance::FadeSlide)
        .w(px(spec.width.px()))
        .rounded(super::radius(Component::Dialog))
        .overflow_hidden()
        .close_button(false)
        .child(body);
    match spec.layout {
        Layout::Search => return dialog.p_0(),
        Layout::Bare => return dialog.centered().p_0(),
        Layout::Form => {}
    }
    let dialog = dialog.centered().p(px(inset::DIALOG));
    let dialog = dialog.title(title_row(tokens, spec.title.clone(), close));
    match footer {
        Some(footer) => dialog.footer(footer),
        None => dialog,
    }
}

/// The title in the title type, and the close button on the right. The button's square overhangs the title's line
/// evenly above and below, and its glyph lines up with the body's right edge. A dialog without a title still has the
/// close button.
fn title_row(
    tokens: &Tokens,
    title: Option<SharedString>,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let overhang = (Control::IconButton.height() - TextRole::Title.style().line_height) / 2.0;
    div()
        .flex()
        .items_center()
        .gap(px(space::RELATED))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_role(TextRole::Title)
                .text_color(tokens.text)
                .children(title),
        )
        .child(
            super::region_icon_button(tokens, Region::Dialog, "dialog-close", IconName::X, false)
                .my(px(-overhang))
                .mr(px(-optical::GLYPH_INSET))
                .text_color(tokens.text_muted)
                // Last in the tab order, as the kit orders its own close button: opening a dialog focuses the
                // first control in that order, which must be the dialog's field or its first action.
                .tab_index(1)
                .accessibility_label(cardinal_i18n::tr!("shell.close"))
                .on_click(move |_, window, cx| close(window, cx)),
        )
}

/// The body's column: its groups [`space::GROUPS`] apart.
pub fn body() -> Div {
    div().flex().flex_col().gap(px(space::GROUPS))
}

/// A paragraph under the title that says what the dialog does.
pub fn description(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .text_role(TextRole::Body)
        .text_color(tokens.text_muted)
        .child(text.into())
}

/// A field with its label above it.
pub fn field(tokens: &Tokens, label: impl Into<SharedString>, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::LABEL))
        .min_w(px(0.0))
        .child(
            div()
                .text_role(TextRole::Label)
                .text_color(tokens.text_muted)
                .child(label.into()),
        )
        .child(control)
}

/// A text button of a dialog's footer.
pub fn action(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Kind,
) -> Button {
    super::button(tokens, id, label, kind)
}

/// A dialog's footer: side actions on the left, then the others with the main action last, on the right.
#[derive(Default)]
pub struct Footer {
    aside: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    main: Option<AnyElement>,
}

pub fn footer() -> Footer {
    Footer::default()
}

impl Footer {
    /// Adds something on the left: an action beside the dialog's purpose, or a summary.
    pub fn aside(mut self, element: impl IntoElement) -> Self {
        self.aside.push(element.into_any_element());
        self
    }

    /// Adds an action before the main one, such as Cancel.
    pub fn action(mut self, button: Button) -> Self {
        self.actions.push(button.into_any_element());
        self
    }

    /// Sets the action Enter runs, drawn last.
    pub fn main(mut self, button: Button) -> Self {
        self.main = Some(button.into_any_element());
        self
    }
}

impl IntoElement for Footer {
    type Element = Div;

    fn into_element(self) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .children(self.aside)
            .child(div().flex_1())
            .children(self.actions)
            .children(self.main)
    }
}

use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra::UI_ICON;
use cardinal_core::shapes::{Glyph, Widget, UI_ICONS};
use cardinal_core::Element;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// The wireframe widget element `element` draws, if it is one.
pub(super) fn widget_of(element: &Element) -> Option<Widget> {
    match element.glyph()? {
        Glyph::Ui(w) => Some(w),
        _ => None,
    }
}

/// Localized name of wireframe icon `name`.
fn icon_label(name: &str) -> &'static str {
    match name {
        "menu" => tr!("inspector.ui_icon.menu"),
        "user" => tr!("inspector.ui_icon.user"),
        "home" => tr!("inspector.ui_icon.home"),
        "settings" => tr!("inspector.ui_icon.settings"),
        "close" => tr!("inspector.ui_icon.close"),
        "plus" => tr!("inspector.ui_icon.plus"),
        "heart" => tr!("inspector.ui_icon.heart"),
        _ => tr!("inspector.ui_icon.search"),
    }
}

impl Workspace {
    /// The text of a wireframe table, one line per row with `|` between cells.
    pub(super) fn section_table_text(&self, tokens: &Tokens) -> Vec<AnyElement> {
        vec![
            ui::section_label(tokens, tr!("inspector.ui_table")).into_any_element(),
            self.tall_area(Area::Body, 120.0).into_any_element(),
            muted(tokens, tr!("inspector.ui_table_hint"))
                .pt(px(4.0))
                .into_any_element(),
        ]
    }

    /// The symbol picker of a wireframe icon; empty for any other element.
    pub(super) fn section_ui_icon(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if widget_of(element) != Some(Widget::Icon) {
            return Vec::new();
        }
        let current = cardinal_core::extra::ui_icon(&element.extra);
        let hov = tokens.hover;
        let chips = UI_ICONS.into_iter().map(|name| {
            let on = name == current;
            div()
                .id(SharedString::from(format!("ui-icon-{name}")))
                .px(px(7.0))
                .h(px(22.0))
                .flex()
                .items_center()
                .rounded(px(4.0))
                .border_1()
                .border_color([tokens.hairline_strong, tokens.accent][on as usize])
                .text_size(px(11.5))
                .text_color([tokens.text_muted, tokens.accent_text][on as usize])
                .cursor_pointer()
                .when(!on, |d| d.hover(move |s| s.bg(hov)))
                .child(icon_label(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_one(tr!("inspector.ui_icon_label"), cx, |diagram, id| {
                        if let Some(element) = diagram.get_mut(id) {
                            element.extra.insert(UI_ICON.into(), name.into());
                        }
                    })
                }))
        });
        vec![
            ui::section_label(tokens, tr!("inspector.ui_icon_label")).into_any_element(),
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .pb(px(6.0))
                .children(chips)
                .into_any_element(),
        ]
    }
}

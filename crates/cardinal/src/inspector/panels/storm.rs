use super::*;
use cardinal_i18n::tr;

use cardinal_core::shapes::Sticky;
use cardinal_core::storm::{color, set_kind, shape_id, sticky_of};
use cardinal_core::Element;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// Chips turning an Event Storming sticky note into another kind, each with a swatch of that kind's color;
    /// empty for anything else.
    pub(super) fn section_sticky(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(current) = sticky_of(element) else {
            return Vec::new();
        };
        let hov = tokens.hover;
        let chips = Sticky::ALL.into_iter().map(|k| {
            let on = k == current;
            let fill = color(k);
            let label = cardinal_core::shapes::def(shape_id(k)).map_or("", |d| d.label());
            div()
                .id(SharedString::from(format!("sticky-{}", shape_id(k))))
                .px(px(6.0))
                .h(px(22.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .rounded(px(4.0))
                .border_1()
                .border_color([tokens.hairline_strong, tokens.accent][on as usize])
                .text_size(px(11.5))
                .text_color([tokens.text_muted, tokens.accent_text][on as usize])
                .cursor_pointer()
                .when(!on, |d| d.hover(move |s| s.bg(hov)))
                .child(div().size(px(10.0)).rounded(px(2.0)).bg(gpui::rgb(
                    (fill.0 as u32) << 16 | (fill.1 as u32) << 8 | fill.2 as u32,
                )))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_one(tr!("inspector.sticky_kind"), cx, |diagram, id| {
                        if let Some(element) = diagram.get_mut(id) {
                            set_kind(element, k);
                        }
                    })
                }))
        });
        vec![
            ui::section_label(tokens, tr!("inspector.sticky_kind")).into_any_element(),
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

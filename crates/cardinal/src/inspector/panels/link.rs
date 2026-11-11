use super::*;
use cardinal_i18n::tr;

use cardinal_core::Element;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::doc::Document;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Where the element links to: an address box with a button that follows it, and the project's other diagrams to pick instead.
    pub(super) fn section_link(
        &self,
        t: &Tokens,
        doc: &Document,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let id = e.id;
        let mut field = div()
            .flex()
            .gap(px(6.0))
            .items_center()
            .child(div().flex_1().child(self.input(Key::Link)));
        if !e.link.is_empty() {
            field = field.child(
                ui::button(t, "link-open", tr!("inspector.open_link"), Kind::Quiet)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(id, cx))),
            );
        }
        let mut out = vec![div()
            .pt(px(10.0))
            .child(row(t, tr!("inspector.link"), field))
            .into_any_element()];
        let others: Vec<_> = doc
            .models()
            .into_iter()
            .filter(|(m, _, _)| *m != doc.active_model)
            .collect();
        if others.is_empty() {
            return out;
        }
        let hov = t.hover;
        let mut chips = div().flex().flex_wrap().gap(px(4.0)).pb(px(6.0));
        for (i, (model, _, name)) in others.into_iter().enumerate() {
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("link-model-{i}")))
                    .px(px(7.0))
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(t.hairline_strong)
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .child(SharedString::from(name))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.link_to_model(model.clone(), cx)),
                    ),
            );
        }
        out.push(
            muted(t, tr!("inspector.link_to_diagram"))
                .pb(px(4.0))
                .into_any_element(),
        );
        out.push(chips.into_any_element());
        out
    }
}

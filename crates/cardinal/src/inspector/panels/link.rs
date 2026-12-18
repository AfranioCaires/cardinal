use super::*;
use crate::theme::tokens::space;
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
        tokens: &Tokens,
        doc: &Document,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let id = element.id;
        let mut field = div().flex().gap(px(space::RELATED)).items_center().child(
            div()
                .flex_1()
                .child(self.input(Key::Link, tr!("inspector.link"))),
        );
        if !element.link.is_empty() {
            field = field.child(
                ui::button(tokens, "link-open", tr!("inspector.open_link"), Kind::Quiet)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(id, cx))),
            );
        }
        let mut out = vec![div()
            .pt(px(space::ROWS))
            .child(row(tokens, tr!("inspector.link"), field))
            .into_any_element()];
        let others: Vec<_> = doc
            .models()
            .into_iter()
            .filter(|(m, _, _)| *m != doc.active_model)
            .collect();
        if others.is_empty() {
            return out;
        }
        let mut chips = div()
            .flex()
            .flex_wrap()
            .gap(px(space::TIGHT))
            .pb(px(space::RELATED));
        for (i, (model, _, name)) in others.into_iter().enumerate() {
            chips = chips.child(
                ui::button(
                    tokens,
                    SharedString::from(format!("link-model-{i}")),
                    name,
                    Kind::Quiet,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.link_to_model(model.clone(), cx))),
            );
        }
        out.push(
            muted(tokens, tr!("inspector.link_to_diagram"))
                .pb(px(space::LABEL))
                .into_any_element(),
        );
        out.push(chips.into_any_element());
        out
    }
}

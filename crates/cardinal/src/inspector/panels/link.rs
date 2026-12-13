use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_4, SPACE_6};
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
        let mut field = div().flex().gap(px(SPACE_6)).items_center().child(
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
            .pt(px(SPACE_10))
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
        let mut chips = div().flex().flex_wrap().gap(px(SPACE_4)).pb(px(SPACE_6));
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
                .pb(px(SPACE_4))
                .into_any_element(),
        );
        out.push(chips.into_any_element());
        out
    }
}

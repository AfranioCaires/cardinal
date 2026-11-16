use super::*;
use cardinal_i18n::{tr, tr_n};

use cardinal_core::{Diagram, Element};
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// The whole panel for a group: how many elements it holds and a way to break it up.
    pub(super) fn panel_group(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let members = diagram
            .elements
            .iter()
            .filter(|x| x.owner == Some(element.id))
            .count();
        vec![
            muted(tokens, tr_n!("inspector.group_members_n", members)).into_any_element(),
            muted(tokens, tr!("inspector.group_hint"))
                .pt(px(6.0))
                .into_any_element(),
            div()
                .pt(px(12.0))
                .child(
                    ui::button(
                        tokens,
                        "group-ungroup",
                        tr!("inspector.ungroup"),
                        Kind::Quiet,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.ungroup_selection(cx))),
                )
                .into_any_element(),
        ]
    }

    /// The container switch for shapes that can hold others, with a count of what it holds when on.
    pub(super) fn section_container(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !element.kind.is_box() || element.parent.is_some() {
            return Vec::new();
        }
        let on = element.container;
        let mut out = vec![
            div().pt(px(10.0)).into_any_element(),
            ui::toggle(
                tokens,
                "shape-container",
                tr!("inspector.container"),
                on,
                true,
                cx.listener(move |this, _, _, cx| this.set_container(!on, cx)),
            ),
        ];
        if on {
            let held = diagram
                .elements
                .iter()
                .filter(|x| x.owner == Some(element.id))
                .count();
            out.push(muted(tokens, tr_n!("inspector.container_holds_n", held)).into_any_element());
        }
        out
    }
}

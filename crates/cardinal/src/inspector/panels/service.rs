use super::*;
use crate::theme::tokens::space;
use cardinal_i18n::tr;

use cardinal_core::{DiagramKind, Element};
use gpui::{AnyElement, Context, IntoElement};

use crate::panels::service::bindable_shape;
use crate::render::services;
use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The cloud service a system design shape stands for, with buttons choosing another, taking it off and switching
    /// between the shape and the bare icon; empty for shapes that can't stand for one.
    pub(super) fn section_service(
        &self,
        tokens: &Tokens,
        kind: DiagramKind,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(shape) = bindable_shape(element, kind) else {
            return Vec::new();
        };
        let icon = services::bound(element);
        let id = element.id;
        let bare = shape == cardinal_core::shapes::ICON_SHAPE;
        let name = icon.as_ref().map_or_else(
            || tr!("inspector.service_none").to_string(),
            |i| i.label().to_string(),
        );
        let card = icon
            .as_ref()
            .filter(|i| bare && i.role() != cardinal_core::shapes::ICON_SHAPE)
            .is_some();
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(space::RELATED))
            .pb(px(space::RELATED))
            .child(
                ui::button(
                    tokens,
                    "service-pick",
                    tr!("inspector.service_pick"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_service(id, cx))),
            )
            .when(icon.is_some() && !bare, |b| {
                b.child(
                    ui::button(
                        tokens,
                        "service-unbind",
                        tr!("inspector.service_unbind"),
                        ui::Kind::Quiet,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.unbind_service(id, cx))),
                )
                .child(
                    ui::button(
                        tokens,
                        "service-bare",
                        tr!("inspector.service_as_icon"),
                        ui::Kind::Quiet,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.show_service_as(id, false, cx)),
                    ),
                )
            })
            .when(card, |b| {
                b.child(
                    ui::button(
                        tokens,
                        "service-card",
                        tr!("inspector.service_as_card"),
                        ui::Kind::Quiet,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.show_service_as(id, true, cx)),
                    ),
                )
            });
        vec![
            row(tokens, tr!("inspector.service"), muted(tokens, &name)),
            buttons.into_any_element(),
        ]
    }
}

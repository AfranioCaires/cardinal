use super::*;
use cardinal_i18n::tr;

use cardinal_core::{DiagramKind, Element};
use gpui::{AnyElement, Context, IntoElement};

use crate::panels::service::service_shape;
use crate::render::services;
use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The cloud service a system design shape stands for, with buttons choosing another, taking it off and switching
    /// between the shape and the bare icon; empty for shapes that can't stand for one.
    pub(super) fn section_service(
        &self,
        t: &Tokens,
        kind: DiagramKind,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(shape) = service_shape(e) else {
            return Vec::new();
        };
        let icon = services::bound(e);
        if kind != DiagramKind::SystemDesign && icon.is_none() {
            return Vec::new();
        }
        let id = e.id;
        let bare = shape == "sys_icon";
        let name = icon.map_or_else(
            || tr!("inspector.service_none").to_string(),
            |i| i.label.to_string(),
        );
        let card = icon.filter(|i| bare && i.role() != "sys_icon").is_some();
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .pb(px(6.0))
            .child(
                ui::button(
                    t,
                    "service-pick",
                    tr!("inspector.service_pick"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_service(id, cx))),
            )
            .when(icon.is_some() && !bare, |b| {
                b.child(
                    ui::button(
                        t,
                        "service-unbind",
                        tr!("inspector.service_unbind"),
                        ui::Kind::Quiet,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.unbind_service(id, cx))),
                )
                .child(
                    ui::button(
                        t,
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
                        t,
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
            row(t, tr!("inspector.service"), muted(t, &name)),
            buttons.into_any_element(),
        ]
    }
}

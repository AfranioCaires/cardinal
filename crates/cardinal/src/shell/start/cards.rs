use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};

use super::catalog::{self, Category};
use super::starters::{example_of, preview};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Width of a card; the grid wraps as many as fit.
const CARD_W: f32 = 196.0;
/// Height of a card's picture.
const PREVIEW_H: f32 = 116.0;
/// Height of the lines under the name, which show the detail in up to two lines or, under the pointer, the two
/// buttons.
const FOOT_H: f32 = 32.0;
/// Height of one line of a card's detail.
const DETAIL_LINE: f32 = 15.0;

impl Workspace {
    /// One card per diagram kind in `kinds`. A click creates a blank diagram; under the pointer the card also
    /// offers its example.
    fn kind_cards(
        &self,
        t: &Tokens,
        kinds: impl Iterator<Item = DiagramKind>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let accent = t.accent;
        let cards = kinds.map(|kind| {
            let hovered = self.start_hover == Some(kind);
            let example = example_of(kind);
            let small = |id: String, label: &'static str, k: Kind| {
                ui::button(t, SharedString::from(id), label, k)
                    .h(px(22.0))
                    .px(px(8.0))
                    .text_size(px(11.5))
            };
            let foot = if hovered {
                div()
                    .h(px(FOOT_H))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        small(format!("blank-{kind:?}"), tr!("start.blank"), Kind::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.new_doc(kind, cx)
                            })),
                    )
                    .children(example.map(|s| {
                        small(
                            format!("example-{kind:?}"),
                            tr!("start.example"),
                            Kind::Quiet,
                        )
                        .tooltip(move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(s.detail()).build(w, cx)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.new_from_template(s, cx)
                        }))
                    }))
                    .into_any_element()
            } else {
                div()
                    .h(px(FOOT_H))
                    .w(px(CARD_W))
                    .text_size(px(11.5))
                    .line_height(px(DETAIL_LINE))
                    .text_color(t.text_muted)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(catalog::detail(kind))
                    .into_any_element()
            };
            div()
                .id(SharedString::from(format!("kind-{kind:?}")))
                .w(px(CARD_W))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .cursor_pointer()
                .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                    let away = this.start_hover.filter(|k| *k != kind);
                    this.start_hover = [away, Some(kind)][*inside as usize];
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.new_doc(kind, cx)))
                .child(
                    div()
                        .h(px(PREVIEW_H))
                        .rounded(px(6.0))
                        .bg(t.sheet)
                        .border_1()
                        .border_color([t.hairline, accent][hovered as usize])
                        .overflow_hidden()
                        .child(preview(kind, t)),
                )
                .child(
                    div()
                        .w(px(CARD_W))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(kind.label()),
                )
                .child(foot)
        });
        div().flex().flex_wrap().gap(px(16.0)).children(cards)
    }

    /// The cards of `c` under its name.
    pub(super) fn category_section(
        &self,
        t: &Tokens,
        c: Category,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(c.label()),
            )
            .child(self.kind_cards(t, catalog::templates(Some(c)), cx))
            .into_any_element()
    }
}

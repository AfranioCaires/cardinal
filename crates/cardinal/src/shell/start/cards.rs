use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::tooltip::Tooltip;

use super::catalog::{self, Category};
use super::starters::{cover, picture};
use crate::templates::Template;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Width of a blank tile and of a template card; the grids wrap as many as fit.
const CARD_W: f32 = 196.0;
/// Height of a blank tile.
const TILE_H: f32 = 44.0;
/// Height of a template card's cover.
const COVER_H: f32 = 116.0;

/// A titled block of the start screen.
fn block(title: &'static str, body: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(body)
        .into_any_element()
}

/// A wrapping grid of `items`.
fn grid(items: Vec<AnyElement>) -> impl IntoElement {
    div().flex().flex_wrap().gap(px(12.0)).children(items)
}

impl Workspace {
    /// One tile per kind in `kinds`, each creating a blank diagram of its kind and nothing else.
    fn blank_tiles(
        &self,
        t: &Tokens,
        kinds: impl Iterator<Item = DiagramKind>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let accent = t.accent;
        kinds
            .map(|kind| {
                div()
                    .id(SharedString::from(format!("blank-{kind:?}")))
                    .w(px(CARD_W))
                    .h(px(TILE_H))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .bg(t.panel)
                    .border_1()
                    .border_color(t.hairline)
                    .cursor_pointer()
                    .hover(move |s| s.border_color(accent))
                    .tooltip(move |w, cx| Tooltip::new((crate::kinds::ui(kind).detail)()).build(w, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_doc(kind, cx)))
                    .child(
                        div()
                            .w(px(34.0))
                            .h(px(24.0))
                            .flex_none()
                            .child(super::thumb::thumbnail(kind, t.text_muted, t.panel)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(kind.label()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// One card per template in `templates`, each opening its template and nothing else.
    fn template_cards(
        &self,
        t: &Tokens,
        templates: impl Iterator<Item = Template>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let accent = t.accent;
        templates
            .map(|s| {
                div()
                    .id(SharedString::from(format!("template-{s:?}")))
                    .w(px(CARD_W))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .rounded(px(8.0))
                    .bg(t.panel)
                    .border_1()
                    .border_color(t.hairline)
                    .cursor_pointer()
                    .hover(move |st| st.border_color(accent))
                    .tooltip(move |w, cx| Tooltip::new(s.detail()).build(w, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_from_template(s, cx)))
                    .child(
                        div()
                            .h(px(COVER_H))
                            .rounded(px(5.0))
                            .bg(t.sheet)
                            .overflow_hidden()
                            .child(cover(s, t)),
                    )
                    .child(
                        div()
                            .px(px(2.0))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(s.label()),
                    )
                    .child(
                        div()
                            .px(px(2.0))
                            .pb(px(2.0))
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .truncate()
                            .child(s.kind.label()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The blank tiles and the template cards of `filter`, or of every category when it is `None`.
    pub(super) fn create_blocks(
        &self,
        t: &Tokens,
        filter: Option<Category>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let tiles = self.blank_tiles(t, catalog::templates(filter), cx);
        let cards = self.template_cards(t, catalog::examples(filter), cx);
        let mut out = vec![block(tr!("start.new_blank"), grid(tiles))];
        if !cards.is_empty() {
            out.push(block(tr!("start.templates"), grid(cards)));
        }
        if filter.is_none() && !self.my_templates.is_empty() {
            out.push(self.mine_block(t, cx));
        }
        out
    }

    /// The user's templates, each card opening its template; a right click asks to remove it.
    pub(super) fn mine_block(&self, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        if self.my_templates.is_empty() {
            return block(
                tr!("start.mine"),
                div()
                    .text_size(px(13.0))
                    .text_color(t.text_muted)
                    .child(tr!("start.mine_empty")),
            );
        }
        let accent = t.accent;
        let cards = self
            .my_templates
            .iter()
            .enumerate()
            .map(|(i, m)| {
                div()
                    .id(SharedString::from(format!("mine-{i}")))
                    .w(px(CARD_W))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .rounded(px(8.0))
                    .bg(t.panel)
                    .border_1()
                    .border_color(t.hairline)
                    .cursor_pointer()
                    .hover(move |st| st.border_color(accent))
                    .tooltip(|w, cx| Tooltip::new(tr!("start.mine_tip")).build(w, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_from_mine(i, cx)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, _, window, cx| this.ask_remove_mine(i, window, cx)),
                    )
                    .child(
                        div()
                            .h(px(COVER_H))
                            .rounded(px(5.0))
                            .bg(t.sheet)
                            .overflow_hidden()
                            .child(picture(&m.diagram, t)),
                    )
                    .child(
                        div()
                            .px(px(2.0))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(SharedString::from(m.name.clone())),
                    )
                    .child(
                        div()
                            .px(px(2.0))
                            .pb(px(2.0))
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .truncate()
                            .child(m.diagram.kind.label()),
                    )
                    .into_any_element()
            })
            .collect();
        block(tr!("start.mine"), grid(cards))
    }
}

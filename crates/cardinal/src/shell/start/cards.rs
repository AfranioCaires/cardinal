use crate::theme::tokens::{inset, space};
use std::cell::Cell;
use std::rc::Rc;

use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Bounds, Context, FontWeight, IntoElement, KeyDownEvent,
    Pixels, SharedString, Styled,
};
use gpui_component::button::Button;

use super::parts::{self, thumb};
use super::peek::{anchor_for, PeekKey};
use super::starters::{cover, picture};
use super::thumb::thumbnail;
use crate::templates::Template;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Kinds listed before "Show all".
pub(super) const KINDS_SHOWN: usize = 18;

/// Widest a "used by you" tile grows: the board draws them 177 px wide, so a wide window keeps them that size.
const USED_TILE_MAX_W: f32 = 196.0;

/// Width of a document card; its cover keeps the A4 proportion.
const PAPER_W: f32 = 160.0;

impl Workspace {
    /// `card` wrapped so that resting the pointer on it, or pressing Space on it, opens the preview of `key`, and Space
    /// again closes it.
    pub(super) fn peekable(
        &self,
        id: &str,
        key: PeekKey,
        card: Button,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.peekable_box(id, key, None, card, cx)
    }

    fn peekable_box(
        &self,
        id: &str,
        key: PeekKey,
        width: Option<f32>,
        card: Button,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let for_hover = (key.clone(), bounds.clone());
        let wrapper = div()
            .on_children_prepainted({
                let bounds = bounds.clone();
                move |all, _, _| {
                    if let Some(first) = all.first() {
                        bounds.set(*first);
                    }
                }
            })
            .id(SharedString::from(format!("peek-{id}")));
        let wrapper = match width {
            Some(width) => wrapper.w(px(width)).flex_none(),
            None => wrapper.w_full().min_w(px(0.0)),
        };
        wrapper
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let (key, bounds) = &for_hover;
                this.peek_card_hover(key.clone(), bounds.get(), *hovered, cx)
            }))
            .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key != "space" || event.keystroke.modifiers.modified() {
                    return;
                }
                if this.start.peek.is_some() {
                    this.close_peek(cx);
                } else {
                    this.open_peek(key.clone(), anchor_for(bounds.get()), cx);
                }
                cx.stop_propagation();
            }))
            .child(card)
            .into_any_element()
    }

    /// A compact row that creates a blank diagram of `kind`; `focused` marks the one Enter will pick.
    pub(super) fn kind_row(
        &self,
        tokens: &Tokens,
        kind: DiagramKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        ui::plain_button(SharedString::from(format!("blank-{kind:?}")))
            .w_full()
            .h(px(42.0))
            .px(px(inset::CONTROL))
            .rounded(ui::radius(ui::Component::ListRow))
            .flex()
            .items_center()
            .justify_start()
            .gap(px(space::RELATED))
            .tooltip((crate::kinds::ui(kind).detail)())
            .on_click(cx.listener(move |this, _, _, cx| this.open_blank(kind, cx)))
            .child(
                div()
                    .w(px(46.0))
                    .h(ui::height(ui::Control::ListRow))
                    .p(px(inset::ICON))
                    .flex_none()
                    .rounded(ui::radius(ui::Component::ListRow))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .child(thumbnail(kind, tokens.text_muted, tokens.panel)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(kind.label()),
            )
            .into_any_element()
    }

    /// A large tile that creates a blank diagram of `kind`, for the kinds the user reaches for most.
    pub(super) fn kind_tile(
        &self,
        tokens: &Tokens,
        kind: DiagramKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        ui::card_button(SharedString::from(format!("used-{kind:?}")), tokens, cx)
            .group(parts::CARD)
            .w_full()
            .max_w(px(USED_TILE_MAX_W))
            .p_0()
            .tooltip((crate::kinds::ui(kind).detail)())
            .on_click(cx.listener(move |this, _, _, cx| this.open_blank(kind, cx)))
            .child(
                parts::stack(space::RELATED)
                    .child(thumb(
                        tokens,
                        1.75,
                        inset::PANEL,
                        thumbnail(kind, tokens.text_muted, tokens.panel).into_any_element(),
                    ))
                    .child(
                        div()
                            .w_full()
                            .text_size(ui::text_size(ui::TextRole::Body))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(kind.label()),
                    ),
            )
            .into_any_element()
    }

    /// A card that opens a copy of `template`, with a preview.
    pub(super) fn example_card(
        &self,
        tokens: &Tokens,
        template: Template,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = format!("template-{template:?}");
        let body = parts::stack(space::RELATED)
            .child(thumb(
                tokens,
                1.6,
                inset::CARD,
                cover(template, tokens, false),
            ))
            .child(
                div()
                    .w_full()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(template.label()),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(parts::tag(tokens, (crate::kinds::ui(template.kind).chip)()))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .truncate()
                            .child(crate::kinds::ui(template.kind).category.label()),
                    ),
            );
        let card = ui::card_button(SharedString::from(id.clone()), tokens, cx)
            .group(parts::CARD)
            .w_full()
            .p_0()
            .on_click(cx.listener(move |this, _, _, cx| this.new_from_template(template, cx)))
            .child(body);
        self.peekable(&id, PeekKey::Example(template), card, cx)
    }

    /// One card per bundled document template in the content language whose name or description holds `query`,
    /// and that is filed under `category` when one is given: the blank page first, each opening a new document on
    /// click.
    pub(super) fn paper_cards(
        &self,
        tokens: &Tokens,
        query: &str,
        category: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let language = cardinal_i18n::language().to_string();
        let blank = crate::paper::BLANK_TEMPLATE;
        let mut templates: Vec<_> = cardinal_paper::builtin_templates(&language)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|t| super::catalog::matches(query, &[&t.title, &t.description]))
            .filter(|t| t.slug == blank || category.is_none_or(|c| t.category == c))
            .collect();
        templates.sort_by_key(|t| t.slug != blank);
        templates
            .into_iter()
            .enumerate()
            .map(|(index, template)| {
                let slug = template.slug.clone();
                let is_blank = slug == blank;
                let key = (language.clone(), slug.clone());
                let covers = &self.paper.covers;
                let cover = covers
                    .thumbs
                    .get(&key)
                    .or_else(|| covers.images.get(&key))
                    .cloned();
                let page = ui::pick_edge(
                    div()
                        .w_full()
                        .aspect_ratio(210.0 / 297.0)
                        .rounded(ui::radius(ui::Component::Chip))
                        .overflow_hidden()
                        .bg(gpui::white())
                        .border_1(),
                    tokens,
                    parts::CARD,
                    false,
                )
                .flex()
                .items_center()
                .justify_center()
                .child(match cover.filter(|_| !is_blank) {
                    Some(image) => gpui::img(gpui::ImageSource::Render(image))
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover)
                        .into_any_element(),
                    None => ui::icon_sized(
                        gpui_kit_assets::IconName::Plus,
                        tokens.text_faint,
                        ui::Region::Placeholder,
                    )
                    .into_any_element(),
                });
                let body = parts::stack(space::RELATED)
                    .child(page)
                    .child(
                        div()
                            .w_full()
                            .mt(px(space::LABEL))
                            // Two lines, always: a long name wraps whole instead of losing its end, and the
                            // cards of a row keep one height.
                            .h(ui::line_height(ui::TextRole::Code) * 2.0)
                            .text_size(ui::text_size(ui::TextRole::Body))
                            .line_height(ui::line_height(ui::TextRole::Code))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_normal()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(SharedString::from(template.title.clone())),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .truncate()
                            .child(SharedString::from(template.description)),
                    );
                let id = format!("paper-template-{slug}");
                let hover_slug = slug.clone();
                let card = ui::card_button(SharedString::from(id.clone()), tokens, cx)
                    .group(parts::CARD)
                    .w(px(PAPER_W))
                    .p_0()
                    .debug_selector(|| format!("paper-card-{index}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_paper_doc(&slug, cx)))
                    .child(body);
                if is_blank {
                    card.into_any_element()
                } else {
                    self.peekable_box(&id, PeekKey::Paper(hover_slug), Some(PAPER_W), card, cx)
                }
            })
            .collect()
    }

    /// The user's templates, each card opening its template; a right click asks to remove it.
    pub(super) fn mine_cards(
        &self,
        tokens: &Tokens,
        query: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.my_templates
            .iter()
            .enumerate()
            .filter(|(_, m)| super::catalog::matches(query, &[&m.name, m.diagram.kind.label()]))
            .map(|(i, m)| {
                ui::card_button(SharedString::from(format!("mine-{i}")), tokens, cx)
                    .group(parts::CARD)
                    .w_full()
                    .p_0()
                    .tooltip(tr!("start.mine_tip"))
                    .on_click(cx.listener(move |this, _, _, cx| this.new_from_mine(i, cx)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, _, window, cx| this.ask_remove_mine(i, window, cx)),
                    )
                    .child(
                        parts::stack(space::RELATED)
                            .child(thumb(tokens, 1.6, inset::CARD, picture(&m.diagram, tokens)))
                            .child(
                                div()
                                    .w_full()
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(SharedString::from(m.name.clone())),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(ui::text_size(ui::TextRole::Control))
                                    .text_color(tokens.text_muted)
                                    .truncate()
                                    .child(m.diagram.kind.label()),
                            ),
                    )
                    .into_any_element()
            })
            .collect()
    }
}

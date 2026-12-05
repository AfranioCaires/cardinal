use std::path::PathBuf;
use std::time::Duration;

use cardinal_i18n::tr;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, Bounds, Context,
    FontWeight, IntoElement, Pixels, Point, SharedString,
};

use super::parts::{middle, tag};
use super::starters::cover;
use crate::templates::Template;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// How long the pointer rests on a card before its preview opens.
const OPEN_AFTER: Duration = Duration::from_millis(350);
/// How long a preview outlives the pointer leaving both the card and itself.
const CLOSE_AFTER: Duration = Duration::from_millis(150);

/// What a preview shows.
#[derive(Clone, PartialEq, Debug)]
pub enum PeekKey {
    Example(Template),
    Recent(PathBuf),
    /// A document template, by slug.
    Paper(String),
}

/// The open preview: what it shows and the window position its top left corner sits at.
#[derive(Clone, Debug)]
pub struct Peek {
    pub key: PeekKey,
    pub at: Point<Pixels>,
}

/// Where the pointer is, which decides when a preview opens and closes.
#[derive(Default)]
pub struct PeekPointer {
    card: Option<PeekKey>,
    over_panel: bool,
}

/// The window position a preview of the card at `bounds` opens at: over its right half, below its top edge.
pub(super) fn anchor_for(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(
        bounds.origin.x + bounds.size.width * 0.5,
        bounds.origin.y + px(24.0),
    )
}

impl Workspace {
    /// Opens the preview of `key` at `at`.
    pub fn open_peek(&mut self, key: PeekKey, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.start.peek = Some(Peek { key, at });
        cx.notify();
    }

    /// Closes the preview, if one is open.
    pub fn close_peek(&mut self, cx: &mut Context<Self>) {
        self.start.pointer = PeekPointer::default();
        if self.start.peek.take().is_some() {
            cx.notify();
        }
    }

    /// The pointer entered or left the card of `key`: opens its preview after a rest, or closes the open one once the
    /// pointer is on neither.
    pub(super) fn peek_card_hover(
        &mut self,
        key: PeekKey,
        bounds: Bounds<Pixels>,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if !hovered {
            if self.start.pointer.card.as_ref() == Some(&key) {
                self.start.pointer.card = None;
            }
            self.close_peek_later(cx);
            return;
        }
        self.start.pointer.card = Some(key.clone());
        let at = anchor_for(bounds);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(OPEN_AFTER).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                if this.start.pointer.card.as_ref() == Some(&key) {
                    this.open_peek(key, at, cx);
                }
            });
        })
        .detach();
    }

    fn peek_panel_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.start.pointer.over_panel = hovered;
        if !hovered {
            self.close_peek_later(cx);
        }
    }

    fn close_peek_later(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLOSE_AFTER).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                if this.start.pointer.card.is_none() && !this.start.pointer.over_panel {
                    this.close_peek(cx);
                }
            });
        })
        .detach();
    }

    /// The open preview drawn above the start screen, kept inside the window.
    pub(super) fn render_peek(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let peek = self.start.peek.clone()?;
        let (width, body) = match &peek.key {
            PeekKey::Example(template) => (400.0, self.example_peek(tokens, *template, cx)),
            PeekKey::Recent(path) => (400.0, self.recent_peek(tokens, path, cx)),
            PeekKey::Paper(slug) => (500.0, self.paper_peek(tokens, slug, cx)),
        };
        let panel = div()
            .id("start-peek")
            .w(px(width))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow_md()
            .on_hover(
                cx.listener(|this, hovered: &bool, _, cx| this.peek_panel_hover(*hovered, cx)),
            )
            .child(body);
        Some(
            deferred(
                anchored()
                    .position(peek.at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(px(16.0))
                    .child(panel),
            )
            .with_priority(gpui_base::POPUP_PRIORITY)
            .into_any_element(),
        )
    }

    fn peek_rows(&self, tokens: &Tokens, rows: Vec<(&'static str, String)>) -> impl IntoElement {
        div()
            .mt(px(8.0))
            .flex()
            .flex_col()
            .children(rows.into_iter().map(|(label, value)| {
                div()
                    .mt(px(6.0))
                    .flex()
                    .gap(px(12.0))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .w(px(74.0))
                            .flex_none()
                            .text_color(tokens.text_muted)
                            .child(label),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .flex_1()
                            .truncate()
                            .child(SharedString::from(value)),
                    )
            }))
    }

    fn peek_title(&self, title: impl Into<SharedString>) -> impl IntoElement {
        div()
            .pt(px(12.0))
            .px(px(4.0))
            .text_size(px(15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .child(title.into())
    }

    /// The key cap that names how the preview closes, drawn over a picture.
    fn peek_key_cap(&self, tokens: &Tokens) -> impl IntoElement {
        div()
            .absolute()
            .top(px(8.0))
            .right(px(8.0))
            .px(px(6.0))
            .h(px(20.0))
            .flex()
            .items_center()
            .rounded(px(4.0))
            .bg(tokens.recessed)
            .text_color(tokens.text_muted)
            .font_family(MONO_FONT)
            .text_size(px(11.0))
            .child(tr!("start.peek.key"))
    }

    fn example_peek(
        &self,
        tokens: &Tokens,
        template: Template,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let diagram = template.build();
        let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
        let shapes = diagram.elements.len() - lines;
        let category = crate::kinds::ui(template.kind).category;
        div()
            .child(
                div()
                    .relative()
                    .h(px(210.0))
                    .p(px(18.0))
                    .rounded(px(8.0))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .overflow_hidden()
                    .child(cover(template, tokens))
                    .child(self.peek_key_cap(tokens)),
            )
            .child(self.peek_title(template.label()))
            .child(
                div()
                    .px(px(4.0))
                    .mt(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(tag(tokens, (crate::kinds::ui(template.kind).chip)()))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(tokens.text_muted)
                            .child(category.label()),
                    ),
            )
            .child(div().px(px(4.0)).child(self.peek_rows(
                tokens,
                vec![
                    (tr!("start.peek.about"), template.detail().to_string()),
                    (
                        tr!("start.peek.contents"),
                        tr!("start.peek.counts", shapes = shapes, links = lines),
                    ),
                ],
            )))
            .child(
                div().px(px(4.0)).mt(px(14.0)).child(
                    ui::dialog_button(tokens, "peek-open", tr!("start.open_copy"), Kind::Primary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.close_peek(cx);
                            this.new_from_template(template, cx)
                        })),
                ),
            )
            .into_any_element()
    }

    fn recent_peek(&self, tokens: &Tokens, path: &PathBuf, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.recent_rows().into_iter().find(|r| &r.path == path) else {
            return div().into_any_element();
        };
        let open = path.clone();
        let reveal = path.clone();
        div()
            .child(
                div()
                    .relative()
                    .h(px(210.0))
                    .p(px(18.0))
                    .rounded(px(8.0))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .overflow_hidden()
                    .child(row.picture(tokens))
                    .child(self.peek_key_cap(tokens)),
            )
            .child(self.peek_title(row.name.clone()))
            .child(
                div()
                    .px(px(4.0))
                    .mt(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(tag(tokens, row.tag.clone())),
            )
            .child(div().px(px(4.0)).child(self.peek_rows(
                tokens,
                vec![
                    (tr!("start.peek.folder"), middle(&row.dir, 48)),
                    (tr!("start.peek.modified"), row.modified.clone()),
                ],
            )))
            .child(
                div()
                    .px(px(4.0))
                    .mt(px(14.0))
                    .flex()
                    .gap(px(8.0))
                    .child(
                        ui::dialog_button(tokens, "peek-open", tr!("start.open"), Kind::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_peek(cx);
                                this.open_path(&open, cx)
                            })),
                    )
                    .child(
                        ui::dialog_button(
                            tokens,
                            "peek-reveal",
                            tr!("start.show_in_folder"),
                            Kind::Quiet,
                        )
                        .on_click(move |_, _, _| crate::io::reveal(&reveal)),
                    ),
            )
            .into_any_element()
    }

    fn paper_peek(&self, tokens: &Tokens, slug: &str, cx: &mut Context<Self>) -> AnyElement {
        let language = cardinal_i18n::language().to_string();
        let Some(template) = cardinal_paper::builtin_templates(&language)
            .into_iter()
            .filter_map(Result::ok)
            .find(|t| t.slug == slug)
        else {
            return div().into_any_element();
        };
        let key = (language, slug.to_string());
        let first = self.paper.covers.images.get(&key).cloned();
        let (second, pages) = self
            .paper
            .covers
            .second
            .get(&key)
            .cloned()
            .unwrap_or((None, 0));
        let sections: Vec<String> = template
            .blocks
            .iter()
            .filter_map(|b| match b {
                cardinal_core::paper::BlockKind::Heading { level, text } if *level <= 2 => {
                    Some(text.text.clone())
                }
                _ => None,
            })
            .take(5)
            .collect();
        let page = |image: Option<std::sync::Arc<gpui::RenderImage>>| {
            div()
                .flex_1()
                .aspect_ratio(210.0 / 297.0)
                .rounded(px(6.0))
                .overflow_hidden()
                .bg(gpui::white())
                .border_1()
                .border_color(tokens.hairline)
                .children(image.map(|image| {
                    gpui::img(gpui::ImageSource::Render(image))
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover)
                }))
        };
        let slug = slug.to_string();
        div()
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(page(first))
                    .children(second.map(|image| page(Some(image)))),
            )
            .child(self.peek_title(template.title))
            .child(div().px(px(4.0)).child(self.peek_rows(
                tokens,
                vec![
                    (tr!("start.peek.sections"), sections.join(", ")),
                    (tr!("start.peek.pages"), pages.to_string()),
                ],
            )))
            .child(
                div()
                    .px(px(4.0))
                    .mt(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .h(px(20.0))
                            .flex()
                            .items_center()
                            .rounded(px(4.0))
                            .bg(tokens.recessed)
                            .text_color(tokens.text_muted)
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .child(tr!("start.peek.key")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(tokens.text_muted)
                            .child(tr!("start.peek.closes")),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::dialog_button(
                            tokens,
                            "peek-use",
                            tr!("start.use_template"),
                            Kind::Primary,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.close_peek(cx);
                            this.new_paper_doc(&slug, cx)
                        })),
                    ),
            )
            .into_any_element()
    }
}

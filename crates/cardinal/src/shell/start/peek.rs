use crate::theme::tokens::{inset, space};
use std::path::PathBuf;

use cardinal_core::paper::BlockKind;
use cardinal_i18n::tr;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, Bounds, Context,
    FontWeight, IntoElement, Pixels, Point, SharedString, Task, Window,
};

use super::parts::{middle, tag};
use crate::starters::{counts, cover};
use crate::templates::Template;
use crate::theme::tokens::{PREVIEW_CLOSE_DELAY, PREVIEW_DELAY, PREVIEW_GRACE};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::motion::{self, Presence};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// What a preview shows.
#[derive(Clone, PartialEq, Debug)]
pub enum PeekKey {
    Example(Template),
    Recent(PathBuf),
    /// A document template, by slug.
    Paper(String),
}

/// The open preview: what it shows, the window position its top left corner sits at, and its arrival or departure.
#[derive(Clone, Debug)]
pub struct Peek {
    pub key: PeekKey,
    pub at: Point<Pixels>,
    pub presence: Presence,
}

/// Where the pointer is, which decides when a preview opens and closes.
#[derive(Default)]
pub struct PeekPointer {
    card: Option<PeekKey>,
    over_panel: bool,
    open_task: Option<Task<()>>,
    close_task: Option<Task<()>>,
    /// Until when a closed preview leaves the next card's preview opening at once.
    warm_until: Option<web_time::Instant>,
    /// When the start screen last scrolled: cards passing under a resting pointer do not open their previews.
    scrolled_at: Option<web_time::Instant>,
}

/// How long after the start screen last scrolled a card under the pointer waits before its preview may open, as a
/// browser keeps hover effects off while a page scrolls.
const SCROLL_REST: std::time::Duration = std::time::Duration::from_millis(250);

/// The window position a preview of the card at `bounds` opens at: over its right half, below its top edge.
pub(super) fn anchor_for(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(
        bounds.origin.x + bounds.size.width * 0.5,
        bounds.origin.y + px(24.0),
    )
}

impl Workspace {
    /// Opens the preview of `key` at `at`. A preview already open takes the new content where it stands instead of
    /// arriving again, so moving from card to card does not flicker.
    pub fn open_peek(&mut self, key: PeekKey, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let PeekKey::Paper(slug) = &key {
            self.paper_cover(slug, cx);
        }
        let presence = match &self.start.peek {
            Some(open) => open.presence,
            None => Presence::new(motion::now(cx)),
        };
        self.start.leaving = None;
        self.start.peek = Some(Peek { key, at, presence });
        cx.notify();
    }

    /// The start screen scrolled: an open preview no longer sits by its card, so it closes, and a preview about to
    /// open stays shut.
    pub(super) fn peek_scrolled(&mut self, cx: &mut Context<Self>) {
        let now = web_time::Instant::now();
        self.start.pointer.card = None;
        self.start.pointer.open_task = None;
        if self.start.peek.is_some() {
            self.close_peek(cx);
        }
        self.start.pointer.scrolled_at = Some(now);
    }

    /// Closes the preview, if one is open; it fades out over the next few frames and is dropped once gone.
    pub fn close_peek(&mut self, cx: &mut Context<Self>) {
        let scrolled_at = self.start.pointer.scrolled_at;
        self.start.pointer = PeekPointer {
            scrolled_at,
            ..PeekPointer::default()
        };
        let Some(mut peek) = self.start.peek.take() else {
            return;
        };
        let motion = motion::tokens(cx);
        peek.presence.close(motion::now(cx), motion.normal, &motion);
        self.start.leaving = Some(peek);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion.fast).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                let now = motion::now(cx);
                let gone = this.start.leaving.as_ref().is_some_and(|peek| {
                    !motion::popover_frame(&peek.presence, now, &motion).moving
                });
                if gone {
                    this.start.leaving = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The pointer entered or left the card of `key`: opens its preview after a rest, or at once while another preview
    /// is open or has just closed, or closes the open one once the pointer is on neither.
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
                self.start.pointer.open_task = None;
            }
            self.close_peek_later(cx);
            return;
        }
        self.start.pointer.close_task = None;
        match &key {
            PeekKey::Paper(slug) => self.paper_cover(slug, cx),
            // The preview's large cover is drawn while the pointer rests, so the frame the preview opens on does not
            // also build its picture: built then, it held up the first frames of the fade by about 2 ms.
            PeekKey::Example(template) => drop(cover(*template, &self.tokens(), true)),
            PeekKey::Recent(_) => {}
        }
        self.start.pointer.card = Some(key.clone());
        let at = anchor_for(bounds);
        let warm = self.start.peek.is_some()
            || self
                .start
                .pointer
                .warm_until
                .is_some_and(|until| motion::now(cx) < until);
        let scrolling = self
            .start
            .pointer
            .scrolled_at
            .is_some_and(|at| at.elapsed() < SCROLL_REST);
        if warm && !scrolling {
            self.start.pointer.open_task = None;
            self.open_peek(key, at, cx);
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PREVIEW_DELAY).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                let scrolling = this
                    .start
                    .pointer
                    .scrolled_at
                    .is_some_and(|at| at.elapsed() < SCROLL_REST);
                if this.start.pointer.card.as_ref() == Some(&key) && !scrolling {
                    this.open_peek(key, at, cx);
                }
            });
        });
        self.start.pointer.open_task = Some(task);
    }

    fn peek_panel_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.start.pointer.over_panel = hovered;
        if hovered {
            self.start.pointer.close_task = None;
        } else {
            self.close_peek_later(cx);
        }
    }

    fn close_peek_later(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PREVIEW_CLOSE_DELAY).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                if this.start.pointer.card.is_none() && !this.start.pointer.over_panel {
                    let was_open = this.start.peek.is_some();
                    this.close_peek(cx);
                    if was_open {
                        this.start.pointer.warm_until = Some(motion::now(cx) + PREVIEW_GRACE);
                    }
                }
            });
        });
        self.start.pointer.close_task = Some(task);
    }

    /// The open preview drawn above the start screen, kept inside the window, or the one fading out after it closed.
    pub(super) fn render_peek(
        &self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (peek, live) = match (&self.start.peek, &self.start.leaving) {
            (Some(peek), _) => (peek.clone(), true),
            (None, Some(peek)) => (peek.clone(), false),
            (None, None) => return None,
        };
        let frame = motion::popover_frame(&peek.presence, motion::now(cx), &motion::tokens(cx));
        frame.request(window);
        if let PeekKey::Paper(slug) = &peek.key {
            return Some(self.paper_preview(tokens, slug, frame, live, cx));
        }
        let (width, body) = match &peek.key {
            PeekKey::Example(template) => (400.0, self.example_peek(tokens, *template, cx)),
            PeekKey::Recent(path) => (400.0, self.recent_peek(tokens, path, cx)),
            PeekKey::Paper(_) => return None,
        };
        let panel = div()
            .id("start-peek")
            .w(px(width))
            .p(px(inset::PANEL))
            .rounded(ui::radius(ui::Component::Menu))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .child(body);
        let panel = self.peek_live(
            motion::popover(panel, frame, ui::shadow(tokens, ui::Elevation::Floating)),
            live,
            cx,
        );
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

    /// `panel` taking the pointer while its preview is open; a departing preview lets it through to what is below.
    fn peek_live(
        &self,
        panel: gpui::Stateful<gpui::Div>,
        live: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if !live {
            return panel;
        }
        panel
            .block_mouse_except_scroll()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_peek(cx)))
            .on_hover(
                cx.listener(|this, hovered: &bool, _, cx| this.peek_panel_hover(*hovered, cx)),
            )
    }

    fn peek_rows(&self, tokens: &Tokens, rows: Vec<(&'static str, String)>) -> impl IntoElement {
        div()
            .mt(px(space::RELATED))
            .flex()
            .flex_col()
            .children(rows.into_iter().map(|(label, value)| {
                div()
                    .mt(px(space::RELATED))
                    .flex()
                    .gap(px(space::ROWS))
                    .text_size(ui::text_size(ui::TextRole::Control))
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
            .pt(px(space::ROWS))
            .px(px(inset::POPOVER))
            .text_size(ui::text_size(ui::TextRole::Title))
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .child(title.into())
    }

    /// The key cap that names how the preview closes, drawn over a picture.
    /// The button in the corner of a preview that closes it.
    fn peek_close(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        div().absolute().top(px(4.0)).right(px(4.0)).child(
            ui::icon_button(tokens, "peek-close", gpui_kit_assets::IconName::X, false)
                .tooltip(tr!("start.preview.close"))
                .on_click(cx.listener(|this, _, _, cx| this.close_peek(cx))),
        )
    }

    fn peek_key_cap(&self, tokens: &Tokens) -> impl IntoElement {
        ui::keycap(tokens, tr!("start.peek.key"))
            .absolute()
            .top(px(8.0))
            .right(px(40.0))
    }

    fn example_peek(
        &self,
        tokens: &Tokens,
        template: Template,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (shapes, lines) = counts(template);
        let category = crate::kinds::ui(template.kind).category;
        div()
            .child(
                div()
                    .relative()
                    .h(px(210.0))
                    .p(px(inset::CARD))
                    .rounded(ui::radius(ui::Component::Control))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .overflow_hidden()
                    .child(cover(template, tokens, true))
                    .child(self.peek_key_cap(tokens))
                    .child(self.peek_close(tokens, cx)),
            )
            .child(self.peek_title(template.label()))
            .child(
                div()
                    .px(px(inset::ICON))
                    .mt(px(space::LABEL))
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(tag(tokens, (crate::kinds::ui(template.kind).chip)()))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .child(category.label()),
                    ),
            )
            .child(div().px(px(inset::ICON)).child(self.peek_rows(
                tokens,
                vec![
                    (tr!("start.peek.about"), template.detail().to_string()),
                    (
                        tr!("start.peek.contents"),
                        tr!("start.peek.counts", shapes = shapes, links = lines),
                    ),
                ],
            )))
            .child(div().px(px(inset::ICON)).mt(px(space::ROWS)).child(
                ui::button(tokens, "peek-open", tr!("start.open_copy"), Kind::Primary).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.close_peek(cx);
                        this.new_from_template(template, cx)
                    }),
                ),
            ))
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
                    .p(px(inset::CARD))
                    .rounded(ui::radius(ui::Component::Control))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .overflow_hidden()
                    .child(row.picture(tokens))
                    .child(self.peek_key_cap(tokens))
                    .child(self.peek_close(tokens, cx)),
            )
            .child(self.peek_title(row.name.clone()))
            .child(
                div()
                    .px(px(inset::ICON))
                    .mt(px(space::LABEL))
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(tag(tokens, row.tag.clone())),
            )
            .child(div().px(px(inset::ICON)).child(self.peek_rows(
                tokens,
                vec![
                    (tr!("start.peek.folder"), middle(&row.dir, 48)),
                    (tr!("start.peek.modified"), row.modified.clone()),
                ],
            )))
            .child(
                div()
                    .px(px(inset::ICON))
                    .mt(px(space::ROWS))
                    .flex()
                    .gap(px(space::RELATED))
                    .child(
                        ui::button(tokens, "peek-open", tr!("start.open"), Kind::Primary).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.close_peek(cx);
                                this.open_path(&open, cx)
                            }),
                        ),
                    )
                    .child(
                        ui::button(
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

    /// The large preview of document template `slug`, over the grid: its cover and two inner pages, its numbers,
    /// its sections with their pages, and the button that starts a document from it.
    fn paper_preview(
        &self,
        tokens: &Tokens,
        slug: &str,
        frame: motion::Frame,
        live: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = cardinal_i18n::language().to_string();
        let all = cardinal_paper::builtin_templates_shared(&language);
        let Some(template) = all
            .iter()
            .filter_map(|t| t.as_ref().ok())
            .find(|t| t.slug == slug)
        else {
            return div().into_any_element();
        };
        let key = (language, slug.to_string());
        let cover = self.paper.covers.images.get(&key).cloned();
        let preview = self.paper.covers.previews.get(&key);
        let aesthetic = cardinal_paper::Aesthetic::builtin(&template.aesthetic)
            .and_then(Result::ok)
            .map(|a| a.name)
            .unwrap_or_default();
        let count =
            |test: fn(&BlockKind) -> bool| template.blocks.iter().filter(|b| test(b)).count();
        let diagrams = count(|b| matches!(b, BlockKind::Diagram { .. }));
        let tables = count(|b| matches!(b, BlockKind::Table { .. }));
        let images = count(|b| matches!(b, BlockKind::Image { .. }));
        let page = |image: Option<std::sync::Arc<gpui::RenderImage>>, caption: String| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(space::RELATED))
                .child(
                    div()
                        .w_full()
                        .aspect_ratio(210.0 / 297.0)
                        .overflow_hidden()
                        .bg(crate::paper::sheet(tokens))
                        .border_1()
                        .border_color(tokens.hairline_strong)
                        .children(image.map(|image| {
                            gpui::img(gpui::ImageSource::Render(image))
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover)
                        })),
                )
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(caption)),
                )
        };
        let mut pages = vec![page(cover, tr!("start.preview.cover").to_string())];
        for (index, image) in preview.map(|p| p.pages.clone()).unwrap_or_default() {
            let caption = if index == 1 {
                tr!("start.preview.contents").to_string()
            } else {
                tr!("start.preview.page", n = index + 1)
            };
            pages.push(page(Some(image), caption));
        }
        let stat = |label: &'static str, value: String| {
            div()
                .h(px(24.0))
                .flex()
                .items_center()
                .text_size(ui::text_size(ui::TextRole::Control))
                .child(div().w(px(86.0)).text_color(tokens.text_muted).child(label))
                .child(SharedString::from(value))
        };
        let stats = div()
            .w(px(220.0))
            .flex_none()
            .flex()
            .flex_col()
            .child(stat(
                tr!("start.peek.pages"),
                preview.map_or(String::new(), |p| p.count.to_string()),
            ))
            .child(stat(
                tr!("start.preview.diagrams"),
                tr!("start.preview.from_project", n = diagrams),
            ))
            .child(stat(tr!("start.preview.tables"), tables.to_string()))
            .child(stat(tr!("start.preview.images"), images.to_string()));
        let sections: Vec<(String, usize)> =
            preview.map(|p| p.sections.clone()).unwrap_or_default();
        let rows = sections
            .into_iter()
            .enumerate()
            .map(|(index, (name, page))| {
                div()
                    .w(px(240.0))
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .gap(px(space::ROWS))
                    .border_b_1()
                    .border_color(tokens.hairline)
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(
                        div()
                            .w(px(12.0))
                            .font_family(MONO_FONT)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from((index + 1).to_string())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(SharedString::from(name)),
                    )
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(format!("{page:02}"))),
                    )
            });
        let slug = slug.to_string();
        let panel = div()
            .id("start-paper-preview")
            .w(px(972.0))
            .rounded(ui::radius(ui::Component::Menu))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .h(px(56.0))
                    .pl(px(inset::DIALOG))
                    .pr(px(inset::PANEL))
                    .flex()
                    .items_center()
                    .gap(px(space::ROWS))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(template.title.clone())),
                    )
                    .when(!aesthetic.is_empty(), |row| {
                        row.child(tag(tokens, SharedString::from(aesthetic)))
                    })
                    .child(div().flex_1())
                    .child(
                        ui::icon_button(
                            tokens,
                            "preview-close",
                            gpui_kit_assets::IconName::X,
                            false,
                        )
                        .tooltip(tr!("start.preview.close"))
                        .on_click(cx.listener(|this, _, _, cx| this.close_peek(cx))),
                    ),
            )
            .child(
                div()
                    .px(px(inset::DIALOG))
                    .pb(px(space::GROUPS))
                    .flex()
                    .gap(px(space::GROUPS))
                    .children(pages),
            )
            .child(
                div()
                    .px(px(inset::DIALOG))
                    .py(px(inset::CARD))
                    .flex()
                    .items_end()
                    .gap(px(space::GROUPS))
                    .border_t_1()
                    .border_color(tokens.hairline)
                    .child(stats)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_wrap()
                            .gap_x(px(space::SECTIONS))
                            .self_start()
                            .children(rows),
                    )
                    .child(
                        ui::button(tokens, "peek-use", tr!("start.use_template"), Kind::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_peek(cx);
                                this.new_paper_doc(&slug, cx)
                            })),
                    ),
            );
        let panel = self.peek_live(
            motion::popover(panel, frame, ui::shadow(tokens, ui::Elevation::Floating)),
            live,
            cx,
        );
        deferred(
            anchored()
                .position(point(px(292.0), px(116.0)))
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(px(16.0))
                .child(panel),
        )
        .with_priority(gpui_base::POPUP_PRIORITY)
        .into_any_element()
    }
}

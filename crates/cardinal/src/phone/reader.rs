//! A document read on the phone: its pages as they print, one under the other at the width of the screen, with the
//! page number shown while they scroll.

use std::sync::Arc;
use web_time::{Duration, Instant};

use cardinal_i18n::tr;
use gpui::{
    div, img, prelude::*, px, AnyElement, ClickEvent, Context, Div, EventEmitter, FontWeight,
    ObjectFit, RenderImage, ScrollHandle, SharedString, Task, Window,
};
use gpui_component::button::Button;
use gpui_kit_assets::IconName;

use super::home::MARGIN;
use super::{scale, TAP};
use crate::doc::Document;
use crate::theme::tokens::{space, Control};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// How long the page number stays after the pages stop moving.
const PAGE_SHOWN: Duration = Duration::from_millis(1200);

/// Emitted when the reader is left, to go back to the list of files.
pub(super) struct Closed;

/// The user asked to show the project's presentation.
pub(super) struct Present;

/// Where the written PDF goes.
#[derive(Clone, Copy)]
enum Target {
    Download,
    Share,
}

/// One page: its size in points and its picture once drawn.
struct Page {
    w: f32,
    h: f32,
    image: Arc<RenderImage>,
}

pub(super) struct Reader {
    doc: Document,
    tokens: Tokens,
    pages: Vec<Page>,
    /// Why the pages could not be laid out.
    error: Option<String>,
    /// The width the pages were drawn for, in window pixels times the screen's scale.
    drawn_for: Option<f32>,
    scroll: ScrollHandle,
    /// The scroll offset of the last frame, to tell when the pages move.
    last_offset: f32,
    page_shown_until: Option<Instant>,
    menu_open: bool,
    menu_openings: u64,
    /// Whether the browser can share a PDF.
    shares: bool,
    /// Whether the PDF is being written.
    exporting: bool,
    _drawing: Option<Task<()>>,
    _repaint: Option<Task<()>>,
}

impl EventEmitter<Closed> for Reader {}
impl EventEmitter<Present> for Reader {}

#[cfg(target_family = "wasm")]
fn can_share() -> bool {
    crate::web::can_share("document.pdf")
}

#[cfg(not(target_family = "wasm"))]
fn can_share() -> bool {
    false
}

/// Hands the written PDF to the browser.
#[cfg(target_family = "wasm")]
async fn hand_over(name: &str, bytes: &[u8], target: Target) -> Result<(), String> {
    match target {
        Target::Download => crate::web::download(name, bytes),
        Target::Share => crate::web::share(name, bytes).await,
    }
}

/// Only the web build has a phone app; elsewhere there is nowhere to hand the file.
#[cfg(not(target_family = "wasm"))]
async fn hand_over(_name: &str, _bytes: &[u8], _target: Target) -> Result<(), String> {
    Ok(())
}

/// How far the menu overlaps the top bar.
const MENU_OVERLAP: f32 = 2.0;

/// A row of the reader's menu.
fn menu_item(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    tokens: &Tokens,
) -> Button {
    let label = label.into();
    ui::control(id, ButtonVariant::Ghost, ButtonSize::Default)
        .w_full()
        .h(ui::height(Control::Touch))
        .accessibility_label(label.clone())
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(space::ROWS))
                .child(scale::icon(icon, scale::ROW_GLYPH, tokens.text_muted))
                .child(
                    div()
                        .text_size(px(scale::TEXT))
                        .line_height(px(scale::TEXT_LINE))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(tokens.text)
                        .child(label),
                ),
        )
}

/// A button of the top bar with only a glyph, `side` pixels wide.
fn bar_icon(id: &'static str, icon: IconName, side: f32, tokens: &Tokens) -> Button {
    ui::control(id, ButtonVariant::Icon, ButtonSize::Default)
        .size(px(TAP))
        .child(scale::icon(icon, side, tokens.text))
}

/// The pill that floats over the pages with a word or a number in it.
fn pill(tokens: &Tokens) -> Div {
    div()
        .h(px(scale::PILL))
        .px(px(space::ROWS))
        .flex()
        .items_center()
        .rounded_full()
        .bg(scale::floating(tokens))
        .shadow(scale::floating_shadow(tokens))
        .text_size(px(scale::COUNT_TEXT))
}

impl Reader {
    pub(super) fn new(doc: Document, tokens: Tokens) -> Self {
        Self {
            doc,
            tokens,
            pages: Vec::new(),
            error: None,
            drawn_for: None,
            scroll: ScrollHandle::new(),
            last_offset: 0.0,
            page_shown_until: None,
            menu_open: false,
            menu_openings: 0,
            shares: can_share(),
            exporting: false,
            _drawing: None,
            _repaint: None,
        }
    }

    /// Gives the document back, for the list of files.
    pub(super) fn take(&mut self) -> Document {
        std::mem::replace(
            &mut self.doc,
            Document::blank(0, cardinal_core::DiagramKind::Free, 0),
        )
    }

    /// Takes back the document [`Self::take`] gave, to go on reading it where it was left.
    pub(super) fn put_back(&mut self, doc: Document) {
        self.doc = doc;
    }

    /// Lays the paper out off the main thread and draws every page `width` pixels wide on the screen.
    fn draw(&mut self, width: f32, cx: &mut Context<Self>) {
        self.drawn_for = Some(width);
        let Some(paper) = self.doc.paper() else {
            self.error = Some(tr!("paper.no_aesthetic").to_string());
            return;
        };
        let Some(markup) = crate::paper::markup(paper, self.doc.project_ref()) else {
            self.error = Some(tr!("paper.no_aesthetic").to_string());
            return;
        };
        self._drawing = Some(cx.spawn(async move |this, cx| {
            let today = crate::paper::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    let pages = cardinal_paper::compile(&markup, today)?;
                    let drawn: Vec<Page> = (0..pages.len())
                        .filter_map(|i| {
                            let (w, h) = pages.page_size(i)?;
                            let image = crate::paper::layout::rasterize(&pages.svg(i)?, width / w)?;
                            Some(Page { w, h, image })
                        })
                        .collect();
                    anyhow::Ok(drawn)
                })
                .await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                match drawn {
                    Ok(pages) => {
                        this.pages = pages;
                        this.error = None;
                    }
                    Err(error) => this.error = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        }));
    }

    /// Writes the document as a PDF and hands it to `target`.
    fn export_pdf(&mut self, target: Target, cx: &mut Context<Self>) {
        self.menu_open = false;
        let Some(paper) = self.doc.paper() else {
            return;
        };
        let Some(markup) = crate::paper::markup(paper, self.doc.project_ref()) else {
            return;
        };
        let name = format!("{}.pdf", self.doc.title());
        self.exporting = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let today = crate::paper::today();
            let bytes = cx
                .background_executor()
                .spawn(async move { anyhow::Ok(cardinal_paper::compile(&markup, today)?.pdf()?) })
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.exporting = false;
                    cx.notify();
                });
            }
            let handed = match bytes {
                Ok(bytes) => hand_over(&name, &bytes, target).await,
                Err(error) => Err(format!("{error:#}")),
            };
            let (Err(error), Some(this)) = (handed, this.upgrade()) else {
                return;
            };
            this.update(cx, |this, cx| {
                this.error = Some(error);
                cx.notify();
            });
        })
        .detach();
    }

    /// The page at the top of the view, counted from 1, and how many there are.
    fn page_in_view(&self, width: f32) -> (usize, usize) {
        let offset = -f32::from(self.scroll.offset().y);
        let mut top = 0.0;
        for (i, page) in self.pages.iter().enumerate() {
            let h = page.h * width / page.w + space::GROUPS;
            if offset < top + h * 0.5 {
                return (i + 1, self.pages.len());
            }
            top += h;
        }
        (self.pages.len(), self.pages.len())
    }

    /// Shows the page number while the pages move, and for a moment after.
    fn follow_scroll(&mut self, cx: &mut Context<Self>) {
        let offset = f32::from(self.scroll.offset().y);
        if (offset - self.last_offset).abs() > 0.5 {
            self.last_offset = offset;
            self.page_shown_until = Some(Instant::now() + PAGE_SHOWN);
            self._repaint = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PAGE_SHOWN).await;
                if let Some(this) = this.upgrade() {
                    this.update(cx, |_, cx| cx.notify());
                }
            }));
        }
    }

    fn render_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.menu_open {
            return None;
        }
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let frame = ui::motion::popover_arrival(
            SharedString::from(format!("phone-reader-menu-{}", self.menu_openings)),
            window,
            cx,
        );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-reader-menu-scrim")
                        .absolute()
                        .inset_0()
                        // A tap outside the menu closes it; the menu's items are its controls.
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                this.menu_open = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    div()
                        .id("phone-reader-menu")
                        .occlude()
                        .absolute()
                        .top(insets.top + px(super::BAR - MENU_OVERLAP - frame.offset))
                        .right(px(space::ROWS))
                        .w(px(scale::MENU_WIDTH))
                        .opacity(frame.shown)
                        .p(px(space::INSIDE))
                        .rounded(ui::radius(ui::Component::Menu))
                        .bg(scale::floating(&tokens))
                        .shadow(ui::motion::fade_shadows(
                            scale::floating_shadow(&tokens),
                            frame.shown,
                        ))
                        .flex()
                        .flex_col()
                        .when(!self.doc.presentations().is_empty(), |menu| {
                            menu.child(
                                menu_item(
                                    "phone-reader-present",
                                    IconName::Play,
                                    tr!("phone.present"),
                                    &tokens,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.menu_open = false;
                                        cx.emit(Present);
                                    },
                                )),
                            )
                        })
                        .when(self.shares, |menu| {
                            menu.child(
                                menu_item(
                                    "phone-reader-share",
                                    IconName::Share,
                                    tr!("phone.share"),
                                    &tokens,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.export_pdf(Target::Share, cx)
                                    },
                                )),
                            )
                        })
                        .child(
                            menu_item(
                                "phone-reader-pdf",
                                IconName::Download,
                                tr!("phone.export_pdf"),
                                &tokens,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.export_pdf(Target::Download, cx),
                            )),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let width = f32::from(window.viewport_size().width) - 2.0 * MARGIN;
        let drawn_width = width * window.scale_factor();
        if self.drawn_for != Some(drawn_width) && width > 50.0 {
            self.draw(drawn_width, cx);
        }
        self.follow_scroll(cx);
        let bar = div()
            .h(px(super::BAR))
            .flex_none()
            .px(px(space::INSIDE))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                bar_icon(
                    "phone-reader-back",
                    IconName::ChevronLeft,
                    scale::CHEVRON,
                    &tokens,
                )
                .tooltip(tr!("phone.back"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Closed))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(px(scale::TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(self.doc.title())),
            )
            .child(
                bar_icon(
                    "phone-reader-more",
                    IconName::Ellipsis,
                    scale::GLYPH,
                    &tokens,
                )
                .tooltip(tr!("phone.more"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.menu_open = !this.menu_open;
                    this.menu_openings += u64::from(this.menu_open);
                    cx.notify();
                })),
            );
        let pages = self.pages.iter().map(|page| {
            div()
                .flex_none()
                .w(px(width))
                .h(px(page.h * width / page.w))
                .bg(gpui::white())
                .shadow(scale::page_shadow())
                .child(
                    img(gpui::ImageSource::Render(page.image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Fill),
                )
        });
        let notice = self.error.clone().or_else(|| {
            (self.pages.is_empty() || self.exporting).then(|| tr!("phone.laying_out").to_string())
        });
        let shown = self
            .page_shown_until
            .is_some_and(|until| Instant::now() < until)
            && self.pages.len() > 1;
        let (page, count) = self.page_in_view(width);
        let body = div()
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .bg(scale::desk(&tokens))
            .child(
                div()
                    .id("phone-reader-pages")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(MARGIN))
                    .py(px(MARGIN))
                    .pb(insets.bottom + px(MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(space::GROUPS))
                    .children(pages),
            )
            .when_some(notice, |body, notice| {
                body.child(
                    div()
                        .absolute()
                        .top(px(space::SECTIONS))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(pill(&tokens).text_color(tokens.text_muted).child(notice)),
                )
            })
            .when(shown, |body| {
                body.child(
                    div()
                        .absolute()
                        .bottom(insets.bottom + px(space::RELATED))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            pill(&tokens)
                                .font_family(MONO_FONT)
                                .text_color(tokens.text)
                                .child(format!("{page} / {count}")),
                        ),
                )
            });
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .pt(insets.top)
            .bg(tokens.chrome)
            .child(bar)
            .child(body)
            .children(self.render_menu(window, cx))
    }
}

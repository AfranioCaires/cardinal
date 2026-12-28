//! A document read on the phone: its pages as they print, one under the other at the width of the screen, with the
//! page number shown while they scroll.

use std::sync::Arc;
use web_time::{Duration, Instant};

use cardinal_i18n::tr;
use gpui::{
    div, img, point, prelude::*, px, AnyElement, ClickEvent, Context, Div, EventEmitter,
    FontWeight, MouseButton, MouseUpEvent, ObjectFit, RenderImage, ScrollHandle, SharedString,
    Task, Window,
};
use gpui_component::button::Button;
use gpui_kit_assets::IconName;

use super::home::MARGIN;
use super::sheet::Glide;
use super::{scale, TAP};
use crate::doc::Document;
use crate::theme::tokens::{space, Control};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// How long the page number stays after the pages stop moving.
const PAGE_SHOWN: Duration = Duration::from_millis(1200);

/// How long the pages take to zoom in or out after a double tap.
const ZOOMING: Duration = Duration::from_millis(280);
/// The most a pinch enlarges the pages.
const MOST_ZOOM: f32 = 5.0;
/// Text that already fills the screen this close is enlarged this much on a double tap instead, around the finger.
const LEAST_COLUMN_ZOOM: f32 = 1.15;
const FULL_PAGE_ZOOM: f32 = 2.0;
/// Zoomed in by less than this, the pages go back to the width of the screen.
const ZOOM_SLOP: f32 = 1.05;
/// The widest a page is drawn, in pixels of the screen; its picture takes 4 bytes a pixel.
const MOST_PIXELS: f32 = 2000.0;
/// How many pages before and after the ones in view are drawn ahead, and how many keep their picture.
const AHEAD: usize = 1;
const KEPT: usize = 3;

/// Emitted when the reader is left, to go back to the list of files.
pub(super) struct Closed;

/// The user asked to show the project's presentation.
pub(super) struct Present;

/// The user asked to change the document's text.
pub(super) struct Write;

/// Where the written PDF goes.
#[derive(Clone, Copy)]
enum Target {
    Download,
    Share,
}

/// One page as it was laid out, in points.
struct Page {
    w: f32,
    h: f32,
    svg: Arc<str>,
    /// The box around its text: left, top, right and bottom.
    column: (f32, f32, f32, f32),
    /// Its picture, while it is near the view, and the scale it was drawn at.
    image: Option<(f32, Arc<RenderImage>)>,
}

/// What part of the pages shows: how much they are enlarged and where their top left corner sits, in window pixels
/// from the top left of the room they show in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    zoom: f32,
    x: f32,
    y: f32,
}

impl View {
    /// The view at `zoom` with what is under `at` staying there.
    fn zoomed(self, zoom: f32, at: (f32, f32)) -> View {
        let grown = zoom / self.zoom;
        View {
            zoom,
            x: at.0 - (at.0 - self.x) * grown,
            y: at.1 - (at.1 - self.y) * grown,
        }
    }

    /// The view moved so the pages, `content` large when not enlarged, leave no empty side in `room`.
    fn kept_in(self, content: (f32, f32), room: (f32, f32)) -> View {
        let keep = |at: f32, content: f32, room: f32| at.max(room - content * self.zoom).min(0.0);
        View {
            x: keep(self.x, content.0, room.0),
            y: keep(self.y, content.1, room.1),
            ..self
        }
    }

    /// The view `t` of the way, from 0 to 1, to `to`.
    fn toward(self, to: View, t: f32) -> View {
        let mix = |from: f32, to: f32| from + (to - from) * t;
        View {
            zoom: mix(self.zoom, to.zoom),
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
        }
    }
}

pub(super) struct Reader {
    doc: Document,
    tokens: Tokens,
    pages: Vec<Page>,
    /// Why the pages could not be laid out.
    error: Option<String>,
    /// Whether the pages were laid out from the document as it is.
    laid_out: bool,
    /// How much the pages are enlarged from the width of the screen.
    zoom: f32,
    /// The view the pages glide from and to after a double tap.
    zooming: Option<(View, View, Glide)>,
    /// The view when the pinch in progress began.
    pinch: Option<View>,
    /// The room the pages had in the last frame, in window pixels.
    room: (f32, f32),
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
    _laying_out: Option<Task<()>>,
    /// The page being drawn.
    drawing: Option<Task<()>>,
    _repaint: Option<Task<()>>,
}

impl EventEmitter<Closed> for Reader {}
impl EventEmitter<Present> for Reader {}
impl EventEmitter<Write> for Reader {}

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

/// Takes the pictures of `pages` away and off the graphics card.
fn free_pictures<'a>(pages: impl Iterator<Item = &'a mut Page>, cx: &mut gpui::App) {
    let images = pages
        .filter_map(|page| page.image.take())
        .map(|(_, image)| image)
        .collect();
    crate::render::picture::drop_images(images, cx);
}

impl Reader {
    pub(super) fn new(doc: Document, tokens: Tokens, cx: &mut Context<Self>) -> Self {
        #[cfg(target_family = "wasm")]
        super::fingers::install();
        cx.on_release(|this, cx| free_pictures(this.pages.iter_mut(), cx))
            .detach();
        Self {
            doc,
            tokens,
            pages: Vec::new(),
            error: None,
            laid_out: false,
            zoom: 1.0,
            zooming: None,
            pinch: None,
            room: (0.0, 0.0),
            scroll: ScrollHandle::new(),
            last_offset: 0.0,
            page_shown_until: None,
            menu_open: false,
            menu_openings: 0,
            shares: can_share(),
            exporting: false,
            _laying_out: None,
            drawing: None,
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
        self.laid_out = false;
    }

    pub(super) fn set_look(&mut self, tokens: Tokens, cx: &mut Context<Self>) {
        self.tokens = tokens;
        cx.notify();
    }

    /// Closes the menu, or leaves the reader when it is not open.
    #[cfg(any(target_family = "wasm", test))]
    pub(super) fn step_back(&mut self, cx: &mut Context<Self>) {
        if self.menu_open {
            self.menu_open = false;
            cx.notify();
        } else {
            cx.emit(Closed);
        }
    }

    /// Lays the paper out off the main thread.
    fn lay_out(&mut self, cx: &mut Context<Self>) {
        self.laid_out = true;
        let markup = self
            .doc
            .paper()
            .and_then(|paper| crate::paper::markup(paper, self.doc.project_ref()));
        let Some(markup) = markup else {
            self.error = Some(tr!("paper.no_aesthetic").to_string());
            return;
        };
        self._laying_out = Some(cx.spawn(async move |this, cx| {
            let today = crate::paper::today();
            let laid_out = cx
                .background_executor()
                .spawn(async move {
                    let pages = cardinal_paper::compile(&markup, today)?;
                    let text = pages.text_map();
                    let laid_out: Vec<Page> = (0..pages.len())
                        .filter_map(|i| {
                            let (w, h) = pages.page_size(i)?;
                            let lines = text.lines().iter().filter(|line| line.page == i);
                            let column = lines.fold(None, |column, line| {
                                let (left, top, right, bottom) = column.unwrap_or((w, h, 0.0, 0.0));
                                Some((
                                    line.left().min(left),
                                    line.top.min(top),
                                    line.right().max(right),
                                    line.bottom.max(bottom),
                                ))
                            });
                            Some(Page {
                                w,
                                h,
                                svg: pages.svg(i)?.into(),
                                column: column.unwrap_or((0.0, 0.0, w, h)),
                                image: None,
                            })
                        })
                        .collect();
                    anyhow::Ok(laid_out)
                })
                .await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                match laid_out {
                    Ok(pages) => {
                        free_pictures(this.pages.iter_mut(), cx);
                        this.drawing = None;
                        this.pages = pages;
                        this.error = None;
                    }
                    Err(error) => this.error = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        }));
    }

    /// The width of a page at the zoom shown, in window pixels.
    fn page_width(&self) -> f32 {
        (self.room.0 - 2.0 * MARGIN) * self.zoom
    }

    /// The first and the last page in view.
    fn in_view(&self) -> Option<(usize, usize)> {
        let top = -f32::from(self.scroll.offset().y);
        let bottom = top + self.room.1;
        let width = self.page_width();
        let mut y = MARGIN * self.zoom;
        let mut found: Option<(usize, usize)> = None;
        for (i, page) in self.pages.iter().enumerate() {
            let end = y + page.h * width / page.w;
            if end >= top && y <= bottom {
                found = Some((found.map_or(i, |(first, _)| first), i));
            }
            y = end + space::GROUPS * self.zoom;
        }
        found
    }

    /// Draws, one at a time and off the main thread, the pages in view and beside it that have no picture as sharp as
    /// the screen, and frees the pictures of the far ones: a long document drawn whole would fill a phone's memory.
    fn draw_in_view(&mut self, screen_scale: f32, cx: &mut Context<Self>) {
        if self.zooming.is_some() || self.pinch.is_some() || self.drawing.is_some() {
            return;
        }
        let Some((first, last)) = self.in_view() else {
            return;
        };
        let far = self
            .pages
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| *i + KEPT < first || *i > last + KEPT)
            .map(|(_, page)| page);
        free_pictures(far, cx);
        let pixels = (self.page_width() * screen_scale).min(MOST_PIXELS);
        let blunt = |i: &usize| {
            self.pages.get(*i).is_some_and(|page| {
                let scale = pixels / page.w;
                page.image
                    .as_ref()
                    .is_none_or(|(drawn, _)| (drawn / scale - 1.0).abs() > 0.01)
            })
        };
        let ahead = (last + 1..=last + AHEAD).chain(first.saturating_sub(AHEAD)..first);
        let Some(index) = (first..=last).chain(ahead).find(blunt) else {
            return;
        };
        let Some(page) = self.pages.get(index) else {
            return;
        };
        let (svg, scale) = (page.svg.clone(), pixels / page.w);
        self.drawing = Some(cx.spawn(async move |this, cx| {
            let image = cx
                .background_executor()
                .spawn(async move { crate::paper::layout::rasterize(&svg, scale) })
                .await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                this.drawing = None;
                let (Some(image), Some(page)) = (image, this.pages.get_mut(index)) else {
                    return;
                };
                let old = page.image.replace((scale, image));
                let old = old.into_iter().map(|(_, image)| image).collect();
                crate::render::picture::drop_images(old, cx);
                cx.notify();
            });
        }));
    }

    fn view(&self) -> View {
        let offset = self.scroll.offset();
        View {
            zoom: self.zoom,
            x: offset.x.into(),
            y: offset.y.into(),
        }
    }

    fn set_view(&mut self, view: View) {
        self.zoom = view.zoom;
        self.scroll.set_offset(point(px(view.x), px(view.y)));
    }

    /// The size of all the pages with the room around them when they are not enlarged.
    fn content(&self) -> (f32, f32) {
        let width = self.room.0 - 2.0 * MARGIN;
        let pages: f32 = self.pages.iter().map(|page| page.h * width / page.w).sum();
        let gaps = self.pages.len().saturating_sub(1) as f32 * space::GROUPS;
        (self.room.0, pages + gaps + 2.0 * MARGIN)
    }

    /// The view that fills the room with the column of text under `at`, or with the text nearest to it when `at` is on
    /// an empty part of the page.
    fn column_view(&self, at: (f32, f32)) -> Option<View> {
        let width = self.room.0 - 2.0 * MARGIN;
        let y = at.1 - self.view().y;
        let mut page_top = MARGIN;
        let mut found = None;
        for page in &self.pages {
            found = Some((page, page_top));
            page_top += page.h * width / page.w + space::GROUPS;
            if y < page_top {
                break;
            }
        }
        let (page, page_top) = found?;
        let (left, top, right, bottom) = page.column;
        let points = width / page.w;
        let zoom = (self.room.0 - 2.0 * space::ROWS) / ((right - left).max(1.0) * points);
        if zoom < LEAST_COLUMN_ZOOM {
            return Some(self.view().zoomed(FULL_PAGE_ZOOM, at));
        }
        let zoom = zoom.min(MOST_ZOOM / 2.0);
        let y = y
            .min(page_top + bottom * points)
            .max(page_top + top * points);
        Some(View {
            zoom,
            x: space::ROWS - (MARGIN + left * points) * zoom,
            y: at.1 - y * zoom,
        })
    }

    /// Enlarges the column of text under a double tap at `at`, or shows the whole width again.
    fn toggle_zoom(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        let from = self.view();
        let to = if self.zoom > ZOOM_SLOP {
            Some(from.zoomed(1.0, at))
        } else {
            self.column_view(at)
        };
        if let Some(to) = to {
            self.glide_to(to, cx);
        }
    }

    fn glide_to(&mut self, to: View, cx: &mut Context<Self>) {
        let to = to.kept_in(self.content(), self.room);
        let duration = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            ZOOMING
        };
        let glide = Glide::over(0.0, Instant::now(), duration);
        self.zooming = Some((self.view(), to, glide));
        cx.notify();
    }

    /// Moves the pages with the two fingers on them, or on the way to where a double tap sends them.
    fn follow_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        if let Some(pinch) = super::fingers::current() {
            let top = f32::from(super::insets(window).top) + super::BAR;
            let start = *self.pinch.get_or_insert(self.view());
            self.zooming = None;
            let zoom = (start.zoom * pinch.scale).clamp(1.0, MOST_ZOOM);
            let mut view = start.zoomed(zoom, (pinch.from.0, pinch.from.1 - top));
            view.x += pinch.center.0 - pinch.from.0;
            view.y += pinch.center.1 - pinch.from.1;
            self.set_view(view.kept_in(self.content(), self.room));
            window.request_animation_frame();
            return;
        }
        if self.pinch.take().is_some() && self.zoom < ZOOM_SLOP {
            let whole = self.view().zoomed(1.0, (0.0, 0.0));
            self.glide_to(whole, cx);
        }
        if let Some((from, to, glide)) = self.zooming {
            let now = Instant::now();
            self.set_view(from.toward(to, glide.at(1.0, now)));
            if !glide.moving(now) {
                self.zooming = None;
            }
            window.request_animation_frame();
        }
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
    fn page_in_view(&self) -> (usize, usize) {
        let width = self.page_width();
        let offset = -f32::from(self.scroll.offset().y);
        let mut top = 0.0;
        for (i, page) in self.pages.iter().enumerate() {
            let h = page.h * width / page.w + space::GROUPS * self.zoom;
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
        let insets = super::insets(window);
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
                        .child(
                            menu_item(
                                "phone-reader-write",
                                IconName::Pencil,
                                tr!("phone.edit_text"),
                                &tokens,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.menu_open = false;
                                    cx.emit(Write);
                                },
                            )),
                        )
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
        let insets = super::insets(window);
        let viewport = window.viewport_size();
        let top = f32::from(insets.top) + super::BAR;
        let room = (f32::from(viewport.width), f32::from(viewport.height) - top);
        if self.room.0 != room.0 && self.room.0 > 2.0 * MARGIN {
            // Turned on its side, the phone goes on showing the same part of the document.
            let grown = (room.0 - 2.0 * MARGIN) / self.page_width();
            let y = f32::from(self.scroll.offset().y) * grown;
            self.zooming = None;
            self.set_view(View {
                zoom: 1.0,
                x: 0.0,
                y,
            });
        }
        self.room = room;
        if !self.laid_out {
            self.lay_out(cx);
        }
        self.follow_zoom(window, cx);
        self.draw_in_view(window.scale_factor(), cx);
        let (zoom, width) = (self.zoom, self.page_width());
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
                .children(page.image.as_ref().map(|(_, image)| {
                    img(gpui::ImageSource::Render(image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Fill)
                }))
        });
        let notice = self.error.clone().or_else(|| {
            (self.pages.is_empty() || self.exporting).then(|| tr!("phone.laying_out").to_string())
        });
        let shown = self
            .page_shown_until
            .is_some_and(|until| Instant::now() < until)
            && self.pages.len() > 1;
        let (page, count) = self.page_in_view();
        let body = div()
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .bg(scale::desk(&tokens))
            .child(
                div()
                    .id("phone-reader-pages")
                    .size_full()
                    .overflow_scroll()
                    // A zoomed page follows a diagonal drag instead of locking to the stronger axis.
                    .map(|mut pages| {
                        pages.style().allow_concurrent_scroll = Some(true);
                        pages
                    })
                    .track_scroll(&self.scroll)
                    // A double tap enlarges the text; the pages are no control of their own.
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseUpEvent, _, cx| {
                            if event.click_count == 2 {
                                let (x, y) = (event.position.x, event.position.y);
                                this.toggle_zoom((x.into(), f32::from(y) - top), cx);
                            }
                        }),
                    )
                    .child(
                        div()
                            .w(px(room.0 * zoom))
                            .p(px(MARGIN * zoom))
                            .pb(insets.bottom + px(MARGIN * zoom))
                            .flex()
                            .flex_col()
                            .gap(px(space::GROUPS * zoom))
                            .children(pages),
                    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: View = View {
        zoom: 1.0,
        x: 0.0,
        y: -300.0,
    };

    #[test]
    fn what_is_under_the_finger_stays_there_while_the_pages_grow() {
        let at = (120.0, 200.0);
        let under = |view: View| ((at.0 - view.x) / view.zoom, (at.1 - view.y) / view.zoom);
        let large = WHOLE.zoomed(2.0, at);
        assert_eq!(under(large), under(WHOLE));
        assert_eq!(under(WHOLE.toward(large, 0.5)), under(WHOLE));
        assert_eq!(large.zoomed(1.0, at), WHOLE);
    }

    #[test]
    fn a_view_never_shows_past_the_edges_of_the_pages() {
        let (content, room) = ((400.0, 1000.0), (400.0, 700.0));
        let far = View {
            zoom: 2.0,
            x: -900.0,
            y: 50.0,
        };
        let kept = far.kept_in(content, room);
        assert_eq!((kept.x, kept.y), (-400.0, 0.0));
        let short = WHOLE.kept_in((400.0, 500.0), room);
        assert_eq!((short.x, short.y), (0.0, 0.0));
    }
}

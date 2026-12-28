//! A presentation shown on the phone: one slide at a time over black, fitted to the screen, turned by a swipe that
//! follows the finger, with its controls a tap away.

use std::sync::Arc;
use web_time::{Duration, Instant};

use cardinal_i18n::tr;
use gpui::{
    div, img, prelude::*, px, AnyElement, ClickEvent, Context, Div, EventEmitter, ObjectFit,
    RenderImage, SharedString, Stateful, Task, TouchPhase, Window,
};
use gpui_kit_assets::IconName;

use super::look::{self, Icon};
use super::sheet::{self, Glide};
use super::TAP;
use crate::doc::Document;
use crate::theme::tokens::space;
use crate::theme::{Tokens, MONO_FONT};

/// How long a slide takes to slide into place after a release or a press of an arrow.
const TURN: Duration = Duration::from_millis(350);
/// How long the controls take to fade in or out.
const FADE: Duration = Duration::from_millis(200);
/// A release with the slide moved further than this share of the screen turns it.
const TURNED: f32 = 0.25;
/// A release faster than this, in pixels per millisecond, turns the slide however short the swipe.
const FLING: f32 = 0.4;
/// A hold that moves less than this, in pixels, is a tap.
const TAP_SLOP: f32 = 10.0;
/// How long the controls show when the slides open, so their way out is seen before they leave the slide alone.
const FIRST_SHOWN: Duration = Duration::from_millis(3000);
/// How much of a swipe past the first or the last slide the slide follows.
const PAST_END: f32 = 0.3;
/// The distance from the close button to the left edge of the screen.
const CLOSE_LEFT: f32 = 20.0;
/// The least width of the slide number's glass.
const COUNT_WIDTH: f32 = 58.0;
/// The width of the glass the two arrows share.
const ARROWS_WIDTH: f32 = 100.0;

/// Emitted when the presentation is left.
pub(super) struct Closed;

/// The user asked to change the text of the slides.
pub(super) struct Write;

/// One slide: its size in points and its picture once drawn.
struct Slide {
    w: f32,
    h: f32,
    image: Arc<RenderImage>,
}

/// The finger or pointer on the slides.
#[derive(Clone, Copy, Debug)]
struct Swipe {
    from: (f32, f32),
    last: (f32, Instant),
    velocity: f32,
    moved: bool,
}

pub(super) struct Presenting {
    doc: Document,
    tokens: Tokens,
    slides: Vec<Slide>,
    /// Why the slides could not be laid out.
    error: Option<String>,
    /// The size the slides were drawn for, in screen pixels.
    drawn_for: Option<(f32, f32)>,
    index: usize,
    /// How far the slide in view sits from its place, gliding back to it.
    drift: Glide,
    swipe: Option<Swipe>,
    /// The width of the screen in the last frame, in window pixels.
    width: f32,
    controls: bool,
    controls_fade: Glide,
    /// How much of the controls showed in the last frame.
    controls_shown: f32,
    /// Hides the controls the slides opened with.
    first_shown: Option<Task<()>>,
    _drawing: Option<Task<()>>,
}

impl EventEmitter<Closed> for Presenting {}
impl EventEmitter<Write> for Presenting {}

impl Presenting {
    pub(super) fn new(doc: Document, tokens: Tokens, cx: &mut Context<Self>) -> Self {
        let now = Instant::now();
        cx.on_release(|this, cx| {
            let slides = std::mem::take(&mut this.slides);
            let images = slides.into_iter().map(|slide| slide.image).collect();
            crate::render::picture::drop_images(images, cx);
        })
        .detach();
        Self {
            doc,
            tokens,
            slides: Vec::new(),
            error: None,
            drawn_for: None,
            index: 0,
            drift: Glide::over(0.0, now, Duration::ZERO),
            swipe: None,
            width: 0.0,
            controls: true,
            controls_fade: Glide::over(1.0, now, Duration::ZERO),
            controls_shown: 1.0,
            first_shown: Some(Self::hide_later(cx)),
            _drawing: None,
        }
    }

    /// Hides the controls after a moment, unless the user touches the slides before.
    fn hide_later(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FIRST_SHOWN).await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                if this.first_shown.take().is_some() && this.controls {
                    this.toggle_controls(cx);
                }
            });
        })
    }

    /// Takes back the document [`Self::take`] gave, to go on at the slide it was left at.
    pub(super) fn put_back(&mut self, doc: Document) {
        self.doc = doc;
        self.drawn_for = None;
    }

    pub(super) fn set_look(&mut self, tokens: Tokens, cx: &mut Context<Self>) {
        self.tokens = tokens;
        self.drawn_for = None;
        cx.notify();
    }

    /// Gives the document back.
    pub(super) fn take(&mut self) -> Document {
        std::mem::replace(
            &mut self.doc,
            Document::blank(0, cardinal_core::DiagramKind::Free, 0),
        )
    }

    /// Lays the slides out off the main thread and draws each to fit `w` × `h` screen pixels.
    fn draw(&mut self, (w, h): (f32, f32), cx: &mut Context<Self>) {
        self.drawn_for = Some((w, h));
        let Some(presentation) = self.doc.presentation() else {
            self.error = Some(tr!("paper.no_aesthetic").to_string());
            return;
        };
        let markup = match crate::slides::slides_markup_on_screen(
            self.doc.project_ref(),
            presentation,
            self.tokens.dark,
        ) {
            Ok(markup) => markup,
            Err(error) => {
                self.error = Some(format!("{error:#}"));
                return;
            }
        };
        self._drawing = Some(cx.spawn(async move |this, cx| {
            let today = crate::paper::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    let pages = cardinal_paper::compile(&markup, today)?;
                    let drawn: Vec<Slide> = (0..pages.len())
                        .filter_map(|i| {
                            let (slide_w, slide_h) = pages.page_size(i)?;
                            let scale = (w / slide_w).min(h / slide_h);
                            let image = crate::paper::layout::rasterize(&pages.svg(i)?, scale)?;
                            Some(Slide {
                                w: slide_w,
                                h: slide_h,
                                image,
                            })
                        })
                        .collect();
                    anyhow::Ok(drawn)
                })
                .await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                match drawn {
                    Ok(slides) => {
                        this.index = this.index.min(slides.len().saturating_sub(1));
                        let old = std::mem::replace(&mut this.slides, slides);
                        let old = old.into_iter().map(|slide| slide.image).collect();
                        crate::render::picture::drop_images(old, cx);
                        this.error = None;
                    }
                    Err(error) => this.error = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        }));
    }

    fn reduced(cx: &Context<Self>) -> bool {
        cx.reduce_motion()
    }

    /// Where the slide in view sits now, in window pixels from its place.
    fn offset(&self, now: Instant) -> f32 {
        match self.swipe {
            Some(swipe) if swipe.moved => {
                follow(swipe.last.0 - swipe.from.0, self.index, self.slides.len())
            }
            _ => self.drift.at(0.0, now),
        }
    }

    /// Turns to the slide `step` away, sliding it in from where the slide in view stands; does nothing past the ends.
    fn turn(&mut self, step: isize, from: f32, cx: &mut Context<Self>) {
        let Some(index) = self.index.checked_add_signed(step) else {
            self.settle(from, cx);
            return;
        };
        if index >= self.slides.len() {
            self.settle(from, cx);
            return;
        }
        self.index = index;
        let entering = from + step as f32 * self.width;
        self.settle(entering, cx);
    }

    /// Glides the slide in view back to its place from `from`.
    fn settle(&mut self, from: f32, cx: &mut Context<Self>) {
        let duration = if Self::reduced(cx) {
            Duration::ZERO
        } else {
            TURN
        };
        self.drift = Glide::over(from, Instant::now(), duration);
        cx.notify();
    }

    fn toggle_controls(&mut self, cx: &mut Context<Self>) {
        self.first_shown = None;
        self.controls = !self.controls;
        self.controls_fade = Glide::over(self.controls_shown, Instant::now(), FADE);
        cx.notify();
    }

    fn hold(&mut self, phase: TouchPhase, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let now = Instant::now();
        match phase {
            TouchPhase::Started => {
                let offset = self.offset(now);
                self.swipe = Some(Swipe {
                    from: (x - offset, y),
                    last: (x, now),
                    velocity: 0.0,
                    moved: offset != 0.0,
                });
            }
            TouchPhase::Moved => {
                let Some(swipe) = &mut self.swipe else { return };
                let elapsed = now.saturating_duration_since(swipe.last.1).as_secs_f32() * 1000.0;
                if elapsed > 0.0 {
                    swipe.velocity = (x - swipe.last.0) / elapsed;
                }
                swipe.last = (x, now);
                swipe.moved |=
                    (x - swipe.from.0).abs() > TAP_SLOP || (y - swipe.from.1).abs() > TAP_SLOP;
                cx.notify();
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let offset = self.offset(now);
                let Some(swipe) = self.swipe.take() else {
                    return;
                };
                if !swipe.moved {
                    if phase == TouchPhase::Ended {
                        self.toggle_controls(cx);
                    }
                    return;
                }
                let still =
                    now.saturating_duration_since(swipe.last.1) > Duration::from_millis(100);
                let velocity = if still { 0.0 } else { swipe.velocity };
                let step = step(offset, velocity, self.width);
                if step == 0 {
                    self.settle(offset, cx);
                } else {
                    self.turn(step, offset, cx);
                }
            }
        }
    }

    /// The dark glass the controls share, a tap high.
    fn glass() -> Div {
        div()
            .h(px(TAP))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(look::reader::glass())
            .border_1()
            .border_color(look::reader::glass_edge())
    }

    /// An arrow that turns the slides.
    fn arrow(id: &'static str, icon: IconName) -> Stateful<Div> {
        div()
            .id(id)
            .size(px(TAP))
            .flex()
            .items_center()
            .justify_center()
            .child(look::icon(icon, look::reader::glass_ink(), Icon::Back))
    }

    fn render_controls(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.controls_shown;
        if shown <= 0.0 {
            return None;
        }
        let insets = super::insets(window);
        // The side insets are left out: a phone on its side has its notch at mid-height, clear of the corners.
        let edge = px(space::SECTIONS);
        let top = insets.top.max(edge);
        let count = self.slides.len();
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(shown)
                .child(
                    Self::glass()
                        .id("phone-present-close")
                        .absolute()
                        .top(top)
                        .left(px(CLOSE_LEFT))
                        .w(px(TAP))
                        .occlude()
                        .child(look::icon(
                            IconName::X,
                            look::reader::glass_ink(),
                            Icon::Bar,
                        ))
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Closed))),
                )
                .child(
                    Self::glass()
                        .id("phone-present-write")
                        .absolute()
                        .top(top)
                        .right(px(space::ROWS
                            + if count > 0 {
                                COUNT_WIDTH + space::RELATED
                            } else {
                                0.0
                            }))
                        .w(px(TAP))
                        .occlude()
                        .child(look::icon(
                            IconName::Pencil,
                            look::reader::glass_ink(),
                            Icon::Bar,
                        ))
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Write))),
                )
                .when(count > 0, |layer| {
                    layer.child(
                        Self::glass()
                            .absolute()
                            .top(top)
                            .right(px(space::ROWS))
                            .min_w(px(COUNT_WIDTH))
                            .px(px(space::INSIDE))
                            .font_family(MONO_FONT)
                            .text_size(px(look::reader::COUNT_TEXT))
                            .text_color(look::reader::glass_ink())
                            .child(format!("{} / {count}", self.index + 1)),
                    )
                })
                .when(count > 1, |layer| {
                    layer.child(
                        div()
                            .absolute()
                            .bottom(insets.bottom.max(edge))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                Self::glass()
                                    .occlude()
                                    .w(px(ARROWS_WIDTH))
                                    .child(
                                        Self::arrow("phone-present-back", IconName::ChevronLeft)
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, _, cx| {
                                                    this.turn(-1, 0.0, cx)
                                                },
                                            )),
                                    )
                                    .child(
                                        Self::arrow("phone-present-next", IconName::ChevronRight)
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, _, cx| this.turn(1, 0.0, cx),
                                            )),
                                    ),
                            ),
                    )
                })
                .into_any_element(),
        )
    }

    /// Slide `index` drawn `offset` pixels from its place in a screen `w` × `h`.
    fn render_slide(&self, index: usize, offset: f32, (w, h): (f32, f32)) -> Option<AnyElement> {
        let slide = self.slides.get(index)?;
        let scale = (w / slide.w).min(h / slide.h);
        Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(offset))
                .w(px(w))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    img(gpui::ImageSource::Render(slide.image.clone()))
                        .w(px(slide.w * scale))
                        .h(px(slide.h * scale))
                        .object_fit(ObjectFit::Fill),
                )
                .into_any_element(),
        )
    }
}

impl Render for Presenting {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let insets = super::insets(window);
        let viewport = window.viewport_size();
        let w = f32::from(viewport.width);
        let h = f32::from(viewport.height);
        let room = (
            w - f32::from(insets.left + insets.right),
            // The slide goes under the home indicator, since a phone on its side has no height to spare.
            h,
        );
        self.width = w;
        let drawn = (
            room.0 * window.scale_factor(),
            room.1 * window.scale_factor(),
        );
        if self.drawn_for != Some(drawn) && room.0 > 50.0 && room.1 > 50.0 {
            self.draw(drawn, cx);
        }
        // With nothing to show but an error, the way out stays in sight.
        let target = if self.controls || self.error.is_some() {
            1.0
        } else {
            0.0
        };
        self.controls_shown = self.controls_fade.at(target, now);
        if self.drift.moving(now) || self.controls_fade.moving(now) {
            window.request_animation_frame();
        }
        let offset = self.offset(now);
        let neighbour = if offset > 0.0 {
            self.index.checked_sub(1).map(|index| (index, offset - w))
        } else if offset < 0.0 {
            Some((self.index + 1, offset + w))
        } else {
            None
        };
        let notice = self.error.clone().or_else(|| {
            self.slides
                .is_empty()
                .then(|| tr!("phone.laying_out").to_string())
        });
        let tokens = self.tokens;
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(gpui::black())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(insets.left)
                    .w(px(room.0))
                    .h(px(room.1))
                    .children(self.render_slide(self.index, offset, room))
                    .children(neighbour.and_then(|(index, at)| self.render_slide(index, at, room))),
            )
            .child(sheet::track(cx.entity(), Self::hold))
            .when_some(notice, |screen, notice| {
                screen.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .h(px(look::reader::PILL))
                                .px(px(space::ROWS))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(look::floating(&tokens))
                                .text_size(px(look::reader::COUNT_TEXT))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(notice)),
                        ),
                )
            })
            .children(self.render_controls(window, cx))
    }
}

/// Where a slide sits when a swipe has moved `moved` pixels: with the finger, or behind it past the ends.
fn follow(moved: f32, index: usize, count: usize) -> f32 {
    let past_end = (moved > 0.0 && index == 0) || (moved < 0.0 && index + 1 >= count);
    if past_end {
        moved * PAST_END
    } else {
        moved
    }
}

/// The slide a release turns to, counted from the one in view: the next one after a fling or a long swipe to the
/// left, the one before after one to the right, and the same one otherwise.
fn step(offset: f32, velocity: f32, width: f32) -> isize {
    let far = offset.abs() > width * TURNED;
    if velocity < -FLING || (far && offset < 0.0 && velocity <= 0.0) {
        1
    } else if velocity > FLING || (far && offset > 0.0 && velocity >= 0.0) {
        -1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_past_either_end_follows_less_of_the_finger() {
        assert_eq!(follow(100.0, 0, 3), 100.0 * PAST_END);
        assert_eq!(follow(-100.0, 2, 3), -100.0 * PAST_END);
        assert_eq!(follow(100.0, 1, 3), 100.0);
        assert_eq!(follow(-100.0, 1, 3), -100.0);
    }

    #[test]
    fn a_fling_or_a_long_swipe_turns_and_a_short_slow_one_does_not() {
        assert_eq!(step(-30.0, -0.8, 400.0), 1);
        assert_eq!(step(30.0, 0.8, 400.0), -1);
        assert_eq!(step(-150.0, 0.0, 400.0), 1);
        assert_eq!(step(150.0, 0.0, 400.0), -1);
        assert_eq!(step(-30.0, -0.1, 400.0), 0);
        // A long swipe thrown back the other way stays.
        assert_eq!(step(-150.0, 0.2, 400.0), 0);
    }
}

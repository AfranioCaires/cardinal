//! Showing a presentation: one slide at a time over the whole window, fitted to it, walked with the arrow keys, Space
//! and clicks through each slide's reveal steps and on to the next slide. Escape ends it. Between slides the camera
//! glides or cuts, as the slide's transition and the presenter settings say ([`Glide`]); the presenter's view and the
//! audience's screen ([`super::presenter`]) follow the same show.

use std::f32::consts::PI;
use std::time::Duration;

use cardinal_core::presentation::navigate::{self, Cue};
use cardinal_core::project::ModelId;
use gpui::{
    div, prelude::*, px, AnyElement, Context, KeyDownEvent, MouseButton, Pixels, Size, Styled,
    Window,
};
use web_time::Instant;

use super::stage::Mode;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// How much the camera pulls back halfway through a glide, as a share of the fitted size.
const ZOOM_OUT: f32 = 0.12;
/// The steps the pull back moves in, as a share of the fitted size.
// GPUI keeps the glyphs of every text size it draws and never frees them, and a smooth pull back drew the slides'
// text at a new size on every frame: 45 s of glides grew the heap from 33 to 167 MB. In steps of 1% a glide draws
// 13 sizes and the heap stays at 34 MB.
const ZOOM_STEP: f32 = 0.01;
/// The space between two slides on the camera's strip, as a share of the screen width.
const STRIP_GAP: f32 = 0.08;

/// The presentation being shown and where in it.
pub(crate) struct Show {
    pub doc: u64,
    pub presentation: ModelId,
    pub cue: Cue,
    /// Whether showing made the window fill the screen, so ending gives the screen back.
    fullscreen: bool,
    /// The camera's glide into the cue's slide, while it lasts.
    pub(crate) glide: Option<Glide>,
    /// The presenter's view, when the show runs in presenter mode.
    pub(crate) presenter: Option<super::presenter::Presenter>,
}

/// The camera moving from the cue it left to the current one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glide {
    pub from: Cue,
    pub started: Instant,
    pub length: Duration,
}

impl Glide {
    /// How far along the glide is at `now`, eased out, from 0 to 1.
    pub(crate) fn progress(&self, now: Instant) -> f32 {
        let length = self.length.as_secs_f32().max(f32::EPSILON);
        let t =
            (now.saturating_duration_since(self.started).as_secs_f32() / length).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

impl Workspace {
    /// Shows the open presentation from its first slide, or from the slide shown in the editor.
    pub(crate) fn present(
        &mut self,
        from_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_show(from_start, window, cx);
    }

    /// Starts showing the open presentation over the whole window; `false` when it has no slides.
    pub(crate) fn start_show(
        &mut self,
        from_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.slides_commit(cx);
        let Some(doc) = self.doc() else { return false };
        let Some(presentation) = doc.presentation() else {
            return false;
        };
        let Some(first) = navigate::first(presentation) else {
            return false;
        };
        let cue = match (from_start, self.slide_index()) {
            (false, Some(slide)) => Cue { slide, step: 0 },
            _ => first,
        };
        let fullscreen = !window.is_fullscreen();
        if fullscreen {
            window.toggle_fullscreen();
        }
        self.slides.show = Some(super::Show {
            doc: doc.id,
            presentation: presentation.id.clone(),
            cue,
            fullscreen,
            glide: None,
            presenter: None,
        });
        self.slides.show_focus.focus(window, cx);
        cx.notify();
        true
    }

    /// How long the camera glides into slide `slide`, or `None` to cut: the slide's own transition over the camera
    /// setting, and always a cut when motion is reduced.
    pub(crate) fn glide_length(&self, slide: usize) -> Option<Duration> {
        if self.settings.accessibility.reduces_motion() {
            return None;
        }
        let transition = self.presentation()?.slides.get(slide)?.transition;
        transition
            .unwrap_or(self.settings.presenter.camera.transition())
            .glide_ms()
            .map(|ms| Duration::from_millis(u64::from(ms)))
    }

    /// Moves the show one cue forward, or back with `back`; past the last cue the show ends.
    pub(crate) fn show_step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(show) = &self.slides.show else {
            return;
        };
        let cue = show.cue;
        let Some(presentation) = self.presentation() else {
            self.end_show(window, cx);
            return;
        };
        let next = if back {
            navigate::previous(presentation, cue)
        } else {
            navigate::next(presentation, cue)
        };
        match (next, back) {
            (Some(next), _) => {
                let glide = (next.slide != cue.slide)
                    .then(|| self.glide_length(next.slide))
                    .flatten()
                    .map(|length| Glide {
                        from: cue,
                        started: cx.background_executor().now(),
                        length,
                    });
                if let Some(show) = &mut self.slides.show {
                    show.cue = next;
                    if next.slide != cue.slide {
                        show.glide = glide;
                    }
                }
            }
            (None, false) => self.end_show(window, cx),
            (None, true) => {}
        }
        cx.notify();
    }

    /// Ends the show, closes the audience's screen and returns to the editor on the slide it stopped at.
    pub(crate) fn end_show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(show) = self.slides.show.take() else {
            return;
        };
        if let Some(audience) = show.presenter.and_then(|p| p.audience) {
            cx.defer(move |cx| {
                // The audience may already have closed its window.
                audience
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            });
        }
        if show.fullscreen && window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        self.slides.selected = self
            .presentation()
            .and_then(|p| p.slides.get(show.cue.slide))
            .map(|s| s.id)
            .or(self.slides.selected);
        self.slides.focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn show_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.keystroke.key.as_str() {
            "right" | "down" | "space" | "pagedown" | "enter" => self.show_step(false, window, cx),
            "left" | "up" | "pageup" | "backspace" => self.show_step(true, window, cx),
            "escape" => self.end_show(window, cx),
            "b" => self.toggle_blank(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Whether a show of the open presentation still runs; one whose presentation is no longer open ends.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(show) = &self.slides.show else {
            return false;
        };
        let current = self.doc().is_some_and(|d| {
            d.id == show.doc && d.active_presentation.as_ref() == Some(&show.presentation)
        });
        if !current {
            self.end_show(window, cx);
        }
        current
    }

    /// The slide at `cue` fitted to `size`, or, while `glide` lasts, the camera moving to it from the slide it left:
    /// both slides side by side on one strip, panned across with a slight pull back halfway. The flag says whether
    /// the camera still moves.
    pub(crate) fn render_camera(
        &mut self,
        cue: Cue,
        glide: Option<Glide>,
        size: Size<Pixels>,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, bool)> {
        let view = self.slide_view(cue.slide, Mode::Show, Some(cue.step))?;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let fit = (width / view.width).min(height / view.height);
        let now = cx.background_executor().now();
        let moving = glide
            .filter(|glide| glide.from.slide != cue.slide)
            .map(|glide| (glide, glide.progress(now)))
            .filter(|(_, t)| *t < 1.0);
        let Some((glide, t)) = moving else {
            if let Some(show) = &mut self.slides.show {
                show.glide = None;
            }
            let slide = self.render_slide_view(view, fit, Mode::Show, tokens, cx);
            return Some((slide.into_any_element(), false));
        };
        let direction = if glide.from.slide < cue.slide {
            1.0
        } else {
            -1.0
        };
        let zoom = ((1.0 - ZOOM_OUT * (t * PI).sin()) / ZOOM_STEP).round() * ZOOM_STEP;
        let scale = fit * zoom;
        let pitch = (view.width * fit + width * STRIP_GAP) * zoom;
        let from = self.slide_view(glide.from.slide, Mode::Show, Some(glide.from.step));
        let mut strip = div()
            .relative()
            .w(size.width)
            .h(size.height)
            .overflow_hidden();
        for (view, at) in [
            from.map(|view| (view, -direction * t)),
            Some((view, direction * (1.0 - t))),
        ]
        .into_iter()
        .flatten()
        {
            let left = width / 2.0 + at * pitch - view.width * scale / 2.0;
            let top = (height - view.height * scale) / 2.0;
            let slide = self.render_slide_view(view, scale, Mode::Show, tokens, cx);
            strip = strip.child(div().absolute().left(px(left)).top(px(top)).child(slide));
        }
        Some((strip.into_any_element(), true))
    }

    /// The show over the whole window: the presenter's view in presenter mode, else the slide over black. Nothing
    /// when no show runs.
    pub(crate) fn render_show(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.show_current(window, cx) {
            return None;
        }
        let show = self.slides.show.as_ref()?;
        if show.presenter.is_some() {
            return self.render_presenter(window, cx);
        }
        let (cue, glide) = (show.cue, show.glide);
        let Some((slide, moving)) =
            self.render_camera(cue, glide, window.viewport_size(), tokens, cx)
        else {
            self.end_show(window, cx);
            return None;
        };
        if moving {
            window.request_animation_frame();
        }
        Some(
            div()
                .id("slide-show")
                .key_context("SlideShow")
                .track_focus(&self.slides.show_focus)
                .size_full()
                .bg(gpui::black())
                .flex()
                .items_center()
                .justify_center()
                .on_key_down(cx.listener(Self::show_key))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.show_step(false, window, cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, window, cx| this.show_step(true, window, cx)),
                )
                .child(slide)
                .into_any_element(),
        )
    }
}

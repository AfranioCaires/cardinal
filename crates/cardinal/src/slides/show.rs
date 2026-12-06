//! Showing a presentation: one slide at a time over the whole window, fitted to it, walked with the arrow keys, Space
//! and clicks through each slide's reveal steps and on to the next slide. Escape ends it.

use cardinal_core::presentation::navigate::{self, Cue};
use cardinal_core::project::ModelId;
use gpui::{div, prelude::*, AnyElement, Context, KeyDownEvent, MouseButton, Styled, Window};

use super::stage::Mode;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// The presentation being shown and where in it.
pub(crate) struct Show {
    pub doc: u64,
    pub presentation: ModelId,
    pub cue: Cue,
    /// Whether showing made the window fill the screen, so ending gives the screen back.
    fullscreen: bool,
}

impl Workspace {
    /// Shows the open presentation from its first slide, or from the slide shown in the editor.
    pub(crate) fn present(
        &mut self,
        from_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.slides_commit(cx);
        let Some(doc) = self.doc() else { return };
        let Some(presentation) = doc.presentation() else {
            return;
        };
        let Some(first) = navigate::first(presentation) else {
            return;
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
        });
        self.slides.show_focus.focus(window, cx);
        cx.notify();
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
                if let Some(show) = &mut self.slides.show {
                    show.cue = next;
                }
            }
            (None, false) => self.end_show(window, cx),
            (None, true) => {}
        }
        cx.notify();
    }

    /// Ends the show and returns to the editor on the slide it stopped at.
    pub(crate) fn end_show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(show) = self.slides.show.take() else {
            return;
        };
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

    fn show_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "right" | "down" | "space" | "pagedown" | "enter" => self.show_step(false, window, cx),
            "left" | "up" | "pageup" | "backspace" => self.show_step(true, window, cx),
            "escape" => self.end_show(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The slide being shown, fitted to the window over black, or nothing when no show runs. A show whose
    /// presentation is no longer open ends.
    pub(crate) fn render_show(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let show = self.slides.show.as_ref()?;
        let current = self.doc().is_some_and(|d| {
            d.id == show.doc && d.active_presentation.as_ref() == Some(&show.presentation)
        });
        let cue = show.cue;
        let view = current
            .then(|| self.slide_view(cue.slide, Mode::Show, Some(cue.step)))
            .flatten();
        let Some(view) = view else {
            self.end_show(window, cx);
            return None;
        };
        let size = window.viewport_size();
        let scale = (f32::from(size.width) / view.width).min(f32::from(size.height) / view.height);
        let slide = self.render_slide_view(view, scale, Mode::Show, tokens, cx);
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

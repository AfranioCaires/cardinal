//! The middle button's autoscroll over the pages, as in browsers and Word on Windows: a click drops an anchor, the
//! pages scroll toward the pointer, faster the farther it is, and the next click or Esc stops. Holding the button,
//! moving and letting go also stops.

use std::time::Duration;

use gpui::{div, prelude::*, px, AnyElement, Context, Pixels, Point, Task};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// How far, in pixels, the pointer may move from the anchor before the pages scroll.
const DEAD_ZONE: f32 = 10.0;
/// Pixels scrolled per tick for each pixel beyond the dead zone.
const SPEED: f32 = 0.12;
const TICK: Duration = Duration::from_millis(16);
/// Size of the anchor drawn where the autoscroll started: an icon button.
const ANCHOR: f32 = crate::theme::tokens::Control::IconButton.height();

/// An autoscroll going on: where it started, where the pointer is, and whether the button was held and moved.
pub(crate) struct Autoscroll {
    origin: Point<Pixels>,
    pointer: Point<Pixels>,
    held: bool,
    _tick: Task<()>,
}

impl Autoscroll {
    /// How far, in pixels, the pointer is below (or, negative, above) the anchor.
    pub(crate) fn distance(&self) -> f32 {
        f32::from(self.pointer.y - self.origin.y)
    }
}

impl Workspace {
    /// A press of the middle button over the pages at `at`: starts the autoscroll, or stops the one going on.
    pub(crate) fn paper_middle_down(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.paper_stop_autoscroll(cx) {
            return;
        }
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(TICK).await;
            let Some(entity) = this.upgrade() else { return };
            let going = entity.update(cx, |this, cx| this.paper_autoscroll_tick(cx));
            if !going {
                return;
            }
        });
        self.paper.autoscroll = Some(Autoscroll {
            origin: at,
            pointer: at,
            held: false,
            _tick: tick,
        });
        cx.notify();
    }

    /// The middle button came up: an autoscroll driven by holding the button and moving ends.
    pub(crate) fn paper_middle_up(&mut self, cx: &mut Context<Self>) {
        if self.paper.autoscroll.as_ref().is_some_and(|a| a.held) {
            self.paper_stop_autoscroll(cx);
        }
    }

    /// Follows the pointer during an autoscroll.
    pub(crate) fn paper_autoscroll_pointer(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(autoscroll) = self.paper.autoscroll.as_mut() else {
            return;
        };
        autoscroll.pointer = at;
        cx.notify();
    }

    /// Marks that the middle button is held while the pointer moved away, so letting it go ends the autoscroll.
    pub(crate) fn paper_middle_held(&mut self, at: Point<Pixels>) {
        if let Some(autoscroll) = self.paper.autoscroll.as_mut() {
            if f32::from((at.y - autoscroll.origin.y).abs()) > DEAD_ZONE {
                autoscroll.held = true;
            }
        }
    }

    /// Stops the autoscroll; returns whether one was going on.
    pub(crate) fn paper_stop_autoscroll(&mut self, cx: &mut Context<Self>) -> bool {
        let stopped = self.paper.autoscroll.take().is_some();
        if stopped {
            cx.notify();
        }
        stopped
    }

    fn paper_autoscroll_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(autoscroll) = self.paper.autoscroll.as_ref() else {
            return false;
        };
        if !self.paper_is_open() {
            self.paper.autoscroll = None;
            return false;
        }
        let dy = autoscroll_step(autoscroll.distance());
        if dy != 0.0 {
            self.paper_scroll_by(dy);
            cx.notify();
        }
        true
    }

    /// The anchor of the autoscroll, at the window point where it started.
    pub(crate) fn render_autoscroll_anchor(&self, tokens: &Tokens) -> Option<AnyElement> {
        let origin = self.paper.autoscroll.as_ref()?.origin;
        let anchor = div()
            .size(px(ANCHOR))
            .rounded_full()
            .bg(tokens.panel)
            .border_1()
            .border_color(tokens.hairline_strong)
            .shadow_md()
            .flex()
            .items_center()
            .justify_center()
            .child(ui::icon_sized(
                IconName::ChevronsUpDown,
                tokens.text,
                ui::IconSize::Panel,
            ));
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(gpui::point(
                        origin.x - px(ANCHOR / 2.0),
                        origin.y - px(ANCHOR / 2.0),
                    ))
                    .child(anchor),
            )
            .into_any_element(),
        )
    }
}

/// Pixels to scroll in one tick when the pointer is `distance` pixels below (or, negative, above) the anchor.
fn autoscroll_step(distance: f32) -> f32 {
    let beyond = distance.abs() - DEAD_ZONE;
    if beyond <= 0.0 {
        return 0.0;
    }
    (beyond * SPEED).copysign(distance)
}

#[cfg(test)]
mod tests {
    use super::autoscroll_step;

    #[test]
    fn the_pointer_near_the_anchor_does_not_scroll_and_farther_scrolls_faster() {
        assert_eq!(autoscroll_step(6.0), 0.0);
        assert_eq!(autoscroll_step(-6.0), 0.0);
        assert!(autoscroll_step(40.0) > 0.0);
        assert!(autoscroll_step(-40.0) < 0.0);
        assert!(autoscroll_step(200.0) > autoscroll_step(40.0));
    }
}

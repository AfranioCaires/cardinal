//! A sheet that rises from the bottom edge, follows the finger that pulls it down and leaves when flung or pulled
//! far enough, as Vaul's drawer does on the web.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    canvas, div, px, App, Context, DispatchPhase, Entity, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Styled as _, TouchDragEvent,
    TouchPhase, Window,
};
use web_time::Instant;

use crate::theme::tokens::Bezier;
use crate::ui;

/// Vaul's drawer curve: it leaves fast and settles slowly, like iOS sheets.
const CURVE: Bezier = [0.32, 0.72, 0.0, 1.0];
/// Vaul's drawer duration for a whole trip, open or closed.
const DURATION: Duration = Duration::from_millis(500);
/// A release faster than this, in pixels per millisecond downward, closes the sheet (Vaul's velocity threshold).
const FLING: f32 = 0.4;
/// A release with more than this share of the sheet pulled below the edge closes it (Vaul's close threshold).
const PULLED_OUT: f32 = 0.25;
/// How far below its bottom edge a sheet's colour continues, so a sheet pulled above its resting place shows no gap.
pub(crate) const BELOW: f32 = 48.0;
/// How dark the scrim gets under an open sheet.
pub(crate) const SCRIM: f32 = 0.4;

/// The finger or pointer holding the sheet.
#[derive(Clone, Copy, Debug)]
struct Pull {
    /// Where the hold started, in window pixels.
    from: f32,
    /// How much of the sheet hid below the edge when the hold started.
    base: f32,
    /// When the hold started.
    started: Instant,
    /// The last position seen.
    last: f32,
}

/// Where a sheet is: how much of it hides below the bottom edge, from 0 (open) to 1 (gone), gliding between two such
/// shares or held by a finger.
#[derive(Clone, Debug)]
pub(crate) struct Drawer {
    from: f32,
    to: f32,
    /// When the glide started; an opening sheet starts at its first drawn frame, so the work of drawing that frame does
    /// not eat the start of the curve.
    started: Cell<Option<Instant>>,
    duration: Duration,
    pull: Option<Pull>,
    /// The sheet's height in pixels at its last layout, to turn a pull into a share.
    height: Rc<Cell<f32>>,
    /// Counts departures, so a close that finishes after the sheet was opened again does nothing.
    departures: u64,
}

impl Drawer {
    /// A sheet that starts rising at `now`; under reduced motion it is open at once.
    pub(crate) fn opening(now: Instant, reduced: bool) -> Self {
        Self {
            from: 1.0,
            to: 0.0,
            started: Cell::new(reduced.then_some(now)),
            duration: if reduced { Duration::ZERO } else { DURATION },
            pull: None,
            height: Rc::new(Cell::new(0.0)),
            departures: 0,
        }
    }

    /// Starts the glide at `now` if it waits for its first frame.
    pub(crate) fn begin(&self, now: Instant) {
        if self.started.get().is_none() {
            self.started.set(Some(now));
        }
    }

    /// How much of the sheet hides below the edge at `now`; below 0 while a finger lifts it above its resting place.
    pub(crate) fn hidden(&self, now: Instant) -> f32 {
        if let Some(pull) = self.pull {
            let height = self.height.get().max(1.0);
            let moved = pull.base * height + (pull.last - pull.from);
            if moved < 0.0 {
                return -damped(-moved) / height;
            }
            return moved / height;
        }
        let Some(started) = self.started.get() else {
            return self.from;
        };
        let elapsed = now.saturating_duration_since(started);
        let t = if self.duration.is_zero() {
            1.0
        } else {
            (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.0)
        };
        self.from + (self.to - self.from) * ui::motion::ease(CURVE, t)
    }

    /// Whether the sheet is still gliding at `now` and needs another frame.
    pub(crate) fn moving(&self, now: Instant) -> bool {
        self.pull.is_none()
            && self
                .started
                .get()
                .is_none_or(|started| now.saturating_duration_since(started) < self.duration)
    }

    /// Whether the sheet is on its way out.
    pub(crate) fn closing(&self) -> bool {
        self.to >= 1.0
    }

    /// Starts the sheet's departure from wherever it is, and returns the departure's number for [`Self::gone`].
    pub(crate) fn close(&mut self, now: Instant, reduced: bool) -> u64 {
        let from = self.hidden(now);
        self.pull = None;
        self.glide(from, 1.0, now, reduced);
        self.departures += 1;
        self.departures
    }

    /// How long the glide that started last takes, so a caller can wait for a departure.
    pub(crate) fn duration(&self) -> Duration {
        self.duration
    }

    /// Whether departure `number` is still the sheet's last one, so the sheet can be dropped once it ends.
    pub(crate) fn gone(&self, number: u64) -> bool {
        self.closing() && self.departures == number
    }

    fn glide(&mut self, from: f32, to: f32, now: Instant, reduced: bool) {
        self.from = from;
        self.to = to;
        self.started.set(Some(now));
        self.duration = if reduced { Duration::ZERO } else { DURATION };
    }

    /// A finger or the pointer takes hold of the sheet at height `y`.
    pub(crate) fn grab(&mut self, y: f32, now: Instant) {
        if self.closing() {
            return;
        }
        self.pull = Some(Pull {
            from: y,
            base: self.hidden(now).max(0.0),
            started: now,
            last: y,
        });
    }

    /// The hold moves to height `y`.
    pub(crate) fn drag(&mut self, y: f32) {
        if let Some(pull) = &mut self.pull {
            pull.last = y;
        }
    }

    /// The hold ends at `now`: a fling or a long pull closes the sheet, anything else brings it back. Returns the
    /// departure's number when it closes.
    pub(crate) fn release(&mut self, now: Instant, reduced: bool) -> Option<u64> {
        let pull = self.pull?;
        let hidden = self.hidden(now);
        // Vaul's speed: the whole distance over the whole hold, so a quick flick counts and a long rest slows it.
        let moved = pull.last - pull.from;
        let held = now.saturating_duration_since(pull.started).as_secs_f32() * 1000.0;
        let velocity = moved / held.max(1.0);
        if moved > 0.0 && (velocity > FLING || hidden >= PULLED_OUT) {
            return Some(self.close(now, reduced));
        }
        self.pull = None;
        self.glide(hidden, 0.0, now, reduced);
        None
    }

    /// Follows one step of a hold at height `y`; returns the departure's number when its end closes the sheet.
    pub(crate) fn follow(
        &mut self,
        phase: TouchPhase,
        y: f32,
        now: Instant,
        reduced: bool,
    ) -> Option<u64> {
        match phase {
            TouchPhase::Started => self.grab(y, now),
            TouchPhase::Moved => self.drag(y),
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.drag(y);
                return self.release(now, reduced);
            }
        }
        None
    }

    /// The sheet's offset below its resting place, in pixels, and the scrim's opacity, at `now`.
    pub(crate) fn frame(&self, now: Instant) -> (f32, f32) {
        let hidden = self.hidden(now).min(1.0);
        (hidden * self.height.get(), SCRIM * (1.0 - hidden.max(0.0)))
    }

    /// A layer to put inside the sheet, filling it, that keeps the sheet's height for turning pulls into shares.
    pub(crate) fn measure(&self) -> impl IntoElement {
        let height = self.height.clone();
        canvas(
            move |bounds, _, _| height.set(f32::from(bounds.size.height)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// How far a sheet lifted `up` pixels above its resting place by a finger moves: Vaul's logarithmic give, which
/// lets it rise a little and then hardly at all.
fn damped(up: f32) -> f32 {
    (8.0 * ((up + 1.0).ln() - 2.0)).max(0.0)
}

/// The sheet's offset and scrim opacity at this frame, asking for the next frame while it glides.
pub(crate) fn sample(drawer: &Drawer, window: &Window, cx: &App) -> (f32, f32) {
    let now = ui::motion::now(cx);
    drawer.begin(now);
    if drawer.moving(now) {
        window.request_animation_frame();
    }
    drawer.frame(now)
}

/// Waits `duration`, then runs `gone` on the view if `still_leaving` says the sheet did not open again meanwhile.
pub(crate) fn after_close<T: 'static>(
    duration: Duration,
    still_leaving: impl Fn(&T) -> bool + 'static,
    gone: fn(&mut T, &mut Context<T>),
    cx: &mut Context<T>,
) {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(duration).await;
        if let Some(this) = this.upgrade() {
            this.update(cx, |this, cx| {
                if still_leaving(this) {
                    gone(this, cx);
                }
            });
        }
    })
    .detach();
}

/// A size gliding on the drawer curve from where it stood to wherever its target is now, for sheets that change
/// height instead of sliding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glide {
    from: f32,
    started: Instant,
    duration: Duration,
}

impl Glide {
    /// A glide that starts at `now` from `from`; under reduced motion it is at its target at once.
    pub(crate) fn new(from: f32, now: Instant, reduced: bool) -> Self {
        Self {
            from,
            started: now,
            duration: if reduced { Duration::ZERO } else { DURATION },
        }
    }

    /// A glide that starts at `now` from `from` and takes `duration`.
    pub(crate) fn over(from: f32, now: Instant, duration: Duration) -> Self {
        Self {
            from,
            started: now,
            duration,
        }
    }

    /// The size at `now` on the way to `to`.
    pub(crate) fn at(&self, to: f32, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return to;
        }
        let elapsed = now.saturating_duration_since(self.started);
        let t = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.0);
        self.from + (to - self.from) * ui::motion::ease(CURVE, t)
    }

    /// Whether the glide is still under way at `now`.
    pub(crate) fn moving(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < self.duration
    }

    /// How long a whole glide takes.
    pub(crate) fn duration(&self) -> Duration {
        self.duration
    }
}

/// A layer that turns a finger or the pointer pulling on it into `pull` calls on `entity`, with the window height
/// of the hold. Put it first in the part of the sheet that can be pulled, filling it, so taps still reach the controls
/// above it.
pub(crate) fn grip<T: 'static>(
    entity: Entity<T>,
    pull: fn(&mut T, TouchPhase, f32, &mut Context<T>),
) -> impl IntoElement {
    track(entity, move |this, phase, (_, y), cx| {
        pull(this, phase, y, cx)
    })
}

/// A layer that turns a finger or the pointer held on it into `hold` calls on `entity`, with the window position
/// of the hold. Laid out as [`grip`] is.
pub(crate) fn track<T: 'static>(
    entity: Entity<T>,
    hold: impl Fn(&mut T, TouchPhase, (f32, f32), &mut Context<T>) + Clone + 'static,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let at = |position: gpui::Point<gpui::Pixels>| {
                (f32::from(position.x), f32::from(position.y))
            };
            // Listeners live for one frame, so only the owner knows whether a hold is under way: the steps after
            // the first go to it whatever this frame saw.
            let (entity_touch, touched, hold_touch) =
                (entity.clone(), hitbox.clone(), hold.clone());
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                if event.phase == TouchPhase::Started {
                    if !touched.is_hovered(window) {
                        return;
                    }
                    window.prevent_default();
                }
                entity_touch.update(cx, |this, cx| {
                    hold_touch(this, event.phase, at(event.position), cx)
                });
            });
            let (entity_down, hold_down) = (entity.clone(), hold.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                    && !window.last_input_was_touch()
                {
                    entity_down.update(cx, |this, cx| {
                        hold_down(this, TouchPhase::Started, at(event.position), cx)
                    });
                }
            });
            let (entity_move, hold_move) = (entity.clone(), hold.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left)
                {
                    entity_move.update(cx, |this, cx| {
                        hold_move(this, TouchPhase::Moved, at(event.position), cx)
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    entity.update(cx, |this, cx| {
                        hold(this, TouchPhase::Ended, at(event.position), cx)
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The sheet's colour continuing below its bottom edge, so a sheet lifted by a finger shows no gap under it. Put it
/// in the sheet, which must not clip its children.
pub(crate) fn below(color: impl Into<gpui::Hsla>) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(-BELOW))
        .h(px(BELOW))
        .bg(color.into())
}

/// The handle drawn at the top of a sheet, centred: the sign that it can be pulled.
pub(crate) fn handle(color: impl Into<gpui::Hsla>) -> impl IntoElement {
    div()
        .flex()
        .justify_center()
        .child(div().w(px(40.0)).h(px(5.0)).rounded_full().bg(color.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    fn open_drawer(start: Instant) -> Drawer {
        let drawer = Drawer::opening(start, false);
        drawer.begin(start);
        drawer.height.set(400.0);
        drawer
    }

    #[test]
    fn a_sheet_rises_on_the_drawer_curve_and_rests_open() {
        let start = Instant::now();
        let drawer = open_drawer(start);
        assert_eq!(drawer.hidden(start), 1.0);
        let midway = drawer.hidden(at(start, 250));
        assert!(midway > 0.0 && midway < 0.2, "{midway}");
        assert_eq!(drawer.hidden(at(start, 500)), 0.0);
        assert!(!drawer.moving(at(start, 500)));
    }

    #[test]
    fn a_slow_short_pull_brings_the_sheet_back() {
        let start = Instant::now();
        let mut drawer = open_drawer(start);
        drawer.grab(500.0, at(start, 600));
        drawer.drag(540.0);
        assert!((drawer.hidden(at(start, 800)) - 0.1).abs() < 1e-4);
        assert_eq!(drawer.release(at(start, 1000), false), None);
        assert!(!drawer.closing());
        assert!(drawer.moving(at(start, 1400)));
        assert_eq!(drawer.hidden(at(start, 1500)), 0.0);
    }

    #[test]
    fn a_fling_or_a_long_pull_closes_the_sheet() {
        let start = Instant::now();
        let mut flung = open_drawer(start);
        flung.grab(500.0, at(start, 600));
        flung.drag(530.0);
        let number = flung.follow(TouchPhase::Ended, 530.0, at(start, 650), false);
        assert_eq!(number, Some(1));
        assert!(flung.gone(1));

        let mut pulled = open_drawer(start);
        pulled.grab(500.0, at(start, 600));
        pulled.drag(650.0);
        assert!(pulled.release(at(start, 1500), false).is_some());
    }

    #[test]
    fn pulling_up_gives_a_little_and_opening_again_cancels_a_departure() {
        let start = Instant::now();
        let mut drawer = open_drawer(start);
        drawer.grab(500.0, at(start, 600));
        drawer.drag(300.0);
        let lifted = -drawer.hidden(at(start, 700)) * 400.0;
        assert!(
            (lifted - damped(200.0)).abs() < 1e-3 && lifted > 20.0 && lifted < 30.0,
            "{lifted}"
        );
        assert_eq!(drawer.release(at(start, 800), false), None);
        assert!(drawer.hidden(at(start, 1300)).abs() < 1e-6);
        let number = drawer.close(at(start, 800), false);
        let reopened = Drawer::opening(at(start, 900), false);
        assert!(drawer.gone(number));
        assert!(!reopened.gone(number));
    }

    #[test]
    fn a_height_glides_to_its_target_on_the_drawer_curve() {
        let start = Instant::now();
        let glide = Glide::new(0.0, start, false);
        assert_eq!(glide.at(400.0, start), 0.0);
        assert!(glide.at(400.0, at(start, 250)) > 300.0);
        assert_eq!(glide.at(400.0, at(start, 500)), 400.0);
        assert_eq!(Glide::new(0.0, start, true).at(400.0, start), 400.0);
    }

    #[test]
    fn an_opening_sheet_waits_for_its_first_frame() {
        let start = Instant::now();
        let drawer = Drawer::opening(start, false);
        assert_eq!(drawer.hidden(at(start, 300)), 1.0);
        assert!(drawer.moving(at(start, 300)));
        drawer.begin(at(start, 300));
        assert_eq!(drawer.hidden(at(start, 300)), 1.0);
        assert_eq!(drawer.hidden(at(start, 800)), 0.0);
    }

    #[test]
    fn reduced_motion_jumps() {
        let start = Instant::now();
        let mut drawer = Drawer::opening(start, true);
        assert_eq!(drawer.hidden(start), 0.0);
        drawer.close(start, true);
        assert_eq!(drawer.hidden(start), 1.0);
    }
}

//! A sheet that rises from the bottom edge, follows the finger that pulls it down and leaves when flung or pulled
//! far enough, as Vaul's drawer does on the web.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    canvas, div, point, px, App, Context, DispatchPhase, Entity, HitboxBehavior, IntoElement,
    LongPressEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, PlatformInput, Point, ScrollEvent, ScrollHandle, ScrollSource, Styled as _,
    TouchDragEvent, TouchEvent, TouchId, TouchPhase, Window,
};
use web_time::Instant;

use crate::theme::tokens::Bezier;
use crate::ui;

/// Vaul's drawer curve: it leaves fast and settles slowly, like iOS sheets.
const CURVE: Bezier = [0.32, 0.72, 0.0, 1.0];
/// Vaul's drawer duration for a whole trip, open or closed.
const DURATION: Duration = Duration::from_millis(500);
/// A release faster than this, in pixels per millisecond, is a fling: downward it closes the sheet (Vaul's velocity
/// threshold).
pub(super) const FLING: f32 = 0.4;
/// A release with more than this share of the sheet pulled below the edge closes it (Vaul's close threshold).
const PULLED_OUT: f32 = 0.25;
/// How long the content rests at its top before a finger moving down pulls the sheet (Vaul's scroll lock timeout).
const SCROLL_LOCK: Duration = Duration::from_millis(100);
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

/// What the finger on a sheet moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Moves {
    /// No finger is on the sheet: what still scrolls is inertia.
    #[default]
    Nothing,
    /// The finger landed and holds the sheet, but has not moved enough to tell a tap from a pan.
    Undecided,
    Sheet,
    Content,
}

/// What one step of a pan over a sheet does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pan {
    /// It is the content's.
    Scroll,
    /// It is the content's, and the sheet the finger held since it landed at this height is let go.
    LetGo(f32),
    /// It is the sheet's: the hold takes this step at this height.
    Pull(TouchPhase, f32),
}

/// The finger on a sheet, and whether its pan pulls the sheet or scrolls the sheet's content.
#[derive(Clone, Copy, Debug, Default)]
struct Finger {
    moves: Moves,
    /// Where it is, in window pixels.
    y: f32,
    /// Whether it landed on the content that scrolls.
    on_content: bool,
    /// When the content last scrolled, or kept a step from the sheet.
    scrolled: Option<Instant>,
}

impl Finger {
    fn land(&mut self, moves: Moves, y: f32, on_content: bool) {
        self.moves = moves;
        self.y = y;
        self.on_content = on_content;
    }

    /// Decides a step of the pan, `dy` pixels down, taken while the content is `at_top` or not. Once the sheet has
    /// the pan it keeps it until the finger leaves.
    fn pan(&mut self, phase: TouchPhase, dy: f32, at_top: bool, now: Instant) -> Pan {
        if self.moves == Moves::Nothing {
            if !at_top {
                self.scrolled = Some(now);
            }
            return Pan::Scroll;
        }
        let before = self.y;
        self.y += dy;
        let moves = self.moves;
        let ended = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        if ended {
            self.moves = Moves::Nothing;
        }
        if moves == Moves::Sheet {
            return Pan::Pull(if ended { phase } else { TouchPhase::Moved }, self.y);
        }
        let rested = self
            .scrolled
            .is_none_or(|scrolled| now.saturating_duration_since(scrolled) >= SCROLL_LOCK);
        let free = !self.on_content || (dy > 0.0 && at_top && rested);
        if free && !ended {
            self.moves = Moves::Sheet;
            return if moves == Moves::Undecided {
                Pan::Pull(TouchPhase::Moved, self.y)
            } else {
                Pan::Pull(TouchPhase::Started, before)
            };
        }
        if dy != 0.0 || !at_top {
            self.scrolled = Some(now);
        }
        if !ended {
            self.moves = Moves::Content;
        }
        if moves == Moves::Undecided {
            return Pan::LetGo(before);
        }
        Pan::Scroll
    }
}

/// What [`grip`] keeps of a sheet between frames: the finger on it and the scroll of its content.
#[derive(Clone, Debug)]
pub(crate) struct Grasp {
    finger: Rc<Cell<Finger>>,
    content: ScrollHandle,
}

impl Grasp {
    pub(crate) fn new() -> Self {
        Self {
            finger: Rc::default(),
            content: ScrollHandle::new(),
        }
    }

    /// The scroll of the sheet's content. A sheet whose content scrolls gives it to that content, so a finger on it
    /// pulls the sheet only from the content's top.
    pub(crate) fn content(&self) -> &ScrollHandle {
        &self.content
    }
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
    grasp: Grasp,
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
            grasp: Grasp::new(),
            departures: 0,
        }
    }

    pub(crate) fn grasp(&self) -> &Grasp {
        &self.grasp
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
        let moved = pull.last - pull.from;
        let velocity = velocity(moved, now.saturating_duration_since(pull.started));
        if moved > 0.0 && (velocity > FLING || hidden >= PULLED_OUT) {
            return Some(self.close(now, reduced));
        }
        self.pull = None;
        if hidden == 0.0 && !self.moving(now) {
            return None;
        }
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

/// The speed of a release in pixels per millisecond, as Vaul measures it: the whole distance over the whole hold, so
/// a quick flick counts and a long rest slows it.
pub(super) fn velocity(moved: f32, held: Duration) -> f32 {
    moved / (held.as_secs_f32() * 1000.0).max(1.0)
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

/// A layer that turns a finger or the pointer pulling on the sheet of `grasp` into `pull` calls on `entity`, with the
/// window height of the hold. Put it in the sheet before the controls, filling it.
///
/// It holds the sheet as soon as a finger lands but leaves the touch to the engine, so a tap still presses the control
/// under it; past the engine's slop the touch arrives as scrolling, which goes to the sheet or to its content.
pub(crate) fn grip<T: 'static>(
    grasp: &Grasp,
    entity: Entity<T>,
    pull: fn(&mut T, TouchPhase, f32, &mut Context<T>),
) -> impl IntoElement {
    let (shared, content) = (grasp.finger.clone(), grasp.content.clone());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            {
                let (entity, shared) = (entity.clone(), shared.clone());
                let (hitbox, content) = (hitbox.clone(), content.clone());
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.phase != TouchPhase::Started {
                        return;
                    }
                    let mut finger = shared.get();
                    let y = f32::from(event.position.y);
                    let held = hitbox.is_hovered(window) && !window.default_prevented();
                    let moves = if held {
                        Moves::Undecided
                    } else {
                        Moves::Nothing
                    };
                    finger.land(moves, y, content.bounds().contains(&event.position));
                    shared.set(finger);
                    if held {
                        entity.update(cx, |this, cx| pull(this, TouchPhase::Started, y, cx));
                    }
                });
            }
            {
                let (entity, shared) = (entity.clone(), shared.clone());
                let (hitbox, content) = (hitbox.clone(), content.clone());
                // The capture phase, to decide before the content scrolls.
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.source != ScrollSource::Touch {
                        return;
                    }
                    let delta = event.delta.pixel_delta(window.line_height());
                    let mut finger = shared.get();
                    // A finger that catches inertia pans from its first pixel, without the landing the engine reports
                    // for the others: its pan starts with no movement.
                    let caught = delta == Point::default();
                    if event.touch_phase == TouchPhase::Started
                        && (caught || finger.moves != Moves::Undecided)
                    {
                        let moves = if hitbox.should_handle_scroll(window) {
                            Moves::Content
                        } else {
                            Moves::Nothing
                        };
                        let on_content = content.bounds().contains(&event.position);
                        finger.land(moves, f32::from(event.position.y), on_content);
                    }
                    let at_top = content.offset().y >= Pixels::ZERO;
                    let now = ui::motion::now(cx);
                    let pan = finger.pan(event.touch_phase, f32::from(delta.y), at_top, now);
                    shared.set(finger);
                    match pan {
                        Pan::Scroll => {}
                        Pan::LetGo(y) => {
                            entity.update(cx, |this, cx| pull(this, TouchPhase::Cancelled, y, cx));
                        }
                        Pan::Pull(phase, y) => {
                            cx.stop_propagation();
                            entity.update(cx, |this, cx| pull(this, phase, y, cx));
                            if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                                stop_inertia(window, cx);
                                // The finger was the sheet's: the canvas under it must not take its travel or its
                                // throw as a pan once the sheet is gone.
                                #[cfg(target_family = "wasm")]
                                {
                                    super::fingers::take_pan();
                                    super::fingers::take_thrown();
                                }
                            }
                        }
                    }
                });
            }
            {
                let (entity, shared) = (entity.clone(), shared.clone());
                // A long press a control claims, for its tooltip, ends as neither a tap nor a pan.
                window.on_mouse_event(move |event: &LongPressEvent, phase, _, cx| {
                    let ended = matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled);
                    let mut finger = shared.get();
                    if phase == DispatchPhase::Capture && ended && finger.moves == Moves::Undecided
                    {
                        finger.moves = Moves::Nothing;
                        shared.set(finger);
                        entity.update(cx, |this, cx| {
                            pull(this, TouchPhase::Cancelled, finger.y, cx)
                        });
                    }
                });
            }
            follow_mouse(
                window,
                entity,
                move |position, window| {
                    hitbox.is_hovered(window) && !content.bounds().contains(&position)
                },
                move |this, phase, (_, y), cx| {
                    let mut finger = shared.get();
                    // A tap moves a few pixels too, and quick ones would read as a fling.
                    let tapped = finger.moves == Moves::Undecided;
                    finger.moves = Moves::Nothing;
                    shared.set(finger);
                    pull(this, phase, if tapped { finger.y } else { y }, cx)
                },
            );
        },
    )
    .absolute()
    .inset_0()
}

/// Stops the scrolling the engine keeps up after a finger leaves at speed: it is aimed at where the finger landed, so
/// once the sheet is gone it would move the screen behind it.
fn stop_inertia(window: &Window, cx: &mut App) {
    window.defer(cx, |window, cx| {
        // The engine's inertia only ends when another finger lands, so one lands outside the window and is cancelled.
        for phase in [TouchPhase::Started, TouchPhase::Cancelled] {
            window.dispatch_event(
                PlatformInput::Touch(TouchEvent {
                    id: TouchId(u64::MAX),
                    phase,
                    position: point(px(-1.0), px(-1.0)),
                    ..Default::default()
                }),
                cx,
            );
        }
    });
}

/// A layer that turns a finger or the pointer held on it into `hold` calls on `entity`, with the window position
/// of the hold. It takes the whole touch, taps included, so a control over it must occlude it to be tapped.
pub(crate) fn track<T: 'static>(
    entity: Entity<T>,
    hold: impl Fn(&mut T, TouchPhase, (f32, f32), &mut Context<T>) + Clone + 'static,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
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
            follow_mouse(
                window,
                entity,
                move |_, window| hitbox.is_hovered(window),
                hold,
            );
        },
    )
    .absolute()
    .inset_0()
}

fn at(position: Point<Pixels>) -> (f32, f32) {
    (f32::from(position.x), f32::from(position.y))
}

/// Registers, for one painted frame, the listeners that turn the mouse pressed where `starts` allows into `hold`
/// calls. The release also ends the hold of a finger that only tapped, which the engine reports as a click.
fn follow_mouse<T: 'static>(
    window: &mut Window,
    entity: Entity<T>,
    starts: impl Fn(Point<Pixels>, &Window) -> bool + 'static,
    hold: impl Fn(&mut T, TouchPhase, (f32, f32), &mut Context<T>) + Clone + 'static,
) {
    let (entity_down, hold_down) = (entity.clone(), hold.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && starts(event.position, window)
            && !window.last_input_was_touch()
        {
            entity_down.update(cx, |this, cx| {
                hold_down(this, TouchPhase::Started, at(event.position), cx)
            });
        }
    });
    let (entity_move, hold_move) = (entity.clone(), hold.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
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
        .child(div().w(px(36.0)).h(px(5.0)).rounded_full().bg(color.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};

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
    fn content_at_its_top_gives_a_downward_pan_to_the_sheet_until_the_finger_leaves() {
        let now = Instant::now();
        let mut finger = Finger::default();
        finger.land(Moves::Undecided, 500.0, true);
        let step = finger.pan(TouchPhase::Started, 9.0, true, now);
        assert_eq!(step, Pan::Pull(TouchPhase::Moved, 509.0));
        let step = finger.pan(TouchPhase::Moved, -60.0, false, now);
        assert_eq!(step, Pan::Pull(TouchPhase::Moved, 449.0));
        let step = finger.pan(TouchPhase::Ended, 0.0, true, now);
        assert_eq!(step, Pan::Pull(TouchPhase::Ended, 449.0));
        let inertia = finger.pan(TouchPhase::Moved, 30.0, true, now);
        assert_eq!(inertia, Pan::Scroll);
    }

    #[test]
    fn scrolled_content_scrolls_first_and_gives_the_pan_after_resting_at_its_top() {
        let start = Instant::now();
        let mut finger = Finger::default();
        finger.land(Moves::Undecided, 500.0, true);
        let step = finger.pan(TouchPhase::Started, 10.0, false, start);
        assert_eq!(step, Pan::LetGo(500.0));
        let step = finger.pan(TouchPhase::Moved, 10.0, false, at(start, 20));
        assert_eq!(step, Pan::Scroll);
        for ms in [40, 130, 220] {
            let step = finger.pan(TouchPhase::Moved, 10.0, true, at(start, ms));
            assert_eq!(step, Pan::Scroll, "{ms}");
        }
        let step = finger.pan(TouchPhase::Moved, 10.0, true, at(start, 320));
        assert_eq!(step, Pan::Pull(TouchPhase::Started, 550.0));
        let step = finger.pan(TouchPhase::Moved, 10.0, true, at(start, 330));
        assert_eq!(step, Pan::Pull(TouchPhase::Moved, 570.0));
    }

    #[test]
    fn an_upward_pan_scrolls_the_content_and_outside_it_moves_the_sheet() {
        let now = Instant::now();
        let mut finger = Finger::default();
        finger.land(Moves::Undecided, 500.0, true);
        let step = finger.pan(TouchPhase::Started, -9.0, true, now);
        assert_eq!(step, Pan::LetGo(500.0));
        finger.land(Moves::Undecided, 300.0, false);
        let step = finger.pan(TouchPhase::Started, -9.0, false, now);
        assert_eq!(step, Pan::Pull(TouchPhase::Moved, 291.0));
    }

    #[test]
    fn inertia_ending_at_the_top_keeps_the_sheet_for_a_moment() {
        let start = Instant::now();
        let mut finger = Finger::default();
        finger.pan(TouchPhase::Moved, 40.0, false, start);
        for (ms, takes) in [(50, false), (400, true)] {
            finger.land(Moves::Content, 500.0, true);
            finger.pan(TouchPhase::Started, 0.0, true, at(start, ms));
            let step = finger.pan(TouchPhase::Moved, 5.0, true, at(start, ms + 10));
            assert_eq!(step != Pan::Scroll, takes, "{ms}");
        }
    }

    /// A sheet 400 px tall at the top of the window: a header, then content twice as tall as the room it has. A
    /// button fills each.
    struct Sheet {
        drawer: Drawer,
        pressed: usize,
        closed: bool,
    }

    impl Sheet {
        fn pull(&mut self, phase: TouchPhase, y: f32, cx: &mut Context<Self>) {
            let now = ui::motion::now(cx);
            self.closed |= self.drawer.follow(phase, y, now, false).is_some();
            cx.notify();
        }

        fn button(&self, id: &'static str, h: f32, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id(id)
                .h(px(h))
                .w_full()
                .flex_none()
                .on_click(cx.listener(|this, _, _, _| this.pressed += 1))
        }
    }

    impl gpui::Render for Sheet {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (offset, _) = sample(&self.drawer, window, cx);
            div()
                .absolute()
                .top(px(offset))
                .w(px(300.0))
                .h(px(400.0))
                .flex()
                .flex_col()
                .child(self.drawer.measure())
                .child(grip(self.drawer.grasp(), cx.entity(), Self::pull))
                .child(self.button("header", 100.0, cx))
                .child(
                    div()
                        .id("content")
                        .h(px(300.0))
                        .overflow_y_scroll()
                        .track_scroll(self.drawer.grasp().content())
                        .flex()
                        .flex_col()
                        .child(self.button("tile", 600.0, cx)),
                )
        }
    }

    fn touch(cx: &mut gpui::VisualTestContext, phase: TouchPhase, y: f32) {
        cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: point(px(100.0), px(y)),
            ..Default::default()
        });
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }

    fn sheet(cx: &mut gpui::TestAppContext) -> (Entity<Sheet>, &mut gpui::VisualTestContext) {
        let (sheet, cx) = cx.add_window_view(|_, cx| Sheet {
            drawer: Drawer::opening(ui::motion::now(cx), true),
            pressed: 0,
            closed: false,
        });
        cx.run_until_parked();
        (sheet, cx)
    }

    /// A bar over content that moves.
    struct Scrolling {
        bar: usize,
        content: usize,
    }

    impl gpui::Render for Scrolling {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let press = |id: &'static str, h: f32| ui::plain_button(id).w_full().h(px(h));
            div()
                .w(px(300.0))
                .flex()
                .flex_col()
                .child(press("bar", 100.0).on_click(cx.listener(|this, _, _, _| this.bar += 1)))
                .child(div().id("content").h(px(300.0)).overflow_y_scroll().child(
                    press("row", 20_000.0).on_click(cx.listener(|this, _, _, _| this.content += 1)),
                ))
        }
    }

    #[gpui::test]
    fn a_tap_beside_content_thrown_by_a_finger_presses_and_one_on_it_stops_it(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(|_, _| Scrolling { bar: 0, content: 0 });
        cx.run_until_parked();
        // The engine times a throw by the machine's clock.
        let touch = |cx: &mut gpui::VisualTestContext, phase, y| {
            std::thread::sleep(std::time::Duration::from_millis(8));
            cx.simulate_event(TouchEvent {
                id: TouchId(1),
                phase,
                position: point(px(100.0), px(y)),
                ..Default::default()
            });
        };
        for (y, bar) in [(200.0, 0), (50.0, 1)] {
            touch(cx, TouchPhase::Started, 380.0);
            for y in [360.0, 330.0, 300.0, 270.0] {
                touch(cx, TouchPhase::Moved, y);
            }
            touch(cx, TouchPhase::Ended, 270.0);
            touch(cx, TouchPhase::Started, y);
            touch(cx, TouchPhase::Ended, y);
            view.read_with(cx, |view, _| assert_eq!((view.bar, view.content), (bar, 0)));
        }
    }

    #[gpui::test]
    fn a_tap_presses_what_is_under_it_and_a_pan_from_there_pulls_the_sheet(
        cx: &mut gpui::TestAppContext,
    ) {
        let (sheet, cx) = sheet(cx);
        for (i, y) in [50.0, 200.0].into_iter().enumerate() {
            touch(cx, TouchPhase::Started, y);
            touch(cx, TouchPhase::Ended, y);
            sheet.read_with(cx, |sheet, _| {
                assert_eq!(sheet.pressed, i + 1);
                assert!(sheet.drawer.pull.is_none() && !sheet.closed);
            });

            touch(cx, TouchPhase::Started, y);
            touch(cx, TouchPhase::Moved, y + 20.0);
            touch(cx, TouchPhase::Moved, y + 40.0);
            sheet.read_with(cx, |sheet, cx| {
                let hidden = sheet.drawer.hidden(ui::motion::now(cx));
                assert!((hidden - 0.1).abs() < 1e-4, "{hidden}");
            });
            touch(cx, TouchPhase::Ended, y + 40.0);
            cx.executor().advance_clock(DURATION);
            sheet.read_with(cx, |sheet, cx| {
                assert_eq!(sheet.pressed, i + 1);
                assert!(sheet.drawer.hidden(ui::motion::now(cx)).abs() < 1e-6);
                assert!(!sheet.closed);
            });
        }
        for (phase, y) in [(TouchPhase::Started, 200.0), (TouchPhase::Ended, 207.0)] {
            cx.simulate_event(TouchEvent {
                phase,
                position: point(px(100.0), px(y)),
                ..Default::default()
            });
        }
        sheet.read_with(cx, |sheet, _| assert!(sheet.pressed == 3 && !sheet.closed));

        touch(cx, TouchPhase::Started, 200.0);
        touch(cx, TouchPhase::Moved, 320.0);
        touch(cx, TouchPhase::Ended, 320.0);
        sheet.read_with(cx, |sheet, _| assert!(sheet.closed));
    }

    #[gpui::test]
    fn scrolled_content_scrolls_back_before_the_sheet_moves(cx: &mut gpui::TestAppContext) {
        let (sheet, cx) = sheet(cx);
        touch(cx, TouchPhase::Started, 300.0);
        touch(cx, TouchPhase::Moved, 260.0);
        sheet.read_with(cx, |sheet, _| {
            assert_eq!(sheet.drawer.grasp().content().offset().y, px(-40.0));
            assert!(sheet.drawer.pull.is_none());
        });
        touch(cx, TouchPhase::Moved, 300.0);
        sheet.read_with(cx, |sheet, _| {
            assert_eq!(sheet.drawer.grasp().content().offset().y, px(0.0));
            assert!(sheet.drawer.pull.is_none());
        });
        touch(cx, TouchPhase::Moved, 320.0);
        touch(cx, TouchPhase::Moved, 340.0);
        sheet.read_with(cx, |sheet, cx| {
            let hidden = sheet.drawer.hidden(ui::motion::now(cx));
            assert!((hidden - 0.1).abs() < 1e-4, "{hidden}");
            assert_eq!(sheet.drawer.grasp().content().offset().y, px(0.0));
        });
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

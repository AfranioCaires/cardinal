//! Cardinal's own arrivals, departures and glides, timed by the [`Motion`] tokens and sampled from the clock while
//! rendering. Under reduced motion the tokens turn them into short crossfades that travel nowhere, or into jumps.
use std::time::Duration;

use gpui::{App, BoxShadow, ElementId, Window};
use web_time::Instant;

use crate::theme::tokens::{Bezier, Motion};

/// The motion tokens under the current reduced-motion reading.
pub fn tokens(cx: &App) -> Motion {
    Motion::new(cx.reduce_motion())
}

/// The clock motion is sampled against: the executor's, which tests advance by hand.
pub fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

/// `curve` at `progress`, both from 0 to 1, landing exactly on both ends.
pub fn ease(curve: Bezier, progress: f32) -> f32 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let [x1, y1, x2, y2] = curve;
    gpui_base::animation::cubic_bezier(x1, y1, x2, y2)(progress)
}

/// How far `elapsed` is through `duration`, from 0 to 1; a zero duration is already over.
fn progress(elapsed: Duration, duration: Duration) -> f32 {
    if duration.is_zero() {
        return 1.0;
    }
    (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.0)
}

/// A surface that arrives through one edge and leaves through the same edge. Closing it part-way through its arrival
/// starts the departure from where it got to.
#[derive(Clone, Copy, Debug)]
pub struct Presence {
    shown: Instant,
    /// When the departure started, and how much of the surface showed then.
    closing: Option<(Instant, f32)>,
}

/// One frame of a [`Presence`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// How much of the surface shows, from 0 (gone) to 1 (at rest): its opacity.
    pub shown: f32,
    /// How far, in pixels, the surface sits from its resting place toward the edge it comes through.
    pub offset: f32,
    /// Whether the surface is still moving and needs another frame.
    pub moving: bool,
}

impl Frame {
    /// Asks for the next frame while the surface is moving.
    pub fn request(&self, window: &Window) {
        if self.moving {
            window.request_animation_frame();
        }
    }
}

impl Presence {
    /// A surface that starts arriving at `now`.
    pub fn new(now: Instant) -> Self {
        Self {
            shown: now,
            closing: None,
        }
    }

    /// Whether the surface is leaving.
    pub fn closing(&self) -> bool {
        self.closing.is_some()
    }

    /// Starts the departure at `now`, from however far an arrival over `enter` got. Closing again changes nothing.
    pub fn close(&mut self, now: Instant, enter: Duration, motion: &Motion) {
        if self.closing.is_none() {
            let shown = self.sample(now, enter, motion).shown;
            self.closing = Some((now, shown));
        }
    }

    /// The frame at `now` of an arrival over `enter` on the enter curve, or of a departure over `motion.fast` on the
    /// exit curve.
    pub fn sample(&self, now: Instant, enter: Duration, motion: &Motion) -> Frame {
        let (shown, moving) = match self.closing {
            None => {
                let t = progress(now.saturating_duration_since(self.shown), enter);
                (ease(motion.easing_enter, t), t < 1.0)
            }
            Some((at, from)) => {
                let t = progress(now.saturating_duration_since(at), motion.fast);
                (from * (1.0 - ease(motion.easing_exit, t)), t < 1.0)
            }
        };
        Frame {
            shown,
            offset: motion.travel * (1.0 - shown),
            moving,
        }
    }
}

/// The frame of an arrival over `enter` that started when `key` first rendered. It plays again only after `key` has
/// gone unrendered for a frame.
pub fn arrival(
    key: impl Into<ElementId>,
    enter: Duration,
    motion: &Motion,
    window: &mut Window,
    cx: &mut App,
) -> Frame {
    let started = window.use_keyed_state(key, cx, |_, cx| now(cx));
    let frame = Presence::new(*started.read(cx)).sample(now(cx), enter, motion);
    frame.request(window);
    frame
}

/// The ease-out cubic a floating preview arrives on, and whatever only fades. The surfaces' enter curve is nearly done a sixth of the way in,
/// which filmed at 30 ms a frame as one faint frame and then the whole preview: no visible arrival.
pub const SOFT_ENTER: Bezier = [0.215, 0.61, 0.355, 1.0];

/// The frame at `now` of a floating preview's arrival or departure: an overlay's arrival on an ease-out cubic, a
/// quick departure, and half a surface's travel, so the preview settles away from its anchor without flying in.
pub fn popover_frame(presence: &Presence, now: Instant, motion: &Motion) -> Frame {
    let motion = Motion {
        easing_enter: SOFT_ENTER,
        ..*motion
    };
    let mut frame = presence.sample(now, motion.normal, &motion);
    frame.offset *= 0.5;
    frame
}

/// The frame of a floating preview whose arrival started when `key` first rendered; see [`arrival`].
pub fn popover_arrival(key: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Frame {
    let motion = tokens(cx);
    let started = window.use_keyed_state(key, cx, |_, cx| now(cx));
    let frame = popover_frame(&Presence::new(*started.read(cx)), now(cx), &motion);
    frame.request(window);
    frame
}

/// `surface`, a floating preview that opens below its anchor, drawn at `frame`: faded by how much of it shows,
/// lifted toward its anchor by the frame's offset, and wearing `shadows` only once it is nearly opaque.
pub fn popover<E: gpui::Styled>(surface: E, frame: Frame, shadows: Vec<BoxShadow>) -> E {
    surface
        .relative()
        .top(gpui::px(-frame.offset))
        .opacity(frame.shown)
        .shadow(fade_shadows(shadows, frame.shown))
}

/// `shadows` with their ink scaled down as their surface fades. GPUI paints a shadow under its surface and has no
/// group compositing, so a translucent card would show its own shadow through it as a dark slab; ramping the ink by
/// the cube keeps it out of sight until the card is nearly opaque.
pub fn fade_shadows(mut shadows: Vec<BoxShadow>, shown: f32) -> Vec<BoxShadow> {
    let ink = shown.clamp(0.0, 1.0).powi(3);
    for shadow in &mut shadows {
        shadow.color.a *= ink;
    }
    shadows
}

/// A value gliding toward a target. A new target set mid-glide starts from where the value is, so an interrupted
/// glide turns around instead of jumping back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f32,
    to: f32,
    started: Instant,
    duration: Duration,
}

impl Glide {
    /// A value resting at `value`.
    pub fn new(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// The value at `now` on `curve`, and whether it is still moving.
    pub fn sample(&self, now: Instant, curve: Bezier) -> (f32, bool) {
        let t = progress(now.saturating_duration_since(self.started), self.duration);
        if t >= 1.0 {
            return (self.to, false);
        }
        (self.from + (self.to - self.from) * ease(curve, t), true)
    }

    /// Sends the value toward `to` over `duration` from where it is at `now`; the same target again changes nothing.
    pub fn retarget(&mut self, to: f32, now: Instant, duration: Duration, curve: Bezier) {
        if to == self.to {
            return;
        }
        let (from, _) = self.sample(now, curve);
        *self = Self {
            from,
            to,
            started: now,
            duration,
        };
    }
}

/// The value of the [`Glide`] kept under `key` as it heads for `to` over `duration`. It starts at `rest` the first
/// time `key` renders, and again after `key` has gone unrendered for a frame.
pub fn glide(
    key: impl Into<ElementId>,
    rest: f32,
    to: f32,
    duration: Duration,
    curve: Bezier,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let at = now(cx);
    let state = window.use_keyed_state(key, cx, |_, _| Glide::new(rest, at));
    let (value, moving) = state.update(cx, |glide, _| {
        glide.retarget(to, at, duration, curve);
        glide.sample(at, curve)
    });
    if moving {
        window.request_animation_frame();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_surface_rises_into_place_and_sinks_back_out_through_the_same_edge() {
        let motion = Motion::new(false);
        let start = Instant::now();
        let mut toast = Presence::new(start);
        let first = toast.sample(start, motion.normal, &motion);
        assert_eq!((first.shown, first.offset, first.moving), (0.0, 8.0, true));
        let rest = toast.sample(start + motion.normal, motion.normal, &motion);
        assert_eq!((rest.shown, rest.offset, rest.moving), (1.0, 0.0, false));

        let leaving = start + ms(1000);
        toast.close(leaving, motion.normal, &motion);
        assert!(toast.closing());
        let midway = toast.sample(leaving + ms(60), motion.normal, &motion);
        assert!(0.0 < midway.shown && midway.shown < 1.0 && midway.offset > 0.0);
        let gone = toast.sample(leaving + motion.fast, motion.normal, &motion);
        assert_eq!((gone.shown, gone.offset, gone.moving), (0.0, 8.0, false));
    }

    #[test]
    fn a_preview_fades_in_over_an_overlay_and_out_quicker_lifting_half_a_surface() {
        let motion = Motion::new(false);
        let start = Instant::now();
        let mut preview = Presence::new(start);
        let first = popover_frame(&preview, start, &motion);
        assert_eq!((first.shown, first.offset), (0.0, 4.0));
        let midway = popover_frame(&preview, start + ms(60), &motion);
        assert!(0.0 < midway.shown && midway.shown < 1.0 && midway.moving);
        assert!(!popover_frame(&preview, start + motion.normal, &motion).moving);

        let leaving = start + ms(1000);
        preview.close(leaving, motion.normal, &motion);
        let fading = popover_frame(&preview, leaving + ms(60), &motion);
        assert!(0.0 < fading.shown && fading.shown < 1.0 && fading.moving);
        let gone = popover_frame(&preview, leaving + motion.fast, &motion);
        assert_eq!((gone.shown, gone.moving), (0.0, false));
    }

    #[test]
    fn closing_during_the_arrival_leaves_from_where_it_got_to() {
        let motion = Motion::new(false);
        let start = Instant::now();
        let mut toast = Presence::new(start);
        let at = start + ms(40);
        let reached = toast.sample(at, motion.normal, &motion).shown;
        toast.close(at, motion.normal, &motion);
        let after = toast.sample(at, motion.normal, &motion).shown;
        assert!((after - reached).abs() < 1e-6, "{reached} then {after}");
        toast.close(at + ms(50), motion.normal, &motion);
        assert!(toast.sample(at + ms(50), motion.normal, &motion).shown < reached);
    }

    #[test]
    fn under_reduced_motion_a_surface_only_crossfades() {
        let motion = Motion::new(true);
        let start = Instant::now();
        let toast = Presence::new(start);
        let midway = toast.sample(start + ms(50), motion.normal, &motion);
        assert!(0.0 < midway.shown && midway.shown < 1.0 && midway.moving);
        assert_eq!(midway.offset, 0.0);
        assert!(!toast.sample(start + ms(150), motion.normal, &motion).moving);
    }

    #[test]
    fn a_glide_sent_elsewhere_midway_turns_from_where_it_is() {
        let curve = Motion::new(false).easing_enter;
        let start = Instant::now();
        let mut glide = Glide::new(0.0, start);
        glide.retarget(100.0, start, ms(250), curve);
        let midway = start + ms(100);
        let (reached, moving) = glide.sample(midway, curve);
        assert!(0.0 < reached && reached < 100.0 && moving);
        glide.retarget(-50.0, midway, ms(250), curve);
        assert!((glide.sample(midway, curve).0 - reached).abs() < 1e-4);
        assert_eq!(glide.sample(midway + ms(250), curve), (-50.0, false));
        glide.retarget(-50.0, midway + ms(300), ms(250), curve);
        assert_eq!(glide.sample(midway + ms(300), curve), (-50.0, false));
    }

    #[test]
    fn a_zero_duration_jumps() {
        let curve = Motion::new(true).easing_enter;
        let start = Instant::now();
        let mut glide = Glide::new(0.0, start);
        glide.retarget(40.0, start, Duration::ZERO, curve);
        assert_eq!(glide.sample(start, curve), (40.0, false));
    }

    #[test]
    fn a_fading_shadow_stays_hidden_until_its_surface_is_nearly_opaque() {
        let shadow = BoxShadow {
            color: gpui::hsla(0.0, 0.0, 0.0, 0.5),
            offset: gpui::point(gpui::px(0.0), gpui::px(2.0)),
            blur_radius: gpui::px(4.0),
            spread_radius: gpui::px(0.0),
            inset: false,
        };
        let half = fade_shadows(vec![shadow.clone()], 0.5);
        assert!((half[0].color.a - 0.0625).abs() < 1e-6);
        assert_eq!(fade_shadows(vec![shadow], 1.0)[0].color.a, 0.5);
    }
}

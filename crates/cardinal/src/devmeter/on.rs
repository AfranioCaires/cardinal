use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use cardinal_perf::process::Sampler;
use gpui::{
    div, prelude::*, px, AnyElement, App, Bounds, Entity, Global, Pixels, SharedString, Size,
    Window,
};

use crate::canvas::minimap;
use crate::theme::tokens::{inset, space};
use crate::theme::{Tokens, MONO_FONT, STATUS_H};
use crate::ui::{self, TextRole};
use crate::workspace::Workspace;

/// How far back the figures look.
const WINDOW: Duration = Duration::from_secs(1);

/// The longest pause between two frames that still counts as one stretch of motion. GPUI draws only when something
/// changes, so a pause longer than this is the window resting, not a slow frame, and is left out of the rate.
const IDLE_GAP: Duration = Duration::from_millis(100);

/// How often the corner is refreshed while it changes. Figures redrawn on every frame would flicker past unread.
const TICK: Duration = Duration::from_millis(250);

/// Every how many ticks the process's memory is read.
const MEMORY_TICKS: u32 = 4;

/// The frames of the last [`WINDOW`]: when each began and how long its layout and paint took.
#[derive(Default)]
struct Frames {
    times: VecDeque<(Instant, f64)>,
}

impl Frames {
    fn record(&mut self, at: Instant, cost_ms: f64) {
        self.times.push_back((at, cost_ms));
        self.forget_before(at);
    }

    fn forget_before(&mut self, now: Instant) {
        while self
            .times
            .front()
            .is_some_and(|(then, _)| now.saturating_duration_since(*then) > WINDOW)
        {
            self.times.pop_front();
        }
    }

    /// The frames of the last [`WINDOW`]: how many per second came while something moved, or `None` when they came
    /// one at a time; their mean cost; and their worst cost. `None` when none was drawn.
    ///
    /// The rate is measured over the time the frames covered, from one to the next while they came within
    /// [`IDLE_GAP`] of each other, not over the whole second: a 180 ms fade drawn at 180 Hz is 180 frames per second,
    /// not the 32 frames it took.
    fn figures(&self, now: Instant) -> Option<(Option<f64>, f64, f64)> {
        let recent: Vec<&(Instant, f64)> = self
            .times
            .iter()
            .filter(|(then, _)| now.saturating_duration_since(*then) <= WINDOW)
            .collect();
        if recent.is_empty() {
            return None;
        }
        let (sum, worst) = recent.iter().fold((0.0, 0.0_f64), |(sum, worst), (_, ms)| {
            (sum + ms, worst.max(*ms))
        });
        let (steps, span) = recent
            .windows(2)
            .filter_map(|pair| match pair {
                [(from, _), (to, _)] => Some(to.saturating_duration_since(*from)),
                _ => None,
            })
            .filter(|gap| *gap <= IDLE_GAP)
            .fold((0_u32, Duration::ZERO), |(steps, span), gap| {
                (steps + 1, span + gap)
            });
        let rate = (steps > 0 && !span.is_zero()).then(|| f64::from(steps) / span.as_secs_f64());
        Some((rate, sum / recent.len() as f64, worst))
    }
}

/// What the corner shows: frames per second, mean and worst frame cost, memory.
#[derive(Clone, PartialEq, Default)]
struct Shown {
    rate: String,
    mean: String,
    worst: String,
    memory_mb: Option<u64>,
}

impl Shown {
    fn of(frames: &Frames, memory_mb: Option<u64>, now: Instant) -> Self {
        let (rate, mean, worst) = match frames.figures(now) {
            Some((rate, mean, worst)) => (
                rate.map_or_else(|| "-".into(), |rate| format!("{rate:.0}")),
                format!("{mean:.1}"),
                format!("{worst:.1}"),
            ),
            None => ("-".into(), "-".into(), "-".into()),
        };
        Self {
            rate,
            mean,
            worst,
            memory_mb,
        }
    }
}

struct State {
    frames: Frames,
    visible: bool,
    memory_mb: Option<u64>,
    shown: Shown,
    /// When the workspace began building the frame being drawn, until the frame's last paint reaches the meter.
    began: Option<Instant>,
    /// When the workspace's render began, noted by [`began`] before the meter knows whether to count it.
    render_began: Option<Instant>,
    /// Whether the next frame is the meter's own refresh, which is not counted.
    refreshing: bool,
}

#[derive(Clone)]
struct Handle(Rc<RefCell<State>>);

impl Global for Handle {}

/// Starts the meter for `workspace`, hidden until [`overlay`] is asked to show it; while shown it refreshes the corner a few times a second while its figures change and
/// reading the process's memory once a second. An idle window with unchanged figures draws nothing.
pub fn attach(workspace: &Entity<Workspace>, _window: &mut Window, cx: &mut App) {
    let handle = Handle(Rc::new(RefCell::new(State {
        frames: Frames::default(),
        visible: false,
        memory_mb: None,
        shown: Shown::default(),
        began: None,
        render_began: None,
        refreshing: false,
    })));
    cx.set_global(handle.clone());
    let watched = workspace.downgrade();
    cx.spawn(async move |cx| {
        let mut sampler = Sampler::new();
        let mut tick = 0_u32;
        loop {
            cx.background_executor().timer(TICK).await;
            let now = Instant::now();
            let memory = tick
                .is_multiple_of(MEMORY_TICKS)
                .then(|| sampler.sample(now).map(|(bytes, _)| bytes / (1024 * 1024)));
            tick = tick.wrapping_add(1);
            let changed = {
                let mut state = handle.0.borrow_mut();
                if let Some(memory_mb) = memory {
                    state.memory_mb = memory_mb;
                }
                state.frames.forget_before(now);
                let shown = Shown::of(&state.frames, state.memory_mb, now);
                let changed = state.visible && shown != state.shown;
                if changed {
                    state.shown = shown;
                    state.refreshing = true;
                }
                changed
            };
            if changed {
                cx.update(|cx| {
                    if let Some(workspace) = watched.upgrade() {
                        workspace.update(cx, |_, cx| cx.notify());
                    }
                });
            }
        }
    })
    .detach();
}

/// Notes that the workspace began building a frame, so the meter times all of it: building its elements, laying
/// them out and painting them.
pub fn began(cx: &App) {
    if let Some(handle) = cx.try_global::<Handle>() {
        let mut state = handle.0.borrow_mut();
        if state.visible {
            state.render_began = Some(Instant::now());
        }
    }
}

/// Counts this render as a frame and, when `visible`, draws the meter at the bottom right of the canvas, left of the
/// minimap. Where there is no canvas it sits at the window's corner, above the status bar when `status_shown`.
pub fn overlay(
    visible: bool,
    tokens: &Tokens,
    status_shown: bool,
    canvas: Bounds<Pixels>,
    window_size: Size<Pixels>,
    cx: &App,
) -> Option<AnyElement> {
    let handle = cx.try_global::<Handle>()?;
    let mut state = handle.0.borrow_mut();
    let own_refresh = std::mem::take(&mut state.refreshing);
    if state.visible != visible {
        state.visible = visible;
        state.shown = Shown::default();
    }
    if !visible {
        return None;
    }
    let began = state.render_began.take().unwrap_or_else(Instant::now);
    state.began = (!own_refresh).then_some(began);
    let Shown {
        rate,
        mean,
        worst,
        memory_mb,
    } = state.shown.clone();
    drop(state);
    // Painted after every other element, the popovers and menus drawn above the window included, so the cost covers
    // the whole frame.
    let painted = {
        let handle = handle.clone();
        gpui::deferred(
            gpui::canvas(
                |_, _, _| {},
                move |_, _, _, _| {
                    let mut state = handle.0.borrow_mut();
                    if let Some(began) = state.began.take() {
                        let cost_ms = began.elapsed().as_secs_f64() * 1000.0;
                        state.frames.record(began, cost_ms);
                    }
                },
            )
            .size(px(1.0)),
        )
        .with_priority(usize::MAX)
    };
    let cell = |value: String, unit: String| {
        div()
            .flex()
            .items_baseline()
            .gap(px(space::TIGHT))
            .child(
                div()
                    .font_family(MONO_FONT)
                    .text_color(tokens.text)
                    .child(SharedString::from(value)),
            )
            .child(
                div()
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(unit)),
            )
    };
    let (right, bottom) = if status_shown && canvas.size.width > px(0.0) {
        (
            f32::from(window_size.width - canvas.right()) + minimap::MARGIN * 2.0 + minimap::W,
            f32::from(window_size.height - canvas.bottom()) + minimap::MARGIN,
        )
    } else {
        (
            inset::OVERLAY,
            inset::OVERLAY + if status_shown { STATUS_H } else { 0.0 },
        )
    };
    let worst_label = cardinal_i18n::tr!("devmeter.worst");
    Some(
        div()
            .absolute()
            .right(px(right))
            .bottom(px(bottom))
            .flex()
            .items_baseline()
            .gap(px(space::RELATED))
            .px(px(inset::CONTROL))
            .py(px(inset::ICON))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .text_size(ui::text_size(TextRole::Label))
            .child(cell(rate, "fps".into()))
            .child(cell(mean, "ms".into()))
            .child(cell(worst, format!("ms {worst_label}")))
            .children(memory_mb.map(|megabytes| cell(megabytes.to_string(), "MB".into())))
            .child(painted)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames_at(frames_ms: &[(u64, f64)]) -> (Frames, Instant) {
        let start = Instant::now();
        let mut frames = Frames::default();
        for (offset, cost) in frames_ms {
            frames.record(start + Duration::from_millis(*offset), *cost);
        }
        let end = start + Duration::from_millis(frames_ms.last().map_or(0, |(offset, _)| *offset));
        (frames, end)
    }

    #[test]
    fn the_rate_is_the_frames_per_second_of_a_steady_stream() {
        let offsets: Vec<(u64, f64)> = (0..120).map(|i| (i * 1000 / 120, 2.0)).collect();
        let (frames, now) = frames_at(&offsets);
        let (rate, mean, _) = frames.figures(now).unwrap();
        let rate = rate.unwrap();
        assert!((rate - 120.0).abs() < 2.0, "{rate}");
        assert!((mean - 2.0).abs() < 0.01, "{mean}");
    }

    #[test]
    fn a_short_motion_reports_the_rate_it_was_drawn_at() {
        // A 180 ms fade at 180 Hz: 33 frames, 5.5 ms apart, then rest.
        let offsets: Vec<(u64, f64)> = (0..33).map(|i| (i * 55 / 10, 1.0)).collect();
        let (frames, now) = frames_at(&offsets);
        let (rate, _, _) = frames.figures(now + Duration::from_millis(500)).unwrap();
        let rate = rate.unwrap();
        assert!(rate > 170.0 && rate < 190.0, "{rate}");
    }

    #[test]
    fn pauses_between_motions_are_not_counted_as_slow_frames() {
        let mut offsets: Vec<(u64, f64)> = (0..10).map(|i| (i * 10, 1.0)).collect();
        offsets.extend((0..10).map(|i| (600 + i * 10, 1.0)));
        let (frames, now) = frames_at(&offsets);
        let rate = frames.figures(now).unwrap().0.unwrap();
        assert!((rate - 100.0).abs() < 1.0, "{rate}");
    }

    #[test]
    fn a_lone_frame_has_no_rate() {
        let (frames, now) = frames_at(&[(0, 3.0)]);
        let (rate, mean, _) = frames.figures(now).unwrap();
        assert!(rate.is_none());
        assert!((mean - 3.0).abs() < 0.01, "{mean}");
        assert_eq!(Shown::of(&frames, None, now).rate, "-");
    }

    #[test]
    fn the_worst_cost_of_the_last_second_is_reported() {
        let (frames, now) = frames_at(&[(0, 2.0), (16, 9.5), (32, 3.0)]);
        let (_, _, worst) = frames.figures(now).unwrap();
        assert!((worst - 9.5).abs() < 0.01, "{worst}");
    }

    #[test]
    fn frames_older_than_a_second_drop_out() {
        let (frames, now) = frames_at(&[(0, 40.0), (1500, 2.0)]);
        let (_, mean, worst) = frames.figures(now).unwrap();
        assert!((mean - 2.0).abs() < 0.01, "{mean}");
        assert!((worst - 2.0).abs() < 0.01, "{worst}");
    }

    #[test]
    fn no_figures_once_frames_stop() {
        let (frames, now) = frames_at(&[(0, 2.0), (16, 2.0)]);
        assert!(frames.figures(now + Duration::from_secs(2)).is_none());
        let shown = Shown::of(&frames, Some(70), now + Duration::from_secs(2));
        assert_eq!(shown.rate, "-");
    }
}

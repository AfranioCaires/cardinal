use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use cardinal_perf::process::Sampler;
use gpui::{
    actions, div, prelude::*, px, AnyElement, App, Bounds, Context, Entity, Global,
    InteractiveElement, KeyBinding, Pixels, SharedString, Size, Window,
};

use crate::canvas::minimap;
use crate::theme::tokens::{SPACE_4, SPACE_8};
use crate::theme::{Tokens, MONO_FONT, STATUS_H};
use crate::ui::{self, TextRole};
use crate::workspace::Workspace;

actions!(cardinal, [ToggleFpsMeter]);

/// Frames this far apart belong to separate bursts of activity, so the pause between them is not a frame time.
const PAUSE: Duration = Duration::from_millis(500);

/// How long the figures stay current after the last frame, and how often the memory is read.
const WINDOW: Duration = Duration::from_secs(1);

/// How many recent frames the average covers.
const AVERAGED_FRAMES: usize = 30;

/// Frame times of the recent bursts of activity.
#[derive(Default)]
struct Frames {
    times: VecDeque<(Instant, f64)>,
    last_at: Option<Instant>,
}

impl Frames {
    fn record(&mut self, at: Instant) {
        let Some(previous) = self.last_at.replace(at) else {
            return;
        };
        let gap = at.saturating_duration_since(previous);
        if gap > PAUSE {
            return;
        }
        self.times.push_back((at, gap.as_secs_f64() * 1000.0));
        while self
            .times
            .front()
            .is_some_and(|(then, _)| at.saturating_duration_since(*then) > WINDOW)
        {
            self.times.pop_front();
        }
    }

    fn live(&self, now: Instant) -> bool {
        self.last_at
            .is_some_and(|at| now.saturating_duration_since(at) <= WINDOW)
    }

    /// Frames per second over the last [`AVERAGED_FRAMES`] frames, the last frame time and the worst one of the last
    /// second, or `None` when no frame has come lately.
    fn figures(&self, now: Instant) -> Option<(f64, f64, f64)> {
        if !self.live(now) {
            return None;
        }
        let last = self.times.back()?.1;
        let (sum, count) = self
            .times
            .iter()
            .rev()
            .take(AVERAGED_FRAMES)
            .fold((0.0, 0.0), |(sum, count), (_, ms)| (sum + ms, count + 1.0));
        let worst = self
            .times
            .iter()
            .fold(0.0_f64, |worst, (_, ms)| worst.max(*ms));
        Some((1000.0 / (sum / count).max(0.001), last, worst))
    }
}

struct State {
    frames: Frames,
    visible: bool,
    memory_mb: Option<u64>,
    /// Whether the corner last showed live figures. A pause in the frames repaints it once; a new memory reading
    /// waits for the next frame, so an idle window draws nothing.
    drawn_live: Option<bool>,
}

#[derive(Clone)]
struct Handle(Rc<RefCell<State>>);

impl Global for Handle {}

/// Starts the meter for `workspace`: shown, and reading the process's memory once a second.
pub fn attach(workspace: &Entity<Workspace>, _window: &mut Window, cx: &mut App) {
    let handle = Handle(Rc::new(RefCell::new(State {
        frames: Frames::default(),
        visible: true,
        memory_mb: None,
        drawn_live: None,
    })));
    cx.set_global(handle.clone());
    let watched = workspace.downgrade();
    cx.spawn(async move |cx| {
        let mut sampler = Sampler::new();
        loop {
            cx.background_executor().timer(WINDOW).await;
            let now = Instant::now();
            let memory_mb = sampler.sample(now).map(|(bytes, _)| bytes / (1024 * 1024));
            let stale = {
                let mut state = handle.0.borrow_mut();
                state.memory_mb = memory_mb;
                state.visible && state.drawn_live != Some(state.frames.live(now))
            };
            if stale {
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

/// Binds Ctrl+Shift+F12, which shows or hides the meter for the rest of the session.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "ctrl-shift-f12",
        ToggleFpsMeter,
        Some("Workspace"),
    )]);
}

/// Attaches the shortcut's handler to the workspace root, `element`.
pub fn wire<E: InteractiveElement>(element: E, cx: &mut Context<Workspace>) -> E {
    element.on_action(cx.listener(|_, _: &ToggleFpsMeter, _, cx| {
        if let Some(handle) = cx.try_global::<Handle>() {
            let mut state = handle.0.borrow_mut();
            state.visible = !state.visible;
            state.drawn_live = None;
        }
        cx.notify();
    }))
}

/// Counts this render as a frame and draws the meter at the bottom right of the canvas, left of the minimap. Where
/// there is no canvas it sits at the window's corner, above the status bar when `status_shown`.
pub fn overlay(
    tokens: &Tokens,
    status_shown: bool,
    canvas: Bounds<Pixels>,
    window_size: Size<Pixels>,
    cx: &App,
) -> Option<AnyElement> {
    let handle = cx.try_global::<Handle>()?;
    let now = Instant::now();
    let mut state = handle.0.borrow_mut();
    state.frames.record(now);
    if !state.visible {
        return None;
    }
    state.drawn_live = Some(state.frames.live(now));
    let (rate, last, worst) = match state.frames.figures(now) {
        Some((rate, last, worst)) => (
            format!("{rate:.0}"),
            format!("{last:.1}"),
            format!("{worst:.1}"),
        ),
        None => ("-".into(), "-".into(), "-".into()),
    };
    let cell = |value: String, unit: String| {
        div()
            .flex()
            .items_baseline()
            .gap(px(SPACE_4))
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
        (SPACE_8, SPACE_8 + if status_shown { STATUS_H } else { 0.0 })
    };
    let worst_label = cardinal_i18n::tr!("devmeter.worst");
    Some(
        div()
            .absolute()
            .right(px(right))
            .bottom(px(bottom))
            .flex()
            .items_baseline()
            .gap(px(SPACE_8))
            .px(px(SPACE_8))
            .py(px(SPACE_4))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .text_size(ui::text_size(TextRole::Label))
            .child(cell(rate, "fps".into()))
            .child(cell(last, "ms".into()))
            .child(cell(worst, format!("ms {worst_label}")))
            .children(
                state
                    .memory_mb
                    .map(|megabytes| cell(megabytes.to_string(), "MB".into())),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames_at(offsets_ms: &[u64]) -> (Frames, Instant) {
        let start = Instant::now();
        let mut frames = Frames::default();
        for offset in offsets_ms {
            frames.record(start + Duration::from_millis(*offset));
        }
        let end = start + Duration::from_millis(offsets_ms.last().copied().unwrap_or(0));
        (frames, end)
    }

    #[test]
    fn steady_sixty_hertz_frames_read_sixty_fps() {
        let offsets: Vec<u64> = (0..20).map(|i| i * 1000 / 60).collect();
        let (frames, now) = frames_at(&offsets);
        let (rate, last, _) = frames.figures(now).unwrap();
        assert!((rate - 60.0).abs() < 2.0, "{rate}");
        assert!((last - 16.7).abs() < 1.5, "{last}");
    }

    #[test]
    fn the_worst_frame_of_the_last_second_is_reported() {
        let (frames, now) = frames_at(&[0, 16, 32, 100, 116]);
        let (_, _, worst) = frames.figures(now).unwrap();
        assert!((worst - 68.0).abs() < 0.5, "{worst}");
    }

    #[test]
    fn a_pause_between_bursts_is_not_a_frame_time() {
        let (frames, now) = frames_at(&[0, 16, 5000, 5016]);
        let (_, _, worst) = frames.figures(now).unwrap();
        assert!(worst < 20.0, "{worst}");
    }

    #[test]
    fn no_figures_once_frames_stop() {
        let (frames, now) = frames_at(&[0, 16, 32]);
        assert!(frames.figures(now + Duration::from_secs(2)).is_none());
    }
}

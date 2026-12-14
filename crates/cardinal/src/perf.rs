//! Development-only performance measurement, built with the `perf` feature and never in a release.
//!
//! A window timestamps each frame delivered by the platform, a once-a-second sampler reads the process's memory and
//! CPU use, and the numbers are written as a CSV and a text summary. With `CARDINAL_BENCH=<scenario>` the app also
//! drives itself through [`bench`] and quits when the scenario ends.
//!
//! Environment:
//! - `CARDINAL_BENCH`: the scenario to run, one of [`bench::Scenario::NAMES`].
//! - `CARDINAL_BENCH_PROJECT`: the project to open for it.
//! - `CARDINAL_BENCH_SECONDS`: how long it runs, instead of its own length.
//! - `CARDINAL_PERF_OUT`: where the results go, as a path without extension (`<path>.csv` and `<path>.txt`) or an
//!   existing directory. Without it they go to `perf/` in the app's data folder.
//! - `CARDINAL_PERF_BUDGET_MS`: the frame budget, instead of the display's refresh interval (at most 60 Hz).
//! - `CARDINAL_SHOT`: screens to take pictures of, as a comma list of [`shot::NAMES`], instead of measuring.
//! - `CARDINAL_SHOT_OUT`: the folder the pictures go to.
//! - `CARDINAL_SHOT_AT`: where the `color-pick` screen clicks, as `x,y` in window pixels.
//! - `CARDINAL_SHOT_HOVER`: where the pointer rests on every screen before it is captured, as `x,y` in window pixels.
//! - `CARDINAL_SHOT_TABS`: how many times Tab is pressed on every screen before it is captured.
//! - `CARDINAL_DATA_DIR`: the folder of settings and autosaves, so a run never changes the user's own.
//!
//! Frames are timed as the interval between the platform's frame callbacks. A frame whose drawing is slower than the
//! display's refresh interval delivers its callback late, so spikes show up, but the time between two callbacks also
//! includes the wait for vertical sync, so it does not say how much of a frame was spent drawing.

pub mod bench;
pub mod shot;

use crate::theme::tokens::{SPACE_2, SPACE_6};
use crate::ui;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cardinal_perf::process::Sampler;
use cardinal_perf::stats::{Recorder, BUDGET_60_HZ_MS};
use gpui::{div, prelude::*, px, AnyElement, App, Entity, Global, SharedString, Styled, Window};

use crate::theme::Tokens;
use crate::workspace::Workspace;
use bench::{Run, Scenario};

/// Idle CPU use that fails the idle scenario, in percent of one core.
const IDLE_CPU_LIMIT: f64 = 1.0;

/// How many recent frames the overlay averages.
const OVERLAY_FRAMES: usize = 30;

/// How often a live session writes its results, in seconds.
const LIVE_REPORT_SECONDS: u64 = 30;

struct Session {
    recorder: Recorder,
    sampler: Sampler,
    name: String,
    out: PathBuf,
    /// When the window began opening, which the first paint is timed from.
    begun: Instant,
    started: Instant,
    seconds: Option<f64>,
    run: Option<Run>,
    recent: VecDeque<f64>,
    first_paint: bool,
    last_report: Instant,
    done: bool,
}

#[derive(Clone)]
struct Handle(Rc<RefCell<Session>>);

impl Global for Handle {}

impl Session {
    fn record_frame(&mut self, at: Instant) {
        if !self.first_paint {
            self.first_paint = true;
            let millis = at.saturating_duration_since(self.begun).as_secs_f64() * 1000.0;
            self.recorder.note("first_paint_ms", format!("{millis:.0}"));
        }
        let Some(ms) = self.recorder.frame(at) else {
            return;
        };
        self.recent.push_back(ms);
        if self.recent.len() > OVERLAY_FRAMES {
            self.recent.pop_front();
        }
    }

    fn sample(&mut self, at: Instant) {
        if let Some((rss, cpu)) = self.sampler.sample(at) {
            self.recorder.resource(at, rss, cpu);
        }
    }

    fn write(&self) {
        let summary = self.recorder.summary().text(&self.name);
        let files = [("csv", self.recorder.csv()), ("txt", summary.clone())];
        if let Some(parent) = self.out.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("perf: {}: {error}", parent.display());
            }
        }
        for (extension, text) in files {
            let mut path = self.out.clone().into_os_string();
            path.push(format!(".{extension}"));
            if let Err(error) = std::fs::write(&path, text) {
                eprintln!("perf: {}: {error}", PathBuf::from(path).display());
            }
        }
        eprintln!("{summary}");
    }
}

struct Config {
    scenario: Option<Scenario>,
    out: PathBuf,
    project: Option<PathBuf>,
    seconds: Option<f64>,
}

impl Config {
    fn from_env() -> Config {
        let scenario = std::env::var("CARDINAL_BENCH")
            .ok()
            .and_then(|name| Scenario::parse(name.trim()));
        let name = scenario.map_or("live", Scenario::name);
        let out = match std::env::var_os("CARDINAL_PERF_OUT").map(PathBuf::from) {
            Some(path) if path.is_dir() => path.join(name),
            Some(path) => path,
            None => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs());
                crate::store::data_dir()
                    .join("perf")
                    .join(format!("{stamp}-{name}"))
            }
        };
        Config {
            scenario,
            out,
            project: std::env::var_os("CARDINAL_BENCH_PROJECT").map(PathBuf::from),
            seconds: std::env::var("CARDINAL_BENCH_SECONDS")
                .ok()
                .and_then(|text| text.trim().parse().ok())
                .filter(|seconds: &f64| *seconds > 0.0),
        }
    }
}

/// `files` plus the project the bench scenario opens, when there is one.
pub fn with_project(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    let project = Config::from_env().project.filter(|path| path.exists());
    files.extend(project);
    files
}

/// Starts measuring `workspace`'s window, and the scenario if `CARDINAL_BENCH` names one. `begun` is when the window
/// began opening.
pub fn attach(workspace: &Entity<Workspace>, window: &mut Window, cx: &mut App, begun: Instant) {
    if let Ok(list) = std::env::var("CARDINAL_SHOT") {
        let out = std::env::var_os("CARDINAL_SHOT_OUT")
            .map_or_else(|| crate::store::data_dir().join("shots"), PathBuf::from);
        shot::start_shots(&list, out, workspace, window, cx);
        return;
    }
    let config = Config::from_env();
    let budget = std::env::var("CARDINAL_PERF_BUDGET_MS")
        .ok()
        .and_then(|text| text.trim().parse::<f64>().ok())
        .or_else(|| {
            window
                .refresh_interval(cx)
                .map(|interval| interval.as_secs_f64() * 1000.0)
        })
        .map_or(BUDGET_60_HZ_MS, |ms| ms.min(BUDGET_60_HZ_MS));
    let now = Instant::now();
    let mut recorder = Recorder::new(budget, now);
    recorder.note(
        "open_ms",
        format!(
            "{:.0}",
            now.saturating_duration_since(begun).as_secs_f64() * 1000.0
        ),
    );
    if let Some(project) = &config.project {
        recorder.note("project", project.display().to_string());
    }
    if config.scenario == Some(Scenario::Idle) {
        recorder.set_cpu_limit(IDLE_CPU_LIMIT);
    }
    let seconds = config
        .scenario
        .map(|scenario| config.seconds.unwrap_or_else(|| scenario.default_seconds()));
    let session = Session {
        recorder,
        sampler: Sampler::new(),
        name: config.scenario.map_or("live", Scenario::name).to_string(),
        out: config.out,
        begun,
        started: now,
        seconds,
        run: config.scenario.map(Run::new),
        recent: VecDeque::new(),
        first_paint: false,
        last_report: now,
        done: false,
    };
    let handle = Handle(Rc::new(RefCell::new(session)));
    cx.set_global(handle.clone());
    if config.scenario.is_some() {
        workspace.update(cx, |workspace, _| workspace.onboarding = None);
    }
    let timer = handle.clone();
    let measured = workspace.downgrade();
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let probes = cx.update(|cx| {
            measured
                .upgrade()
                .map(|workspace| probes(workspace.read(cx)))
                .unwrap_or_default()
        });
        if tick(&timer, &probes) {
            cx.update(|cx| cx.quit());
            break;
        }
    })
    .detach();
    if config.scenario.is_none_or(Scenario::drives_frames) {
        let weak = workspace.downgrade();
        window.on_next_frame(move |window, cx| frame(handle, weak, window, cx));
    }
}

/// What the process's heap and Cardinal's picture caches hold, in bytes, by name.
fn probes(workspace: &Workspace) -> Vec<(&'static str, u64)> {
    let mut probes = Vec::new();
    probes.extend(cardinal_perf::process::heap_bytes().map(|bytes| ("heap", bytes)));
    probes.push(("paper_pictures", workspace.paper_picture_bytes()));
    probes.push(("pictures", crate::render::picture::held_bytes()));
    probes.push(("icons", crate::render::paint::icon_bytes()));
    probes
}

/// Reads the process once a second, with `probes`. Returns true when the scenario has run its time and its results
/// are written.
fn tick(handle: &Handle, probes: &[(&'static str, u64)]) -> bool {
    let mut session = handle.0.borrow_mut();
    let now = Instant::now();
    session.sample(now);
    for (name, bytes) in probes {
        session.recorder.probe(now, name, *bytes);
    }
    let Some(seconds) = session.seconds else {
        if now.saturating_duration_since(session.last_report).as_secs() >= LIVE_REPORT_SECONDS {
            session.last_report = now;
            session.write();
        }
        return false;
    };
    if now.saturating_duration_since(session.started).as_secs_f64() < seconds {
        return false;
    }
    session.done = true;
    let typing = session
        .run
        .as_ref()
        .filter(|run| run.paper.measured())
        .map(|run| run.paper.notes())
        .unwrap_or_default();
    for (name, value) in typing {
        session.recorder.note(name, value);
    }
    session.write();
    true
}

fn frame(
    handle: Handle,
    workspace: gpui::WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let at = Instant::now();
    let Some(workspace) = workspace.upgrade() else {
        return;
    };
    let (run, began) = {
        let mut session = handle.0.borrow_mut();
        if session.done {
            return;
        }
        session.record_frame(at);
        (session.run.take(), session.started)
    };
    if let Some(mut run) = run {
        let elapsed = at.saturating_duration_since(began).as_secs_f64();
        workspace.update(cx, |workspace, cx| {
            bench::step(&mut run, elapsed, workspace, window, cx)
        });
        for key in std::mem::take(&mut run.paper.keys) {
            let sent = Instant::now();
            window.dispatch_keystroke(key, cx);
            if let Some(rev) = workspace.read(cx).doc().map(|doc| doc.rev) {
                run.paper.sent(rev, sent);
            }
        }
        handle.0.borrow_mut().run = Some(run);
    }
    let weak = workspace.downgrade();
    window.on_next_frame(move |window, cx| frame(handle, weak, window, cx));
}

/// The frame rate and the last frame's time, in the corner of the window.
pub fn overlay(tokens: &Tokens, cx: &App) -> Option<AnyElement> {
    let handle = cx.try_global::<Handle>()?;
    let session = handle.0.borrow();
    let last = session.recent.back().copied()?;
    let average = session.recent.iter().sum::<f64>() / session.recent.len() as f64;
    let text = SharedString::from(format!(
        "{:.0} fps  {last:.1} ms",
        1000.0 / average.max(0.001)
    ));
    Some(
        div()
            .absolute()
            .top(px(4.0))
            .right(px(8.0))
            .px(px(SPACE_6))
            .py(px(SPACE_2))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.chrome)
            .text_color(tokens.text)
            .text_size(ui::text_size(ui::TextRole::Chip))
            .child(text)
            .into_any_element(),
    )
}

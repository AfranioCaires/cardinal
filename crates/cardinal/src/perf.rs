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
//! Every run also notes how long the way to the window took, from the process's creation: `startup_<step>_ms` for the
//! steps marked through [`startup::mark`], and the first two frames, `startup_first_paint_ms` and
//! `startup_second_frame_ms`. A scenario that draws no frames still waits for those two.
//!
//! Frames are timed as the interval between the platform's frame callbacks. A frame whose drawing is slower than the
//! display's refresh interval delivers its callback late, so spikes show up, but the time between two callbacks also
//! includes the wait for vertical sync, so it does not say how much of a frame was spent drawing.

pub mod bench;
pub mod scroll;
pub mod shot;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use web_time::{Duration, Instant};

use cardinal_perf::process::Sampler;
use cardinal_perf::stats::{Recorder, BUDGET_60_HZ_MS};
use gpui::{App, Entity, Global, Window};

use crate::workspace::Workspace;
use bench::{Run, Scenario};

/// Idle CPU use that fails the idle scenario, in percent of one core.
const IDLE_CPU_LIMIT: f64 = 1.0;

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
    /// Frames painted so far, counted up to the ones the startup notes need.
    painted: u8,
    /// Whether the scenario needs a frame loop, or only the first frames for the startup notes.
    drawing: bool,
    last_report: Instant,
    done: bool,
}

#[derive(Clone)]
struct Handle(Rc<RefCell<Session>>);

impl Global for Handle {}

impl Session {
    fn record_frame(&mut self, at: Instant) {
        if self.painted == 0 {
            let millis = at.saturating_duration_since(self.begun).as_secs_f64() * 1000.0;
            self.recorder.note("first_paint_ms", format!("{millis:.0}"));
            for (name, millis) in startup::marks() {
                self.recorder
                    .note(format!("startup_{name}_ms"), format!("{millis:.0}"));
            }
        }
        if let Some(key) =
            ["startup_first_paint_ms", "startup_second_frame_ms"].get(usize::from(self.painted))
        {
            if let Some(millis) = startup::since_start(at) {
                self.recorder.note(*key, format!("{millis:.0}"));
            }
        }
        self.painted = self.painted.saturating_add(1);
        if self.drawing {
            self.recorder.frame(at);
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
        painted: 0,
        drawing: config.scenario.is_none_or(Scenario::drives_frames),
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
    let drawing = config.scenario.is_none_or(Scenario::drives_frames);
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let probes = cx.update(|cx| {
            measured
                .upgrade()
                .map(|workspace| probes(workspace.read(cx), drawing))
                .unwrap_or_default()
        });
        if tick(&timer, &probes) {
            cx.update(|cx| cx.quit());
            break;
        }
    })
    .detach();
    let weak = workspace.downgrade();
    window.on_next_frame(move |window, cx| frame(handle, weak, window, cx));
}

/// What the process and Cardinal's picture caches hold, in bytes, by name. The heap is read only while no frames are
/// drawn (`drawing` false).
fn probes(workspace: &Workspace, drawing: bool) -> Vec<(&'static str, u64)> {
    let mut probes = Vec::new();
    // HeapSummary walks the heap holding its lock, on any thread, so every allocation waits: with a 200-500 MB heap
    // each reading stalled a frame by 30-280 ms, the tab-switch and paper-open spikes of earlier rounds.
    // CARDINAL_BENCH_HEAP reads it anyway, for a run after a leak rather than after frame times.
    let heap = if drawing && std::env::var_os("CARDINAL_BENCH_HEAP").is_none() {
        None
    } else {
        cardinal_perf::process::heap_bytes()
    };
    probes.extend(heap.map(|bytes| ("heap", bytes)));
    probes.extend(cardinal_perf::process::private_bytes().map(|bytes| ("private", bytes)));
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
    let hovering = session
        .run
        .as_ref()
        .filter(|run| run.hover.measured())
        .map(|run| run.hover.notes())
        .unwrap_or_default();
    for (name, value) in hovering {
        session.recorder.note(name, value);
    }
    if let Some(draws) = draw::summary() {
        session.recorder.note("draw_ms", draws);
    }
    let added = session
        .run
        .as_ref()
        .map(|run| run.notes.clone())
        .unwrap_or_default();
    for (name, value) in added {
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
        if !session.drawing && session.painted >= 2 {
            return;
        }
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

/// Timing of the way from the process's creation to the window: [`startup::begin`] at the top of `main`, then a
/// [`startup::mark`] after each step, reported as `startup_<step>_ms` from the process's creation.
/// How long the workspace takes to draw a frame: from the start of its render to the paint of a marker after
/// everything else, the work a frame costs on this thread whether or not the display shows it.
pub mod draw {
    use std::cell::RefCell;
    use web_time::Instant;

    use gpui::{canvas, IntoElement, Styled};

    #[derive(Default)]
    struct Draws {
        began: Option<Instant>,
        took_ms: Vec<f64>,
        built_ms: Vec<f64>,
    }

    thread_local! {
        static DRAWS: RefCell<Draws> = RefCell::default();
    }

    pub fn began() {
        DRAWS.with(|draws| draws.borrow_mut().began = Some(Instant::now()));
    }

    /// Notes that the workspace's elements are built, so the summary can tell building from layout and paint.
    pub fn built() {
        DRAWS.with(|draws| {
            let mut draws = draws.borrow_mut();
            if let Some(began) = draws.began {
                draws.built_ms.push(began.elapsed().as_secs_f64() * 1000.0);
            }
        });
    }

    /// An empty element painted after everything else in the window, popovers included, so that its paint closes the
    /// frame [`began`] opened.
    pub fn marker() -> impl IntoElement {
        gpui::deferred(
            canvas(
                |_, _, _| {},
                |_, _, _, _| {
                    DRAWS.with(|draws| {
                        let mut draws = draws.borrow_mut();
                        if let Some(began) = draws.began.take() {
                            draws.took_ms.push(began.elapsed().as_secs_f64() * 1000.0);
                        }
                    })
                },
            )
            .size_0(),
        )
        .with_priority(usize::MAX)
    }

    /// The percentiles of the draws so far and how many took longer than 5 ms.
    pub fn summary() -> Option<String> {
        DRAWS.with(|draws| {
            let mut took = draws.borrow().took_ms.clone();
            if took.is_empty() {
                return None;
            }
            took.sort_by(f64::total_cmp);
            let at = |q: f64| {
                let index = ((took.len() - 1) as f64 * q).round() as usize;
                took.get(index).copied().unwrap_or_default()
            };
            let over = took.iter().filter(|ms| **ms > 5.0).count();
            let mut built = draws.borrow().built_ms.clone();
            built.sort_by(f64::total_cmp);
            let built_at = |q: f64| {
                let index = ((built.len().saturating_sub(1)) as f64 * q).round() as usize;
                built.get(index).copied().unwrap_or_default()
            };
            Some(format!(
                "p50 {:.2}  p95 {:.2}  p99 {:.2}  max {:.2}  draws {}  over_5ms {} ({:.1}%)  built p50 {:.2}  p95 {:.2}",
                at(0.5),
                at(0.95),
                at(0.99),
                at(1.0),
                took.len(),
                over,
                over as f64 * 100.0 / took.len() as f64,
                built_at(0.5),
                built_at(0.95)
            ))
        })
    }
}

pub mod startup {
    use super::{Instant, Mutex};

    struct Marks {
        /// When the process was created, or when `main` began where that cannot be read.
        origin: Instant,
        marks: Vec<(&'static str, Instant)>,
    }

    static MARKS: Mutex<Option<Marks>> = Mutex::new(None);

    pub fn begin() {
        let now = Instant::now();
        let origin = cardinal_perf::process::age()
            .and_then(|age| now.checked_sub(age))
            .unwrap_or(now);
        if let Ok(mut marks) = MARKS.lock() {
            *marks = Some(Marks {
                origin,
                marks: vec![("main", now)],
            });
        }
    }

    /// Notes that step `name` is done, unless it was noted already: a second window goes through the same steps.
    pub fn mark(name: &'static str) {
        let now = Instant::now();
        if let Ok(mut marks) = MARKS.lock() {
            if let Some(marks) = marks
                .as_mut()
                .filter(|marks| marks.marks.iter().all(|(set, _)| *set != name))
            {
                marks.marks.push((name, now));
            }
        }
    }

    /// Milliseconds from the process's creation to `at`; `None` before [`begin`].
    pub fn since_start(at: Instant) -> Option<f64> {
        let marks = MARKS.lock().ok()?;
        let origin = marks.as_ref()?.origin;
        Some(at.saturating_duration_since(origin).as_secs_f64() * 1000.0)
    }

    /// Every mark so far, in milliseconds from the process's creation.
    pub(super) fn marks() -> Vec<(&'static str, f64)> {
        let Ok(marks) = MARKS.lock() else {
            return Vec::new();
        };
        let Some(marks) = marks.as_ref() else {
            return Vec::new();
        };
        marks
            .marks
            .iter()
            .map(|(name, at)| {
                (
                    *name,
                    at.saturating_duration_since(marks.origin).as_secs_f64() * 1000.0,
                )
            })
            .collect()
    }
}

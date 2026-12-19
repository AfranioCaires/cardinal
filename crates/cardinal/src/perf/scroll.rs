//! The wheel scenarios of `CARDINAL_BENCH`: a mouse wheel turned over the start screen, over a document and over a
//! large example, notch by notch as Windows delivers it, and, with `CARDINAL_BENCH_FRAMES=<dir>`, the frames of the
//! first flicks saved as pictures so the motion can be looked at.
//!
//! The notches go through the window's own event dispatch, so they reach the same handlers a real wheel reaches. No
//! operating system input is sent.

use std::path::PathBuf;

use gpui::{point, Context, Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase};
use gpui::{Point, Window};

use crate::shell::start::StartTab;
use crate::templates::Template;
use crate::workspace::Workspace;

/// Lines a wheel notch scrolls on Windows with the default setting of three lines.
const NOTCH_LINES: f32 = 3.0;

/// The flicks: a few notches close together, then a pause, the way a person reads down a page.
const NOTCHES_PER_FLICK: u64 = 4;
const FRAMES_BETWEEN_NOTCHES: u64 = 3;
const FRAMES_PER_FLICK: u64 = 36;
/// Flicks one way before turning back.
const FLICKS_PER_LEG: u64 = 5;

/// Frames the recording keeps, starting at the first notch.
const RECORDED_FRAMES: u64 = 150;

/// The example `example-wheel` opens: `CARDINAL_BENCH_EXAMPLE` names it by id, the event storming checkout otherwise.
pub fn bench_example() -> Template {
    let id = std::env::var("CARDINAL_BENCH_EXAMPLE").unwrap_or_else(|_| "EventStorming".into());
    Template::ALL
        .into_iter()
        .find(|template| format!("{template:?}") == id.trim())
        .unwrap_or(Template::ALL[0])
}

/// Where the notches land: the middle of the area that scrolls.
pub fn wheel_point(window: &Window) -> Point<gpui::Pixels> {
    let size = window.viewport_size();
    point(size.width * 0.6, size.height * 0.6)
}

/// Shows the examples on the start screen, the longest page of cards, or the destination `CARDINAL_BENCH_TAB` names
/// (`all`, `documents`, `recent`).
pub fn enter_home(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let tab = match std::env::var("CARDINAL_BENCH_TAB").as_deref().map(str::trim) {
        Ok("all") => StartTab::All,
        Ok("documents") => StartTab::Documents,
        Ok("recent") => StartTab::Recent,
        _ => StartTab::Examples,
    };
    workspace.set_start_tab(tab, window, cx);
}

/// Opens the bundled document template `especificacao-de-banco`, or the one `CARDINAL_BENCH_TEMPLATE` names.
pub fn enter_paper(workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    let slug = std::env::var("CARDINAL_BENCH_TEMPLATE")
        .unwrap_or_else(|_| "especificacao-de-banco".into());
    workspace.new_paper_doc(slug.trim(), cx);
}

/// Opens [`bench_example`] and fits it, timing how long the opening took.
pub fn enter_example(workspace: &mut Workspace, cx: &mut Context<Workspace>) -> f64 {
    let began = std::time::Instant::now();
    workspace.new_from_template(bench_example(), cx);
    workspace.zoom_fit(cx);
    began.elapsed().as_secs_f64() * 1000.0
}

/// The notch to send at `frame` of the scenario, if one is due: whole lines, down for a few flicks and back up.
pub fn notch_at(frame: u64, wait: u64) -> Option<f32> {
    let frame = frame.checked_sub(wait)?;
    let in_flick = frame % FRAMES_PER_FLICK;
    if !in_flick.is_multiple_of(FRAMES_BETWEEN_NOTCHES)
        || in_flick / FRAMES_BETWEEN_NOTCHES >= NOTCHES_PER_FLICK
    {
        return None;
    }
    let flick = frame / FRAMES_PER_FLICK;
    let down = (flick / FLICKS_PER_LEG).is_multiple_of(2);
    Some(if down { -NOTCH_LINES } else { NOTCH_LINES })
}

/// Sends a wheel notch of `lines` at `at` through the window, after the current update ends because the handlers it
/// reaches update the workspace.
pub fn send_notch(
    lines: f32,
    at: Point<gpui::Pixels>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    window.defer(cx, move |window, cx| {
        let event = ScrollEvent {
            position: at,
            delta: ScrollDelta::Lines(point(0.0, lines)),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        };
        window.dispatch_event(gpui::PlatformInput::Scroll(event), cx);
    });
}

/// The frames of a wheel scenario kept in memory while it runs, written out at the end so saving them does not slow
/// the frames being recorded.
#[derive(Default)]
pub struct Recording {
    out: Option<PathBuf>,
    frames: Vec<(u64, u32, u32, Vec<u8>)>,
    written: bool,
}

impl Recording {
    pub fn from_env() -> Recording {
        Recording {
            out: std::env::var_os("CARDINAL_BENCH_FRAMES").map(PathBuf::from),
            ..Recording::default()
        }
    }

    /// Keeps the window's pixels as they are now when `frame` is among the recorded ones, and writes them all once
    /// the last one is kept.
    pub fn frame(&mut self, frame: u64, first: u64, window: &Window) {
        if self.out.is_none() || self.written || frame < first {
            return;
        }
        if frame >= first + RECORDED_FRAMES {
            self.write();
            return;
        }
        if let Some(capture) = window_hwnd(window).and_then(cardinal_perf::capture::window) {
            self.frames
                .push((frame - first, capture.width, capture.height, capture.rgba));
        }
    }

    fn write(&mut self) {
        self.written = true;
        let Some(out) = self.out.as_ref() else {
            return;
        };
        if let Err(error) = std::fs::create_dir_all(out) {
            eprintln!("bench: {}: {error}", out.display());
            return;
        }
        for (index, width, height, rgba) in self.frames.drain(..) {
            let path = out.join(format!("frame-{index:04}.png"));
            let Some(image) = image::RgbaImage::from_raw(width, height, rgba) else {
                continue;
            };
            if let Err(error) = image.save(&path) {
                eprintln!("bench: {}: {error}", path.display());
            }
        }
    }
}

#[cfg(windows)]
fn window_hwnd(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
fn window_hwnd(_: &Window) -> Option<isize> {
    None
}

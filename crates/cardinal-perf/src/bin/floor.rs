//! The memory floor of a GPUI app: one idle window drawn by the renderer Cardinal uses, sampled once a second the
//! way the app's meter samples itself. `floor <mode> [seconds]` prints the summary.
//!
//! Modes, each adding to the one before:
//! - `empty`: a window with nothing in it;
//! - `text`: one line of text, which starts the platform's text system;
//! - `kit`: gpui-component initialized, with its root view around the text.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use cardinal_perf::process::{heap_bytes, Sampler};
use cardinal_perf::stats::{Recorder, BUDGET_60_HZ_MS};
use gpui::{div, prelude::*, px, size, App, Bounds, Window, WindowBounds, WindowOptions};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Empty,
    Text,
    Kit,
}

struct Floor {
    mode: Mode,
}

impl Render for Floor {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let root = div().size_full().bg(gpui::white());
        if self.mode == Mode::Empty {
            return root;
        }
        root.p(px(16.0))
            .child("The quick brown fox jumps over the lazy dog")
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mode = match args.next().as_deref() {
        Some("empty") => Mode::Empty,
        Some("text") => Mode::Text,
        Some("kit") => Mode::Kit,
        _ => {
            eprintln!("usage: floor empty|text|kit [seconds]");
            return ExitCode::from(2);
        }
    };
    let seconds: u64 = args.next().and_then(|text| text.parse().ok()).unwrap_or(20);
    gpui_platform::application().run(move |cx: &mut App| {
        if mode == Mode::Kit {
            gpui_component::init(cx);
        }
        let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let opened = match mode {
            Mode::Kit => cx
                .open_window(options, move |window, cx| {
                    let view = cx.new(|_| Floor { mode });
                    cx.new(|cx| gpui_component::Root::new(view, window, cx))
                })
                .map(|_| ()),
            Mode::Empty | Mode::Text => cx
                .open_window(options, move |_, cx| cx.new(|_| Floor { mode }))
                .map(|_| ()),
        };
        if let Err(error) = opened {
            eprintln!("floor: {error}");
            cx.quit();
            return;
        }
        cx.spawn(async move |cx| {
            let started = Instant::now();
            let mut recorder = Recorder::new(BUDGET_60_HZ_MS, started);
            let mut sampler = Sampler::new();
            for _ in 0..seconds {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let now = Instant::now();
                if let Some((rss, cpu)) = sampler.sample(now) {
                    recorder.resource(now, rss, cpu);
                }
                if let Some(heap) = heap_bytes() {
                    recorder.probe(now, "heap", heap);
                }
            }
            println!("{}", recorder.summary().text("floor"));
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    ExitCode::SUCCESS
}

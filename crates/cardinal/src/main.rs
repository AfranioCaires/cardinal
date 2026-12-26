//! Cardinal, the desktop and web application: a diagramming and data-modeling
//! editor built on GPUI.
//!
//! This crate is the only binary in the workspace. It owns the window, the editing
//! session and every piece of user interface, and delegates the model and its
//! algorithms to the library crates: `cardinal_core` (diagram data, history, the
//! native file format), `cardinal_layout` (automatic arrangement), `cardinal_interop`
//! (Mermaid, DBML, PlantUML, Prisma and TikZ), `cardinal_brmodelo` (brModelo 3 files)
//! and `cardinal_i18n` (the `tr!` macro).
//!
//! # Entry points
//!
//! `main` starts either the native app or the WebAssembly build, which differ
//! only in how fonts and files are provided. On native targets [`cli`] first gets a
//! chance to handle `--png`, `--svg` and `--pdf` export without opening a window.
//! `open_main_window` then creates a [`workspace::Workspace`], the root view of a
//! window.
//!
//! # Module map
//!
//! - [`doc`]: [`doc::Document`], one open file with its history, selection and view state.
//! - [`workspace`]: the `Workspace` view that owns the open documents, the actions
//!   bound to keys and menus, tabs, and file import and export.
//! - [`canvas`]: the drawing surface, pointer input, guides, pins and the minimap.
//! - [`render`]: turns a diagram into paint operations, SVG, PNG and PDF.
//! - [`inspector`]: the property panels shown for the current selection.
//! - [`panels`]: dialogs and side panels such as SQL, checks, comments, review,
//!   syntax and the command palette.
//! - [`shell`]: window chrome around the canvas: title bar, rail, status bar, start
//!   screen and model tabs.
//! - [`tools`]: the palette of element kinds and how each one is placed with a click.
//! - [`io`] and [`store`]: opening and saving files, settings, autosave and recovery;
//!   `store` is the per-user key-value storage underneath (files on disk, or
//!   `localStorage` on the web).
//! - [`theme`], [`themes`] and [`ui`]: colors, the built-in theme families and the
//!   small widgets shared by the views.
//! - [`assets`], [`cursor`], [`cli`] and `web`: embedded icons and fonts, the
//!   system cursor workaround, batch export, and browser downloads.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod assets;
mod canvas;
#[cfg(not(target_family = "wasm"))]
mod cli;
mod commands;
mod crash;
mod cursor;
mod devmeter;
mod doc;
/// The file formats Cardinal opens and saves, tried in order through one registry.
mod formats;
mod inspector;
#[cfg(not(target_family = "wasm"))]
mod instance;
mod io;
mod kinds;
/// Pieces of diagram the user saved to reuse in any document.
mod library;
mod panels;
/// The editor of papers: pages laid out by Typst, the block being written and the paper's properties.
mod paper;
#[cfg(feature = "perf")]
mod perf;
/// The phone app, a root view of its own for small touch screens.
mod phone;
mod render;
mod settings;
mod shell;
/// The editor of presentations: the filmstrip, the slide written in place, its inspector and the show.
mod slides;
/// The covers of the ready-made diagrams, drawn small, for the start screens of both apps.
mod starters;
mod store;
/// Ready-made diagrams to start from.
mod templates;
mod text_style;
mod theme;
mod themes;
/// Small sketches of what a diagram of each kind looks like, for the start screens of both apps.
mod thumb;
mod tools;
mod ui;
/// Looking for, downloading and installing new releases from GitHub.
mod update;
#[cfg(target_family = "wasm")]
mod web;
mod workspace;

use gpui::{px, size, App, AppContext, Bounds, WindowBounds, WindowOptions};
use gpui_component::{Root, TitleBar};

#[cfg(not(target_family = "wasm"))]
fn main() {
    #[cfg(feature = "perf")]
    perf::startup::begin();
    let files: Vec<std::path::PathBuf> = std::env::args_os()
        .skip(1)
        .map(Into::into)
        .filter(|p: &std::path::PathBuf| p.exists())
        .collect();
    #[cfg(feature = "perf")]
    let files = perf::with_project(files);

    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let data = store::data_dir();
    let (forwarded, incoming) = async_channel::unbounded();
    let one = one_instance();
    if one && instance::forward(&data, &files) {
        return;
    }
    crash::start();
    if one {
        instance::listen(&data, forwarded.clone());
    }
    update::clean_up();
    #[cfg(feature = "perf")]
    perf::startup::mark("cli");

    let application = gpui_platform::application().with_assets(assets::AppAssets);
    application.on_open_urls(move |urls| {
        // Only a closed app drops this, and then nothing is left to open the files.
        forwarded
            .send_blocking(instance::paths_from_urls(&urls))
            .ok();
    });
    application.run(move |cx: &mut App| {
        #[cfg(feature = "perf")]
        perf::startup::mark("platform");
        let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
            render::HAND_FONT_DATA.into(),
            render::SANS_FONT_DATA.into(),
            include_bytes!("../assets/fonts/Inter-Medium.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/Geist-Regular.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/Geist-SemiBold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/AncoliaMono-Regular.ttf")
                .as_slice()
                .into(),
            render::CODE_FONT_DATA.into(),
        ];
        let fonts = fonts
            .into_iter()
            .chain(cardinal_paper::PAGE_ONLY_FONTS.map(std::borrow::Cow::Borrowed))
            .collect();
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            eprintln!("Cardinal: {error}");
        }
        #[cfg(feature = "perf")]
        perf::startup::mark("fonts");
        gpui_component::init(cx);
        #[cfg(feature = "perf")]
        perf::startup::mark("kit");
        workspace::actions::bind_keys(cx);
        #[cfg(feature = "perf")]
        perf::startup::mark("keys");
        // `CARDINAL_UI=phone` opens the phone app in a phone-sized window, to work on it without a phone. The phone app
        // opens files from its own list, so files given on the command line are not opened there.
        let opened = if std::env::var("CARDINAL_UI").is_ok_and(|ui| ui == "phone") {
            open_phone_window(cx)
        } else {
            open_main_window(cx, files, Torn::Nothing, None)
        };
        if let Err(error) = opened {
            eprintln!("Cardinal: {error}");
            cx.quit();
        }
        cx.on_app_quit(move |_| {
            instance::forget(&data);
            async {}
        })
        .detach();
        cx.spawn(async move |cx| {
            while let Ok(paths) = incoming.recv().await {
                cx.update(|cx| open_forwarded(paths, cx));
            }
        })
        .detach();
        #[cfg(feature = "perf")]
        perf::startup::mark("drawn");
    });
}

/// Whether this launch takes part in the one-instance hand-off; scripted perf runs always start their own app.
#[cfg(not(target_family = "wasm"))]
fn one_instance() -> bool {
    #[cfg(feature = "perf")]
    let scripted =
        std::env::var_os("CARDINAL_SHOT").is_some() || std::env::var_os("CARDINAL_BENCH").is_some();
    #[cfg(not(feature = "perf"))]
    let scripted = false;
    !scripted
}

/// Opens files another launch or the platform handed over in the newest window, and brings it to the front.
#[cfg(not(target_family = "wasm"))]
fn open_forwarded(paths: instance::Paths, cx: &mut App) {
    let target = cx
        .try_global::<workspace::tabs::Windows>()
        .and_then(|windows| {
            windows
                .0
                .iter()
                .rev()
                .find_map(|(handle, ws)| ws.upgrade().map(|ws| (*handle, ws)))
        });
    let Some((handle, ws)) = target else {
        if let Err(error) = open_main_window(cx, paths, Torn::Nothing, None) {
            eprintln!("Cardinal: {error}");
        }
        return;
    };
    let opened = handle.update(cx, |_, window, cx| {
        instance::bring_to_front(window);
        ws.update(cx, |ws, cx| {
            for path in &paths {
                ws.open_path(path, cx);
            }
        });
    });
    if let Err(error) = opened {
        eprintln!("Cardinal: {error}");
    }
}

#[cfg(target_family = "wasm")]
fn main() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("Cardinal: {info}").into());
    }));
    gpui_platform::web_init();
    gpui_platform::single_threaded_web()
        .with_assets(assets::AppAssets)
        .run(|cx: &mut App| {
            let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
                render::SANS_FONT_DATA.into(),
                include_bytes!("../assets/fonts/Inter-Medium.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../assets/fonts/Inter-SemiBold.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../assets/fonts/Geist-Regular.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../assets/fonts/Geist-SemiBold.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../assets/fonts/AncoliaMono-Regular.ttf")
                    .as_slice()
                    .into(),
                render::CODE_FONT_DATA.into(),
                include_bytes!("../assets/fonts/Inter-SystemAlias.ttf")
                    .as_slice()
                    .into(),
                render::HAND_FONT_DATA.into(),
            ];
            let fonts = fonts
                .into_iter()
                .chain(cardinal_paper::PAGE_ONLY_FONTS.map(std::borrow::Cow::Borrowed))
                .collect();
            if let Err(error) = cx.text_system().add_fonts(fonts) {
                web_sys::console::error_1(&format!("Cardinal: fontes: {error}").into());
            }
            gpui_component::init(cx);
            workspace::actions::bind_keys(cx);
            let opened = if phone::wanted() {
                open_phone_window(cx)
            } else {
                open_main_window(cx, Vec::new(), Torn::Nothing, None)
            };
            if let Err(error) = opened {
                web_sys::console::error_1(&format!("Cardinal: {error}").into());
            }
        });
}

/// Opens a window with the phone app; on a desktop it is sized like a phone.
fn open_phone_window(cx: &mut App) -> anyhow::Result<gpui::AnyWindowHandle> {
    let bounds = Bounds::centered(None, size(px(390.0), px(844.0)), cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..TitleBar::window_options()
    };
    cx.open_window(opts, |window, cx| {
        window.set_window_title("Cardinal");
        let phone = cx.new(|cx| phone::Phone::new(window, cx));
        cx.new(|cx| Root::new(phone, window, cx))
    })
    .map(Into::into)
}

/// Opens a window with a fresh [`workspace::Workspace`].
///
/// `files` are opened as tabs; `docs` are documents already in memory, adopted
/// as-is (used when a tab is torn off into its own window). When `docs` is not
/// empty the crash-recovery count is cleared so the window does not offer to
/// recover work that was never lost. `bounds` defaults to a centered 1360x840 window.
/// What a new window starts with besides its files: nothing, or a tab torn off another window.
pub(crate) enum Torn {
    Nothing,
    Docs(Vec<doc::Document>),
    Home,
}

fn open_main_window(
    cx: &mut App,
    files: Vec<std::path::PathBuf>,
    torn: Torn,
    bounds: Option<Bounds<gpui::Pixels>>,
) -> anyhow::Result<gpui::AnyWindowHandle> {
    let bounds = bounds.unwrap_or_else(|| Bounds::centered(None, size(px(1360.0), px(840.0)), cx));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(880.0), px(560.0))),
        ..TitleBar::window_options()
    };
    #[cfg(feature = "perf")]
    let begun = std::time::Instant::now();
    cx.open_window(opts, move |window, cx| {
        window.set_window_title("Cardinal");
        let ws = cx.new(|cx| {
            let mut ws = workspace::Workspace::new(window, cx, files);
            match torn {
                Torn::Nothing => {}
                Torn::Docs(docs) => {
                    ws.recovered = 0;
                    for doc in docs {
                        ws.adopt(doc, cx);
                    }
                }
                Torn::Home => {
                    ws.recovered = 0;
                    ws.new_home(cx);
                }
            }
            ws.status = None;
            ws
        });
        #[cfg(feature = "perf")]
        perf::startup::mark("workspace");
        devmeter::attach(&ws, window, cx);
        #[cfg(feature = "perf")]
        perf::attach(&ws, window, cx, begun);
        cx.new(|cx| Root::new(ws, window, cx))
    })
    .map(Into::into)
}

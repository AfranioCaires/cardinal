//! The [`Workspace`] entity: the root view that owns every open document and all transient UI state.
//!
//! One `Workspace` backs one window. It holds the documents (`docs`, with `active` indexing the current one), the tool and any in-progress mouse gesture ([`Drag`]), the user settings, and the optional overlays (palette, connect form, review, confirm, about, menus).
//! Behaviour is spread over `impl Workspace` blocks in the sibling modules, split by concern:
//!
//! - `actions` binds keyboard shortcuts to the commands;
//! - `editing` holds selection, clipboard, zoom, layout and theme operations;
//! - `files` opens, saves, closes and autosaves; `exports` and `imports` convert to and from other formats;
//! - `tabs` reorders tabs and moves them between windows.
//!
//! Rendering and input for the canvas live in [`crate::canvas`], the chrome in [`crate::shell`] and the side panels in [`crate::panels`].
//! Every method that changes the document must go through `Document::edit` (or a sibling) so undo, the dirty flag and autosave stay correct, and must call `Inspector::invalidate` when the selection or content changes.
pub mod actions;
pub mod editing;
pub mod exports;
pub mod files;
/// The places visited, for the mouse's Back and Forward buttons.
mod history;
/// The editor embedded in a host page: file in, save and export out.
#[cfg(target_family = "wasm")]
mod host;
pub mod imports;
/// Links on elements: following them and pointing them at other diagrams.
pub mod links;
/// Joining a dropped window to the window whose tab strip is under the pointer.
mod merge;
/// Reloading a tab when its file is rewritten by another program.
#[cfg(not(target_family = "wasm"))]
mod reload;
/// Writing documents to their files and to the autosave area off the UI thread.
#[cfg(not(target_family = "wasm"))]
mod saving;
mod spaces;
pub mod tabs;
/// Moving a window with the pointer, for torn-off tabs.
pub(crate) mod window_move;

pub use editing::fit;
pub(crate) use editing::TextLook;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

use cardinal_core::{layout, ElementId, Rect};
use gpui::{
    div, prelude::*, px, App, Bounds, Context, FocusHandle, Focusable, IntoElement, ParentElement,
    Pixels, Render, Styled, Subscription, Window,
};

use crate::doc::Document;
use crate::inspector::Inspector;
use crate::io;
use crate::panels::palette::PaletteState;
use crate::panels::review::Review;
use crate::settings::Settings;
use crate::theme::{self, Tokens, UI_FONT};
use crate::tools::Tool;
use crate::ui;

#[derive(Clone, Copy, Debug, PartialEq)]
/// Severity of a status-bar message.
pub enum Tone {
    Info,
    Ok,
    Error,
}

/// How long a status message stays: errors a while longer, so one that came while the user looked away is still read.
pub const STATUS_TTL: std::time::Duration = std::time::Duration::from_secs(8);
pub const STATUS_ERROR_TTL: std::time::Duration = std::time::Duration::from_secs(20);

/// A status-bar message. One made with [`said!`] is translated again each time it is shown, so it follows a change
/// of language; plain text, such as an error from another crate, is shown only in the language it was set in.
#[derive(Clone)]
pub enum Said {
    Live(std::rc::Rc<dyn Fn() -> String>),
    Text {
        text: String,
        language: &'static str,
    },
}

impl Said {
    pub fn live(text: impl Fn() -> String + 'static) -> Said {
        Said::Live(std::rc::Rc::new(text))
    }

    /// The message in the current language, or `None` for plain text set in another one.
    pub fn text(&self) -> Option<String> {
        match self {
            Said::Live(text) => Some(text()),
            Said::Text { text, language } => {
                (*language == cardinal_i18n::language()).then(|| text.clone())
            }
        }
    }
}

impl From<String> for Said {
    fn from(text: String) -> Said {
        Said::Text {
            text,
            language: cardinal_i18n::language(),
        }
    }
}

impl From<&str> for Said {
    fn from(text: &str) -> Said {
        Said::from(text.to_string())
    }
}

/// A failed import, export or save.
#[derive(Clone)]
pub(crate) struct Failure {
    pub message: Said,
    /// The file that could not be read or written.
    pub path: Option<PathBuf>,
}

/// A [`Said`] that runs its `tr!` call again each time it is shown, wrapped around that call.
macro_rules! said {
    ($text:expr) => {
        $crate::workspace::Said::live(move || ::std::string::String::from($text))
    };
}
pub(crate) use said;

#[derive(Clone, Debug)]
/// The mouse gesture in progress on the canvas.
/// Coordinates are in diagram units unless a field says pixels.
pub enum Drag {
    None,
    /// Dragging the background; `ox` and `oy` are the view offset when the drag began and `start` is the pointer position in window pixels.
    Pan {
        start: gpui::Point<Pixels>,
        ox: f32,
        oy: f32,
    },
    /// Moving the selection. `moved` is the total displacement applied so far, after snapping, and `recorded` tells whether the undo entry was already taken for this gesture.
    /// `then_pick` is what a release without moving selects: the next level into a group that was already selected.
    Move {
        start: cardinal_core::Point,
        moved: cardinal_core::Point,
        recorded: bool,
        then_pick: Option<ElementId>,
    },
    /// Rubber-band selection; `add` keeps the existing selection (Shift held).
    Band {
        start: cardinal_core::Point,
        cur: cardinal_core::Point,
        add: bool,
    },
    /// Resizing element `id` by `handle` (an index into the eight handles); `orig` is its rectangle before the drag.
    Resize {
        id: ElementId,
        handle: usize,
        orig: Rect,
        start: cardinal_core::Point,
        recorded: bool,
    },
    /// Turning shape `id` about `center` with the knob above it; `recorded` tells whether the undo entry was already taken.
    Rotate {
        id: ElementId,
        center: cardinal_core::Point,
        recorded: bool,
    },
    /// Drawing a connection out of `from`. `left` is set once the pointer has left the source element; `armed` is set when the button was released on the source without leaving it, so the next click picks the target.
    Link {
        from: ElementId,
        cur: cardinal_core::Point,
        left: bool,
        armed: bool,
    },
    /// Dragging bend `bend` of line `id`; `recorded` tells whether the undo entry was already taken.
    Bend {
        id: ElementId,
        bend: crate::canvas::bends::Bend,
        recorded: bool,
    },
    /// Drawing a freehand stroke with the pen through `pts`.
    Pen {
        pts: Vec<cardinal_core::Point>,
    },
    /// Dragging the eraser through `pts`; `doomed` is what it passed over, removed on release.
    Erase {
        pts: Vec<cardinal_core::Point>,
        doomed: Vec<ElementId>,
    },
    /// Drawing a lasso through `pts` that selects what it surrounds; `add` keeps the existing selection.
    Lasso {
        pts: Vec<cardinal_core::Point>,
        add: bool,
    },
    /// Drawing a line with the arrow or line tool from `from`, glued to `start`, to `cur`.
    Draw {
        from: cardinal_core::Point,
        start: Option<ElementId>,
        cur: cardinal_core::Point,
        arrow: bool,
    },
    /// Dragging comment pin `id` from `from` to `cur`; `moved` is set once the pointer has actually moved.
    Pin {
        id: u32,
        grab: cardinal_core::Point,
        from: cardinal_core::Point,
        cur: cardinal_core::Point,
        moved: bool,
    },
}

/// Root view of one window: its open documents (one per tab), the canvas interaction state, the panels and the settings.
///
/// Each window owns its own `Workspace`; documents are never shared between windows.
pub struct Workspace {
    pub docs: Vec<Document>,
    pub active: Option<usize>,
    /// Next document id; ids start at a per-window base (see `tabs::id_base`) so autosave file names never collide.
    pub next_id: u64,
    pub tool: Tool,
    /// Keeps the current tool after use instead of reverting to select.
    pub sticky_tool: bool,
    pub drag: Drag,
    pub(crate) guides: Vec<(cardinal_core::Point, cardinal_core::Point)>,
    pub focus_canvas_pending: bool,
    /// Projects still to close after a close of several, each asked about in turn.
    pub(crate) close_queue: Vec<u64>,
    /// Where the tool rail is scrolled, for the fades that show it has more tools above or below.
    pub(crate) rail_scroll: gpui::ScrollHandle,
    /// The pan a mouse wheel asked for that the canvas has not glided through yet, and when the glide last stepped.
    pub(crate) glide: (f32, f32, Option<Instant>),
    /// The tab being dragged, if any.
    pub tab_drag: Option<crate::workspace::tabs::Tab>,
    pub hover: Option<layout::Hit>,
    /// Index of the resize handle under the pointer.
    pub hover_handle: Option<usize>,
    /// The image whose handles crop it instead of resizing it, while it stays selected.
    pub cropping: Option<ElementId>,
    /// Element whose connection ports are currently shown.
    pub port_owner: Option<ElementId>,
    pub over_port: bool,
    /// Where the pointer last moved over the canvas with nothing dragged, until the next frame runs the hover tests for it.
    pub(crate) hover_pending: Option<gpui::Point<gpui::Pixels>>,
    /// Time the hover tests took since the bench last read it.
    #[cfg(feature = "perf")]
    pub hover_spent: std::time::Duration,
    /// Whether the pointer is on a link badge.
    pub over_link: bool,
    pub space_down: bool,
    pub focus: FocusHandle,
    pub canvas_focus: FocusHandle,
    pub canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The width the floating format bar was drawn at, measured so the bar can be kept inside the canvas.
    pub format_bar_width: Rc<Cell<f32>>,
    pub(crate) scene_cache: std::cell::RefCell<
        Option<(
            u64,
            Rc<Vec<crate::render::scene::Prim>>,
            Rc<Vec<crate::render::scene::Part>>,
        )>,
    >,
    /// The band of zoom the scene was last drawn in ([`cardinal_core::lod::Band`]).
    pub(crate) lod_band: std::cell::Cell<Option<cardinal_core::lod::Band>>,
    /// The scene with the detail of a band: the scene's key, the band, its primitives and their parts.
    pub(crate) lod_cache: std::cell::RefCell<
        Option<(
            u64,
            cardinal_core::lod::Band,
            Rc<Vec<crate::render::scene::Prim>>,
            Rc<Vec<crate::render::scene::Part>>,
        )>,
    >,
    /// The cached view that paints the scene, replaced when the scene, the viewport or the background changes.
    pub(crate) scene_layer: Option<gpui::Entity<crate::canvas::layer::SceneLayer>>,
    /// Whether the view is being panned or zoomed, so the scene's paths are shifted and scaled rather than binned
    /// again, and the selection's outlines are kept.
    pub(crate) motion: cardinal_core::lod::Motion,
    /// The paths of the scene and of the selection shifted and scaled while the view moves.
    pub(crate) moving_paths: [Option<crate::canvas::layer::MovingPaths>; 2],
    /// Paints the scene and the selection afresh once the view stops.
    pub(crate) motion_rest: Option<gpui::Task<()>>,
    /// The lock badges and selection outlines, the key they were built for and the zoom they were sized for.
    pub(crate) selection_cache:
        std::cell::RefCell<Option<(u64, f32, Rc<Vec<crate::render::scene::Prim>>)>>,
    /// The cached view that paints them.
    pub(crate) selection_layer: Option<gpui::Entity<crate::canvas::layer::SceneLayer>>,
    /// The scene split for the move of the selection in progress, if one is.
    pub(crate) travel: Option<crate::canvas::moving::Travel>,
    /// The last validation behind the canvas's model-check badge.
    pub(crate) lint_cache: std::cell::RefCell<crate::panels::check::LintCache>,
    /// Message in the status bar, its tone and when it was set.
    pub status: Option<(Said, Tone, Instant)>,
    /// The file the status message wrote, offered to be shown in its folder while the message lasts.
    // The browser has no folder to show a written file in.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    pub(crate) status_path: Option<PathBuf>,
    /// The last failed import, export or save, shown until dismissed.
    pub(crate) failure: Option<Failure>,
    pub(crate) failure_open: bool,
    pub settings: Settings,
    pub inspector: Inspector,
    pub palette: Option<PaletteState>,
    pub find: Option<crate::canvas::FindState>,
    pub layer_rename: Option<crate::panels::layers::LayerRename>,
    /// The personal shape library, as last read from the store.
    pub library: Vec<crate::library::Item>,
    pub library_rename: Option<crate::panels::library::LibraryRename>,
    /// The list open under the format bar.
    pub(crate) format_pop: Option<crate::canvas::format_bar::ColorPop>,
    pub export_dialog: Option<crate::panels::export::ExportDialog>,
    pub connect: Option<crate::panels::connect::ConnectForm>,
    pub review: Option<Review>,
    /// The open version comparison, which takes over the window like the review.
    pub compare: Option<crate::panels::compare::Compare>,
    pub side: crate::panels::side::Side,
    /// The templates the user saved, oldest first.
    pub my_templates: Vec<crate::templates::mine::Mine>,
    /// Whether the gallery of kinds and templates is open over the editor.
    pub gallery_open: bool,
    /// The start screen tab shown, if any. Start screens open in tabs of their own, like a browser's new tabs.
    pub home: Option<u64>,
    /// The start screen tabs, by id, each with how many document tabs come before it.
    pub homes: Vec<(u64, usize)>,
    /// The drawer open beside the tool rail, if any.
    pub drawer: Option<crate::panels::drawer::Drawer>,
    /// The SQL panel shows a migration from the last marked version instead of a full script.
    pub sql_migration: bool,
    pub sql_problems_open: Option<bool>,
    /// A drag that started on the minimap is moving the view. Drags that start on the canvas (a selection band,
    /// a move) and pass over the minimap leave the view alone.
    pub minimap_drag: bool,
    /// Scroll position of the tab strip, and the tab it was last scrolled to, so a newly active tab is brought into view once.
    pub tab_scroll: (gpui::ScrollHandle, Option<usize>),
    /// Window x of the active tab in the title bar, measured each frame, where the items menu opens.
    pub project_x: std::rc::Rc<std::cell::Cell<f32>>,
    /// Window x of each document tab's left and right edges, measured each frame, where a dragged tab drops.
    pub tab_edges: std::rc::Rc<std::cell::RefCell<Vec<(f32, f32)>>>,
    /// The diagram or document the item actions menu was opened on.
    pub item_menu_target: Option<cardinal_core::project::ModelId>,
    /// Whether the window was narrower than [`NARROW_W`] at the last render; read by handlers that have no window.
    pub narrow: std::cell::Cell<bool>,
    /// The window width at the last render, for layouts computed by handlers that have no window.
    pub viewport_w: std::cell::Cell<f32>,
    /// Whether the side area was already folded away for this session because the window is narrow.
    pub narrow_folded: bool,
    /// True while a window being moved would drop its tabs into this one; the tab strip shows it.
    pub merge_hint: bool,
    pub(crate) history: history::History,
    pub pins: crate::canvas::pins::Pins,
    /// The menu open on a link port, offering what can grow there.
    pub(crate) sprout_menu: Option<crate::canvas::sprout::SproutMenu>,
    pub confirm: Option<crate::panels::confirm::Confirm>,
    /// Whether the appearance popover of the tool bar is open.
    pub appearance_open: bool,
    /// The message over the canvas, with its undo.
    pub toast: Option<crate::shell::toast::Toast>,
    /// How many toasts were shown, to tell one from the next.
    pub toast_count: u64,
    /// The content no editor reads, while the dialog that says so is open.
    pub unsupported: Option<crate::panels::unsupported::Unsupported>,
    /// The crash the previous run left, while the dialog that reports it is open.
    pub crash: Option<crate::crash::Report>,
    /// Focus anchor of the first-run setup, which takes over the window body.
    pub onboarding_focus: FocusHandle,
    /// The kit dialogs that are open, each with its opening token.
    pub(crate) modals: Vec<(
        crate::shell::modal::Modal,
        std::rc::Rc<std::cell::Cell<bool>>,
    )>,
    /// True while the settings dialog is open.
    pub settings_open: bool,
    /// Screen of the first-run setup being shown, if it is open.
    pub onboarding: Option<crate::shell::onboarding::Step>,
    /// What the first-run setup has chosen so far.
    pub onboarding_setup: crate::shell::onboarding::Setup,
    /// The document the setup just opened, while its empty state still offers the way back.
    pub arrival: Option<u64>,
    /// When the setup first opened a diagram this session; its drawing rises into place only then.
    pub arrival_at: Option<web_time::Instant>,
    /// Recent file whose actions menu is open on the start screen.
    pub recent_menu: Option<PathBuf>,
    /// The dialog that names a workspace, while it is open.
    pub space_dialog: Option<spaces::SpaceDialog>,
    /// The workspace search, while it is open.
    pub space_search: Option<spaces::SpaceSearch>,
    /// Where the update flow stands; shown in the about dialog.
    pub update: crate::update::State,
    /// The popover of this build's release notes and the older releases opened on the About page.
    pub notes: crate::panels::about::notes::NotesView,
    /// Page shown in the settings dialog.
    pub settings_page: crate::panels::settings::Page,
    /// Focus anchor of the settings sidebar, which the arrow keys step through.
    pub settings_focus: FocusHandle,
    /// The credit whose license text is open on the credits page.
    pub settings_credit: Option<&'static str>,
    pub app_menu: Option<crate::shell::appmenu::OpenMenu>,
    /// The menu that closed last and when, so a click on its button right after is not read as opening it again.
    pub(crate) menu_closed: Option<(crate::shell::appmenu::Which, Instant)>,
    /// Window position where the canvas context menu was opened, used to place inserted elements.
    pub menu_at: (f32, f32),
    /// The locked element the canvas context menu was opened on, which offers only unlocking.
    pub menu_locked: Option<cardinal_core::ElementId>,
    pub theme: Theme,
    pub panes: crate::panels::side::Panes,
    /// The paper editor's text box, layout and menus.
    pub paper: crate::paper::PaperState,
    /// The slide editor's selection, text boxes and the show.
    pub slides: crate::slides::SlidesState,
    /// Number of autosaved documents found at startup and not yet recovered.
    pub recovered: usize,
    /// What the start screen shows: the destination, its filters, its search box and the open preview.
    pub start: crate::shell::start::StartState,
    /// When the last autosave ran, for the status bar.
    pub last_autosave: Option<Instant>,
    /// The file write of each document that has one running or waiting, by document id.
    #[cfg(not(target_family = "wasm"))]
    saving: std::collections::HashMap<u64, saving::SaveSlot>,
    /// Documents whose autosave copy is being written.
    #[cfg(not(target_family = "wasm"))]
    autosaving: std::collections::HashSet<u64>,
    #[cfg(not(target_family = "wasm"))]
    flight: std::sync::Arc<saving::Flight>,
    /// Last copied payload, used as a fallback when the system clipboard cannot be read.
    pub clipboard_cache: Option<String>,
    /// Last view key rendered, so switching screens cancels any in-progress drag.
    last_view: Option<ViewKey>,
    #[cfg(target_family = "wasm")]
    host: Option<host::Host>,
    pub _subs: Vec<Subscription>,
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Window width below which the rail stays on icons and the side area floats over the canvas.
pub const NARROW_W: f32 = 720.0;

/// Prefix that marks clipboard text as serialized Cardinal elements.
pub const CLIP_MARK: &str = "cardinal-elements:";

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("render");
        #[cfg(feature = "perf")]
        crate::perf::draw::began();
        crate::devmeter::began(cx);
        self.track_place();
        #[cfg(not(target_family = "wasm"))]
        self.snapshot_for_crash();
        if let Some(doc) = self.doc() {
            crate::render::services::use_project_icons(doc.id, doc.rev, &doc.project_ref().icons);
        }
        let view = self.view_key();
        if self
            .last_view
            .replace(view.clone())
            .is_some_and(|prev| prev != view)
        {
            self.cancel_drag(window, cx);
        }
        let tokens = self.tokens();
        let viewport_w = f32::from(window.viewport_size().width);
        let narrow = viewport_w < NARROW_W;
        self.narrow.set(narrow);
        self.viewport_w.set(viewport_w);
        if narrow && !self.narrow_folded {
            self.narrow_folded = true;
            self.settings.side_hidden = true;
        }
        if !self.close_queue.is_empty() {
            self.close_queued(window, cx);
        }
        self.step_glide(window);
        if self.focus_canvas_pending
            && self.app_menu.is_none()
            && self.review.is_none()
            && self.compare.is_none()
            && self.palette.is_none()
            && !self.any_modal_open()
            && !self.docs.is_empty()
        {
            self.focus_canvas_pending = false;
            if self.paper_is_open() {
                self.paper.focus.focus(window, cx);
            } else if self.slides_open() {
                self.slides.focus.focus(window, cx);
            } else {
                self.canvas_focus.focus(window, cx);
            }
        }
        self.inspector.sync(
            self.active.and_then(|i| self.docs.get(i)),
            &tokens,
            window,
            cx,
        );
        let body = match self.screen() {
            Screen::Review => self.render_review(&tokens, window, cx).into_any_element(),
            Screen::Compare => self.render_compare(&tokens, window, cx).into_any_element(),
            Screen::Start => self.render_start(&tokens, window, cx).into_any_element(),
            Screen::Editor => {
                let slides = self.slides_open();
                let paper = self.paper_is_open() || slides;
                let main = if slides {
                    self.render_slides(&tokens, window, cx)
                } else if paper {
                    self.render_paper(&tokens, window, cx)
                } else {
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .relative()
                        .flex()
                        .child(self.render_canvas(&tokens, window, cx))
                        .when(self.settings.floating_tools, |d| {
                            d.child(self.render_toolbar(&tokens, cx))
                        })
                        .children(self.render_find(&tokens, cx))
                        .into_any_element()
                };
                let canvas = div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(main)
                    .into_any_element();
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h(px(0.0))
                    .when(
                        self.rail_has_tools() && !self.settings.floating_tools,
                        |area| area.child(self.render_rail(&tokens, cx)),
                    )
                    .children(self.render_project_column(&tokens, cx))
                    .when(!paper, |area| {
                        area.children(self.render_drawer(&tokens, cx))
                    })
                    .children(self.render_side(canvas, &tokens, window, cx))
                    .children(self.render_project_overlay(&tokens, cx))
                    .into_any_element()
            }
        };
        // The kit's dialogs live outside this view, so shortcuts cannot reach it while one is open. The setup is
        // drawn in this view and switches them off itself.
        let modal = self.onboarding.is_some();
        if modal && !self.onboarding_focus.contains_focused(window, cx) {
            self.onboarding_focus.focus(window, cx);
        }
        self.open_pending_unsupported(window, cx);
        self.open_pending_crash(window, cx);
        let root = div()
            .id("workspace")
            .when(!modal && self.app_menu.is_none(), |d| {
                d.key_context("Workspace")
            })
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if this.insert_menu_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _, _, cx| this.go_back(cx)),
            )
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|this, _, _, cx| this.go_forward(cx)),
            )
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, window, cx| {
                    let at = window.mouse_position();
                    let on_canvas = this.canvas_bounds.get().contains(&at) && this.doc().is_some();
                    let at = on_canvas.then(|| this.to_diagram(at));
                    this.drop_files(paths, at, cx)
                }),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(tokens.chrome)
            .text_color(tokens.text)
            .font_family(UI_FONT)
            .text_size(ui::text_size(ui::TextRole::Body));
        let root = root.when(self.tab_drag.is_some(), |d| {
            d.child(tabs::drag_watcher(cx.entity().downgrade()))
        });
        let meter = crate::devmeter::overlay(
            self.settings.frame_meter,
            &tokens,
            self.active.is_some() && !self.home_tab() && self.onboarding.is_none(),
            self.minimap_shown() && !self.paper_is_open() && !self.slides_open(),
            self.canvas_bounds.get(),
            window.viewport_size(),
            cx,
        );
        if let Some(show) = self.render_show(&tokens, window, cx) {
            return actions::wire(root, cx).child(show).children(meter);
        }
        let root = actions::wire(root, cx)
            .child(self.render_titlebar(&tokens, window, cx))
            .child(match self.onboarding {
                Some(step) => self
                    .render_onboarding(step, &tokens, window, cx)
                    .into_any_element(),
                None => body,
            })
            .when(
                // A file that fails to open from the start screen still needs somewhere to say so.
                (self.active.is_some() && !self.home_tab() || self.failure.is_some())
                    && self.onboarding.is_none(),
                |d| d.child(self.render_status(&tokens, cx)),
            )
            .when(self.app_menu.is_some(), |d| d.child(self.render_app_menu()))
            .children(self.render_notes_popover(&tokens, window, cx))
            .children(self.render_toast(&tokens, window, cx))
            .children(meter);
        #[cfg(feature = "perf")]
        crate::perf::draw::built();
        #[cfg(feature = "perf")]
        let root = root.child(crate::perf::draw::marker());
        root
    }
}

/// Resolved theme: the user's choice and the tokens computed from it.
pub struct Theme {
    pub appearance: crate::themes::Appearance,
    pub tokens: Tokens,
}

/// Whether the OS currently uses a dark appearance.
pub(crate) fn os_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
    )
}

/// Whether the first-run onboarding covers the window.
/// The editor embedded in a host page (`?host=1`) does not start it: the host owns the preferences, and the setup opens
/// only when the host's copy arrives saying it never ran. A browser tab opens straight on the start screen; only the
/// installed app runs it, the way an installed desktop app does.
fn show_onboarding(settings: &Settings) -> bool {
    #[cfg(target_family = "wasm")]
    if crate::web::bridge::hosted() || !crate::web::installed() {
        return false;
    }
    !settings.onboarded
}

impl Workspace {
    /// Builds the workspace for a new window.
    /// Loads settings and language, applies the theme, opens `files`, starts the autosave timer and registers the window for tab drops.
    pub fn new(window: &mut Window, cx: &mut Context<Self>, files: Vec<PathBuf>) -> Self {
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("window");
        let mut settings = Settings::load();
        settings.side_hidden = true;
        let library = crate::library::load(settings.space_dir());
        let my_templates = crate::templates::mine::load(settings.space_dir());
        let space_error = settings.open_space(cardinal_i18n::tr!("workspace.space_default_name"));
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("settings");
        let first_run =
            show_onboarding(&settings).then_some(crate::shell::onboarding::Step::Welcome);
        crate::ui::set_language(
            settings
                .language
                .as_deref()
                .unwrap_or_else(|| cardinal_i18n::system_language()),
        );
        let appearance = crate::themes::Appearance::from_settings(&settings);
        let tokens = appearance.resolve_with(os_dark(window), &settings.accessibility);
        theme::apply(&tokens, &settings.accessibility, cx);
        let theme = Theme { appearance, tokens };
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("theme");
        let inspector = Inspector::new(window, cx);
        let panes = crate::panels::side::Panes::new(window, cx);
        let paper = crate::paper::PaperState::new(window, cx);
        let slides = crate::slides::SlidesState::new(window, cx);
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("views");
        let recovered = io::recoverable().len();
        let start = crate::shell::start::StartState::new(window, cx);
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("home");
        let mut ws = Self {
            docs: Vec::new(),
            active: None,
            next_id: tabs::id_base(),
            tool: Tool::Select,
            sticky_tool: false,
            drag: Drag::None,
            guides: Vec::new(),
            focus_canvas_pending: true,
            close_queue: Vec::new(),
            rail_scroll: gpui::ScrollHandle::new(),
            glide: (0.0, 0.0, None),
            tab_drag: None,
            hover: None,
            hover_handle: None,
            cropping: None,
            port_owner: None,
            over_port: false,
            hover_pending: None,
            #[cfg(feature = "perf")]
            hover_spent: std::time::Duration::ZERO,
            over_link: false,
            space_down: false,
            focus: cx.focus_handle(),
            canvas_focus: cx.focus_handle(),
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            format_bar_width: Rc::new(Cell::new(0.0)),
            scene_cache: Default::default(),
            lod_band: Default::default(),
            lod_cache: Default::default(),
            scene_layer: None,
            motion: Default::default(),
            moving_paths: Default::default(),
            motion_rest: None,
            selection_cache: Default::default(),
            selection_layer: None,
            travel: None,
            lint_cache: Default::default(),
            status: None,
            status_path: None,
            failure: None,
            failure_open: false,
            settings,
            inspector,
            palette: None,
            find: None,
            layer_rename: None,
            library,
            library_rename: None,
            format_pop: None,
            export_dialog: None,
            connect: None,
            drawer: None,
            my_templates,
            gallery_open: false,
            home: None,
            homes: Vec::new(),
            minimap_drag: false,
            merge_hint: false,
            history: history::History::default(),
            project_x: std::rc::Rc::new(std::cell::Cell::new(200.0)),
            tab_edges: std::rc::Rc::default(),
            tab_scroll: (gpui::ScrollHandle::new(), None),
            item_menu_target: None,
            narrow: std::cell::Cell::new(false),
            viewport_w: std::cell::Cell::new(0.0),
            narrow_folded: false,
            pins: Default::default(),
            sprout_menu: None,
            confirm: None,
            appearance_open: false,
            toast: None,
            toast_count: 0,
            unsupported: None,
            // Tests build many workspaces in parallel; none of them may take a report a test holds.
            crash: if cfg!(test) {
                None
            } else {
                crate::crash::claim()
            },
            onboarding_focus: cx.focus_handle(),
            modals: Vec::new(),
            settings_open: false,
            onboarding: first_run,
            onboarding_setup: Default::default(),
            arrival: None,
            arrival_at: None,
            recent_menu: None,
            space_dialog: None,
            space_search: None,
            update: Default::default(),
            notes: Default::default(),
            settings_page: Default::default(),
            settings_focus: cx.focus_handle(),
            settings_credit: None,
            app_menu: None,
            menu_closed: None,
            menu_at: (0.0, 0.0),
            menu_locked: None,
            theme,
            review: None,
            compare: None,
            side: Default::default(),
            sql_migration: false,
            sql_problems_open: None,
            panes,
            paper,
            slides,
            recovered,
            start,
            last_autosave: None,
            #[cfg(not(target_family = "wasm"))]
            saving: std::collections::HashMap::new(),
            #[cfg(not(target_family = "wasm"))]
            autosaving: std::collections::HashSet::new(),
            #[cfg(not(target_family = "wasm"))]
            flight: std::sync::Arc::default(),
            clipboard_cache: None,
            last_view: None,
            #[cfg(target_family = "wasm")]
            host: crate::web::bridge::hosted().then(host::Host::default),
            _subs: Vec::new(),
        };
        #[cfg(target_family = "wasm")]
        ws.start_host(window, cx);
        for file in files {
            ws.open_path(&file, cx);
        }
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("files");
        cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let Ok(due) = this.update(cx, |this, cx| {
                    let settings = &this.settings;
                    // Not mid-gesture: writing the project on the UI thread would stall the drag.
                    let due = !settings.autosave_off
                        && matches!(this.drag, Drag::None)
                        && last.elapsed()
                            >= Duration::from_secs(settings.autosave_interval().into());
                    if due {
                        this.autosave_tick(cx);
                    }
                    due
                }) else {
                    break;
                };
                if due {
                    last = Instant::now();
                }
            }
        })
        .detach();
        // Renders take the snapshots as edits land; this catches the edit a render skipped as too recent.
        #[cfg(not(target_family = "wasm"))]
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(crate::crash::SNAPSHOT_EVERY)
                .await;
            if this
                .update(cx, |this, _| this.snapshot_for_crash())
                .is_err()
            {
                break;
            }
        })
        .detach();
        #[cfg(not(target_family = "wasm"))]
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(reload::TICK).await;
            if this.update(cx, |this, cx| this.watch_tick(cx)).is_err() {
                break;
            }
        })
        .detach();
        let follow = cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme.appearance.mode == crate::themes::Mode::System {
                let appearance = this.theme.appearance.clone();
                this.set_appearance(appearance, window, cx);
            }
        });
        ws._subs.push(follow);
        // The key-up of Space never reaches the canvas once it loses focus, so pan mode is dropped here.
        let blur = cx.on_blur(&ws.canvas_focus, window, |this, _, cx| {
            this.space_down = false;
            cx.notify();
        });
        ws._subs.push(blur);
        let inactive = cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.space_down = false;
                #[cfg(not(target_family = "wasm"))]
                this.write_back_tick(true, cx);
                cx.notify();
            }
        });
        ws._subs.push(inactive);
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            if let Some(ws) = weak.upgrade() {
                ws.update(cx, |ws, _| ws.on_quit());
            }
            true
        });
        tabs::register(window, cx.entity().downgrade(), cx);
        ws.arrive_notes();
        ws.focus.focus(window, cx);
        if let Some(error) = space_error {
            ws.say(error.to_string(), Tone::Error);
        }
        ws
    }

    /// The resolved design tokens for the current theme.
    pub fn tokens(&self) -> Tokens {
        self.theme.tokens
    }

    /// The document on screen, if any. None while a start tab is shown, so commands never reach the document
    /// hidden behind it.
    pub fn doc(&self) -> Option<&Document> {
        self.active
            .filter(|_| self.home.is_none())
            .and_then(|i| self.docs.get(i))
    }
    /// The document on screen, mutably.
    pub fn doc_mut(&mut self) -> Option<&mut Document> {
        self.active
            .filter(|_| self.home.is_none())
            .and_then(|i| self.docs.get_mut(i))
    }

    /// Clears the status message if it is a plain hint, keeping successes and errors.
    pub fn clear_hint(&mut self) {
        if matches!(self.status, Some((_, Tone::Info, _))) {
            self.status = None;
        }
    }

    /// After placing something with a tool, goes back to Select and drops the tool's hint, unless Ctrl keeps the tool.
    pub fn tool_done(&mut self, ctrl: bool) {
        if !ctrl {
            self.tool = crate::tools::Tool::Select;
            self.clear_hint();
        }
    }

    /// Shows `msg` in the status bar.
    pub fn say(&mut self, msg: impl Into<Said>, tone: Tone) {
        self.status = Some((msg.into(), tone, Instant::now()));
        self.status_path = None;
    }

    /// Like [`Workspace::say`] for a file that was written, which the status bar offers to show in its folder.
    pub(crate) fn say_written(&mut self, path: PathBuf, msg: impl Into<Said>, tone: Tone) {
        self.say(msg, tone);
        self.status_path = Some(path);
    }

    /// Reports a failed import, export or save. It stays until dismissed or replaced by a later failure.
    pub(crate) fn fail(&mut self, message: impl Into<Said>, path: Option<PathBuf>) {
        self.status = None;
        self.failure = Some(Failure {
            message: message.into(),
            path,
        });
        self.failure_open = false;
    }

    #[cfg(not(target_family = "wasm"))]
    /// Runs `read` on the file at `path`, so a failure it reports without a path of its own points there.
    pub(crate) fn reading(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
        read: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        let previous = self.failure.take();
        read(self, cx);
        match &mut self.failure {
            Some(failure) => {
                failure.path.get_or_insert(path);
            }
            None => self.failure = previous,
        }
    }

    pub(crate) fn dismiss_failure(&mut self, cx: &mut Context<Self>) {
        self.failure = None;
        self.failure_open = false;
        cx.notify();
    }

    /// The status message to show now: none once it has expired, or when it is plain text in another language.
    pub fn status_shown(&self) -> Option<(String, Tone)> {
        let (said, tone, at) = self.status.as_ref()?;
        let ttl = if *tone == Tone::Error {
            STATUS_ERROR_TTL
        } else {
            STATUS_TTL
        };
        if at.elapsed() >= ttl {
            return None;
        }
        Some((said.text()?, *tone))
    }
}

/// Which top-level view fills the window below the title bar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// The conversion review takes over the whole window.
    Review,
    /// So does the version comparison.
    Compare,
    /// No document is open.
    Start,
    Editor,
}

/// What identifies the active screen, document mode and drag-bearing panels for cancelling drags on switch.
#[derive(Clone, PartialEq, Eq)]
struct ViewKey {
    screen: Screen,
    onboarding: bool,
    doc: Option<u64>,
    paper: Option<cardinal_core::project::ModelId>,
    presentation: Option<cardinal_core::project::ModelId>,
    side_open: bool,
    drawer: Option<crate::panels::drawer::Drawer>,
    project_open: bool,
}

impl Workspace {
    /// Whether the editor of the active document fills the window, rather than the start screen or a review.
    pub(crate) fn editor_shown(&self) -> bool {
        self.screen() == Screen::Editor
    }

    fn screen(&self) -> Screen {
        if self.review.is_some() {
            return Screen::Review;
        }
        if self.compare.is_some() {
            return Screen::Compare;
        }
        if self.docs.is_empty() || self.home_tab() {
            return Screen::Start;
        }
        Screen::Editor
    }

    fn view_key(&self) -> ViewKey {
        let doc = self.doc();
        ViewKey {
            screen: self.screen(),
            onboarding: self.onboarding.is_some(),
            doc: doc.map(|d| d.id),
            paper: doc.and_then(|d| d.active_paper.clone()),
            presentation: doc.and_then(|d| d.active_presentation.clone()),
            side_open: !self.settings.side_hidden,
            drawer: self.drawer,
            project_open: self.settings.project_panel != crate::settings::ProjectPanel::Closed,
        }
    }

    /// Cancels any canvas, panel or GPUI drag currently in progress. A move that already changed the diagram is
    /// finished as if the button were released. Returns whether there was a drag to cancel.
    pub(crate) fn cancel_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut stopped = self.finish_recorded_move();
        stopped |= self.clear_drag_state();
        stopped |= cx.stop_active_drag(window);
        stopped
    }

    /// Finishes and ends the canvas move in progress when it already changed the active diagram, as releasing the
    /// button would. Called before anything replaces the active diagram, which would drop the move unfinished.
    /// Returns whether there was one.
    pub(crate) fn finish_recorded_move(&mut self) -> bool {
        if !matches!(self.drag, Drag::Move { recorded: true, .. }) {
            return false;
        }
        self.finish_move();
        self.drag = Drag::None;
        self.guides.clear();
        true
    }

    /// Forgets every drag the workspace tracks without finishing it. Returns whether one was in progress.
    pub(crate) fn clear_drag_state(&mut self) -> bool {
        let mut stopped = !matches!(std::mem::replace(&mut self.drag, Drag::None), Drag::None);
        stopped |= std::mem::take(&mut self.minimap_drag);
        stopped |= self.tab_drag.take().is_some();
        stopped |= self.slides.dragging.take().is_some();
        stopped |= self.slides.drop_at.take().is_some();
        if let Some(cropping) = self.slides.cropping.as_mut() {
            stopped |= cropping.drag.take().is_some();
        }
        self.guides.clear();
        stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_shows_only_until_settings_say_onboarded() {
        let mut settings = Settings::default();
        assert!(show_onboarding(&settings));
        settings.onboarded = true;
        assert!(!show_onboarding(&settings));
    }

    #[gpui::test]
    fn cancelling_a_recorded_move_keeps_the_nodes_where_they_were_put(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::shell::modal::tests::{settle, window};
        use cardinal_core::{Diagram, DiagramKind};
        let (cx, workspace) = window(cx);
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                let id = this.new_doc_id();
                this.add_doc(
                    Document::new(id, Diagram::new(DiagramKind::MindMap, "Map")),
                    cx,
                );
            })
        });
        settle(cx);
        let placed = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, _| {
                this.doc()
                    .is_some_and(|d| cardinal_core::extra::manual_layout(&d.diagram.extra))
            })
        };
        assert!(!placed(cx));
        workspace.update(cx, |this, _| {
            this.drag = Drag::Move {
                start: cardinal_core::Point::default(),
                moved: cardinal_core::Point::default(),
                recorded: true,
                then_pick: None,
            };
        });
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                assert!(this.cancel_drag(window, cx));
            })
        });
        assert!(placed(cx));
    }

    #[gpui::test]
    fn switching_models_during_a_recorded_move_finishes_it_on_the_moved_model(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::shell::modal::tests::{settle, window};
        use cardinal_core::{Diagram, DiagramKind};
        let (cx, workspace) = window(cx);
        let (first, second) = cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                let id = this.new_doc_id();
                this.add_doc(
                    Document::new(id, Diagram::new(DiagramKind::MindMap, "First")),
                    cx,
                );
                let doc = this.doc_mut().expect("a document is open");
                let first = doc.active_model.clone();
                let second = doc.add_model(Diagram::new(DiagramKind::MindMap, "Second"));
                (first, second)
            })
        });
        settle(cx);
        workspace.update(cx, |this, _| {
            this.drag = Drag::Move {
                start: cardinal_core::Point::default(),
                moved: cardinal_core::Point::default(),
                recorded: true,
                then_pick: None,
            };
        });
        workspace.update(cx, |this, cx| this.switch_model(&first, cx));
        let (placed, dragging) = workspace.read_with(cx, |this, _| {
            let doc = this.doc().expect("a document is open");
            let moved = doc.project_ref().model(&second).expect("the second model");
            (
                cardinal_core::extra::manual_layout(&moved.diagram.extra),
                !matches!(this.drag, Drag::None),
            )
        });
        assert!(placed);
        assert!(!dragging);
    }

    #[gpui::test]
    fn closing_the_others_keeps_the_active_project_and_closing_all_asks_about_unsaved_ones(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::commands::Cmd;
        use crate::shell::modal::tests::{settle, window};
        use cardinal_core::DiagramKind;
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                for _ in 0..3 {
                    this.run_cmd(Cmd::New(DiagramKind::Flowchart), window, cx);
                }
            })
        });
        settle(cx);
        let (count, active) = workspace.read_with(cx, |this, _| {
            (this.docs.len(), this.doc().map(|doc| doc.id))
        });
        assert_eq!(count, 3);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.run_cmd(Cmd::CloseOthers, window, cx))
        });
        settle(cx);
        let ids: Vec<u64> =
            workspace.read_with(cx, |this, _| this.docs.iter().map(|d| d.id).collect());
        assert_eq!(ids, active.into_iter().collect::<Vec<_>>());
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.run_cmd(Cmd::New(DiagramKind::Flowchart), window, cx);
                for doc in &mut this.docs {
                    doc.dirty = true;
                }
                this.run_cmd(Cmd::CloseAll, window, cx);
            })
        });
        settle(cx);
        let (count, asking) =
            workspace.read_with(cx, |this, _| (this.docs.len(), this.any_modal_open()));
        assert_eq!(count, 2);
        assert!(asking);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.answer(Some(0), window, cx)));
        settle(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.answer(Some(0), window, cx)));
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.docs.is_empty()));
    }

    #[gpui::test]
    fn switching_screen_mid_drag_cancels_the_active_drag(cx: &mut gpui::TestAppContext) {
        use crate::commands::Cmd;
        use crate::shell::modal::tests::{settle, window};
        use cardinal_core::presentation::SlideLayout;
        use cardinal_core::DiagramKind;
        let (cx, workspace) = window(cx);
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                this.open_blank(DiagramKind::Flowchart, cx);
                this.add_presentation(cx);
                this.add_slide(SlideLayout::Blank, cx);
            })
        });
        settle(cx);
        let first = cx
            .debug_bounds("slide-thumb-0")
            .expect("first slide thumbnail drawn");
        let second = cx
            .debug_bounds("slide-thumb-1")
            .expect("second slide thumbnail drawn");
        let from = first.center();
        let to = gpui::point(from.x, (from.y + second.center().y) * 0.5);
        cx.simulate_mouse_down(from, gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.simulate_mouse_move(to, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert!(cx.read(|cx| cx.has_active_drag()));
        assert!(workspace.read_with(cx, |this, _| this.slides.dragging.is_some()));

        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.run_cmd(Cmd::Home, window, cx))
        });
        settle(cx);
        assert!(!cx.read(|cx| cx.has_active_drag()));
        assert!(
            workspace.read_with(cx, |this, _| this.slides.dragging.is_none()
                && this.slides.drop_at.is_none()
                && matches!(this.drag, Drag::None)
                && !this.minimap_drag
                && this.tab_drag.is_none())
        );
    }

    #[test]
    fn a_said_message_is_drawn_afresh_and_plain_text_only_in_its_language() {
        let shown = std::cell::Cell::new(0);
        let live = Said::live(move || {
            shown.set(shown.get() + 1);
            format!("drawn {}", shown.get())
        });
        assert_eq!(live.text().as_deref(), Some("drawn 1"));
        assert_eq!(live.text().as_deref(), Some("drawn 2"));
        let here = Said::from("saved");
        assert_eq!(here.text().as_deref(), Some("saved"));
        let elsewhere = Said::Text {
            text: "salvo".into(),
            language: "xx",
        };
        assert_eq!(elsewhere.text(), None);
    }

    #[gpui::test]
    fn status_messages_expire_and_errors_stay_a_while_longer(cx: &mut gpui::TestAppContext) {
        use crate::shell::modal::tests::window;
        let (cx, workspace) = window(cx);
        let ago = |seconds| Instant::now() - std::time::Duration::from_secs(seconds);
        workspace.update(cx, |this, _| {
            this.status = Some((Said::from("done"), Tone::Ok, ago(2)));
            assert_eq!(
                this.status_shown().map(|(text, _)| text).as_deref(),
                Some("done")
            );
            this.status = Some((Said::from("done"), Tone::Ok, ago(9)));
            assert!(this.status_shown().is_none());
            this.status = Some((Said::from("failed"), Tone::Error, ago(9)));
            assert_eq!(
                this.status_shown().map(|(text, _)| text).as_deref(),
                Some("failed")
            );
            this.status = Some((Said::from("failed"), Tone::Error, ago(21)));
            assert!(this.status_shown().is_none());
        });
    }

    #[gpui::test]
    fn a_failure_stays_through_later_messages_until_dismissed(cx: &mut gpui::TestAppContext) {
        use crate::shell::modal::tests::window;
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| {
            this.fail("no access", None);
            this.say("done", Tone::Ok);
            this.activate(None, cx);
            assert!(this.failure.is_some());
            this.reading(PathBuf::from("a.sql"), cx, |_, _| {});
            assert!(this.failure.as_ref().is_some_and(|f| f.path.is_none()));
            this.reading(PathBuf::from("b.sql"), cx, |this, _| this.fail("bad", None));
            assert_eq!(
                this.failure.as_ref().and_then(|f| f.path.clone()),
                Some(PathBuf::from("b.sql"))
            );
            this.dismiss_failure(cx);
            assert!(this.failure.is_none());
        });
    }
}

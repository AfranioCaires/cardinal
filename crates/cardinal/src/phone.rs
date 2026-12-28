//! The phone app: a root view of its own for small touch screens, with screens drawn for a finger instead of the
//! desktop window squeezed onto a phone.
//!
//! It shares the model, [`crate::doc::Document`], the drawing ([`crate::canvas::surface`]), the theme and the kit
//! pieces with the desktop and nothing of the desktop's screens. Desktop code never asks whether it runs on a phone:
//! what both apps need moves into a shared piece instead (see `.claude/rules/phone.md`).

/// The page that recedes behind an open sheet.
mod backdrop;
/// The canvas screen: one document full screen, moved and zoomed with the fingers.
mod board;
/// The phone's own files, kept in the app's storage.
mod files;
/// The fingers on the page, read from the browser's pointer events: the engine recognizes no pinch on the web and
/// locks a pan to one axis.
#[cfg(target_family = "wasm")]
mod fingers;
/// The sheet a long press on a shape opens.
mod hold;
/// The start screen: the files and the way to make a new one.
mod home;
/// Where a shape draws its text, for the field to type it.
mod label;
/// The type, sizes and controls of the phone's screens.
mod look;
/// Renaming, duplicating and deleting a stored file.
mod manage;
/// The phone's settings.
mod preferences;
/// A presentation shown slide by slide.
mod presenting;
/// The sheet of properties of the selection.
mod props;
/// A document read page by page.
mod reader;
/// The sizes, colours and shadows of the phone's boards.
mod scale;
/// The sheet that rises from the bottom, shared by every sheet of the app.
mod sheet;
/// The bar of tools under the canvas.
mod toolbar;

use std::cell::RefCell;
use std::collections::HashMap;

use cardinal_core::presentation::{self, Presentation, SlideLayout};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, App, AppContext, Context, Edges, Entity, Pixels, Window};

use crate::doc::Document;
use crate::settings::Settings;
use crate::theme::Tokens;
use crate::ui;

pub(crate) use board::Board;

/// The side of the area a finger taps.
pub(crate) const TAP: f32 = crate::theme::tokens::Control::Touch.height();
/// The height of a screen's top bar, the same on every screen so the title stays put when one opens another.
pub(crate) const BAR: f32 = TAP + 8.0;

/// What covers each edge of the screen: the notch, the home indicator and the open keyboard.
fn insets(window: &Window) -> Edges<Pixels> {
    let size = window.viewport_size();
    // The browser reports its keyboard only as a smaller visible area, never as an inset.
    let visible = window.fully_visible_bounds();
    Edges {
        top: visible.top(),
        right: (size.width - visible.right()).max(px(0.0)),
        bottom: (size.height - visible.bottom()).max(px(0.0)),
        left: visible.left(),
    }
}

/// Whether this page should open the phone app instead of the desktop one.
///
/// `?ui=phone` and `?ui=desktop` in the address decide; otherwise a touch screen whose short side is under 600 px
/// (phones, not tablets) gets the phone app.
#[cfg(target_family = "wasm")]
pub(crate) fn wanted() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let search = window.location().search().unwrap_or_default();
    for pair in search.trim_start_matches('?').split('&') {
        match pair {
            "ui=phone" => return true,
            "ui=desktop" => return false,
            _ => {}
        }
    }
    let coarse = window
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());
    let (Ok(w), Ok(h)) = (window.inner_width(), window.inner_height()) else {
        return false;
    };
    let short = w.as_f64().unwrap_or(0.0).min(h.as_f64().unwrap_or(0.0));
    coarse && short > 0.0 && short < 600.0
}

/// What the phone app shows.
#[derive(Clone)]
enum Screen {
    Home,
    Board(Entity<Board>),
    Reader(Entity<reader::Reader>),
    Presenting(Entity<presenting::Presenting>),
    Settings(preferences::Page),
}

/// Where leaving a presentation goes back to.
#[derive(Clone)]
enum Origin {
    Files,
    Board,
    /// The reader that lent its document, and the paper it had open.
    Reader(Entity<reader::Reader>, ModelId),
}

/// Something that went wrong, as the start screen shows it.
struct Failure {
    title: String,
    detail: String,
}

/// How long a screen takes to come in.
const SCREEN_ARRIVAL: std::time::Duration = std::time::Duration::from_millis(300);
/// How long the start screen shows its placeholders before the files are read: two frames, so they are painted.
const FIRST_PAINT: std::time::Duration = std::time::Duration::from_millis(34);
/// How far, in pixels, a screen slides as it comes in: enough to say which way the app went, not a whole page.
const SCREEN_TRAVEL: f32 = 32.0;
/// How much of a screen shows on its first frame: from nothing, the change reads as a blink.
const SCREEN_FIRST_OPACITY: f32 = 0.4;

/// Root view of the phone app.
pub(crate) struct Phone {
    settings: Settings,
    tokens: Tokens,
    screen: Screen,
    /// The stored documents, the last changed first, without the one on the canvas.
    docs: Vec<Document>,
    /// When each stored document last changed, in Unix seconds.
    edited: HashMap<u64, u64>,
    /// The room the stored documents take, in the characters the browser counts.
    used: usize,
    /// The pictures of the documents in the list, in the colors of the theme shown.
    pictures: RefCell<HashMap<u64, crate::starters::Thumbnail>>,
    /// Whether the stored documents are still being read, on the app's first frames.
    loading: bool,
    next_id: u64,
    /// Whether the sheet of kinds to start a new diagram from is open.
    new_sheet: Option<sheet::Drawer>,
    /// The sheet of new diagrams lists every kind instead of the common ones.
    new_all: bool,
    /// Why the last file picked could not be opened, or the last document left could not be stored.
    failure: Option<Failure>,
    /// The words the list of files is narrowed to.
    search: Entity<gpui_component::input::InputState>,
    /// Whether the list is in the order of the names rather than the last changed first.
    by_name: bool,
    /// The file whose actions are open over the list.
    managing: Option<manage::Managed>,
    /// When the screen shown came in, and from which side: 1 for a screen opened, -1 for one gone back to.
    arrived: Option<(web_time::Instant, f32)>,
    _activation: gpui::Subscription,
    _search: gpui::Subscription,
}

impl Phone {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        crate::ui::set_language(
            settings
                .language
                .as_deref()
                .unwrap_or_else(|| cardinal_i18n::system_language()),
        );
        let appearance = crate::themes::Appearance::from_settings(&settings);
        let tokens =
            appearance.resolve_with(crate::workspace::os_dark(window), &settings.accessibility);
        look::apply(&tokens, &settings.accessibility, cx);
        let loading = files::any();
        if loading {
            // Reading every file takes a moment on a phone; the list's placeholders are painted first.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FIRST_PAINT).await;
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| {
                        this.reload();
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        let next_id = files::largest_id();
        // Another tab of the app may have changed the files while this one was in the background.
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() && !this.loading && matches!(this.screen, Screen::Home) {
                this.reload();
                cx.notify();
            }
        });
        let search = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx).placeholder(tr!("phone.search"))
        });
        let search_changed = cx.subscribe(
            &search,
            |_, _, event: &gpui_component::input::InputEvent, cx| {
                if matches!(event, gpui_component::input::InputEvent::Change) {
                    cx.notify();
                }
            },
        );
        Self {
            settings,
            tokens,
            screen: Screen::Home,
            docs: Vec::new(),
            edited: HashMap::new(),
            used: 0,
            pictures: RefCell::default(),
            loading,
            next_id,
            new_sheet: None,
            new_all: false,
            failure: None,
            search,
            by_name: false,
            managing: None,
            arrived: None,
            _activation: activation,
            _search: search_changed,
        }
    }

    /// Reads the stored files again.
    fn reload(&mut self) {
        let shelf = files::load();
        self.docs = shelf.docs;
        self.edited = shelf.edited;
        self.used = shelf.used;
        self.pictures.borrow_mut().clear();
        self.loading = false;
    }

    /// A number no stored file has, even one another tab of the app stored after this one loaded.
    fn next_id(&mut self) -> u64 {
        self.next_id = self.next_id.max(files::largest_id()) + 1;
        self.next_id
    }

    /// Starts a blank diagram of `kind` and opens it.
    fn start(&mut self, kind: DiagramKind, cx: &mut Context<Self>) {
        let number = self.docs.iter().filter(|d| d.diagram.kind == kind).count() + 1;
        let id = self.next_id();
        let mut doc = Document::blank(id, kind, number);
        doc.rename(new_name(&self.docs, home::short_label(kind)));
        self.new_sheet = None;
        self.new_all = false;
        self.failure = Self::store(&doc).err();
        self.open(doc, cx);
    }

    /// Starts a document from the blank page and opens it.
    fn start_paper(&mut self, cx: &mut Context<Self>) {
        let Some(template) = crate::paper::find_template(crate::paper::BLANK_TEMPLATE) else {
            return;
        };
        let name = tr!("paper.untitled").to_string();
        let mut project = Project::new(name.clone());
        project
            .papers
            .push(template.paper(ModelId("m1".into()), name));
        self.start_project(project, cx);
    }

    /// Starts a presentation with one title slide and opens it.
    fn start_presentation(&mut self, cx: &mut Context<Self>) {
        let name = tr!("slides.untitled");
        let mut presentation = Presentation::new(ModelId("m1".into()), name);
        presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
        let mut project = Project::new(name.to_string());
        project.presentations.push(presentation);
        self.start_project(project, cx);
    }

    fn start_project(&mut self, project: Project, cx: &mut Context<Self>) {
        let doc = Document::from_project(self.next_id(), project);
        self.new_sheet = None;
        self.new_all = false;
        self.failure = Self::store(&doc).err();
        self.open(doc, cx);
    }

    /// Stores `doc`, or says why it could not.
    fn store(doc: &Document) -> Result<(), Failure> {
        files::save(doc).map_err(|error| Failure {
            title: tr!("phone.save_failed").to_string(),
            detail: format!("{error:#}"),
        })
    }

    /// Shows `doc` on the canvas screen, or its pages when it is a document to read.
    pub(crate) fn open(&mut self, doc: Document, cx: &mut Context<Self>) {
        self.show_doc(doc, true, cx);
    }

    /// Puts `screen` up, coming in from the right when `forward`, from the left when going back.
    fn show(&mut self, screen: Screen, forward: bool, cx: &mut Context<Self>) {
        self.screen = screen;
        self.arrived = Some((ui::motion::now(cx), if forward { 1.0 } else { -1.0 }));
        cx.notify();
    }

    /// Shows `doc` as [`Self::open`] does, coming in from the side `forward` says.
    fn show_doc(&mut self, doc: Document, forward: bool, cx: &mut Context<Self>) {
        if doc.paper().is_some() {
            self.read(doc, false, cx);
            return;
        }
        if doc.presentation().is_some() {
            self.present(doc, Origin::Files, cx);
            return;
        }
        let tokens = self.tokens;
        let access = self.settings.accessibility;
        let background = (self.settings.background(), tokens.grid);
        let board = cx.new(|_| Board::new(doc, tokens, access, background));
        cx.subscribe(&board, |this, board, _: &board::Closed, cx| {
            let doc = board.update(cx, |board, _| board.take());
            this.failure = Self::store(&doc).err();
            this.reload();
            this.keep(doc);
            this.show(Screen::Home, false, cx);
        })
        .detach();
        cx.subscribe(&board, |this, board, _: &board::Read, cx| {
            let mut doc = board.update(cx, |board, _| board.take());
            this.failure = Self::store(&doc).err();
            if let Some((id, _)) = doc.papers().into_iter().next() {
                doc.open_paper(&id);
            }
            this.read(doc, true, cx);
        })
        .detach();
        cx.subscribe(&board, |this, board, _: &board::Present, cx| {
            let mut doc = board.update(cx, |board, _| board.take());
            this.failure = Self::store(&doc).err();
            if let Some((id, _)) = doc.presentations().into_iter().next() {
                doc.open_presentation(&id);
            }
            this.present(doc, Origin::Board, cx);
        })
        .detach();
        cx.subscribe(&board, |_, board, _: &board::Edited, cx| {
            board.update(cx, |board, cx| {
                let unsaved = Self::store(board.doc()).err().map(|failure| failure.title);
                board.set_unsaved(unsaved, cx);
            });
        })
        .detach();
        self.show(Screen::Board(board), forward, cx);
    }

    /// Shows the pages of the paper open in `doc`; going back returns to its canvas when `from_board`.
    fn read(&mut self, doc: Document, from_board: bool, cx: &mut Context<Self>) {
        let reader = cx.new(|_| reader::Reader::new(doc, self.tokens));
        cx.subscribe(&reader, move |this, reader, _: &reader::Closed, cx| {
            let mut doc = reader.update(cx, |reader, _| reader.take());
            if from_board {
                let model = doc.active_model.clone();
                doc.switch_model(&model);
                this.show_doc(doc, false, cx);
                return;
            }
            this.reload();
            this.keep(doc);
            this.show(Screen::Home, false, cx);
        })
        .detach();
        cx.subscribe(&reader, |this, reader, _: &reader::Present, cx| {
            let mut doc = reader.update(cx, |reader, _| reader.take());
            let paper = doc.open_item().clone();
            if let Some((id, _)) = doc.presentations().into_iter().next() {
                doc.open_presentation(&id);
            }
            this.present(doc, Origin::Reader(reader, paper), cx);
        })
        .detach();
        self.show(Screen::Reader(reader), true, cx);
    }

    /// Shows the presentation open in `doc` slide by slide; leaving returns to `origin`.
    fn present(&mut self, doc: Document, origin: Origin, cx: &mut Context<Self>) {
        let presenting = cx.new(|_| presenting::Presenting::new(doc, self.tokens));
        cx.subscribe(
            &presenting,
            move |this, presenting, _: &presenting::Closed, cx| {
                let mut doc = presenting.update(cx, |presenting, _| presenting.take());
                match &origin {
                    Origin::Files => {
                        this.reload();
                        this.keep(doc);
                        this.show(Screen::Home, false, cx);
                    }
                    Origin::Board => {
                        let model = doc.active_model.clone();
                        doc.switch_model(&model);
                        this.show_doc(doc, false, cx);
                    }
                    Origin::Reader(reader, paper) => {
                        doc.open_paper(paper);
                        reader.update(cx, |reader, _| reader.put_back(doc));
                        this.show(Screen::Reader(reader.clone()), false, cx);
                    }
                }
            },
        )
        .detach();
        self.show(Screen::Presenting(presenting), true, cx);
    }

    /// How far the screen still sits from its place, in pixels, and how much of it shows, while it comes in.
    fn arrival(&self, window: &Window, cx: &App) -> (f32, f32) {
        let Some((started, side)) = self.arrived else {
            return (0.0, 1.0);
        };
        let motion = ui::motion::tokens(cx);
        let duration = if motion.travel == 0.0 {
            motion.normal
        } else {
            SCREEN_ARRIVAL
        };
        let elapsed = ui::motion::now(cx).saturating_duration_since(started);
        let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.0);
        if t < 1.0 {
            window.request_animation_frame();
        }
        let eased = ui::motion::ease(motion.easing_move, t);
        let travel = if motion.travel == 0.0 {
            0.0
        } else {
            SCREEN_TRAVEL
        };
        (
            side * travel * (1.0 - eased),
            SCREEN_FIRST_OPACITY + (1.0 - SCREEN_FIRST_OPACITY) * eased,
        )
    }

    /// Puts `doc` in the list of documents in place of the copy that was there, or first.
    fn keep(&mut self, doc: Document) {
        self.pictures.borrow_mut().remove(&doc.id);
        match self.docs.iter_mut().find(|kept| kept.id == doc.id) {
            Some(kept) => *kept = doc,
            None => self.docs.insert(0, doc),
        }
    }

    /// Opens a document of the list again.
    fn reopen(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.docs.iter().position(|doc| doc.id == id) else {
            return;
        };
        let doc = self.docs.remove(at);
        self.failure = None;
        self.open(doc, cx);
    }

    /// Asks for a file on the phone and opens what Cardinal reads in it.
    fn pick_file(&mut self, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new().set_title(tr!("phone.open_file"));
        cx.spawn(async move |this, cx| {
            let Some(handle) = dialog.pick_file().await else {
                return;
            };
            let (name, bytes) = (handle.file_name(), handle.read().await);
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.open_bytes(&name, bytes, cx));
            }
        })
        .detach();
    }

    fn open_bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let mut next_id = self.next_id.max(files::largest_id());
        match crate::io::open_bytes(bytes, name, None, &mut next_id) {
            Ok(docs) => {
                self.next_id = next_id;
                self.failure = docs.iter().rev().find_map(|doc| Self::store(doc).err());
                let mut docs = docs.into_iter();
                let first = docs.next();
                for doc in docs {
                    self.keep(doc);
                }
                if let Some(doc) = first {
                    self.open(doc, cx);
                }
            }
            Err(error) => {
                self.failure = Some(Failure {
                    title: tr!("phone.open_failed").to_string(),
                    detail: format!("{error:#}"),
                });
                cx.notify();
            }
        }
    }
}

impl Render for Phone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.screen {
            Screen::Board(board) => board.clone().into_any_element(),
            Screen::Reader(reader) => reader.clone().into_any_element(),
            Screen::Presenting(presenting) => presenting.clone().into_any_element(),
            Screen::Settings(page) => {
                let page = *page;
                self.render_settings(page, window, cx)
            }
            Screen::Home => self.render_home(window, cx),
        };
        let (offset, shown) = self.arrival(window, cx);
        div()
            .size_full()
            .bg(self.tokens.chrome)
            .text_color(self.tokens.text)
            .font_family(look::FONT)
            .child(
                div()
                    .size_full()
                    .relative()
                    .left(px(offset))
                    .opacity(shown)
                    .child(body),
            )
            .min_w(px(0.0))
    }
}

/// `base` with the first number none of `docs` has yet.
fn new_name(docs: &[Document], base: &str) -> String {
    let taken = |name: &str| docs.iter().any(|doc| doc.title() == name);
    let mut name = format!("{base} 1");
    for number in 2..=docs.len() + 1 {
        if !taken(&name) {
            break;
        }
        name = format!("{base} {number}");
    }
    name
}

#[cfg(test)]
mod tests {
    use cardinal_core::paper::Paper;
    use gpui::{Subscription, TestAppContext};

    use super::*;

    #[gpui::test]
    fn leaving_a_presentation_opened_from_the_reader_returns_to_the_same_paper(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        // Built by hand: `Phone::new` reads this machine's settings and files.
        let (phone, cx) = cx.add_window_view(|window, cx| Phone {
            settings: Settings::default(),
            tokens: Tokens::light(),
            screen: Screen::Home,
            docs: Vec::new(),
            edited: HashMap::new(),
            used: 0,
            pictures: RefCell::default(),
            loading: false,
            next_id: 1,
            new_sheet: None,
            new_all: false,
            failure: None,
            search: cx.new(|cx| gpui_component::input::InputState::new(window, cx)),
            by_name: false,
            managing: None,
            arrived: None,
            _activation: Subscription::new(|| {}),
            _search: Subscription::new(|| {}),
        });
        let mut doc = Document::blank(1, DiagramKind::Flowchart, 1);
        doc.add_presentation(Presentation::new(ModelId::default(), "slides"));
        doc.add_paper(Paper::new(ModelId::default(), "first"));
        let second = doc.add_paper(Paper::new(ModelId::default(), "second"));
        phone.update(cx, |phone, cx| phone.open(doc, cx));

        let reader = phone.read_with(cx, |phone, _| match &phone.screen {
            Screen::Reader(reader) => reader.clone(),
            _ => panic!("a document opens in the reader"),
        });
        reader.update(cx, |_, cx| cx.emit(reader::Present));
        let presenting = phone.read_with(cx, |phone, _| match &phone.screen {
            Screen::Presenting(presenting) => presenting.clone(),
            _ => panic!("the reader's presentation is on the screen"),
        });
        presenting.update(cx, |_, cx| cx.emit(presenting::Closed));

        phone.read_with(cx, |phone, _| {
            assert!(matches!(&phone.screen, Screen::Reader(shown) if *shown == reader));
        });
        let doc = reader.update(cx, |reader, _| reader.take());
        assert_eq!(doc.open_item(), &second);
    }

    #[test]
    fn a_new_file_takes_the_first_number_no_file_has() {
        let mut docs = Vec::new();
        for (id, name) in [(1, "Board 1"), (2, "Board 3"), (3, "Orders")] {
            let mut doc = Document::blank(id, DiagramKind::Flowchart, 1);
            doc.rename(name.to_string());
            docs.push(doc);
        }
        assert_eq!(new_name(&docs, "Board"), "Board 2");
        assert_eq!(new_name(&docs, "Orders"), "Orders 1");
        assert_eq!(new_name(&[], "Board"), "Board 1");
    }

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn the_keyboard_of_a_browser_covers_the_bottom_of_the_screen(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| Blank);
        let screen = window
            .update(cx, |_, window, _| {
                assert_eq!(insets(window), Edges::default());
                window.viewport_size()
            })
            .expect("the window is open");
        let visible = gpui::size(screen.width, screen.height - px(300.0));
        cx.simulate_window_visual_viewport_change(
            window.into(),
            gpui::Bounds::new(gpui::Point::default(), visible),
        );
        let covered = window.update(cx, |_, window, _| insets(window).bottom);
        assert_eq!(covered.expect("the window is open"), px(300.0));
    }
}

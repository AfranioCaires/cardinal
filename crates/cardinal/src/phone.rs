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
/// Writing the text of a document or of the slides.
mod writer;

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
    Writing(Entity<writer::Writer>),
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

/// Where leaving the writing of a text goes back to.
#[derive(Clone)]
enum Lender {
    Files,
    Reader(Entity<reader::Reader>),
    Presenting(Entity<presenting::Presenting>),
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
    /// Where the list of files is scrolled to.
    list: gpui::ScrollHandle,
    /// When the file open now had last changed when it was opened from the list.
    opened_edited: Option<u64>,
    /// Whether the list is in the order of the names rather than the last changed first.
    by_name: bool,
    /// The file whose actions are open over the list.
    managing: Option<manage::Managed>,
    /// When the screen shown came in, and from which side: 1 for a screen opened, -1 for one gone back to.
    arrived: Option<(web_time::Instant, f32)>,
    _activation: gpui::Subscription,
    _appearance: gpui::Subscription,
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
        let appearance_changed = cx.observe_window_appearance(window, |this, window, cx| {
            this.follow_appearance(window, cx);
        });
        #[cfg(target_family = "wasm")]
        Self::follow_back(cx);
        let search = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx).placeholder(tr!("phone.search"))
        });
        let search_changed = cx.subscribe_in(
            &search,
            window,
            |this, _, event: &gpui_component::input::InputEvent, window, cx| match event {
                gpui_component::input::InputEvent::Change => {
                    this.list.set_offset(gpui::Point::default());
                    cx.notify();
                }
                // The list is already narrowed, so Enter only lowers the keyboard.
                gpui_component::input::InputEvent::PressEnter { .. } => window.blur(cx),
                _ => {}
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
            list: gpui::ScrollHandle::new(),
            opened_edited: None,
            by_name: false,
            managing: None,
            arrived: None,
            _activation: activation,
            _appearance: appearance_changed,
            _search: search_changed,
        }
    }

    /// Takes the colours of the settings again and paints the app, the screen shown included, in them.
    pub(super) fn follow_appearance(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.tokens = crate::themes::Appearance::from_settings(&self.settings).resolve_with(
            crate::workspace::os_dark(window),
            &self.settings.accessibility,
        );
        let tokens = self.tokens;
        look::apply(&tokens, &self.settings.accessibility, cx);
        self.pictures.borrow_mut().clear();
        match &self.screen {
            Screen::Board(board) => {
                let background = (self.settings.background(), tokens.grid);
                board.update(cx, |board, cx| board.set_look(tokens, background, cx));
            }
            Screen::Reader(reader) => reader.update(cx, |reader, cx| reader.set_look(tokens, cx)),
            Screen::Presenting(presenting) => {
                presenting.update(cx, |presenting, cx| presenting.set_look(tokens, cx));
            }
            Screen::Writing(writer) => writer.update(cx, |writer, cx| writer.set_look(tokens, cx)),
            Screen::Home | Screen::Settings(_) => {}
        }
        cx.notify();
    }

    /// Goes back a screen on the browser's back gesture and button, as the arrow at the top does.
    #[cfg(target_family = "wasm")]
    fn follow_back(cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let mut cx = cx.to_async();
        crate::web::history::on_back(move || {
            let Some(this) = this.upgrade() else { return };
            this.update(&mut cx, |this, cx| {
                this.step_back(cx);
                // The browser is out of the app's entry; painting again takes a new one if a screen is left.
                cx.notify();
            });
        });
    }

    /// Whether anything is open over the list of files.
    #[cfg(any(target_family = "wasm", test))]
    fn inner(&self) -> bool {
        !matches!(self.screen, Screen::Home)
            || self
                .new_sheet
                .as_ref()
                .is_some_and(|sheet| !sheet.closing())
            || self
                .managing
                .as_ref()
                .is_some_and(|managed| !managed.sheet.closing())
    }

    /// Closes what is open over the screen shown, or goes back to the screen before it.
    #[cfg(any(target_family = "wasm", test))]
    fn step_back(&mut self, cx: &mut Context<Self>) {
        match self.screen.clone() {
            Screen::Home if self.managing.is_some() => self.stop_managing(cx),
            Screen::Home if self.new_all => {
                self.new_all = false;
                cx.notify();
            }
            Screen::Home => self.close_new(cx),
            Screen::Settings(preferences::Page::Main) => self.show(Screen::Home, false, cx),
            Screen::Settings(_) => {
                self.show(Screen::Settings(preferences::Page::Main), false, cx);
            }
            Screen::Board(board) => board.update(cx, |board, cx| board.step_back(cx)),
            Screen::Reader(reader) => reader.update(cx, |reader, cx| reader.step_back(cx)),
            Screen::Presenting(presenting) => {
                presenting.update(cx, |_, cx| cx.emit(presenting::Closed));
            }
            Screen::Writing(writer) => writer.update(cx, |writer, cx| writer.step_back(cx)),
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
        let mut doc = Document::blank(self.next_id(), kind, 1);
        doc.rename(self.free_name(home::short_label(kind)));
        self.new_sheet = None;
        self.new_all = false;
        self.failure = Self::store(&doc).err();
        self.open(doc, cx);
    }

    /// `name`, or `name` with the first number no stored file has after it.
    fn free_name(&self, name: &str) -> String {
        cardinal_core::codec::unique_name(name, " ", |name| {
            self.docs.iter().any(|doc| doc.title() == name)
        })
    }

    /// Starts a document from the blank page and opens it.
    fn start_paper(&mut self, cx: &mut Context<Self>) {
        let Some(template) = crate::paper::find_template(crate::paper::BLANK_TEMPLATE) else {
            return;
        };
        let name = self.free_name(tr!("paper.untitled"));
        let mut project = Project::new(name.clone());
        project
            .papers
            .push(template.paper(ModelId("m1".into()), name));
        self.start_project(project, cx);
    }

    /// Starts a presentation with one title slide and opens it.
    fn start_presentation(&mut self, cx: &mut Context<Self>) {
        let name = self.free_name(tr!("slides.untitled"));
        let mut presentation = Presentation::new(ModelId("m1".into()), name.clone());
        presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
        let mut project = Project::new(name);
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
        if writer::unwritten(&doc) {
            self.write(doc, Lender::Files, cx);
            return;
        }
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
        let reader = cx.new(|cx| reader::Reader::new(doc, self.tokens, cx));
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
        cx.subscribe(&reader, |this, reader, _: &reader::Write, cx| {
            let doc = reader.update(cx, |reader, _| reader.take());
            this.write(doc, Lender::Reader(reader), cx);
        })
        .detach();
        self.show(Screen::Reader(reader), true, cx);
    }

    /// Opens the text of the document or of the slides open in `doc` to be written; leaving it returns to `lender`.
    fn write(&mut self, doc: Document, lender: Lender, cx: &mut Context<Self>) {
        let writer = cx.new(|_| writer::Writer::new(doc, self.tokens));
        cx.subscribe(&writer, |_, writer, _: &writer::Edited, cx| {
            writer.update(cx, |writer, cx| {
                let unsaved = Self::store(&writer.draft(cx)).err();
                writer.set_unsaved(unsaved.map(|failure| failure.title), cx);
            });
        })
        .detach();
        cx.subscribe(&writer, {
            let lender = lender.clone();
            move |this, writer, _: &writer::Closed, cx| {
                let doc = this.take_written(&writer, cx);
                this.return_written(doc, &lender, cx);
            }
        })
        .detach();
        cx.subscribe(&writer, move |this, writer, _: &writer::Finished, cx| {
            let doc = this.take_written(&writer, cx);
            match &lender {
                Lender::Files if doc.paper().is_some() => this.read(doc, false, cx),
                Lender::Files => this.present(doc, Origin::Files, cx),
                Lender::Reader(_) | Lender::Presenting(_) => this.return_written(doc, &lender, cx),
            }
        })
        .detach();
        self.show(Screen::Writing(writer), true, cx);
    }

    /// Goes back to where the writing of `doc` was opened from.
    fn return_written(&mut self, doc: Document, lender: &Lender, cx: &mut Context<Self>) {
        match lender {
            Lender::Files => {
                self.reload();
                self.keep(doc);
                self.show(Screen::Home, false, cx);
            }
            Lender::Reader(reader) => {
                reader.update(cx, |reader, _| reader.put_back(doc));
                self.show(Screen::Reader(reader.clone()), false, cx);
            }
            Lender::Presenting(presenting) => {
                presenting.update(cx, |presenting, _| presenting.put_back(doc));
                self.show(Screen::Presenting(presenting.clone()), false, cx);
            }
        }
    }

    /// Takes the document out of `writer` and stores it. One that still has the name it was made with takes the first
    /// words written in it.
    fn take_written(
        &mut self,
        writer: &Entity<writer::Writer>,
        cx: &mut Context<Self>,
    ) -> Document {
        let (mut doc, heading) =
            writer.update(cx, |writer, cx| (writer.take(cx), writer.heading()));
        if let Some(heading) = heading {
            doc.rename(self.free_name(&heading));
        }
        self.failure = Self::store(&doc).err();
        doc
    }

    /// Shows the presentation open in `doc` slide by slide; leaving returns to `origin`.
    fn present(&mut self, doc: Document, origin: Origin, cx: &mut Context<Self>) {
        let presenting = cx.new(|cx| presenting::Presenting::new(doc, self.tokens, cx));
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
        cx.subscribe(
            &presenting,
            |this, presenting, _: &presenting::Write, cx| {
                let doc = presenting.update(cx, |presenting, _| presenting.take());
                this.write(doc, Lender::Presenting(presenting), cx);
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

    /// Puts `doc` in the list of documents in place of the copy that was there, or first. The list stays where it was
    /// scrolled to, unless the file changed and so moved to the top.
    fn keep(&mut self, doc: Document) {
        let before = self.opened_edited.take();
        if before.is_none() || before != self.edited.get(&doc.id).copied() {
            self.list.set_offset(gpui::Point::default());
        }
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
        self.opened_edited = self.edited.get(&id).copied();
        self.failure = None;
        self.open(doc, cx);
    }

    /// Asks for a file on the phone and opens what Cardinal reads in it.
    #[cfg(target_family = "wasm")]
    fn pick_file(&mut self, cx: &mut Context<Self>) {
        let picked = crate::web::pick_file();
        cx.spawn(async move |this, cx| {
            let picked = match picked {
                Ok(picked) => picked.await,
                Err(error) => Err(error),
            };
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| match picked {
                Ok(Some((name, bytes))) => this.open_bytes(&name, bytes, cx),
                Ok(None) => {}
                Err(detail) => {
                    this.failure = Some(Failure {
                        title: tr!("phone.open_failed").to_string(),
                        detail,
                    });
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Asks for a file on the phone and opens what Cardinal reads in it.
    #[cfg(not(target_family = "wasm"))]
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
        let read = read_file(bytes, name, &mut next_id);
        match read {
            Ok(docs) => {
                let same = docs.first().filter(|_| docs.len() == 1).and_then(|opened| {
                    let project = opened.project();
                    let kept = self.docs.iter().find(|kept| kept.project() == project);
                    kept.map(|kept| kept.id)
                });
                if let Some(id) = same {
                    self.reopen(id, cx);
                    return;
                }
                self.next_id = next_id;
                let mut docs = docs;
                for doc in &mut docs {
                    let title = doc.title();
                    let free = self.free_name(&title);
                    if free != title {
                        doc.rename(free);
                    }
                }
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
            Err(detail) => {
                self.failure = Some(Failure {
                    title: tr!("phone.open_failed_name", name = name),
                    detail,
                });
                cx.notify();
            }
        }
    }
}

/// Reads the file `name` into documents numbered from `next_id`, or says why it cannot in words for its owner. A file
/// of another tool is called what the file is, whatever its pages are called inside.
fn read_file(bytes: Vec<u8>, name: &str, next_id: &mut u64) -> Result<Vec<Document>, String> {
    let path = std::path::Path::new(name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(kind) = crate::workspace::imports::kind_of(name) {
        let project = crate::workspace::imports::read_text_file(kind, name, bytes)
            .map_err(|error| format!("{error:#}"))?;
        *next_id += 1;
        let mut doc = Document::from_project(*next_id, project);
        doc.rename(stem);
        return Ok(vec![doc]);
    }
    let mut docs = crate::io::open_bytes(bytes, name, None, next_id)
        .map_err(|_| tr!("phone.open_unreadable").to_string())?;
    let own = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(cardinal_core::format::EXTENSION));
    if let ([doc], false) = (docs.as_mut_slice(), own) {
        doc.rename(stem);
    }
    Ok(docs)
}

impl Render for Phone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_family = "wasm")]
        crate::web::history::hold(self.inner());
        let body = match &self.screen {
            Screen::Board(board) => board.clone().into_any_element(),
            Screen::Reader(reader) => reader.clone().into_any_element(),
            Screen::Presenting(presenting) => presenting.clone().into_any_element(),
            Screen::Writing(writer) => writer.clone().into_any_element(),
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

#[cfg(test)]
mod tests {
    use cardinal_core::paper::{BlockKind, Paper};
    use gpui::{Subscription, TestAppContext, VisualTestContext};

    use super::*;

    /// A phone built by hand, with its files in a folder of the test's own: `Phone::new` reads this machine's
    /// settings and files.
    fn phone<'a>(
        name: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Phone>, &'a mut VisualTestContext) {
        let dir =
            std::env::temp_dir().join(format!("cardinal-phone-{name}-{}", std::process::id()));
        // Left over from a run that was stopped, if there at all.
        std::fs::remove_dir_all(&dir).ok();
        crate::store::use_test_dir(dir);
        cx.update(gpui_component::init);
        cx.add_window_view(|window, cx| Phone {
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
            list: gpui::ScrollHandle::new(),
            opened_edited: None,
            by_name: false,
            managing: None,
            arrived: None,
            _activation: Subscription::new(|| {}),
            _appearance: Subscription::new(|| {}),
            _search: Subscription::new(|| {}),
        })
    }

    fn titles(phone: &Entity<Phone>, cx: &VisualTestContext) -> Vec<String> {
        phone.read_with(cx, |phone, _| {
            phone.docs.iter().map(Document::title).collect()
        })
    }

    fn written(name: &str) -> Paper {
        let mut paper = Paper::new(ModelId::default(), name);
        paper.push(BlockKind::paragraph("text"));
        paper
    }

    #[gpui::test]
    fn leaving_a_presentation_opened_from_the_reader_returns_to_the_same_paper(
        cx: &mut TestAppContext,
    ) {
        let (phone, cx) = phone("return", cx);
        let mut doc = Document::blank(1, DiagramKind::Flowchart, 1);
        doc.add_presentation(Presentation::new(ModelId::default(), "slides"));
        doc.add_paper(written("first"));
        let second = doc.add_paper(written("second"));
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

    #[gpui::test]
    fn a_new_document_opens_to_be_written_and_takes_the_name_of_its_first_line(
        cx: &mut TestAppContext,
    ) {
        let (phone, cx) = phone("written", cx);
        phone.update(cx, |phone, cx| phone.start_paper(cx));
        cx.run_until_parked();
        cx.simulate_input("Meeting notes");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("Buy milk");
        phone.update(cx, |phone, cx| phone.step_back(cx));
        phone.read_with(cx, |phone, _| {
            assert!(
                matches!(phone.screen, Screen::Writing(_)),
                "the first step back only ends the typing"
            );
        });
        phone.update(cx, |phone, cx| phone.step_back(cx));
        assert_eq!(titles(&phone, cx), ["Meeting notes"]);
        phone.read_with(cx, |phone, _| {
            let paper = phone.docs.first().and_then(Document::paper);
            let texts: Vec<_> = paper
                .into_iter()
                .flat_map(|paper| &paper.blocks)
                .filter_map(|block| block.kind.text())
                .collect();
            assert_eq!(texts, ["Meeting notes", "Buy milk"]);
        });
    }

    #[gpui::test]
    fn new_files_of_a_kind_are_numbered(cx: &mut TestAppContext) {
        let (phone, cx) = phone("numbered", cx);
        for _ in 0..3 {
            phone.update(cx, |phone, cx| phone.start(DiagramKind::Flowchart, cx));
            phone.update(cx, |phone, cx| phone.step_back(cx));
        }
        let mut names = titles(&phone, cx);
        names.sort();
        let name = home::short_label(DiagramKind::Flowchart);
        assert_eq!(
            names,
            [name.to_string(), format!("{name} 2"), format!("{name} 3")]
        );
    }

    #[gpui::test]
    fn the_list_stays_where_it_was_unless_the_file_opened_changed(cx: &mut TestAppContext) {
        let (phone, cx) = phone("scrolled", cx);
        let scrolled = gpui::point(px(0.0), px(-40.0));
        phone.update(cx, |phone, cx| {
            phone.start(DiagramKind::Flowchart, cx);
            phone.step_back(cx);
        });
        cx.run_until_parked();
        let id = phone.read_with(cx, |phone, _| phone.docs.first().map(|doc| doc.id));
        let id = id.expect("the new file is in the list");
        phone.update(cx, |phone, cx| {
            phone.list.set_offset(scrolled);
            phone.reopen(id, cx);
            phone.reload();
            phone.keep(Document::blank(id, DiagramKind::Flowchart, 1));
            assert_eq!(phone.list.offset(), scrolled);
            phone.opened_edited = Some(0);
            phone.keep(Document::blank(id, DiagramKind::Flowchart, 1));
            assert_eq!(phone.list.offset(), gpui::Point::default());
        });
    }

    #[gpui::test]
    fn the_same_file_opened_twice_is_one_file(cx: &mut TestAppContext) {
        let (phone, cx) = phone("twice", cx);
        let sql = b"CREATE TABLE client (id INT PRIMARY KEY, name TEXT);".to_vec();
        for _ in 0..2 {
            let bytes = sql.clone();
            phone.update(cx, |phone, cx| phone.open_bytes("sales.sql", bytes, cx));
            phone.read_with(cx, |phone, _| {
                assert!(matches!(phone.screen, Screen::Board(_)));
                assert!(phone.failure.is_none());
            });
            phone.update(cx, |phone, cx| phone.step_back(cx));
        }
        assert_eq!(titles(&phone, cx), ["sales"]);
    }

    #[gpui::test]
    fn a_broken_file_is_named_and_leaves_the_list_as_it_was(cx: &mut TestAppContext) {
        let (phone, cx) = phone("broken", cx);
        phone.update(cx, |phone, cx| {
            phone.open_bytes("plan.cardinal", b"not a diagram".to_vec(), cx)
        });
        phone.read_with(cx, |phone, _| {
            let failure = phone.failure.as_ref().expect("the file cannot be opened");
            assert!(failure.title.contains("plan.cardinal"));
            assert_eq!(failure.detail, tr!("phone.open_unreadable"));
            assert!(phone.docs.is_empty() && matches!(phone.screen, Screen::Home));
        });
    }

    #[gpui::test]
    fn going_back_leaves_one_screen_at_a_time(cx: &mut TestAppContext) {
        let (phone, cx) = phone("back", cx);
        phone.update(cx, |phone, cx| {
            assert!(!phone.inner());
            phone.show(Screen::Settings(preferences::Page::Language), true, cx);
            phone.step_back(cx);
            assert!(matches!(
                phone.screen,
                Screen::Settings(preferences::Page::Main)
            ));
            assert!(phone.inner());
            phone.step_back(cx);
            assert!(!phone.inner());
        });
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

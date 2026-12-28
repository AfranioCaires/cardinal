//! The text of a document or of a presentation, written on the phone one line at a time: the page as a column of text,
//! where a tap on a line types in it. Images, diagrams and tables show as named rows.

use cardinal_core::paper::{edit, Block, BlockId, BlockKind, BlockList, Paper};
use cardinal_core::presentation::edit::{self as slides, SlideRegion};
use cardinal_core::presentation::{Presentation, Slide, SlideId, SlideLayout};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, Entity, EventEmitter, FontWeight, Pixels,
    ScrollHandle, SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Backspace, InputEvent, Position, TextareaState};
use gpui_component::Disableable as _;
use gpui_kit_assets::IconName;
use web_time::Duration;

use super::look::{self, PhoneText as _};
use super::TAP;
use crate::doc::Document;
use crate::theme::tokens::{space, FOCUS_RING};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;

/// Emitted when the writing is left for where it was opened from.
pub(super) struct Closed;

/// Emitted when the text changed and should be stored.
pub(super) struct Edited;

/// The user asked to see the pages or the slides.
pub(super) struct Finished;

/// How long the typing rests before what was typed is stored.
const REST: Duration = Duration::from_millis(800);
/// The lines a field grows to; past any text someone types in one paragraph.
const MOST_LINES: usize = 1000;
/// The longest name a file takes from its first line, in characters.
const NAME_CHARS: usize = 60;
/// How far one level of a list goes in, and the width its bullet or number takes.
const INDENT: f32 = 24.0;
/// The room over a line, and under it.
const LINE_PAD: f32 = 6.0;
/// What the kit keeps between a field's edge and its text, to the sides and above.
const FIELD_INSET_X: f32 = 10.0;
const FIELD_INSET_Y: f32 = 8.0;
/// What the kit keeps free for the caret after the longest line of a field.
const CARET_ROOM: f32 = 10.0;
/// The empty room under the last line that still starts a new one.
const TAIL: f32 = 200.0;

/// A list of blocks of the open document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Page,
    Slide(SlideId, SlideRegion),
}

/// The kind of the item a list goes on with: whether it is numbered, and how deep it is.
type Item = Option<(bool, u8)>;

/// Where a text goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Title(SlideId),
    Block(Place, BlockId),
    /// A line that does not exist yet, after the block given or before every other.
    After(Place, Option<BlockId>, Item),
}

/// The text being typed.
struct Writing {
    spot: Spot,
    /// The text when the typing started.
    was: String,
    input: Entity<TextareaState>,
}

/// How a line looks.
#[derive(Clone, Copy)]
struct Look {
    size: f32,
    line: f32,
    weight: FontWeight,
    mono: bool,
    muted: bool,
}

impl Look {
    const BODY: Look = Look {
        size: 16.0,
        line: 24.0,
        weight: FontWeight::NORMAL,
        mono: false,
        muted: false,
    };

    fn heading(level: u8) -> Look {
        let (size, line) = match level {
            1 => (24.0, 30.0),
            2 => (20.0, 26.0),
            _ => (17.0, 24.0),
        };
        Look {
            size,
            line,
            weight: FontWeight::SEMIBOLD,
            ..Self::BODY
        }
    }

    fn of(kind: &BlockKind) -> Look {
        match kind {
            BlockKind::Heading { level, .. } => Self::heading(*level),
            BlockKind::Quote { .. } => Look {
                muted: true,
                ..Self::BODY
            },
            BlockKind::Code { .. } => Look {
                size: 14.0,
                line: 20.0,
                mono: true,
                ..Self::BODY
            },
            _ => Self::BODY,
        }
    }
}

pub(super) struct Writer {
    doc: Document,
    tokens: Tokens,
    writing: Option<Writing>,
    /// The field every line is typed in, kept so the keyboard stays up from one line to the next.
    input: Option<Entity<TextareaState>>,
    /// Whether the first line starts to be typed as soon as the screen shows.
    starts: bool,
    /// The steps this screen can undo, and redo.
    done: usize,
    undone: usize,
    unsaved: Option<String>,
    /// The name the text gives the file, once the document is taken.
    heading: Option<String>,
    scroll: ScrollHandle,
    /// Whether the line being typed should be brought into view.
    follow: bool,
    /// The room under the page in the last frame, which the keyboard changes.
    bottom: Pixels,
    _typed: Option<Subscription>,
    _resting: Option<Task<()>>,
}

impl EventEmitter<Closed> for Writer {}
impl EventEmitter<Edited> for Writer {}
impl EventEmitter<Finished> for Writer {}

/// Whether the document or the presentation open in `doc` has nothing in it yet.
pub(super) fn unwritten(doc: &Document) -> bool {
    let empty = |blocks: &[Block]| {
        blocks
            .iter()
            .all(|block| block.kind.text().is_some_and(|text| text.trim().is_empty()))
    };
    if let Some(paper) = doc.paper() {
        return empty(&paper.blocks);
    }
    doc.presentation().is_some_and(|presentation| {
        presentation.slides.iter().all(|slide| {
            slide.title.text.trim().is_empty()
                && slide.diagram.is_none()
                && empty(&slide.body)
                && empty(&slide.aside)
        })
    })
}

/// Whether `title` is a name the app gave, with or without a number after it.
fn given_name(title: &str) -> bool {
    [tr!("paper.untitled"), tr!("slides.untitled")]
        .iter()
        .filter_map(|name| title.strip_prefix(name))
        .any(|rest| rest.trim_start().chars().all(|c| c.is_ascii_digit()))
}

/// The first words written in `doc`, short enough for a name.
fn first_words(doc: &Document) -> Option<String> {
    let blocks = |blocks: &[Block]| {
        blocks
            .iter()
            .filter_map(|block| block.kind.text())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let texts = match (doc.paper(), doc.presentation()) {
        (Some(paper), _) => blocks(&paper.blocks),
        (None, Some(presentation)) => presentation
            .slides
            .iter()
            .flat_map(|slide| {
                let mut texts = vec![slide.title.text.clone()];
                texts.extend(blocks(&slide.body));
                texts
            })
            .collect(),
        (None, None) => return None,
    };
    let line = texts
        .iter()
        .filter_map(|text| text.lines().map(str::trim).find(|line| !line.is_empty()))
        .next()?;
    if line.chars().count() <= NAME_CHARS {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(NAME_CHARS).collect();
    let whole = cut
        .rsplit_once(' ')
        .map_or(cut.as_str(), |(words, _)| words);
    Some(whole.trim_end().to_string())
}

/// What a block that holds no text of its own is called.
fn kind_name(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::Divider => tr!("paper.insert.divider"),
        BlockKind::PageBreak => tr!("paper.insert.page_break"),
        BlockKind::Toc => tr!("paper.insert.toc"),
        BlockKind::Dictionary { .. } => tr!("paper.insert.dictionary"),
        BlockKind::Ddl { .. } => tr!("paper.insert.ddl"),
        BlockKind::Check { .. } => tr!("paper.insert.check"),
        BlockKind::Entities { .. } => tr!("paper.insert.entities"),
        BlockKind::Adr => tr!("paper.insert.decisions"),
        BlockKind::Table { .. } => tr!("paper.insert.table"),
        BlockKind::Diagram { .. } => tr!("paper.insert.diagram"),
        BlockKind::Image { .. } => tr!("paper.insert.image"),
        BlockKind::Heading { .. }
        | BlockKind::Paragraph { .. }
        | BlockKind::ListItem { .. }
        | BlockKind::Quote { .. }
        | BlockKind::Callout { .. }
        | BlockKind::Code { .. } => "",
    }
}

/// Whether `text`, typed over `was`, has no line break the user added. A paragraph written on a computer may break its
/// lines without ending, and stays one paragraph then.
fn keeps_lines(was: &str, text: &str) -> bool {
    text.matches('\n').count() <= was.matches('\n').count()
}

/// Puts `text` at `spot` of `list` in place of `was`, and returns the last block written.
fn write_list(list: &mut impl BlockList, spot: Spot, was: &str, text: &str) -> Option<BlockId> {
    match spot {
        Spot::Title(_) => None,
        Spot::Block(_, block)
            if text.contains('\n') && keeps_lines(was, text) && !text.trim().is_empty() =>
        {
            edit::set_text(list, block, text);
            Some(block)
        }
        Spot::Block(_, block) => edit::write_lines(list, block, text),
        Spot::After(_, after, item) => {
            if text.trim().is_empty() {
                return None;
            }
            let kind = match item {
                Some((ordered, level)) => BlockKind::ListItem {
                    ordered,
                    level,
                    text: cardinal_core::RichText::new(""),
                },
                None => BlockKind::paragraph(""),
            };
            let block = edit::insert_block(list, after, kind);
            edit::write_lines(list, block, text)
        }
    }
}

fn write_slides(
    presentation: &mut Presentation,
    spot: Spot,
    was: &str,
    text: &str,
) -> Option<BlockId> {
    match spot {
        Spot::Title(slide) => {
            slides::set_title_text(presentation, slide, text.trim());
            None
        }
        Spot::Block(Place::Slide(slide, region), _)
        | Spot::After(Place::Slide(slide, region), ..) => {
            slides::edit_blocks(presentation, slide, region, |blocks| {
                write_list(blocks, spot, was, text)
            })?
        }
        Spot::Block(Place::Page, _) | Spot::After(Place::Page, ..) => None,
    }
}

/// The columns of text `slide` shows.
fn regions(slide: &Slide) -> &'static [SlideRegion] {
    match slide.layout {
        SlideLayout::Title | SlideLayout::TitleText => &[SlideRegion::Body],
        SlideLayout::TwoColumns if slide.diagram.is_none() => {
            &[SlideRegion::Body, SlideRegion::Aside]
        }
        SlideLayout::TwoColumns => &[SlideRegion::Body],
        SlideLayout::DiagramTitle | SlideLayout::Blank => &[],
    }
}

impl Writer {
    pub(super) fn new(doc: Document, tokens: Tokens) -> Self {
        Self {
            starts: unwritten(&doc),
            doc,
            tokens,
            writing: None,
            input: None,
            done: 0,
            undone: 0,
            unsaved: None,
            heading: None,
            scroll: ScrollHandle::new(),
            follow: false,
            bottom: px(0.0),
            _typed: None,
            _resting: None,
        }
    }

    /// Gives the document back with what is being typed in it.
    pub(super) fn take(&mut self, cx: &mut Context<Self>) -> Document {
        self.finish(cx);
        self.heading = given_name(&self.doc.title())
            .then(|| first_words(&self.doc))
            .flatten();
        std::mem::replace(
            &mut self.doc,
            Document::blank(0, cardinal_core::DiagramKind::Free, 0),
        )
    }

    /// The name the text gives the file [`Self::take`] gave back, when its owner has not named it.
    pub(super) fn heading(&self) -> Option<String> {
        self.heading.clone()
    }

    /// A copy of the document with what is being typed in it.
    pub(super) fn draft(&self, cx: &gpui::App) -> Document {
        let mut project = self.doc.project();
        if let Some(writing) = &self.writing {
            let text = writing.input.read(cx).value().to_string();
            let open = self.doc.open_item();
            if text == writing.was {
            } else if self.doc.paper().is_some() {
                if let Some(paper) = project.paper_mut(open) {
                    write_list(paper, writing.spot, &writing.was, &text);
                }
            } else if let Some(presentation) = project.presentation_mut(open) {
                write_slides(presentation, writing.spot, &writing.was, &text);
            }
        }
        Document::from_project(self.doc.id, project)
    }

    pub(super) fn set_look(&mut self, tokens: Tokens, cx: &mut Context<Self>) {
        self.tokens = tokens;
        cx.notify();
    }

    /// Shows, or clears with `None`, why the text could not be stored.
    pub(super) fn set_unsaved(&mut self, reason: Option<String>, cx: &mut Context<Self>) {
        if self.unsaved != reason {
            self.unsaved = reason;
            cx.notify();
        }
    }

    /// Ends the typing, or leaves the screen when nothing is typed in.
    #[cfg(any(target_family = "wasm", test))]
    pub(super) fn step_back(&mut self, cx: &mut Context<Self>) {
        if self.writing.is_some() {
            self.finish(cx);
        } else {
            cx.emit(Closed);
        }
    }

    fn blocks(&self, place: Place) -> &[Block] {
        match place {
            Place::Page => self.doc.paper().map(|paper| paper.blocks.as_slice()),
            Place::Slide(slide, region) => self
                .doc
                .presentation()
                .and_then(|presentation| presentation.slide(slide))
                .map(|slide| match region {
                    SlideRegion::Body => slide.body.as_slice(),
                    SlideRegion::Aside => slide.aside.as_slice(),
                }),
        }
        .unwrap_or_default()
    }

    fn kind(&self, place: Place, block: BlockId) -> Option<&BlockKind> {
        self.blocks(place)
            .iter()
            .find(|found| found.id == block)
            .map(|found| &found.kind)
    }

    fn text_at(&self, spot: Spot) -> String {
        match spot {
            Spot::Title(slide) => self
                .doc
                .presentation()
                .and_then(|presentation| presentation.slide(slide))
                .map(|slide| slide.title.text.clone()),
            Spot::Block(place, block) => self
                .kind(place, block)
                .and_then(|kind| kind.text())
                .map(str::to_string),
            Spot::After(..) => None,
        }
        .unwrap_or_default()
    }

    fn placeholder(&self, spot: Spot) -> &'static str {
        match spot {
            Spot::Title(_) => tr!("phone.write_title"),
            Spot::Block(place, block)
                if matches!(self.kind(place, block), Some(BlockKind::Heading { .. })) =>
            {
                tr!("phone.write_title")
            }
            _ => tr!("phone.write_here"),
        }
    }

    fn look(&self, spot: Spot) -> Look {
        match spot {
            Spot::Title(_) => Look::heading(2),
            Spot::Block(place, block) => self.kind(place, block).map_or(Look::BODY, Look::of),
            Spot::After(..) => Look::BODY,
        }
    }

    /// Starts typing at `spot`, with the caret `from_end` characters before the end of its text.
    fn begin(&mut self, spot: Spot, from_end: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let was = self.text_at(spot);
        let input = self
            .input
            .get_or_insert_with(|| {
                cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, MOST_LINES))
            })
            .clone();
        if self._typed.is_none() {
            self._typed = Some(cx.subscribe_in(&input, window, Self::typed));
        }
        let placeholder = self.placeholder(spot);
        input.update(cx, |state, cx| {
            state.set_placeholder(placeholder, window, cx);
            state.set_value(was.clone(), window, cx);
        });
        let before: String = {
            let kept = was.chars().count().saturating_sub(from_end);
            was.chars().take(kept).collect()
        };
        let line = before.matches('\n').count() as u32;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count() as u32);
        // Deferred: the tap that opened the field would hand the focus back to the page.
        cx.defer_in(window, {
            let input = input.clone();
            move |_, window, cx| {
                input.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(line, column), window, cx)
                });
            }
        });
        self.writing = Some(Writing { spot, was, input });
        self.follow = true;
        cx.notify();
    }

    /// Puts what was typed in the document as one step to undo, and says which block holds the end of it.
    fn commit(&mut self, cx: &mut Context<Self>) -> Option<BlockId> {
        let writing = self.writing.take()?;
        let text = writing.input.read(cx).value().to_string();
        if text == writing.was {
            return match writing.spot {
                Spot::Block(_, block) => Some(block),
                Spot::Title(_) | Spot::After(..) => None,
            };
        }
        self.change(cx, |doc| {
            let label = tr!("phone.edit_text");
            if doc.paper().is_some() {
                doc.edit_paper(label, |paper| {
                    write_list(paper, writing.spot, &writing.was, &text)
                })
            } else {
                doc.edit_presentation(label, |presentation| {
                    write_slides(presentation, writing.spot, &writing.was, &text)
                })
            }
            .flatten()
        })
    }

    /// Runs `edit`, which records at most one step to undo, and counts the step when it changed anything.
    fn change<R>(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Document) -> R) -> R {
        let before = (self.doc.paper().cloned(), self.doc.presentation().cloned());
        let result = edit(&mut self.doc);
        if (before.0.as_ref(), before.1.as_ref()) != (self.doc.paper(), self.doc.presentation()) {
            self.done += 1;
            self.undone = 0;
            cx.emit(Edited);
        }
        cx.notify();
        result
    }

    /// Ends the typing and lowers the keyboard.
    fn finish(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self._resting = None;
        cx.notify();
    }

    /// Follows what is typed: Enter goes on in a new line, and a rest stores the text.
    fn typed(
        &mut self,
        input: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let Some(writing) = &self.writing else {
            return;
        };
        let (spot, was) = (writing.spot, writing.was.clone());
        self.follow = true;
        let (text, caret) = {
            let state = input.read(cx);
            (state.value().to_string(), state.cursor())
        };
        let code = matches!(spot, Spot::Block(place, block)
            if matches!(self.kind(place, block), Some(BlockKind::Code { .. })));
        if !keeps_lines(&was, &text) && !code {
            let rest = text.get(caret..).unwrap_or_default().to_string();
            self.next_line(spot, &text, &rest, window, cx);
        }
        self._resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |_, cx| cx.emit(Edited));
            }
        }));
        cx.notify();
    }

    /// Goes on after a line break typed or pasted in `text`, of which `rest` follows the caret.
    fn next_line(
        &mut self,
        spot: Spot,
        text: &str,
        rest: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Spot::Title(slide) = spot {
            if let Some(writing) = &self.writing {
                let line = text.replace('\n', " ");
                writing.input.update(cx, |state, cx| {
                    state.set_value(line.trim().to_string(), window, cx)
                });
            }
            self.commit(cx);
            let place = Place::Slide(slide, SlideRegion::Body);
            let shows_text = self
                .doc
                .presentation()
                .and_then(|presentation| presentation.slide(slide))
                .is_some_and(|slide| !regions(slide).is_empty());
            if !shows_text {
                self.finish(cx);
                return;
            }
            let first = self.blocks(place).first();
            let next = match first {
                Some(block) if block.kind.is_text() => Spot::Block(place, block.id),
                _ => Spot::After(place, None, None),
            };
            self.begin(next, 0, window, cx);
            return;
        }
        let (Spot::Block(place, _) | Spot::After(place, ..)) = spot else {
            return;
        };
        if text.trim().is_empty() {
            // Enter in an empty line ends the list it was in, and otherwise changes nothing.
            let here = match spot {
                Spot::After(place, after, _) => Spot::After(place, after, None),
                other => other,
            };
            if let Some(writing) = &mut self.writing {
                writing.spot = here;
                writing
                    .input
                    .update(cx, |state, cx| state.set_value("", window, cx));
            }
            return;
        }
        let Some(last) = self.commit(cx) else {
            return;
        };
        let next = if rest.trim().is_empty() {
            let item = match self.kind(place, last) {
                Some(BlockKind::ListItem { ordered, level, .. }) => Some((*ordered, *level)),
                _ => None,
            };
            Spot::After(place, Some(last), item)
        } else {
            Spot::Block(place, last)
        };
        self.begin(next, rest.trim_end().chars().count(), window, cx);
    }

    /// Joins the line being typed to the one before it when the caret stands at its start. Returns whether it did.
    fn join_previous(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(writing) = &self.writing else {
            return false;
        };
        let state = writing.input.read(cx);
        if state.cursor() != 0 || !state.selected_range().is_empty() {
            return false;
        }
        let empty = state.value().trim().is_empty();
        match writing.spot {
            Spot::Title(_) => false,
            Spot::After(place, after, Some(_)) if empty => {
                self.begin(Spot::After(place, after, None), 0, window, cx);
                true
            }
            Spot::After(place, Some(after), None) if empty => {
                if !self.kind(place, after).is_some_and(BlockKind::is_text) {
                    return false;
                }
                self.begin(Spot::Block(place, after), 0, window, cx);
                true
            }
            Spot::After(..) => false,
            Spot::Block(place, block) => {
                let blocks = self.blocks(place);
                let previous = blocks
                    .iter()
                    .position(|found| found.id == block)
                    .and_then(|at| at.checked_sub(1))
                    .and_then(|at| blocks.get(at))
                    .filter(|previous| previous.kind.rich().is_some())
                    .map(|previous| previous.id);
                let Some(previous) = previous else {
                    return false;
                };
                let after_caret = writing.input.read(cx).value().chars().count();
                if self.commit(cx).is_some() {
                    self.change(cx, |doc| {
                        let label = tr!("phone.edit_text");
                        match place {
                            Place::Page => doc
                                .edit_paper(label, |paper| edit::merge_with_previous(paper, block)),
                            Place::Slide(slide, region) => {
                                doc.edit_presentation(label, |presentation| {
                                    slides::edit_blocks(presentation, slide, region, |blocks| {
                                        edit::merge_with_previous(blocks, block)
                                    })?
                                })
                            }
                        }
                    });
                }
                self.begin(Spot::Block(place, previous), after_caret, window, cx);
                true
            }
        }
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        if self.done > 0 && self.doc.undo().is_some() {
            self.done -= 1;
            self.undone += 1;
            cx.emit(Edited);
        }
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        if self.undone > 0 && self.doc.redo().is_some() {
            self.undone -= 1;
            self.done += 1;
            cx.emit(Edited);
        }
    }

    fn add_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let added = self.change(cx, |doc| {
            doc.edit_presentation(tr!("phone.new_slide"), |presentation| {
                let end = presentation.slides.len();
                slides::add_slide(presentation, end, SlideLayout::TitleText)
            })
        });
        if let Some(slide) = added {
            self.begin(Spot::Title(slide), 0, window, cx);
        }
    }

    fn remove_slide(&mut self, slide: SlideId, cx: &mut Context<Self>) {
        self.finish(cx);
        self.change(cx, |doc| {
            doc.edit_presentation(tr!("phone.delete_slide"), |presentation| {
                slides::remove_slide(presentation, slide)
            })
        });
    }

    /// The name in the top bar: the one the file will take from its text, when its owner has not named it.
    fn title(&self) -> String {
        let title = self.doc.title();
        if given_name(&title) {
            return first_words(&self.doc).unwrap_or(title);
        }
        title
    }

    /// The first line someone would type in.
    fn first_spot(&self) -> Option<Spot> {
        if self.doc.paper().is_some() {
            let first = self.blocks(Place::Page).first();
            return Some(match first {
                Some(block) => Spot::Block(Place::Page, block.id),
                None => Spot::After(Place::Page, None, None),
            });
        }
        let slide = self.doc.presentation()?.slides.first()?;
        Some(Spot::Title(slide.id))
    }

    fn render_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let typing = self.writing.is_some();
        let pending = self
            .writing
            .as_ref()
            .is_some_and(|writing| *writing.input.read(cx).value() != *writing.was);
        let step = |id: &'static str, icon: IconName, name: &'static str, on: bool| {
            let color = if on { tokens.text } else { tokens.text_faint };
            look::icon_button(id, icon, color, look::Icon::Bar)
                .tooltip(name)
                .disabled(!on)
        };
        let paper = self.doc.paper().is_some();
        let (icon, name) = if paper {
            (IconName::BookOpen, tr!("phone.see_pages"))
        } else {
            (IconName::Play, tr!("phone.present"))
        };
        div()
            .h(px(super::BAR))
            .flex_none()
            .px(px(space::INSIDE))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                look::icon_button(
                    "phone-writer-back",
                    IconName::ChevronLeft,
                    tokens.text,
                    look::Icon::Back,
                )
                .tooltip(tr!("phone.back"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Closed))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(space::INSIDE))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .phone_text(look::Text::Row)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(self.title())),
            )
            .child(
                step(
                    "phone-writer-undo",
                    IconName::Undo2,
                    tr!("phone.undo"),
                    self.done > 0 || pending,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx))),
            )
            .child(
                step(
                    "phone-writer-redo",
                    IconName::Redo2,
                    tr!("phone.redo"),
                    self.undone > 0 && !pending,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.redo(cx))),
            )
            .child(if typing {
                look::button(
                    &tokens,
                    "phone-writer-done",
                    ui::ButtonVariant::Ghost,
                    None,
                    tr!("phone.done"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.finish(cx);
                    window.blur(cx);
                }))
            } else {
                step("phone-writer-see", icon, name, !unwritten(&self.doc))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Finished)))
            })
            .into_any_element()
    }

    /// The bullet or the number before an item of a list, `number` counting from 1.
    fn marker(&self, item: Item, number: usize, look: Look) -> Option<AnyElement> {
        let (ordered, level) = item?;
        let mark = if ordered {
            format!("{number}.")
        } else {
            "•".to_string()
        };
        Some(
            div()
                .flex_none()
                .ml(px(f32::from(level) * INDENT))
                .w(px(INDENT))
                .text_size(px(look.size))
                .line_height(px(look.line))
                .text_color(self.tokens.text_muted)
                .child(mark)
                .into_any_element(),
        )
    }

    /// The line at `spot`: its field while it is typed in, and otherwise its text, or `hint` when it has none.
    fn render_line(
        &self,
        spot: Spot,
        item: Item,
        number: usize,
        id: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        let look = self.look(spot);
        let marker = self.marker(item, number, look);
        let line = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_start()
            .children(marker);
        let family = if look.mono { MONO_FONT } else { look::FONT };
        if let Some(writing) = self.writing.as_ref().filter(|writing| writing.spot == spot) {
            return div()
                .w_full()
                .flex_none()
                .px(px(space::GROUPS + FOCUS_RING))
                .py(px(LINE_PAD + FOCUS_RING))
                .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                    if this.join_previous(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(
                    line.child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            // The text stays where it is while it turns into a field and back.
                            .ml(px(-FIELD_INSET_X))
                            .mr(px(-FIELD_INSET_X - FOCUS_RING - CARET_ROOM))
                            .my(px(-FIELD_INSET_Y))
                            .font_family(family)
                            .font_weight(look.weight)
                            .child(ui::inline_textarea_sized(
                                &writing.input,
                                look.size,
                                look.line / look.size,
                            )),
                    ),
                )
                .into_any_element();
        }
        let text = self.text_at(spot);
        let empty = text.trim().is_empty();
        let shown: SharedString = if empty {
            self.placeholder(spot).into()
        } else {
            text.into()
        };
        let color = if empty || look.muted {
            tokens.text_muted
        } else {
            tokens.text
        };
        ui::plain_button(id)
            .w_full()
            .flex_none()
            .px(px(space::GROUPS))
            .py(px(LINE_PAD))
            .justify_start()
            .rounded_none()
            .accessibility_label(shown.clone())
            .child(
                line.child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .whitespace_normal()
                        .text_left()
                        .font_family(family)
                        .text_size(px(look.size))
                        .line_height(px(look.line))
                        .font_weight(look.weight)
                        .text_color(color)
                        .child(shown),
                ),
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.begin(spot, 0, window, cx)
                }),
            )
            .into_any_element()
    }

    /// A row that names what is not text: an image, a diagram, a table.
    fn render_named(&self, icon: IconName, name: String) -> AnyElement {
        div()
            .w_full()
            .flex_none()
            .min_h(px(TAP))
            .px(px(space::GROUPS))
            .flex()
            .items_center()
            .gap(px(space::ROWS))
            .child(look::icon(
                icon,
                self.tokens.text_muted,
                look::Icon::Control,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .phone_text(look::Text::Body)
                    .text_color(self.tokens.text_muted)
                    .child(name),
            )
            .into_any_element()
    }

    /// Adds the lines of `place` to `rows`, with the place for a new one at the end. Returns the row being typed in.
    fn render_blocks(
        &self,
        place: Place,
        rows: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let blocks = self.blocks(place);
        let prefix = match place {
            Place::Page => "page".to_string(),
            Place::Slide(slide, region) => format!("slide-{}-{region:?}", slide.0),
        };
        // Named by the paper's own rules, which only read the blocks.
        let mut named = Paper::new(ModelId(String::new()), "");
        named.blocks = blocks.to_vec();
        let typed = self.writing.as_ref().map(|writing| writing.spot);
        let mut active = None;
        let mut new_line = |after: Option<BlockId>,
                            number: usize,
                            rows: &mut Vec<AnyElement>,
                            cx: &mut Context<Self>| {
            let Some(spot @ Spot::After(typed_in, at, item)) = typed else {
                return None;
            };
            if typed_in != place || at != after {
                return None;
            }
            active = Some(rows.len());
            let id = format!("phone-write-{prefix}-new");
            rows.push(self.render_line(spot, item, number, id.into(), cx));
            active
        };
        let mut row = new_line(None, 1, rows, cx);
        let mut numbers: Vec<usize> = Vec::new();
        for block in blocks {
            let item = match &block.kind {
                BlockKind::ListItem { ordered, level, .. } => Some((*ordered, *level)),
                _ => None,
            };
            let depth = item.map_or(0, |(_, level)| usize::from(level) + 1);
            numbers.resize(depth, 0);
            if let Some(number) = numbers.last_mut() {
                *number += 1;
            }
            let number = numbers.last().copied().unwrap_or_default();
            let spot = Spot::Block(place, block.id);
            if typed == Some(spot) {
                row = Some(rows.len());
            }
            if block.kind.is_text() {
                let id = format!("phone-write-{prefix}-{}", block.id.0);
                rows.push(self.render_line(spot, item, number, id.into(), cx));
            } else {
                let (icon, name) =
                    crate::paper::comments::block_label(&named, self.doc.project_ref(), block.id);
                let name = if name.is_empty() {
                    kind_name(&block.kind).to_string()
                } else {
                    name
                };
                rows.push(self.render_named(icon, name));
            }
            row = new_line(Some(block.id), number + 1, rows, cx).or(row);
        }
        let last = blocks.last().map(|block| block.id);
        let at_end =
            matches!(typed, Some(Spot::After(typed_in, at, _)) if typed_in == place && at == last);
        // A slide whose only line is still empty already says where to write.
        let waiting = place != Place::Page
            && blocks
                .last()
                .is_some_and(|block| block.kind.text().is_some_and(str::is_empty));
        if !at_end && !waiting {
            let id = format!("phone-write-{prefix}-end");
            let spot = Spot::After(place, last, None);
            rows.push(self.render_line(spot, None, 1, id.into(), cx));
        }
        row
    }

    fn render_slide_header(
        &self,
        slide: SlideId,
        number: usize,
        only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        div()
            .w_full()
            .flex_none()
            .h(px(TAP))
            .pl(px(space::GROUPS))
            .pr(px(space::INSIDE))
            .when(number > 1, |header| {
                header
                    .mt(px(space::GROUPS))
                    .border_t_1()
                    .border_color(tokens.hairline)
            })
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .phone_text(look::Text::Label)
                    .text_color(tokens.text_muted)
                    .child(tr!("phone.slide_n", n = number)),
            )
            .when(!only, |header| {
                header.child(
                    look::icon_button(
                        SharedString::from(format!("phone-write-delete-{}", slide.0)),
                        IconName::Trash,
                        tokens.text_muted,
                        look::Icon::Control,
                    )
                    .tooltip(tr!("phone.delete_slide"))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.remove_slide(slide, cx)
                        }),
                    ),
                )
            })
            .into_any_element()
    }

    /// Every row of the page, and which one is typed in.
    fn render_rows(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, Option<usize>) {
        let mut rows = Vec::new();
        let mut active = None;
        let Some(presentation) = self.doc.presentation() else {
            active = self.render_blocks(Place::Page, &mut rows, cx);
            return (rows, active);
        };
        let typed = self.writing.as_ref().map(|writing| writing.spot);
        let only = presentation.slides.len() == 1;
        for (i, slide) in presentation.slides.iter().enumerate() {
            rows.push(self.render_slide_header(slide.id, i + 1, only, cx));
            if slide.layout != SlideLayout::Blank {
                let spot = Spot::Title(slide.id);
                if typed == Some(spot) {
                    active = Some(rows.len());
                }
                let id = format!("phone-write-title-{}", slide.id.0);
                rows.push(self.render_line(spot, None, 1, id.into(), cx));
            }
            for region in regions(slide) {
                let place = Place::Slide(slide.id, *region);
                active = self.render_blocks(place, &mut rows, cx).or(active);
            }
            if let Some(diagram) = &slide.diagram {
                let name = self
                    .doc
                    .project_ref()
                    .model(&diagram.model)
                    .map(|model| model.diagram.name.clone())
                    .unwrap_or_default();
                rows.push(self.render_named(IconName::Network, name));
            }
        }
        rows.push(
            div()
                .flex_none()
                .px(px(space::GROUPS))
                .pt(px(space::SECTIONS))
                .flex()
                .child(
                    look::button(
                        &self.tokens,
                        "phone-write-new-slide",
                        ui::ButtonVariant::Secondary,
                        Some(IconName::Plus),
                        tr!("phone.new_slide"),
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.add_slide(window, cx)),
                    ),
                )
                .into_any_element(),
        );
        (rows, active)
    }
}

impl Render for Writer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.starts) {
            if let Some(spot) = self.first_spot() {
                self.begin(spot, 0, window, cx);
            }
        }
        let tokens = self.tokens;
        let insets = super::insets(window);
        self.follow |= self.bottom != insets.bottom && self.writing.is_some();
        self.bottom = insets.bottom;
        let (rows, active) = self.render_rows(cx);
        if let Some(row) = active.filter(|_| self.follow) {
            self.scroll.scroll_to_item(row);
        }
        self.follow = false;
        let paper = self.doc.paper().is_some();
        div()
            .size_full()
            .flex()
            .flex_col()
            .pt(insets.top)
            .pb(insets.bottom)
            .bg(tokens.chrome)
            .child(self.render_bar(cx))
            .when_some(self.unsaved.clone(), |page, reason| {
                page.child(
                    div()
                        .flex_none()
                        .px(px(space::GROUPS))
                        .py(px(space::RELATED))
                        .bg(tokens.danger_wash)
                        .text_color(tokens.danger)
                        .phone_text(look::Text::Support)
                        .child(reason),
                )
            })
            .child(
                div()
                    .id("phone-writer-page")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pt(px(space::ROWS))
                    .flex()
                    .flex_col()
                    .children(rows)
                    .when(paper, |page| {
                        page.child(
                            ui::plain_button("phone-write-below")
                                .w_full()
                                .flex_1()
                                .min_h(px(TAIL))
                                .rounded_none()
                                .accessibility_label(tr!("phone.write_here"))
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    let last = this.blocks(Place::Page).last().map(|b| b.id);
                                    let spot = Spot::After(Place::Page, last, None);
                                    this.begin(spot, 0, window, cx);
                                })),
                        )
                    })
                    .when(!paper, |page| {
                        page.child(div().flex_none().h(px(space::REGION)))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_paragraph_stays_one_until_a_line_is_added() {
        let page = || {
            let mut paper = Paper::new(ModelId("m1".into()), "doc");
            let block = paper.push(BlockKind::paragraph("one\ntwo"));
            (paper, Spot::Block(Place::Page, block))
        };
        let (mut paper, spot) = page();
        write_list(&mut paper, spot, "one\ntwo", "one\ntwo!");
        assert_eq!(paper.blocks.len(), 1);
        let (mut paper, spot) = page();
        write_list(&mut paper, spot, "one\ntwo", "one\ntwo\nthree");
        assert_eq!(paper.blocks.len(), 3);
    }

    #[test]
    fn a_name_is_the_first_line_cut_between_words() {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        paper.push(BlockKind::heading(1, " "));
        paper.push(BlockKind::paragraph(&"word ".repeat(30)));
        let mut project = cardinal_core::project::Project::new("doc");
        project.papers.push(paper);
        let name = first_words(&Document::from_project(1, project)).unwrap();
        assert!(name.chars().count() <= NAME_CHARS && name.ends_with("word"));
    }

    #[test]
    fn only_the_names_the_app_gives_are_replaced() {
        let untitled = tr!("paper.untitled");
        assert!(given_name(untitled));
        assert!(given_name(&format!("{untitled} 2")));
        assert!(!given_name(&format!("{untitled} of mine")));
        assert!(!given_name("Budget"));
    }
}

//! Writing on the page, as in a word processor: the caret and the selection drawn over the laid-out pages, the
//! mouse placing and dragging them across blocks and pages, the keys that move and edit, the platform's text input
//! (dead keys, accents, IME composition), the clipboard and the formatting shortcuts.
//!
//! The caret lives in the document ([`crate::doc::Document::paper_selection`]) so undo puts it back. Its place on
//! the page comes from the text map of the last layout; while a newer revision is being laid out, the caret stands
//! on the older pages.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use cardinal_core::model::Flag;
use cardinal_core::paper::selection::{self, Position, Selection, Target, Unit};
use cardinal_core::paper::typing::{self, PendingMarks};
use cardinal_core::paper::undo::EditKind;
use cardinal_core::paper::{BlockKind, Paper};
use cardinal_i18n::tr;
use cardinal_paper::{PageRect, TextMap};
use gpui::{
    point, px, size, Bounds, ClipboardItem, Context, EntityInputHandler, Pixels, Point, Rgba, Task,
    UTF16Selection, Window,
};

use super::{PAGE_GAP, SCROLL_MARGIN};
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// How long the caret shows, then hides, when the system does not say: the Windows default.
const DEFAULT_BLINK: Duration = Duration::from_millis(530);
/// How often a drag past the edge of the pages scrolls them.
const TICK: Duration = Duration::from_millis(16);
/// Share of the distance past the edge a drag scrolls by each tick.
const EDGE_SPEED: f32 = 0.35;
/// Opacity of the selection's wash over the page.
const SELECTION_ALPHA: f32 = 0.3;

/// A style the shortcuts give the text blocks of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaperStyle {
    Paragraph,
    Heading(u8),
    Bullets,
    Numbers,
}

impl PaperStyle {
    fn kind(self) -> BlockKind {
        match self {
            PaperStyle::Paragraph => BlockKind::paragraph(""),
            PaperStyle::Heading(level) => BlockKind::heading(level, ""),
            PaperStyle::Bullets | PaperStyle::Numbers => BlockKind::ListItem {
                ordered: self == PaperStyle::Numbers,
                level: 0,
                text: cardinal_core::model::RichText::new(""),
            },
        }
    }
}

/// How a drag grows the selection: by character, or by whole words or paragraphs after a double or triple click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grain {
    Character,
    Word,
    Paragraph,
}

/// A drag with the left button: how it grows, and what the click that started it selected.
#[derive(Clone, Copy, Debug)]
struct Drag {
    grain: Grain,
    origin: Selection,
}

/// Where the caret goes on a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Back(Unit),
    Forward(Unit),
    Up,
    Down,
    LineStart,
    LineEnd,
    DocumentStart,
    DocumentEnd,
    PageUp,
    PageDown,
}

/// The state of writing on the page that is not in the document.
#[derive(Default)]
pub(crate) struct TextState {
    /// Styles chosen at the caret, such as Ctrl+B before typing.
    pub marks: PendingMarks,
    /// The x, in points, that a run of Up and Down keeps.
    goal_x: Option<f32>,
    drag: Option<Drag>,
    /// Where the pointer was last seen while dragging, in window pixels.
    pointer: Point<Pixels>,
    /// The text the platform's input method is composing, as bytes of the caret's text.
    marked: Option<Range<usize>>,
    /// Whether the caret shows in this phase of its blink.
    pub caret_on: bool,
    blink: Option<Task<()>>,
    edge_scroll: Option<Task<()>>,
}

/// How long the caret shows, then hides, as the system sets it; `None` when the system turns blinking off.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn blink_interval() -> Option<Duration> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime;
    // SAFETY: GetCaretBlinkTime takes no arguments and only reads a setting of the session.
    let millis = unsafe { GetCaretBlinkTime() };
    match millis {
        // INFINITE: the user turned blinking off.
        u32::MAX => None,
        // The call failed.
        0 => Some(DEFAULT_BLINK),
        millis => Some(Duration::from_millis(u64::from(millis))),
    }
}

#[cfg(not(windows))]
pub(crate) fn blink_interval() -> Option<Duration> {
    Some(DEFAULT_BLINK)
}

/// The UTF-16 index of byte `offset` of `text`.
fn to_utf16(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .map_or(0, |head| head.encode_utf16().count())
}

/// The byte of `text` at UTF-16 index `units`.
fn from_utf16(text: &str, units: usize) -> usize {
    let mut count = 0;
    for (index, c) in text.char_indices() {
        if count >= units {
            return index;
        }
        count += c.len_utf16();
    }
    text.len()
}

impl Workspace {
    /// The caret and selection in the open paper, when there is one and it still names its text.
    pub(crate) fn paper_caret(&self) -> Option<Selection> {
        let doc = self.doc()?;
        doc.paper_selection?.clamped(doc.paper()?)
    }

    /// The block the caret is in.
    pub(crate) fn paper_writing(&self) -> Option<cardinal_core::paper::BlockId> {
        self.paper_caret().map(|s| s.focus.target.block())
    }

    /// The selected bytes when the selection lies inside one block's own text (not a table cell).
    pub(crate) fn paper_block_range(
        &self,
    ) -> Option<(cardinal_core::paper::BlockId, Range<usize>)> {
        let selection = self.paper_caret()?;
        let (Target::Block(block), Target::Block(other)) =
            (selection.anchor.target, selection.focus.target)
        else {
            return None;
        };
        if block != other {
            return None;
        }
        let (from, to) = (selection.anchor.offset, selection.focus.offset);
        Some((block, from.min(to)..from.max(to)))
    }

    /// Where the text lies on the pages: as last laid out, with the edit drawn ahead of the layout when there is one.
    pub(crate) fn paper_text_map(&self) -> Option<Arc<TextMap>> {
        let layout = self.current_layout()?;
        let ahead = self
            .paper
            .ahead
            .as_ref()
            .filter(|ahead| ahead.layout_rev == layout.rev);
        Some(ahead.map_or_else(|| layout.text.clone(), |ahead| ahead.map.clone()))
    }

    /// The text the caret stands in.
    fn paper_focus_text(&self) -> Option<(Target, String)> {
        let selection = self.paper_caret()?;
        let paper = self.doc()?.paper()?;
        let text = selection::text(paper, selection.focus.target)?;
        Some((selection.focus.target, text.to_string()))
    }

    /// Puts the caret and selection at `selection`, or takes them away. Pending styles and the composition end, the
    /// typing run is sealed, and the caret shows at once.
    pub(crate) fn paper_select(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.paper_selection = selection;
            doc.seal_paper();
        }
        if let Some(selection) = selection {
            self.paper.selected = Some(selection.focus.target.block());
        }
        self.paper.text.marks.clear();
        self.paper.text.marked = None;
        self.paper_update_slash();
        self.paper_blink(cx);
        cx.notify();
    }

    /// Shows the caret and starts its blink again, as any typing or move does, at the system's blink rate. With
    /// reduced motion, or blinking turned off in the system, the caret stays on.
    pub(crate) fn paper_blink(&mut self, cx: &mut Context<Self>) {
        self.paper.text.caret_on = true;
        let interval = blink_interval().filter(|_| !cx.reduce_motion());
        let Some(interval) = interval.filter(|_| self.paper_caret().is_some()) else {
            self.paper.text.blink = None;
            return;
        };
        self.paper.text.blink = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(interval).await;
            let Some(entity) = this.upgrade() else { return };
            let going = entity.update(cx, |this, cx| {
                if this.paper_caret().is_none() || !this.paper_is_open() {
                    this.paper.text.caret_on = true;
                    return false;
                }
                this.paper.text.caret_on = !this.paper.text.caret_on;
                cx.notify();
                true
            });
            if !going {
                return;
            }
        }));
    }

    /// The page under window point `at`, or the nearest one, and the point on it in points.
    fn paper_page_point(&self, at: Point<Pixels>) -> Option<(usize, f32, f32)> {
        let scale = self.paper_scale();
        let bounds = self.paper.page_bounds.borrow();
        let distance = |b: &Bounds<Pixels>| {
            let (top, bottom) = (f32::from(b.top()), f32::from(b.bottom()));
            let y = f32::from(at.y);
            (top - y).max(y - bottom).max(0.0)
        };
        let (page, area) = bounds
            .iter()
            .enumerate()
            .filter(|(_, b)| b.size.height > px(0.0))
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))?;
        Some((
            page,
            f32::from(at.x - area.origin.x) / scale,
            f32::from(at.y - area.origin.y) / scale,
        ))
    }

    /// The caret position under window point `at`.
    fn paper_position_at(&self, at: Point<Pixels>) -> Option<Position> {
        let (page, x, y) = self.paper_page_point(at)?;
        self.paper_text_map()?.position_at(page, x, y)
    }

    /// A press of the left button on page `page`: places the caret, selects a word on a double click and a
    /// paragraph on a triple one, extends the selection with Shift, selects a block that holds no text, and follows
    /// a link with Ctrl.
    pub(crate) fn paper_mouse_down(
        &mut self,
        page: usize,
        event: &gpui::MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.paper.insert = None;
        if self.paper_stop_autoscroll(cx) {
            return;
        }
        if self.paper_grid() {
            self.paper.zoom = 1.0;
            self.paper.scroll_to = Some(page);
            cx.notify();
            return;
        }
        self.paper.focus.focus(window, cx);
        let Some(bounds) = self.paper.page_bounds.borrow().get(page).copied() else {
            return;
        };
        let scale = self.paper_scale();
        let y = f32::from(event.position.y - bounds.origin.y) / scale;
        let x = f32::from(event.position.x - bounds.origin.x) / scale;
        // A footnote sits at the foot of the page, far from the block it belongs to.
        let note = self
            .paper_text_map()
            .and_then(|map| map.note_at(page, x, y));
        let block = note
            .map(|position| position.target.block())
            .or_else(|| self.current_layout().and_then(|l| l.block_at(page, y)));
        let text_block = block
            .and_then(|b| self.doc()?.paper()?.block(b).map(|b| b.kind.clone()))
            .is_some_and(|kind| kind.text().is_some() || matches!(kind, BlockKind::Table { .. }));
        let position = self
            .paper_text_map()
            .and_then(|map| map.position_at(page, x, y));
        if let Some(block) = block.filter(|_| !text_block) {
            self.paper_select(None, cx);
            self.paper.selected = Some(block);
            return;
        }
        let Some(position) = position else { return };
        if event.modifiers.secondary(cx)
            && self.paper_follow_link(position.target.block(), Some(position.offset), cx)
        {
            return;
        }
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return;
        };
        let (grain, selection) = match event.click_count {
            0 | 1 => {
                let shift = event.modifiers.shift;
                let selection = match self.paper_caret().filter(|_| shift) {
                    Some(old) => old.extended_to(position),
                    None => Selection::caret(position),
                };
                (Grain::Character, selection)
            }
            2 => (
                Grain::Word,
                selection::word_at(paper, &position).unwrap_or(Selection::caret(position)),
            ),
            _ => (
                Grain::Paragraph,
                selection::paragraph_at(paper, &position).unwrap_or(Selection::caret(position)),
            ),
        };
        let origin = if grain == Grain::Character {
            Selection::caret(selection.anchor)
        } else {
            selection
        };
        self.paper.text.drag = Some(Drag { grain, origin });
        self.paper.text.pointer = event.position;
        self.paper.text.goal_x = None;
        self.paper_select(Some(selection), cx);
    }

    /// The selection a drag from `drag` to `position` makes.
    fn dragged(&self, drag: &Drag, position: Position) -> Option<Selection> {
        let paper = self.doc()?.paper()?;
        let (start, end) = drag.origin.ordered(paper)?;
        let unit = match drag.grain {
            Grain::Character => return Some(Selection::new(drag.origin.anchor, position)),
            Grain::Word => selection::word_at(paper, &position)?,
            Grain::Paragraph => selection::paragraph_at(paper, &position)?,
        };
        let (unit_start, unit_end) = unit.ordered(paper)?;
        let before = selection::compare(paper, &unit_start, &start)? == std::cmp::Ordering::Less;
        Some(if before {
            Selection::new(end, unit_start)
        } else {
            Selection::new(start, later(paper, unit_end, end))
        })
    }

    /// The pointer moved to `at` anywhere in the window: a drag grows the selection, and past the top or bottom of
    /// the pages it scrolls them.
    pub(crate) fn paper_pointer_moved(
        &mut self,
        at: Point<Pixels>,
        pressed: bool,
        cx: &mut Context<Self>,
    ) {
        self.paper_autoscroll_pointer(at, cx);
        let Some(drag) = self.paper.text.drag else {
            return;
        };
        if !pressed {
            self.paper.text.drag = None;
            self.paper.text.edge_scroll = None;
            return;
        }
        self.paper.text.pointer = at;
        self.paper_drag_to(drag, at, cx);
        if self.paper_edge_overshoot(at) != 0.0 && self.paper.text.edge_scroll.is_none() {
            self.paper.text.edge_scroll = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(TICK).await;
                let Some(entity) = this.upgrade() else { return };
                let going = entity.update(cx, |this, cx| this.paper_edge_tick(cx));
                if !going {
                    return;
                }
            }));
        }
    }

    fn paper_drag_to(&mut self, drag: Drag, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(position) = self.paper_position_at(at) else {
            return;
        };
        let Some(selection) = self.dragged(&drag, position) else {
            return;
        };
        if self.paper_caret() == Some(selection) {
            return;
        }
        if let Some(doc) = self.doc_mut() {
            doc.paper_selection = Some(selection);
        }
        self.paper.selected = Some(selection.focus.target.block());
        self.paper_blink(cx);
        cx.notify();
    }

    /// How far, in pixels, `at` is above (negative) or below (positive) the visible pages; 0 between.
    fn paper_edge_overshoot(&self, at: Point<Pixels>) -> f32 {
        let view = self.paper.scroll.bounds();
        let y = f32::from(at.y);
        let (top, bottom) = (f32::from(view.top()), f32::from(view.bottom()));
        if view.size.height <= px(0.0) {
            0.0
        } else if y < top {
            y - top
        } else if y > bottom {
            y - bottom
        } else {
            0.0
        }
    }

    /// One tick of a drag past the edge of the pages: scrolls them and grows the selection. Returns whether to go on.
    fn paper_edge_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.paper.text.drag else {
            self.paper.text.edge_scroll = None;
            return false;
        };
        let at = self.paper.text.pointer;
        let overshoot = self.paper_edge_overshoot(at);
        if overshoot == 0.0 {
            self.paper.text.edge_scroll = None;
            return false;
        }
        self.paper_scroll_by(overshoot * EDGE_SPEED);
        self.paper_drag_to(drag, at, cx);
        cx.notify();
        true
    }

    /// Scrolls the pages by `dy` pixels, within their extent.
    pub(crate) fn paper_scroll_by(&mut self, dy: f32) {
        let scroll = &self.paper.scroll;
        let max = f32::from(scroll.max_offset().y);
        let y = (f32::from(scroll.offset().y) - dy).clamp(-max, 0.0);
        scroll.set_offset(point(scroll.offset().x, px(y)));
    }

    /// The left button came up: the drag ends.
    pub(crate) fn paper_mouse_up(&mut self) {
        self.paper.text.drag = None;
        self.paper.text.edge_scroll = None;
    }

    /// The top of page `page` on the desk, in pixels from the top of the scrolled content.
    fn paper_page_top(&self, page: usize) -> f32 {
        let scale = self.paper_scale();
        let Some(layout) = self.current_layout() else {
            return 0.0;
        };
        PAGE_GAP
            + layout
                .pages
                .iter()
                .take(page)
                .map(|p| p.h * scale + PAGE_GAP)
                .sum::<f32>()
    }

    /// The page and point, in points, at `y` pixels down the desk and `x` points across.
    fn paper_desk_point(&self, x: f32, y: f32) -> Option<(usize, f32, f32)> {
        let layout = self.current_layout()?;
        let scale = self.paper_scale();
        let mut top = PAGE_GAP;
        let last = layout.pages.len().checked_sub(1)?;
        for (index, page) in layout.pages.iter().enumerate() {
            let bottom = top + page.h * scale;
            if y < bottom + PAGE_GAP || index == last {
                return Some((index, x, ((y - top) / scale).clamp(0.0, page.h)));
            }
            top = bottom + PAGE_GAP;
        }
        None
    }

    /// The caret's box on its page, in points.
    fn paper_caret_rect(&self) -> Option<PageRect> {
        let selection = self.paper_caret()?;
        self.paper_text_map()?.caret(&selection.focus)
    }

    /// Scrolls the pages so the caret is in view.
    pub(crate) fn paper_reveal_caret(&mut self) {
        if self.paper_grid() {
            return;
        }
        let Some(rect) = self.paper_caret_rect() else {
            return;
        };
        let scale = self.paper_scale();
        let top = self.paper_page_top(rect.page) + rect.y * scale;
        let bottom = top + rect.h * scale;
        let scroll = &self.paper.scroll;
        let view = f32::from(scroll.bounds().size.height);
        if view <= 0.0 {
            return;
        }
        let shown = -f32::from(scroll.offset().y);
        let margin = SCROLL_MARGIN.min(view / 4.0);
        let wanted = if top < shown + margin {
            top - margin
        } else if bottom > shown + view - margin {
            bottom - view + margin
        } else {
            return;
        };
        let max = f32::from(scroll.max_offset().y);
        scroll.set_offset(point(scroll.offset().x, px(-wanted.clamp(0.0, max))));
    }

    /// Where `motion` takes the caret from `from`.
    fn paper_moved(&mut self, from: Position, motion: Motion) -> Option<Position> {
        let map = self.paper_text_map();
        let paper = self.doc()?.paper()?;
        let target_edge = |position: &Position, end: bool| {
            let length = selection::text(paper, position.target).map_or(0, str::len);
            Position::new(position.target, if end { length } else { 0 })
        };
        Some(match motion {
            Motion::Back(unit) => selection::step(paper, &from, unit, false),
            Motion::Forward(unit) => selection::step(paper, &from, unit, true),
            Motion::LineStart | Motion::LineEnd => {
                let end = motion == Motion::LineEnd;
                let line = map
                    .as_ref()
                    .and_then(|map| map.lines().get(map.line_of(&from)?).cloned());
                match line {
                    Some(line) => {
                        Position::new(from.target, if end { line.end() } else { line.start() })
                    }
                    None => target_edge(&from, end),
                }
            }
            Motion::DocumentStart => selection::start(paper)?,
            Motion::DocumentEnd => selection::end(paper)?,
            Motion::Up | Motion::Down => {
                let down = motion == Motion::Down;
                let map = map?;
                let x = match self.paper.text.goal_x {
                    Some(x) => x,
                    None => map.caret(&from)?.x,
                };
                let to = map
                    .vertical(&from, x, down)
                    .unwrap_or_else(|| target_edge(&from, down));
                self.paper.text.goal_x = Some(x);
                to
            }
            Motion::PageUp | Motion::PageDown => {
                let map = map?;
                let rect = map.caret(&from)?;
                let x = self.paper.text.goal_x.unwrap_or(rect.x);
                let scale = self.paper_scale();
                let view = f32::from(self.paper.scroll.bounds().size.height).max(100.0);
                let delta = if motion == Motion::PageDown {
                    view
                } else {
                    -view
                };
                let y = self.paper_page_top(rect.page) + (rect.y + rect.h / 2.0) * scale + delta;
                let (page, px_x, py) = self.paper_desk_point(x, y)?;
                self.paper_scroll_by(delta);
                self.paper.text.goal_x = Some(x);
                map.position_at(page, px_x, py)?
            }
        })
    }

    /// Moves the caret, or with `extend` the focus of the selection, by `motion`.
    fn paper_move(&mut self, motion: Motion, extend: bool, cx: &mut Context<Self>) {
        let Some(selection) = self.paper_caret() else {
            return;
        };
        let vertical = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        );
        if !vertical {
            self.paper.text.goal_x = None;
        }
        let collapse = !extend
            && !selection.is_collapsed()
            && matches!(
                motion,
                Motion::Back(Unit::Character) | Motion::Forward(Unit::Character)
            );
        let moved = if collapse {
            let Some((start, end)) = self.doc().and_then(|d| selection.ordered(d.paper()?)) else {
                return;
            };
            Selection::caret(if motion == Motion::Back(Unit::Character) {
                start
            } else {
                end
            })
        } else {
            let Some(to) = self.paper_moved(selection.focus, motion) else {
                return;
            };
            if extend {
                selection.extended_to(to)
            } else {
                Selection::caret(to)
            }
        };
        let goal = self.paper.text.goal_x;
        self.paper_select(Some(moved), cx);
        self.paper.text.goal_x = goal.filter(|_| vertical);
        self.paper_reveal_caret();
    }

    /// Runs an edit of the text at the selection as an undo step named `label`, then shows the caret where it
    /// left it. Returns whether the paper changed.
    pub(crate) fn paper_edit_text(
        &mut self,
        label: &str,
        kind: EditKind,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Paper, &Selection) -> Option<Selection>,
    ) -> bool {
        let Some(doc) = self.doc_mut() else {
            return false;
        };
        if !doc.edit_paper_text(label, kind, change) {
            return false;
        }
        if let Some(block) = self.paper_writing() {
            self.paper.selected = Some(block);
        }
        self.paper.text.goal_x = None;
        self.paper_update_slash();
        self.paper_blink(cx);
        self.paper_reveal_caret();
        cx.notify();
        true
    }

    /// Types `text` over the selection, or over bytes `replaced` of the caret's text. With `composing` the text is
    /// the input method's composition, which the next input replaces.
    fn paper_type(
        &mut self,
        text: &str,
        replaced: Option<Range<usize>>,
        composing: Option<Option<Range<usize>>>,
        cx: &mut Context<Self>,
    ) {
        let Some(selection) = self.paper_caret() else {
            return;
        };
        let selection = match replaced {
            Some(range) => Selection::new(
                Position::new(selection.focus.target, range.start),
                Position::new(selection.focus.target, range.end),
            ),
            None => selection,
        };
        let Some(start) = self
            .doc()
            .and_then(|d| selection.ordered(d.paper()?))
            .map(|(start, _)| start)
        else {
            return;
        };
        if let Some(doc) = self.doc_mut() {
            doc.paper_selection = Some(selection);
        }
        let marks = self.paper.text.marks.marks().to_vec();
        let changed = self.paper_edit_text(
            tr!("paper.edit.text"),
            EditKind::typing(text),
            cx,
            |paper, at| typing::insert(paper, at, text, &marks),
        );
        if !changed && text.is_empty() {
            self.paper.text.marked = None;
            return;
        }
        self.paper.text.marks.clear();
        if let Some(inner) = composing {
            let marked = start.offset..start.offset + text.len();
            if let Some(inner) = inner {
                let caret = start.offset + from_utf16(text, inner.end);
                if let Some(doc) = self.doc_mut() {
                    doc.paper_selection =
                        Some(Selection::caret(Position::new(start.target, caret)));
                }
            }
            self.paper.text.marked = (!text.is_empty()).then_some(marked);
            return;
        }
        self.paper.text.marked = None;
        if text == " " {
            self.paper_edit_text(tr!("paper.edit.style"), EditKind::Other, cx, |paper, at| {
                typing::autoformat_at(paper, at)
            });
        }
    }

    /// Opens the "/" menu while the caret's paragraph is a slash and a word, and closes it otherwise.
    pub(crate) fn paper_update_slash(&mut self) {
        let query = self
            .paper_caret()
            .filter(|s| s.is_collapsed())
            .and_then(|s| {
                let Target::Block(block) = s.focus.target else {
                    return None;
                };
                let paper = self.doc()?.paper()?;
                let BlockKind::Paragraph { text } = &paper.block(block)?.kind else {
                    return None;
                };
                let query = text.text.strip_prefix('/')?;
                (!query.contains(char::is_whitespace)).then(|| query.to_string())
            });
        self.paper.slash = query.map(|query| super::editor::Slash {
            index: match &self.paper.slash {
                Some(open) if open.query == query => open.index,
                _ => 0,
            },
            query,
        });
    }

    /// The keys of writing: moving the caret, Shift to extend, Enter, Backspace and Delete. Returns whether the key
    /// was used.
    pub(crate) fn paper_text_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.paper_caret().is_none() {
            return false;
        }
        let modifiers = event.keystroke.modifiers;
        let word = modifiers.secondary(cx) || (cfg!(target_os = "macos") && modifiers.alt);
        let unit = if word { Unit::Word } else { Unit::Character };
        let extend = modifiers.shift;
        let motion = match event.keystroke.key.as_str() {
            "left" => Some(Motion::Back(unit)),
            "right" => Some(Motion::Forward(unit)),
            "up" if self.paper.slash.is_some() => {
                self.slash_move(-1, cx);
                return true;
            }
            "down" if self.paper.slash.is_some() => {
                self.slash_move(1, cx);
                return true;
            }
            "up" => Some(Motion::Up),
            "down" => Some(Motion::Down),
            "home" if word => Some(Motion::DocumentStart),
            "end" if word => Some(Motion::DocumentEnd),
            "home" => Some(Motion::LineStart),
            "end" => Some(Motion::LineEnd),
            "pageup" => Some(Motion::PageUp),
            "pagedown" => Some(Motion::PageDown),
            _ => None,
        };
        if let Some(motion) = motion {
            self.paper_move(motion, extend, cx);
            return true;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                if !self.paper_enter(window, cx) {
                    self.paper_edit_text(
                        tr!("paper.edit.split"),
                        EditKind::Other,
                        cx,
                        typing::enter,
                    );
                }
                true
            }
            "backspace" => {
                let collapsed = self.paper_caret().is_some_and(|s| s.is_collapsed());
                let kind = if collapsed {
                    EditKind::DeleteBackward
                } else {
                    EditKind::Other
                };
                self.paper_edit_text(tr!("paper.edit.text"), kind, cx, |paper, at| {
                    typing::delete_backward(paper, at, unit)
                });
                true
            }
            "delete" => {
                let collapsed = self.paper_caret().is_some_and(|s| s.is_collapsed());
                let kind = if collapsed {
                    EditKind::DeleteForward
                } else {
                    EditKind::Other
                };
                self.paper_edit_text(tr!("paper.edit.text"), kind, cx, |paper, at| {
                    typing::delete_forward(paper, at, unit)
                });
                true
            }
            _ => false,
        }
    }

    /// Tab, or Shift+Tab with `back`, as in Docs: in a table, goes to the next (or previous) cell, a new row past the
    /// last one; in a list, nests the selected items one level deeper (or shallower).
    fn paper_tab(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(selection) = self.paper_caret() else {
            return;
        };
        if !matches!(selection.focus.target, Target::Cell { .. }) {
            self.paper_edit_text(
                tr!("paper.edit.indent"),
                EditKind::Other,
                cx,
                |paper, at| typing::indent(paper, at, back),
            );
            return;
        }
        let block = selection.focus.target.block();
        let Some(table) = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(|p| p.block(block))
            .cloned()
        else {
            return;
        };
        let mut scratch = vec![table.clone()];
        let Some(next) = typing::next_cell(&mut scratch, &selection, back) else {
            return;
        };
        if scratch.first() == Some(&table) {
            self.paper_select(Some(next), cx);
            self.paper_reveal_caret();
            return;
        }
        self.paper_edit_text(tr!("paper.edit.row"), EditKind::Other, cx, |paper, at| {
            typing::next_cell(paper, at, back)
        });
    }

    /// Esc: stops the autoscroll, closes the Insert or "/" menu, or collapses the selection to its caret. Returns whether it did either.
    pub(crate) fn paper_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if self.paper_stop_autoscroll(cx) || self.paper.insert.take().is_some() {
            cx.notify();
            return true;
        }
        if self.paper.slash.take().is_some() {
            cx.notify();
            return true;
        }
        match self.paper_caret() {
            Some(selection) if !selection.is_collapsed() => {
                self.paper_select(Some(Selection::caret(selection.focus)), cx);
                true
            }
            _ => false,
        }
    }

    /// Ctrl+A: selects the whole document's text.
    pub(crate) fn paper_select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(selection::select_all);
        self.paper.focus.focus(window, cx);
        self.paper_select(all, cx);
    }

    /// Ctrl+C and Ctrl+X: puts the selected text on the clipboard as plain text and as HTML with its styles; with
    /// `cut`, also deletes it.
    pub(crate) fn paper_copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(selection) = self.paper_caret().filter(|s| !s.is_collapsed()) else {
            return;
        };
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return;
        };
        let text = typing::selected_text(paper, &selection);
        let html = cardinal_core::paper::html::to_html(paper, &selection);
        cx.write_to_clipboard(super::clipboard::item(text, &html));
        // Without the system's HTML, other programs paste the plain text, which is already there.
        super::clipboard::add_html(&html);
        if cut {
            self.paper_edit_text(tr!("paper.edit.cut"), EditKind::Other, cx, |paper, at| {
                typing::delete_selection(paper, at)
            });
        }
    }

    /// Ctrl+V: pastes the clipboard over the selection: its HTML with the styles a paper can show when there is
    /// some, else its text, a line break starting a new block. With `plain` (Ctrl+Shift+V), only the text.
    pub(crate) fn paper_paste(&mut self, plain: bool, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            self.paper_paste_item(&item, plain, cx);
            return;
        }
        let read = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let item = read.await.ok().flatten();
            let (Some(item), Some(this)) = (item, this.upgrade()) else {
                return;
            };
            this.update(cx, |this, cx| this.paper_paste_item(&item, plain, cx));
        })
        .detach();
    }

    fn paper_paste_item(&mut self, item: &ClipboardItem, plain: bool, cx: &mut Context<Self>) {
        let html = super::clipboard::html_of(item).or_else(super::clipboard::read_html);
        let blocks = html
            .filter(|_| !plain)
            .map(|html| cardinal_core::paper::html::from_html(&html))
            .filter(|blocks| !blocks.is_empty());
        if let Some(blocks) = blocks {
            self.paper_edit_text(tr!("paper.edit.paste"), EditKind::Other, cx, |paper, at| {
                typing::insert_blocks(paper, at, &blocks)
            });
            return;
        }
        if let Some(text) = item.text() {
            self.paper_paste_text(&text, cx);
        }
    }

    fn paper_paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = text.replace("\r\n", "\n");
        let marks = self.paper.text.marks.marks().to_vec();
        self.paper_edit_text(tr!("paper.edit.paste"), EditKind::Other, cx, |paper, at| {
            typing::insert(paper, at, &text, &marks)
        });
    }

    /// Ctrl+B, Ctrl+I, Ctrl+U: over a selection, turns `flag` on or off for all of it; at a caret, for the text
    /// typed next.
    pub(crate) fn paper_format(&mut self, flag: Flag, cx: &mut Context<Self>) {
        let Some(selection) = self.paper_caret() else {
            return;
        };
        if selection.is_collapsed() {
            let at_caret = self
                .doc()
                .and_then(|d| d.paper())
                .is_some_and(|paper| typing::has_flag(paper, &selection, flag));
            self.paper.text.marks.toggle(flag, at_caret);
            cx.notify();
            return;
        }
        self.paper_edit_text(tr!("paper.edit.style"), EditKind::Other, cx, |paper, at| {
            typing::toggle_flag(paper, at, flag)
        });
    }

    /// Whether the text typed or selected now has `flag`, as the toolbar shows it.
    pub(crate) fn paper_flag(&self, flag: Flag) -> bool {
        let Some(selection) = self.paper_caret() else {
            return false;
        };
        let has = self
            .doc()
            .and_then(|d| d.paper())
            .is_some_and(|paper| typing::has_flag(paper, &selection, flag));
        if selection.is_collapsed() {
            self.paper.text.marks.flag(flag, has)
        } else {
            has
        }
    }

    /// Gives every text block the selection touches the style `style`.
    pub(crate) fn paper_style(&mut self, style: PaperStyle, cx: &mut Context<Self>) {
        let kind = style.kind();
        self.paper_set_kind(kind, cx);
    }

    /// Gives every text block the selection touches the kind of `kind`, keeping their text.
    pub(crate) fn paper_set_kind(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        self.paper_edit_text(tr!("paper.edit.style"), EditKind::Other, cx, |paper, at| {
            typing::set_kind_in(paper, at, &kind)
        });
    }

    /// The number of words selected.
    pub(crate) fn paper_selected_words(&self) -> usize {
        let Some(selection) = self.paper_caret().filter(|s| !s.is_collapsed()) else {
            return 0;
        };
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return 0;
        };
        typing::selected_text(paper, &selection)
            .split_whitespace()
            .filter(|word| word.chars().any(char::is_alphanumeric))
            .count()
    }

    /// Runs `cmd` on the text of the open paper when it is the editing command of a caret on the page: copy,
    /// cut, paste, select all, the formatting and style shortcuts and Esc. Returns whether it did.
    pub(crate) fn paper_text_cmd(
        &mut self,
        cmd: &crate::commands::Cmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use crate::commands::Cmd;
        if !self.paper_is_open() || !self.paper.focus.is_focused(window) {
            return false;
        }
        let writing = self.paper_caret().is_some();
        match cmd {
            Cmd::SelectAll => self.paper_select_all(window, cx),
            Cmd::Cancel => return self.paper_escape(cx),
            Cmd::Copy
            | Cmd::Cut
            | Cmd::Paste
            | Cmd::PastePlain
            | Cmd::Format(_)
            | Cmd::PaperStyle(_)
                if !writing =>
            {
                return matches!(cmd, Cmd::PaperStyle(_) | Cmd::Format(_));
            }
            Cmd::Copy => self.paper_copy(false, cx),
            Cmd::Cut => self.paper_copy(true, cx),
            Cmd::Paste => self.paper_paste(false, cx),
            Cmd::PastePlain => self.paper_paste(true, cx),
            Cmd::Indent(back) if writing => self.paper_tab(*back, cx),
            Cmd::Format(flag) => self.paper_format(*flag, cx),
            Cmd::PaperStyle(style) => self.paper_style(*style, cx),
            _ => return false,
        }
        true
    }

    /// The caret's box in window pixels, from where its page was last drawn.
    fn paper_caret_window_bounds(&self, position: &Position) -> Option<Bounds<Pixels>> {
        let rect = self.paper_text_map()?.caret(position)?;
        let page = self.paper.page_bounds.borrow().get(rect.page).copied()?;
        let scale = self.paper_scale();
        Some(Bounds::new(
            point(
                page.origin.x + px(rect.x * scale),
                page.origin.y + px(rect.y * scale),
            ),
            size(px(2.0), px(rect.h * scale)),
        ))
    }
}

/// A box drawn over a page: a piece of the selection, or the caret when it has no width. In points.
pub(crate) struct TextMark {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Rgba,
}

impl Workspace {
    /// The selection and, when `caret_shown`, the caret over the pages laid out in `map`. The selection is the
    /// theme's selection colour washed over the page, so the ink under it stays readable on the white paper in
    /// either theme; out of focus it turns grey. The caret takes the ink of the paper's look.
    pub(crate) fn paper_text_marks(
        &self,
        map: &TextMap,
        caret: Option<Selection>,
        focused: bool,
        caret_shown: bool,
        tokens: &Tokens,
    ) -> Vec<TextMark> {
        let Some(selection) = caret else {
            return Vec::new();
        };
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return Vec::new();
        };
        let wash = if focused {
            Rgba {
                a: SELECTION_ALPHA,
                ..tokens.selection
            }
        } else {
            Rgba {
                r: 0.5,
                g: 0.5,
                b: 0.5,
                a: SELECTION_ALPHA * 0.8,
            }
        };
        let mut marks: Vec<TextMark> = map
            .selection(paper, &selection)
            .into_iter()
            .map(|rect| TextMark {
                page: rect.page,
                x: rect.x,
                y: rect.y,
                w: rect.w.max(0.5),
                h: rect.h,
                color: wash,
            })
            .collect();
        if caret_shown {
            let ink = super::aesthetic_of(paper)
                .map(|look| {
                    if tokens.dark {
                        look.on_dark(super::DARK_SHEET)
                    } else {
                        look
                    }
                })
                .and_then(|look| Rgba::try_from(look.colors.ink.as_str()).ok())
                .unwrap_or(tokens.text);
            marks.extend(map.caret(&selection.focus).map(|rect| TextMark {
                page: rect.page,
                x: rect.x,
                y: rect.y,
                w: 0.0,
                h: rect.h,
                color: ink,
            }));
        }
        marks
    }
}

impl EntityInputHandler for Workspace {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (_, text) = self.paper_focus_text()?;
        let (start, end) = (from_utf16(&text, range.start), from_utf16(&text, range.end));
        *adjusted = Some(to_utf16(&text, start)..to_utf16(&text, end));
        text.get(start..end).map(str::to_string)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.paper_caret()?;
        let (target, text) = self.paper_focus_text()?;
        let focus = to_utf16(&text, selection.focus.offset);
        if selection.anchor.target != target {
            return Some(UTF16Selection {
                range: focus..focus,
                reversed: false,
            });
        }
        let anchor = to_utf16(&text, selection.anchor.offset);
        Some(UTF16Selection {
            range: anchor.min(focus)..anchor.max(focus),
            reversed: focus < anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.paper.text.marked.clone()?;
        let (_, text) = self.paper_focus_text()?;
        Some(to_utf16(&text, marked.start)..to_utf16(&text, marked.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.paper.text.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let replaced = match (range, self.paper_focus_text()) {
            (Some(range), Some((_, current))) => {
                Some(from_utf16(&current, range.start)..from_utf16(&current, range.end))
            }
            _ => self.paper.text.marked.clone(),
        };
        self.paper.text.marked = None;
        self.paper_type(text, replaced, None, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let replaced = match (range, self.paper_focus_text()) {
            (Some(range), Some((_, current))) => {
                Some(from_utf16(&current, range.start)..from_utf16(&current, range.end))
            }
            _ => self.paper.text.marked.clone(),
        };
        self.paper_type(new_text, replaced, Some(new_selected_range), cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (target, text) = self.paper_focus_text()?;
        let position = Position::new(target, from_utf16(&text, range.start));
        self.paper_caret_window_bounds(&position)
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let (target, text) = self.paper_focus_text()?;
        let position = self.paper_position_at(at).filter(|p| p.target == target)?;
        Some(to_utf16(&text, position.offset))
    }
}

/// The later of two positions in reading order.
fn later(paper: &Paper, a: Position, b: Position) -> Position {
    match selection::compare(paper, &a, &b) {
        Some(std::cmp::Ordering::Less) => b,
        _ => a,
    }
}

#[cfg(test)]
mod tests {
    use super::{from_utf16, to_utf16};

    #[test]
    fn utf16_indexes_count_accents_and_emoji_as_the_platform_does() {
        let text = "ação 👍 ok";
        assert_eq!(to_utf16(text, "ação ".len()), 5);
        assert_eq!(from_utf16(text, 5), "ação ".len());
        assert_eq!(to_utf16(text, "ação 👍".len()), 7);
        assert_eq!(from_utf16(text, 7), "ação 👍".len());
        assert_eq!(from_utf16(text, 99), text.len());
    }
}

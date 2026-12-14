//! Where a paper's text lies on its laid-out pages, both ways: the caret position under a point of a page, for a
//! click, and the boxes of a caret or a selection, to draw them. Built from the glyphs Typst laid out, each traced
//! back through its span to the literal [`crate::to_typst`] wrote for the text (see [`SourceMap`]).

use std::collections::HashMap;
use std::ops::Range;

use cardinal_core::paper::selection::{self, next_grapheme, Position, Selection, Target};
use cardinal_core::paper::BlockList;
use typst::introspection::{Location, Tag};
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::model::HeadingElem;
use typst::syntax::{LinkedNode, Source, Span, SyntaxKind};
use typst::text::TextItem;

use crate::markup::{Literal, Mapped, SourceMap};

/// A box on a page, in points from the page's top left corner. A caret is a box with no width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageRect {
    /// The page, counted from 0.
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// One line of one text as laid out: the part of a paragraph, heading, list item, quote, code block or table cell
/// that sits on one baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    /// The page, counted from 0.
    pub page: usize,
    pub target: Target,
    pub baseline: f32,
    /// The top and bottom of the line's glyphs: their fonts' ascender and descender.
    pub top: f32,
    pub bottom: f32,
    /// Where the caret can stand, left to right: a byte offset of the target's text and the x of the caret there.
    stops: Vec<(usize, f32)>,
}

impl TextLine {
    pub fn left(&self) -> f32 {
        self.stops.first().map_or(0.0, |(_, x)| *x)
    }

    pub fn right(&self) -> f32 {
        self.stops.last().map_or(0.0, |(_, x)| *x)
    }

    /// The first byte of the target's text on this line, where Home goes.
    pub fn start(&self) -> usize {
        self.stops
            .iter()
            .map(|(offset, _)| *offset)
            .min()
            .unwrap_or(0)
    }

    /// The byte after the last character on this line, where End goes.
    pub fn end(&self) -> usize {
        self.stops
            .iter()
            .map(|(offset, _)| *offset)
            .max()
            .unwrap_or(0)
    }

    /// The x of a caret before byte `offset`. Bytes the page does not show, such as a link's target, stand after
    /// the character shown before them.
    pub fn x_of(&self, offset: usize) -> f32 {
        if let Some((_, x)) = self.stops.iter().find(|(at, _)| *at == offset) {
            return *x;
        }
        self.stops
            .iter()
            .filter(|(at, _)| *at < offset)
            .max_by_key(|(at, _)| *at)
            .map_or(self.left(), |(_, x)| *x)
    }

    /// The caret offset nearest to `x`.
    pub fn offset_at(&self, x: f32) -> usize {
        self.stops
            .iter()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map_or(0, |(offset, _)| *offset)
    }

    fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// How far `x` is from the line's left to right span; 0 inside it.
    fn dx(&self, x: f32) -> f32 {
        (self.left() - x).max(x - self.right()).max(0.0)
    }

    /// How far `y` is from the line's top to bottom; 0 inside it.
    fn dy(&self, y: f32) -> f32 {
        (self.top - y).max(y - self.bottom).max(0.0)
    }

    /// Whether `other` sits beside this line on the same row of the page, as the cells of a table row do.
    fn same_row(&self, other: &TextLine) -> bool {
        self.page == other.page && other.top < self.bottom && other.bottom > self.top
    }
}

/// The text of a laid-out paper, line by line in the order Typst laid it out, which is reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextMap {
    lines: Vec<TextLine>,
}

/// How far beyond its glyphs a line catches a click, as a share of its height: about half the leading between
/// lines.
const REACH: f32 = 0.4;

impl TextMap {
    pub(crate) fn new<'a>(
        frames: impl IntoIterator<Item = &'a Frame>,
        source: &Source,
        map: &SourceMap,
    ) -> Self {
        let mut spans = HashMap::new();
        literal_spans(LinkedNode::new(source.root()), map, &mut spans);
        let mut walker = Walker {
            map,
            spans,
            headings: Vec::new(),
            code: HashMap::new(),
            page: 0,
            lines: Vec::new(),
            whole: None,
        };
        for (page, frame) in frames.into_iter().enumerate() {
            walker.page = page;
            walker.whole = None;
            walker.frame(frame, Transform::identity());
        }
        Self {
            lines: walker.lines,
        }
    }

    pub fn lines(&self) -> &[TextLine] {
        &self.lines
    }

    /// The caret position a click at (`x`, `y`) of page `page` puts: on the line under it, or beside it in the
    /// margins, or the nearest line when the click falls between paragraphs or past the text. `None` when the page
    /// shows no text.
    pub fn position_at(&self, page: usize, x: f32, y: f32) -> Option<Position> {
        let line = self.lines.get(self.line_at(page, x, y)?)?;
        Some(Position::new(line.target, line.offset_at(x)))
    }

    /// The index of the line a click at (`x`, `y`) of page `page` lands on (see [`TextMap::position_at`]).
    pub fn line_at(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        let on_page = || {
            self.lines
                .iter()
                .enumerate()
                .filter(move |(_, line)| line.page == page)
        };
        // A line the click is beside rather than over is out of reach when text right under the click, near it
        // and beside that line, says the click is in another column or table cell.
        let other_column = |line: &TextLine| {
            line.dx(x) > 0.0
                && on_page().any(|(_, other)| {
                    other.dx(x) == 0.0
                        && other.dy(y) <= other.height() * 3.0
                        && (other.right() <= line.left() || other.left() >= line.right())
                })
        };
        let nearest = |reach: f32| {
            on_page()
                .filter(|(_, line)| line.dy(y) <= line.height() * reach && !other_column(line))
                .min_by(|(_, a), (_, b)| {
                    (a.dx(x), a.dy(y))
                        .partial_cmp(&(b.dx(x), b.dy(y)))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(index, _)| index)
        };
        if let Some(index) = nearest(0.0).or_else(|| nearest(REACH)) {
            return Some(index);
        }
        let above_or_below = on_page()
            .filter(|(_, line)| line.dx(x) == 0.0)
            .min_by(|(_, a), (_, b)| a.dy(y).total_cmp(&b.dy(y)));
        above_or_below
            .or_else(|| {
                on_page()
                    .min_by(|(_, a), (_, b)| (a.dx(x) + a.dy(y)).total_cmp(&(b.dx(x) + b.dy(y))))
            })
            .map(|(index, _)| index)
    }

    /// The indexes of the lines of `target`, in order. A table header repeated on later pages counts once.
    fn lines_of(&self, target: Target) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            if line.target != target {
                continue;
            }
            let restarts = out
                .last()
                .and_then(|last| self.lines.get(*last))
                .is_some_and(|last| line.start() < last.start());
            if restarts {
                break;
            }
            out.push(index);
        }
        out
    }

    /// The index of the line the caret at `position` stands on. Where a text wraps, the offset between two lines
    /// goes on the lower one, as in word processors.
    pub fn line_of(&self, position: &Position) -> Option<usize> {
        let lines = self.lines_of(position.target);
        lines
            .iter()
            .copied()
            .rfind(|index| {
                self.lines
                    .get(*index)
                    .is_some_and(|line| line.start() <= position.offset)
            })
            .or_else(|| lines.first().copied())
    }

    /// The caret at `position`: a box with no width, as tall as its line's glyphs.
    pub fn caret(&self, position: &Position) -> Option<PageRect> {
        let line = self.lines.get(self.line_of(position)?)?;
        Some(PageRect {
            page: line.page,
            x: line.x_of(position.offset),
            y: line.top,
            w: 0.0,
            h: line.height(),
        })
    }

    /// The boxes that highlight `selection`, one per line it covers, in reading order. A line the selection runs
    /// past the end of, onto the next text, takes in a space's width more, as word processors show the line break.
    pub fn selection(&self, list: &impl BlockList, selection: &Selection) -> Vec<PageRect> {
        let Some((from, to)) = selection.ordered(list) else {
            return Vec::new();
        };
        if from == to {
            return Vec::new();
        }
        let targets = selection::targets(list);
        let (Some(first), Some(last)) = (
            targets.iter().position(|t| *t == from.target),
            targets.iter().position(|t| *t == to.target),
        ) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for target in targets.get(first..=last).unwrap_or_default() {
            let start = if *target == from.target {
                from.offset
            } else {
                0
            };
            let end = if *target == to.target {
                to.offset
            } else {
                usize::MAX
            };
            let lines = self.lines_of(*target);
            for (i, line) in lines
                .iter()
                .filter_map(|index| self.lines.get(*index))
                .enumerate()
            {
                let (left, right) = (start.max(line.start()), end.min(line.end()));
                let last_line = i + 1 == lines.len();
                let runs_on = end > line.end() && !(last_line && *target == to.target);
                if left > right || (left == right && !runs_on) {
                    continue;
                }
                let x = line.x_of(left);
                let mut w = line.x_of(right) - x;
                if runs_on && last_line {
                    w += line.height() * 0.25;
                }
                out.push(PageRect {
                    page: line.page,
                    x,
                    y: line.top,
                    w,
                    h: line.height(),
                });
            }
        }
        out
    }

    /// Where Down (or Up, when `down` is false) takes the caret at `position`: the next (or previous) line in
    /// reading order, at the offset nearest to `x`, which the caller keeps from the first of a run of vertical moves.
    /// In a table it goes to the cell below (or above) rather than the one beside. `None` at the end (or start).
    pub fn vertical(&self, position: &Position, x: f32, down: bool) -> Option<Position> {
        let index = self.line_of(position)?;
        let current = self.lines.get(index)?;
        let in_table = |line: &TextLine| {
            matches!(line.target, Target::Cell { .. })
                && line.target.block() == current.target.block()
        };
        let beyond = |line: &TextLine| {
            if line.page != current.page {
                return (line.page > current.page) == down;
            }
            if down {
                line.top >= current.bottom - 0.5
            } else {
                line.bottom <= current.top + 0.5
            }
        };
        let wanted =
            |line: &&TextLine| !current.same_row(line) && (!in_table(line) || beyond(line));
        let next = if down {
            self.lines.get(index + 1..)?.iter().find(wanted)
        } else {
            self.lines.get(..index)?.iter().rev().find(wanted)
        }?;
        let line = if matches!(next.target, Target::Cell { .. }) {
            self.lines
                .iter()
                .filter(|line| {
                    line.target.block() == next.target.block()
                        && matches!(line.target, Target::Cell { .. })
                        && next.same_row(line)
                })
                .min_by(|a, b| a.dx(x).total_cmp(&b.dx(x)))
                .unwrap_or(next)
        } else {
            next
        };
        Some(Position::new(line.target, line.offset_at(x)))
    }
}

/// Walks the frames of the pages, collecting the lines of text.
struct Walker<'a> {
    map: &'a SourceMap,
    /// The literal of each span that has one.
    spans: HashMap<Span, &'a Literal>,
    /// The headings being laid out, innermost last.
    headings: Vec<Location>,
    /// Per code block, by its literal's source offset, the line its glyphs reached.
    code: HashMap<usize, CodeCursor>,
    page: usize,
    lines: Vec<TextLine>,
    /// The source offset of the literal shown as a whole whose glyphs the last line ends with.
    whole: Option<usize>,
}

/// Where the glyphs of a code block reached: the line, and the byte of it after the last glyph.
#[derive(Clone, Default)]
struct CodeCursor {
    /// Where each line of the code starts; empty until the first glyph.
    starts: Vec<usize>,
    line: usize,
    end: usize,
    started: bool,
}

/// One cluster of glyphs traced to the text.
struct Cluster<'t> {
    target: Target,
    /// Bytes of the target's text the cluster stands for.
    range: Range<usize>,
    /// The characters the cluster shows, to place the caret between them.
    shown: &'t str,
    whole: Option<usize>,
    left: f32,
    right: f32,
    baseline: f32,
    top: f32,
    bottom: f32,
}

impl<'a> Walker<'a> {
    fn frame(&mut self, frame: &Frame, transform: Transform) {
        for (point, item) in frame.items() {
            match item {
                FrameItem::Group(group) => {
                    let inner = transform
                        .pre_concat(Transform::translate(point.x, point.y))
                        .pre_concat(group.transform);
                    self.frame(&group.frame, inner);
                }
                FrameItem::Text(text) => self.text(text, *point, transform),
                FrameItem::Tag(Tag::Start(content, _)) if content.is::<HeadingElem>() => {
                    if let Some(location) = content.location() {
                        self.headings.push(location);
                    }
                }
                FrameItem::Tag(Tag::End(location, ..)) => {
                    if let Some(i) = self.headings.iter().rposition(|l| l == location) {
                        self.headings.truncate(i);
                    }
                }
                _ => {}
            }
        }
    }

    fn text(&mut self, text: &TextItem, origin: Point, transform: Transform) {
        let metrics = text.font.metrics();
        let ascent = metrics.ascender.at(text.size);
        let descent = metrics.descender.at(text.size);
        let mut x = origin.x;
        for glyph in &text.glyphs {
            let left = x;
            x += glyph.x_advance.at(text.size);
            let (span, offset) = glyph.span;
            let Some(literal) = self.spans.get(&span).copied() else {
                continue;
            };
            if let Target::Block(block) = literal.target {
                if self.map.is_heading(block) && self.headings.is_empty() {
                    continue;
                }
            }
            let shown = text
                .text
                .get(usize::from(glyph.range.start)..usize::from(glyph.range.end))
                .unwrap_or_default();
            let offset = usize::from(offset);
            let (range, whole) = match &literal.text {
                Mapped::Text { start, end } => {
                    let from = (start + offset).min(*end);
                    (from..(from + shown.len()).min(*end), None)
                }
                Mapped::Whole { start, end } => (*start..*end, Some(literal.source)),
                Mapped::Code { text: code } => {
                    let rest = text
                        .text
                        .get(usize::from(glyph.range.start)..)
                        .unwrap_or_default();
                    let cursor = self.code.entry(literal.source).or_default();
                    let from = code_offset(code, cursor, offset, rest);
                    (from..(from + shown.len()).min(code.len()), None)
                }
            };
            let top_left = Point::new(left, origin.y - ascent).transform(transform);
            let bottom_right = Point::new(x, origin.y - descent).transform(transform);
            let baseline = Point::new(left, origin.y).transform(transform);
            self.push(Cluster {
                target: literal.target,
                range,
                shown,
                whole,
                left: pt(top_left.x),
                right: pt(bottom_right.x),
                baseline: pt(baseline.y),
                top: pt(top_left.y),
                bottom: pt(bottom_right.y),
            });
        }
    }

    fn push(&mut self, cluster: Cluster) {
        let page = self.page;
        let continues = self.lines.last().is_some_and(|line| {
            line.page == page
                && line.target == cluster.target
                && (line.baseline - cluster.baseline).abs() < 0.5
                && cluster.left >= line.right() - 1.0
                && cluster.left - line.right() < line.height() * 2.0
        });
        if !continues {
            self.whole = None;
            self.lines.push(TextLine {
                page,
                target: cluster.target,
                baseline: cluster.baseline,
                top: cluster.top,
                bottom: cluster.bottom,
                stops: Vec::new(),
            });
        }
        let Some(line) = self.lines.last_mut() else {
            return;
        };
        line.top = line.top.min(cluster.top);
        line.bottom = line.bottom.max(cluster.bottom);
        if let Some(whole) = cluster.whole {
            if self.whole == Some(whole) {
                if let Some(last) = line.stops.last_mut() {
                    last.1 = cluster.right;
                }
                return;
            }
            self.whole = Some(whole);
            stop(line, cluster.range.start, cluster.left);
            stop(line, cluster.range.end, cluster.right);
            return;
        }
        self.whole = None;
        stop(line, cluster.range.start, cluster.left);
        if cluster.shown.chars().nth(1).is_none() {
            stop(line, cluster.range.end, cluster.right);
            return;
        }
        // A ligature is one glyph for several characters: the caret stops between them at even shares of its width.
        let graphemes = graphemes(cluster.shown);
        let width = cluster.right - cluster.left;
        let mut at = cluster.range.start;
        for (i, grapheme) in graphemes.iter().enumerate() {
            at = (at + grapheme).min(cluster.range.end);
            let share = (i + 1) as f32 / graphemes.len() as f32;
            stop(line, at, cluster.left + width * share);
        }
    }
}

/// Collects the span of every node under `node` that holds a literal of `map`. Walking the tree once beats looking
/// up each glyph's span: a lookup scans the thousands of top-level nodes of a long paper.
fn literal_spans<'a>(node: LinkedNode, map: &'a SourceMap, out: &mut HashMap<Span, &'a Literal>) {
    if matches!(node.kind(), SyntaxKind::Str | SyntaxKind::FuncCall) {
        if let Some(literal) = map.at(node.offset()) {
            out.insert(node.span(), literal);
        }
    }
    for child in node.children() {
        literal_spans(child, map, out);
    }
}

/// Adds a caret stop to `line`, unless it repeats the last one.
fn stop(line: &mut TextLine, offset: usize, x: f32) {
    if line
        .stops
        .last()
        .is_some_and(|(at, last)| *at == offset && (last - x).abs() < 0.01)
    {
        return;
    }
    line.stops.push((offset, x));
}

/// The byte lengths of the grapheme clusters of `text`.
fn graphemes(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let next = next_grapheme(text, at);
        out.push(next - at);
        at = next;
    }
    out
}

/// The byte of `code` a glyph stands for, given its `offset` from the start of its line and the text it shows on
/// (`shown`). Typst gives a code block's glyphs offsets within their line, so the line is found by following the
/// glyphs in order: an offset that goes back starts a new line, the next one whose text matches.
fn code_offset(code: &str, cursor: &mut CodeCursor, offset: usize, shown: &str) -> usize {
    if cursor.starts.is_empty() {
        cursor.starts = std::iter::once(0)
            .chain(code.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
    }
    let starts = std::mem::take(&mut cursor.starts);
    let offset = code_line_offset(code, cursor, &starts, offset, shown);
    cursor.starts = starts;
    offset
}

fn code_line_offset(
    code: &str,
    cursor: &mut CodeCursor,
    starts: &[usize],
    offset: usize,
    shown: &str,
) -> usize {
    let line_text = |line: usize| {
        let start = starts.get(line).copied().unwrap_or(code.len());
        let end = starts
            .get(line + 1)
            .map_or(code.len(), |next| next.saturating_sub(1));
        code.get(start..end).unwrap_or_default()
    };
    let first = shown.chars().next();
    let fits = |line: usize| {
        line_text(line)
            .get(offset..)
            .is_some_and(|rest| first.is_some_and(|c| rest.starts_with(c)))
    };
    let same_line = cursor.started && offset >= cursor.end;
    if !same_line {
        let from = if cursor.started { cursor.line + 1 } else { 0 };
        if let Some(line) = (from..starts.len()).find(|line| fits(*line)) {
            cursor.line = line;
        } else if cursor.started {
            cursor.line = (cursor.line + 1).min(starts.len().saturating_sub(1));
        }
    }
    cursor.started = true;
    cursor.end = offset + first.map_or(0, char::len_utf8);
    let start = starts.get(cursor.line).copied().unwrap_or(0);
    (start + offset).min(code.len())
}

fn pt(abs: Abs) -> f32 {
    abs.to_pt() as f32
}

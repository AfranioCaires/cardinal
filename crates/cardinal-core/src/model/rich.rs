use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::geom::Color;

/// The invisible character (a word joiner) on both sides of a note's body. The first one is part of the note, so that
/// an empty note still has a byte to stand on; the second follows it, so that text typed after the number stays out
/// of the note and two notes side by side stay two.
pub const NOTE_EDGE: char = '\u{2060}';

/// A stretch of an element's text with its own weight, slant, lines or colors, as byte offsets into the text.
///
/// `None` keeps what the element's font says, so a stretch can also turn the bold of a bold label off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// Background behind the stretch, like a highlighter pen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Color>,
    /// Whether the stretch is the body of a footnote, which the page shows as a number with the body at its foot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub note: bool,
}

/// One footnote of a text, by byte offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Everything the note's number stands for: the body and the edges around it.
    pub full: Range<usize>,
    /// What the note says, where a caret writes it.
    pub body: Range<usize>,
}

/// An on or off property of text that the formatting buttons toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Bold,
    Italic,
    Underline,
    Strike,
}

/// One formatting change applied to a stretch of text; `None` colors go back to the element's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Set(Flag, bool),
    Color(Option<Color>),
    Highlight(Option<Color>),
    Note(bool),
}

/// The look of one byte of text: what the spans say about it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<Color>,
    highlight: Option<Color>,
    note: bool,
}

impl Look {
    fn of(span: &Span) -> Self {
        Self {
            bold: span.bold,
            italic: span.italic,
            underline: span.underline,
            strike: span.strike,
            color: span.color,
            highlight: span.highlight,
            note: span.note,
        }
    }

    fn flag(&self, flag: Flag) -> Option<bool> {
        match flag {
            Flag::Bold => self.bold,
            Flag::Italic => self.italic,
            Flag::Underline => self.underline,
            Flag::Strike => self.strike,
        }
    }

    fn apply(&mut self, mark: Mark) {
        match mark {
            Mark::Set(Flag::Bold, on) => self.bold = Some(on),
            Mark::Set(Flag::Italic, on) => self.italic = Some(on),
            Mark::Set(Flag::Underline, on) => self.underline = Some(on),
            Mark::Set(Flag::Strike, on) => self.strike = Some(on),
            Mark::Color(color) => self.color = color,
            Mark::Highlight(color) => self.highlight = color,
            Mark::Note(on) => self.note = on,
        }
    }
}

/// Styled stretches of an element's text, such as the bold and colored words of an imported draw.io label.
///
/// They describe `text` only: edits of the element's text go through [`RichText::rebase`] to carry them along, and
/// spans made for some other text are ignored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RichText {
    pub text: String,
    pub spans: Vec<Span>,
}

impl RichText {
    /// Plain `text` with no stretches yet.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            spans: Vec::new(),
        }
    }

    /// The spans, or none when they were made for a different text.
    pub fn spans_for(&self, text: &str) -> &[Span] {
        if self.text != text {
            return &[];
        }
        &self.spans
    }

    fn looks(&self) -> Vec<Look> {
        let mut out = vec![Look::default(); self.text.len()];
        for span in &self.spans {
            let end = span.end.min(out.len());
            for look in out.iter_mut().take(end).skip(span.start) {
                *look = Look::of(span);
            }
        }
        out
    }

    /// Rebuilds the spans from one look per byte, merging neighbors that look alike and leaving plain text out.
    fn set_looks(&mut self, looks: &[Look]) {
        self.spans.clear();
        let mut at = 0;
        while at < looks.len() {
            let look = looks[at];
            let mut end = at + 1;
            while end < looks.len() && looks[end] == look {
                end += 1;
            }
            if look != Look::default() {
                self.spans.push(Span {
                    start: at,
                    end,
                    bold: look.bold,
                    italic: look.italic,
                    underline: look.underline,
                    strike: look.strike,
                    color: look.color,
                    highlight: look.highlight,
                    note: look.note,
                });
            }
            at = end;
        }
    }

    /// `range` clamped to the text and widened to whole characters.
    fn clamp(&self, range: Range<usize>) -> Range<usize> {
        let mut start = range.start.min(self.text.len());
        let mut end = range.end.clamp(start, self.text.len());
        while !self.text.is_char_boundary(start) {
            start -= 1;
        }
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        start..end
    }

    /// The footnotes of the text, in reading order.
    pub fn notes(&self) -> Vec<Note> {
        let mut runs: Vec<Range<usize>> = Vec::new();
        for span in self.spans.iter().filter(|span| span.note) {
            if self
                .text
                .get(span.start..span.end)
                .is_none_or(str::is_empty)
            {
                continue;
            }
            match runs.last_mut() {
                Some(last) if last.end == span.start => last.end = span.end,
                _ => runs.push(span.start..span.end),
            }
        }
        let edge = NOTE_EDGE.len_utf8();
        let starts_edge = |at: usize| {
            self.text
                .get(at..)
                .is_some_and(|t| t.starts_with(NOTE_EDGE))
        };
        runs.into_iter()
            .map(|run| {
                let start = run.start + if starts_edge(run.start) { edge } else { 0 };
                let end = run.end + if starts_edge(run.end) { edge } else { 0 };
                Note {
                    full: run.start..end,
                    body: start..run.end,
                }
            })
            .collect()
    }

    /// The footnote whose body the caret at byte `offset` writes.
    pub fn note_at(&self, offset: usize) -> Option<Note> {
        self.notes()
            .into_iter()
            .find(|note| note.body.start <= offset && offset <= note.body.end)
    }

    /// The text with its footnotes left out, as a title or a table of contents shows it.
    pub fn without_notes(&self) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut at = 0;
        for note in self.notes() {
            out.push_str(self.text.get(at..note.full.start).unwrap_or_default());
            at = note.full.end;
        }
        out.push_str(self.text.get(at..).unwrap_or_default());
        out
    }

    /// Makes `range` the body of a new footnote, empty when the range is. Returns where the caret goes: into an empty
    /// note to write it, else after the number. `None` when the range reaches into another note.
    pub fn add_note(&mut self, range: Range<usize>) -> Option<usize> {
        let range = self.clamp(range);
        let overlaps = self.notes().iter().any(|note| {
            let inside = note.full.start < range.start && range.start < note.full.end;
            inside || (range.start < note.full.end && note.full.start < range.end)
        });
        if overlaps {
            return None;
        }
        let looks = self.looks();
        let around = range
            .start
            .checked_sub(1)
            .and_then(|i| looks.get(i))
            .copied()
            .unwrap_or_default();
        let edge = NOTE_EDGE.len_utf8();
        let mut body: Vec<Look> = looks.get(range.clone())?.to_vec();
        body.iter_mut().for_each(|look| look.note = true);
        let opener = Look {
            note: true,
            ..body.first().copied().unwrap_or(around)
        };
        let closer = Look {
            note: false,
            ..around
        };
        let added = std::iter::repeat_n(opener, edge)
            .chain(body)
            .chain(std::iter::repeat_n(closer, edge));
        let mut out = looks;
        out.splice(range.clone(), added);
        let caret = if range.is_empty() {
            range.start + edge
        } else {
            range.end + 2 * edge
        };
        self.text.insert(range.end, NOTE_EDGE);
        self.text.insert(range.start, NOTE_EDGE);
        self.set_looks(&out);
        Some(caret)
    }

    /// Applies `mark` to `bytes`.
    pub fn mark(&mut self, bytes: Range<usize>, mark: Mark) {
        let range = self.clamp(bytes);
        let mut looks = self.looks();
        looks[range].iter_mut().for_each(|l| l.apply(mark));
        self.set_looks(&looks);
    }

    /// Removes every stretch style from `bytes`.
    pub fn clear(&mut self, bytes: Range<usize>) {
        let range = self.clamp(bytes);
        let mut looks = self.looks();
        looks[range].fill(Look::default());
        self.set_looks(&looks);
    }

    /// Whether `flag` is on for every character of `bytes`, where `base` is what the element's font says for unstyled text.
    ///
    /// An empty range looks at the character before it, the one that typing would continue.
    pub fn has(&self, bytes: Range<usize>, flag: Flag, base: bool) -> bool {
        let range = self.clamp(bytes);
        let looks = self.looks();
        let at = |i: usize| looks.get(i).and_then(|l| l.flag(flag)).unwrap_or(base);
        if range.is_empty() {
            return range.start.checked_sub(1).map_or(base, at);
        }
        range.filter(|i| self.text.is_char_boundary(*i)).all(at)
    }

    /// The text color of the first character of `bytes` when every character of `bytes` shares it.
    pub fn color(&self, bytes: Range<usize>) -> Option<Color> {
        let range = self.clamp(bytes);
        let looks = self.looks();
        let first = looks.get(range.start)?.color;
        looks[range]
            .iter()
            .all(|l| l.color == first)
            .then_some(first)?
    }

    /// The look text typed over byte `at` takes: its own, but outside the note when `at` is where one starts.
    fn look_leaving_notes(&self, looks: &[Look], at: usize) -> Look {
        let mut look = looks.get(at).copied().unwrap_or_default();
        if self
            .text
            .get(at..)
            .is_some_and(|t| t.starts_with(NOTE_EDGE))
        {
            look.note = false;
        }
        look
    }

    /// Replaces the bytes `range` with `text` and returns whether the range was valid. The new text takes the look
    /// of the first replaced character, or, when nothing is replaced, of the character before it (after it at the
    /// start), and then `marks` on top.
    pub fn replace(&mut self, range: Range<usize>, text: &str, marks: &[Mark]) -> bool {
        if range.start > range.end
            || !self.text.is_char_boundary(range.start)
            || !self.text.is_char_boundary(range.end)
        {
            return false;
        }
        let mut looks = self.looks();
        let before = range.start.checked_sub(1).filter(|_| range.is_empty());
        let mut look = if let Some(at) = before {
            looks.get(at).copied().unwrap_or_default()
        } else {
            let at = if range.is_empty() {
                range.end
            } else {
                range.start
            };
            self.look_leaving_notes(&looks, at)
        };
        marks.iter().for_each(|mark| look.apply(*mark));
        looks.splice(range.clone(), std::iter::repeat_n(look, text.len()));
        self.text.replace_range(range, text);
        self.set_looks(&looks);
        true
    }

    /// Moves the spans over to `text`, the old text after an edit: the unchanged start and end keep their looks and
    /// typed characters take the look of the character before them.
    pub fn rebase(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let mut head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        while !self.text.is_char_boundary(head) || !text.is_char_boundary(head) {
            head -= 1;
        }
        let room = old.len().min(new.len()) - head;
        let mut tail = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        while !self.text.is_char_boundary(old.len() - tail)
            || !text.is_char_boundary(new.len() - tail)
        {
            tail -= 1;
        }
        let looks = self.looks();
        let typed = match head.checked_sub(1) {
            Some(i) => looks[i],
            None => self.look_leaving_notes(&looks, old.len() - tail),
        };
        let mut out = looks[..head].to_vec();
        out.extend(std::iter::repeat_n(typed, new.len() - tail - head));
        out.extend_from_slice(&looks[old.len() - tail..]);
        self.text = text.to_string();
        self.set_looks(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold(rich_text: &RichText) -> Vec<(usize, usize)> {
        rich_text
            .spans
            .iter()
            .filter(|s| s.bold == Some(true))
            .map(|s| (s.start, s.end))
            .collect()
    }

    #[test]
    fn marks_merge_and_clear() {
        let mut rich_text = RichText::new("hello world");
        rich_text.mark(0..5, Mark::Set(Flag::Bold, true));
        rich_text.mark(3..8, Mark::Set(Flag::Bold, true));
        assert_eq!(bold(&rich_text), vec![(0, 8)]);
        assert!(rich_text.has(0..8, Flag::Bold, false));
        assert!(!rich_text.has(0..9, Flag::Bold, false));
        rich_text.clear(2..4);
        assert_eq!(bold(&rich_text), vec![(0, 2), (4, 8)]);
        rich_text.clear(0..11);
        assert!(rich_text.spans.is_empty());
    }

    #[test]
    fn a_note_wraps_the_selection_and_typing_after_it_stays_out() {
        let mut rich_text = RichText::new("see source here");
        let caret = rich_text.add_note(4..10).unwrap();
        let note = rich_text.notes().remove(0);
        assert_eq!(&rich_text.text[note.body.clone()], "source");
        assert_eq!(caret, note.full.end);
        assert!(rich_text.replace(caret..caret, "!", &[]));
        assert_eq!(rich_text.notes(), vec![note.clone()]);
        assert!(rich_text.replace(note.body.end..note.body.end, "s", &[]));
        let grown = rich_text.notes().remove(0);
        assert_eq!(&rich_text.text[grown.body], "sources");
        assert_eq!(rich_text.without_notes(), "see ! here");
        assert_eq!(rich_text.add_note(5..9), None);
    }

    #[test]
    fn an_empty_note_takes_the_text_typed_in_it_and_notes_side_by_side_stay_apart() {
        let mut rich_text = RichText::new("ab");
        let first = rich_text.add_note(1..1).unwrap();
        assert!(rich_text.replace(first..first, "one", &[]));
        let after = rich_text.notes()[0].full.end;
        let second = rich_text.add_note(after..after).unwrap();
        assert!(rich_text.replace(second..second, "two", &[]));
        let bodies: Vec<&str> = rich_text
            .notes()
            .iter()
            .map(|note| &rich_text.text[note.body.clone()])
            .collect();
        assert_eq!(bodies, vec!["one", "two"]);
        assert_eq!(rich_text.without_notes(), "ab");
    }

    #[test]
    fn base_counts_for_plain_text() {
        let mut rich_text = RichText::new("title");
        assert!(rich_text.has(0..5, Flag::Bold, true));
        rich_text.mark(0..2, Mark::Set(Flag::Bold, false));
        assert!(!rich_text.has(0..5, Flag::Bold, true));
        assert!(rich_text.has(2..5, Flag::Bold, true));
    }

    #[test]
    fn rebase_follows_typing() {
        let mut rich_text = RichText::new("ab cd");
        rich_text.mark(0..2, Mark::Set(Flag::Italic, true));
        rich_text.rebase("abX cd");
        assert_eq!((rich_text.spans[0].start, rich_text.spans[0].end), (0, 3));
        rich_text.rebase("ZabX cd");
        assert_eq!((rich_text.spans[0].start, rich_text.spans[0].end), (0, 4));
        rich_text.rebase("Z cd");
        assert_eq!((rich_text.spans[0].start, rich_text.spans[0].end), (0, 1));
        rich_text.rebase(" cd");
        assert!(rich_text.spans.is_empty());
    }

    #[test]
    fn replacing_removes_exactly_the_named_bytes_even_among_repeated_letters() {
        let mut rich_text = RichText::new("aab");
        rich_text.mark(1..2, Mark::Set(Flag::Bold, true));
        assert!(rich_text.replace(0..1, "", &[]));
        assert_eq!(rich_text.text, "ab");
        assert_eq!(bold(&rich_text), vec![(0, 1)]);
    }

    #[test]
    fn replaced_text_takes_the_look_of_what_it_replaces_plus_the_marks_given() {
        let mut rich_text = RichText::new("ação final");
        rich_text.mark(0..6, Mark::Set(Flag::Italic, true));
        assert!(rich_text.replace(0..6, "é", &[Mark::Set(Flag::Bold, true)]));
        assert_eq!(rich_text.text, "é final");
        assert!(rich_text.has(0..2, Flag::Italic, false));
        assert_eq!(bold(&rich_text), vec![(0, 2)]);
        assert!(!rich_text.replace(1..2, "x", &[]));
        assert!(!rich_text.replace(3..99, "x", &[]));
    }

    #[test]
    fn text_typed_at_the_start_takes_the_look_of_what_follows() {
        let mut rich_text = RichText::new("bold");
        rich_text.mark(0..4, Mark::Set(Flag::Bold, true));
        assert!(rich_text.replace(0..0, "X", &[]));
        assert_eq!(bold(&rich_text), vec![(0, 5)]);
    }

    #[test]
    fn multibyte_text_stays_on_char_boundaries() {
        let mut rich_text = RichText::new("naïve café");
        rich_text.mark(3..3, Mark::Color(Some(Color(255, 0, 0, 255))));
        rich_text.mark(2..3, Mark::Color(Some(Color(255, 0, 0, 255))));
        assert_eq!((rich_text.spans[0].start, rich_text.spans[0].end), (2, 4));
        assert_eq!(rich_text.color(2..4), Some(Color(255, 0, 0, 255)));
        rich_text.rebase("naïve cafés");
        assert!(rich_text
            .spans
            .iter()
            .all(|s| rich_text.text.is_char_boundary(s.start)
                && rich_text.text.is_char_boundary(s.end)));
    }
}

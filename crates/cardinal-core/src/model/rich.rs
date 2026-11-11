use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::geom::Color;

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
}

impl Look {
    fn of(s: &Span) -> Self {
        Self {
            bold: s.bold,
            italic: s.italic,
            underline: s.underline,
            strike: s.strike,
            color: s.color,
            highlight: s.highlight,
        }
    }

    fn flag(&self, f: Flag) -> Option<bool> {
        match f {
            Flag::Bold => self.bold,
            Flag::Italic => self.italic,
            Flag::Underline => self.underline,
            Flag::Strike => self.strike,
        }
    }

    fn apply(&mut self, m: Mark) {
        match m {
            Mark::Set(Flag::Bold, on) => self.bold = Some(on),
            Mark::Set(Flag::Italic, on) => self.italic = Some(on),
            Mark::Set(Flag::Underline, on) => self.underline = Some(on),
            Mark::Set(Flag::Strike, on) => self.strike = Some(on),
            Mark::Color(c) => self.color = c,
            Mark::Highlight(c) => self.highlight = c,
        }
    }
}

/// Styled stretches of an element's text, such as the bold and colored words of an imported draw.io label.
///
/// They describe `text` only: edits of the element's text go through [`RichText::rebase`] to carry them along, and
/// spans made for some other text are ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
        for s in &self.spans {
            let end = s.end.min(out.len());
            for l in out.iter_mut().take(end).skip(s.start) {
                *l = Look::of(s);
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
                });
            }
            at = end;
        }
    }

    /// `r` clamped to the text and widened to whole characters.
    fn clamp(&self, r: Range<usize>) -> Range<usize> {
        let mut a = r.start.min(self.text.len());
        let mut b = r.end.clamp(a, self.text.len());
        while !self.text.is_char_boundary(a) {
            a -= 1;
        }
        while !self.text.is_char_boundary(b) {
            b += 1;
        }
        a..b
    }

    /// Applies `m` to the bytes of `r`.
    pub fn mark(&mut self, r: Range<usize>, m: Mark) {
        let r = self.clamp(r);
        let mut looks = self.looks();
        looks[r].iter_mut().for_each(|l| l.apply(m));
        self.set_looks(&looks);
    }

    /// Removes every stretch style from the bytes of `r`.
    pub fn clear(&mut self, r: Range<usize>) {
        let r = self.clamp(r);
        let mut looks = self.looks();
        looks[r].fill(Look::default());
        self.set_looks(&looks);
    }

    /// Whether `f` is on for every character of `r`, where `base` is what the element's font says for unstyled text.
    ///
    /// An empty range looks at the character before it, the one that typing would continue.
    pub fn has(&self, r: Range<usize>, f: Flag, base: bool) -> bool {
        let r = self.clamp(r);
        let looks = self.looks();
        let at = |i: usize| looks.get(i).and_then(|l| l.flag(f)).unwrap_or(base);
        if r.is_empty() {
            return r.start.checked_sub(1).map_or(base, at);
        }
        r.filter(|i| self.text.is_char_boundary(*i)).all(at)
    }

    /// The text color of the first character of `r` when every character of `r` shares it.
    pub fn color(&self, r: Range<usize>) -> Option<Color> {
        let r = self.clamp(r);
        let looks = self.looks();
        let first = looks.get(r.start)?.color;
        looks[r].iter().all(|l| l.color == first).then_some(first)?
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
        let typed = head
            .checked_sub(1)
            .map(|i| looks[i])
            .or_else(|| looks.get(old.len() - tail).copied())
            .unwrap_or_default();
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

    fn bold(r: &RichText) -> Vec<(usize, usize)> {
        r.spans
            .iter()
            .filter(|s| s.bold == Some(true))
            .map(|s| (s.start, s.end))
            .collect()
    }

    #[test]
    fn marks_merge_and_clear() {
        let mut r = RichText::new("hello world");
        r.mark(0..5, Mark::Set(Flag::Bold, true));
        r.mark(3..8, Mark::Set(Flag::Bold, true));
        assert_eq!(bold(&r), vec![(0, 8)]);
        assert!(r.has(0..8, Flag::Bold, false));
        assert!(!r.has(0..9, Flag::Bold, false));
        r.clear(2..4);
        assert_eq!(bold(&r), vec![(0, 2), (4, 8)]);
        r.clear(0..11);
        assert!(r.spans.is_empty());
    }

    #[test]
    fn base_counts_for_plain_text() {
        let mut r = RichText::new("title");
        assert!(r.has(0..5, Flag::Bold, true));
        r.mark(0..2, Mark::Set(Flag::Bold, false));
        assert!(!r.has(0..5, Flag::Bold, true));
        assert!(r.has(2..5, Flag::Bold, true));
    }

    #[test]
    fn rebase_follows_typing() {
        let mut r = RichText::new("ab cd");
        r.mark(0..2, Mark::Set(Flag::Italic, true));
        r.rebase("abX cd");
        assert_eq!((r.spans[0].start, r.spans[0].end), (0, 3));
        r.rebase("ZabX cd");
        assert_eq!((r.spans[0].start, r.spans[0].end), (0, 4));
        r.rebase("Z cd");
        assert_eq!((r.spans[0].start, r.spans[0].end), (0, 1));
        r.rebase(" cd");
        assert!(r.spans.is_empty());
    }

    #[test]
    fn multibyte_text_stays_on_char_boundaries() {
        let mut r = RichText::new("naïve café");
        r.mark(3..3, Mark::Color(Some(Color(255, 0, 0, 255))));
        r.mark(2..3, Mark::Color(Some(Color(255, 0, 0, 255))));
        assert_eq!((r.spans[0].start, r.spans[0].end), (2, 4));
        assert_eq!(r.color(2..4), Some(Color(255, 0, 0, 255)));
        r.rebase("naïve cafés");
        assert!(r
            .spans
            .iter()
            .all(|s| r.text.is_char_boundary(s.start) && r.text.is_char_boundary(s.end)));
    }
}

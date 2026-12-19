//! Syntax highlighting for the editors and the SQL view.
//!
//! [`spans`] classifies byte ranges of a source text by [`Kind`] for a [`Lang`]; [`highlights`] and [`factory`] turn those into gpui styles through a theme [`Palette`].
//! `model.rs` lexes the text format and Mermaid, `sql.rs` lexes SQL and Prisma. The lexers are hand-written and tolerant: unfinished input never fails, it is only left unstyled.
use crate::theme::Tokens;
use gpui::{Context, FontStyle, FontWeight, HighlightStyle, SharedString, Window};
use gpui_component::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter,
    InputHighlighterFactory, Rope,
};
use std::ops::Range;
use std::rc::Rc;

mod model;
mod sql;
#[cfg(test)]
mod tests;
use model::*;
use sql::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Token class, which also indexes the six styles of a [`Palette`].
pub enum Kind {
    Keyword,
    Key,
    Type,
    Str,
    Comment,
    /// Cardinality marks and relationship arrows.
    Card,
}

/// The class of the first word list in `sets` that contains `word`.
fn classify(word: &str, sets: &[(&[&str], Kind)]) -> Option<Kind> {
    sets.iter()
        .find(|(words, _)| words.contains(&word))
        .map(|(_, kind)| *kind)
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Language to highlight.
pub enum Lang {
    Model,
    Mermaid,
    Sql,
    Prisma,
}

/// Returns the styled byte ranges of `text`, sorted by start and non-overlapping.
pub fn spans(text: &str, lang: Lang) -> Vec<(Range<usize>, Kind)> {
    match lang {
        Lang::Model => model_spans(text, false),
        Lang::Mermaid => model_spans(text, true),
        Lang::Sql => sql_spans(text),
        Lang::Prisma => prisma_spans(text),
    }
}

fn word_len(text: &str) -> usize {
    text.find(|c: char| !is_word(c)).unwrap_or(text.len())
}

fn quoted_end(text: &str, i: usize, quote: u8) -> usize {
    let bytes = text.as_bytes();
    let mut j = i + 1;
    while j < bytes.len() {
        if bytes[j] == quote {
            if bytes.get(j + 1) == Some(&quote) {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    bytes.len()
}

/// Like [`spans`] but resolved to gpui styles from `palette`.
pub fn highlights(
    text: &str,
    lang: Lang,
    palette: &Palette,
) -> Vec<(Range<usize>, HighlightStyle)> {
    spans(text, lang)
        .into_iter()
        .map(|(r, k)| (r, palette.of(k)))
        .collect()
}

#[derive(Clone, PartialEq)]
/// One highlight style per [`Kind`], derived from the theme tokens.
pub struct Palette([HighlightStyle; 6]);

impl Palette {
    /// Builds the palette for the current theme.
    pub fn new(tokens: &Tokens) -> Self {
        let color = |c: gpui::Rgba| HighlightStyle {
            color: Some(c.into()),
            ..Default::default()
        };
        // Neutral by design: weight and the ink, muted and faint greys tell the classes apart, and the accent stays
        // for selection, focus and marks.
        Self([
            HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..color(tokens.text)
            },
            HighlightStyle {
                font_weight: Some(FontWeight::MEDIUM),
                ..color(tokens.text)
            },
            color(tokens.text_muted),
            color(tokens.text_muted),
            HighlightStyle {
                font_style: Some(FontStyle::Italic),
                ..color(tokens.text_faint)
            },
            color(tokens.text_muted),
        ])
    }

    pub fn of(&self, kind: Kind) -> HighlightStyle {
        self.0[kind as usize]
    }
}

struct Highlighter {
    lang: Lang,
    palette: Palette,
    spans: Vec<(Range<usize>, Kind)>,
}

impl InputHighlighter for Highlighter {
    fn language(&self) -> SharedString {
        match self.lang {
            Lang::Model => "brmodelo",
            Lang::Mermaid => "mermaid",
            Lang::Sql => "sql",
            Lang::Prisma => "prisma",
        }
        .into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        self.spans = spans(&text.to_string(), self.lang);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        _resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let mut out = Vec::new();
        let mut at = range.start;
        let first = self.spans.partition_point(|(r, _)| r.end <= range.start);
        for (span, kind) in &self.spans[first..] {
            if span.start >= range.end {
                break;
            }
            let (start, end) = (span.start.max(range.start), span.end.min(range.end));
            if start > at {
                out.push((at..start, HighlightStyle::default()));
            }
            out.push((start..end, self.palette.of(*kind)));
            at = end;
        }
        if at < range.end {
            out.push((at..range.end, HighlightStyle::default()));
        }
        out
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        folds(&text.to_string())
    }
}

/// Highlighter factory for the code editor, re-lexing on every edit and also supplying brace fold ranges.
pub fn factory(tokens: &Tokens, lang: Lang) -> InputHighlighterFactory {
    let palette = Palette::new(tokens);
    Rc::new(move |_| {
        Some(Box::new(Highlighter {
            lang,
            palette: palette.clone(),
            spans: Vec::new(),
        }))
    })
}

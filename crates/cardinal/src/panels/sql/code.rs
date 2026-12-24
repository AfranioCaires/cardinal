//! Read-only code view of the SQL panel.
//!
//! [`code_view`] lists the generated text one row per line, highlighted by `crate::panels::syntax` in the language of
//! the target: Prisma for the Prisma targets, SQL for every dialect. Only the rows in view are built, and the
//! highlighting of the whole text is kept until the script, the target or the theme changes.

use super::*;
use crate::panels::syntax::{highlights, Lang, Palette};
use crate::theme::tokens::inset;
use crate::ui;
use gpui::{uniform_list, AnyElement, HighlightStyle, UniformListScrollHandle};
use std::ops::Range;
use std::rc::Rc;

/// One line of the script and the highlighted runs inside it.
struct CodeLine {
    text: SharedString,
    runs: Vec<(Range<usize>, HighlightStyle)>,
}

struct CodeLines {
    lines: Vec<CodeLine>,
    /// The line that makes the code as wide as it gets, which the list measures its width from.
    longest: usize,
}

/// The line height of text whose style sets none: gpui's golden ratio default.
const LINE_HEIGHT_RATIO: f32 = 1.618;

type Cached = (Rc<cardinal_sql::Ddl>, Target, Palette, Rc<CodeLines>);

thread_local! {
    static LINES: std::cell::RefCell<Option<Cached>> = const { std::cell::RefCell::new(None) };
}

fn split(text: &str, target: Target, palette: &Palette) -> CodeLines {
    let lang = if matches!(target, Target::Sql(_)) {
        Lang::Sql
    } else {
        Lang::Prisma
    };
    let marks = highlights(text, lang, palette);
    let mut lines = Vec::new();
    let mut at = 0;
    let mut mark = 0;
    for line in text.split('\n') {
        let end = at + line.len();
        while marks.get(mark).is_some_and(|(range, _)| range.end <= at) {
            mark += 1;
        }
        let runs = marks
            .get(mark..)
            .unwrap_or_default()
            .iter()
            .take_while(|(range, _)| range.start < end)
            .map(|(range, style)| (range.start.max(at) - at..range.end.min(end) - at, *style))
            .filter(|(range, _)| !range.is_empty())
            .collect();
        lines.push(CodeLine {
            text: SharedString::from(line.to_string()),
            runs,
        });
        at = end + 1;
    }
    let longest = lines
        .iter()
        .enumerate()
        .max_by_key(|(_, line)| line.text.chars().count())
        .map_or(0, |(index, _)| index);
    CodeLines { lines, longest }
}

fn cached_lines(tokens: &Tokens, ddl: &Rc<cardinal_sql::Ddl>, target: Target) -> Rc<CodeLines> {
    let palette = Palette::new(tokens);
    LINES.with(|cache| {
        if let Some((cached_ddl, cached_target, cached_palette, lines)) = cache.borrow().as_ref() {
            if Rc::ptr_eq(cached_ddl, ddl) && *cached_target == target && *cached_palette == palette
            {
                return lines.clone();
            }
        }
        let lines = Rc::new(split(&ddl.text, target, &palette));
        *cache.borrow_mut() = Some((ddl.clone(), target, palette, lines.clone()));
        lines
    })
}

pub(super) fn code_view(
    tokens: &Tokens,
    ddl: &Rc<cardinal_sql::Ddl>,
    target: Target,
    scroll: &UniformListScrollHandle,
) -> AnyElement {
    let lines = cached_lines(tokens, ddl, target);
    let count = lines.lines.len();
    let longest = lines.longest;
    let text = tokens.text;
    let row_height = ui::text_size(ui::TextRole::Control) * LINE_HEIGHT_RATIO;
    uniform_list("sql-code", count, move |range, _, _| {
        range
            .filter_map(|index| lines.lines.get(index))
            .map(|line| {
                div()
                    .h(row_height)
                    .whitespace_nowrap()
                    .text_color(text)
                    .child(StyledText::new(line.text.clone()).with_highlights(line.runs.clone()))
            })
            .collect()
    })
    .with_horizontal_sizing_behavior(gpui::ListHorizontalSizingBehavior::Unconstrained)
    .with_width_from_item(Some(longest))
    .track_scroll(scroll)
    .size_full()
    .px(px(inset::PANEL))
    .py(px(inset::PANEL))
    .font_family(MONO_FONT)
    .text_size(ui::text_size(ui::TextRole::Control))
    .into_any_element()
}

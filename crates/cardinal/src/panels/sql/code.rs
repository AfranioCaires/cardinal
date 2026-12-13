//! Read-only code view of the SQL panel.
//!
//! [`code_view`] renders the generated text one row per line, highlighted by `crate::panels::syntax` in the
//! language of the target: Prisma for [`Target::Prisma`], SQL for every dialect.

use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_12};
use crate::ui;
use gpui::Div;

pub(super) fn code_view(tokens: &Tokens, text: &str, target: Target) -> Div {
    let mut code = div()
        .flex()
        .flex_col()
        .px(px(SPACE_12))
        .py(px(SPACE_10))
        .font_family(MONO_FONT)
        .text_size(ui::text_size(ui::TextRole::Control));
    let lang = if target == Target::Prisma {
        crate::panels::syntax::Lang::Prisma
    } else {
        crate::panels::syntax::Lang::Sql
    };
    let palette = crate::panels::syntax::Palette::new(tokens);
    let marks = crate::panels::syntax::highlights(text, lang, &palette);
    let mut at = 0;
    let mut k = 0;
    for line in text.split('\n') {
        let end = at + line.len();
        while k < marks.len() && marks[k].0.end <= at {
            k += 1;
        }
        let runs: Vec<_> = marks[k..]
            .iter()
            .take_while(|(r, _)| r.start < end)
            .map(|(r, st)| (r.start.max(at) - at..r.end.min(end) - at, *st))
            .filter(|(r, _)| !r.is_empty())
            .collect();
        code = code.child(
            div()
                .min_h(px(17.0))
                .whitespace_nowrap()
                .text_color(tokens.text)
                .child(StyledText::new(SharedString::from(line.to_string())).with_highlights(runs)),
        );
        at = end + 1;
    }

    code
}

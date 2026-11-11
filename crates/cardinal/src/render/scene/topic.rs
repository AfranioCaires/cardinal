use cardinal_core::{mind, Element};

use super::*;

/// Color of the count on a fold button.
const COUNT_INK: u32 = 0xffffff;

/// Draws the fold button of folded mind map topic `e`: a dot in the branch color with the number of hidden topics.
pub(super) fn folded(cx: &mut Ctx, e: &Element, s: &Style) {
    let links = mind::parents(cx.d);
    let Some(r) = mind::fold_badge(cx.d, &links, e.id) else {
        return;
    };
    let n = mind::folded_count(cx.d, e.id);
    cx.out.push(Prim::Ellipse {
        r,
        fill: Some(s.ink),
        stroke: None,
    });
    cx.text(
        r,
        n.to_string(),
        r.h * 0.62,
        gpui::rgb(COUNT_INK),
        Align::Center,
        false,
        true,
    );
}

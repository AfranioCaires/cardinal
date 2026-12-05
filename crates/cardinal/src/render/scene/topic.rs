use cardinal_core::{mind, Element};

use super::*;

/// Color of the count on a fold button.
const COUNT_INK: u32 = 0xffffff;

/// Draws the fold button of folded mind map topic `element`: a dot in the branch color with the number of hidden
/// topics.
pub(super) fn folded(cx: &mut Ctx, element: &Element, style: &Style) {
    let links = mind::parents(cx.diagram);
    let Some(rect) = mind::fold_badge(cx.diagram, &links, element.id) else {
        return;
    };
    let count = mind::folded_count(cx.diagram, element.id);
    cx.out.push(Prim::Ellipse {
        r: rect,
        fill: Some(cx.solid(style.ink)),
        stroke: None,
    });
    cx.text(
        rect,
        count.to_string(),
        rect.h * 0.62,
        gpui::rgb(COUNT_INK),
        Align::Center,
        false,
        true,
    );
}

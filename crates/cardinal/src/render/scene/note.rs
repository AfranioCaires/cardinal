//! Text boxes and legends: free annotations that are not part of the model.

use cardinal_core::{Element, Rect};

use super::*;

/// Draws a text element: an optional title, then one line of text per row, stopping at the bottom edge.
///
/// The `text_kind` extra decides the frame: 0 is bare text, 3 has rounded corners, and anything else (the default) is a
/// square-cornered note box. On Excalidraw boards text without a `text_kind` is bare, as Excalidraw draws it.
pub(super) fn text(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style { t, tc, b, .. } = *s;
    let text_kind = e
        .extra
        .get(cardinal_core::extra::TEXT_KIND)
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(1);
    if !cardinal_core::edit::bare_text(cx.d, e) {
        let f = e
            .style
            .fill
            .filter(|_| !t.dark)
            .map(rgba)
            .unwrap_or(t.header_fill);
        cx.out.push(Prim::Rect {
            r: b,
            fill: Some(f),
            stroke: Some(Stroke {
                color: t.hairline_strong,
                width: 1.0,
                dash: None,
            }),
            radius: if text_kind == 3 { 8.0 } else { 2.0 },
        });
    }
    let mut y = b.y + 6.0;
    if let Some(title) = e
        .extra
        .get(cardinal_core::extra::TITLE)
        .filter(|s| !s.trim().is_empty())
    {
        cx.label(
            e,
            Rect::new(b.x + 8.0, y, b.w - 16.0, 17.0),
            title,
            tc,
            12.0,
            true,
            Align::Left,
        );
        y += 19.0;
    }
    let align = e.style.align.map_or(Align::Left, Align::from);
    let step = 16.0 * e.style.font.as_ref().map_or(12.0, |f| f.size) / 12.0;
    for ln in e.text.lines() {
        if y > b.bottom() - 8.0 {
            break;
        }
        cx.label(
            e,
            Rect::new(b.x + 8.0, y, b.w - 16.0, step),
            ln,
            tc,
            12.0,
            false,
            align,
        );
        y += step;
    }
}

/// Draws a legend element from its items.
pub(super) fn legend(cx: &mut Ctx, e: &Element, items: &[cardinal_core::LegendItem], s: &Style) {
    let Style { t, ink, tc, b, .. } = *s;
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(t.shape_fill),
        stroke: Some(Stroke {
            color: t.hairline_strong,
            width: 1.0,
            dash: None,
        }),
        radius: 3.0,
    });
    let mut y = b.y + 6.0;
    if !e.text.trim().is_empty() {
        cx.label(
            e,
            Rect::new(b.x + 8.0, y, b.w - 16.0, 16.0),
            &e.text,
            tc,
            12.0,
            true,
            Align::Left,
        );
        y += 18.0;
    }
    for it in items {
        if let Some(c) = it.color {
            cx.out.push(Prim::Rect {
                r: Rect::new(b.x + 8.0, y + 3.0, 10.0, 10.0),
                fill: Some(rgba(c)),
                stroke: Some(Stroke {
                    color: ink,
                    width: 1.0,
                    dash: None,
                }),
                radius: 2.0,
            });
        }
        cx.text(
            Rect::new(b.x + 24.0, y, b.w - 32.0, 16.0),
            it.text.clone(),
            11.5,
            tc,
            Align::Left,
            false,
            false,
        );
        y += 18.0;
    }
}

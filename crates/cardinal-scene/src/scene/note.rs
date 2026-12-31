//! Text boxes and legends: free annotations that are not part of the model.

use cardinal_core::extra::TextBox;
use cardinal_core::{Element, Rect};

use super::*;

/// Draws a text element: an optional title, then one line of text per row, stopping at the bottom edge.
///
/// The [`TextBox`] extra decides the frame, a square-cornered note box by default; on Excalidraw boards text without one
/// is bare, as Excalidraw draws it.
pub(super) fn text(cx: &mut Ctx, element: &Element, style: &Style) {
    let Style {
        palette: t,
        tc,
        bounds: b,
        ..
    } = *style;
    let rounded = TextBox::of(&element.extra) == Some(TextBox::Rounded);
    if !cardinal_core::edit::bare_text(cx.diagram, element) {
        let paper = element
            .style
            .fill
            .filter(|_| !t.dark)
            .map(rgba)
            .unwrap_or(t.header_fill);
        cx.out.push(Prim::Rect {
            r: b,
            fill: Some(paper),
            stroke: Some(Stroke {
                color: element.style.border.map_or(t.hairline_strong, rgba),
                width: 1.0,
                dash: None,
            }),
            radius: if rounded { 8.0 } else { 2.0 },
        });
    }
    let mut y = b.y + 6.0;
    if let Some(title) = element
        .extra
        .get(cardinal_core::extra::TITLE)
        .filter(|s| !s.trim().is_empty())
    {
        cx.label(
            element,
            Rect::new(b.x + 8.0, y, b.w - 16.0, 17.0),
            title,
            tc,
            12.0,
            true,
            Align::Left,
        );
        y += 19.0;
    }
    let align = element.style.align.map_or(Align::Left, Align::from);
    let step = 16.0 * element.style.font.as_ref().map_or(12.0, |f| f.size) / 12.0;
    let lines = match element.style.wrap {
        Some(true) => super::wrap(&element.text, b.w - 16.0, step * 12.0 / 16.0),
        _ => element.text.lines().map(str::to_string).collect(),
    };
    for ln in &lines {
        if y > b.bottom() - 8.0 {
            break;
        }
        cx.label(
            element,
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
pub(super) fn legend(
    cx: &mut Ctx,
    element: &Element,
    items: &[cardinal_core::LegendItem],
    style: &Style,
) {
    let Style {
        palette: t,
        ink,
        tc,
        bounds: b,
        ..
    } = *style;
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
    if !element.text.trim().is_empty() {
        cx.label(
            element,
            Rect::new(b.x + 8.0, y, b.w - 16.0, 16.0),
            &element.text,
            tc,
            12.0,
            true,
            Align::Left,
        );
        y += 18.0;
    }
    let row = extra::legend_row(&element.extra);
    let mut x = b.x + 8.0;
    for it in items {
        if let Some(sample) = it.sample {
            line_sample(cx, Point::new(x, y + 8.0), sample, ink);
        } else if let Some(shape) = it.shape {
            legend_shape(cx, Rect::new(x, y + 3.0, 10.0, 10.0), shape, it.color, ink);
        } else if let Some(swatch) = it.color {
            cx.out.push(Prim::Rect {
                r: Rect::new(x, y + 3.0, 10.0, 10.0),
                fill: Some(rgba(swatch)),
                stroke: Some(Stroke {
                    color: ink,
                    width: 1.0,
                    dash: None,
                }),
                radius: 2.0,
            });
        }
        let width = it.text.chars().count() as f32 * 6.6;
        cx.text(
            Rect::new(x + 34.0, y, width + 4.0, 16.0),
            it.text.clone(),
            11.5,
            tc,
            Align::Left,
            false,
            false,
        );
        if row {
            x += 42.0 + width;
        } else {
            y += 18.0;
        }
    }
}

/// Draws `shape` in `r`, filled with `color` when there is one.
fn legend_shape(
    cx: &mut Ctx,
    r: Rect,
    shape: cardinal_core::LegendShape,
    color: Option<cardinal_core::Color>,
    ink: Rgba,
) {
    let fill = color.map(rgba);
    let stroke = Some(Stroke {
        color: ink,
        width: 1.0,
        dash: None,
    });
    cx.out.push(match shape {
        cardinal_core::LegendShape::Rectangle => Prim::Rect {
            r,
            fill,
            stroke,
            radius: 1.0,
        },
        cardinal_core::LegendShape::Ellipse => Prim::Ellipse { r, fill, stroke },
        cardinal_core::LegendShape::Diamond => Prim::Path {
            pts: vec![
                Point::new(r.x + r.w / 2.0, r.y),
                Point::new(r.x + r.w, r.y + r.h / 2.0),
                Point::new(r.x + r.w / 2.0, r.y + r.h),
                Point::new(r.x, r.y + r.h / 2.0),
            ],
            closed: true,
            fill,
            stroke,
        },
    });
}

/// Draws a short sample of a connection at `from`: a line, dashed or solid, with an arrowhead at each end that has one.
fn line_sample(cx: &mut Ctx, from: Point, sample: cardinal_core::LineSample, ink: Rgba) {
    const LENGTH: f32 = 26.0;
    let stroke = Stroke {
        color: ink,
        width: 1.5,
        dash: sample.dashed.then_some(super::DASH),
    };
    cx.out.push(Prim::Path {
        pts: vec![from, Point::new(from.x + LENGTH, from.y)],
        closed: false,
        fill: None,
        stroke: Some(stroke),
    });
    let head = |tip: Point, toward: f32| Prim::Path {
        pts: vec![
            tip,
            Point::new(tip.x + toward * 7.0, tip.y - 3.5),
            Point::new(tip.x + toward * 7.0, tip.y + 3.5),
        ],
        closed: true,
        fill: Some(ink),
        stroke: None,
    };
    if sample.start_arrow {
        cx.out.push(head(from, 1.0));
    }
    if sample.end_arrow {
        cx.out.push(head(Point::new(from.x + LENGTH, from.y), -1.0));
    }
}

/// Draws a code block: a title bar with the file name and language, then the code in a mono font, one numbered row
/// per line, stopping at the bottom edge.
pub(super) fn code(cx: &mut Ctx, element: &Element, style: &Style) {
    const BAR: f32 = 24.0;
    const ROW: f32 = 15.0;
    const GUTTER: f32 = 30.0;
    let Style {
        palette: t,
        tc,
        bounds: b,
        ..
    } = *style;
    let wash = mix(t.sheet, t.ink, 0.05);
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(wash),
        stroke: Some(Stroke {
            color: t.hairline_strong,
            width: 1.0,
            dash: None,
        }),
        radius: 6.0,
    });
    cx.out.push(Prim::Rect {
        r: Rect::new(b.x, b.y, b.w, BAR),
        fill: Some(mix(t.sheet, t.ink, 0.1)),
        stroke: None,
        radius: 6.0,
    });
    let file = element
        .extra
        .get(extra::CODE_FILE)
        .map_or("", String::as_str);
    let language = element
        .extra
        .get(extra::CODE_LANG)
        .map_or("", String::as_str);
    let muted = mix(tc, t.sheet, 0.35);
    cx.text(
        Rect::new(b.x + 10.0, b.y + 2.0, b.w * 0.6, 20.0),
        file,
        11.0,
        tc,
        Align::Left,
        true,
        false,
    );
    cx.text(
        Rect::new(b.x + b.w * 0.6, b.y + 2.0, b.w * 0.4 - 10.0, 20.0),
        language,
        10.5,
        muted,
        Align::Right,
        true,
        false,
    );
    let numbers = extra::code_numbers(&element.extra);
    let rows = ((b.h - BAR - 8.0) / ROW).max(0.0) as usize;
    for (i, line) in element.text.lines().take(rows).enumerate() {
        let y = b.y + BAR + 6.0 + i as f32 * ROW;
        if numbers {
            cx.text(
                Rect::new(b.x + 6.0, y, GUTTER - 10.0, ROW),
                (i + 1).to_string(),
                10.5,
                muted,
                Align::Right,
                true,
                false,
            );
        }
        let left = if numbers { GUTTER + 4.0 } else { 10.0 };
        cx.text(
            Rect::new(b.x + left, y, b.w - left - 8.0, ROW),
            line,
            11.5,
            tc,
            Align::Left,
            true,
            false,
        );
    }
}

use cardinal_i18n::tr;
use gpui::{
    canvas, div, point, prelude::*, px, quad, rgb, AnimationExt, Bounds, Div, FontWeight,
    IntoElement, PathBuilder, Pixels, Point, Rgba, SpringAnimation, SpringConfig, Styled, Window,
};

use crate::io::{Background, RailMode};
use crate::theme::{Tokens, MONO_FONT};
use crate::tools::Tool;

/// Size of the background preview drawn inside each card of the settings dialog.
pub(super) const W: f32 = 168.0;
pub(super) const H: f32 = 104.0;

/// Size of the live window on the right of the setup.
const LIVE_W: f32 = 560.0;
const LIVE_H: f32 = 400.0;

/// Width of the live window's tool rail, compact and with names.
const RAIL: [f32; 2] = [40.0, 140.0];

/// The spring every moving part of the setup follows: critically damped, settled in about 300 ms.
pub(super) const SPRING: SpringConfig = SpringConfig::new(400.0, 40.0, 1.0);

/// The strokes of the mark on its 64 grid, in drawing order; the last is the accent bar.
const STROKES: [((f32, f32), (f32, f32)); 5] = [
    ((6.0, 32.0), (34.0, 32.0)),
    ((34.0, 32.0), (58.0, 12.0)),
    ((34.0, 32.0), (58.0, 32.0)),
    ((34.0, 32.0), (58.0, 52.0)),
    ((20.0, 22.0), (20.0, 42.0)),
];

fn stroke(window: &mut Window, from: Point<Pixels>, to: Point<Pixels>, width: Pixels, color: Rgba) {
    let mut pb = PathBuilder::stroke(width);
    pb.move_to(from);
    pb.line_to(to);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// The Cardinal mark: a crow's-foot on a dark rounded square, drawn at `size` pixels.
pub(super) fn logo(size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let scale = size / 64.0;
            window.paint_quad(quad(
                bounds,
                px(14.0 * scale),
                rgb(0x16181C),
                px(0.0),
                gpui::transparent_black(),
                Default::default(),
            ));
            // The SVG source draws on a 64 grid translated by 10.88 and scaled by 0.66.
            let at = |x: f32, y: f32| {
                point(
                    bounds.origin.x + px((10.88 + x * 0.66) * scale),
                    bounds.origin.y + px((10.88 + y * 0.66) * scale),
                )
            };
            let width = px(6.0 * 0.66 * scale);
            for (i, (from, to)) in STROKES.iter().enumerate() {
                let color = [rgb(0xE7E9ED), rgb(0x5B7CFF)][(i == STROKES.len() - 1) as usize];
                stroke(window, at(from.0, from.1), at(to.0, to.1), width, color);
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// The bare mark at `size` pixels in `ink` and `accent`, drawn up to `progress` from 0 to 1, one stroke after another.
pub(super) fn mark(size: f32, ink: Rgba, accent: Rgba, progress: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let scale = size / 64.0;
            let at = |x: f32, y: f32| {
                point(
                    bounds.origin.x + px(x * scale),
                    bounds.origin.y + px(y * scale),
                )
            };
            let count = STROKES.len() as f32;
            for (i, (from, to)) in STROKES.iter().enumerate() {
                let done = (progress * count - i as f32).clamp(0.0, 1.0);
                if done <= 0.0 {
                    break;
                }
                let end = (
                    from.0 + (to.0 - from.0) * done,
                    from.1 + (to.1 - from.1) * done,
                );
                let color = [ink, accent][(i == STROKES.len() - 1) as usize];
                stroke(
                    window,
                    at(from.0, from.1),
                    at(end.0, end.1),
                    px(5.0 * scale),
                    color,
                );
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// A tiny window in the colors of `tokens`, `w` pixels wide: a title strip over a sheet holding one shape.
pub(super) fn mini(tokens: &Tokens, w: f32) -> Div {
    div()
        .w(px(w))
        .h(px(54.0))
        .flex_none()
        .flex()
        .flex_col()
        .child(div().h(px(9.0)).flex_none().bg(tokens.chrome))
        .child(
            div().relative().flex_1().bg(tokens.sheet).child(
                div()
                    .absolute()
                    .left(px(w * 0.3))
                    .top(px(13.0))
                    .w(px(w * 0.4))
                    .h(px(14.0))
                    .rounded(px(2.0))
                    .border_1()
                    .border_color(tokens.ink),
            ),
        )
}

/// A swatch of the `background` pattern on the sheet, for the background choices of the setup.
pub(super) fn swatch(tokens: &Tokens, background: Background) -> Div {
    div()
        .w(px(84.0))
        .h(px(54.0))
        .relative()
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(tokens.sheet)
        .border_1()
        .border_color(tokens.hairline)
        .child(pattern(tokens, background, 10.0))
}

/// The sheet with two shapes over the `background` pattern, in the colors of `tokens`.
pub(super) fn sheet(tokens: &Tokens, background: Background) -> Div {
    let shape = |x: f32, y: f32| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(50.0))
            .h(px(22.0))
            .rounded(px(3.0))
            .bg(tokens.shape_fill)
            .border_1()
            .border_color(tokens.ink_muted)
    };
    div()
        .relative()
        .w(px(W))
        .h(px(H))
        .bg(tokens.sheet)
        .child(pattern(tokens, background, 12.0))
        .child(shape(22.0, 22.0))
        .child(shape(96.0, 60.0))
}

/// The `background` pattern in the grid color of `tokens`, `step` pixels apart, filling its parent.
pub(super) fn pattern(tokens: &Tokens, background: Background, step: f32) -> impl IntoElement {
    let grid = tokens.grid;
    canvas(
        |_, _, _| {},
        move |b, _, window, _| paint_pattern(background, b, grid, step, window),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn paint_pattern(
    background: Background,
    bounds: Bounds<Pixels>,
    color: Rgba,
    step: f32,
    window: &mut Window,
) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let cell = |x: f32, y: f32, cw: f32, ch: f32| {
        Bounds::new(point(px(x), px(y)), gpui::size(px(cw), px(ch)))
    };
    match background {
        Background::Dots => {
            let mut y = step;
            while y < h {
                let mut x = step;
                while x < w {
                    window.paint_quad(gpui::fill(
                        cell(x0 + x - 1.0, y0 + y - 1.0, 2.0, 2.0),
                        color,
                    ));
                    x += step;
                }
                y += step;
            }
        }
        Background::Grid => {
            let mut x = step;
            while x < w {
                window.paint_quad(gpui::fill(cell(x0 + x, y0, 1.0, h), color));
                x += step;
            }
            let mut y = step;
            while y < h {
                window.paint_quad(gpui::fill(cell(x0, y0 + y, w, 1.0), color));
                y += step;
            }
        }
        Background::Plain => {}
    }
}

/// A rounded box of the title bar, in the panel color with a hairline.
fn chip(tokens: &Tokens) -> Div {
    div()
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(5.0))
        .bg(tokens.panel)
        .border_1()
        .border_color(tokens.hairline)
        .whitespace_nowrap()
}

/// A Cardinal window drawn from the live tokens `tokens`, so it follows every choice of the setup as it is made: the
/// language of its words, the mode and accent of its colors, the `background` of its sheet and the `rail` mode,
/// whose width springs between compact and named.
pub(super) fn live(
    tokens: &Tokens,
    rail: RailMode,
    background: Background,
    reduce_motion: bool,
) -> impl IntoElement {
    let bar = div()
        .h(px(32.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .border_b_1()
        .border_color(tokens.hairline)
        .child(logo(16.0))
        .child(
            chip(tokens)
                .gap(px(6.0))
                .text_size(px(11.5))
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.accent_text)
                        .child("CON"),
                )
                .child(tr!("onboarding.preview.tab")),
        )
        .child(div().flex_1())
        .child(
            chip(tokens)
                .gap(px(12.0))
                .text_size(px(11.0))
                .text_color(tokens.text_muted)
                .child(tr!("shell.commands"))
                .child(div().text_color(tokens.text_faint).child("Ctrl K")),
        )
        .child(
            div()
                .h(px(22.0))
                .px(px(9.0))
                .flex()
                .flex_none()
                .items_center()
                .rounded(px(5.0))
                .bg(tokens.accent)
                .text_color(tokens.on_accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .child(tr!("onboarding.preview.primary")),
        );
    let sheet = div()
        .relative()
        .flex_1()
        .h_full()
        .overflow_hidden()
        .bg(tokens.sheet)
        .flex()
        .items_center()
        .justify_center()
        .child(pattern(tokens, background, 16.0))
        .child(er(tokens));
    let field = div()
        .h(px(22.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .rounded(px(4.0))
        .border_1()
        .border_color(tokens.hairline_strong)
        .bg(tokens.raised)
        .child(tr!("onboarding.preview.customer"));
    let inspector = div()
        .w(px(132.0))
        .flex_none()
        .border_l_1()
        .border_color(tokens.hairline)
        .bg(tokens.panel)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .text_size(px(11.0))
        .child(
            div()
                .text_color(tokens.text_muted)
                .child(tr!("tools.label.entity")),
        )
        .child(
            div()
                .text_color(tokens.text_muted)
                .child(tr!("onboarding.preview.name")),
        )
        .child(field);
    let status = div()
        .h(px(22.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(10.0))
        .border_t_1()
        .border_color(tokens.hairline)
        .text_size(px(10.5))
        .text_color(tokens.text_muted)
        .child(tr!("core.diagram_kind.conceptual"))
        .child(tr!("onboarding.preview.saved"))
        .child(div().flex_1())
        .child(div().font_family(MONO_FONT).child("100%"));
    div()
        .w(px(LIVE_W))
        .h(px(LIVE_H))
        .flex_none()
        .flex()
        .flex_col()
        .rounded(px(9.0))
        .border_1()
        .border_color(tokens.hairline_strong)
        .overflow_hidden()
        .bg(tokens.chrome)
        .text_color(tokens.text)
        .shadow_lg()
        .child(bar)
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .child(tool_rail(tokens, rail, reduce_motion))
                .child(sheet)
                .child(inspector),
        )
        .child(status)
}

/// A group heading of the live rail: its name when the rail is `wide`, a thin divider otherwise.
fn rail_heading(tokens: &Tokens, wide: bool, text: &'static str) -> Div {
    if wide {
        return div()
            .h(px(18.0))
            .px(px(4.0))
            .pt(px(6.0))
            .text_size(px(9.5))
            .text_color(tokens.text_faint)
            .whitespace_nowrap()
            .child(text);
    }
    div().h(px(1.0)).mx(px(6.0)).my(px(4.0)).bg(tokens.hairline)
}

/// The rail of the live window: tool glyphs in groups, with their names and keys when `rail` is wide.
fn tool_rail(tokens: &Tokens, rail: RailMode, reduce_motion: bool) -> impl IntoElement {
    let wide = rail == RailMode::Wide;
    let tool = |tool: Tool| {
        let on = tool == Tool::Entity;
        let color = [tokens.text_muted, tokens.accent_text][on as usize];
        div()
            .h(px(26.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(5.0))
            .rounded(px(5.0))
            .text_size(px(11.5))
            .text_color(color)
            .whitespace_nowrap()
            .when(on, |d| d.bg(tokens.accent_wash))
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| crate::tools::paint_glyph(tool, b, color, window, cx),
                )
                .size(px(16.0))
                .flex_none(),
            )
            .when(wide, |d| {
                d.child(div().flex_1().child(tool.label())).child(
                    div()
                        .text_size(px(10.0))
                        .text_color(tokens.text_faint)
                        .child(tool.key()),
                )
            })
    };
    div()
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .py(px(8.0))
        .px(px(5.0))
        .overflow_hidden()
        .border_r_1()
        .border_color(tokens.hairline)
        .child(rail_heading(
            tokens,
            wide,
            tr!("onboarding.preview.navigate"),
        ))
        .child(tool(Tool::Select))
        .child(rail_heading(
            tokens,
            wide,
            tr!("onboarding.preview.elements"),
        ))
        .child(tool(Tool::Entity))
        .child(tool(Tool::Relationship))
        .child(tool(Tool::Attribute))
        .child(rail_heading(
            tokens,
            wide,
            tr!("onboarding.preview.connect"),
        ))
        .child(tool(Tool::Link))
        .with_spring(
            "onboarding-rail",
            SpringAnimation::new(SPRING).to(RAIL[wide as usize]),
            move |d, w| {
                d.w(px(if reduce_motion {
                    RAIL[wide as usize]
                } else {
                    w
                }))
            },
        )
}

/// A small conceptual model on the live sheet: a customer places orders, the customer selected, with its key.
fn er(tokens: &Tokens) -> Div {
    let (ink, sheet, accent) = (tokens.ink, tokens.sheet, tokens.accent);
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let rect =
                |x: f32, y: f32, w: f32, h: f32| Bounds::new(at(x, y), gpui::size(px(w), px(h)));
            let line = px(1.5);
            let box_ = |r: Bounds<Pixels>, round: f32, fill: Rgba, width: f32, color: Rgba| {
                quad(r, px(round), fill, px(width), color, Default::default())
            };
            for x in [12.0, 230.0] {
                window.paint_quad(box_(rect(x, 70.0, 88.0, 40.0), 0.0, sheet, 1.5, ink));
            }
            let diamond = [
                at(165.0, 64.0),
                at(202.0, 90.0),
                at(165.0, 116.0),
                at(128.0, 90.0),
            ];
            let mut fill = PathBuilder::fill();
            let mut edge = PathBuilder::stroke(line);
            fill.move_to(diamond[0]);
            edge.move_to(diamond[0]);
            for point in diamond[1..].iter().chain([&diamond[0]]) {
                fill.line_to(*point);
                edge.line_to(*point);
            }
            if let Ok(path) = fill.build() {
                window.paint_path(path, sheet);
            }
            if let Ok(path) = edge.build() {
                window.paint_path(path, ink);
            }
            stroke(window, at(100.0, 90.0), at(128.0, 90.0), line, ink);
            stroke(window, at(202.0, 90.0), at(230.0, 90.0), line, ink);
            stroke(window, at(56.0, 45.0), at(56.0, 70.0), line, ink);
            let clear: Rgba = gpui::transparent_black().into();
            window.paint_quad(box_(rect(51.0, 35.0, 10.0, 10.0), 5.0, sheet, 1.25, accent));
            window.paint_quad(box_(rect(7.0, 65.0, 98.0, 50.0), 2.0, clear, 1.25, accent));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let word = |x: f32, y: f32, w: f32, h: f32, text: &'static str| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.0))
            .text_color(ink)
            .whitespace_nowrap()
            .child(text)
    };
    let small = |x: f32, y: f32, text: &'static str| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .text_size(px(10.0))
            .font_family(MONO_FONT)
            .text_color(ink)
            .child(text)
    };
    div()
        .relative()
        .w(px(330.0))
        .h(px(170.0))
        .flex_none()
        .child(drawing)
        .child(word(
            12.0,
            70.0,
            88.0,
            40.0,
            tr!("onboarding.preview.customer"),
        ))
        .child(word(
            128.0,
            64.0,
            74.0,
            52.0,
            tr!("onboarding.preview.places"),
        ))
        .child(word(
            230.0,
            70.0,
            88.0,
            40.0,
            tr!("onboarding.preview.order"),
        ))
        .child(small(104.0, 71.0, "(0,n)"))
        .child(small(200.0, 71.0, "(1,1)"))
        .child(word(66.0, 28.0, 14.0, 12.0, "id"))
}

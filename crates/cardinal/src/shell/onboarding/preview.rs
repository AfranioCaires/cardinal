use gpui::{
    canvas, div, point, prelude::*, px, quad, rgb, Bounds, Div, IntoElement, PathBuilder, Pixels,
    Rgba, Styled, Window,
};

use crate::io::Background;
use crate::theme::Tokens;

/// Size of the preview drawn inside each choice card.
pub(super) const W: f32 = 168.0;
pub(super) const H: f32 = 104.0;

/// The Cardinal mark: a crow's-foot on a dark rounded square, drawn at `size` pixels.
pub(super) fn logo(size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let s = size / 64.0;
            let x0 = f32::from(b.origin.x);
            let y0 = f32::from(b.origin.y);
            window.paint_quad(quad(
                b,
                px(14.0 * s),
                rgb(0x16181C),
                px(0.0),
                gpui::transparent_black(),
                Default::default(),
            ));
            // The SVG source draws on a 64 grid translated by 10.88 and scaled by 0.66.
            let p = |x: f32, y: f32| {
                point(
                    px(x0 + (10.88 + x * 0.66) * s),
                    px(y0 + (10.88 + y * 0.66) * s),
                )
            };
            let line = |pts: &[(f32, f32)], color: Rgba, window: &mut Window| {
                let mut pb = PathBuilder::stroke(px(6.0 * 0.66 * s));
                pb.move_to(p(pts[0].0, pts[0].1));
                for q in &pts[1..] {
                    pb.line_to(p(q.0, q.1));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };
            let ink = rgb(0xE7E9ED);
            line(&[(6.0, 32.0), (34.0, 32.0)], ink, window);
            for y in [12.0, 32.0, 52.0] {
                line(&[(34.0, 32.0), (58.0, y)], ink, window);
            }
            line(&[(20.0, 22.0), (20.0, 42.0)], rgb(0x5B7CFF), window);
        },
    )
    .size(px(size))
    .flex_none()
}

/// A miniature Cardinal window in the colors of `n`, with `accent` on the active tool and the selection.
pub(super) fn window(n: &Tokens, accent: Rgba) -> Div {
    let shape = |x: f32, y: f32, w: f32, selected: bool| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(18.0))
            .rounded(px(3.0))
            .bg(n.shape_fill)
            .border_1()
            .border_color(if selected { accent } else { n.ink_muted })
    };
    let rail = div()
        .w(px(14.0))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.0))
        .pt(px(6.0))
        .bg(n.chrome)
        .border_r_1()
        .border_color(n.hairline)
        .child(div().size(px(7.0)).rounded(px(2.0)).bg(accent))
        .children((0..3).map(|_| div().size(px(7.0)).rounded(px(2.0)).bg(n.hairline_strong)));
    let sheet = div()
        .relative()
        .flex_1()
        .h_full()
        .bg(n.sheet)
        .child(shape(14.0, 14.0, 44.0, false))
        .child(shape(80.0, 44.0, 52.0, true))
        .child(
            div()
                .absolute()
                .left(px(58.0))
                .top(px(23.0))
                .w(px(22.0))
                .h(px(1.0))
                .bg(n.ink_muted),
        )
        .child(
            div()
                .absolute()
                .left(px(80.0))
                .top(px(23.0))
                .w(px(1.0))
                .h(px(21.0))
                .bg(n.ink_muted),
        );
    div()
        .w(px(W))
        .h(px(H))
        .flex()
        .flex_col()
        .bg(n.chrome)
        .child(
            div()
                .h(px(12.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(3.0))
                .px(px(5.0))
                .border_b_1()
                .border_color(n.hairline)
                .child(
                    div()
                        .w(px(22.0))
                        .h(px(5.0))
                        .rounded(px(2.0))
                        .bg(n.hairline_strong),
                )
                .child(div().w(px(16.0)).h(px(5.0)).rounded(px(2.0)).bg(n.hairline)),
        )
        .child(div().flex_1().flex().child(rail).child(sheet))
}

/// The sheet with two shapes over the `background` pattern, in the colors of `t`.
pub(super) fn sheet(t: &Tokens, background: Background) -> Div {
    let grid = t.grid;
    let pattern = canvas(
        |_, _, _| {},
        move |b, _, window, _| paint_pattern(background, b, grid, window),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let shape = |x: f32, y: f32| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(50.0))
            .h(px(22.0))
            .rounded(px(3.0))
            .bg(t.shape_fill)
            .border_1()
            .border_color(t.ink_muted)
    };
    div()
        .relative()
        .w(px(W))
        .h(px(H))
        .bg(t.sheet)
        .child(pattern)
        .child(shape(22.0, 22.0))
        .child(shape(96.0, 60.0))
}

fn paint_pattern(background: Background, b: Bounds<Pixels>, color: Rgba, window: &mut Window) {
    let step = 12.0;
    let x0 = f32::from(b.origin.x);
    let y0 = f32::from(b.origin.y);
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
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

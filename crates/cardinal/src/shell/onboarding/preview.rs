use crate::theme::tokens::{optical, space};
use crate::ui;
use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, Bounds, Context, Div, FontWeight, IntoElement,
    Pixels, Rgba, SharedString, Stateful, Styled, Window,
};

use crate::commands::Cmd;
use crate::io::Background;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Size of the background preview drawn inside each card of the settings dialog.
const W: f32 = 168.0;
const H: f32 = 104.0;

/// A selectable card: a preview with a caption, outlined in the accent when chosen.
fn card(
    tokens: &Tokens,
    id: SharedString,
    on: bool,
    preview: Div,
    label: &'static str,
) -> Stateful<Div> {
    let ring = if on {
        tokens.accent
    } else {
        tokens.hairline_strong
    };
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(space::RELATED))
        .cursor_pointer()
        .child(
            div()
                .rounded(ui::radius(ui::Component::Control))
                .p(px(optical::RING_GAP))
                .border_2()
                .border_color(if on {
                    tokens.accent
                } else {
                    gpui::transparent_black().into()
                })
                .child(
                    div()
                        .rounded(ui::radius(ui::Component::ListRow))
                        .border_1()
                        .border_color(ring)
                        .overflow_hidden()
                        .child(preview),
                ),
        )
        .child(
            div()
                .text_size(ui::text_size(ui::TextRole::Control))
                .when(on, |d| {
                    d.text_color(tokens.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.text_color(tokens.text_muted))
                .child(label),
        )
}

impl Workspace {
    /// One card per sheet background, each with a miniature of the pattern; used by the settings dialog.
    pub(crate) fn background_picker(
        &self,
        tokens: &Tokens,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.settings.background();
        let cards: Vec<_> = Background::ALL
            .iter()
            .map(|b| {
                let background = *b;
                card(
                    tokens,
                    SharedString::from(format!("{id}-{background:?}")),
                    background == current,
                    sheet(tokens, background),
                    background.label(),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_cmd(Cmd::Background(background), window, cx);
                    cx.notify();
                }))
            })
            .collect();
        div()
            .flex()
            .gap(px(space::GROUPS))
            .children(cards)
            .into_any_element()
    }
}

/// The sheet with two shapes over the `background` pattern, in the colors of `tokens`.
fn sheet(tokens: &Tokens, background: Background) -> Div {
    let shape = |x: f32, y: f32| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(50.0))
            .h(px(22.0))
            .rounded(ui::radius(ui::Component::Chip))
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

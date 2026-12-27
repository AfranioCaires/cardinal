//! The page behind an open sheet, which shrinks onto a black backdrop and follows the sheet back as it is pulled down,
//! as Vaul's `shouldScaleBackground` does on the web.
use gpui::{div, point, prelude::*, px, scaled, App, Window};

use super::sheet::Drawer;
use crate::ui;

/// How much narrower than the window the page gets behind an open sheet, in pixels.
const NARROWER: f32 = 26.0;
/// How far down the page moves behind an open sheet, in pixels.
const DOWN: f32 = 14.0;
/// The page's corner radius behind an open sheet, in pixels.
const RADIUS: f32 = 8.0;
/// The width of the black frame that rounds the page's corners.
const FRAME: f32 = 8.0;

/// Where the page is behind a sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    scale: f32,
    down: f32,
    radius: f32,
}

/// Where a page `width` pixels wide is while the share `hidden` of its sheet is below the edge, 0 for an open sheet and
/// 1 for one that is gone.
fn placement(width: f32, hidden: f32) -> Placement {
    let hidden = hidden.clamp(0.0, 1.0);
    let open = ((width - NARROWER) / width.max(1.0)).clamp(0.0, 1.0);
    Placement {
        scale: (open + hidden * (1.0 - open)).min(1.0),
        down: DOWN * (1.0 - hidden),
        radius: RADIUS * (1.0 - hidden),
    }
}

/// `page` where `sheet`, when one is open over it, puts it at this frame.
pub(super) fn behind(
    page: impl IntoElement,
    sheet: Option<&Drawer>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let now = ui::motion::now(cx);
    let hidden = sheet.map_or(1.0, |sheet| sheet.hidden(now));
    let Placement {
        scale,
        down,
        radius,
    } = placement(f32::from(window.viewport_size().width), hidden);
    div()
        .size_full()
        .when(sheet.is_some(), |this| this.bg(gpui::black()))
        .child(
            scaled(
                scale,
                div()
                    .size_full()
                    .relative()
                    .child(page)
                    // A content mask has square corners, so a frame of the backdrop's color rounds the page's.
                    .when(radius > 0.0, |this| {
                        this.child(
                            div()
                                .absolute()
                                .inset(px(-FRAME))
                                .border(px(FRAME))
                                .border_color(gpui::black())
                                .rounded(px(radius + FRAME)),
                        )
                    }),
            )
            .around(point(0.5, 0.0))
            .moved(point(px(0.0), px(down)))
            .moving(hidden > 0.0),
        )
}

#[cfg(test)]
mod tests {
    use gpui::{canvas, fill, size, Bounds, Context, Pixels, Render, TestAppContext};

    use super::*;

    /// Paints a square and a hairline scaled to half and moved, then the same square as it is.
    struct Halved {
        moving: bool,
    }

    fn square() -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(10.0)), size(px(20.0), px(20.0)))
    }

    impl Render for Halved {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let inside = canvas(
                |_, _, _| {},
                |_, _, window, _| {
                    window.paint_quad(
                        fill(square(), gpui::red())
                            .corner_radii(px(4.0))
                            .border_widths(px(1.0))
                            .border_color(gpui::green()),
                    );
                    let line = Bounds::new(point(px(10.0), px(41.0)), size(px(40.0), px(1.0)));
                    window.paint_quad(fill(line, gpui::yellow()));
                },
            )
            .size_full();
            let outside = canvas(
                |_, _, _| {},
                |_, _, window, _| window.paint_quad(fill(square(), gpui::blue())),
            )
            .absolute()
            .inset_0();
            div()
                .size_full()
                .child(
                    scaled(0.5, inside)
                        .around(point(0.0, 0.0))
                        .moved(point(px(4.0), px(8.0)))
                        .moving(self.moving),
                )
                .child(outside)
        }
    }

    #[gpui::test]
    fn a_scaled_element_scales_what_it_paints_and_nothing_else(cx: &mut TestAppContext) {
        for moving in [false, true] {
            let (_, cx) = cx.add_window_view(|_, _| Halved { moving });
            let (factor, viewport, quads) = cx.update(|window, _| {
                (
                    window.scale_factor(),
                    window.viewport_size(),
                    window.painted_quads(),
                )
            });
            let place = |bounds: &Bounds<gpui::ScaledPixels>| {
                [
                    bounds.origin.x.0,
                    bounds.origin.y.0,
                    bounds.size.width.0,
                    bounds.size.height.0,
                ]
                .map(|value| value / factor)
            };
            let painted = |color: gpui::Hsla| {
                quads
                    .iter()
                    .find(|quad| quad.background == color.into())
                    .expect("a quad of the color is painted")
            };
            // A rounded quad is painted in parts: its inside, and its border as strips cut by masks.
            let strips: Vec<_> = quads
                .iter()
                .filter(|quad| quad.border_widths.top.0 > 0.0)
                .collect();
            let square = strips.first().expect("the square has a border");
            let line = painted(gpui::yellow());
            let plain = painted(gpui::blue());
            assert_eq!(place(&square.bounds), [9.0, 13.0, 10.0, 10.0]);
            assert_eq!(square.corner_radii.top_left.0, 2.0 * factor);
            assert!(square.border_widths.top.0 >= 1.0);
            assert!(strips.iter().all(|strip| {
                let cut = strip.content_mask.bounds.size;
                cut.width.0 >= 1.0 && cut.height.0 >= 1.0
            }));
            assert!(line.bounds.size.height.0 >= 1.0);
            assert_eq!(place(&plain.bounds), [10.0, 10.0, 20.0, 20.0]);
            // The window still clips the scaled element at its own edges.
            assert_eq!(
                place(&line.content_mask.bounds),
                [
                    0.0,
                    0.0,
                    f32::from(viewport.width),
                    f32::from(viewport.height)
                ]
            );
        }
    }

    #[test]
    fn the_page_recedes_behind_an_open_sheet() {
        assert_eq!(
            placement(390.0, 0.0),
            Placement {
                scale: 364.0 / 390.0,
                down: 14.0,
                radius: 8.0
            }
        );
    }

    #[test]
    fn the_page_follows_the_sheet_back_to_its_place() {
        let half = placement(390.0, 0.5);
        assert!((half.scale - 377.0 / 390.0).abs() < 1e-6);
        assert_eq!((half.down, half.radius), (7.0, 4.0));
        let back = Placement {
            scale: 1.0,
            down: 0.0,
            radius: 0.0,
        };
        assert_eq!(placement(390.0, 1.0), back);
        assert_eq!(placement(390.0, 1.2), back);
    }

    #[test]
    fn a_sheet_pulled_past_its_top_leaves_the_page_where_it_is() {
        assert_eq!(placement(390.0, -0.1), placement(390.0, 0.0));
    }

    #[test]
    fn a_window_without_a_size_keeps_the_scale_finite() {
        assert_eq!(placement(0.0, 0.0).scale, 0.0);
        assert_eq!(placement(0.0, 1.0).scale, 1.0);
    }
}

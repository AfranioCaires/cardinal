//! Background patterns of the canvas: dots and lines, drawn in screen space for the visible area only.
//!
//! The spacing is 20 diagram units, doubled while the on-screen gap would be under 12 pixels so
//! the pattern never turns into noise when zoomed out.

use cardinal_core::Point;
use gpui::{point, px, quad, size, Bounds, Pixels, Window};

use crate::render::paint::View;

/// Grid spacing in diagram units for the current zoom.
pub(super) fn grid_step(view: &View) -> f32 {
    let mut step = 20.0;
    while step * view.zoom < 12.0 {
        step *= 2.0;
    }
    step
}

/// Paints a line grid across `bounds` in `color` at 55% of its alpha.
pub(crate) fn paint_lines(
    view: &View,
    bounds: Bounds<Pixels>,
    color: gpui::Rgba,
    window: &mut Window,
) {
    let step = grid_step(view);
    let tl = view.to_diagram(bounds.origin);
    let br = view.to_diagram(bounds.bottom_right());
    let mut faint = color;
    faint.a *= 0.55;
    let line = |window: &mut Window, origin: gpui::Point<Pixels>, sz: gpui::Size<Pixels>| {
        window.paint_quad(quad(
            Bounds { origin, size: sz },
            px(0.0),
            faint,
            px(0.0),
            gpui::transparent_black(),
            Default::default(),
        ))
    };
    for gx in (tl.x / step).floor() as i64..=(br.x / step).ceil() as i64 {
        let screen = view.to_screen(Point::new(gx as f32 * step, 0.0));
        line(
            window,
            point(screen.x, bounds.origin.y),
            size(px(1.0), bounds.size.height),
        );
    }
    for gy in (tl.y / step).floor() as i64..=(br.y / step).ceil() as i64 {
        let screen = view.to_screen(Point::new(0.0, gy as f32 * step));
        line(
            window,
            point(bounds.origin.x, screen.y),
            size(bounds.size.width, px(1.0)),
        );
    }
}

/// Paints a dot grid across `bounds`.
///
/// Draws nothing when more than 40,000 dots would be visible, which only happens in extreme zoom-out and would stall the frame.
pub(crate) fn paint_grid(
    view: &View,
    bounds: Bounds<Pixels>,
    color: gpui::Rgba,
    window: &mut Window,
) {
    let step = grid_step(view);
    let tl = view.to_diagram(bounds.origin);
    let br = view.to_diagram(bounds.bottom_right());
    let x0 = (tl.x / step).floor() as i64;
    let x1 = (br.x / step).ceil() as i64;
    let y0 = (tl.y / step).floor() as i64;
    let y1 = (br.y / step).ceil() as i64;
    if (x1 - x0) * (y1 - y0) > 40_000 {
        return;
    }
    let dot = px(1.5);
    for gx in x0..=x1 {
        for gy in y0..=y1 {
            let screen = view.to_screen(Point::new(gx as f32 * step, gy as f32 * step));
            window.paint_quad(quad(
                Bounds {
                    origin: point(screen.x - px(0.75), screen.y - px(0.75)),
                    size: size(dot, dot),
                },
                px(0.75),
                color,
                px(0.0),
                gpui::transparent_black(),
                Default::default(),
            ));
        }
    }
}

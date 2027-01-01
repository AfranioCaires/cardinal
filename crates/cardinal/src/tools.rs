//! The tools on the rail, from [`cardinal_editor::tools`], and the painting of their icons with GPUI.

use gpui::{point, px, App, Bounds, PathBuilder, Pixels, Rgba, Window};

pub use cardinal_editor::tools::*;

/// Paints the tool's icon with `color`, its [`glyph_marks`] scaled to fit `bounds` and corrected by its
/// [`crate::assets::Optics`].
pub fn paint_glyph(
    tool: Tool,
    bounds: Bounds<Pixels>,
    color: Rgba,
    window: &mut Window,
    _cx: &mut App,
) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let fit = crate::assets::optics(&tool.optics_key()).fit(w.min(h));
    let scale = fit.side / 18.0;
    let x0 = f32::from(bounds.origin.x) + (w - fit.side) / 2.0 + fit.dx;
    let y0 = f32::from(bounds.origin.y) + (h - fit.side) / 2.0 + fit.dy;
    let at = |&(x, y): &(f32, f32)| point(px(x0 + x * scale), px(y0 + y * scale));
    for mark in glyph_marks(tool) {
        let Some((first, rest)) = mark.pts.split_first() else {
            continue;
        };
        let mut pb = match mark.paint {
            Paint::Stroke => PathBuilder::stroke(px(1.5)),
            Paint::Fill => PathBuilder::fill(),
        };
        pb.move_to(at(first));
        for corner in rest {
            pb.line_to(at(corner));
        }
        if mark.closed {
            pb.close();
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}

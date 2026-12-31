//! Builder for one page's content stream.
//!
//! [`Page`] appends PDF operators to a byte buffer. The page is drawn in a y-down coordinate system (the
//! caller flips the axis once), so diagram coordinates can be written as they are.

use super::*;

use cardinal_core::{Point, Rect};
use cardinal_scene::Rgba;

use crate::render::scene::{Align, Stroke, TextPrim};

pub(super) fn rgb(color: Rgba) -> (f32, f32, f32) {
    let blend = |x: f32| x * color.a + (1.0 - color.a);
    (blend(color.r), blend(color.g), blend(color.b))
}

/// PDF painting operator for a path: `b` fill and stroke, `f` fill, `s` close and stroke, `S` stroke, `n` neither. `stroke_closed` is `Some(closed)` when the path is stroked.
fn paint_op(filled: bool, stroke_closed: Option<bool>) -> &'static str {
    if filled {
        return if stroke_closed.is_some() { "b" } else { "f" };
    }
    match stroke_closed {
        Some(true) => "s",
        Some(false) => "S",
        None => "n",
    }
}

/// An open content stream; `ops` is the raw operator text.
pub(super) struct Page {
    pub(super) ops: Vec<u8>,
    /// The service icons and images drawn so far, in the order of their `/Im` names.
    pub(super) images: Vec<images::Source>,
}

impl Page {
    /// Draws `source` in `rect`: a service icon in the largest square centered in it, an image stretched over it.
    pub(super) fn image(&mut self, rect: &Rect, source: images::Source) {
        let square = matches!(source, images::Source::Icon(_));
        let index = self
            .images
            .iter()
            .position(|i| *i == source)
            .unwrap_or_else(|| {
                self.images.push(source);
                self.images.len() - 1
            });
        let side = rect.w.min(rect.h);
        let (w, h) = [(rect.w, rect.h), (side, side)][square as usize];
        let (x, y) = (rect.x + (rect.w - w) / 2.0, rect.y + (rect.h - h) / 2.0);
        // The page is drawn y-down, so the picture is flipped back upright.
        self.op(format!("q {w} 0 0 {} {x} {} cm /Im{index} Do Q", -h, y + h));
    }

    pub(super) fn op(&mut self, text: impl AsRef<str>) {
        self.ops.extend_from_slice(text.as_ref().as_bytes());
        self.ops.push(b'\n');
    }

    pub(super) fn fill(&mut self, color: Rgba) {
        let (red, green, blue) = rgb(color);
        self.op(format!("{red:.3} {green:.3} {blue:.3} rg"));
    }

    pub(super) fn stroke(&mut self, stroke: &Stroke) {
        let (red, green, blue) = rgb(stroke.color);
        self.op(format!(
            "{red:.3} {green:.3} {blue:.3} RG {:.2} w",
            stroke.width.max(0.5)
        ));
        self.op(match stroke.dash {
            Some([on, off]) => format!("[{on} {off}] 0 d"),
            None => "[] 0 d".into(),
        });
    }

    /// Fills and/or strokes the current path, closing it for the stroke when `closed`.
    pub(super) fn paint(&mut self, fill: &Option<Rgba>, stroke: &Option<Stroke>, closed: bool) {
        let fill = fill.filter(|c| c.a > 0.0 && closed);
        if let Some(color) = fill {
            self.fill(color);
        }
        if let Some(stroke) = stroke {
            self.stroke(stroke);
        }
        self.op(paint_op(fill.is_some(), stroke.as_ref().map(|_| closed)));
    }

    /// Starts a rectangle path with rounded corners of `radius`.
    pub(super) fn rect(&mut self, rect: &Rect, radius: f32) {
        let k = radius.min(rect.w / 2.0).min(rect.h / 2.0);
        if k <= 0.5 {
            self.op(format!("{} {} {} {} re", rect.x, rect.y, rect.w, rect.h));
            return;
        }
        let (x0, y0, x1, y1) = (rect.x, rect.y, rect.right(), rect.bottom());
        let h = k * (1.0 - KAPPA);
        self.op(format!("{} {y0} m", x0 + k));
        self.op(format!("{} {y0} l", x1 - k));
        self.op(format!("{} {y0} {x1} {} {x1} {} c", x1 - h, y0 + h, y0 + k));
        self.op(format!("{x1} {} l", y1 - k));
        self.op(format!("{x1} {} {} {y1} {} {y1} c", y1 - h, x1 - h, x1 - k));
        self.op(format!("{} {y1} l", x0 + k));
        self.op(format!("{} {y1} {x0} {} {x0} {} c", x0 + h, y1 - h, y1 - k));
        self.op(format!("{x0} {} l", y0 + k));
        self.op(format!(
            "{x0} {} {} {y0} {} {y0} c h",
            y0 + h,
            x0 + h,
            x0 + k
        ));
    }

    /// Starts an ellipse path, approximated with four cubic Bézier curves.
    pub(super) fn ellipse(&mut self, rect: &Rect) {
        let point = rect.center();
        let (rx, ry) = (rect.w / 2.0, rect.h / 2.0);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        self.op(format!("{} {} m", point.x + rx, point.y));
        self.op(format!(
            "{} {} {} {} {} {} c",
            point.x + rx,
            point.y + ky,
            point.x + kx,
            point.y + ry,
            point.x,
            point.y + ry
        ));
        self.op(format!(
            "{} {} {} {} {} {} c",
            point.x - kx,
            point.y + ry,
            point.x - rx,
            point.y + ky,
            point.x - rx,
            point.y
        ));
        self.op(format!(
            "{} {} {} {} {} {} c",
            point.x - rx,
            point.y - ky,
            point.x - kx,
            point.y - ry,
            point.x,
            point.y - ry
        ));
        self.op(format!(
            "{} {} {} {} {} {} c h",
            point.x + kx,
            point.y - ry,
            point.x + rx,
            point.y - ky,
            point.x + rx,
            point.y
        ));
    }

    /// Starts a polyline or polygon path.
    pub(super) fn path(&mut self, pts: &[Point], closed: bool) {
        for (i, point) in pts.iter().enumerate() {
            self.op(format!(
                "{} {} {}",
                point.x,
                point.y,
                if i == 0 { "m" } else { "l" }
            ));
        }
        if closed {
            self.op("h");
        }
    }

    /// Writes one line of text with its baseline at `baseline`.
    pub(super) fn text(
        &mut self,
        font: Font,
        size: f32,
        color: Rgba,
        x: f32,
        baseline: f32,
        text: &str,
    ) {
        self.fill(color);
        self.op(format!(
            "BT /{} {size:.2} Tf 1 0 0 -1 {x:.2} {baseline:.2} Tm",
            font.tag()
        ));
        self.ops.extend(pdf_string(text));
        self.op(" Tj ET");
    }

    /// Writes a [`TextPrim`], aligned inside its rectangle using the metrics of the standard fonts.
    pub(super) fn label(&mut self, text_prim: &TextPrim) {
        let pieces: Vec<_> = text_prim
            .pieces()
            .into_iter()
            .map(|p| (p, Font::pick(p.mono, p.bold, p.italic)))
            .collect();
        let w: f32 = pieces
            .iter()
            .map(|(p, f)| f.text_width(p.text, text_prim.size))
            .sum();
        let x = match text_prim.align {
            Align::Left => text_prim.rect.x,
            Align::Center => text_prim.rect.x + (text_prim.rect.w - w) / 2.0,
            Align::Right => text_prim.rect.right() - w,
        };
        let baseline = text_prim.rect.y + text_prim.rect.h / 2.0 + text_prim.size * 0.35;
        let mut x = x;
        for (piece, font) in pieces {
            let w = font.text_width(piece.text, text_prim.size);
            let band = |top: f32, h: f32| Rect::new(x, baseline + top * text_prim.size, w, h);
            if let Some(color) = piece.highlight {
                self.fill(color);
                self.rect(&band(-0.8, text_prim.size * 1.05), 0.0);
                self.op("f");
            }
            self.text(font, text_prim.size, piece.color, x, baseline, piece.text);
            let thin = (text_prim.size / 14.0).max(0.6);
            let lines = [(piece.underline, 0.12), (piece.strike, -0.3)];
            for (_, top) in lines.into_iter().filter(|(on, _)| *on) {
                self.fill(piece.color);
                self.rect(&band(top, thin), 0.0);
                self.op("f");
            }
            x += w;
        }
    }
}

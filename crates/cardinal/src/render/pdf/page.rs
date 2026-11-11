//! Builder for one page's content stream.
//!
//! [`Page`] appends PDF operators to a byte buffer. The page is drawn in a y-down coordinate system (the
//! caller flips the axis once), so diagram coordinates can be written as they are.

use super::*;

use cardinal_core::{Point, Rect};
use gpui::Rgba;

use crate::render::scene::{Align, Stroke, TextPrim};

pub(super) fn rgb(c: Rgba) -> (f32, f32, f32) {
    let m = |x: f32| x * c.a + (1.0 - c.a);
    (m(c.r), m(c.g), m(c.b))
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
    /// Draws `source` in `r`: a service icon in the largest square centered in it, an image stretched over it.
    pub(super) fn image(&mut self, r: &Rect, source: images::Source) {
        let square = matches!(source, images::Source::Icon(_));
        let n = match self.images.iter().position(|i| *i == source) {
            Some(n) => n,
            None => {
                self.images.push(source);
                self.images.len() - 1
            }
        };
        let s = r.w.min(r.h);
        let (w, h) = [(r.w, r.h), (s, s)][square as usize];
        let (x, y) = (r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0);
        // The page is drawn y-down, so the picture is flipped back upright.
        self.op(format!("q {w} 0 0 {} {x} {} cm /Im{n} Do Q", -h, y + h));
    }

    pub(super) fn op(&mut self, s: impl AsRef<str>) {
        self.ops.extend_from_slice(s.as_ref().as_bytes());
        self.ops.push(b'\n');
    }

    pub(super) fn fill(&mut self, c: Rgba) {
        let (r, g, b) = rgb(c);
        self.op(format!("{r:.3} {g:.3} {b:.3} rg"));
    }

    pub(super) fn stroke(&mut self, s: &Stroke) {
        let (r, g, b) = rgb(s.color);
        self.op(format!("{r:.3} {g:.3} {b:.3} RG {:.2} w", s.width.max(0.5)));
        self.op(match s.dash {
            Some([on, off]) => format!("[{on} {off}] 0 d"),
            None => "[] 0 d".into(),
        });
    }

    /// Fills and/or strokes the current path, closing it for the stroke when `closed`.
    pub(super) fn paint(&mut self, fill: &Option<Rgba>, stroke: &Option<Stroke>, closed: bool) {
        let fill = fill.filter(|c| c.a > 0.0 && closed);
        if let Some(c) = fill {
            self.fill(c);
        }
        if let Some(s) = stroke {
            self.stroke(s);
        }
        self.op(paint_op(fill.is_some(), stroke.as_ref().map(|_| closed)));
    }

    /// Starts a rectangle path with rounded corners of `radius`.
    pub(super) fn rect(&mut self, r: &Rect, radius: f32) {
        let k = radius.min(r.w / 2.0).min(r.h / 2.0);
        if k <= 0.5 {
            self.op(format!("{} {} {} {} re", r.x, r.y, r.w, r.h));
            return;
        }
        let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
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
    pub(super) fn ellipse(&mut self, r: &Rect) {
        let c = r.center();
        let (rx, ry) = (r.w / 2.0, r.h / 2.0);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        self.op(format!("{} {} m", c.x + rx, c.y));
        self.op(format!(
            "{} {} {} {} {} {} c",
            c.x + rx,
            c.y + ky,
            c.x + kx,
            c.y + ry,
            c.x,
            c.y + ry
        ));
        self.op(format!(
            "{} {} {} {} {} {} c",
            c.x - kx,
            c.y + ry,
            c.x - rx,
            c.y + ky,
            c.x - rx,
            c.y
        ));
        self.op(format!(
            "{} {} {} {} {} {} c",
            c.x - rx,
            c.y - ky,
            c.x - kx,
            c.y - ry,
            c.x,
            c.y - ry
        ));
        self.op(format!(
            "{} {} {} {} {} {} c h",
            c.x + kx,
            c.y - ry,
            c.x + rx,
            c.y - ky,
            c.x + rx,
            c.y
        ));
    }

    /// Starts a polyline or polygon path.
    pub(super) fn path(&mut self, pts: &[Point], closed: bool) {
        for (i, p) in pts.iter().enumerate() {
            self.op(format!(
                "{} {} {}",
                p.x,
                p.y,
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
        s: &str,
    ) {
        self.fill(color);
        self.op(format!(
            "BT /{} {size:.2} Tf 1 0 0 -1 {x:.2} {baseline:.2} Tm",
            font.tag()
        ));
        self.ops.extend(pdf_string(s));
        self.op(" Tj ET");
    }

    /// Writes a [`TextPrim`], aligned inside its rectangle using the metrics of the standard fonts.
    pub(super) fn label(&mut self, t: &TextPrim) {
        let pieces: Vec<_> = t
            .pieces()
            .into_iter()
            .map(|p| (p, Font::pick(t.mono, p.bold, p.italic)))
            .collect();
        let w: f32 = pieces
            .iter()
            .map(|(p, f)| f.text_width(p.text, t.size))
            .sum();
        let x = match t.align {
            Align::Left => t.rect.x,
            Align::Center => t.rect.x + (t.rect.w - w) / 2.0,
            Align::Right => t.rect.right() - w,
        };
        let baseline = t.rect.y + t.rect.h / 2.0 + t.size * 0.35;
        let mut x = x;
        for (p, font) in pieces {
            let w = font.text_width(p.text, t.size);
            let band = |top: f32, h: f32| Rect::new(x, baseline + top * t.size, w, h);
            if let Some(h) = p.highlight {
                self.fill(h);
                self.rect(&band(-0.8, t.size * 1.05), 0.0);
                self.op("f");
            }
            self.text(font, t.size, p.color, x, baseline, p.text);
            let thin = (t.size / 14.0).max(0.6);
            let lines = [(p.underline, 0.12), (p.strike, -0.3)];
            for (_, top) in lines.into_iter().filter(|(on, _)| *on) {
                self.fill(p.color);
                self.rect(&band(top, thin), 0.0);
                self.op("f");
            }
            x += w;
        }
    }
}

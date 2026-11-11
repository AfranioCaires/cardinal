//! SVG and PNG export.
//!
//! [`svg`] serializes the scene built with the light theme, so exports look the same whatever theme is active in the app,
//! on a white background with a 24 unit margin. [`png`] rasterizes that SVG with `resvg` using the system fonts, which means fonts
//! missing on the machine fall back and glyph metrics can differ slightly from the canvas.

use cardinal_i18n::tr;
use std::collections::HashSet;
use std::fmt::Write as _;

use cardinal_core::Diagram;
use gpui::Rgba;

use crate::render::scene::{self, Align, Paint, Prim, Stroke};
use crate::theme::{Tokens, MONO_FONT, UI_FONT};

fn col(c: Rgba) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8
    )
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn fill_attr(f: &Option<Rgba>) -> String {
    match f {
        Some(c) if c.a > 0.0 => format!(
            " fill=\"{}\"{}",
            col(*c),
            if c.a < 1.0 {
                format!(" fill-opacity=\"{:.3}\"", c.a)
            } else {
                String::new()
            }
        ),
        _ => " fill=\"none\"".into(),
    }
}

fn stroke_attr(s: &Option<Stroke>) -> String {
    match s {
        Some(s) => format!(
            " stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}",
            col(s.color),
            s.width,
            if s.dashed {
                " stroke-dasharray=\"5 3\""
            } else {
                ""
            }
        ),
        None => String::new(),
    }
}

/// Renders the diagram as a standalone SVG document sized to its bounds.
///
/// Text is emitted as `<text>` with a `Arial, sans-serif` fallback after the chosen family, vertically centered by an approximate baseline offset of 0.35 em.
pub fn svg(d: &Diagram) -> String {
    let t = Tokens::light();
    let none = HashSet::new();
    let prims = scene::build(
        d,
        &Paint {
            t: &t,
            highlight: &none,
            dim_others: false,
            keep_ink: false,
        },
    );
    let b = scene::bounds(d).inflate(24.0);
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{x} {y} {w} {h}\">\n<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n",
        x = b.x.floor(),
        y = b.y.floor(),
        w = b.w.ceil(),
        h = b.h.ceil()
    );
    for p in &prims {
        match p {
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => {
                let _ = writeln!(
                    s,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"{}{}/>",
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    radius,
                    fill_attr(fill),
                    stroke_attr(stroke)
                );
            }
            Prim::Ellipse { r, fill, stroke } => {
                let c = r.center();
                let _ = writeln!(
                    s,
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{}{}/>",
                    c.x,
                    c.y,
                    r.w / 2.0,
                    r.h / 2.0,
                    fill_attr(fill),
                    stroke_attr(stroke)
                );
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                let d: Vec<String> = pts.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
                let tag = if *closed { "polygon" } else { "polyline" };
                let _ = writeln!(
                    s,
                    "<{tag} points=\"{}\"{}{}/>",
                    d.join(" "),
                    if *closed {
                        fill_attr(fill)
                    } else {
                        " fill=\"none\"".into()
                    },
                    stroke_attr(stroke)
                );
            }
            Prim::Text(tp) => {
                let (x, anchor) = match tp.align {
                    Align::Left => (tp.rect.x, "start"),
                    Align::Center => (tp.rect.x + tp.rect.w / 2.0, "middle"),
                    Align::Right => (tp.rect.right(), "end"),
                };
                let y = tp.rect.y + tp.rect.h / 2.0 + tp.size * 0.35;
                let fam = tp.family.clone().unwrap_or_else(|| {
                    if tp.mono {
                        MONO_FONT.into()
                    } else {
                        UI_FONT.into()
                    }
                });
                let weight =
                    |bold: bool| [" font-weight=\"400\"", " font-weight=\"600\""][bold as usize];
                let slant = |italic: bool| {
                    [" font-style=\"normal\"", " font-style=\"italic\""][italic as usize]
                };
                let own = |on: bool, base: bool, attr: &dyn Fn(bool) -> &'static str| {
                    (on != base).then(|| attr(on)).unwrap_or_default()
                };
                let body: String = tp
                    .pieces()
                    .into_iter()
                    .map(|(piece, bold, italic, color)| {
                        format!(
                            "<tspan{}{} fill=\"{}\">{}</tspan>",
                            own(bold, tp.bold, &weight),
                            own(italic, tp.italic, &slant),
                            col(color),
                            esc(piece)
                        )
                    })
                    .collect();
                let _ = writeln!(
                    s,
                    "<text x=\"{x}\" y=\"{y}\" font-family=\"{}, Arial, sans-serif\" font-size=\"{}\" text-anchor=\"{anchor}\"{}{} fill=\"{}\" xml:space=\"preserve\">{body}</text>",
                    esc(&fam),
                    tp.size,
                    own(tp.bold, false, &weight),
                    own(tp.italic, false, &slant),
                    col(tp.color),
                );
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

/// Renders the diagram to PNG bytes at `scale` times its size in diagram units (1.0 is one pixel per unit).
///
/// Fails when the SVG cannot be parsed or the image would be too large to allocate.
pub fn png(d: &Diagram, scale: f32) -> anyhow::Result<Vec<u8>> {
    let text = svg(d);
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&text, &opt)?;
    let size = tree.size();
    let (w, h) = (
        (size.width() * scale).ceil() as u32,
        (size.height() * scale).ceil() as u32,
    );
    let mut pix = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))
        .ok_or_else(|| anyhow::anyhow!("{}", tr!("render.image_too_big")))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    Ok(pix.encode_png()?)
}

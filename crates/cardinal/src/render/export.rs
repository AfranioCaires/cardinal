//! SVG and PNG export.
//!
//! [`svg_with`] serializes the scene built with the light theme, so exports look the same whatever theme is active in the app,
//! on a white background with a 24 unit margin. [`ImageOptions`] narrows an export to some elements, drops the background
//! or embeds the diagram itself (see [`super::embed`]) so the picture opens again as an editable diagram. [`png_with`] rasterizes that SVG with `resvg` using the system fonts, which means fonts
//! missing on the machine fall back and glyph metrics can differ slightly from the canvas.

use cardinal_i18n::tr;
use std::collections::HashSet;
use std::fmt::Write as _;

use cardinal_core::{layout, Diagram, ElementId};
use gpui::Rgba;

use crate::render::embed::{self, Payload};
use crate::render::scene::{self, Align, Paint, Prim, Stroke};
use crate::theme::{Tokens, MONO_FONT, UI_FONT};

pub(crate) fn col(c: Rgba) -> String {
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
            match s.dash {
                Some([on, off]) if on < 2.0 =>
                    format!(" stroke-dasharray=\"{on} {off}\" stroke-linecap=\"round\""),
                Some([on, off]) => format!(" stroke-dasharray=\"{on} {off}\""),
                None => String::new(),
            }
        ),
        None => String::new(),
    }
}

/// What an image export covers and how it looks.
#[derive(Clone, Debug, Default)]
pub struct ImageOptions {
    /// Elements to draw, with everything attached to them; empty draws the whole diagram.
    pub only: Vec<ElementId>,
    /// Leaves the background out instead of painting it white.
    pub transparent: bool,
    /// Stores the drawn elements inside the file so Cardinal and draw.io open it as an editable diagram.
    pub embed: bool,
}

/// The part of `d` an export of `only` draws: those elements and everything attached to them, or all of `d` when `only` is empty.
pub fn part(d: &Diagram, only: &[ElementId]) -> Diagram {
    let mut part = d.clone();
    if only.is_empty() {
        return part;
    }
    let keep = layout::closure(d, only);
    part.elements.retain(|e| keep.contains(&e.id));
    part
}

/// Renders the part of `d` that `o` selects as a standalone SVG document sized to its bounds.
///
/// Text is emitted as `<text>` with a `Arial, sans-serif` fallback after the chosen family, vertically centered by an approximate baseline offset of 0.35 em.
pub fn svg_with(d: &Diagram, o: &ImageOptions) -> String {
    let d = &part(d, &o.only);
    let (content, metadata) = if o.embed {
        embed::svg_parts(&Payload::of(d))
    } else {
        (String::new(), String::new())
    };
    svg_doc(d, o.transparent, &content, &metadata)
}

/// The SVG of all of `d`, with `content` added to the root's attributes and `metadata` as its first child.
fn svg_doc(d: &Diagram, transparent: bool, content: &str, metadata: &str) -> String {
    svg_in(
        d,
        &Tokens::light(),
        [None, Some("#ffffff")][!transparent as usize],
        content,
        metadata,
    )
}

/// Like [`svg_doc`], drawn in the colors of `t` over the page color `paper`, or see-through without one.
pub(crate) fn svg_in(
    d: &Diagram,
    t: &Tokens,
    paper: Option<&str>,
    content: &str,
    metadata: &str,
) -> String {
    let none = HashSet::new();
    let prims = scene::build(
        d,
        &Paint {
            t,
            highlight: &none,
            dim_others: false,
            keep_ink: false,
        },
    );
    let b = scene::bounds(d).inflate(24.0);
    let (x, y, w, h) = (b.x.floor(), b.y.floor(), b.w.ceil(), b.h.ceil());
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{x} {y} {w} {h}\"{content}>\n{metadata}"
    );
    if prims
        .iter()
        .any(|p| matches!(p, Prim::Text(t) if t.family.as_deref() == Some(scene::HAND_FONT)))
    {
        use base64::Engine as _;
        let font = base64::engine::general_purpose::STANDARD.encode(super::HAND_FONT_DATA);
        let _ = writeln!(
            s,
            "<defs><style>@font-face{{font-family:\"{}\";src:url(data:font/ttf;base64,{font}) format(\"truetype\");}}</style></defs>",
            scene::HAND_FONT
        );
    }
    if let Some(paper) = paper {
        let _ = writeln!(
            s,
            "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"{paper}\"/>"
        );
    }
    let mut clips = 0;
    for p in &prims {
        match p {
            Prim::Clip(Some(r)) => {
                clips += 1;
                let _ = writeln!(
                    s,
                    "<clipPath id=\"clip{clips}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath><g clip-path=\"url(#clip{clips})\">",
                    r.x, r.y, r.w, r.h
                );
            }
            Prim::Clip(None) => {
                let _ = writeln!(s, "</g>");
            }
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
            Prim::Image { r, icon } => {
                let Some(found) = crate::render::services::find(icon) else {
                    continue;
                };
                let data = base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    found.source().as_bytes(),
                );
                let _ = writeln!(
                    s,
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:image/svg+xml;base64,{data}\"/>",
                    r.x, r.y, r.w, r.h
                );
            }
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
            } => {
                let round = *radius > 0.5;
                if round {
                    clips += 1;
                    let _ = writeln!(
                        s,
                        "<clipPath id=\"clip{clips}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{radius}\"/></clipPath><g clip-path=\"url(#clip{clips})\">",
                        frame.x, frame.y, frame.w, frame.h
                    );
                }
                let _ = writeln!(
                    s,
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\"/>",
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    pic.url().replace('"', "%22")
                );
                if round {
                    let _ = writeln!(s, "</g>");
                }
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
                    // SVG text has no background, so highlights are left out.
                    .map(|p| {
                        let deco: Vec<&str> =
                            [(p.underline, "underline"), (p.strike, "line-through")]
                                .into_iter()
                                .filter_map(|(on, name)| on.then_some(name))
                                .collect();
                        let lines = (!deco.is_empty())
                            .then(|| format!(" text-decoration=\"{}\"", deco.join(" ")))
                            .unwrap_or_default();
                        format!(
                            "<tspan{}{}{lines} fill=\"{}\">{}</tspan>",
                            own(p.bold, tp.bold, &weight),
                            own(p.italic, tp.italic, &slant),
                            col(p.color),
                            esc(p.text)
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

/// The machine's fonts, scanned once per run.
// Scanning opens every font file on the machine, and the export preview renders again on every option change.
fn system_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            db.load_font_data(super::HAND_FONT_DATA.to_vec());
            db.load_font_data(super::SANS_FONT_DATA.to_vec());
            db.load_font_data(super::CODE_FONT_DATA.to_vec());
            std::sync::Arc::new(db)
        })
        .clone()
}

/// Renders the part of `d` that `o` selects to PNG bytes at `scale` times its size in diagram units (1.0 is one pixel per unit).
///
/// Fails when the SVG cannot be parsed or the image would be too large to allocate.
pub fn png_with(d: &Diagram, o: &ImageOptions, scale: f32) -> anyhow::Result<Vec<u8>> {
    let bytes = pixmap_with(d, o, scale)?.encode_png()?;
    if !o.embed {
        return Ok(bytes);
    }
    Ok(embed::png_embed(&bytes, &Payload::of(&part(d, &o.only))))
}

/// Rasterizes the part of `d` that `o` selects at `scale`, ignoring `o.embed`; see [`png_with`].
pub fn pixmap_with(
    d: &Diagram,
    o: &ImageOptions,
    scale: f32,
) -> anyhow::Result<resvg::tiny_skia::Pixmap> {
    let d = &part(d, &o.only);
    let text = svg_doc(d, o.transparent, "", "");
    let opt = resvg::usvg::Options {
        fontdb: system_fonts(),
        ..Default::default()
    };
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
    Ok(pix)
}

/// Pixel size of a PNG export of `d` under `o` at `scale`, without rendering it.
pub fn png_size(d: &Diagram, o: &ImageOptions, scale: f32) -> (u32, u32) {
    let b = scene::bounds(&part(d, &o.only)).inflate(24.0);
    (
        (b.w.ceil() * scale).ceil() as u32,
        (b.h.ceil() * scale).ceil() as u32,
    )
}

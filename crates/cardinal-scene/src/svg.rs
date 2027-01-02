//! A diagram as an SVG document: what the exports, the printed papers and the web draw from the same scene.

use std::fmt::Write as _;

use cardinal_core::codec::escape_xml;
use cardinal_core::{Diagram, Rect};

use crate::scene::{self, Align, Paint, Prim, Stroke};
use crate::{Palette, Rgba};

/// The family diagram text is set in when it names none.
pub const UI_FONT: &str = "Inter";
/// The family of monospaced diagram text.
pub const MONO_FONT: &str = "Ancolia Mono";
/// The hand-drawn font of sketched shapes, embedded in an SVG that uses it.
pub const HAND_FONT_DATA: &[u8] =
    include_bytes!("../../cardinal/assets/fonts/Excalifont-Regular.ttf");

pub fn col(color: Rgba) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (color.r * 255.0).round() as u8,
        (color.g * 255.0).round() as u8,
        (color.b * 255.0).round() as u8
    )
}

fn fill_attr(fill: &Option<Rgba>) -> String {
    match fill {
        Some(color) if color.a > 0.0 => format!(
            " fill=\"{}\"{}",
            col(*color),
            if color.a < 1.0 {
                format!(" fill-opacity=\"{:.3}\"", color.a)
            } else {
                String::new()
            }
        ),
        _ => " fill=\"none\"".into(),
    }
}

fn stroke_attr(stroke: &Option<Stroke>) -> String {
    match stroke {
        Some(stroke) => format!(
            " stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}",
            col(stroke.color),
            stroke.width,
            match stroke.dash {
                Some([on, off]) if on < 2.0 =>
                    format!(" stroke-dasharray=\"{on} {off}\" stroke-linecap=\"round\""),
                Some([on, off]) => format!(" stroke-dasharray=\"{on} {off}\""),
                None => String::new(),
            }
        ),
        None => String::new(),
    }
}

/// `diagram` as a standalone SVG document drawn in `palette` over the page color `paper` (see-through without one),
/// showing `frame` in diagram units, or the diagram's bounds with a margin when `frame` is `None`. `content` is added
/// to the root's attributes and `metadata` is its first child.
pub fn svg(
    diagram: &Diagram,
    palette: Palette,
    paper: Option<&str>,
    content: &str,
    metadata: &str,
    frame: Option<Rect>,
) -> String {
    svg_painted(
        diagram,
        &Paint::plain(palette),
        paper,
        content,
        metadata,
        frame,
    )
}

/// Like [`svg`], drawn with `paint`, as the slide editor fades the parts of a reveal's later steps.
pub fn svg_painted(
    diagram: &Diagram,
    paint: &Paint,
    paper: Option<&str>,
    content: &str,
    metadata: &str,
    frame: Option<Rect>,
) -> String {
    let prims = scene::build(diagram, paint);
    let bounds = frame.unwrap_or_else(|| scene::bounds_of(diagram, &prims).inflate(24.0));
    let (x, y, w, h) = (
        bounds.x.floor(),
        bounds.y.floor(),
        bounds.w.ceil(),
        bounds.h.ceil(),
    );
    // Writing to a String cannot fail.
    let mut svg = String::new();
    write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{x} {y} {w} {h}\"{content}>\n{metadata}"
    ).ok();
    if prims
        .iter()
        .any(|p| matches!(p, Prim::Text(t) if t.family.as_deref() == Some(scene::HAND_FONT)))
    {
        use base64::Engine as _;
        let font = base64::engine::general_purpose::STANDARD.encode(HAND_FONT_DATA);
        writeln!(
            svg,
            "<defs><style>@font-face{{font-family:\"{}\";src:url(data:font/ttf;base64,{font}) format(\"truetype\");}}</style></defs>",
            scene::HAND_FONT
        ).ok();
    }
    if let Some(paper) = paper {
        writeln!(
            svg,
            "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"{paper}\"/>"
        )
        .ok();
    }
    let mut clips = 0;
    for prim in &prims {
        match prim {
            Prim::Clip(Some(clip)) => {
                clips += 1;
                writeln!(
                    svg,
                    "<clipPath id=\"clip{clips}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath><g clip-path=\"url(#clip{clips})\">",
                    clip.x, clip.y, clip.w, clip.h
                ).ok();
            }
            Prim::Clip(None) => {
                writeln!(svg, "</g>").ok();
            }
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => {
                writeln!(
                    svg,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"{}{}/>",
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    radius,
                    fill_attr(fill),
                    stroke_attr(stroke)
                )
                .ok();
            }
            Prim::Ellipse { r, fill, stroke } => {
                let point = r.center();
                writeln!(
                    svg,
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{}{}/>",
                    point.x,
                    point.y,
                    r.w / 2.0,
                    r.h / 2.0,
                    fill_attr(fill),
                    stroke_attr(stroke)
                )
                .ok();
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                let points: Vec<String> = pts.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
                let tag = if *closed { "polygon" } else { "polyline" };
                writeln!(
                    svg,
                    "<{tag} points=\"{}\"{}{}/>",
                    points.join(" "),
                    if *closed {
                        fill_attr(fill)
                    } else {
                        " fill=\"none\"".into()
                    },
                    stroke_attr(stroke)
                )
                .ok();
            }
            Prim::Image { r, icon } => {
                let data = base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    icon.source().as_bytes(),
                );
                writeln!(
                    svg,
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:image/svg+xml;base64,{data}\"/>",
                    r.x, r.y, r.w, r.h
                ).ok();
            }
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
                ..
            } => {
                let round = *radius > 0.5;
                if round {
                    clips += 1;
                    writeln!(
                        svg,
                        "<clipPath id=\"clip{clips}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{radius}\"/></clipPath><g clip-path=\"url(#clip{clips})\">",
                        frame.x, frame.y, frame.w, frame.h
                    ).ok();
                }
                writeln!(
                    svg,
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\"/>",
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    pic.url().replace('"', "%22")
                ).ok();
                if round {
                    writeln!(svg, "</g>").ok();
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
                    if on == base {
                        ""
                    } else {
                        attr(on)
                    }
                };
                let body: String = tp
                    .pieces()
                    .into_iter()
                    // SVG text has no background, so highlights are left out.
                    .map(|piece| {
                        let deco: Vec<&str> = [
                            (piece.underline, "underline"),
                            (piece.strike, "line-through"),
                        ]
                        .into_iter()
                        .filter_map(|(on, name)| on.then_some(name))
                        .collect();
                        let lines = if deco.is_empty() {
                            String::new()
                        } else {
                            format!(" text-decoration=\"{}\"", deco.join(" "))
                        };
                        let face = if piece.mono != tp.mono && tp.family.is_none() {
                            let (name, fallback) = if piece.mono {
                                (MONO_FONT, "monospace")
                            } else {
                                (UI_FONT, "Arial, sans-serif")
                            };
                            format!(" font-family=\"{}, {fallback}\"", escape_xml(name))
                        } else {
                            String::new()
                        };
                        format!(
                            "<tspan{}{}{face}{lines} fill=\"{}\">{}</tspan>",
                            own(piece.bold, tp.bold, &weight),
                            own(piece.italic, tp.italic, &slant),
                            col(piece.color),
                            escape_xml(piece.text)
                        )
                    })
                    .collect();
                writeln!(
                    svg,
                    "<text x=\"{x}\" y=\"{y}\" font-family=\"{}, Arial, sans-serif\" font-size=\"{}\" text-anchor=\"{anchor}\"{}{} fill=\"{}\" xml:space=\"preserve\">{body}</text>",
                    escape_xml(&fam),
                    tp.size,
                    own(tp.bold, false, &weight),
                    own(tp.italic, false, &slant),
                    col(tp.color),
                ).ok();
            }
        }
    }
    svg.push_str("</svg>\n");
    svg
}

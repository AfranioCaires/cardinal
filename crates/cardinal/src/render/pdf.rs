//! Hand-written one-page PDF export.
//!
//! [`pdf`] places the scene on a single A4 page, portrait or landscape by the diagram's aspect ratio, under a
//! header with title, author and date. Writing the file directly avoids a PDF dependency: the output
//! uses only standard PDF fonts (Helvetica and Courier), so nothing is embedded and text
//! width comes from the built-in Adobe metrics in `fonts`. `page` holds the content-stream operators for
//! shapes and text. Characters outside WinAnsi are replaced by `?`.

use cardinal_i18n::tr;
use std::fmt::Write as _;

use cardinal_core::Diagram;

use crate::render::scene::{self, Paint, Prim};
use cardinal_scene::Palette;

mod fonts;
mod page;

use fonts::*;
use page::*;

/// Service icons and images embedded as pictures.
mod images;
#[cfg(test)]
mod tests;

const A4: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 36.0;
const HEADER: f32 = 44.0;
const PX: f32 = 0.75;
// 4/3 * (sqrt(2) - 1): cubic Bézier approximation of a quarter ellipse.
const KAPPA: f32 = 0.552_284_8;

/// Today's local date as `dd/mm/yyyy`, printed in the page header.
fn today() -> String {
    chrono::Local::now().format("%d/%m/%Y").to_string()
}

/// Renders the diagram as a complete PDF file.
///
/// The drawing is scaled to fit the printable area but never above 0.75 points per diagram unit (96 to 72 dpi), so small
/// diagrams are not blown up. Uses the light theme regardless of the app's theme.
pub fn pdf(diagram: &Diagram) -> Vec<u8> {
    let palette = Palette::light();
    let prims = scene::build(diagram, &Paint::plain(palette));
    let bounds = scene::bounds_of(diagram, &prims).inflate(8.0);
    let landscape = bounds.w > bounds.h;
    let (pw, ph) = if landscape { (A4.1, A4.0) } else { A4 };
    let (aw, ah) = (pw - 2.0 * MARGIN, ph - 2.0 * MARGIN - HEADER);
    let scale = (aw / bounds.w.max(1.0)).min(ah / bounds.h.max(1.0)).min(PX);
    let ox = MARGIN + (aw - bounds.w * scale) / 2.0;
    let oy = MARGIN + HEADER;

    let mut page = Page {
        ops: Vec::new(),
        images: Vec::new(),
    };
    page.op(format!("1 0 0 -1 0 {ph} cm"));
    page.op("1 J 1 j");

    let ink = palette.ink;
    let muted = palette.ink_muted;
    let title = if diagram.name.trim().is_empty() {
        tr!("render.pdf.diagram")
    } else {
        diagram.name.trim()
    };
    page.text(Font::Bold, 14.0, ink, MARGIN, MARGIN + 14.0, title);
    let date = today();
    let dw = Font::Regular.text_width(&date, 9.0);
    page.text(
        Font::Regular,
        9.0,
        muted,
        pw - MARGIN - dw,
        MARGIN + 13.0,
        &date,
    );
    if !diagram.author.trim().is_empty() {
        let who = tr!("render.pdf.author", name = diagram.author.trim());
        page.text(Font::Regular, 9.5, muted, MARGIN, MARGIN + 28.0, &who);
    }
    page.op(format!(
        "{:.3} {:.3} {:.3} RG 0.5 w [] 0 d {MARGIN} {y} m {} {y} l S",
        rgb(palette.hairline_strong).0,
        rgb(palette.hairline_strong).1,
        rgb(palette.hairline_strong).2,
        pw - MARGIN,
        y = MARGIN + HEADER - 8.0
    ));

    page.op("q");
    page.op(format!(
        "{scale} 0 0 {scale} {} {} cm",
        ox - bounds.x * scale,
        oy - bounds.y * scale
    ));
    for prim in &prims {
        match prim {
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => {
                page.rect(r, *radius);
                page.paint(fill, stroke, true);
            }
            Prim::Ellipse { r, fill, stroke } => {
                page.ellipse(r);
                page.paint(fill, stroke, true);
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                page.path(pts, *closed);
                page.paint(fill, stroke, *closed);
            }
            Prim::Text(tp) => page.label(tp),
            Prim::Clip(Some(clip)) => {
                page.op("q");
                page.rect(clip, 0.0);
                page.op("W n");
            }
            Prim::Clip(None) => page.op("Q"),
            Prim::Image { r, icon } => page.image(r, images::Source::Icon(icon.clone())),
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
                ..
            } => {
                let round = *radius > 0.5;
                if round {
                    page.op("q");
                    page.rect(frame, *radius);
                    page.op("W n");
                }
                page.image(r, images::Source::Picture(pic.clone()));
                if round {
                    page.op("Q");
                }
            }
        }
    }
    page.op("Q");
    assemble(pw, ph, &page.ops, title, &page.images)
}

fn assemble(pw: f32, ph: f32, content: &[u8], title: &str, images: &[images::Source]) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objs.push(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    let fonts: String = Font::ALL
        .iter()
        .enumerate()
        .map(|(i, f)| format!("/{} {} 0 R ", f.1, 5 + i))
        .collect();
    let (pictures, picture_objs) = images::xobjects(images, 4 + Font::ALL.len());
    objs.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] \
             /Resources << /Font << {fonts}>> /XObject << {pictures}>> >> /Contents 4 0 R >>"
        )
        .into_bytes(),
    );
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"\nendstream");
    objs.push(stream);
    for font in Font::ALL {
        objs.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                font.2
            )
            .into_bytes(),
        );
    }
    objs.extend(picture_objs);
    let mut info = b"<< /Producer (Cardinal) /Title ".to_vec();
    info.extend(pdf_string(title));
    info.extend_from_slice(b" >>");
    objs.push(info);
    let info_id = objs.len();

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    // Writing to a String cannot fail.
    let mut tail = String::new();
    write!(tail, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).ok();
    for offset in offsets {
        writeln!(tail, "{offset:010} 00000 n ").ok();
    }
    write!(
        tail,
        "trailer\n<< /Size {} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    )
    .ok();
    out.extend(tail.into_bytes());
    out
}

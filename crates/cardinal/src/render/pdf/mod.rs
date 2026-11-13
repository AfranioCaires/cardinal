//! Hand-written one-page PDF export.
//!
//! [`pdf`] places the scene on a single A4 page, portrait or landscape by the diagram's aspect ratio, under a
//! header with title, author and date. Writing the file directly avoids a PDF dependency: the output
//! uses only standard PDF fonts (Helvetica and Courier), so nothing is embedded and text
//! width comes from the built-in Adobe metrics in `fonts`. `page` holds the content-stream operators for
//! shapes and text. Characters outside WinAnsi are replaced by `?`.

use cardinal_i18n::tr;
use std::collections::HashSet;
use std::fmt::Write as _;

use cardinal_core::Diagram;

use crate::render::scene::{self, Paint, Prim};
use crate::theme::Tokens;

mod fonts;
mod page;

use fonts::*;
use page::*;

/// Service icons embedded as pictures.
mod images;
#[cfg(test)]
mod tests;

const A4: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 36.0;
const HEADER: f32 = 44.0;
const PX: f32 = 0.75;
// 4/3 * (sqrt(2) - 1): cubic Bézier approximation of a quarter ellipse.
const KAPPA: f32 = 0.552_284_8;

#[cfg(target_os = "windows")]
fn today() -> String {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
    }
    let mut t = SystemTime::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}/{:02}/{}", t.day, t.month, t.year)
}

#[cfg(not(target_os = "windows"))]
fn today() -> String {
    let secs = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    // Civil date from days since 1970 (Howard Hinnant, https://howardhinnant.github.io/date_algorithms.html#civil_from_days).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{day:02}/{month:02}/{year}")
}

/// Renders the diagram as a complete PDF file.
///
/// The drawing is scaled to fit the printable area but never above 0.75 points per diagram unit (96 to 72 dpi), so small
/// diagrams are not blown up. Uses the light theme regardless of the app's theme.
pub fn pdf(d: &Diagram) -> Vec<u8> {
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
    let b = scene::bounds(d).inflate(8.0);
    let landscape = b.w > b.h;
    let (pw, ph) = if landscape { (A4.1, A4.0) } else { A4 };
    let (aw, ah) = (pw - 2.0 * MARGIN, ph - 2.0 * MARGIN - HEADER);
    let s = (aw / b.w.max(1.0)).min(ah / b.h.max(1.0)).min(PX);
    let ox = MARGIN + (aw - b.w * s) / 2.0;
    let oy = MARGIN + HEADER;

    let mut page = Page {
        ops: Vec::new(),
        images: Vec::new(),
    };
    page.op(format!("1 0 0 -1 0 {ph} cm"));
    page.op("1 J 1 j");

    let ink = t.ink;
    let muted = t.ink_muted;
    let title = if d.name.trim().is_empty() {
        tr!("render.pdf.diagram")
    } else {
        d.name.trim()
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
    if !d.author.trim().is_empty() {
        let who = tr!("render.pdf.author", name = d.author.trim());
        page.text(Font::Regular, 9.5, muted, MARGIN, MARGIN + 28.0, &who);
    }
    page.op(format!(
        "{:.3} {:.3} {:.3} RG 0.5 w [] 0 d {MARGIN} {y} m {} {y} l S",
        rgb(t.hairline_strong).0,
        rgb(t.hairline_strong).1,
        rgb(t.hairline_strong).2,
        pw - MARGIN,
        y = MARGIN + HEADER - 8.0
    ));

    page.op("q");
    page.op(format!("{s} 0 0 {s} {} {} cm", ox - b.x * s, oy - b.y * s));
    for p in &prims {
        match p {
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
            Prim::Clip(Some(r)) => {
                page.op("q");
                page.rect(r, 0.0);
                page.op("W n");
            }
            Prim::Clip(None) => page.op("Q"),
            Prim::Image { r, icon } => page.image(r, images::Source::Icon(icon)),
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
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
    for f in Font::ALL {
        objs.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                f.2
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
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = String::new();
    let _ = write!(tail, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in offsets {
        let _ = write!(tail, "{o:010} 00000 n \n");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Size {} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    );
    out.extend(tail.into_bytes());
    out
}

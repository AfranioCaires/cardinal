//! SVG and PNG export.
//!
//! [`svg_with`] serializes the scene built with the light theme, so exports look the same whatever theme is active in the app,
//! on a white background with a 24 unit margin. [`ImageOptions`] narrows an export to some elements, drops the background
//! or embeds the diagram itself (see [`super::embed`]) so the picture opens again as an editable diagram. [`png_with`] rasterizes that SVG with `resvg` using the system fonts, which means fonts
//! missing on the machine fall back and glyph metrics can differ slightly from the canvas.

use cardinal_i18n::tr;
use std::fmt::Write as _;

use cardinal_core::codec::escape_xml;
use cardinal_core::{describe, layout, Diagram, ElementId, Rect};
use cardinal_scene::Rgba;

use crate::render::embed::{self, Payload};
use crate::render::scene::{self, Align, Paint, Prim, Stroke};
use crate::theme::{Tokens, MONO_FONT, UI_FONT};

pub(crate) fn col(color: Rgba) -> String {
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

/// The part of `diagram` an export of `only` draws: those elements and everything attached to them, or all of `diagram` when `only` is empty.
pub fn part(diagram: &Diagram, only: &[ElementId]) -> Diagram {
    let mut part = diagram.clone();
    if only.is_empty() {
        return part;
    }
    let keep = layout::closure(diagram, only);
    part.elements.retain(|e| keep.contains(&e.id));
    part
}

/// Renders the part of `whole` that `image_options` selects as a standalone SVG document sized to its bounds.
///
/// Text is emitted as `<text>` with a `Arial, sans-serif` fallback after the chosen family, vertically centered by an approximate baseline offset of 0.35 em.
pub fn svg_with(whole: &Diagram, image_options: &ImageOptions) -> String {
    let diagram = &part(whole, &image_options.only);
    let (content, metadata) = if image_options.embed {
        embed::svg_parts(&Payload::of(diagram))
    } else {
        (String::new(), String::new())
    };
    let outline = describe::outline(diagram);
    let content =
        format!("{content} role=\"img\" aria-labelledby=\"cardinal-title cardinal-desc\"");
    let metadata = format!(
        "<title id=\"cardinal-title\">{}</title>\n<desc id=\"cardinal-desc\">{}</desc>\n{metadata}",
        escape_xml(&outline.alt),
        escape_xml(&outline.to_text())
    );
    svg_doc(diagram, image_options.transparent, &content, &metadata)
}

/// The SVG of all of `diagram`, with `content` added to the root's attributes and `metadata` as its first child.
fn svg_doc(diagram: &Diagram, transparent: bool, content: &str, metadata: &str) -> String {
    svg_in(
        diagram,
        &Tokens::light(),
        [None, Some("#ffffff")][!transparent as usize],
        content,
        metadata,
    )
}

/// The SVG of `area` of `diagram`, in diagram units, see-through: what a slide that crops the diagram shows. Parts
/// outside the area are cut off. Without an area it is the whole diagram.
pub fn svg_area(diagram: &Diagram, area: Option<Rect>) -> String {
    svg_area_in(diagram, area, &Tokens::light())
}

/// [`svg_area`] drawn in the colors of `tokens`, over no background.
pub(crate) fn svg_area_in(diagram: &Diagram, area: Option<Rect>, tokens: &Tokens) -> String {
    svg_framed(diagram, tokens, None, "", "", area)
}

/// [`svg_area`] rasterized at `scale` pixels per diagram unit, as PNG bytes.
pub fn png_area(diagram: &Diagram, area: Option<Rect>, scale: f32) -> anyhow::Result<Vec<u8>> {
    Ok(rasterize(&svg_area(diagram, area), scale)?.encode_png()?)
}

/// Like [`svg_doc`], drawn in the colors of `tokens` over the page color `paper`, or see-through without one.
pub(crate) fn svg_in(
    diagram: &Diagram,
    tokens: &Tokens,
    paper: Option<&str>,
    content: &str,
    metadata: &str,
) -> String {
    svg_framed(diagram, tokens, paper, content, metadata, None)
}

/// [`svg_in`] showing `frame` in diagram units, or the diagram's bounds with a margin when `frame` is `None`.
fn svg_framed(
    diagram: &Diagram,
    tokens: &Tokens,
    paper: Option<&str>,
    content: &str,
    metadata: &str,
    frame: Option<Rect>,
) -> String {
    let prims = scene::build(diagram, &Paint::plain(tokens.palette()));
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
        let font = base64::engine::general_purpose::STANDARD.encode(super::HAND_FONT_DATA);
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

/// The machine's fonts, scanned once per run.
// Scanning opens every font file on the machine, and the export preview renders again on every option change.
pub(crate) fn system_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            db.load_font_data(super::HAND_FONT_DATA.to_vec());
            db.load_font_data(super::SANS_FONT_DATA.to_vec());
            db.load_font_data(super::CODE_FONT_DATA.to_vec());
            db.load_font_data(super::MONO_FONT_DATA.to_vec());
            keep_in_memory(&mut db, &RESIDENT_FAMILIES);
            std::sync::Arc::new(db)
        })
        .clone()
}

/// The families every drawing names: the app's own fonts and the `Arial` fallback written after each chosen family.
const RESIDENT_FAMILIES: [&str; 4] = [
    cardinal_core::Font::SANS_FAMILY,
    cardinal_core::Font::CODE_FAMILY,
    cardinal_core::Font::HAND_FAMILY,
    "Arial",
];

/// Reads the font files that hold a face of one of `families` into memory, in place of their faces backed by the file.
// `usvg` opens a file-backed face's file again for every text run: a page with a 300-table diagram took 4.7 s to
// parse, and 0.13 s with these few files held in memory.
fn keep_in_memory(db: &mut resvg::usvg::fontdb::Database, families: &[&str]) {
    use resvg::usvg::fontdb::Source;
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for face in db.faces() {
        let Source::File(path) = &face.source else {
            continue;
        };
        let named = face
            .families
            .iter()
            .any(|(name, _)| families.contains(&name.as_str()));
        if named && !paths.contains(path) {
            paths.push(path.clone());
        }
    }
    for path in paths {
        // A file that cannot be read now stays backed by the file, which still draws, only slower.
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let backed: Vec<_> = db
            .faces()
            .filter(|face| matches!(&face.source, Source::File(file) if *file == path))
            .map(|face| face.id)
            .collect();
        for id in backed {
            db.remove_face(id);
        }
        db.load_font_source(Source::Binary(std::sync::Arc::new(data)));
    }
}

/// Renders the part of `diagram` that `image_options` selects to PNG bytes at `scale` times its size in diagram units (1.0 is one pixel per unit).
///
/// Fails when the SVG cannot be parsed or the image would be too large to allocate.
pub fn png_with(
    diagram: &Diagram,
    image_options: &ImageOptions,
    scale: f32,
) -> anyhow::Result<Vec<u8>> {
    let bytes = pixmap_with(diagram, image_options, scale)?.encode_png()?;
    if !image_options.embed {
        return Ok(bytes);
    }
    Ok(embed::png_embed(
        &bytes,
        &Payload::of(&part(diagram, &image_options.only)),
    ))
}

/// Rasterizes the part of `whole` that `image_options` selects at `scale`, ignoring `image_options.embed`; see
/// [`png_with`].
pub fn pixmap_with(
    whole: &Diagram,
    image_options: &ImageOptions,
    scale: f32,
) -> anyhow::Result<resvg::tiny_skia::Pixmap> {
    let diagram = &part(whole, &image_options.only);
    rasterize(&svg_doc(diagram, image_options.transparent, "", ""), scale)
}

/// The SVG document `text` drawn at `scale` times its own size, as PNG bytes.
#[cfg(feature = "perf")]
pub(crate) fn svg_png(text: &str, scale: f32) -> anyhow::Result<Vec<u8>> {
    Ok(rasterize(text, scale)?.encode_png()?)
}

/// The SVG document `text` drawn at `scale` times its own size, laid on white unless `transparent`.
pub(crate) fn pixmap_of_svg(
    text: &str,
    scale: f32,
    transparent: bool,
) -> anyhow::Result<resvg::tiny_skia::Pixmap> {
    let drawn = rasterize(text, scale)?;
    if transparent {
        return Ok(drawn);
    }
    let mut white = resvg::tiny_skia::Pixmap::new(drawn.width(), drawn.height())
        .ok_or_else(|| anyhow::anyhow!("{}", tr!("render.image_too_big")))?;
    white.fill(resvg::tiny_skia::Color::WHITE);
    white.draw_pixmap(
        0,
        0,
        drawn.as_ref(),
        &resvg::tiny_skia::PixmapPaint::default(),
        resvg::tiny_skia::Transform::identity(),
        None,
    );
    Ok(white)
}

/// Draws the SVG document `text` at `scale` times its own size.
fn rasterize(text: &str, scale: f32) -> anyhow::Result<resvg::tiny_skia::Pixmap> {
    let opt = resvg::usvg::Options {
        fontdb: system_fonts(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(text, &opt)?;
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

/// Pixel size of a PNG export of `diagram` under `image_options` at `scale`, without rendering it.
pub fn png_size(diagram: &Diagram, image_options: &ImageOptions, scale: f32) -> (u32, u32) {
    let bounds = scene::bounds(&part(diagram, &image_options.only)).inflate(24.0);
    (
        (bounds.w.ceil() * scale).ceil() as u32,
        (bounds.h.ceil() * scale).ceil() as u32,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_export_keeps_plain_line_widths_and_the_elements_own_colors() {
        let mut diagram =
            cardinal_core::Diagram::new(cardinal_core::DiagramKind::Flowchart, "Flow");
        let step = cardinal_core::ElementKind::Shape {
            shape: "flow_process".into(),
        };
        let id = diagram.add(step, cardinal_core::Rect::new(0.0, 0.0, 100.0, 40.0), "A");
        let green = cardinal_core::Color(30, 160, 60, 255);
        if let Some(element) = diagram.get_mut(id) {
            element.style.fill = Some(green);
        }
        let svg = super::svg_in(&diagram, &crate::theme::Tokens::light(), None, "", "");
        let stroke = crate::render::scene::STROKE;
        assert!(svg.contains(&format!("stroke-width=\"{stroke}\"")));
        assert!(!svg.contains(&format!("stroke-width=\"{}\"", stroke * 2.0)));
        assert!(svg.contains(&super::col(crate::render::scene::rgba(green))));
    }

    #[test]
    fn an_exported_svg_is_titled_and_described_for_screen_readers() {
        let mut diagram =
            cardinal_core::Diagram::new(cardinal_core::DiagramKind::Flowchart, "Flow");
        let step = cardinal_core::ElementKind::Shape {
            shape: "flow_process".into(),
        };
        diagram.add(
            step,
            cardinal_core::Rect::new(0.0, 0.0, 100.0, 40.0),
            "A < B",
        );
        let svg = super::svg_with(&diagram, &Default::default());
        assert!(svg.contains(" role=\"img\" aria-labelledby=\"cardinal-title cardinal-desc\">"));
        // Other tests change the language, so only the parts that no catalog translates are compared.
        assert!(svg.contains("<title id=\"cardinal-title\">"));
        assert!(svg.contains("<desc id=\"cardinal-desc\">- A &lt; B ("));
    }

    #[test]
    fn a_copied_selection_is_its_bounds_with_the_margin_at_the_chosen_scale() {
        use super::{pixmap_with, png_size, ImageOptions};
        use cardinal_core::{Diagram, DiagramKind, ElementKind, Rect};
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "shop");
        let order = diagram.add(
            ElementKind::Entity,
            Rect::new(0.0, 0.0, 100.0, 40.0),
            "Order",
        );
        diagram.add(
            ElementKind::Entity,
            Rect::new(400.0, 300.0, 100.0, 40.0),
            "Client",
        );
        let selection = ImageOptions {
            only: vec![order],
            ..ImageOptions::default()
        };
        let whole = ImageOptions::default();
        let picked = pixmap_with(&diagram, &selection, 2.0).unwrap();
        assert_eq!(
            (picked.width(), picked.height()),
            png_size(&diagram, &selection, 2.0)
        );
        let all = pixmap_with(&diagram, &whole, 2.0).unwrap();
        assert!(picked.width() < all.width() && picked.height() < all.height());
    }

    #[test]
    fn a_copied_picture_is_on_white_unless_it_is_see_through() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="4" y="4" width="2" height="2" fill="black"/></svg>"#;
        let corner = |transparent| {
            let pixmap = super::pixmap_of_svg(svg, 2.0, transparent).unwrap();
            assert_eq!((pixmap.width(), pixmap.height()), (20, 20));
            let pixel = pixmap.pixel(0, 0).unwrap();
            (pixel.red(), pixel.alpha())
        };
        assert_eq!(corner(false), (255, 255));
        assert_eq!(corner(true), (0, 0));
    }
    use resvg::usvg::fontdb::{Database, Source};

    #[test]
    fn faces_of_the_named_families_move_from_their_file_into_memory() {
        let dir = std::env::temp_dir().join(format!("cardinal-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Inter-Regular.ttf");
        std::fs::write(&path, super::super::SANS_FONT_DATA).unwrap();
        let mut db = Database::new();
        db.load_font_file(&path).unwrap();
        db.load_font_data(super::super::CODE_FONT_DATA.to_vec());
        let before = db.len();

        super::keep_in_memory(&mut db, &[cardinal_core::Font::SANS_FAMILY]);

        assert_eq!(db.len(), before);
        assert!(db
            .faces()
            .all(|face| matches!(face.source, Source::Binary(_))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn faces_of_other_families_stay_backed_by_their_file() {
        let dir = std::env::temp_dir().join(format!("cardinal-fonts-other-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("FiraMono-Medium.ttf");
        std::fs::write(&path, super::super::CODE_FONT_DATA).unwrap();
        let mut db = Database::new();
        db.load_font_file(&path).unwrap();

        super::keep_in_memory(&mut db, &[cardinal_core::Font::SANS_FAMILY]);

        assert!(db
            .faces()
            .all(|face| matches!(face.source, Source::File(_))));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

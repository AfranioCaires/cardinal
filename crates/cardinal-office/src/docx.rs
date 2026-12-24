//! Word (`.docx`): a document of headings, paragraphs, lists, tables, code, figures and a table of contents.
//!
//! The model here is neutral: whoever builds a [`Document`] decides what its text says, and this module only lays it
//! out in WordprocessingML. Headings use the real `Heading 1` to `Heading 3` styles, so Word's navigation pane and
//! its table of contents work.

mod body;
mod parts;

use cardinal_core::paper::Align;
use cardinal_core::Color;

use crate::xml::{package_relationships, RELATIONSHIP};
use crate::zip;

/// The fonts, sizes and colours the styles of a document use.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub body_font: String,
    pub heading_font: String,
    pub display_font: String,
    pub mono_font: String,
    /// Sizes in points.
    pub body_size: f32,
    pub small_size: f32,
    pub heading_sizes: [f32; 3],
    pub title_size: f32,
    /// Extra line height, in em.
    pub leading: f32,
    pub ink: Color,
    pub muted: Color,
    pub rule: Color,
    pub fill: Color,
    /// Width of rules and table lines, in points.
    pub hairline: f32,
}

/// Paper size and margins, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

impl Page {
    pub fn text_width(&self) -> f32 {
        (self.width - self.margin_left - self.margin_right).max(1.0)
    }
}

/// A stretch of text with one style. Line breaks in `text` become Word line breaks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Color>,
    pub highlight: Option<Color>,
    /// The name of a [`Block::Heading`] or [`Block::Figure`] bookmark the text links to.
    pub anchor: Option<String>,
    /// Makes the run a footnote's number, the footnote holding these runs; the run's own text is not used.
    pub footnote: Option<Vec<Run>>,
}

impl Run {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

/// A picture with its size in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    /// Alternative text; empty leaves the description to the caption, where there is one.
    pub alt: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    /// Only beside the raster of a drawing: [`Image::from_bytes`] does not read it.
    Svg,
}

impl ImageFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::Svg => "svg",
        }
    }

    pub(crate) fn content_type(self) -> &'static str {
        match self {
            ImageFormat::Png => "image/png",
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Svg => "image/svg+xml",
        }
    }
}

impl Image {
    /// Reads the size of a PNG or JPEG file; `None` for anything else or a damaged header.
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        let (format, width, height) = png_size(&bytes)
            .map(|(w, h)| (ImageFormat::Png, w, h))
            .or_else(|| jpeg_size(&bytes).map(|(w, h)| (ImageFormat::Jpeg, w, h)))?;
        (width > 0 && height > 0).then_some(Self {
            bytes,
            format,
            width,
            height,
            alt: String::new(),
        })
    }
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let read = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    Some((read(16)?, read(20)?))
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        if marker == 0xFF {
            at += 1;
            continue;
        }
        let length = usize::from(u16::from_be_bytes(
            bytes.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        // Start-of-frame markers, except the table definitions that share the range (DHT, JPG, DAC).
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let read = |from: usize| {
                Some(u32::from(u16::from_be_bytes(
                    bytes.get(from..from + 2)?.try_into().ok()?,
                )))
            };
            return Some((read(at + 7)?, read(at + 5)?));
        }
        at += 2 + length;
    }
}

/// The caption of a figure: "label number — text", the number a Word `SEQ` field so Word can list figures.
#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub label: String,
    pub number: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// The cover: small tags above a large title.
    Cover {
        tags: Vec<String>,
        title: String,
    },
    /// `level` 1 to 3 (deeper levels use Heading 3). `bookmark` is the name links point at.
    Heading {
        level: u8,
        runs: Vec<Run>,
        bookmark: Option<String>,
    },
    Paragraph {
        runs: Vec<Run>,
        align: Align,
    },
    /// An item of a bulleted or numbered list. Consecutive items form one list, numbered from 1.
    ListItem {
        ordered: bool,
        level: u8,
        runs: Vec<Run>,
    },
    Quote {
        runs: Vec<Run>,
        align: Align,
    },
    /// A shaded paragraph: a bold label over its text.
    Callout {
        label: String,
        fill: Color,
        runs: Vec<Run>,
        align: Align,
    },
    Code(String),
    /// A small bold title above a table or code of generated content.
    PartTitle(String),
    /// A text that stands for content that could not be drawn.
    Placeholder(String),
    /// The first row is the header row.
    Table {
        rows: Vec<Vec<Vec<Run>>>,
    },
    /// A picture, or `missing` in its place, and its caption. `width` is a fraction of the text width.
    Figure {
        image: Option<Image>,
        /// The drawing `image` rasterizes, which newer Word shows in its place.
        svg: Option<Vec<u8>>,
        missing: String,
        width: f32,
        caption: Option<Caption>,
        bookmark: Option<String>,
    },
    Divider,
    PageBreak,
    /// A Word table-of-contents field of the headings, titled `title`.
    Toc {
        title: String,
    },
}

/// What the pages repeat at their top and bottom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Running {
    pub header: Option<Line>,
    pub footer: Option<Line>,
}

/// The one paragraph of a header or footer.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Laid out left to right; [`Part::Tab`] jumps to the right edge of the text.
    pub parts: Vec<Part>,
    pub align: Align,
    pub font: String,
    pub italic: bool,
    pub color: Color,
    /// The colour of the rule between the line and the text of the page.
    pub rule: Option<Color>,
    /// Whether the first page repeats it too.
    pub first_page: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(Words),
    Tab,
    /// The number of the page, `padded` to two digits.
    Page {
        padded: bool,
    },
    /// The number of pages, `padded` to two digits.
    Pages {
        padded: bool,
    },
    /// The day the file is opened, in a Word date picture such as `dd/MM/yyyy`.
    Date {
        format: String,
    },
    /// A picture `height` points tall.
    Picture {
        image: Image,
        height: f32,
    },
}

/// Text of a [`Line`] that takes the line's font, size and colour unless it sets its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub bold: bool,
    /// Points.
    pub size: Option<f32>,
    pub color: Option<Color>,
    pub font: Option<String>,
}

impl Words {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

/// A header or footer part of the package.
struct RunningPart<'a> {
    /// `header` or `footer`.
    kind: &'static str,
    /// The `w:type` of the section's reference: `default` or `first`.
    pages: &'static str,
    /// The file name under `word`, without its extension.
    name: String,
    line: &'a Line,
}

impl Running {
    fn lines(&self) -> impl Iterator<Item = (&'static str, &Line)> {
        [("header", &self.header), ("footer", &self.footer)]
            .into_iter()
            .filter_map(|(kind, line)| Some((kind, line.as_ref()?)))
    }

    /// Whether the first page differs from the others, leaving out some line.
    fn title_page(&self) -> bool {
        self.lines().any(|(_, line)| !line.first_page)
    }

    /// The parts the package holds, in the order their relationships are numbered. A line the first page repeats
    /// while it leaves another out needs a second part of its own.
    fn parts(&self) -> Vec<RunningPart<'_>> {
        let mut parts: Vec<RunningPart> = self
            .lines()
            .map(|(kind, line)| RunningPart {
                kind,
                pages: "default",
                name: format!("{kind}1"),
                line,
            })
            .collect();
        if self.title_page() {
            parts.extend(
                self.lines()
                    .filter(|(_, line)| line.first_page)
                    .map(|(kind, line)| RunningPart {
                        kind,
                        pages: "first",
                        name: format!("{kind}2"),
                        line,
                    }),
            );
        }
        parts
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub title: String,
    pub theme: Theme,
    pub page: Page,
    pub running: Running,
    pub blocks: Vec<Block>,
}

fn header_pictures(running: &Running) -> impl Iterator<Item = &Image> {
    running
        .lines()
        .flat_map(|(_, line)| &line.parts)
        .filter_map(|part| match part {
            Part::Picture { image, .. } => Some(image),
            _ => None,
        })
}

/// Writes `document` as a `.docx` package. Fonts are named, not embedded: Word substitutes one it cannot find.
pub fn write(document: &Document) -> Vec<u8> {
    let body = body::write(document);
    let mut entries: Vec<(&str, Vec<u8>)> = vec![
        (
            "[Content_Types].xml",
            parts::content_types(
                body.images
                    .iter()
                    .map(|(_, image)| image)
                    .chain(header_pictures(&document.running)),
                &document.running,
                !body.footnotes.is_empty(),
            ),
        ),
        (
            "_rels/.rels",
            package_relationships(
                &format!("{RELATIONSHIP}/officeDocument"),
                "word/document.xml",
            ),
        ),
        ("docProps/core.xml", crate::core_properties(&document.title)),
        (
            "docProps/app.xml",
            crate::app_properties("Microsoft Office Word"),
        ),
        ("word/document.xml", body.document),
        (
            "word/_rels/document.xml.rels",
            parts::document_relationships(
                &body.images,
                &document.running,
                !body.footnotes.is_empty(),
            ),
        ),
        (
            "word/styles.xml",
            parts::styles(&document.theme, &document.running),
        ),
        ("word/numbering.xml", parts::numbering(body.ordered_lists)),
        ("word/settings.xml", parts::settings()),
        ("word/fontTable.xml", parts::font_table(&document.theme)),
    ];
    if !body.footnotes.is_empty() {
        entries.push((
            "word/footnotes.xml",
            body::footnotes(document, &body.footnotes),
        ));
    }
    let running: Vec<(String, body::RunningXml)> = document
        .running
        .parts()
        .iter()
        .map(|part| (part.name.clone(), body::running_part(document, part)))
        .collect();
    let names: Vec<(String, String)> = running
        .iter()
        .map(|(name, _)| {
            (
                format!("word/{name}.xml"),
                format!("word/_rels/{name}.xml.rels"),
            )
        })
        .collect();
    let mut pictures: Vec<(String, &Image)> = Vec::new();
    for ((part, rels), (_, xml)) in names.iter().zip(&running) {
        entries.push((part.as_str(), xml.xml.clone()));
        if !xml.images.is_empty() {
            entries.push((rels.as_str(), parts::picture_relationships(&xml.images)));
        }
        pictures.extend(
            xml.images
                .iter()
                .map(|(name, image)| (format!("word/media/{name}"), image)),
        );
    }
    for (name, image) in &pictures {
        entries.push((name.as_str(), image.bytes.clone()));
    }
    let media: Vec<(String, &Image)> = body
        .images
        .iter()
        .map(|(name, image)| (format!("word/media/{name}"), image))
        .collect();
    for (name, image) in &media {
        entries.push((name.as_str(), image.bytes.clone()));
    }
    zip::pack(&entries)
}

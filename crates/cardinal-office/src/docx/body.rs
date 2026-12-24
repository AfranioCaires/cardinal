//! `word/document.xml`: the blocks of a document as WordprocessingML.

use cardinal_core::paper::Align;

use super::parts::{fonts, hex, running_ids, size, BULLET_NUMBERING, FIRST_IMAGE_ID, NS_MAIN};
use super::{Block, Caption, Document, Image, ImageFormat, Part, Run, RunningPart, Words};
use crate::xml::{svg_blip, Xml};

const NS_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_PICTURE: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const NS_WORD_DRAWING: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const EMU_PER_MM: f32 = 36_000.0;
const MM_PER_POINT: f32 = 25.4 / 72.0;
/// Drawing ids of header and footer pictures count from here, clear of those of the body.
const RUNNING_DRAWINGS: usize = 1000;
const TWIPS_PER_MM: f32 = 1440.0 / 25.4;
/// Word limits a bookmark name to 40 characters.
const BOOKMARK_LENGTH: usize = 40;
const TOC_LEVELS: u8 = 3;

/// The document part and what it needs from the rest of the package.
pub(super) struct Body {
    pub document: Vec<u8>,
    /// The pictures, by file name under `word/media`, in the order their relationships are numbered.
    pub images: Vec<(String, Image)>,
    /// How many numbered lists the text holds; each has its own numbering so it starts at 1.
    pub ordered_lists: usize,
    /// The runs of each footnote, in the order their ids count from 1.
    pub footnotes: Vec<Vec<Run>>,
}

pub(super) fn write(document: &Document) -> Body {
    let mut writer = Writer::new(document);
    writer.xml.start(
        "w:document",
        &[
            ("xmlns:w", NS_MAIN),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:a", NS_DRAWING),
            ("xmlns:pic", NS_PICTURE),
            ("xmlns:wp", NS_WORD_DRAWING),
        ],
    );
    writer.xml.start("w:body", &[]);
    let mut numbering: Option<usize> = None;
    for block in &document.blocks {
        if !matches!(block, Block::ListItem { .. }) {
            numbering = None;
        }
        writer.block(block, &mut numbering);
    }
    writer.section();
    Body {
        document: writer.xml.finish(),
        images: writer.images,
        ordered_lists: writer.ordered_lists,
        footnotes: writer.footnotes,
    }
}

/// `word/footnotes.xml`: the two separators Word expects, then `footnotes` with ids from 1.
pub(super) fn footnotes(document: &Document, footnotes: &[Vec<Run>]) -> Vec<u8> {
    let mut writer = Writer::new(document);
    writer.xml.start("w:footnotes", &[("xmlns:w", NS_MAIN)]);
    for (id, kind, mark) in [
        ("-1", "separator", "w:separator"),
        ("0", "continuationSeparator", "w:continuationSeparator"),
    ] {
        writer
            .xml
            .start("w:footnote", &[("w:type", kind), ("w:id", id)]);
        writer.xml.start("w:p", &[]).start("w:r", &[]);
        writer.xml.empty(mark, &[]).end().end().end();
    }
    for (i, runs) in footnotes.iter().enumerate() {
        writer
            .xml
            .start("w:footnote", &[("w:id", &(i + 1).to_string())]);
        writer.paragraph_start("FootnoteText", &[]);
        writer.reference_run(|xml| {
            xml.empty("w:footnoteRef", &[]);
        });
        writer.text_run(" ");
        writer.runs(runs);
        writer.xml.end().end();
    }
    writer.xml.finish()
}

/// A header or footer part and the pictures it shows, by file name under `word/media`.
pub(super) struct RunningXml {
    pub xml: Vec<u8>,
    pub images: Vec<(String, Image)>,
}

/// The XML of one header or footer: one paragraph, with a tab stop at the right edge of the text.
pub(super) fn running_part(document: &Document, part: &RunningPart) -> RunningXml {
    let (root, style) = match part.kind {
        "header" => ("w:hdr", "Header"),
        _ => ("w:ftr", "Footer"),
    };
    let mut writer = Writer::new(document);
    writer.xml.start(
        root,
        &[
            ("xmlns:w", NS_MAIN),
            ("xmlns:r", NS_RELATIONSHIPS),
            ("xmlns:a", NS_DRAWING),
            ("xmlns:pic", NS_PICTURE),
            ("xmlns:wp", NS_WORD_DRAWING),
        ],
    );
    writer.xml.start("w:p", &[]);
    writer.xml.start("w:pPr", &[]);
    writer.xml.empty("w:pStyle", &[("w:val", style)]);
    let right = (document.page.text_width() * TWIPS_PER_MM).round();
    writer.xml.start("w:tabs", &[]);
    writer.xml.empty(
        "w:tab",
        &[("w:val", "right"), ("w:pos", &right.to_string())],
    );
    writer.xml.end();
    for property in align_property(part.line.align) {
        if let Property::Justify(value) = property {
            writer.xml.empty("w:jc", &[("w:val", value)]);
        }
    }
    writer.xml.end();
    let mut images = Vec::new();
    for piece in &part.line.parts {
        match piece {
            Part::Text(words) => writer.words(words),
            Part::Tab => writer.tab(),
            Part::Page { padded } => writer.number(" PAGE ", *padded),
            Part::Pages { padded } => writer.number(" NUMPAGES ", *padded),
            Part::Date { format } => writer.field(&format!(" DATE \\@ \"{format}\" "), ""),
            Part::Picture { image, height } => {
                let tall = height * MM_PER_POINT;
                let wide = tall * image.width as f32 / image.height.max(1) as f32;
                let number = images.len() + 1;
                let name = format!("{}-image{number}.{}", part.name, image.format.extension());
                images.push((name, image.clone()));
                writer.drawing(
                    (wide, tall),
                    RUNNING_DRAWINGS + number,
                    (&format!("rId{number}"), None),
                    "",
                );
            }
        }
    }
    RunningXml {
        xml: writer.xml.finish(),
        images,
    }
}

struct Writer<'a> {
    xml: Xml,
    document: &'a Document,
    images: Vec<(String, Image)>,
    ordered_lists: usize,
    bookmarks: usize,
    drawings: usize,
    footnotes: Vec<Vec<Run>>,
}

impl<'a> Writer<'a> {
    fn new(document: &'a Document) -> Self {
        Self {
            xml: Xml::new(),
            document,
            images: Vec::new(),
            ordered_lists: 0,
            bookmarks: 0,
            drawings: 0,
            footnotes: Vec::new(),
        }
    }

    fn tab(&mut self) {
        self.xml.start("w:r", &[]);
        self.xml.empty("w:tab", &[]).end();
    }

    /// A page count field, its digits padded to two when `padded`.
    fn number(&mut self, field: &str, padded: bool) {
        if padded {
            self.field(&format!("{field}\\# \"00\" "), "01");
        } else {
            self.field(field, "1");
        }
    }

    /// A run of header or footer text with what it sets over its paragraph's style.
    fn words(&mut self, words: &Words) {
        self.xml.start("w:r", &[]);
        if words.bold || words.size.is_some() || words.color.is_some() || words.font.is_some() {
            self.xml.start("w:rPr", &[]);
            if let Some(font) = &words.font {
                fonts(&mut self.xml, font);
            }
            if words.bold {
                self.xml.empty("w:b", &[]);
            }
            if let Some(color) = words.color {
                self.xml.empty("w:color", &[("w:val", &hex(color))]);
            }
            if let Some(points) = words.size {
                size(&mut self.xml, points);
            }
            self.xml.end();
        }
        self.lines(&words.text);
        self.xml.end();
    }

    /// `numbering` is the numbered list the previous items belong to, if the last block was a list item.
    fn block(&mut self, block: &Block, numbering: &mut Option<usize>) {
        match block {
            Block::Cover { tags, title } => {
                if !tags.is_empty() {
                    self.paragraph_start("CoverTags", &[]);
                    self.text_run(&tags.join("  \u{b7}  "));
                    self.xml.end();
                }
                self.paragraph_start("Title", &[]);
                self.text_run(title);
                self.xml.end();
            }
            Block::Heading {
                level,
                runs,
                bookmark,
            } => {
                let style = format!("Heading{}", (*level).clamp(1, TOC_LEVELS));
                self.paragraph_start(&style, &[]);
                self.bookmarked(bookmark.as_deref(), |writer| writer.runs(runs));
                self.xml.end();
            }
            Block::Paragraph { runs, align } => {
                self.paragraph_start("Normal", &align_property(*align));
                self.runs(runs);
                self.xml.end();
            }
            Block::ListItem {
                ordered,
                level,
                runs,
            } => {
                let id = match (ordered, *numbering) {
                    (false, _) => BULLET_NUMBERING,
                    (true, Some(id)) => id,
                    (true, None) => {
                        self.ordered_lists += 1;
                        BULLET_NUMBERING + self.ordered_lists
                    }
                };
                if *ordered {
                    *numbering = Some(id);
                }
                let level = (*level).min(8).to_string();
                self.paragraph_start("ListParagraph", &[Property::Numbering(&level, id)]);
                self.runs(runs);
                self.xml.end();
            }
            Block::Quote { runs, align } => {
                self.paragraph_start("Quote", &align_property(*align));
                self.runs(runs);
                self.xml.end();
            }
            Block::Callout {
                label,
                fill,
                runs,
                align,
            } => {
                let fill = hex(*fill);
                let mut properties = vec![Property::Shade(&fill)];
                properties.extend(align_property(*align));
                self.paragraph_start("Callout", &properties);
                let mut label = Run::plain(format!("{label}\n"));
                label.bold = true;
                self.run(&label, false);
                self.runs(runs);
                self.xml.end();
            }
            Block::Code(text) => {
                self.paragraph_start("CodeBlock", &[]);
                self.text_run(text);
                self.xml.end();
            }
            Block::PartTitle(text) => {
                self.paragraph_start("PartTitle", &[]);
                self.text_run(text);
                self.xml.end();
            }
            Block::Placeholder(text) => {
                self.paragraph_start("Placeholder", &[]);
                self.text_run(text);
                self.xml.end();
            }
            Block::Table { rows } => self.table(rows),
            Block::Figure {
                image,
                svg,
                missing,
                width,
                caption,
                bookmark,
            } => {
                let picture = image.as_ref().map(|image| (image, svg.as_deref()));
                self.figure(picture, missing, *width, caption.as_ref(), bookmark);
            }
            Block::Divider => {
                self.paragraph_start("Divider", &[]);
                self.xml.end();
            }
            Block::PageBreak => {
                self.paragraph_start("Normal", &[]);
                self.xml.start("w:r", &[]);
                self.xml.empty("w:br", &[("w:type", "page")]);
                self.xml.end().end();
            }
            Block::Toc { title } => self.toc(title),
        }
    }

    fn paragraph_start(&mut self, style: &str, properties: &[Property]) {
        self.xml.start("w:p", &[]);
        self.xml.start("w:pPr", &[]);
        self.xml.empty("w:pStyle", &[("w:val", style)]);
        for property in properties {
            match property {
                Property::Numbering(level, id) => {
                    self.xml.start("w:numPr", &[]);
                    self.xml.empty("w:ilvl", &[("w:val", level)]);
                    self.xml.empty("w:numId", &[("w:val", &id.to_string())]);
                    self.xml.end();
                }
                Property::Shade(fill) => {
                    self.xml.empty(
                        "w:shd",
                        &[("w:val", "clear"), ("w:color", "auto"), ("w:fill", fill)],
                    );
                }
                Property::Justify(value) => {
                    self.xml.empty("w:jc", &[("w:val", value)]);
                }
            }
        }
        self.xml.end();
    }

    /// Runs `inner` between the start and the end of bookmark `name`, if there is one.
    fn bookmarked(&mut self, name: Option<&str>, inner: impl FnOnce(&mut Self)) {
        let Some(name) = name else {
            inner(self);
            return;
        };
        self.bookmarks += 1;
        let id = self.bookmarks.to_string();
        self.xml.empty(
            "w:bookmarkStart",
            &[("w:id", &id), ("w:name", &bookmark_name(name))],
        );
        inner(self);
        self.xml.empty("w:bookmarkEnd", &[("w:id", &id)]);
    }

    fn runs(&mut self, runs: &[Run]) {
        for run in runs {
            let Some(anchor) = &run.anchor else {
                self.run(run, false);
                continue;
            };
            self.xml.start(
                "w:hyperlink",
                &[("w:anchor", &bookmark_name(anchor)), ("w:history", "1")],
            );
            self.run(run, true);
            self.xml.end();
        }
    }

    /// A run in the footnote number's style holding what `content` writes.
    fn reference_run(&mut self, content: impl FnOnce(&mut Xml)) {
        self.xml.start("w:r", &[]).start("w:rPr", &[]);
        self.xml
            .empty("w:rStyle", &[("w:val", "FootnoteReference")])
            .end();
        content(&mut self.xml);
        self.xml.end();
    }

    fn run(&mut self, run: &Run, link: bool) {
        if let Some(body) = &run.footnote {
            self.footnotes.push(body.clone());
            let id = self.footnotes.len().to_string();
            self.reference_run(|xml| {
                xml.empty("w:footnoteReference", &[("w:id", &id)]);
            });
            return;
        }
        self.xml.start("w:r", &[]);
        let plain = !link
            && !run.bold
            && !run.italic
            && !run.underline
            && !run.strike
            && run.color.is_none()
            && run.highlight.is_none();
        if !plain {
            self.xml.start("w:rPr", &[]);
            if link {
                self.xml.empty("w:rStyle", &[("w:val", "Hyperlink")]);
            }
            if run.bold {
                self.xml.empty("w:b", &[]);
            }
            if run.italic {
                self.xml.empty("w:i", &[]);
            }
            if run.strike {
                self.xml.empty("w:strike", &[]);
            }
            if let Some(color) = run.color {
                self.xml.empty("w:color", &[("w:val", &hex(color))]);
            }
            if run.underline {
                self.xml.empty("w:u", &[("w:val", "single")]);
            }
            if let Some(color) = run.highlight {
                self.xml.empty(
                    "w:shd",
                    &[
                        ("w:val", "clear"),
                        ("w:color", "auto"),
                        ("w:fill", &hex(color)),
                    ],
                );
            }
            self.xml.end();
        }
        self.lines(&run.text);
        self.xml.end();
    }

    /// `text` as `w:t` elements with a line break between its lines.
    fn lines(&mut self, text: &str) {
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.xml.empty("w:br", &[]);
            }
            self.xml.start("w:t", &[("xml:space", "preserve")]);
            self.xml.text(line.trim_end_matches('\r')).end();
        }
    }

    fn text_run(&mut self, text: &str) {
        self.run(&Run::plain(text), false);
    }

    fn table(&mut self, rows: &[Vec<Vec<Run>>]) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let page = self.document.page;
        let total = (page.text_width() * TWIPS_PER_MM).round();
        let column = (total / columns as f32).floor().to_string();
        self.xml.start("w:tbl", &[]);
        self.xml.start("w:tblPr", &[]);
        self.xml.empty("w:tblStyle", &[("w:val", "TableGrid")]);
        self.xml
            .empty("w:tblW", &[("w:w", &total.to_string()), ("w:type", "dxa")]);
        self.xml.empty(
            "w:tblLook",
            &[
                ("w:val", "0420"),
                ("w:firstRow", "1"),
                ("w:lastRow", "0"),
                ("w:firstColumn", "0"),
                ("w:lastColumn", "0"),
                ("w:noHBand", "0"),
                ("w:noVBand", "1"),
            ],
        );
        self.xml.end();
        self.xml.start("w:tblGrid", &[]);
        for _ in 0..columns {
            self.xml.empty("w:gridCol", &[("w:w", &column)]);
        }
        self.xml.end();
        let fill = hex(self.document.theme.fill);
        for (row_index, row) in rows.iter().enumerate() {
            let header = row_index == 0;
            self.xml.start("w:tr", &[]);
            if header {
                self.xml.start("w:trPr", &[]);
                self.xml.empty("w:tblHeader", &[]).end();
            }
            for cell_index in 0..columns {
                self.xml.start("w:tc", &[]);
                self.xml.start("w:tcPr", &[]);
                self.xml
                    .empty("w:tcW", &[("w:w", &column), ("w:type", "dxa")]);
                if header {
                    self.xml.empty(
                        "w:shd",
                        &[("w:val", "clear"), ("w:color", "auto"), ("w:fill", &fill)],
                    );
                }
                self.xml.end();
                self.paragraph_start(if header { "TableHeader" } else { "TableText" }, &[]);
                if let Some(cell) = row.get(cell_index) {
                    self.runs(cell);
                }
                self.xml.end();
                self.xml.end();
            }
            self.xml.end();
        }
        self.xml.end();
        self.xml.empty("w:p", &[]);
    }

    fn figure(
        &mut self,
        picture: Option<(&Image, Option<&[u8]>)>,
        missing: &str,
        width: f32,
        caption: Option<&Caption>,
        bookmark: &Option<String>,
    ) {
        self.paragraph_start("Figure", &[]);
        self.bookmarked(bookmark.as_deref(), |writer| match picture {
            Some((image, svg)) => writer.picture(image, svg, width, caption),
            None => writer.text_run(missing),
        });
        self.xml.end();
        let Some(caption) = caption else {
            return;
        };
        self.paragraph_start("Caption", &[]);
        let mut shown = false;
        if let Some(number) = caption.number {
            self.text_run(&format!("{} ", caption.label));
            self.field(" SEQ Figure \\* ARABIC ", &number.to_string());
            shown = true;
        }
        if !caption.text.is_empty() {
            let prefix = if shown { " \u{2014} " } else { "" };
            self.text_run(&format!("{prefix}{}", caption.text));
        }
        self.xml.end();
    }

    /// A complex field with `instruction` whose last result is `result`.
    fn field(&mut self, instruction: &str, result: &str) {
        self.field_char("begin", false);
        self.instruction(instruction);
        self.field_char("separate", false);
        self.text_run(result);
        self.field_char("end", false);
    }

    fn field_char(&mut self, kind: &str, dirty: bool) {
        self.xml.start("w:r", &[]);
        let mut attributes = vec![("w:fldCharType", kind)];
        if dirty {
            attributes.push(("w:dirty", "true"));
        }
        self.xml.empty("w:fldChar", &attributes).end();
    }

    fn instruction(&mut self, text: &str) {
        self.xml.start("w:r", &[]);
        self.xml.start("w:instrText", &[("xml:space", "preserve")]);
        self.xml.text(text).end().end();
    }

    fn picture(
        &mut self,
        image: &Image,
        svg: Option<&[u8]>,
        width: f32,
        caption: Option<&Caption>,
    ) {
        let page = self.document.page;
        let fraction = if width.is_finite() {
            width.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let mut width_mm = page.text_width() * fraction;
        let mut height_mm = width_mm * image.height as f32 / image.width as f32;
        let tallest = ((page.height - page.margin_top - page.margin_bottom) * 0.9).max(1.0);
        if height_mm > tallest {
            width_mm *= tallest / height_mm;
            height_mm = tallest;
        }
        self.drawings += 1;
        let relationship = self.media(image.clone());
        let vector = svg.map(|svg| {
            self.media(Image {
                bytes: svg.to_vec(),
                format: ImageFormat::Svg,
                width: image.width,
                height: image.height,
                alt: String::new(),
            })
        });
        let description = match caption {
            Some(caption) if image.alt.is_empty() => caption.text.as_str(),
            _ => image.alt.as_str(),
        };
        self.drawing(
            (width_mm, height_mm),
            self.drawings,
            (&relationship, vector.as_deref()),
            description,
        );
    }

    /// Adds `image` to the media of the current drawing and returns its relationship id.
    fn media(&mut self, image: Image) -> String {
        let name = format!("image{}.{}", self.drawings, image.format.extension());
        self.images.push((name, image));
        format!("rId{}", FIRST_IMAGE_ID + self.images.len() - 1)
    }

    /// An inline picture of `size` millimetres that shows the media of `relationship`, and of `vector` where Word
    /// reads SVG.
    fn drawing(
        &mut self,
        (width, height): (f32, f32),
        id: usize,
        (relationship, vector): (&str, Option<&str>),
        description: &str,
    ) {
        let (cx, cy) = (
            (width * EMU_PER_MM).round().to_string(),
            (height * EMU_PER_MM).round().to_string(),
        );
        let id = id.to_string();
        let name = format!("Picture {id}");
        self.xml.start("w:r", &[]);
        self.xml.start("w:drawing", &[]);
        self.xml.start(
            "wp:inline",
            &[
                ("distT", "0"),
                ("distB", "0"),
                ("distL", "0"),
                ("distR", "0"),
            ],
        );
        self.xml.empty("wp:extent", &[("cx", &cx), ("cy", &cy)]);
        self.xml.empty(
            "wp:docPr",
            &[("id", &id), ("name", &name), ("descr", description)],
        );
        self.xml.start("wp:cNvGraphicFramePr", &[]);
        self.xml
            .empty("a:graphicFrameLocks", &[("noChangeAspect", "1")])
            .end();
        self.xml.start("a:graphic", &[]);
        self.xml.start("a:graphicData", &[("uri", NS_PICTURE)]);
        self.xml.start("pic:pic", &[]);
        self.xml.start("pic:nvPicPr", &[]);
        self.xml.empty("pic:cNvPr", &[("id", &id), ("name", &name)]);
        self.xml.empty("pic:cNvPicPr", &[]).end();
        self.xml.start("pic:blipFill", &[]);
        self.xml.start("a:blip", &[("r:embed", relationship)]);
        if let Some(vector) = vector {
            svg_blip(&mut self.xml, vector);
        }
        self.xml.end();
        self.xml.start("a:stretch", &[]);
        self.xml.empty("a:fillRect", &[]).end().end();
        self.xml.start("pic:spPr", &[]);
        self.xml.start("a:xfrm", &[]);
        self.xml.empty("a:off", &[("x", "0"), ("y", "0")]);
        self.xml.empty("a:ext", &[("cx", &cx), ("cy", &cy)]).end();
        self.xml.start("a:prstGeom", &[("prst", "rect")]);
        self.xml.empty("a:avLst", &[]);
        self.xml.end().end().end().end().end().end().end().end();
    }

    /// The table of contents as a field over the headings, with their text as the result Word shows until it
    /// updates the field when the file opens.
    fn toc(&mut self, title: &str) {
        if !title.is_empty() {
            self.paragraph_start("TOCHeading", &[]);
            self.text_run(title);
            self.xml.end();
        }
        let entries: Vec<(u8, String)> = self
            .document
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Heading { level, runs, .. } => {
                    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
                    let text = text.trim();
                    (!text.is_empty()).then(|| ((*level).clamp(1, TOC_LEVELS), text.to_string()))
                }
                _ => None,
            })
            .collect();
        let instruction = format!(" TOC \\o \"1-{TOC_LEVELS}\" \\h \\z \\u ");
        let Some(last) = entries.len().checked_sub(1) else {
            self.paragraph_start("TOC1", &[]);
            self.field_char("begin", true);
            self.instruction(&instruction);
            self.field_char("separate", false);
            self.field_char("end", false);
            self.xml.end();
            return;
        };
        for (i, (level, text)) in entries.iter().enumerate() {
            self.paragraph_start(&format!("TOC{level}"), &[]);
            if i == 0 {
                self.field_char("begin", true);
                self.instruction(&instruction);
                self.field_char("separate", false);
            }
            self.text_run(text);
            if i == last {
                self.field_char("end", false);
            }
            self.xml.end();
        }
    }

    fn section(&mut self) {
        let page = self.document.page;
        let twips = |mm: f32| (mm * TWIPS_PER_MM).round().to_string();
        self.xml.start("w:sectPr", &[]);
        let running = &self.document.running;
        let ids = running_ids(self.images.len(), running);
        let mut references: Vec<_> = running.parts().into_iter().zip(ids).collect();
        // The schema lists every header reference before the footer references.
        references.sort_by_key(|(part, _)| part.kind != "header");
        for (part, id) in references {
            self.xml.empty(
                &format!("w:{}Reference", part.kind),
                &[("w:type", part.pages), ("r:id", &id)],
            );
        }
        self.xml.empty(
            "w:pgSz",
            &[("w:w", &twips(page.width)), ("w:h", &twips(page.height))],
        );
        self.xml.empty(
            "w:pgMar",
            &[
                ("w:top", &twips(page.margin_top)),
                ("w:right", &twips(page.margin_right)),
                ("w:bottom", &twips(page.margin_bottom)),
                ("w:left", &twips(page.margin_left)),
                ("w:header", "708"),
                ("w:footer", "708"),
                ("w:gutter", "0"),
            ],
        );
        if running.title_page() {
            self.xml.empty("w:titlePg", &[]);
        }
        self.xml.end();
    }
}

enum Property<'a> {
    /// The list level and the `w:numId`.
    Numbering(&'a str, usize),
    /// The background colour, as `RRGGBB`.
    Shade(&'a str),
    Justify(&'static str),
}

fn align_property(align: Align) -> Vec<Property<'static>> {
    match align {
        Align::Start => Vec::new(),
        Align::Center => vec![Property::Justify("center")],
        Align::End => vec![Property::Justify("right")],
        Align::Justify => vec![Property::Justify("both")],
    }
}

/// A bookmark name Word accepts: ASCII letters, digits and underscores, starting with a letter.
pub(super) fn bookmark_name(name: &str) -> String {
    let mut out = String::from("b");
    out.extend(
        name.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }),
    );
    out.truncate(BOOKMARK_LENGTH);
    out
}

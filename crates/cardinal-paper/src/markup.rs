//! Typst markup from a paper.
//!
//! User text never goes into Typst markup as is: every run of it becomes a string literal (`#"…"`), so characters
//! such as `#`, `*`, `$` or `[` stay text.

use std::fmt::Write as _;

use cardinal_core::model::{Picture, RichText, Span};
use cardinal_core::paper::{linked, Align, Block, BlockKind, Cover, Linked, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::Color;

use crate::links::{self, Index, Piece, Resolved};
use crate::live;
use crate::slides::DiagramArt;
use crate::{dither, Aesthetic, Look};

/// The labels of headings and figures, which links jump to.
const SECTION_LABEL: &str = "sec-";
const FIGURE_LABEL: &str = "fig-";

/// The height in points a removed diagram keeps, so that the editor can draw its card there.
const REMOVED_DIAGRAM_HEIGHT: u32 = 150;

/// Typst source plus the files it reads (images and diagrams), by path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Markup {
    pub source: String,
    pub files: Vec<(String, Vec<u8>)>,
}

/// Words the layout prints that are not in the paper, in the reader's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Labels {
    /// The word before a diagram's number in its caption: "Diagrama 1 — Vendas".
    pub diagram: String,
    /// Placeholder of a diagram block whose model was removed.
    pub missing_diagram: String,
    /// Placeholder of a diagram block that links to no model yet.
    pub empty_diagram: String,
    /// Title of the table of contents.
    pub contents: String,
    /// What kind of document this is, shown on the cover and in the header, such as "Documento de arquitetura".
    pub kind: String,
    /// The cover's date tag when the paper gives no date, as a Typst `datetime.display` pattern such as
    /// `[day]/[month]/[year]`. Empty for none.
    pub date_pattern: String,
    /// The word before the version in the footer: "versão 1.3".
    pub version: String,
    /// The paper's status in words, such as "Em revisão".
    pub status: String,
    /// The words of the look's own elements, by the Typst key they are bound to in `doc-labels`.
    pub look: LookLabels,
    /// The words of the blocks that read the project's models.
    pub live: live::LiveLabels,
}

/// Words the aesthetics print on covers and running elements.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookLabels {
    /// Memorandum header: "De", "Para", "Assunto", "Data".
    pub from: String,
    pub to: String,
    pub subject: String,
    pub date: String,
    /// "Código" and "Elaborado por" in the document control block, which is titled `control`.
    pub code: String,
    pub author: String,
    pub control: String,
    /// "Status" in the document control block.
    pub state: String,
    /// The heading of an abstract.
    pub summary: String,
    /// What the empty logo box says.
    pub logo: String,
    /// "Página" and "de" in "Página 2 de 4".
    pub page: String,
    pub of: String,
}

/// Turns `paper` into Typst markup styled by `aesthetic`. Diagram blocks are drawn from the SVG that `diagram_svg`
/// returns for their model; their captions are numbered here, in reading order.
pub fn to_typst(
    paper: &Paper,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    diagram_svg: DiagramArt<'_>,
) -> Markup {
    to_typst_with_cover(paper, project, aesthetic, labels, diagram_svg, true)
}

/// Like [`to_typst`], with no cover page when `cover` is false.
pub fn to_typst_with_cover(
    paper: &Paper,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    diagram_svg: DiagramArt<'_>,
    cover: bool,
) -> Markup {
    let mut writer = Writer::new(paper, project, labels, diagram_svg);
    writer.header(paper, project, labels);
    writer.out.push_str(&aesthetic.preamble());
    writer.out.push('\n');
    writer.abstract_next = aesthetic.look == Look::Academic;
    if aesthetic.look == Look::Dither {
        writer.dither(&highlight_of(paper));
    }
    if cover {
        writer.line(&format!("#cover({})", paper.props.cover == Cover::Dark));
    }
    writer.blocks(&paper.blocks);
    Markup {
        source: writer.out,
        files: writer.files,
    }
}

/// Writes blocks of a paper as Typst markup and collects the files they read.
pub(crate) struct Writer<'a> {
    out: String,
    files: Vec<(String, Vec<u8>)>,
    diagrams: usize,
    labels: &'a Labels,
    paper: &'a Paper,
    project: &'a Project,
    index: Index<'a>,
    diagram_svg: DiagramArt<'a>,
    /// Whether the next paragraph, before any heading, is the abstract.
    abstract_next: bool,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(
        paper: &'a Paper,
        project: &'a Project,
        labels: &'a Labels,
        diagram_svg: DiagramArt<'a>,
    ) -> Self {
        Self {
            out: String::new(),
            files: Vec::new(),
            diagrams: 0,
            labels,
            paper,
            project,
            index: Index::new(paper, project),
            diagram_svg,
            abstract_next: false,
        }
    }

    /// Writes `blocks` in order, consecutive list items as one list.
    pub(crate) fn blocks(&mut self, blocks: &[Block]) {
        let mut index = 0;
        while let Some(block) = blocks.get(index) {
            if matches!(block.kind, BlockKind::ListItem { .. }) {
                let run: Vec<&Block> = blocks
                    .get(index..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|b| matches!(b.kind, BlockKind::ListItem { .. }))
                    .collect();
                index += run.len();
                self.list(&run);
            } else {
                self.block(block);
                index += 1;
            }
        }
    }

    /// The markup written so far, leaving the writer empty for more.
    pub(crate) fn take(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    /// Adds a file that the markup reads at `path`.
    pub(crate) fn file(&mut self, path: String, data: Vec<u8>) {
        self.files.push((path, data));
    }

    pub(crate) fn into_files(self) -> Vec<(String, Vec<u8>)> {
        self.files
    }

    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push_str("\n\n");
    }

    fn header(&mut self, paper: &Paper, project: &Project, labels: &Labels) {
        let props = &paper.props;
        let mut tags = Vec::new();
        if !props.code.is_empty() {
            tags.push(string(&props.code));
        }
        if !labels.kind.is_empty() {
            tags.push(string(&labels.kind));
        }
        if !props.version.is_empty() {
            tags.push(string(&props.version));
        }
        let date = if props.date.is_empty() {
            (!labels.date_pattern.is_empty())
                .then(|| format!("datetime.today().display({})", string(&labels.date_pattern)))
        } else {
            Some(string(&props.date))
        };
        tags.extend(date.clone());
        if !labels.status.is_empty() {
            tags.push(string(&labels.status));
        }
        let lets = [
            ("doc-title", string(&paper.name)),
            ("doc-kind", string(&labels.kind)),
            ("doc-author", string(&footer(paper, project, labels))),
            (
                "doc-tags",
                format!(
                    "({}{})",
                    tags.join(", "),
                    if tags.len() == 1 { "," } else { "" }
                ),
            ),
            ("doc-numbered", props.numbering.to_string()),
            ("doc-code", string(&props.code)),
            ("doc-version", string(&props.version)),
            ("doc-date", date.unwrap_or_else(|| string(""))),
            ("doc-status", string(&labels.status)),
            ("doc-highlight", string(&highlight_of(paper))),
            ("doc-project", string(&project.author)),
            ("doc-labels", look_labels(&labels.look, &labels.version)),
            ("doc-logo", self.logo(paper)),
        ];
        for (name, value) in lets {
            self.out.push_str(&format!("#let {name} = {value}\n"));
        }
    }

    /// Adds the Dither look's pictures: `text` as the cover figure and the strip that rules the headings.
    fn dither(&mut self, text: &str) {
        self.files
            .push(("/dither/figure.png".into(), dither::figure_png(text)));
        self.files
            .push(("/dither/strip.png".into(), dither::strip_png()));
    }

    /// The cover's logo as a Typst image, or `none`.
    fn logo(&mut self, paper: &Paper) -> String {
        let Some(picture) = &paper.props.logo else {
            return "none".into();
        };
        let Some(bytes) = picture.bytes() else {
            return "none".into();
        };
        let path = format!("/logo.{}", extension(picture.mime()));
        self.files.push((path.clone(), bytes));
        format!("image({}, height: 20pt)", string(&path))
    }

    fn block(&mut self, block: &Block) {
        let body = match &block.kind {
            BlockKind::Heading { level, text } => {
                self.abstract_next = false;
                let body = if text.text.is_empty() {
                    "#sym.zws".to_string()
                } else {
                    self.rich(text)
                };
                format!(
                    "#heading(level: {})[{body}]<{SECTION_LABEL}{}>",
                    (*level).clamp(1, 6),
                    block.id.0
                )
            }
            BlockKind::Paragraph { text } if text.text.is_empty() => "#par[#sym.zws]".to_string(),
            BlockKind::Paragraph { text } if std::mem::take(&mut self.abstract_next) => {
                format!("#abstract[{}]", self.rich(text))
            }
            BlockKind::Paragraph { text } => self.rich(text),
            BlockKind::ListItem { .. } => return self.list(&[block]),
            BlockKind::Quote { text } => format!("#quote(block: true)[{}]", self.rich(text)),
            BlockKind::Code { lang, text } => {
                let lang = if lang.is_empty() {
                    String::new()
                } else {
                    format!("lang: {}, ", string(lang))
                };
                format!("#raw(block: true, {lang}{})", string(text))
            }
            BlockKind::Divider => "#divider()".to_string(),
            BlockKind::PageBreak => "#pagebreak(weak: true)".to_string(),
            BlockKind::Toc => format!(
                "#outline(title: {}, indent: auto)",
                string(&self.labels.contents)
            ),
            BlockKind::Image { picture, caption } => self.image(block, picture, caption),
            BlockKind::Diagram { model, width, crop } => self.diagram(block, model, *width, crop),
            BlockKind::Dictionary { .. }
            | BlockKind::Ddl { .. }
            | BlockKind::Check { .. }
            | BlockKind::Entities { .. }
            | BlockKind::Adr => self.live(&block.kind),
            BlockKind::Table { rows } => self.table(rows),
        };
        let body = match block.align {
            Align::Start => body,
            Align::Center => format!("#align(center)[{body}]"),
            Align::End => format!("#align(end)[{body}]"),
            Align::Justify => format!("#[#set par(justify: true)\n{body}]"),
        };
        self.line(&format!("{}{body}", mark(block)));
    }

    fn list(&mut self, items: &[&Block]) {
        let mut text = String::new();
        for item in items {
            let BlockKind::ListItem {
                ordered,
                level,
                text: rich_text,
            } = &item.kind
            else {
                continue;
            };
            let indent = "  ".repeat(usize::from(*level).min(8));
            let marker = if *ordered { '+' } else { '-' };
            let content = if rich_text.text.is_empty() {
                "#sym.zws".to_string()
            } else {
                self.rich(rich_text)
            };
            let content = format!("{}{content}", mark(item));
            text.push_str(&format!("{indent}{marker} {content}\n"));
        }
        self.out.push_str(&text);
        self.out.push('\n');
    }

    fn image(&mut self, block: &Block, picture: &Picture, caption: &str) -> String {
        let Some(bytes) = picture.bytes() else {
            return format!("#placeholder({})", string(caption));
        };
        let path = format!("/images/{}.{}", block.id.0, extension(picture.mime()));
        self.files.push((path.clone(), bytes));
        figure(&path, 1.0, caption)
    }

    fn live(&self, kind: &BlockKind) -> String {
        live::resolve(kind, self.paper, self.project, self.labels)
            .map(|parts| live::typst(&parts))
            .unwrap_or_default()
    }

    pub(crate) fn rich(&self, text: &RichText) -> String {
        rich(text, &self.index, self.labels)
    }

    fn table(&self, rows: &[Vec<RichText>]) -> String {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return String::new();
        }
        let cells = |row: &Vec<RichText>| -> Vec<String> {
            (0..columns)
                .map(|i| row.get(i).map(|cell| self.rich(cell)).unwrap_or_default())
                .collect()
        };
        typst_table(columns, rows.iter().map(cells).collect())
    }

    fn diagram(
        &mut self,
        block: &Block,
        model: &ModelId,
        width: f32,
        crop: &DiagramCrop,
    ) -> String {
        if model.0.is_empty() {
            return format!("#placeholder({})", string(&self.labels.empty_diagram));
        }
        let Linked::Found(found) = linked(self.project, model) else {
            return format!(
                "#placeholder({}, height: {REMOVED_DIAGRAM_HEIGHT}pt)",
                string(&self.labels.missing_diagram)
            );
        };
        let label = format!("<{FIGURE_LABEL}{}>", block.id.0);
        let Some(svg) = (self.diagram_svg)(model, crop) else {
            return format!(
                "#placeholder({}){label}",
                string(&self.labels.missing_diagram)
            );
        };
        self.diagrams += 1;
        let path = format!("/diagrams/{}.svg", self.diagrams);
        self.files.push((path.clone(), svg));
        let caption = format!(
            "{} {} — {}",
            self.labels.diagram, self.diagrams, found.diagram.name
        );
        format!("{}{label}", figure(&path, width, &caption))
    }
}

/// The figure the cover leads with: the paper's own, else its code, else its name.
fn highlight_of(paper: &Paper) -> String {
    let props = &paper.props;
    [&props.highlight, &props.code, &paper.name]
        .into_iter()
        .find(|text| !text.trim().is_empty())
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

/// The look's words as a Typst dictionary.
fn look_labels(labels: &LookLabels, version: &str) -> String {
    let words = [
        ("version", &version.to_string()),
        ("from", &labels.from),
        ("to", &labels.to),
        ("subject", &labels.subject),
        ("date", &labels.date),
        ("code", &labels.code),
        ("author", &labels.author),
        ("control", &labels.control),
        ("state", &labels.state),
        ("summary", &labels.summary),
        ("logo", &labels.logo),
        ("page", &labels.page),
        ("of", &labels.of),
    ];
    let entries: Vec<String> = words
        .iter()
        .map(|(key, word)| format!("{key}: {}", string(word)))
        .collect();
    format!("({})", entries.join(", "))
}

/// What the footer of every page but the cover says: the code, version and status the paper gives, or the
/// project's author when it gives none of them.
fn footer(paper: &Paper, project: &Project, labels: &Labels) -> String {
    let props = &paper.props;
    let version = (!props.version.is_empty()).then(|| {
        if labels.version.is_empty() {
            props.version.clone()
        } else {
            format!("{} {}", labels.version, props.version)
        }
    });
    let parts: Vec<String> = [Some(props.code.clone()).filter(|c| !c.is_empty()), version]
        .into_iter()
        .flatten()
        .collect();
    if parts.is_empty() {
        return project.author.clone();
    }
    let mut parts = parts;
    if !labels.status.is_empty() {
        parts.push(labels.status.clone());
    }
    parts.join(" · ")
}

/// The file extension Typst reads an image of type `mime` by.
pub(crate) fn extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "image/bmp" => "bmp",
        _ => "png",
    }
}

/// A marker that records where `block` starts, read back by [`crate::Pages::block_marks`].
fn mark(block: &Block) -> String {
    format!("#metadata({})<{}>", block.id.0, crate::BLOCK_LABEL)
}

fn figure(path: &str, width: f32, caption: &str) -> String {
    let percent = if width.is_finite() {
        (width.clamp(0.05, 1.0) * 100.0).round()
    } else {
        100.0
    };
    let image = format!("image({}, width: {percent}%)", string(path));
    if caption.is_empty() {
        return format!("#figure({image})");
    }
    format!(
        "#figure({image}, caption: {}, numbering: none)",
        string(caption)
    )
}

/// A table of `columns` columns whose first row is the header; each cell is Typst markup.
pub(crate) fn typst_table(columns: usize, rows: Vec<Vec<String>>) -> String {
    let mut parts = Vec::new();
    let mut rows_iter = rows.iter();
    let cells =
        |row: &Vec<String>| -> Vec<String> { row.iter().map(|cell| format!("[{cell}]")).collect() };
    if let Some(head) = rows_iter.next() {
        parts.push(format!("table.header({})", cells(head).join(", ")));
    }
    for row in rows_iter {
        parts.extend(cells(row));
    }
    format!("#table(columns: {columns}, {})", parts.join(", "))
}

/// A Typst string literal holding `text`.
pub(crate) fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                // Writing to a String cannot fail.
                #[allow(clippy::let_underscore_must_use)]
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The color a link to nothing is underlined in.
const BROKEN_LINK: &str = "#B42318";

/// Markup for styled text: each run a string literal, wrapped in the calls its look needs. A link to a heading or
/// a figure becomes an underlined Typst link; one to another document is underlined without a jump, because a PDF
/// cannot link to another PDF; one to nothing has a dashed red underline.
fn rich(text: &RichText, index: &Index, labels: &Labels) -> String {
    let found = links::find(&text.text);
    let mut out = String::new();
    for (start, run, span) in runs_at(text) {
        for piece in links::pieces(start, run, &found) {
            let Some((shown, resolved)) = index.display(piece, labels) else {
                continue;
            };
            let mut markup = format!("#{}", string(&shown));
            if let Some(span) = span {
                markup = styled(markup, span);
            }
            let broken = matches!(piece, Piece::Label(..)) && resolved.is_none();
            match resolved.map(destination) {
                Some(Some(label)) => {
                    out.push_str(&format!("#underline(link(<{label}>)[{markup}])"))
                }
                Some(None) => out.push_str(&format!("#underline[{markup}]")),
                None if broken => out.push_str(&format!(
                    "#underline(stroke: (paint: rgb(\"{BROKEN_LINK}\"), dash: \"dashed\"))[{markup}]"
                )),
                None => out.push_str(&markup),
            }
        }
    }
    out
}

fn destination(resolved: Resolved) -> Option<String> {
    match resolved {
        Resolved::Heading { block, .. } => Some(format!("{SECTION_LABEL}{}", block.0)),
        Resolved::Figure { block, .. } => Some(format!("{FIGURE_LABEL}{}", block.0)),
        Resolved::Document { .. } => None,
    }
}

fn styled(piece: String, span: &Span) -> String {
    let mut args = Vec::new();
    match span.bold {
        Some(true) => args.push("weight: \"semibold\"".to_string()),
        Some(false) => args.push("weight: \"regular\"".to_string()),
        None => {}
    }
    match span.italic {
        Some(true) => args.push("style: \"italic\"".to_string()),
        Some(false) => args.push("style: \"normal\"".to_string()),
        None => {}
    }
    if let Some(color) = span.color {
        args.push(format!("fill: {}", rgb(color)));
    }
    let mut piece = if args.is_empty() {
        piece
    } else {
        format!("#text({})[{piece}]", args.join(", "))
    };
    if span.underline == Some(true) {
        piece = format!("#underline[{piece}]");
    }
    if span.strike == Some(true) {
        piece = format!("#strike[{piece}]");
    }
    if let Some(color) = span.highlight {
        piece = format!("#highlight(fill: {})[{piece}]", rgb(color));
    }
    piece
}

fn rgb(color: Color) -> String {
    format!("rgb({}, {}, {}, {})", color.0, color.1, color.2, color.3)
}

/// The text cut at span edges, each run with the span over it. Spans that overlap or fall off the text are ignored.
pub(crate) fn runs(text: &RichText) -> Vec<(&str, Option<&Span>)> {
    runs_at(text)
        .into_iter()
        .map(|(_, run, span)| (run, span))
        .collect()
}

/// [`runs`] with the byte offset each run starts at.
pub(crate) fn runs_at(text: &RichText) -> Vec<(usize, &str, Option<&Span>)> {
    let mut spans: Vec<&Span> = text
        .spans
        .iter()
        .filter(|s| s.start < s.end && text.text.get(s.start..s.end).is_some())
        .collect();
    spans.sort_by_key(|s| s.start);
    let mut out = Vec::new();
    let mut at = 0;
    for span in spans {
        if span.start < at {
            continue;
        }
        if let Some(plain) = text.text.get(at..span.start).filter(|p| !p.is_empty()) {
            out.push((at, plain, None));
        }
        if let Some(styled) = text.text.get(span.start..span.end) {
            out.push((span.start, styled, Some(span)));
        }
        at = span.end;
    }
    if let Some(rest) = text.text.get(at..).filter(|r| !r.is_empty()) {
        out.push((at, rest, None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::model::{Flag, Mark};

    #[test]
    fn the_footer_reads_code_version_and_status_or_falls_back_to_the_author() {
        let mut project = Project::new("p");
        project.author = "Equipe".into();
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        let labels = Labels {
            version: "versão".into(),
            status: "Em revisão".into(),
            ..Labels::default()
        };
        assert_eq!(footer(&paper, &project, &labels), "Equipe");
        paper.props.code = "DOC-ARQ-014".into();
        paper.props.version = "1.3".into();
        assert_eq!(
            footer(&paper, &project, &labels),
            "DOC-ARQ-014 · versão 1.3 · Em revisão"
        );
    }

    #[test]
    fn strings_escape_quotes_backslashes_and_newlines() {
        assert_eq!(string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
        assert_eq!(string("x\ny"), r#""x\ny""#);
    }

    #[test]
    fn runs_cut_the_text_at_span_edges() {
        let mut text = RichText::new("one two three");
        text.mark(4..7, Mark::Set(Flag::Bold, true));
        let runs: Vec<_> = runs(&text)
            .into_iter()
            .map(|(t, s)| (t, s.is_some()))
            .collect();
        assert_eq!(
            runs,
            vec![("one ", false), ("two", true), (" three", false)]
        );
    }

    #[test]
    fn styled_runs_nest_their_calls() {
        let mut text = RichText::new("x");
        text.mark(0..1, Mark::Set(Flag::Underline, true));
        text.mark(0..1, Mark::Set(Flag::Italic, true));
        text.mark(0..1, Mark::Highlight(Some(Color(255, 240, 0, 255))));
        let project = Project::new("p");
        let paper = Paper::new(ModelId("m1".into()), "doc");
        assert_eq!(
            rich(&text, &Index::new(&paper, &project), &Labels::default()),
            "#highlight(fill: rgb(255, 240, 0, 255))[#underline[#text(style: \"italic\")[#\"x\"]]]"
        );
    }
}

//! A presentation as a PDF through Typst ([`slides_typst`], one page per slide) and as a PowerPoint file
//! ([`slides_pptx`]). Both lay the slides out with [`place`], so their regions match the screen's, and both draw
//! each slide in its final state: every reveal step shown.
//!
//! The PowerPoint file keeps titles, text, lists, quotes, code and the tables' text as editable text boxes; images
//! and diagram blocks inside the text are left out, and a table becomes one line per row. A linked diagram is the
//! PNG the caller draws, or, without one, the diagram's own shapes and connectors, editable.

use cardinal_core::model::{RichText, Span};
use cardinal_core::paper::{Block, BlockId, BlockKind, Paper};
use cardinal_core::presentation::place::{fit, place, DiagramSlot, Placed};
use cardinal_core::presentation::{DiagramCrop, Presentation, Transition};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Color, Point, Rect};
use cardinal_office::docx::{Image, Run};
use cardinal_office::pptx::{self, Anchor, Bullet, Deck, DeckSlide, Item, Paragraph, TextBox};
use cardinal_office::Scene;

use crate::aesthetic::hex;
use crate::links::{self, Index};
use crate::markup::{runs_at, string, Writer};
use crate::{live, Aesthetic, Labels, Markup};

/// Points per pixel at 96 pixels to the inch.
pub const POINTS: f32 = 0.75;
/// Type sizes on a slide, in points.
pub const BODY: f32 = 20.0;
pub const SMALL: f32 = 12.0;
pub const HEADINGS: [f32; 3] = [32.0, 26.0, 22.0];
pub const TITLE: f32 = 36.0;
pub const LARGE_TITLE: f32 = 60.0;
/// Space between a large title and the guide line under it, in pixels.
pub const RULE_GAP: f32 = 12.0;
/// Block ids of slide `n` are moved up by `n × BLOCK_SPACE` so the blocks of every slide can share one paper.
const BLOCK_SPACE: u32 = 10_000;

/// Draws the diagram of a slide, cut to its crop, or `None` when it cannot.
pub type DiagramArt<'a> = &'a dyn Fn(&ModelId, &DiagramCrop) -> Option<Vec<u8>>;

/// Turns `presentation` into Typst markup, one page per slide at its aspect, styled by `aesthetic`. A slide's
/// diagram is drawn from the SVG `diagram_svg` returns; diagram blocks in the text from `block_svg`, as in a paper.
/// `date` is the footer's date.
pub fn slides_typst(
    presentation: &Presentation,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    date: &str,
    diagram_svg: DiagramArt<'_>,
    block_svg: DiagramArt<'_>,
) -> Markup {
    let paper = joined(presentation);
    let mut writer = Writer::new(&paper, project, labels, block_svg);
    let mut source = preamble(presentation, aesthetic);
    for index in 0..presentation.slides.len() {
        let Some(placed) = place(project, presentation, index, date) else {
            continue;
        };
        source.push_str("#page[\n");
        if let Some(title) = &placed.title {
            source.push_str(&typst_title(&writer, title.bounds, title.text, title.large));
        }
        for column in &placed.columns {
            writer.blocks(&moved(column.blocks, index));
            let body = writer.take();
            source.push_str(&format!("{}[\n{body}])\n", region(column.bounds)));
        }
        if let Some(diagram) = &placed.diagram {
            let path = format!("/slides/{}.svg", index + 1);
            let art = match diagram.slot {
                DiagramSlot::Shown { model, crop } => diagram_svg(&model.id, &crop),
                DiagramSlot::Missing | DiagramSlot::Empty => None,
            };
            let content = match (art, diagram.slot) {
                (Some(svg), _) => {
                    writer.file(path.clone(), svg);
                    format!(
                        "#align(center + horizon, image({}, width: 100%, height: 100%, fit: \"contain\"))",
                        string(&path)
                    )
                }
                (None, DiagramSlot::Empty) => slot_placeholder(&labels.empty_diagram),
                (None, _) => slot_placeholder(&labels.missing_diagram),
            };
            source.push_str(&format!("{}[{content}])\n", region(diagram.bounds)));
        }
        if let Some(footer) = &placed.footer {
            let bounds = footer.bounds;
            source.push_str(&format!(
                "{}[#line(length: 100%, stroke: hairline + rule)\n#v(4pt)\n#set text(font: mono-font, size: small-size, fill: muted)\n#grid(columns: (1fr, auto), upper({}), {})])\n",
                region(bounds),
                string(&footer.text),
                string(&footer.number)
            ));
        }
        source.push_str("]\n\n");
    }
    Markup {
        source,
        files: writer.into_files(),
        ..Markup::default()
    }
}

/// The bindings the shared style reads, the aesthetic at slide sizes, and the page at the slides' size.
fn preamble(presentation: &Presentation, aesthetic: &Aesthetic) -> String {
    let mut look = aesthetic.clone();
    let scale = &mut look.scale;
    scale.body = BODY;
    scale.small = SMALL;
    [scale.h1, scale.h2, scale.h3] = HEADINGS;
    scale.title = LARGE_TITLE;
    let mut out = String::new();
    for (name, value) in [
        ("doc-title", string(&presentation.name)),
        ("doc-kind", string("")),
        ("doc-author", string("")),
        ("doc-tags", "()".to_string()),
        ("doc-tag-keys", "()".to_string()),
        ("doc-numbered", "false".to_string()),
        ("doc-logo", "none".to_string()),
    ] {
        out.push_str(&format!("#let {name} = {value}\n"));
    }
    out.push_str(&look.preamble());
    let (width, height) = presentation.props.aspect.size();
    out.push_str(&format!(
        "\n#set page(width: {}pt, height: {}pt, margin: 0pt, header: none, footer: none)\n\n",
        width * POINTS,
        height * POINTS
    ));
    out
}

/// A block placed at `bounds`, ready for its content in brackets.
fn region(bounds: Rect) -> String {
    format!(
        "#place(top + left, dx: {}pt, dy: {}pt, block(width: {}pt, height: {}pt)",
        bounds.x * POINTS,
        bounds.y * POINTS,
        bounds.w * POINTS,
        bounds.h * POINTS,
    )
}

fn typst_title(writer: &Writer, bounds: Rect, text: &RichText, large: bool) -> String {
    let (font, size) = if large {
        ("display-font", LARGE_TITLE)
    } else {
        ("heading-font", TITLE)
    };
    let mut out = format!(
        "{}[#align(bottom, text(font: {font}, weight: \"semibold\", size: {size}pt, tracking: -0.02em, bottom-edge: \"descender\")[{}])])\n",
        region(bounds),
        writer.rich(text)
    );
    if large {
        for y in [bounds.y, bounds.bottom() + RULE_GAP] {
            let rule = Rect::new(bounds.x, y, bounds.w, 1.0);
            out.push_str(&format!(
                "{}[#line(length: 100%, stroke: hairline + rule)])\n",
                region(rule)
            ));
        }
    }
    out
}

fn slot_placeholder(label: &str) -> String {
    format!(
        "#block(width: 100%, height: 100%, stroke: (paint: rule, thickness: hairline, dash: \"dashed\"), align(center + horizon, text(font: mono-font, size: small-size, fill: muted, upper({}))))",
        string(label)
    )
}

/// Every slide's blocks in one paper, their ids moved apart by slide, so links and labels stay unique.
fn joined(presentation: &Presentation) -> Paper {
    let mut paper = Paper::new(presentation.id.clone(), presentation.name.clone());
    for (index, slide) in presentation.slides.iter().enumerate() {
        paper.blocks.extend(moved(&slide.body, index));
        paper.blocks.extend(moved(&slide.aside, index));
    }
    paper
}

fn moved(blocks: &[Block], slide: usize) -> Vec<Block> {
    let base = u32::try_from(slide + 1)
        .unwrap_or(u32::MAX)
        .saturating_mul(BLOCK_SPACE);
    blocks
        .iter()
        .map(|block| {
            let mut block = block.clone();
            block.id = BlockId(base.saturating_add(block.id.0));
            block
        })
        .collect()
}

/// Turns `presentation` into the bytes of a `.pptx` file styled by `aesthetic`. A slide's diagram is the PNG or
/// JPEG `diagram_png` returns, or its editable shapes when it returns nothing. A slide without its own transition
/// gets `transition`, the presenter's camera setting.
pub fn slides_pptx(
    presentation: &Presentation,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    date: &str,
    transition: Transition,
    diagram_png: DiagramArt<'_>,
) -> Vec<u8> {
    let paper = joined(presentation);
    let builder = Builder {
        look: Look::of(aesthetic),
        labels,
        paper: &paper,
        project,
        index: Index::new(&paper, project),
        diagram_png,
    };
    let (width, height) = presentation.props.aspect.size();
    let slides = presentation
        .slides
        .iter()
        .enumerate()
        .filter_map(|(index, slide)| {
            let placed = place(project, presentation, index, date)?;
            Some(DeckSlide {
                items: builder.items(&placed, index),
                notes: slide.notes.clone(),
                transition: match slide.transition.unwrap_or(transition) {
                    Transition::Smooth { ms } => pptx::Transition::Fade { ms },
                    Transition::Cut => pptx::Transition::Cut,
                },
            })
        })
        .collect();
    pptx::write_deck(&Deck {
        title: presentation.name.clone(),
        width,
        height,
        background: builder.look.paper,
        slides,
    })
}

/// The aesthetic's fonts and colours.
struct Look {
    body: String,
    heading: String,
    display: String,
    mono: String,
    ink: Color,
    muted: Color,
    rule: Color,
    paper: Color,
}

impl Look {
    fn of(aesthetic: &Aesthetic) -> Self {
        let color = |text: &str| {
            let (r, g, b) = hex(text).unwrap_or((0, 0, 0));
            Color(r, g, b, 255)
        };
        let (fonts, colors) = (&aesthetic.fonts, &aesthetic.colors);
        Self {
            body: fonts.body.clone(),
            heading: fonts.heading.clone(),
            display: fonts.display.clone(),
            mono: fonts.mono.clone(),
            ink: color(&colors.ink),
            muted: color(&colors.muted),
            rule: color(&colors.rule),
            paper: color(&colors.paper),
        }
    }
}

struct Builder<'a> {
    look: Look,
    labels: &'a Labels,
    paper: &'a Paper,
    project: &'a Project,
    index: Index<'a>,
    diagram_png: DiagramArt<'a>,
}

impl Builder<'_> {
    fn items(&self, placed: &Placed, slide: usize) -> Vec<Item> {
        let look = &self.look;
        let mut items = Vec::new();
        if let Some(title) = &placed.title {
            let (font, size) = if title.large {
                (&look.display, LARGE_TITLE)
            } else {
                (&look.heading, TITLE)
            };
            let mut paragraph = self.paragraph(font, size, look.ink);
            paragraph.bold = true;
            paragraph.runs = self.runs(title.text);
            items.push(Item::Text(TextBox {
                bounds: title.bounds,
                paragraphs: vec![paragraph],
                anchor: Anchor::Bottom,
                frame: None,
            }));
            if title.large {
                for y in [title.bounds.y, title.bounds.bottom() + RULE_GAP] {
                    items.push(self.rule(title.bounds.x, title.bounds.right(), y));
                }
            }
        }
        for column in &placed.columns {
            let blocks = moved(column.blocks, slide);
            items.push(Item::Text(TextBox {
                bounds: column.bounds,
                paragraphs: blocks.iter().flat_map(|b| self.block(b)).collect(),
                anchor: Anchor::Top,
                frame: None,
            }));
        }
        if let Some(diagram) = &placed.diagram {
            items.push(self.diagram(diagram.bounds, diagram.slot));
        }
        if let Some(footer) = &placed.footer {
            let bounds = footer.bounds;
            items.push(self.rule(bounds.x, bounds.right(), bounds.y));
            let text = Rect::new(bounds.x, bounds.y + 6.0, bounds.w, bounds.h - 6.0);
            for (content, align) in [
                (
                    footer.text.to_uppercase(),
                    cardinal_core::paper::Align::Start,
                ),
                (footer.number.clone(), cardinal_core::paper::Align::End),
            ] {
                let mut paragraph = self.paragraph(&look.mono, SMALL, look.muted);
                paragraph.runs = vec![Run::plain(content)];
                paragraph.align = align;
                items.push(Item::Text(TextBox {
                    bounds: text,
                    paragraphs: vec![paragraph],
                    anchor: Anchor::Top,
                    frame: None,
                }));
            }
        }
        items
    }

    fn rule(&self, from: f32, to: f32, y: f32) -> Item {
        Item::Rule {
            from: Point::new(from, y),
            to: Point::new(to, y),
            color: self.look.rule,
            width: 1.0,
        }
    }

    fn diagram(&self, bounds: Rect, slot: DiagramSlot) -> Item {
        let DiagramSlot::Shown { model, crop } = slot else {
            let label = match slot {
                DiagramSlot::Empty => &self.labels.empty_diagram,
                _ => &self.labels.missing_diagram,
            };
            let mut paragraph = self.paragraph(&self.look.mono, SMALL, self.look.muted);
            paragraph.runs = vec![Run::plain(label.to_uppercase())];
            paragraph.align = cardinal_core::paper::Align::Center;
            return Item::Text(TextBox {
                bounds,
                paragraphs: vec![paragraph],
                anchor: Anchor::Middle,
                frame: Some(self.look.rule),
            });
        };
        if let Some(image) = (self.diagram_png)(&model.id, &crop).and_then(Image::from_bytes) {
            let content = Rect::new(0.0, 0.0, image.width as f32, image.height as f32);
            return Item::Picture {
                bounds: fit(content, bounds),
                image,
            };
        }
        let scene = match crop {
            DiagramCrop::Whole => Scene::of(&model.diagram),
            DiagramCrop::Area(area) => Scene::of_area(&model.diagram, area),
        };
        Item::Shapes(scene.fitted(bounds))
    }

    fn paragraph(&self, font: &str, size: f32, color: Color) -> Paragraph {
        Paragraph {
            runs: Vec::new(),
            font: font.to_string(),
            size,
            color,
            bold: false,
            italic: false,
            align: cardinal_core::paper::Align::Start,
            bullet: None,
            level: 0,
            space_after: size * 0.5,
        }
    }

    fn block(&self, block: &Block) -> Vec<Paragraph> {
        let look = &self.look;
        let text = |font: &str, size: f32, color: Color, rich: &RichText| {
            let mut paragraph = self.paragraph(font, size, color);
            paragraph.runs = self.runs(rich);
            paragraph.align = block.align;
            paragraph
        };
        match &block.kind {
            BlockKind::Heading { level, text: rich } => {
                let size = HEADINGS
                    .get(usize::from(level.saturating_sub(1)))
                    .copied()
                    .unwrap_or(BODY);
                let mut paragraph = text(&look.heading, size, look.ink, rich);
                paragraph.bold = true;
                vec![paragraph]
            }
            BlockKind::Paragraph { text: rich } => vec![text(&look.body, BODY, look.ink, rich)],
            BlockKind::ListItem {
                ordered,
                level,
                text: rich,
            } => {
                let mut paragraph = text(&look.body, BODY, look.ink, rich);
                paragraph.bullet = Some(if *ordered {
                    Bullet::Number
                } else {
                    Bullet::Dash
                });
                paragraph.level = *level;
                paragraph.space_after = BODY * 0.3;
                vec![paragraph]
            }
            BlockKind::Quote { text: rich } => {
                let mut paragraph = text(&look.body, HEADINGS[2], look.muted, rich);
                paragraph.italic = true;
                vec![paragraph]
            }
            BlockKind::Code { text: code, .. } => {
                let mut paragraph = self.paragraph(&look.mono, SMALL + 2.0, look.ink);
                paragraph.runs = vec![Run::plain(code.clone())];
                vec![paragraph]
            }
            BlockKind::Table { rows } => rows
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    let cells: Vec<String> = row
                        .iter()
                        .map(|cell| links::plain_text(&cell.text))
                        .collect();
                    let mut paragraph = self.paragraph(&look.body, BODY, look.ink);
                    paragraph.bold = i == 0;
                    paragraph.runs = vec![Run::plain(cells.join("  ·  "))];
                    paragraph
                })
                .collect(),
            BlockKind::Dictionary { .. }
            | BlockKind::Ddl { .. }
            | BlockKind::Check { .. }
            | BlockKind::Entities { .. }
            | BlockKind::Adr => self.live(&block.kind),
            BlockKind::Divider
            | BlockKind::PageBreak
            | BlockKind::Toc
            | BlockKind::Image { .. }
            | BlockKind::Diagram { .. } => Vec::new(),
        }
    }

    fn live(&self, kind: &BlockKind) -> Vec<Paragraph> {
        let look = &self.look;
        let parts = live::resolve(kind, self.paper, self.project, self.labels).unwrap_or_default();
        let line = |font: &str, size: f32, color: Color, content: String, bold: bool| {
            let mut paragraph = self.paragraph(font, size, color);
            paragraph.runs = vec![Run::plain(content)];
            paragraph.bold = bold;
            paragraph
        };
        parts
            .into_iter()
            .flat_map(|part| match part {
                live::Part::Placeholder(label) => {
                    vec![line(&look.mono, SMALL, look.muted, label, false)]
                }
                live::Part::Title(content) => vec![line(&look.body, BODY, look.ink, content, true)],
                live::Part::Text(content) => vec![line(&look.body, BODY, look.ink, content, false)],
                live::Part::Table { header, rows } => std::iter::once((header, true))
                    .chain(rows.into_iter().map(|row| (row, false)))
                    .map(|(row, bold)| line(&look.body, BODY, look.ink, row.join("  ·  "), bold))
                    .collect(),
                live::Part::Code { text, .. } => {
                    vec![line(&look.mono, SMALL + 2.0, look.ink, text, false)]
                }
            })
            .collect()
    }

    /// The styled runs of `text`, each link shown by its label.
    fn runs(&self, text: &RichText) -> Vec<Run> {
        let found = links::find(&text.text);
        let mut out = Vec::new();
        for (start, run, span) in runs_at(text) {
            for piece in links::pieces(start, run, &found) {
                let Some((shown, _)) = self.index.display(piece, self.labels) else {
                    continue;
                };
                let mut styled = span.map(styled).unwrap_or_default();
                styled.text = shown;
                out.push(styled);
            }
        }
        out
    }
}

fn styled(span: &Span) -> Run {
    Run {
        bold: span.bold == Some(true),
        italic: span.italic == Some(true),
        underline: span.underline == Some(true),
        strike: span.strike == Some(true),
        color: span.color,
        highlight: span.highlight,
        ..Run::default()
    }
}

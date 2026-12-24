//! A paper as a Word document: the aesthetic's fonts, sizes and colours as Word styles, headings as `Heading 1` to
//! `Heading 3`, diagrams as embedded PNG pictures and the paper's links as bookmarks and internal hyperlinks. A link
//! to another document is only its text, as in the PDF.

use cardinal_core::model::{RichText, Span, NOTE_EDGE};
use cardinal_core::paper::{Block, BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::Color;
use cardinal_office::docx::{self, Caption, Image, Page, Run, Theme};

use crate::aesthetic::hex;
use crate::html::cover_tags;
use crate::links::{self, Index, Resolved};
use crate::markup::runs_at;
use crate::raster::{raster, Raster};
use crate::slides::DiagramArt;
use crate::{live, Aesthetic, Labels};

mod running;

/// Millimetres of the paper sizes Typst names that a Word page can take.
const PAPER_SIZES: &[(&str, f32, f32)] = &[
    ("a3", 297.0, 420.0),
    ("a4", 210.0, 297.0),
    ("a5", 148.0, 210.0),
    ("us-letter", 215.9, 279.4),
    ("us-legal", 215.9, 355.6),
];

/// Turns `paper` into the bytes of a `.docx` file styled by `aesthetic`. Diagram blocks are embedded as the PNG
/// that `diagram_png` returns for their model; a diagram it cannot draw, or whose bytes are not a PNG or JPEG, is
/// left as a placeholder under its caption, as is a picture that cannot be decoded.
pub fn to_docx(
    paper: &Paper,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    diagram_png: DiagramArt<'_>,
) -> Vec<u8> {
    let writer = Writer {
        paper,
        project,
        labels,
        index: Index::new(paper, project),
        diagram_png,
    };
    let mut blocks = vec![docx::Block::Cover {
        tags: cover_tags(paper, labels)
            .into_iter()
            .map(str::to_string)
            .collect(),
        title: paper.name.clone(),
    }];
    for block in &paper.blocks {
        blocks.extend(writer.block(block));
    }
    docx::write(&docx::Document {
        title: paper.name.clone(),
        theme: theme(aesthetic),
        page: page(aesthetic),
        running: running::running(paper, project, aesthetic, labels),
        blocks,
    })
}

fn color(text: &str) -> Color {
    let (r, g, b) = hex(text).unwrap_or((0, 0, 0));
    Color(r, g, b, 255)
}

fn theme(aesthetic: &Aesthetic) -> Theme {
    let (fonts, scale, colors) = (&aesthetic.fonts, &aesthetic.scale, &aesthetic.colors);
    Theme {
        body_font: fonts.body.clone(),
        heading_font: fonts.heading.clone(),
        display_font: fonts.display.clone(),
        mono_font: fonts.mono.clone(),
        body_size: scale.body,
        small_size: scale.small,
        heading_sizes: [scale.h1, scale.h2, scale.h3],
        title_size: scale.title,
        leading: scale.leading,
        ink: color(&colors.ink),
        muted: color(&colors.muted),
        rule: color(&colors.rule),
        fill: color(&colors.fill),
        hairline: aesthetic.rules.hairline,
    }
}

fn page(aesthetic: &Aesthetic) -> Page {
    let setup = &aesthetic.page;
    let (width, height) = PAPER_SIZES
        .iter()
        .find(|(name, _, _)| *name == setup.paper)
        .map_or((210.0, 297.0), |(_, width, height)| (*width, *height));
    Page {
        width,
        height,
        margin_top: setup.margin_top,
        margin_bottom: setup.margin_bottom,
        margin_left: setup.margin_left,
        margin_right: setup.margin_right,
    }
}

struct Writer<'a> {
    paper: &'a Paper,
    project: &'a Project,
    labels: &'a Labels,
    index: Index<'a>,
    diagram_png: DiagramArt<'a>,
}

/// `hue` at a tenth over white paper, as a Word shading takes no transparency.
fn tint(hue: Color) -> Color {
    let mix = |channel: u8| {
        let lost = (255 - u16::from(channel)) / 10;
        255 - u8::try_from(lost).unwrap_or_default()
    };
    Color(mix(hue.0), mix(hue.1), mix(hue.2), 255)
}

impl Writer<'_> {
    fn block(&self, block: &Block) -> Vec<docx::Block> {
        let align = block.align;
        match &block.kind {
            BlockKind::Heading { level, text } => vec![docx::Block::Heading {
                level: *level,
                runs: self.runs(text),
                bookmark: self
                    .index
                    .slug_of(block.id)
                    .map(|_| section_bookmark(block.id)),
            }],
            BlockKind::Paragraph { text } => vec![docx::Block::Paragraph {
                runs: self.runs(text),
                align,
            }],
            BlockKind::ListItem {
                ordered,
                level,
                text,
            } => vec![docx::Block::ListItem {
                ordered: *ordered,
                level: *level,
                runs: self.runs(text),
            }],
            BlockKind::Quote { text } => vec![docx::Block::Quote {
                runs: self.runs(text),
                align,
            }],
            BlockKind::Callout { tone, text } => vec![docx::Block::Callout {
                label: self.labels.callout.of(*tone).to_string(),
                fill: tint(tone.hue()),
                runs: self.runs(text),
                align,
            }],
            BlockKind::Code { text, .. } => vec![docx::Block::Code(text.clone())],
            BlockKind::Divider => vec![docx::Block::Divider],
            BlockKind::PageBreak => vec![docx::Block::PageBreak],
            BlockKind::Toc => vec![docx::Block::Toc {
                title: self.labels.contents.clone(),
            }],
            BlockKind::Image { picture, caption } => {
                let (image, svg) = match raster(picture) {
                    Some(Raster { image, svg }) => (Some(image), svg),
                    None => (None, None),
                };
                vec![docx::Block::Figure {
                    image,
                    svg,
                    missing: caption.clone(),
                    width: 1.0,
                    caption: (!caption.is_empty()).then(|| Caption {
                        label: String::new(),
                        number: None,
                        text: caption.clone(),
                    }),
                    bookmark: None,
                }]
            }
            BlockKind::Diagram { model, width, crop } => self.diagram(block, model, *width, crop),
            BlockKind::Dictionary { .. }
            | BlockKind::Ddl { .. }
            | BlockKind::Check { .. }
            | BlockKind::Entities { .. }
            | BlockKind::Adr => self.live(&block.kind),
            BlockKind::Table { rows } => vec![docx::Block::Table {
                rows: rows
                    .iter()
                    .map(|row| row.iter().map(|cell| self.runs(cell)).collect())
                    .collect(),
            }],
        }
    }

    fn diagram(
        &self,
        block: &Block,
        model: &ModelId,
        width: f32,
        crop: &DiagramCrop,
    ) -> Vec<docx::Block> {
        if model.0.is_empty() {
            return vec![docx::Block::Placeholder(self.labels.empty_diagram.clone())];
        }
        let Some((number, name)) = self.paper.diagram_caption(self.project, block.id) else {
            return vec![docx::Block::Placeholder(
                self.labels.missing_diagram.clone(),
            )];
        };
        vec![docx::Block::Figure {
            image: (self.diagram_png)(model, crop)
                .and_then(Image::from_bytes)
                .map(|image| Image {
                    alt: crate::alt_of(self.project, model),
                    ..image
                }),
            svg: None,
            missing: self.labels.missing_diagram.clone(),
            width,
            caption: Some(Caption {
                label: self.labels.diagram.clone(),
                number: Some(number),
                text: name.to_string(),
            }),
            bookmark: Some(figure_bookmark(block.id)),
        }]
    }

    fn live(&self, kind: &BlockKind) -> Vec<docx::Block> {
        let parts = live::resolve(kind, self.paper, self.project, self.labels).unwrap_or_default();
        parts
            .into_iter()
            .map(|part| match part {
                live::Part::Placeholder(label) => docx::Block::Placeholder(label),
                live::Part::Title(text) => docx::Block::PartTitle(text),
                live::Part::Text(text) => docx::Block::Paragraph {
                    runs: vec![Run::plain(text)],
                    align: Default::default(),
                },
                live::Part::Table { header, rows } => docx::Block::Table {
                    rows: std::iter::once(header)
                        .chain(rows)
                        .map(|row| row.into_iter().map(|cell| vec![Run::plain(cell)]).collect())
                        .collect(),
                },
                live::Part::Code { text, .. } => docx::Block::Code(text),
            })
            .collect()
    }

    fn runs(&self, text: &RichText) -> Vec<Run> {
        let found = links::find(&text.text);
        let notes = text.notes();
        let mut out: Vec<Run> = Vec::new();
        let mut open: Option<usize> = None;
        for (start, run, span) in runs_at(text) {
            let note = notes.iter().position(|note| {
                note.full.start <= start && start < note.body.end.max(note.body.start)
            });
            if note.is_some() && open != note {
                out.push(Run {
                    footnote: Some(Vec::new()),
                    ..Run::default()
                });
            }
            open = note;
            for piece in links::pieces(start, run, &found) {
                let Some((shown, resolved)) = self.index.display(piece, self.labels) else {
                    continue;
                };
                let shown = shown.replace(NOTE_EDGE, "");
                if shown.is_empty() {
                    continue;
                }
                let mut run = span.map(styled).unwrap_or_default();
                run.text = shown;
                run.anchor = resolved.and_then(anchor);
                match out.last_mut().and_then(|last| last.footnote.as_mut()) {
                    Some(body) if open.is_some() => body.push(run),
                    _ => out.push(run),
                }
            }
        }
        out
    }
}

pub(crate) fn styled(span: &Span) -> Run {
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

fn anchor(resolved: Resolved) -> Option<String> {
    match resolved {
        Resolved::Heading { block, .. } => Some(section_bookmark(block)),
        Resolved::Figure { block, .. } => Some(figure_bookmark(block)),
        Resolved::Document { .. } => None,
    }
}

fn section_bookmark(block: BlockId) -> String {
    format!("sec_{}", block.0)
}

fn figure_bookmark(block: BlockId) -> String {
    format!("fig_{}", block.0)
}

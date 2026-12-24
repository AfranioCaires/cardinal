//! A paper as one self-contained HTML page: the aesthetic's tokens as inline CSS, diagrams as inline SVG, headings
//! with ids and the paper's links as anchors. A link to another document is only its text, as in the PDF.

use std::cell::RefCell;

use cardinal_core::codec::escape_html;
use cardinal_core::model::{RichText, Span, NOTE_EDGE};
use cardinal_core::paper::{Align, Block, BlockKind, Cover, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::Color;

use crate::links::{self, Index, Resolved};
use crate::markup::runs_at;
use crate::slides::DiagramArt;
use crate::{live, Aesthetic, Labels};

/// Turns `paper` into an HTML page styled by `aesthetic`. Diagram blocks are drawn from the SVG that `diagram_svg`
/// returns for their model; all text is escaped.
pub fn to_html(
    paper: &Paper,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
    diagram_svg: DiagramArt<'_>,
) -> String {
    let writer = Writer {
        paper,
        project,
        labels,
        index: Index::new(paper, project),
        diagram_svg,
        notes: RefCell::default(),
    };
    let mut body = writer.header();
    let mut at = 0;
    while let Some(block) = paper.blocks.get(at) {
        let run: Vec<&Block> = paper
            .blocks
            .get(at..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| matches!(b.kind, BlockKind::ListItem { .. }))
            .collect();
        if run.is_empty() {
            body.push_str(&writer.block(block));
            at += 1;
        } else {
            body.push_str(&writer.list(&run));
            at += run.len();
        }
        body.push('\n');
    }
    body.push_str(&writer.footnotes());
    let dark = paper.props.cover == Cover::Dark;
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n<style>\n{}</style>\n</head>\n\
         <body><main class=\"paper{}\">\n{body}</main></body>\n</html>\n",
        escape_html(&paper.name),
        css(aesthetic),
        if dark { " dark" } else { "" }
    )
}

struct Writer<'a> {
    paper: &'a Paper,
    project: &'a Project,
    labels: &'a Labels,
    index: Index<'a>,
    diagram_svg: DiagramArt<'a>,
    /// The HTML of the footnotes written so far, in order.
    notes: RefCell<Vec<String>>,
}

impl Writer<'_> {
    fn header(&self) -> String {
        let tags = cover_tags(self.paper, self.labels);
        let tags: String = tags
            .iter()
            .map(|tag| format!("<span>{}</span>", escape_html(tag)))
            .collect();
        format!(
            "<header class=\"cover\"><p class=\"tags\">{tags}</p><p class=\"title\">{}</p></header>\n",
            escape_html(&self.paper.name)
        )
    }

    fn block(&self, block: &Block) -> String {
        let body = match &block.kind {
            BlockKind::Heading { level, text } => self.heading(*level, block, text),
            BlockKind::Paragraph { text } if text.text.is_empty() => "<p><br></p>".to_string(),
            BlockKind::Paragraph { text } => format!("<p>{}</p>", self.inline(text)),
            BlockKind::ListItem { .. } => self.list(&[block]),
            BlockKind::Quote { text } => {
                format!("<blockquote><p>{}</p></blockquote>", self.inline(text))
            }
            BlockKind::Callout { tone, text } => {
                let hue = tone.hue();
                format!(
                    "<aside class=\"callout\" style=\"--tone: #{:02x}{:02x}{:02x}\">\
                     <p class=\"callout-label\">{}</p><p>{}</p></aside>",
                    hue.0,
                    hue.1,
                    hue.2,
                    escape_html(self.labels.callout.of(*tone)),
                    self.inline(text)
                )
            }
            BlockKind::Code { lang, text } => code(lang, text),
            BlockKind::Divider => "<hr>".to_string(),
            BlockKind::PageBreak => "<div class=\"pagebreak\"></div>".to_string(),
            BlockKind::Toc => self.toc(),
            BlockKind::Image { picture, caption } => format!(
                "<figure><img src=\"{}\" alt=\"{}\">{}</figure>",
                escape_html(picture.url()),
                escape_html(caption),
                figcaption(caption)
            ),
            BlockKind::Diagram { model, width, crop } => self.diagram(block, model, *width, crop),
            BlockKind::Dictionary { .. }
            | BlockKind::Ddl { .. }
            | BlockKind::Check { .. }
            | BlockKind::Entities { .. }
            | BlockKind::Adr => self.live(&block.kind),
            BlockKind::Table { rows } => self.table(rows),
        };
        match block.align {
            Align::Start => body,
            Align::Center => format!("<div class=\"align-center\">{body}</div>"),
            Align::End => format!("<div class=\"align-end\">{body}</div>"),
            Align::Justify => format!("<div class=\"align-justify\">{body}</div>"),
        }
    }

    fn heading(&self, level: u8, block: &Block, text: &RichText) -> String {
        let level = level.clamp(1, 6);
        let id = self
            .index
            .slug_of(block.id)
            .map(|slug| format!(" id=\"{}\"", escape_html(slug)))
            .unwrap_or_default();
        format!("<h{level}{id}>{}</h{level}>", self.inline(text))
    }

    fn toc(&self) -> String {
        let mut items = String::new();
        for block in &self.paper.blocks {
            let BlockKind::Heading { level, text } = &block.kind else {
                continue;
            };
            let Some(slug) = self.index.slug_of(block.id) else {
                continue;
            };
            items.push_str(&format!(
                "<li class=\"toc-{}\"><a href=\"#{}\">{}</a></li>",
                (*level).clamp(1, 6),
                escape_html(slug),
                escape_html(links::plain_text(&text.without_notes()).trim())
            ));
        }
        format!(
            "<nav class=\"toc\"><p class=\"toc-title\">{}</p><ul>{items}</ul></nav>",
            escape_html(&self.labels.contents)
        )
    }

    /// Consecutive list items as nested lists, one level deeper per `level`.
    fn list(&self, items: &[&Block]) -> String {
        let mut out = String::new();
        let mut open: Vec<bool> = Vec::new();
        let tag = |ordered: bool| if ordered { "ol" } else { "ul" };
        for item in items {
            let BlockKind::ListItem {
                ordered,
                level,
                text,
            } = &item.kind
            else {
                continue;
            };
            let depth = usize::from(*level).min(8) + 1;
            while open.len() > depth {
                let closed = open.pop().unwrap_or_default();
                out.push_str(&format!("</li></{}>", tag(closed)));
            }
            if open.len() == depth {
                out.push_str("</li>");
            }
            while open.len() < depth {
                open.push(*ordered);
                out.push_str(&format!("<{}>", tag(*ordered)));
            }
            out.push_str(&format!("<li>{}", self.inline(text)));
        }
        while let Some(closed) = open.pop() {
            out.push_str(&format!("</li></{}>", tag(closed)));
        }
        out
    }

    fn diagram(&self, block: &Block, model: &ModelId, width: f32, crop: &DiagramCrop) -> String {
        if model.0.is_empty() {
            return placeholder(&self.labels.empty_diagram);
        }
        let Some((number, name)) = self.paper.diagram_caption(self.project, block.id) else {
            return placeholder(&self.labels.missing_diagram);
        };
        let id = figure_id(block);
        let percent = if width.is_finite() {
            (width.clamp(0.05, 1.0) * 100.0).round()
        } else {
            100.0
        };
        let drawing = match (self.diagram_svg)(model, crop) {
            Some(svg) => format!(
                "<div class=\"diagram\" style=\"width:{percent}%\" role=\"img\" aria-label=\"{}\">{}</div>",
                escape_html(&crate::alt_of(self.project, model)),
                inline_svg(&svg)
            ),
            None => placeholder(&self.labels.missing_diagram),
        };
        let caption = format!("{} {number} — {name}", self.labels.diagram);
        format!(
            "<figure id=\"{id}\">{drawing}<figcaption>{}</figcaption></figure>",
            escape_html(&caption)
        )
    }

    fn live(&self, kind: &BlockKind) -> String {
        let parts = live::resolve(kind, self.paper, self.project, self.labels).unwrap_or_default();
        parts
            .iter()
            .map(|part| match part {
                live::Part::Placeholder(label) => placeholder(label),
                live::Part::Title(text) => format!("<h3 class=\"part\">{}</h3>", escape_html(text)),
                live::Part::Text(text) => {
                    format!("<p>{}</p>", escape_html(text).replace('\n', "<br>"))
                }
                live::Part::Table { header, rows } => {
                    let cells = |tag: &str, row: &[String]| -> String {
                        let cells: String = row
                            .iter()
                            .map(|cell| format!("<{tag}>{}</{tag}>", escape_html(cell)))
                            .collect();
                        format!("<tr>{cells}</tr>")
                    };
                    let body: String = rows.iter().map(|row| cells("td", row)).collect();
                    format!(
                        "<table><thead>{}</thead><tbody>{body}</tbody></table>",
                        cells("th", header)
                    )
                }
                live::Part::Code { lang, text } => code(lang, text),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn table(&self, rows: &[Vec<RichText>]) -> String {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let row = |tag: &str, cells: &Vec<RichText>| -> String {
            let cells: String = (0..columns)
                .map(|i| {
                    let content = cells.get(i).map(|cell| self.inline(cell));
                    format!("<{tag}>{}</{tag}>", content.unwrap_or_default())
                })
                .collect();
            format!("<tr>{cells}</tr>")
        };
        let mut iter = rows.iter();
        let Some(head) = iter.next() else {
            return String::new();
        };
        let body: String = iter.map(|cells| row("td", cells)).collect();
        format!(
            "<table><thead>{}</thead><tbody>{body}</tbody></table>",
            row("th", head)
        )
    }

    fn inline(&self, text: &RichText) -> String {
        let found = links::find(&text.text);
        let notes = text.notes();
        let mut out = String::new();
        let mut open: Option<usize> = None;
        let mut body = String::new();
        for (start, run, span) in runs_at(text) {
            let note = notes.iter().position(|note| {
                note.full.start <= start && start < note.body.end.max(note.body.start)
            });
            if open != note {
                if open.is_some() {
                    self.note_reference(&mut out, std::mem::take(&mut body));
                }
                open = note;
            }
            for piece in links::pieces(start, run, &found) {
                let Some((shown, resolved)) = self.index.display(piece, self.labels) else {
                    continue;
                };
                let shown = shown.replace(NOTE_EDGE, "");
                if shown.is_empty() {
                    continue;
                }
                let out = if open.is_some() { &mut body } else { &mut out };
                let mut html = escape_html(&shown).replace('\n', "<br>");
                if let Some(span) = span {
                    html = styled(html, span);
                }
                match resolved.and_then(|r| self.anchor(r)) {
                    Some(anchor) => {
                        out.push_str(&format!("<a href=\"#{}\">{html}</a>", escape_html(&anchor)));
                    }
                    None => out.push_str(&html),
                }
            }
        }
        if open.is_some() {
            self.note_reference(&mut out, body);
        }
        out
    }

    /// Numbers the footnote `body` and puts the link to it where it stands.
    fn note_reference(&self, out: &mut String, body: String) {
        let mut notes = self.notes.borrow_mut();
        notes.push(body);
        let number = notes.len();
        out.push_str(&format!(
            "<sup class=\"footnote\"><a id=\"fnref:{number}\" href=\"#fn:{number}\">{number}</a></sup>"
        ));
    }

    /// The footnotes as a numbered list that links back, or nothing when there are none.
    fn footnotes(&self) -> String {
        let notes = self.notes.borrow();
        if notes.is_empty() {
            return String::new();
        }
        let items: String = notes
            .iter()
            .enumerate()
            .map(|(i, body)| {
                let number = i + 1;
                format!(
                    "<li id=\"fn:{number}\">{body} <a href=\"#fnref:{number}\">\u{21a9}</a></li>"
                )
            })
            .collect();
        format!("<section class=\"footnotes\"><hr><ol>{items}</ol></section>\n")
    }

    fn anchor(&self, resolved: Resolved) -> Option<String> {
        match resolved {
            Resolved::Heading { slug, .. } => Some(slug.to_string()),
            Resolved::Figure { block, .. } => Some(format!("fig:{}", block.0)),
            Resolved::Document { .. } => None,
        }
    }
}

/// The small labels above a cover title: code, kind, version, date and status, the ones that are set.
pub(crate) fn cover_tags<'a>(paper: &'a Paper, labels: &'a Labels) -> Vec<&'a str> {
    let props = &paper.props;
    [
        props.code.as_str(),
        labels.kind.as_str(),
        props.version.as_str(),
        props.date.as_str(),
        labels.status.as_str(),
    ]
    .into_iter()
    .filter(|tag| !tag.is_empty())
    .collect()
}

/// Heading slugs never hold `:`, so a figure id cannot collide with one.
fn figure_id(block: &Block) -> String {
    format!("fig:{}", block.id.0)
}

fn figcaption(caption: &str) -> String {
    if caption.is_empty() {
        return String::new();
    }
    format!("<figcaption>{}</figcaption>", escape_html(caption))
}

fn placeholder(label: &str) -> String {
    format!("<p class=\"placeholder\">{}</p>", escape_html(label))
}

fn code(lang: &str, text: &str) -> String {
    let valid = !lang.is_empty() && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let class = if valid {
        format!(" class=\"language-{lang}\"")
    } else {
        String::new()
    };
    format!("<pre><code{class}>{}</code></pre>", escape_html(text))
}

/// The SVG document as markup that can sit inside a page: without its XML declaration.
fn inline_svg(svg: &[u8]) -> String {
    let text = String::from_utf8_lossy(svg);
    let text = text.trim_start();
    match text
        .strip_prefix("<?xml")
        .and_then(|rest| rest.split_once("?>"))
    {
        Some((_, rest)) => rest.trim_start().to_string(),
        None => text.to_string(),
    }
}

fn styled(html: String, span: &Span) -> String {
    let mut html = html;
    let wraps = [
        (span.bold == Some(true), "strong"),
        (span.italic == Some(true), "em"),
        (span.underline == Some(true), "u"),
        (span.strike == Some(true), "s"),
    ];
    for (on, tag) in wraps {
        if on {
            html = format!("<{tag}>{html}</{tag}>");
        }
    }
    if let Some(color) = span.color {
        html = format!("<span style=\"color:{}\">{html}</span>", rgba(color));
    }
    if let Some(color) = span.highlight {
        html = format!("<mark style=\"background:{}\">{html}</mark>", rgba(color));
    }
    html
}

fn rgba(color: Color) -> String {
    format!(
        "rgba({}, {}, {}, {:.2})",
        color.0,
        color.1,
        color.2,
        f32::from(color.3) / 255.0
    )
}

/// `value` cut down to what a CSS font name or colour needs, so it cannot close the style element or a rule.
fn css_safe(value: &str) -> String {
    value
        .chars()
        .filter(|c| {
            c.is_alphanumeric() || matches!(c, ' ' | '#' | '-' | '_' | '.' | ',' | '(' | ')')
        })
        .collect()
}

fn css(aesthetic: &Aesthetic) -> String {
    let colors = &aesthetic.colors;
    let fonts = &aesthetic.fonts;
    let scale = &aesthetic.scale;
    let family = |name: &str, fallback: &str| format!("\"{}\", {fallback}", css_safe(name));
    let sans = "system-ui, sans-serif";
    let page = format!(
        ":root {{\n\
         --ink: {ink}; --muted: {muted}; --faint: {faint}; --rule: {rule}; --fill: {fill}; --paper: {paper};\n\
         --body-font: {body}; --heading-font: {heading}; --display-font: {display}; --mono-font: {mono};\n\
         --hairline: {hairline}pt;\n}}\n",
        ink = css_safe(&colors.ink),
        muted = css_safe(&colors.muted),
        faint = css_safe(&colors.faint),
        rule = css_safe(&colors.rule),
        fill = css_safe(&colors.fill),
        paper = css_safe(&colors.paper),
        body = family(&fonts.body, sans),
        heading = family(&fonts.heading, sans),
        display = family(&fonts.display, sans),
        mono = family(&fonts.mono, "ui-monospace, monospace"),
        hairline = scale_number(aesthetic.rules.hairline),
    );
    let sizes = format!(
        "body {{ margin: 0; background: var(--paper); color: var(--ink); font: {body}pt/{lead} var(--body-font); }}\n\
         h1 {{ font-size: {h1}pt; }} h2 {{ font-size: {h2}pt; }} h3 {{ font-size: {h3}pt; }}\n\
         small, figcaption, .tags, .toc-title {{ font-size: {small}pt; }}\n\
         .cover .title {{ font-size: {title}pt; }}\n",
        body = scale_number(scale.body),
        lead = scale_number(1.0 + scale.leading),
        h1 = scale_number(scale.h1),
        h2 = scale_number(scale.h2),
        h3 = scale_number(scale.h3),
        small = scale_number(scale.small),
        title = scale_number(scale.title),
    );
    format!("{page}{sizes}{STYLE}")
}

fn scale_number(value: f32) -> String {
    if value.is_finite() {
        format!("{}", value.max(0.0))
    } else {
        "0".to_string()
    }
}

const STYLE: &str = "\
.paper { max-width: 46rem; margin: 0 auto; padding: 4rem 1.5rem 6rem; }
.paper.dark { background: var(--ink); color: var(--paper); }
h1, h2, h3, h4, h5, h6, .cover .title { font-family: var(--heading-font); font-weight: 600; }
.cover { border-top: var(--hairline) solid var(--rule); border-bottom: var(--hairline) solid var(--rule); padding: 3rem 0; margin-bottom: 3rem; }
.cover .title { font-family: var(--display-font); font-weight: 300; margin: 0; }
.tags { font-family: var(--mono-font); color: var(--muted); display: flex; gap: 1rem; flex-wrap: wrap; margin: 0 0 1rem; }
a { color: inherit; text-decoration: underline; text-decoration-color: var(--faint); }
blockquote { margin: 1rem 0; padding-left: 1rem; border-left: var(--hairline) solid var(--faint); color: var(--muted); }
.callout { margin: 1rem 0; padding: 0.75rem 1rem; background: color-mix(in srgb, var(--tone) 10%, transparent); }
.callout p { margin: 0; }
.callout .callout-label { font-weight: 700; margin-bottom: 0.4rem; }
pre { background: var(--fill); padding: 1rem; overflow-x: auto; font-family: var(--mono-font); }
code { font-family: var(--mono-font); }
hr { border: 0; border-top: var(--hairline) solid var(--rule); margin: 2rem 0; }
table { border-collapse: collapse; width: 100%; margin: 1rem 0; }
th, td { border: var(--hairline) solid var(--rule); padding: 0.4rem 0.6rem; text-align: left; vertical-align: top; }
th { background: var(--fill); }
figure { margin: 1.5rem 0; text-align: center; }
figure img, .diagram svg { max-width: 100%; height: auto; }
.diagram { margin: 0 auto; }
figcaption { font-family: var(--mono-font); color: var(--muted); margin-top: 0.5rem; }
.placeholder { font-family: var(--mono-font); color: var(--faint); border: var(--hairline) dashed var(--rule); padding: 1rem; text-align: center; }
.toc ul { list-style: none; padding: 0; }
.toc .toc-2 { padding-left: 1rem; } .toc .toc-3 { padding-left: 2rem; } .toc .toc-4 { padding-left: 3rem; }
.align-center { text-align: center; } .align-end { text-align: right; } .align-justify { text-align: justify; }
.pagebreak { break-after: page; }
.footnotes { font-size: 0.85em; color: var(--muted); }
@media print { .paper { padding: 0; } }
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_covers_markup_and_quotes() {
        assert_eq!(
            escape_html("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }

    #[test]
    fn css_values_cannot_close_the_style_element() {
        assert_eq!(css_safe("a</style>{b}"), "astyleb");
    }
}

//! The selection of a paper as HTML for the clipboard, and HTML from the clipboard (Google Docs, Word, browsers) as
//! blocks to paste. Only what a paper can hold comes through: headings, paragraphs, list items with their level,
//! quotes, code, bold, italic, underline, strike, text and highlight colors, and links to the paper's own figures,
//! headings and documents. Everything else in pasted HTML is dropped: scripts, styles, images, classes and other
//! attributes never reach the paper.

use std::fmt::Write as _;
use std::ops::Range;

use crate::codec::escape_xml;
use crate::geom::Color;
use crate::model::{RichText, Span};

use super::selection::{pieces, Selection, Target};
use super::{BlockKind, BlockList, CalloutTone};

/// How deep a pasted list item can be nested.
const MAX_LEVEL: u8 = super::typing::MAX_LIST_LEVEL;

/// What `selection` covers as an HTML fragment: one element per block, list items inside lists, the cells of a
/// table in a table, and the text styles as inline elements.
// Writing to a String cannot fail.
#[allow(clippy::let_underscore_must_use)]
pub fn to_html(list: &impl BlockList, selection: &Selection) -> String {
    let mut out = String::new();
    let mut lists: Vec<bool> = Vec::new();
    let mut table: Option<(super::BlockId, usize)> = None;
    let Some((from, to)) = selection.ordered(list) else {
        return out;
    };
    for (target, range) in pieces(list, &from, &to) {
        let block = target.block();
        let Some(kind) = list
            .blocks()
            .iter()
            .find(|b| b.id == block)
            .map(|b| &b.kind)
        else {
            continue;
        };
        let in_list = match kind {
            BlockKind::ListItem { ordered, level, .. } => Some((*ordered, usize::from(*level))),
            _ => None,
        };
        close_lists(&mut out, &mut lists, in_list);
        if let Some((ordered, level)) = in_list {
            while lists.len() <= level {
                out.push_str(if ordered { "<ol>" } else { "<ul>" });
                lists.push(ordered);
            }
        }
        let row = match target {
            Target::Cell { row, .. } => Some(row),
            Target::Block(_) => None,
        };
        let same_table = table.is_some_and(|(open, _)| open == block && row.is_some());
        if !same_table {
            if table.take().is_some() {
                out.push_str("</tr></table>");
            }
            if let Some(row) = row {
                out.push_str("<table><tr>");
                table = Some((block, row));
            }
        }
        if let (Some(row), Some((open, open_row))) = (row, table.as_mut()) {
            if *open == block && *open_row != row {
                out.push_str("</tr><tr>");
                *open_row = row;
            }
        }
        if row.is_some() {
            let text = super::selection::text(list, target).unwrap_or_default();
            let rich = match kind {
                BlockKind::Table { rows } => match target {
                    Target::Cell { row, column, .. } => rows.get(row).and_then(|r| r.get(column)),
                    Target::Block(_) => None,
                },
                _ => None,
            };
            out.push_str("<td>");
            match rich {
                Some(rich) => inline(&mut out, rich, range),
                None => out.push_str(&escape_xml(text.get(range).unwrap_or_default())),
            }
            out.push_str("</td>");
            continue;
        }
        match kind {
            BlockKind::Heading { level, text } => {
                let level = (*level).clamp(1, 6);
                let _ = write!(out, "<h{level}>");
                inline(&mut out, text, range);
                let _ = write!(out, "</h{level}>");
            }
            BlockKind::Paragraph { text } => {
                out.push_str("<p>");
                inline(&mut out, text, range);
                out.push_str("</p>");
            }
            BlockKind::ListItem { text, .. } => {
                out.push_str("<li>");
                inline(&mut out, text, range);
                out.push_str("</li>");
            }
            BlockKind::Quote { text } => {
                out.push_str("<blockquote>");
                inline(&mut out, text, range);
                out.push_str("</blockquote>");
            }
            BlockKind::Callout { tone, text } => {
                let _ = write!(out, "<blockquote data-callout=\"{}\">", tone.name());
                inline(&mut out, text, range);
                out.push_str("</blockquote>");
            }
            BlockKind::Code { text, .. } => {
                out.push_str("<pre><code>");
                out.push_str(&escape_xml(text.get(range).unwrap_or_default()));
                out.push_str("</code></pre>");
            }
            _ => {}
        }
    }
    if table.is_some() {
        out.push_str("</tr></table>");
    }
    close_lists(&mut out, &mut lists, None);
    out
}

/// Closes the open lists that the next block, a list item at (`ordered`, level) or no item, is not inside.
fn close_lists(out: &mut String, lists: &mut Vec<bool>, next: Option<(bool, usize)>) {
    let keep = match next {
        Some((ordered, level)) if lists.get(level) == Some(&ordered) => level + 1,
        Some((_, level)) => level.min(lists.len()),
        None => 0,
    };
    while lists.len() > keep {
        let ordered = lists.pop().unwrap_or(false);
        out.push_str(if ordered { "</ol>" } else { "</ul>" });
    }
}

/// Writes bytes `range` of `rich` as inline HTML: the styles of its stretches, and its links as `<a>`.
fn inline(out: &mut String, rich: &RichText, range: Range<usize>) {
    let text = rich.text.get(range.clone()).unwrap_or_default();
    let spans = rich.spans_for(&rich.text);
    let links: Vec<MarkdownLink> = markdown_links(text)
        .into_iter()
        .map(|link| link.shifted(range.start))
        .collect();
    let mut cuts: Vec<usize> = vec![range.start, range.end];
    for span in spans {
        cuts.extend([span.start, span.end]);
    }
    for link in &links {
        cuts.extend([
            link.full.start,
            link.label.start,
            link.label.end,
            link.full.end,
        ]);
    }
    cuts.retain(|at| range.contains(at) || *at == range.end);
    cuts.sort_unstable();
    cuts.dedup();
    for pair in cuts.windows(2) {
        let [from, to] = pair else { continue };
        let link = links
            .iter()
            .find(|l| l.full.start <= *from && *to <= l.full.end);
        if let Some(link) = link {
            if !(link.label.start <= *from && *to <= link.label.end) {
                if *from == link.full.start {
                    out.push_str("<a href=\"");
                    out.push_str(&escape_xml(&link.target));
                    out.push_str("\">");
                }
                if *to == link.full.end {
                    out.push_str("</a>");
                }
                continue;
            }
        }
        let piece = rich.text.get(*from..*to).unwrap_or_default();
        let span = spans
            .iter()
            .rev()
            .find(|s| s.start <= *from && *to <= s.end);
        out.push_str(&styled(&escape_xml(piece), span));
    }
}

/// `html` inside the elements that give it the look of `span`.
fn styled(html: &str, span: Option<&Span>) -> String {
    let Some(span) = span else {
        return html.to_string();
    };
    let mut out = html.to_string();
    let wrap = |out: String, tag: &str| format!("<{tag}>{out}</{tag}>");
    if span.bold == Some(true) {
        out = wrap(out, "b");
    }
    if span.italic == Some(true) {
        out = wrap(out, "i");
    }
    if span.underline == Some(true) {
        out = wrap(out, "u");
    }
    if span.strike == Some(true) {
        out = wrap(out, "s");
    }
    let mut style = String::new();
    if let Some(color) = span.color {
        style.push_str(&format!("color:{};", hex(color)));
    }
    if let Some(color) = span.highlight {
        style.push_str(&format!("background-color:{};", hex(color)));
    }
    if !style.is_empty() {
        out = format!("<span style=\"{style}\">{out}</span>");
    }
    if span.note {
        out = format!("<span data-footnote=\"\">{out}</span>");
    }
    out
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.0, color.1, color.2)
}

/// A Markdown inline link written in a paper's text, `[label](target)`, as byte ranges.
pub(crate) struct MarkdownLink {
    pub(crate) full: Range<usize>,
    label: Range<usize>,
    pub(crate) target: String,
}

impl MarkdownLink {
    fn shifted(self, by: usize) -> Self {
        Self {
            full: self.full.start + by..self.full.end + by,
            label: self.label.start + by..self.label.end + by,
            target: self.target,
        }
    }
}

/// The Markdown links of `text` whose target the paper can follow: a figure, a heading or a document.
pub(crate) fn markdown_links(text: &str) -> Vec<MarkdownLink> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text
        .get(from..)
        .and_then(|rest| rest.find('['))
        .map(|i| from + i)
    {
        let found = text.get(open + 1..).and_then(|rest| {
            let close = rest.find("](")? + open + 1;
            let end = text.get(close + 2..)?.find(')')? + close + 2;
            let target = text.get(close + 2..end)?;
            let label = text.get(open + 1..close)?;
            let plain = !label.contains('[') && !target.contains(char::is_whitespace);
            (plain && internal(target)).then(|| MarkdownLink {
                full: open..end + 1,
                label: open + 1..close,
                target: target.to_string(),
            })
        });
        match found {
            Some(link) => {
                from = link.full.end;
                out.push(link);
            }
            None => from = open + 1,
        }
    }
    out
}

/// Whether a link target points inside the project, which a paper can follow.
fn internal(target: &str) -> bool {
    target.starts_with('#') || target.starts_with("doc:")
}

/// The blocks pasted HTML holds, in order: only text kinds (headings, paragraphs, list items, quotes and code), with
/// the styles a paper can show. A table's rows become paragraphs with their cells apart by tabs.
pub fn from_html(html: &str) -> Vec<BlockKind> {
    let mut builder = Builder::default();
    let mut skipping: Option<String> = None;
    for token in tokens(html) {
        if let Some(name) = &skipping {
            if matches!(&token, Token::Close(close) if close == name) {
                skipping = None;
            }
            continue;
        }
        match token {
            Token::Text(text) => builder.text(&text),
            Token::Open {
                name,
                attrs,
                closed,
            } => {
                if SKIPPED.contains(&name.as_str()) && !closed {
                    skipping = Some(name);
                    continue;
                }
                builder.open(&name, &attrs, closed);
            }
            Token::Close(name) => builder.close(&name),
        }
    }
    builder.flush();
    builder.blocks
}

/// Elements whose content is never text of the document.
const SKIPPED: [&str; 7] = [
    "head", "script", "style", "title", "template", "svg", "object",
];
/// Elements that hold nothing.
const VOID: [&str; 12] = [
    "br", "hr", "img", "meta", "link", "input", "col", "wbr", "area", "base", "source", "embed",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<Color>,
    highlight: Option<Color>,
    note: bool,
}

impl Look {
    /// `self` with what `over` says on top.
    fn under(self, over: Look) -> Look {
        Look {
            bold: over.bold.or(self.bold),
            italic: over.italic.or(self.italic),
            underline: over.underline.or(self.underline),
            strike: over.strike.or(self.strike),
            color: over.color.or(self.color),
            highlight: over.highlight.or(self.highlight),
            note: self.note || over.note,
        }
    }

    /// What element `name` with attribute `style` says about the look of its text.
    fn of(name: &str, style: Option<&str>) -> Look {
        let mut look = Look::default();
        match name {
            "b" | "strong" => look.bold = Some(true),
            "i" | "em" | "cite" => look.italic = Some(true),
            "u" | "ins" => look.underline = Some(true),
            "s" | "strike" | "del" => look.strike = Some(true),
            _ => {}
        }
        for declaration in style.unwrap_or_default().split(';') {
            let Some((property, value)) = declaration.split_once(':') else {
                continue;
            };
            let value = value.trim().to_ascii_lowercase();
            match property.trim().to_ascii_lowercase().as_str() {
                "font-weight" => {
                    let heavy = value
                        .parse::<u32>()
                        .map_or(value.contains("bold"), |w| w >= 600);
                    look.bold = Some(heavy);
                }
                "font-style" => look.italic = Some(value.contains("italic")),
                "text-decoration" | "text-decoration-line" => {
                    look.underline = Some(value.contains("underline"));
                    look.strike = Some(value.contains("line-through"));
                }
                // Pasted text in plain black takes the paper's own ink instead.
                "color" => look.color = css_color(&value).filter(|c| *c != Color::BLACK),
                "background-color" | "background" => {
                    look.highlight = css_color(&value).filter(|c| *c != Color::WHITE)
                }
                _ => {}
            }
        }
        look
    }

    fn span(self, start: usize, end: usize) -> Option<Span> {
        let on = |flag: Option<bool>| flag.filter(|on| *on);
        let span = Span {
            start,
            end,
            bold: on(self.bold),
            italic: on(self.italic),
            underline: on(self.underline),
            strike: on(self.strike),
            color: self.color,
            highlight: self.highlight,
            note: self.note,
        };
        let plain = span.bold.is_none()
            && span.italic.is_none()
            && span.underline.is_none()
            && span.strike.is_none()
            && span.color.is_none()
            && span.highlight.is_none()
            && !span.note;
        (!plain).then_some(span)
    }
}

/// A CSS color: `#rgb`, `#rrggbb` or `rgb(r, g, b)`; transparent and unknown ones are none.
fn css_color(value: &str) -> Option<Color> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
            .collect::<Option<_>>()?;
        return match digits.as_slice() {
            [r, g, b] => Some(Color(r * 17, g * 17, b * 17, 255)),
            [r1, r2, g1, g2, b1, b2] => Some(Color(r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2, 255)),
            _ => None,
        };
    }
    let inner = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let channel = |i: usize| {
        parts
            .get(i)?
            .parse::<f32>()
            .ok()
            .map(|v| v.clamp(0.0, 255.0) as u8)
    };
    let alpha = parts
        .get(3)
        .and_then(|a| a.parse::<f32>().ok())
        .unwrap_or(1.0);
    if alpha <= 0.0 {
        return None;
    }
    Some(Color(channel(0)?, channel(1)?, channel(2)?, 255))
}

/// Builds blocks from the elements and text of pasted HTML.
#[derive(Default)]
struct Builder {
    blocks: Vec<BlockKind>,
    text: RichText,
    /// The open elements with the look each gives, innermost last.
    open: Vec<(String, Look)>,
    /// The block kinds the open block elements give, innermost last: list items, quotes, headings and code.
    kinds: Vec<(String, BlockKind)>,
    /// The open lists, innermost last: whether each is numbered.
    lists: Vec<bool>,
    /// The cells of the table row being read, so far.
    cells: usize,
}

/// Block elements that end the text before them.
const BLOCKS: [&str; 22] = [
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "blockquote",
    "pre",
    "ul",
    "ol",
    "table",
    "tr",
    "section",
    "article",
    "header",
    "footer",
    "dd",
    "dt",
    "figcaption",
];

impl Builder {
    fn look(&self) -> Look {
        self.open
            .iter()
            .fold(Look::default(), |look, (_, over)| look.under(*over))
    }

    fn code(&self) -> bool {
        matches!(self.kinds.last(), Some((_, BlockKind::Code { .. })))
    }

    fn text(&mut self, text: &str) {
        let text = if self.code() {
            text.to_string()
        } else {
            let collapsed = collapse(text);
            let starts_line = self.text.text.is_empty() || self.text.text.ends_with([' ', '\t']);
            match collapsed.strip_prefix(' ') {
                Some(rest) if starts_line => rest.to_string(),
                _ => collapsed,
            }
        };
        self.push(&text, self.look());
    }

    fn push(&mut self, text: &str, look: Look) {
        if text.is_empty() {
            return;
        }
        let start = self.text.text.len();
        self.text.text.push_str(text);
        let end = self.text.text.len();
        let Some(span) = look.span(start, end) else {
            return;
        };
        if let Some(last) = self.text.spans.last_mut() {
            let same = Span {
                start: last.start,
                end: last.end,
                ..span
            };
            if last.end == start && *last == same {
                last.end = end;
                return;
            }
        }
        self.text.spans.push(span);
    }

    fn open(&mut self, name: &str, attrs: &[(String, String)], closed: bool) {
        let attr = |key: &str| {
            attrs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        match name {
            "br" => {
                if self.code() {
                    self.push("\n", Look::default());
                } else {
                    self.flush();
                }
                return;
            }
            "hr" => {
                self.flush();
                return;
            }
            "td" | "th" => {
                if self.cells > 0 {
                    self.push("\t", Look::default());
                }
                self.cells += 1;
            }
            _ => {}
        }
        if BLOCKS.contains(&name) {
            self.flush();
        }
        let kind = match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.get(1..).and_then(|l| l.parse().ok()).unwrap_or(1);
                Some(BlockKind::heading(level, ""))
            }
            "li" => {
                let ordered = self.lists.last().copied().unwrap_or(false);
                let level = attr("aria-level")
                    .and_then(|l| l.trim().parse::<u8>().ok())
                    .map(|l| l.saturating_sub(1))
                    .unwrap_or_else(|| {
                        u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(MAX_LEVEL)
                    });
                Some(BlockKind::ListItem {
                    ordered,
                    level: level.min(MAX_LEVEL),
                    text: RichText::new(""),
                })
            }
            "blockquote" => {
                let text = RichText::new("");
                let tone = attr("data-callout").and_then(|name| {
                    CalloutTone::ALL
                        .into_iter()
                        .find(|tone| tone.name() == name)
                });
                Some(match tone {
                    Some(tone) => BlockKind::Callout { tone, text },
                    None => BlockKind::Quote { text },
                })
            }
            "pre" => Some(BlockKind::Code {
                lang: String::new(),
                text: String::new(),
            }),
            "ul" | "ol" => {
                self.lists.push(name == "ol");
                None
            }
            "tr" => {
                self.cells = 0;
                None
            }
            _ => None,
        };
        if let Some(kind) = kind {
            self.kinds.push((name.to_string(), kind));
        }
        if name == "a" {
            if let Some(href) = attr("href").filter(|href| internal(href)) {
                self.push("[", Look::default());
                self.open.push((format!("a {href}"), Look::default()));
                return;
            }
        }
        if !closed && !VOID.contains(&name) {
            let look = Look {
                note: attr("data-footnote").is_some(),
                ..Look::of(name, attr("style"))
            };
            self.open.push((name.to_string(), look));
        }
    }

    fn close(&mut self, name: &str) {
        if name == "a" {
            if let Some(at) = self
                .open
                .iter()
                .rposition(|(open, _)| open.starts_with("a "))
            {
                let (open, _) = self.open.remove(at);
                let href = open.get(2..).unwrap_or_default().to_string();
                self.push(&format!("]({href})"), Look::default());
                return;
            }
        }
        if let Some(at) = self.open.iter().rposition(|(open, _)| open == name) {
            self.open.truncate(at);
        }
        if BLOCKS.contains(&name) && name != "table" {
            self.flush();
        }
        if let Some(at) = self.kinds.iter().rposition(|(open, _)| open == name) {
            self.kinds.truncate(at);
        }
        if matches!(name, "ul" | "ol") {
            self.lists.pop();
        }
    }

    /// Ends the block being read, unless it holds nothing.
    fn flush(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        let code = self.code();
        if !code {
            let kept = text.text.trim_end().len();
            text.text.truncate(kept);
            for span in &mut text.spans {
                span.end = span.end.min(kept);
            }
            text.spans.retain(|span| span.start < span.end);
        }
        if text.text.trim().is_empty() {
            return;
        }
        let kind = match self.kinds.last() {
            Some((_, BlockKind::Code { .. })) => BlockKind::Code {
                lang: String::new(),
                text: text.text,
            },
            Some((_, kind)) => kind.clone().with_rich(text),
            None => BlockKind::Paragraph { text },
        };
        self.blocks.push(kind);
    }
}

/// `text` with every run of white space turned into one space, as HTML shows it.
fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(if c == '\u{a0}' { ' ' } else { c });
            space = false;
        }
    }
    out
}

/// A piece of HTML: text with its entities read, or an element's start or end tag.
#[derive(Debug, PartialEq)]
enum Token {
    Text(String),
    Open {
        name: String,
        attrs: Vec<(String, String)>,
        /// Written as `<br/>`.
        closed: bool,
    },
    Close(String),
}

/// The tokens of `html`. Comments, doctypes and processing instructions are skipped; a `<` that starts no tag is
/// text. Names are lowercased.
fn tokens(html: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut text = String::new();
    while at < html.len() {
        let rest = html.get(at..).unwrap_or_default();
        let Some(lt) = rest.find('<') else {
            text.push_str(rest);
            break;
        };
        text.push_str(rest.get(..lt).unwrap_or_default());
        at += lt;
        let rest = html.get(at..).unwrap_or_default();
        let here = at;
        let skip_to = move |end: &str| rest.find(end).map_or(html.len(), |i| here + i + end.len());
        if rest.starts_with("<!--") {
            at = skip_to("-->");
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            at = skip_to(">");
            continue;
        }
        let closing = rest.starts_with("</");
        let name_start = if closing { 2 } else { 1 };
        let name: String = rest
            .get(name_start..)
            .unwrap_or_default()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == ':' || *c == '-')
            .collect();
        if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            text.push('<');
            at += 1;
            continue;
        }
        if !text.is_empty() {
            out.push(Token::Text(entities(&std::mem::take(&mut text))));
        }
        let name = name.to_ascii_lowercase();
        let after_name = at + name_start + name.len();
        let (attrs, closed, end) = attributes(html, after_name);
        at = end;
        out.push(if closing {
            Token::Close(name)
        } else {
            Token::Open {
                name,
                attrs,
                closed,
            }
        });
    }
    if !text.is_empty() {
        out.push(Token::Text(entities(&text)));
    }
    out
}

/// The attributes of a tag from byte `at` of `html`, whether it ends in `/>`, and the byte after its `>`.
fn attributes(html: &str, mut at: usize) -> (Vec<(String, String)>, bool, usize) {
    let mut attrs = Vec::new();
    let bytes = html.as_bytes();
    let byte = |i: usize| bytes.get(i).copied();
    loop {
        while byte(at).is_some_and(|b| b.is_ascii_whitespace()) {
            at += 1;
        }
        match byte(at) {
            None => return (attrs, false, html.len()),
            Some(b'>') => return (attrs, false, at + 1),
            Some(b'/') if byte(at + 1) == Some(b'>') => return (attrs, true, at + 2),
            Some(b'/') => {
                at += 1;
                continue;
            }
            _ => {}
        }
        let start = at;
        while byte(at).is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'=' | b'>' | b'/'))
        {
            at += 1;
        }
        let key = html.get(start..at).unwrap_or_default().to_ascii_lowercase();
        while byte(at).is_some_and(|b| b.is_ascii_whitespace()) {
            at += 1;
        }
        let mut value = String::new();
        if byte(at) == Some(b'=') {
            at += 1;
            while byte(at).is_some_and(|b| b.is_ascii_whitespace()) {
                at += 1;
            }
            if let Some(quote @ (b'"' | b'\'')) = byte(at) {
                let from = at + 1;
                let end = html
                    .get(from..)
                    .and_then(|rest| rest.find(char::from(quote)))
                    .map_or(html.len(), |i| from + i);
                value = html.get(from..end).unwrap_or_default().to_string();
                at = (end + 1).min(html.len());
            } else {
                let from = at;
                while byte(at).is_some_and(|b| !b.is_ascii_whitespace() && b != b'>') {
                    at += 1;
                }
                value = html.get(from..at).unwrap_or_default().to_string();
            }
        }
        if key.is_empty() {
            at += 1;
            continue;
        }
        attrs.push((key, entities(&value)));
    }
}

/// `text` with its character references read: the named ones text usually holds, and numeric ones.
fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(rest.get(..amp).unwrap_or_default());
        rest = rest.get(amp..).unwrap_or_default();
        let end = rest
            .char_indices()
            .take(12)
            .find(|(_, c)| *c == ';')
            .map(|(i, _)| i);
        let decoded = end.and_then(|end| {
            let name = rest.get(1..end)?;
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end + 1))
        });
        let (c, used) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = rest.get(used..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;

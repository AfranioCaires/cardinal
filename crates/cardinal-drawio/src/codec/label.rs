use cardinal_core::{Color, Span};

use crate::style::{parse_paint, Paint};

/// Converts an HTML label (`html=1`) to plain text.
///
/// `<br>` and block elements become line breaks, `<hr>` becomes a `--` line (the compartment
/// separator of Cardinal class boxes), other tags are dropped and entities decoded. Runs of
/// spaces collapse as in HTML; newline characters are kept because draw.io renders them as breaks.
pub(crate) fn html_to_text(html: &str) -> String {
    html_to_rich(html).0
}

/// Like [`html_to_text`], plus the stretches of the text that `<b>`, `<i>`, `<u>`, `<s>`, `<font color>` and
/// inline `font-weight`, `font-style`, `text-decoration`, `color` and `background-color` styles mark.
pub(crate) fn html_to_rich(html: &str) -> (String, Vec<Span>) {
    let mut out = Out::default();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        push_text(&mut out, &rest[..lt]);
        let after = &rest[lt + 1..];
        let Some(gt) = after.find('>') else {
            push_text(&mut out, &rest[lt..]);
            rest = "";
            break;
        };
        tag(&mut out, &after[..gt]);
        rest = &after[gt + 1..];
    }
    push_text(&mut out, rest);
    out.finish()
}

/// How a stretch of label text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<Color>,
    highlight: Option<Color>,
}

/// The text built so far, the look of each of its chars and the open tags with the look inside them.
#[derive(Default)]
struct Out {
    text: String,
    looks: Vec<Look>,
    open: Vec<(String, Look)>,
}

impl Out {
    fn look(&self) -> Look {
        self.open.last().map(|(_, l)| *l).unwrap_or_default()
    }

    fn push(&mut self, ch: char) {
        let look = self.look();
        self.text.push(ch);
        self.looks.push(look);
    }

    fn push_str(&mut self, text: &str) {
        text.chars().for_each(|ch| self.push(ch));
    }

    fn ends_with(&self, text: &str) -> bool {
        self.text.ends_with(text)
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Trims every line and the blank lines around the text, then merges chars of one look into spans.
    fn finish(self) -> (String, Vec<Span>) {
        let mut lines: Vec<Vec<(char, Look)>> = Vec::new();
        let mut line = Vec::new();
        for (ch, look) in self.text.chars().zip(self.looks) {
            match ch {
                '\n' => lines.push(std::mem::take(&mut line)),
                _ => line.push((ch, look)),
            }
        }
        lines.push(line);
        let mut chars: Vec<(char, Look)> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                chars.push(('\n', Look::default()));
            }
            let start = line
                .iter()
                .position(|(c, _)| !c.is_whitespace())
                .unwrap_or(line.len());
            let end = line
                .iter()
                .rposition(|(c, _)| !c.is_whitespace())
                .map_or(start, |e| e + 1);
            chars.extend_from_slice(&line[start..end]);
        }
        let start = chars
            .iter()
            .position(|(c, _)| *c != '\n')
            .unwrap_or(chars.len());
        let end = chars
            .iter()
            .rposition(|(c, _)| *c != '\n')
            .map_or(start, |e| e + 1);
        let mut text = String::new();
        let mut spans: Vec<Span> = Vec::new();
        for &(ch, look) in &chars[start..end] {
            let at = text.len();
            text.push(ch);
            if look == Look::default() || ch == '\n' {
                continue;
            }
            let span = Span {
                start: at,
                end: text.len(),
                bold: look.bold,
                italic: look.italic,
                underline: look.underline,
                strike: look.strike,
                color: look.color,
                highlight: look.highlight,
                note: false,
            };
            match spans.last_mut() {
                Some(last)
                    if last.end == at
                        && Span {
                            start: last.start,
                            end: last.end,
                            ..span
                        } == *last =>
                {
                    last.end = text.len()
                }
                _ => spans.push(span),
            }
        }
        (text, spans)
    }
}

/// Elements that never have a closing tag, so they open no styled stretch.
const VOID_TAGS: &[&str] = &[
    "br", "hr", "img", "wbr", "input", "meta", "link", "col", "area", "source",
];

fn tag(out: &mut Out, inner: &str) {
    let closing = inner.starts_with('/');
    let name: String = inner
        .trim_start_matches('/')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if closing {
        if let Some(i) = out.open.iter().rposition(|(n, _)| *n == name) {
            out.open.truncate(i);
        }
        if BLOCK_TAGS.contains(&name.as_str()) {
            break_line(out);
        }
        return;
    }
    match name.as_str() {
        "br" => out.push('\n'),
        // Cells after the first in a row are kept apart, since plain text has no columns.
        "td" | "th" if !(out.is_empty() || out.ends_with("\n")) => out.push_str(" | "),
        "hr" => {
            break_line(out);
            out.push_str("--\n");
        }
        block if BLOCK_TAGS.contains(&block) => break_line(out),
        _ => {}
    }
    if !VOID_TAGS.contains(&name.as_str()) && !inner.trim_end().ends_with('/') {
        let look = styled(out.look(), &name, inner);
        out.open.push((name, look));
    }
}

/// The look inside an opening tag: `base` changed by what the tag and its `color` and `style` attributes say.
fn styled(base: Look, name: &str, inner: &str) -> Look {
    let mut look = base;
    match name {
        "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "th" => look.bold = Some(true),
        "i" | "em" | "cite" => look.italic = Some(true),
        "u" | "ins" => look.underline = Some(true),
        "s" | "strike" | "del" => look.strike = Some(true),
        _ => {}
    }
    if let Some(parsed) = attr(inner, "color").and_then(color) {
        look.color = Some(parsed);
    }
    let decls = attr(inner, "style").unwrap_or_default().split(';');
    for (key, value) in decls.filter_map(|d| d.split_once(':')) {
        let value = value.trim().to_ascii_lowercase();
        match key.trim().to_ascii_lowercase().as_str() {
            "color" => look.color = color(&value).or(look.color),
            "font-weight" => {
                look.bold = Some(
                    matches!(value.as_str(), "bold" | "bolder")
                        || value.parse::<u32>().is_ok_and(|w| w >= 600),
                )
            }
            "font-style" => look.italic = Some(matches!(value.as_str(), "italic" | "oblique")),
            "text-decoration" | "text-decoration-line" => {
                let none = value == "none";
                let has = |w: &str| value.contains(w).then_some(true).or(none.then_some(false));
                look.underline = has("underline").or(look.underline);
                look.strike = has("line-through").or(look.strike);
            }
            "background-color" | "background" => look.highlight = color(&value).or(look.highlight),
            _ => {}
        }
    }
    look
}

fn color(text: &str) -> Option<Color> {
    match parse_paint(text) {
        Some(Paint::Color(value)) => Some(value),
        _ => None,
    }
}

/// The value of attribute `name` in the inside of a tag, quoted or not.
fn attr<'a>(inner: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(i) = inner[from..].find(name) {
        let at = from + i;
        from = at + name.len();
        let whole = inner[..at].ends_with(char::is_whitespace);
        let Some(rest) = inner[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if !whole {
            continue;
        }
        let rest = rest.trim_start();
        let quote = rest.chars().next()?;
        if quote == '"' || quote == '\'' {
            let body = &rest[1..];
            return body.find(quote).map(|end| &body[..end]);
        }
        return rest.split(char::is_whitespace).next();
    }
    None
}

fn break_line(out: &mut Out) {
    if !out.is_empty() && !out.ends_with("\n") {
        out.push('\n');
    }
}

fn push_text(out: &mut Out, raw: &str) {
    let decoded = decode_entities(raw);
    for ch in decoded.chars() {
        match ch {
            '\n' => out.push('\n'),
            ' ' | '\t' | '\r' if out.ends_with(" ") || out.ends_with("\n") || out.is_empty() => {}
            ' ' | '\t' | '\r' => out.push(' '),
            '\u{a0}' => out.push(' '),
            other => out.push(other),
        }
    }
}

/// Decodes HTML entities: the XML ones, `&nbsp;`, a few common named ones and numeric references.
pub(crate) fn decode_entities(text: &str) -> String {
    cardinal_readers::xml::unescape_with(text, |name| {
        NAMED.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    })
}

const NAMED: &[(&str, &str)] = &[
    ("nbsp", "\u{a0}"),
    ("middot", "·"),
    ("hellip", "…"),
    ("ndash", "–"),
    ("mdash", "—"),
    ("laquo", "«"),
    ("raquo", "»"),
    ("copy", "©"),
    ("rarr", "→"),
    ("larr", "←"),
];

/// Escapes plain text as an HTML label, the inverse of [`html_to_text`] for text without markup.
pub(crate) fn text_to_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\n' => out.push_str("<br>"),
            '"' => out.push('"'),
            other => match cardinal_core::codec::xml_entity(other) {
                Some(entity) => out.push_str(entity),
                None => out.push(other),
            },
        }
    }
    out
}

/// `text` as an HTML label with each span wrapped in a `<span>` whose inline style draws it, the inverse of
/// [`html_to_rich`].
pub(crate) fn rich_to_html(text: &str, spans: &[Span]) -> String {
    let mut out = String::new();
    let mut at = 0;
    for span in spans {
        if span.start < at || span.end > text.len() {
            continue;
        }
        out.push_str(&text_to_html(&text[at..span.start]));
        let mut css = Vec::new();
        if let Some(bold) = span.bold {
            css.push(["font-weight:normal", "font-weight:bold"][bold as usize].to_string());
        }
        if let Some(italic) = span.italic {
            css.push(["font-style:normal", "font-style:italic"][italic as usize].to_string());
        }
        let lines: Vec<&str> = [(span.underline, "underline"), (span.strike, "line-through")]
            .into_iter()
            .filter_map(|(on, name)| (on == Some(true)).then_some(name))
            .collect();
        if !lines.is_empty() {
            css.push(format!("text-decoration:{}", lines.join(" ")));
        }
        if let Some(color) = span.color {
            css.push(format!("color:{}", crate::style::format_color(color)));
        }
        if let Some(color) = span.highlight {
            css.push(format!(
                "background-color:{}",
                crate::style::format_color(color)
            ));
        }
        out.push_str(&format!(
            "<span style=\"{}\">{}</span>",
            css.join(";"),
            text_to_html(&text[span.start..span.end])
        ));
        at = span.end;
    }
    out.push_str(&text_to_html(&text[at..]));
    out
}

/// Tags that start a new line when they open, as they render as blocks in draw.io labels.
const BLOCK_TAGS: &[&str] = &[
    "div",
    "p",
    "li",
    "tr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "pre",
    "blockquote",
    "ul",
    "ol",
    "table",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_labels_keep_bold_italic_and_colored_stretches() {
        let (text, spans) = html_to_rich(
            r##"<div> <b>Order</b> of <i>many</i></div><div><font color="#cc0000">red</font> and <span style="font-weight: 700; color: rgb(0, 0, 255)">blue</span></div>"##,
        );
        assert_eq!(text, "Order of many\nred and blue");
        let got: Vec<_> = spans
            .iter()
            .map(|s| (&text[s.start..s.end], s.bold, s.italic, s.color))
            .collect();
        assert_eq!(
            got,
            vec![
                ("Order", Some(true), None, None),
                ("many", None, Some(true), None),
                ("red", None, None, Some(Color(204, 0, 0, 255))),
                ("blue", Some(true), None, Some(Color(0, 0, 255, 255))),
            ]
        );
    }

    #[test]
    fn stretches_can_turn_the_label_bold_off() {
        let (text, spans) =
            html_to_rich(r#"api<br><font style="font-size:9px;font-weight:normal">5 files</font>"#);
        assert_eq!(&text[spans[0].start..spans[0].end], "5 files");
        assert_eq!(spans[0].bold, Some(false));
    }

    #[test]
    fn written_stretches_read_back_the_same() {
        let text = "a <b> & c
next";
        let spans = vec![
            Span {
                start: 0,
                end: 5,
                bold: Some(true),
                underline: Some(true),
                highlight: Some(Color(255, 242, 168, 255)),
                ..Span::default()
            },
            Span {
                start: 8,
                end: 9,
                italic: Some(false),
                strike: Some(true),
                color: Some(Color(204, 0, 0, 255)),
                ..Span::default()
            },
        ];
        let html = rich_to_html(text, &spans);
        assert_eq!(html_to_rich(&html), (text.to_string(), spans));
    }

    #[test]
    fn plain_labels_have_no_spans() {
        assert_eq!(
            html_to_rich("a<br>b &amp; c"),
            ("a\nb & c".to_string(), vec![])
        );
    }
}

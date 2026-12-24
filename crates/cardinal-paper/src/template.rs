//! Templates as data: Markdown files (`templates/kinds/<language>/*.md`) with a frontmatter and three directives on
//! lines of their own, `::toc`, `::pagebreak`, `::diagram`, `::dictionary`, `::ddl [dialect]`, `::check`, `::entities` and
//! `::adr`, read into the blocks of a new paper; the ones that read a model start unlinked.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use cardinal_core::model::{Flag, Mark, RichText, Span, NOTE_EDGE};
use cardinal_core::paper::{BlockKind, CalloutTone, Paper};
use cardinal_core::project::ModelId;
use markdown::mdast::Node;
use markdown::ParseOptions;

use crate::PaperError;

/// Every bundled template's entries, one per language, in gallery order.
macro_rules! builtin {
    ($($slug:literal),* $(,)?) => {
        &[$(
            ("en", $slug, include_str!(concat!("../templates/kinds/en/", $slug, ".md"))),
            ("es", $slug, include_str!(concat!("../templates/kinds/es/", $slug, ".md"))),
            ("it", $slug, include_str!(concat!("../templates/kinds/it/", $slug, ".md"))),
            ("pt-BR", $slug, include_str!(concat!("../templates/kinds/pt-BR/", $slug, ".md"))),
        )*]
    };
}

/// Bundled templates: language, slug and Markdown source. Every language has the same slugs.
const BUILTIN: &[(&str, &str, &str)] = builtin![
    "em-branco",
    "documento-de-arquitetura",
    "especificacao-de-banco",
    "dicionario-de-dados",
    "registro-de-decisao",
    "proposta-tecnica",
    "plano-de-migracao",
    "relatorio-de-incidente",
    "manual-de-operacao",
    "requisitos",
    "uma-pagina",
    "perguntas-e-respostas",
    "checklist",
    "diario-de-bordo",
    "matriz-comparativa",
    "memorando",
    "fichas",
    "apresentacao",
    "onboarding-tecnico",
    "relatorio-de-entrega",
];

/// The language whose templates stand in for a language that has none.
const FALLBACK: &str = "en";

/// A document skeleton: what the gallery shows and the blocks a new paper starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub slug: String,
    pub title: String,
    pub description: String,
    /// The aesthetic it is shown in by default.
    pub aesthetic: String,
    /// The subject the gallery files it under, such as `architecture`. Empty for none.
    pub category: String,
    /// What kind of document it makes, printed on the cover and in the running header. The title when not given.
    pub kind: String,
    /// The name a new paper from it starts with. The title when not given.
    pub name: String,
    /// The cover's code and version a new paper starts with, such as `ADR-011` and `0.1`.
    pub code: String,
    pub version: String,
    /// Whether a new paper numbers its headings.
    pub numbering: bool,
    pub blocks: Vec<BlockKind>,
}

/// The bundled templates for `language`, or English ones when it has none, in gallery order.
pub fn builtin_templates(language: &str) -> Vec<Result<Template, PaperError>> {
    parsed(language)
        .iter()
        .map(|template| template.clone().map_err(PaperError::Template))
        .collect()
}

/// The bundled templates for `language`, in gallery order, shared instead of copied: the start screen lists
/// them on every frame it draws, and copying their blocks each time cost more than drawing the cards.
pub fn builtin_templates_shared(language: &str) -> Arc<Vec<Result<Template, String>>> {
    parsed(language)
}

/// The slug and title of every bundled template for `language` that reads, in gallery order, without copying their
/// blocks.
pub fn builtin_template_titles(language: &str) -> Vec<(String, String)> {
    parsed(language)
        .iter()
        .filter_map(|template| template.as_ref().ok())
        .map(|template| (template.slug.clone(), template.title.clone()))
        .collect()
}

/// The text of a template error, which [`builtin_templates`] wraps again.
fn message(error: PaperError) -> String {
    match error {
        PaperError::Template(text) => text,
        other => other.to_string(),
    }
}

/// The bundled templates for `language`, parsed on first use. Views ask for them on every frame, and parsing the 18
/// of a language took 10 to 20 ms each time.
fn parsed(language: &str) -> Arc<Vec<Result<Template, String>>> {
    static PARSED: OnceLock<Mutex<HashMap<&'static str, Arc<Vec<Result<Template, String>>>>>> =
        OnceLock::new();
    let language = BUILTIN
        .iter()
        .map(|(lang, _, _)| *lang)
        .find(|lang| *lang == language)
        .unwrap_or(FALLBACK);
    let parse = || {
        Arc::new(
            BUILTIN
                .iter()
                .filter(|(lang, _, _)| *lang == language)
                .map(|(_, slug, text)| Template::parse(slug, text).map_err(message))
                .collect(),
        )
    };
    let Ok(mut cache) = PARSED.get_or_init(Mutex::default).lock() else {
        return parse();
    };
    cache.entry(language).or_insert_with(parse).clone()
}

impl Template {
    /// Reads a template from its Markdown source.
    pub fn parse(slug: &str, text: &str) -> Result<Self, PaperError> {
        let mut options = ParseOptions::gfm();
        options.constructs.frontmatter = true;
        let text = inline_notes(text);
        let root = markdown::to_mdast(&text, &options)
            .map_err(|e| PaperError::Template(format!("{slug}: {e}")))?;
        let mut template = Template {
            slug: slug.to_string(),
            title: String::new(),
            description: String::new(),
            aesthetic: String::new(),
            category: String::new(),
            kind: String::new(),
            name: String::new(),
            code: String::new(),
            version: String::new(),
            numbering: true,
            blocks: Vec::new(),
        };
        let nodes = root.children().map(Vec::as_slice).unwrap_or_default();
        let notes: Notes = nodes
            .iter()
            .filter_map(|node| match node {
                Node::FootnoteDefinition(note) => {
                    Some((note.identifier.as_str(), note.children.as_slice()))
                }
                _ => None,
            })
            .collect();
        for node in nodes {
            if let Node::Yaml(yaml) = node {
                template.frontmatter(&yaml.value);
            } else {
                flow(node, &notes, &mut template.blocks);
            }
        }
        if template.title.is_empty() {
            return Err(PaperError::Template(format!("{slug}: no title")));
        }
        if template.kind.is_empty() {
            template.kind = template.title.clone();
        }
        if template.name.is_empty() {
            template.name = template.title.clone();
        }
        Ok(template)
    }

    fn frontmatter(&mut self, text: &str) {
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim().trim_matches('"').to_string();
            match key.trim() {
                "title" => self.title = value,
                "description" => self.description = value,
                "aesthetic" => self.aesthetic = value,
                "category" => self.category = value,
                "kind" => self.kind = value,
                "name" => self.name = value,
                "code" => self.code = value,
                "version" => self.version = value,
                "numbering" => self.numbering = value != "false",
                _ => {}
            }
        }
    }

    /// A new paper `id` called `name` with this template's blocks, aesthetic, cover labels and numbering.
    pub fn paper(&self, id: ModelId, name: impl Into<String>) -> Paper {
        let mut paper = Paper::new(id, name);
        paper.props.template = self.slug.clone();
        paper.props.aesthetic = self.aesthetic.clone();
        paper.props.code = self.code.clone();
        paper.props.version = self.version.clone();
        paper.props.numbering = self.numbering;
        for kind in &self.blocks {
            paper.push(kind.clone());
        }
        paper
    }
}

/// The footnote definitions of a source, by their label.
type Notes<'a> = HashMap<&'a str, &'a [Node]>;

/// The label of the references inline footnotes are rewritten into.
const INLINE_NOTE: &str = "cardinal-inline-note-";

/// `text` with Pandoc's inline footnotes, `^[note]`, which the parser does not know, rewritten as references with
/// their definitions at the end. Code is left alone.
fn inline_notes(text: &str) -> Cow<'_, str> {
    if !text.contains("^[") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut definitions = String::new();
    let mut count = 0;
    let mut fence: Option<&str> = None;
    let mut rest = text;
    while !rest.is_empty() {
        let at_line_start = out.is_empty() || out.ends_with('\n');
        if at_line_start {
            let line = rest.split_inclusive('\n').next().unwrap_or(rest);
            let trimmed = line.trim_start_matches([' ', '>']);
            let mark = ["```", "~~~"]
                .into_iter()
                .find(|mark| trimmed.starts_with(mark));
            if fence.is_some() || mark.is_some() {
                fence = match fence {
                    Some(open) if mark == Some(open) => None,
                    Some(open) => Some(open),
                    None => mark,
                };
                out.push_str(line);
                rest = rest.get(line.len()..).unwrap_or_default();
                continue;
            }
        }
        let taken = if rest.starts_with('\\') {
            rest.chars().take(2).map(char::len_utf8).sum()
        } else if rest.starts_with('`') {
            code_span(rest)
        } else if let Some((body, length)) = inline_note(rest) {
            count += 1;
            out.push_str(&format!("[^{INLINE_NOTE}{count}]"));
            definitions.push_str(&format!(
                "\n\n[^{INLINE_NOTE}{count}]: {}",
                body.replace('\n', " ")
            ));
            rest = rest.get(length..).unwrap_or_default();
            continue;
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        out.push_str(rest.get(..taken).unwrap_or_default());
        rest = rest.get(taken..).unwrap_or_default();
    }
    out.push_str(&definitions);
    Cow::Owned(out)
}

/// The bytes of the code span `text` starts with, or of its opening backticks when nothing closes it.
fn code_span(text: &str) -> usize {
    let ticks = text.len() - text.trim_start_matches('`').len();
    let fence = "`".repeat(ticks);
    text.get(ticks..)
        .and_then(|rest| rest.find(&fence))
        .map_or(ticks, |found| found + 2 * ticks)
}

/// The body of the inline footnote `text` starts with and the bytes it takes; a blank line ends no note.
fn inline_note(text: &str) -> Option<(&str, usize)> {
    let inner = text.strip_prefix("^[")?;
    let mut depth = 0;
    let mut escaped = false;
    for (at, c) in inner.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' if depth == 0 => {
                let body = inner.get(..at)?;
                return (!body.contains("\n\n")).then_some((body, at + 3));
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn flow(node: &Node, notes: &Notes, blocks: &mut Vec<BlockKind>) {
    match node {
        Node::Heading(heading) => blocks.push(BlockKind::Heading {
            level: heading.depth,
            text: inline(&heading.children, notes),
        }),
        Node::Paragraph(paragraph) => {
            let text = inline(&paragraph.children, notes);
            let directive = text.text.trim();
            let (name, argument) = directive
                .split_once(' ')
                .map_or((directive, ""), |(name, argument)| (name, argument.trim()));
            let model = ModelId::default();
            blocks.push(match name {
                "::toc" => BlockKind::Toc,
                "::pagebreak" => BlockKind::PageBreak,
                "::diagram" if argument.is_empty() => BlockKind::Diagram {
                    model,
                    width: 1.0,
                    crop: Default::default(),
                },
                "::dictionary" if argument.is_empty() => BlockKind::Dictionary { model },
                "::ddl" => BlockKind::Ddl {
                    model,
                    dialect: argument.to_string(),
                },
                "::check" if argument.is_empty() => BlockKind::Check { model },
                "::entities" if argument.is_empty() => BlockKind::Entities { model },
                "::adr" if argument.is_empty() => BlockKind::Adr,
                _ => BlockKind::Paragraph { text },
            });
        }
        Node::List(list) => items(&list.children, list.ordered, 0, notes, blocks),
        Node::Blockquote(quote) => blockquote(&quote.children, notes, blocks),
        Node::Code(code) => blocks.push(BlockKind::Code {
            lang: code.lang.clone().unwrap_or_default(),
            text: code.value.clone(),
        }),
        Node::ThematicBreak(_) => blocks.push(BlockKind::Divider),
        Node::Table(table) => {
            let rows = table
                .children
                .iter()
                .map(|row| {
                    row.children()
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                        .iter()
                        .map(|cell| {
                            inline(
                                cell.children().map(Vec::as_slice).unwrap_or_default(),
                                notes,
                            )
                        })
                        .collect()
                })
                .collect();
            blocks.push(BlockKind::Table { rows });
        }
        _ => {}
    }
}

/// A quote block per paragraph, or, under a GitHub alert marker such as `[!NOTE]`, one callout holding them all.
fn blockquote(children: &[Node], notes: &Notes, blocks: &mut Vec<BlockKind>) {
    let mut paragraphs = children.iter().filter_map(|child| match child {
        Node::Paragraph(paragraph) => Some(inline(&paragraph.children, notes)),
        _ => None,
    });
    let Some(first) = paragraphs.next() else {
        return;
    };
    let Some((tone, start)) = alert(&first.text) else {
        blocks.extend(
            std::iter::once(first)
                .chain(paragraphs)
                .map(|text| BlockKind::Quote { text }),
        );
        return;
    };
    let mut text = suffix(&first, start);
    for part in paragraphs {
        if text.text.is_empty() {
            text = part;
            continue;
        }
        let at = text.text.len() + 2;
        text.text.push_str("\n\n");
        text.text.push_str(&part.text);
        text.spans.extend(part.spans.into_iter().map(|mut span| {
            span.start += at;
            span.end += at;
            span
        }));
    }
    blocks.push(BlockKind::Callout { tone, text });
}

/// The tone of an alert marker alone on the first line of `text`, and where the text after that line starts.
fn alert(text: &str) -> Option<(CalloutTone, usize)> {
    let (marker, start) = text
        .split_once('\n')
        .map_or((text, text.len()), |(marker, _)| (marker, marker.len() + 1));
    let name = marker.trim().strip_prefix("[!")?.strip_suffix(']')?;
    let tone = match name.to_ascii_uppercase().as_str() {
        "NOTE" => CalloutTone::Note,
        "TIP" => CalloutTone::Tip,
        "WARNING" | "IMPORTANT" => CalloutTone::Warning,
        "CAUTION" => CalloutTone::Danger,
        _ => return None,
    };
    Some((tone, start))
}

/// `text` from byte `start` on, with its styled stretches.
fn suffix(text: &RichText, start: usize) -> RichText {
    let mut rest = RichText::new(text.text.get(start..).unwrap_or_default());
    rest.spans = text
        .spans
        .iter()
        .filter(|span| span.end > start)
        .map(|span| Span {
            start: span.start.saturating_sub(start),
            end: span.end - start,
            ..span.clone()
        })
        .collect();
    rest
}

fn items(nodes: &[Node], ordered: bool, level: u8, notes: &Notes, blocks: &mut Vec<BlockKind>) {
    for node in nodes {
        let Node::ListItem(item) = node else {
            continue;
        };
        let mut text = RichText::new("");
        let mut nested = Vec::new();
        for child in &item.children {
            match child {
                Node::Paragraph(paragraph) => {
                    let part = inline(&paragraph.children, notes);
                    text = if text.text.is_empty() {
                        part
                    } else {
                        let mut joined = text;
                        let at = joined.text.len() + 1;
                        joined.text.push(' ');
                        joined.text.push_str(&part.text);
                        joined.spans.extend(part.spans.into_iter().map(|mut s| {
                            s.start += at;
                            s.end += at;
                            s
                        }));
                        joined
                    };
                }
                Node::List(list) => nested.push(list),
                _ => {}
            }
        }
        blocks.push(BlockKind::ListItem {
            ordered,
            level,
            text,
        });
        for list in nested {
            items(
                &list.children,
                list.ordered,
                level.saturating_add(1),
                notes,
                blocks,
            );
        }
    }
}

/// Text with its bold, italic and struck-through stretches, and its footnotes.
fn inline(nodes: &[Node], notes: &Notes) -> RichText {
    let mut text = String::new();
    let mut marks: Vec<(Range<usize>, Mark)> = Vec::new();
    collect(nodes, notes, &mut text, &mut marks);
    let mut rich = RichText::new(&text);
    for (range, mark) in marks {
        rich.mark(range, mark);
    }
    rich
}

fn collect(
    nodes: &[Node],
    notes: &Notes,
    text: &mut String,
    marks: &mut Vec<(Range<usize>, Mark)>,
) {
    for node in nodes {
        let flag = match node {
            Node::Text(plain) => {
                text.push_str(&plain.value);
                continue;
            }
            Node::InlineCode(code) => {
                text.push_str(&code.value);
                continue;
            }
            Node::Break(_) => {
                text.push('\n');
                continue;
            }
            Node::Link(link) if link.url.starts_with('#') || link.url.starts_with("doc:") => {
                text.push('[');
                collect(&link.children, notes, text, marks);
                text.push_str(&format!("]({})", link.url));
                continue;
            }
            Node::FootnoteReference(reference) => {
                let Some(body) = notes.get(reference.identifier.as_str()) else {
                    continue;
                };
                let start = text.len();
                text.push(NOTE_EDGE);
                let opened = text.len();
                for part in *body {
                    if text.len() > opened {
                        text.push(' ');
                    }
                    // A definition may not refer to further notes, which also keeps one from holding itself.
                    collect(std::slice::from_ref(part), &Notes::new(), text, marks);
                }
                marks.push((start..text.len(), Mark::Note(true)));
                text.push(NOTE_EDGE);
                continue;
            }
            Node::Strong(_) => Some(Flag::Bold),
            Node::Emphasis(_) => Some(Flag::Italic),
            Node::Delete(_) => Some(Flag::Strike),
            _ => None,
        };
        let start = text.len();
        collect(
            node.children().map(Vec::as_slice).unwrap_or_default(),
            notes,
            text,
            marks,
        );
        if let Some(flag) = flag {
            marks.push((start..text.len(), Mark::Set(flag, true)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_live_directives_start_unlinked() {
        let source = "---
title: Teste
---

::dictionary

::ddl mysql

::check

::entities

::adr

::dictionary Loja
";
        let template = Template::parse("teste", source).unwrap();
        let none = ModelId::default();
        assert_eq!(
            template.blocks[0],
            BlockKind::Dictionary {
                model: none.clone()
            }
        );
        assert_eq!(
            template.blocks[1],
            BlockKind::Ddl {
                model: none.clone(),
                dialect: "mysql".into()
            }
        );
        assert_eq!(
            template.blocks[2],
            BlockKind::Check {
                model: none.clone()
            }
        );
        assert_eq!(template.blocks[3], BlockKind::Entities { model: none });
        assert_eq!(template.blocks[4], BlockKind::Adr);
        assert!(matches!(template.blocks[5], BlockKind::Paragraph { .. }));
    }

    #[test]
    fn directives_frontmatter_and_inline_styles_are_read() {
        let source = "---\ntitle: Teste\naesthetic: especime\ncategory: architecture\n---\n\n# Um **forte** e *leve*\n\n::toc\n\n::pagebreak\n\n::diagram\n\n- a\n  - b\n1. c\n\n> citação\n\n---\n\n| x | y |\n|---|---|\n| 1 | 2 |\n";
        let template = Template::parse("teste", source).unwrap();
        assert_eq!(template.title, "Teste");
        assert_eq!(template.aesthetic, "especime");
        assert_eq!(template.category, "architecture");
        let BlockKind::Heading { level: 1, text } = &template.blocks[0] else {
            panic!("expected a heading, got {:?}", template.blocks[0]);
        };
        assert_eq!(text.text, "Um forte e leve");
        assert!(text.has(3..8, Flag::Bold, false));
        assert!(text.has(11..15, Flag::Italic, false));
        assert_eq!(template.blocks[1], BlockKind::Toc);
        assert_eq!(template.blocks[2], BlockKind::PageBreak);
        assert!(
            matches!(&template.blocks[3], BlockKind::Diagram { model, .. } if model.0.is_empty())
        );
        assert!(matches!(
            &template.blocks[4],
            BlockKind::ListItem {
                ordered: false,
                level: 0,
                ..
            }
        ));
        assert!(matches!(
            &template.blocks[5],
            BlockKind::ListItem {
                ordered: false,
                level: 1,
                ..
            }
        ));
        assert!(matches!(
            &template.blocks[6],
            BlockKind::ListItem {
                ordered: true,
                level: 0,
                ..
            }
        ));
        assert!(matches!(&template.blocks[7], BlockKind::Quote { .. }));
        assert_eq!(template.blocks[8], BlockKind::Divider);
        assert!(matches!(&template.blocks[9], BlockKind::Table { rows } if rows.len() == 2));
    }

    #[test]
    fn an_important_alert_reads_as_a_warning_and_an_unknown_one_stays_a_quote() {
        let source = "---\ntitle: t\n---\n\n> [!important]\n> a\n>\n> b\n\n> [!FOO]\n> c\n";
        let template = Template::parse("t", source).unwrap();
        assert_eq!(
            template.blocks,
            vec![
                BlockKind::Callout {
                    tone: CalloutTone::Warning,
                    text: RichText::new("a\n\nb"),
                },
                BlockKind::Quote {
                    text: RichText::new("[!FOO]\nc"),
                },
            ]
        );
    }

    #[test]
    fn every_language_offers_the_same_templates_and_others_fall_back_to_english() {
        let slugs = |language: &str| -> Vec<String> {
            builtin_templates(language)
                .into_iter()
                .map(|t| t.unwrap().slug)
                .collect()
        };
        for language in ["es", "it", "pt-BR"] {
            assert_eq!(slugs(language), slugs("en"), "{language}");
        }
        let english: Vec<_> = builtin_templates("en")
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let unknown: Vec<_> = builtin_templates("xx")
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(unknown, english);
    }

    #[test]
    fn the_blank_template_is_one_empty_heading() {
        for language in ["en", "es", "it", "pt-BR"] {
            let blank = builtin_templates(language)
                .into_iter()
                .map(Result::unwrap)
                .find(|t| t.slug == "em-branco")
                .unwrap();
            assert_eq!(blank.blocks, vec![BlockKind::heading(1, "")], "{language}");
        }
    }

    #[test]
    fn the_frontmatter_sets_the_new_paper_s_cover_labels_and_numbering() {
        let source = "---
title: Registro de decisão (ADR)
kind: Registro de decisão
name: Particionar eventos
code: ADR-011
version: 0.1
numbering: false
---

# Contexto
";
        let template = Template::parse("adr", source).unwrap();
        assert_eq!(template.kind, "Registro de decisão");
        assert_eq!(template.name, "Particionar eventos");
        let paper = template.paper(ModelId("m1".into()), &template.name);
        assert_eq!(paper.name, "Particionar eventos");
        assert_eq!(paper.props.code, "ADR-011");
        assert_eq!(paper.props.version, "0.1");
        assert!(!paper.props.numbering);
    }

    #[test]
    fn kind_and_name_default_to_the_title() {
        let template = Template::parse(
            "x",
            "---
title: Requisitos
---
",
        )
        .unwrap();
        assert_eq!(template.kind, "Requisitos");
        assert_eq!(template.name, "Requisitos");
        assert!(template.numbering);
    }

    #[test]
    fn template_titles_match_the_parsed_templates_in_gallery_order() {
        for language in ["en", "pt-BR", "xx"] {
            let parsed: Vec<(String, String)> = builtin_templates(language)
                .into_iter()
                .map(|t| t.unwrap())
                .map(|t| (t.slug, t.title))
                .collect();
            assert_eq!(builtin_template_titles(language), parsed);
        }
    }

    #[test]
    fn reference_and_inline_footnotes_are_read_and_code_is_left_alone() {
        let source =
            "---\ntitle: t\n---\n\nA[^1] b^[two] `^[no]`\n\n```\n^[no]\n```\n\n[^1]: *one*\n";
        let template = Template::parse("t", source).unwrap();
        let BlockKind::Paragraph { text } = &template.blocks[0] else {
            panic!("expected a paragraph, got {:?}", template.blocks[0]);
        };
        let bodies: Vec<&str> = text
            .notes()
            .iter()
            .map(|note| &text.text[note.body.clone()])
            .collect();
        assert_eq!(bodies, vec!["one", "two"]);
        assert_eq!(text.without_notes(), "A b ^[no]");
        assert_eq!(
            template.blocks[1],
            BlockKind::Code {
                lang: String::new(),
                text: "^[no]".into()
            }
        );
        assert_eq!(template.blocks.len(), 2);
    }

    #[test]
    fn a_template_without_a_title_is_refused() {
        assert!(matches!(
            Template::parse("x", "# Só corpo\n"),
            Err(PaperError::Template(_))
        ));
    }
}

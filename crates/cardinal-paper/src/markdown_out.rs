//! A paper as Markdown in the dialect templates are written in (GFM plus the `::toc`, `::pagebreak` and
//! `::diagram` directives), for reading the document as text. Styles Markdown cannot write, such as colours and
//! underline, are dropped.

use std::ops::Range;

use cardinal_core::model::{RichText, NOTE_EDGE};
use cardinal_core::paper::{linked, Block, BlockId, BlockKind, CalloutTone, Linked, Paper};
use cardinal_core::project::Project;

use crate::live;
use crate::markup::{extension, runs_at};
use crate::Labels;

/// The Markdown of a paper and the lines each block took, counted from 0, end excluded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkdownText {
    pub lines: Vec<String>,
    pub blocks: Vec<(BlockId, Range<usize>)>,
}

impl MarkdownText {
    /// The lines block `block` took, when it is in the text.
    pub fn lines_of(&self, block: BlockId) -> Option<Range<usize>> {
        self.blocks
            .iter()
            .find(|(id, _)| *id == block)
            .map(|(_, lines)| lines.clone())
    }
}

/// Writes `paper` as Markdown; a diagram block names the model it draws from `project`, and a live block writes
/// what it shows now.
pub fn to_markdown(paper: &Paper, project: &Project, labels: &Labels) -> MarkdownText {
    let mut out = MarkdownText::default();
    let mut previous: Option<&Block> = None;
    for block in &paper.blocks {
        let in_list = |b: &Block| matches!(b.kind, BlockKind::ListItem { .. });
        let joined = previous.is_some_and(in_list) && in_list(block);
        if previous.is_some() && !joined {
            out.lines.push(String::new());
        }
        let start = out.lines.len();
        out.lines.extend(lines(block, paper, project, labels));
        out.blocks.push((block.id, start..out.lines.len()));
        previous = Some(block);
    }
    out
}

fn lines(block: &Block, paper: &Paper, project: &Project, labels: &Labels) -> Vec<String> {
    let text_lines = |prefix: &str, text: &RichText| -> Vec<String> {
        inline(text)
            .split('\n')
            .map(|line| format!("{prefix}{line}"))
            .collect()
    };
    match &block.kind {
        BlockKind::Heading { level, text } => {
            let hashes = "#".repeat(usize::from((*level).clamp(1, 6)));
            vec![format!("{hashes} {}", inline(text).replace('\n', " "))
                .trim_end()
                .to_string()]
        }
        BlockKind::Paragraph { text } => text_lines("", text),
        BlockKind::ListItem {
            ordered,
            level,
            text,
        } => {
            let indent = "  ".repeat(usize::from(*level).min(8));
            let marker = if *ordered { "1." } else { "-" };
            vec![format!(
                "{indent}{marker} {}",
                inline(text).replace('\n', " ")
            )]
        }
        BlockKind::Quote { text } => text_lines("> ", text),
        BlockKind::Callout { tone, text } => {
            let mut out = vec![format!("> [!{}]", alert(*tone))];
            if !text.text.is_empty() {
                out.extend(text_lines("> ", text));
            }
            out
        }
        BlockKind::Code { lang, text } => {
            let mut out = vec![format!("```{lang}")];
            out.extend(text.split('\n').map(str::to_string));
            out.push("```".into());
            out
        }
        BlockKind::Divider => vec!["---".into()],
        BlockKind::PageBreak => vec!["::pagebreak".into()],
        BlockKind::Toc => vec!["::toc".into()],
        BlockKind::Image { picture, caption } => vec![format!(
            "![{caption}](images/{}.{})",
            block.id.0,
            extension(picture.mime())
        )],
        BlockKind::Diagram { model, width, .. } => {
            let mut line = String::from("::diagram");
            let found = (!model.0.is_empty())
                .then(|| linked(project, model))
                .and_then(|link| match link {
                    Linked::Found(found) => Some(found),
                    Linked::Missing => None,
                });
            if let Some(found) = found {
                line.push(' ');
                line.push_str(&found.diagram.name);
            }
            if *width < 0.995 {
                line.push_str(&format!(" width={:.0}%", width * 100.0));
            }
            vec![line]
        }
        BlockKind::Dictionary { .. }
        | BlockKind::Ddl { .. }
        | BlockKind::Check { .. }
        | BlockKind::Entities { .. }
        | BlockKind::Adr => live::markdown(&block.kind, paper, project, labels),
        BlockKind::Table { rows } => table(rows),
    }
}

/// The name GitHub gives the alert of `tone`; its `CAUTION` is the red one.
fn alert(tone: CalloutTone) -> &'static str {
    match tone {
        CalloutTone::Note => "NOTE",
        CalloutTone::Tip => "TIP",
        CalloutTone::Warning => "WARNING",
        CalloutTone::Danger => "CAUTION",
    }
}

fn table(rows: &[Vec<RichText>]) -> Vec<String> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let row = |cells: &Vec<RichText>| -> Vec<String> {
        (0..columns)
            .map(|i| cells.get(i).map(inline).unwrap_or_default())
            .collect()
    };
    pipe_table(rows.iter().map(row).collect())
}

/// A pipe table of `rows`, the first being the header; empty when there are no columns.
pub(crate) fn pipe_table(rows: Vec<Vec<String>>) -> Vec<String> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return Vec::new();
    }
    let row = |cells: &Vec<String>| -> String {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| cell.replace('\n', " ").replace('|', "\\|"))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut out = Vec::new();
    let mut iter = rows.iter();
    if let Some(head) = iter.next() {
        out.push(row(head));
        out.push(format!("|{}", "---|".repeat(columns)));
    }
    out.extend(iter.map(row));
    out
}

/// Styled text with bold as `**`, italic as `*` and footnotes inline as `^[note]`.
fn inline(text: &RichText) -> String {
    let notes = text.notes();
    let mut out = String::new();
    let mut body = String::new();
    let mut open: Option<usize> = None;
    for (start, run, span) in runs_at(text) {
        let note = notes.iter().position(|note| {
            note.full.start <= start && start < note.body.end.max(note.body.start)
        });
        if open != note {
            if open.is_some() {
                push_note(&mut out, &std::mem::take(&mut body));
            }
            open = note;
        }
        // Written as is, a literal `^[` would read back as a footnote.
        let run = run.replace(NOTE_EDGE, "").replace("^[", "\\^[");
        let bold = span.is_some_and(|s| s.bold == Some(true)) && !run.trim().is_empty();
        let italic = span.is_some_and(|s| s.italic == Some(true)) && !run.trim().is_empty();
        let marks = match (bold, italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        let out = if open.is_some() { &mut body } else { &mut out };
        out.push_str(marks);
        out.push_str(&run);
        out.push_str(marks);
    }
    if open.is_some() {
        push_note(&mut out, &body);
    }
    out
}

/// An inline footnote. Brackets that do not pair up are escaped, or the note would end early or run on.
fn push_note(out: &mut String, body: &str) {
    let mut depth = 0_i32;
    let paired = body.chars().all(|c| {
        depth += match c {
            '[' => 1,
            ']' => -1,
            _ => 0,
        };
        depth >= 0
    }) && depth == 0;
    let body = body.replace('\n', " ");
    let body = if paired {
        body
    } else {
        body.replace('[', "\\[").replace(']', "\\]")
    };
    out.push_str("^[");
    out.push_str(&body);
    out.push(']');
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::model::{Diagram, DiagramKind, Flag, Mark};
    use cardinal_core::project::ModelId;

    #[test]
    fn blocks_become_markdown_lines_with_their_ranges() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        let heading = paper.push(BlockKind::heading(2, "Visão"));
        let mut text = RichText::new("quatro containers aqui");
        text.mark(0..17, Mark::Set(Flag::Bold, true));
        let paragraph = paper.push(BlockKind::Paragraph { text });
        let first = paper.push(BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: RichText::new("a"),
        });
        let second = paper.push(BlockKind::ListItem {
            ordered: false,
            level: 1,
            text: RichText::new("b"),
        });
        let diagram = paper.push(BlockKind::Diagram {
            model,
            width: 0.75,
            crop: Default::default(),
        });
        let table = paper.push(BlockKind::Table {
            rows: vec![
                vec![RichText::new("ID"), RichText::new("Meta")],
                vec![RichText::new("RNF-01"), RichText::new("8 s")],
            ],
        });
        paper.push(BlockKind::PageBreak);
        let text = to_markdown(&paper, &project, &Labels::default());
        assert_eq!(
            text.lines,
            vec![
                "## Visão",
                "",
                "**quatro containers** aqui",
                "",
                "- a",
                "  - b",
                "",
                "::diagram Containers width=75%",
                "",
                "| ID | Meta |",
                "|---|---|",
                "| RNF-01 | 8 s |",
                "",
                "::pagebreak",
            ]
        );
        assert_eq!(text.lines_of(heading), Some(0..1));
        assert_eq!(text.lines_of(paragraph), Some(2..3));
        assert_eq!(text.lines_of(first), Some(4..5));
        assert_eq!(text.lines_of(second), Some(5..6));
        assert_eq!(text.lines_of(diagram), Some(7..8));
        assert_eq!(text.lines_of(table), Some(9..12));
    }

    #[test]
    fn callouts_of_every_tone_round_trip_as_github_alerts() {
        let project = Project::new("p");
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        for tone in CalloutTone::ALL {
            let mut text = RichText::new("first line\nsecond bold");
            text.mark(18..22, Mark::Set(Flag::Bold, true));
            paper.push(BlockKind::Callout { tone, text });
        }
        paper.push(BlockKind::Callout {
            tone: CalloutTone::Tip,
            text: RichText::new(""),
        });
        let lines = to_markdown(&paper, &project, &Labels::default()).lines;
        assert_eq!(
            &lines[..4],
            ["> [!NOTE]", "> first line", "> second **bold**", ""]
        );
        let source = format!("---\ntitle: t\n---\n\n{}", lines.join("\n"));
        let read = crate::template::Template::parse("t", &source).unwrap();
        let written: Vec<_> = paper.blocks.iter().map(|b| b.kind.clone()).collect();
        assert_eq!(read.blocks, written);
    }

    #[test]
    fn footnotes_round_trip_as_inline_notes() {
        let project = Project::new("p");
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        let mut text = RichText::new("Claim and more.");
        let caret = text.add_note(5..5).unwrap();
        assert!(text.replace(caret..caret, "see the [log] here", &[]));
        text.mark(caret..caret + 3, Mark::Set(Flag::Bold, true));
        let end = text.text.len() - 1;
        let caret = text.add_note(end..end).unwrap();
        assert!(text.replace(caret..caret, "unpaired ] one", &[]));
        paper.push(BlockKind::Paragraph { text });
        let lines = to_markdown(&paper, &project, &Labels::default()).lines;
        assert_eq!(
            lines,
            ["Claim^[**see** the [log] here] and more^[unpaired \\] one]."]
        );
        let source = format!("---\ntitle: t\n---\n\n{}", lines.join("\n"));
        let read = crate::template::Template::parse("t", &source).unwrap();
        assert_eq!(read.blocks, vec![paper.blocks[0].kind.clone()]);
    }

    #[test]
    fn a_diagram_block_without_a_model_is_a_bare_directive() {
        let project = Project::new("p");
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        paper.push(BlockKind::Diagram {
            model: ModelId::default(),
            width: 1.0,
            crop: Default::default(),
        });
        assert_eq!(
            to_markdown(&paper, &project, &Labels::default()).lines,
            vec!["::diagram"]
        );
    }
}

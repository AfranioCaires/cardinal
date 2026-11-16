//! Markdown renderer for the data dictionary [`Doc`](super::Doc).

use cardinal_core::*;
use cardinal_i18n::tr;

use super::build;

/// Escapes `s` for a Markdown table cell: pipes are escaped and line breaks become `<br>`.
fn md_cell(text: &str) -> String {
    text.replace('|', "\\|")
        .replace("\r\n", "\n")
        .replace('\n', "<br>")
}

/// Keeps line breaks in running text by ending each line with two spaces.
fn md_text(text: &str) -> String {
    text.lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("  \n")
}

/// Renders the data dictionary of `d` as Markdown, with pipe tables for the grids.
pub fn dictionary_markdown(diagram: &Diagram) -> String {
    let doc = build(diagram);
    let mut text = format!("# {}\n\n", tr!("interop.dict.title", title = doc.title));
    text.push_str(&format!("**{}**", doc.kind));
    if !doc.author.is_empty() {
        text.push_str(&tr!("interop.dict.author", author = doc.author));
    }
    text.push_str("\n\n");
    if !doc.notes.is_empty() {
        text.push_str(&format!("{}\n\n", md_text(&doc.notes)));
    }
    for part in &doc.parts {
        text.push_str(&format!("## {}\n\n", part.title));
        if part.sections.is_empty() {
            text.push_str(&format!("_{}_\n\n", tr!("interop.dict.no_items")));
        }
        for s in &part.sections {
            text.push_str(&format!("### {}", s.title));
            if let Some(t) = &s.tag {
                text.push_str(&format!(" _({t})_"));
            }
            text.push_str("\n\n");
            if !s.desc.is_empty() {
                text.push_str(&format!("{}\n\n", md_text(&s.desc)));
            }
            for (k, v) in &s.facts {
                text.push_str(&format!("- **{k}:** {v}\n"));
            }
            if !s.facts.is_empty() {
                text.push('\n');
            }
            if !s.bullets.is_empty() {
                text.push_str(&format!("**{}:**\n\n", s.bullets_title));
                for b in &s.bullets {
                    text.push_str(&format!("- {b}\n"));
                }
                text.push('\n');
            }
            if let Some(grid) = &s.grid {
                text.push_str(&format!("| {} |\n", grid.headers.join(" | ")));
                text.push_str(&format!(
                    "|{}\n",
                    grid.headers.iter().map(|_| " --- |").collect::<String>()
                ));
                for r in &grid.rows {
                    text.push_str(&format!(
                        "| {} |\n",
                        r.iter().map(|c| md_cell(c)).collect::<Vec<_>>().join(" | ")
                    ));
                }
                text.push('\n');
            }
        }
    }
    text
}

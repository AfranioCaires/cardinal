//! Markdown renderer for the data dictionary [`Doc`](super::Doc).

use cardinal_core::*;
use cardinal_i18n::tr;

use super::build;

/// Escapes `text` for a Markdown table cell: pipes are escaped and line breaks become `<br>`.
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

/// Renders the data dictionary of `diagram` as Markdown, with pipe tables for the grids.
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
        for section in &part.sections {
            text.push_str(&format!("### {}", section.title));
            if let Some(tag) = &section.tag {
                text.push_str(&format!(" _({tag})_"));
            }
            text.push_str("\n\n");
            if !section.desc.is_empty() {
                text.push_str(&format!("{}\n\n", md_text(&section.desc)));
            }
            for (k, v) in &section.facts {
                text.push_str(&format!("- **{k}:** {v}\n"));
            }
            if !section.facts.is_empty() {
                text.push('\n');
            }
            if !section.bullets.is_empty() {
                text.push_str(&format!("**{}:**\n\n", section.bullets_title));
                for bullet in &section.bullets {
                    text.push_str(&format!("- {bullet}\n"));
                }
                text.push('\n');
            }
            if let Some(grid) = &section.grid {
                text.push_str(&format!("| {} |\n", grid.headers.join(" | ")));
                text.push_str(&format!(
                    "|{}\n",
                    grid.headers.iter().map(|_| " --- |").collect::<String>()
                ));
                for row in &grid.rows {
                    text.push_str(&format!(
                        "| {} |\n",
                        row.iter()
                            .map(|c| md_cell(c))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    ));
                }
                text.push('\n');
            }
        }
    }
    text
}

//! Markdown renderer for the data dictionary [`Doc`](super::Doc).

use cardinal_core::*;
use cardinal_i18n::tr;

use super::build;

/// Escapes `s` for a Markdown table cell: pipes are escaped and line breaks become `<br>`.
fn md_cell(s: &str) -> String {
    s.replace('|', "\\|")
        .replace("\r\n", "\n")
        .replace('\n', "<br>")
}

/// Keeps line breaks in running text by ending each line with two spaces.
fn md_text(s: &str) -> String {
    s.lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("  \n")
}

/// Renders the data dictionary of `d` as Markdown, with pipe tables for the grids.
pub fn dictionary_markdown(d: &Diagram) -> String {
    let doc = build(d);
    let mut o = format!("# {}\n\n", tr!("interop.dict.title", title = doc.title));
    o.push_str(&format!("**{}**", doc.kind));
    if !doc.author.is_empty() {
        o.push_str(&tr!("interop.dict.author", author = doc.author));
    }
    o.push_str("\n\n");
    if !doc.notes.is_empty() {
        o.push_str(&format!("{}\n\n", md_text(&doc.notes)));
    }
    for part in &doc.parts {
        o.push_str(&format!("## {}\n\n", part.title));
        if part.sections.is_empty() {
            o.push_str(&format!("_{}_\n\n", tr!("interop.dict.no_items")));
        }
        for s in &part.sections {
            o.push_str(&format!("### {}", s.title));
            if let Some(t) = &s.tag {
                o.push_str(&format!(" _({t})_"));
            }
            o.push_str("\n\n");
            if !s.desc.is_empty() {
                o.push_str(&format!("{}\n\n", md_text(&s.desc)));
            }
            for (k, v) in &s.facts {
                o.push_str(&format!("- **{k}:** {v}\n"));
            }
            if !s.facts.is_empty() {
                o.push('\n');
            }
            if !s.bullets.is_empty() {
                o.push_str(&format!("**{}:**\n\n", s.bullets_title));
                for b in &s.bullets {
                    o.push_str(&format!("- {b}\n"));
                }
                o.push('\n');
            }
            if let Some(g) = &s.grid {
                o.push_str(&format!("| {} |\n", g.headers.join(" | ")));
                o.push_str(&format!(
                    "|{}\n",
                    g.headers.iter().map(|_| " --- |").collect::<String>()
                ));
                for r in &g.rows {
                    o.push_str(&format!(
                        "| {} |\n",
                        r.iter().map(|c| md_cell(c)).collect::<Vec<_>>().join(" | ")
                    ));
                }
                o.push('\n');
            }
        }
    }
    o
}

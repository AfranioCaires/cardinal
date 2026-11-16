//! HTML renderer for the data dictionary [`Doc`](super::Doc).

use cardinal_core::*;
use cardinal_i18n::tr;

use super::build;
use cardinal_core::codec::escape_html as html_escape;

/// Embedded stylesheet: light and dark by `prefers-color-scheme`, and a print variant with forced light colors and page-break rules.
const CSS: &str = r#"
:root { color-scheme: light dark; --bg: #ffffff; --fg: #1d1f23; --muted: #5d6470; --line: #d9dde3; --head: #f3f5f8; --accent: #1f5fae; --tag: #e8eef8; }
@media (prefers-color-scheme: dark) {
  :root { --bg: #16181c; --fg: #e6e8eb; --muted: #a0a7b2; --line: #343944; --head: #20242b; --accent: #7fb0ff; --tag: #24324a; }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--fg); font: 15px/1.5 system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; }
main { max-width: 1100px; margin: 0 auto; padding: 32px 16px 64px; }
h1 { font-size: 1.7rem; margin: 0 0 4px; }
h2 { font-size: 1.25rem; margin: 40px 0 12px; padding-bottom: 6px; border-bottom: 2px solid var(--line); }
h3 { font-size: 1.05rem; margin: 28px 0 8px; color: var(--accent); }
.meta { color: var(--muted); margin: 0 0 16px; }
.tag { display: inline-block; margin-left: 8px; padding: 1px 8px; border-radius: 999px; background: var(--tag); color: var(--fg); font-size: .78rem; font-weight: 500; vertical-align: middle; }
.desc { white-space: pre-wrap; margin: 0 0 10px; }
.empty { color: var(--muted); font-style: italic; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 2px 12px; margin: 0 0 10px; }
dt { font-weight: 600; } dd { margin: 0; }
ul { margin: 4px 0 12px; padding-left: 22px; }
.wrap { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; margin: 6px 0 12px; font-size: .92rem; }
th, td { text-align: left; vertical-align: top; padding: 6px 10px; border: 1px solid var(--line); }
th { background: var(--head); font-weight: 600; }
td.code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: .86rem; white-space: nowrap; }
td.desc { white-space: pre-wrap; }
section { break-inside: avoid; page-break-inside: avoid; }
@media print {
  :root { --bg: #ffffff; --fg: #000000; --muted: #444444; --line: #999999; --head: #eeeeee; --accent: #000000; --tag: #eeeeee; color-scheme: light; }
  body { font-size: 10.5pt; }
  main { max-width: none; padding: 0; }
  h2 { break-after: avoid; page-break-after: avoid; }
  thead { display: table-header-group; }
  tr { break-inside: avoid; page-break-inside: avoid; }
  .wrap { overflow: visible; }
}
"#;

/// Renders the data dictionary of `diagram` as one self-contained HTML page (inline CSS, no scripts).
///
/// All text is escaped. The page `lang` follows the current UI language.
pub fn dictionary_html(diagram: &Diagram) -> String {
    let doc = build(diagram);
    let escape = html_escape;
    let mut text = format!("<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n", cardinal_i18n::language());
    text.push_str(&format!(
        "<title>{}</title>\n<style>{CSS}</style>\n</head>\n<body>\n<main>\n",
        escape(&tr!("interop.dict.title", title = doc.title))
    ));
    text.push_str(&format!(
        "<h1>{}</h1>\n<p class=\"meta\">{}",
        escape(&tr!("interop.dict.title", title = doc.title)),
        doc.kind
    ));
    if !doc.author.is_empty() {
        text.push_str(&escape(&tr!("interop.dict.author", author = doc.author)));
    }
    text.push_str("</p>\n");
    if !doc.notes.is_empty() {
        text.push_str(&format!("<p class=\"desc\">{}</p>\n", escape(&doc.notes)));
    }
    for part in &doc.parts {
        text.push_str(&format!("<h2>{}</h2>\n", part.title));
        if part.sections.is_empty() {
            text.push_str(&format!(
                "<p class=\"empty\">{}</p>\n",
                tr!("interop.dict.no_items")
            ));
        }
        for section in &part.sections {
            text.push_str("<section>\n");
            text.push_str(&format!("<h3>{}", escape(&section.title)));
            if let Some(tag) = &section.tag {
                text.push_str(&format!("<span class=\"tag\">{}</span>", escape(tag)));
            }
            text.push_str("</h3>\n");
            if !section.desc.is_empty() {
                text.push_str(&format!(
                    "<p class=\"desc\">{}</p>\n",
                    escape(&section.desc)
                ));
            }
            if !section.facts.is_empty() {
                text.push_str("<dl>");
                for (k, v) in &section.facts {
                    text.push_str(&format!("<dt>{}</dt><dd>{}</dd>", escape(k), escape(v)));
                }
                text.push_str("</dl>\n");
            }
            if !section.bullets.is_empty() {
                text.push_str(&format!(
                    "<p><strong>{}:</strong></p>\n<ul>\n",
                    section.bullets_title
                ));
                for bullet in &section.bullets {
                    text.push_str(&format!("<li>{}</li>\n", escape(bullet)));
                }
                text.push_str("</ul>\n");
            }
            if let Some(grid) = &section.grid {
                text.push_str("<div class=\"wrap\"><table>\n<thead><tr>");
                for title in &grid.headers {
                    text.push_str(&format!("<th scope=\"col\">{title}</th>"));
                }
                text.push_str("</tr></thead>\n<tbody>\n");
                for row in &grid.rows {
                    text.push_str("<tr>");
                    for (i, cell) in row.iter().enumerate() {
                        let header = grid.headers.get(i).copied();
                        let class = match (i, header) {
                            (0, _) => " class=\"code\"",
                            (_, Some(title)) if title == tr!("interop.dict.col_type") => {
                                " class=\"code\""
                            }
                            (_, Some(title)) if title == tr!("interop.dict.col_description") => {
                                " class=\"desc\""
                            }
                            _ => "",
                        };
                        text.push_str(&format!("<td{class}>{}</td>", escape(cell)));
                    }
                    text.push_str("</tr>\n");
                }
                text.push_str("</tbody>\n</table></div>\n");
            }
            text.push_str("</section>\n");
        }
    }
    text.push_str("</main>\n</body>\n</html>\n");
    text
}

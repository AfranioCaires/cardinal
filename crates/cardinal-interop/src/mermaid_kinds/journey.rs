use cardinal_core::extra::{mermaid as keys, set_or_remove};
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId};

use super::{add, body, fit, label, members, one_line, place, stack, unknown, GAP, INSET};
use crate::dsl::ParseError;

const SECTION: &str = "free_container";
const TASK: &str = "free_rounded_rectangle";

/// Builds a free diagram from `journey` text: sections become containers side by side, their tasks rounded boxes
/// from left to right, each keeping its score and actors in extra. The title is the diagram's name.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut diagram = Diagram::new(DiagramKind::Free, "");
    let mut errors = Vec::new();
    let mut kept = Vec::new();
    let mut section: Option<ElementId> = None;
    for statement in &body(text).1 {
        let (word, rest) = statement
            .text
            .split_once(char::is_whitespace)
            .unwrap_or((statement.text, ""));
        match word {
            "title" => diagram.name = label(rest),
            "section" => section = Some(add(&mut diagram, SECTION, &label(rest), None)),
            "accTitle:" | "accDescr:" => kept.push(statement.text.to_string()),
            _ => {
                let mut parts = statement.text.splitn(3, ':').map(str::trim);
                let (Some(task), Some(score)) = (parts.next(), parts.next()) else {
                    errors.push(unknown(statement));
                    continue;
                };
                let id = add(&mut diagram, TASK, &label(task), section);
                let Some(element) = diagram.get_mut(id) else {
                    continue;
                };
                element.extra.insert(keys::SCORE.into(), score.into());
                set_or_remove(
                    &mut element.extra,
                    keys::ACTORS,
                    parts.next().unwrap_or("").to_string(),
                );
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    set_or_remove(&mut diagram.extra, keys::STATEMENTS, kept.join("\n"));
    let loose: Vec<ElementId> = tasks(&diagram, None);
    let (mut x, _) = stack(&mut diagram, &loose, (40.0, 40.0), true);
    x += 40.0 + GAP;
    let sections: Vec<ElementId> = members(&diagram, None)
        .iter()
        .filter(|e| shapes::holds_others(e))
        .map(|e| e.id)
        .collect();
    for id in sections {
        let held = tasks(&diagram, Some(id));
        let size = stack(&mut diagram, &held, INSET, true);
        fit(&mut diagram, id, size);
        place(&mut diagram, id, x, 40.0);
        x += diagram.get(id).map_or(0.0, |e| e.bounds.w) + GAP;
    }
    Ok(diagram)
}

/// The tasks held by `holder`: its shapes other than containers.
fn tasks(diagram: &Diagram, holder: Option<ElementId>) -> Vec<ElementId> {
    members(diagram, holder)
        .iter()
        .filter(|e| !shapes::holds_others(e))
        .map(|e| e.id)
        .collect()
}

/// The line of a task: its text, score and actors.
fn task(element: &Element) -> String {
    let score = element.extra.get(keys::SCORE).map_or("3", String::as_str);
    let actors = element
        .extra
        .get(keys::ACTORS)
        .map(|a| format!(": {a}"))
        .unwrap_or_default();
    format!(
        "{}: {score}{actors}",
        one_line(&element.text).replace(':', " ")
    )
}

/// `diagram` as `journey` text: the name as its title, each container a section and every other shape a task.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let preamble = cardinal_core::extra::mermaid::write_preamble("", &diagram.extra);
    let mut out = format!("{preamble}{keyword}\n");
    if !diagram.name.trim().is_empty() {
        out.push_str(&format!("    title {}\n", one_line(&diagram.name)));
    }
    for statement in diagram
        .extra
        .get(keys::STATEMENTS)
        .into_iter()
        .flat_map(|s| s.lines())
    {
        out.push_str(&format!("    {statement}\n"));
    }
    for id in tasks(diagram, None) {
        if let Some(element) = diagram.get(id) {
            out.push_str(&format!("      {}\n", task(element)));
        }
    }
    for section in members(diagram, None)
        .iter()
        .filter(|e| shapes::holds_others(e))
    {
        out.push_str(&format!("    section {}\n", one_line(&section.text)));
        for id in tasks(diagram, Some(section.id)) {
            if let Some(element) = diagram.get(id) {
                out.push_str(&format!("      {}\n", task(element)));
            }
        }
    }
    out
}

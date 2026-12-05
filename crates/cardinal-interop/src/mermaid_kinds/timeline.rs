use cardinal_core::extra::{mermaid as keys, set_or_remove};
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId};

use super::{
    add, body, connect, fit, label, lines, members, one_line, place, stack, straighten, unknown,
    GAP, INSET,
};
use crate::dsl::ParseError;

const SECTION: &str = "free_container";
const PERIOD: &str = "free_rounded_rectangle";
const EVENT: &str = "free_rectangle";

/// Builds a free diagram from `timeline` text: periods become rounded boxes from left to right, each with its events
/// below it, linked to it; sections become containers around their periods. The title is the diagram's name.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut diagram = Diagram::new(DiagramKind::Free, "");
    let (header, statements) = body(text);
    set_or_remove(&mut diagram.extra, keys::DIRECTION, header.join(" "));
    let mut errors = Vec::new();
    let mut kept = Vec::new();
    let mut section: Option<ElementId> = None;
    let mut period: Option<ElementId> = None;
    for statement in &statements {
        let (word, rest) = statement
            .text
            .split_once(char::is_whitespace)
            .unwrap_or((statement.text, ""));
        match word {
            "title" => diagram.name = label(rest),
            "section" => section = Some(add(&mut diagram, SECTION, &label(rest), None)),
            "accTitle:" | "accDescr:" => kept.push(statement.text.to_string()),
            _ => {
                let mut parts = statement.text.split(':');
                let head = parts.next().unwrap_or("").trim();
                if !head.is_empty() {
                    period = Some(add(&mut diagram, PERIOD, &label(head), section));
                }
                let Some(from) = period else {
                    errors.push(unknown(statement));
                    continue;
                };
                for event in parts {
                    let event = add(&mut diagram, EVENT, &label(event), section);
                    connect(&mut diagram, from, event, false, false);
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    set_or_remove(&mut diagram.extra, keys::STATEMENTS, kept.join("\n"));
    let (top, _) = row(&mut diagram, None, (40.0, 40.0));
    let sections: Vec<ElementId> = members(&diagram, None)
        .iter()
        .filter(|e| shapes::holds_others(e))
        .map(|e| e.id)
        .collect();
    let mut x = 40.0 + top;
    for id in sections {
        let size = row(&mut diagram, Some(id), INSET);
        fit(&mut diagram, id, size);
        place(&mut diagram, id, x, 40.0);
        x += diagram.get(id).map_or(0.0, |e| e.bounds.w) + GAP;
    }
    straighten(&mut diagram);
    Ok(diagram)
}

/// The periods of `holder` and the events of each, in order.
fn periods(diagram: &Diagram, holder: Option<ElementId>) -> Vec<(ElementId, Vec<ElementId>)> {
    let links = lines(diagram);
    members(diagram, holder)
        .iter()
        .filter(|e| !shapes::holds_others(e) && !links.iter().any(|(_, _, to)| *to == e.id))
        .map(|period| {
            let events = links
                .iter()
                .filter(|(_, from, _)| *from == period.id)
                .map(|(_, _, to)| *to)
                .collect();
            (period.id, events)
        })
        .collect()
}

/// Lays the periods of `holder` out from `(x, y)` to the right, each above its events. Returns the size taken.
fn row(diagram: &mut Diagram, holder: Option<ElementId>, (x, y): (f32, f32)) -> (f32, f32) {
    let (mut w, mut h) = (0.0f32, 0.0f32);
    for (period, events) in periods(diagram, holder) {
        let column: Vec<ElementId> = std::iter::once(period).chain(events).collect();
        let size = stack(diagram, &column, (x + w, y), false);
        w += size.0 + GAP;
        h = h.max(size.1);
    }
    ((w - GAP).max(0.0), h)
}

/// `diagram` as `timeline` text: the name as its title, each container a section, each shape no line leads to a
/// period followed by the shapes its lines lead to as events.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let direction = diagram
        .extra
        .get(keys::DIRECTION)
        .map(|d| format!(" {d}"))
        .unwrap_or_default();
    let preamble = cardinal_core::extra::mermaid::write_preamble("", &diagram.extra);
    let mut out = format!("{preamble}{keyword}{direction}\n");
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
    let text = |id: &ElementId| {
        diagram
            .get(*id)
            .map(|e| one_line(&e.text))
            .unwrap_or_default()
    };
    let level = |holder: Option<ElementId>, pad: &str, out: &mut String| {
        for (period, events) in periods(diagram, holder) {
            out.push_str(&format!("{pad}{}", text(&period)));
            for event in &events {
                out.push_str(&format!(" : {}", text(event)));
            }
            out.push('\n');
        }
    };
    level(None, "    ", &mut out);
    for section in members(diagram, None)
        .iter()
        .filter(|e| shapes::holds_others(e))
    {
        out.push_str(&format!("    section {}\n", one_line(&section.text)));
        level(Some(section.id), "        ", &mut out);
    }
    out
}

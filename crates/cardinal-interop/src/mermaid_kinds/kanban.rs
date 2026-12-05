use cardinal_core::extra::mermaid as keys;
use cardinal_core::{Diagram, DiagramKind, Element, ElementId};

use super::{add, body, fit, ids, members, one_line, stack, unknown, INSET};
use crate::dsl::ParseError;
use crate::util::mermaid_title;

const COLUMN: &str = "free_container";
const CARD: &str = "free_rounded_rectangle";

/// One column or card: its id when written with brackets, its text and its `@{ ... }` properties.
struct Item<'a> {
    id: Option<&'a str>,
    text: &'a str,
    props: Option<&'a str>,
}

/// Reads `id[text]@{ ... }`, `[text]` or bare text.
fn item(statement: &str) -> Item<'_> {
    let (head, props) = match statement.find("@{") {
        Some(at) => (statement[..at].trim_end(), Some(statement[at + 1..].trim())),
        None => (statement, None),
    };
    let bracketed = head
        .strip_suffix(']')
        .and_then(|h| h.split_once('['))
        .map(|(id, text)| (id.trim(), text.trim()));
    match bracketed {
        Some((id, text)) => Item {
            id: Some(id),
            text,
            props,
        },
        None => Item {
            id: None,
            text: head,
            props,
        },
    }
}

/// Builds a free diagram from `kanban` text: columns become containers holding their cards, in order from the left;
/// ids and `@{ ... }` properties (ticket, assignee, priority) are kept in extra.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut diagram = Diagram::new(DiagramKind::Free, "");
    let mut errors = Vec::new();
    let statements = body(text).1;
    let column_indent = statements.first().map_or(0, |s| s.indent);
    let mut column: Option<ElementId> = None;
    for statement in &statements {
        let is_column = statement.indent <= column_indent;
        if !is_column && column.is_none() {
            errors.push(unknown(statement));
            continue;
        }
        let item = item(statement.text);
        let (shape, owner) = if is_column {
            (COLUMN, None)
        } else {
            (CARD, column)
        };
        let id = add(&mut diagram, shape, item.text, owner);
        if is_column {
            column = Some(id);
        }
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        if let Some(name) = item.id.filter(|name| *name != item.text) {
            element.extra.insert(keys::ID.into(), name.into());
        }
        if let Some(props) = item.props {
            element.extra.insert(keys::TYPE.into(), props.into());
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let columns: Vec<ElementId> = members(&diagram, None).iter().map(|e| e.id).collect();
    for &column in &columns {
        let cards: Vec<ElementId> = members(&diagram, Some(column))
            .iter()
            .map(|e| e.id)
            .collect();
        let size = stack(&mut diagram, &cards, INSET, false);
        fit(&mut diagram, column, size);
    }
    stack(&mut diagram, &columns, (40.0, 40.0), true);
    Ok(diagram)
}

/// `diagram` as `kanban` text: each top-level shape a column, the shapes it holds its cards.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let names = ids(diagram.elements.iter().filter(|e| !e.kind.is_connector()));
    let line = |element: &Element| {
        let text = one_line(&element.text);
        let props = element
            .extra
            .get(keys::TYPE)
            .map(|p| format!("@{p}"))
            .unwrap_or_default();
        let bare = !element.extra.contains_key(keys::ID) && names[&element.id] == element.text;
        if bare && props.is_empty() {
            return text;
        }
        format!("{}[{text}]{props}", names[&element.id])
    };
    let mut out = mermaid_title(diagram) + keyword + "\n";
    for column in members(diagram, None) {
        out.push_str(&format!("  {}\n", line(column)));
        for card in members(diagram, Some(column.id)) {
            out.push_str(&format!("    {}\n", line(card)));
        }
    }
    out
}

use std::collections::HashMap;

use cardinal_core::edit::{add_line, create_shape};
use cardinal_core::extra::mermaid as keys;
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId, Point, Rect};
use cardinal_i18n::tr;

use crate::dsl::ParseError;
use crate::util::{ascii_ident, Namer};

/// `architecture-beta`: groups, services and junctions of a system design.
mod architecture;
/// `block` / `block-beta`: blocks in columns on the free canvas.
mod block;
/// `journey`: sections of scored tasks on the free canvas.
mod journey;
/// `kanban`: columns of cards on the free canvas.
mod kanban;
/// `requirementDiagram`: requirements and elements as UML classifiers.
mod requirement;
/// `timeline`: periods and their events on the free canvas.
mod timeline;
/// `treeView-beta`: a file tree as a tree diagram.
mod tree_view;

/// Margin between a container's border and what it holds.
const PAD: f32 = 20.0;
/// Extra room above a container's members for its title.
const TITLE: f32 = 24.0;
/// Gap between neighbouring elements of the layouts here.
const GAP: f32 = 24.0;

/// Builds a diagram from Mermaid `text` whose keyword is `header`, for the kinds read here; `None` for other keywords.
/// The keyword is kept in the diagram's extra, so the diagram is written back as the same kind.
/// The keywords [`read`] handles.
const READ: &[&str] = &[
    "architecture-beta",
    "block",
    "block-beta",
    "journey",
    "kanban",
    "requirementDiagram",
    "timeline",
    "treeView-beta",
    "swimlane-beta",
];

/// Whether [`read`] handles `header`.
pub(crate) fn reads(header: &str) -> bool {
    READ.contains(&header)
}

pub(crate) fn read(header: &str, text: &str) -> Option<Result<Diagram, Vec<ParseError>>> {
    let reader: fn(&str) -> Result<Diagram, Vec<ParseError>> = match header {
        "architecture-beta" => architecture::read,
        "block" | "block-beta" => block::read,
        "journey" => journey::read,
        "kanban" => kanban::read,
        "requirementDiagram" => requirement::read,
        "timeline" => timeline::read,
        "treeView-beta" => tree_view::read,
        "swimlane-beta" => swimlane,
        _ => return None,
    };
    let read = reader(text).map(|mut diagram| {
        diagram.extra.insert(keys::HEADER.into(), header.into());
        if diagram.name.is_empty() {
            let mut scratch = std::collections::BTreeMap::new();
            let title = cardinal_core::extra::mermaid::read_preamble(text, &mut scratch);
            diagram.name = title.unwrap_or_default();
        }
        diagram
    });
    Some(read)
}

/// Merges Mermaid `text` whose keyword is `header` into `existing`, for the kinds read here; `None` for other keywords.
/// Swimlanes merge as flowcharts do; the other kinds are read anew, and the elements that survive keep the places
/// they had in `existing`, unless it lays itself out.
pub(crate) fn apply(
    header: &str,
    text: &str,
    existing: &Diagram,
) -> Option<Result<Diagram, Vec<ParseError>>> {
    if header != "swimlane-beta" {
        let read = read(header, text)?.map(|mut diagram| {
            if !cardinal_layout::arranges_itself(existing) {
                crate::carry::keep_positions(&mut diagram, existing);
            }
            diagram
        });
        return Some(read);
    }
    let applied = crate::flowchart::apply_flowchart(text, existing).map(|mut diagram| {
        diagram.extra.insert(keys::HEADER.into(), header.into());
        diagram
    });
    Some(applied)
}

/// Builds a flowchart from `swimlane-beta` text, its lanes containers.
fn swimlane(text: &str) -> Result<Diagram, Vec<ParseError>> {
    crate::flowchart::apply_flowchart(text, &Diagram::new(DiagramKind::Flowchart, ""))
}

/// The Mermaid text of a diagram read from one of the kinds here, or from `swimlane-beta`, as its diagram extra
/// says; `None` for any other diagram.
pub(crate) fn write(diagram: &Diagram) -> Option<String> {
    let header = diagram.extra.get(keys::HEADER)?.as_str();
    let writer: fn(&Diagram, &str) -> String = match header {
        "architecture-beta" => architecture::write,
        "block" | "block-beta" => block::write,
        "journey" => journey::write,
        "kanban" => kanban::write,
        "requirementDiagram" => requirement::write,
        "timeline" => timeline::write,
        "treeView-beta" => tree_view::write,
        "swimlane-beta" => crate::flowchart::flowchart_as,
        _ => return None,
    };
    Some(writer(diagram, header))
}

/// One statement of a diagram's body: its line number from 1, its indent in characters and its trimmed text.
pub(super) struct Statement<'a> {
    pub(super) number: usize,
    pub(super) indent: usize,
    pub(super) text: &'a str,
    /// The line as written.
    pub(super) line: &'a str,
}

/// The words after the diagram keyword, and the statements after the keyword line, past front matter, blank lines
/// and `%%` comments.
pub(super) fn body(text: &str) -> (Vec<&str>, Vec<Statement<'_>>) {
    let mut front = false;
    let mut header: Option<Vec<&str>> = None;
    let mut statements = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if header.is_none() && trimmed == "---" && (i == 0 || front) {
            front = !front;
            continue;
        }
        if front || trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        if header.is_none() {
            header = Some(trimmed.split_whitespace().skip(1).collect());
            continue;
        }
        statements.push(Statement {
            number: i + 1,
            indent: raw.chars().take_while(|c| c.is_whitespace()).count(),
            text: trimmed,
            line: raw,
        });
    }
    (header.unwrap_or_default(), statements)
}

/// The error for a statement that cannot be read.
pub(super) fn unknown(statement: &Statement) -> ParseError {
    ParseError::new(
        statement.number,
        statement.indent + 1,
        tr!("interop.mermaid.unknown_line", line = statement.text),
    )
}

/// Adds a shape of the catalogue's `shape` with `text`, held by `owner`. Containers hold what is put in them.
pub(crate) fn add(
    diagram: &mut Diagram,
    shape: &str,
    text: &str,
    owner: Option<ElementId>,
) -> ElementId {
    let def = shapes::def(shape).unwrap_or(&shapes::SHAPES[0]);
    let id = create_shape(diagram, def, Point::default());
    if let Some(element) = diagram.get_mut(id) {
        element.text = text.to_string();
        element.owner = owner;
        element.container = def.glyph.is_container();
    }
    id
}

/// Draws a line from `from` to `to`, with arrowheads at the ends that have one.
pub(super) fn connect(
    diagram: &mut Diagram,
    from: ElementId,
    to: ElementId,
    tail: bool,
    head: bool,
) -> ElementId {
    let id = add_line(diagram, from, to, true);
    if let Some(line) = diagram.get_mut(id).and_then(Element::line_mut) {
        line.a.arrow = tail;
        line.line_end.arrow = head;
        line.open_arrow = !(tail || head);
    }
    id
}

/// The text of a label: its quotes taken off and `<br>` made a line break.
pub(super) fn label(raw: &str) -> String {
    let raw = raw.trim();
    let text = raw
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(raw);
    ["<br/>", "<br />", "<br>"]
        .iter()
        .fold(text.to_string(), |text, br| text.replace(br, "\n"))
}

/// `text` with its line breaks written as `<br>`.
pub(super) fn one_line(text: &str) -> String {
    text.trim().replace("\r\n", "\n").replace('\n', "<br>")
}

/// The shapes held directly by `owner`, or at the top level for `None`, in element order.
pub(super) fn members(diagram: &Diagram, owner: Option<ElementId>) -> Vec<&Element> {
    diagram
        .elements
        .iter()
        .filter(|e| e.owner == owner && !e.kind.is_connector())
        .collect()
}

/// The lines between two elements, as `(line, from, to)`, in element order.
pub(crate) fn lines(diagram: &Diagram) -> Vec<(&Element, ElementId, ElementId)> {
    diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            Some((e, line.a.element?, line.line_end.element?))
        })
        .collect()
}

/// Whether `text` can be written as a bare Mermaid id.
pub(super) fn is_word(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The id each of `elements` is written with: the id kept from Mermaid, its text when that is a bare id, or a unique
/// id made from its text.
pub(super) fn ids<'a>(elements: impl Iterator<Item = &'a Element>) -> HashMap<ElementId, String> {
    let elements: Vec<&Element> = elements.collect();
    let mut namer = Namer::default();
    let kept = |e: &Element| {
        e.extra
            .get(keys::ID)
            .cloned()
            .or_else(|| is_word(&e.text).then(|| e.text.clone()))
    };
    for name in elements.iter().filter_map(|e| kept(e)) {
        namer.reserve(&name);
    }
    elements
        .iter()
        .map(|e| {
            let name = kept(e).unwrap_or_else(|| namer.unique(&ascii_ident(&e.text)));
            (e.id, name)
        })
        .collect()
}

/// Moves `id` and everything it holds by `(dx, dy)`.
pub(super) fn shift(diagram: &mut Diagram, id: ElementId, dx: f32, dy: f32) {
    let held: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.owner == Some(id))
        .map(|e| e.id)
        .collect();
    if let Some(element) = diagram.get_mut(id) {
        element.bounds = element.bounds.translate(dx, dy);
    }
    for member in held {
        shift(diagram, member, dx, dy);
    }
}

/// Places `id` with its top-left corner at `(x, y)`, carrying what it holds.
pub(super) fn place(diagram: &mut Diagram, id: ElementId, x: f32, y: f32) {
    let Some(bounds) = diagram.get(id).map(|e| e.bounds) else {
        return;
    };
    shift(diagram, id, x - bounds.x, y - bounds.y);
}

/// Stacks `ids` from `(x, y)` down, or across when `across`, and returns the size of the stack.
pub(super) fn stack(
    diagram: &mut Diagram,
    ids: &[ElementId],
    (x, y): (f32, f32),
    across: bool,
) -> (f32, f32) {
    let (mut w, mut h) = (0.0f32, 0.0f32);
    for &id in ids {
        let Some(bounds) = diagram.get(id).map(|e| e.bounds) else {
            continue;
        };
        if across {
            place(diagram, id, x + w, y);
            w += bounds.w + GAP;
            h = h.max(bounds.h);
        } else {
            place(diagram, id, x, y + h);
            h += bounds.h + GAP;
            w = w.max(bounds.w);
        }
    }
    let trim = |size: f32| (size - GAP).max(0.0);
    if across {
        (trim(w), h)
    } else {
        (w, trim(h))
    }
}

/// Puts the container `id` at the origin, sized to hold a block of members `size` big laid out from [`INSET`].
pub(super) fn fit(diagram: &mut Diagram, id: ElementId, (w, h): (f32, f32)) {
    if let Some(element) = diagram.get_mut(id) {
        element.bounds = Rect::new(0.0, 0.0, w + 2.0 * PAD, h + 2.0 * PAD + TITLE);
    }
}

/// Where a container's members start, from its top-left corner.
pub(super) const INSET: (f32, f32) = (PAD, PAD + TITLE);

/// Resets every line to one straight segment between its ends, after a layout.
pub(super) fn straighten(diagram: &mut Diagram) {
    crate::flowchart::place::straighten(diagram, |_, _| true);
}

/// The catalogue id of `element`'s shape, if it is a shape.
pub(crate) fn shape_of(element: &Element) -> Option<&str> {
    match &element.kind {
        cardinal_core::ElementKind::Shape { shape } => Some(shape),
        _ => None,
    }
}

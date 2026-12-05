use std::collections::{HashMap, HashSet};
use std::mem::discriminant;

use cardinal_core::shapes::{self, Glyph, Icon, ShapeDef};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind};

/// Merging flowchart text into an existing diagram.
mod apply;
/// Node ids derived from labels.
mod ids;
/// Tokens of the flowchart grammar: node ids, bracket forms, edge operators and label text.
mod lex;
/// Placement of the elements that applying text creates.
mod place;
/// Parser for `flowchart` / `graph` text.
mod read;
/// `style`, `classDef` and `linkStyle` properties and the model fields and extras they map to.
mod style;
#[cfg(test)]
mod tests;
/// The `flowchart` writer.
mod write;

pub(crate) use apply::apply_flowchart;
pub use ids::mermaid_ids;
pub use write::flowchart;

/// One Mermaid node bracket form and the glyphs it stands for.
pub(super) struct Form {
    pub(super) open: &'static str,
    pub(super) close: &'static str,
    /// Glyphs written with this form; the first is the one a read node gets. Empty for forms that are only read.
    pub(super) glyphs: &'static [Glyph],
}

const fn form(open: &'static str, close: &'static str, glyphs: &'static [Glyph]) -> Form {
    Form {
        open,
        close,
        glyphs,
    }
}

/// Every bracket form, shared by the writer and the reader so they stay inverse.
///
/// [`Glyph::Tile`] matches any icon. Index 0 is the plain rectangle, used for text elements,
/// unknown glyphs and the read-only forms.
pub(super) const FORMS: &[Form] = &[
    form(
        "[",
        "]",
        &[
            Glyph::Rect,
            Glyph::Bare,
            Glyph::Note,
            Glyph::Document,
            Glyph::Bar,
            Glyph::Line,
            Glyph::Lane,
            Glyph::Class,
            Glyph::Actor,
            Glyph::Package,
            Glyph::Boundary,
            Glyph::Lifeline,
            Glyph::Fragment,
            Glyph::Cube,
        ],
    ),
    form("(", ")", &[Glyph::Rounded, Glyph::Tile(Icon::Gear)]),
    form("([", "])", &[Glyph::Stadium]),
    form("[[", "]]", &[Glyph::Documents, Glyph::Component]),
    form("[(", ")]", &[Glyph::Cylinder]),
    form("((", "))", &[Glyph::Ellipse, Glyph::Dot]),
    form("(((", ")))", &[Glyph::Bullseye]),
    form("{", "}", &[Glyph::Diamond]),
    form("{{", "}}", &[Glyph::Hexagon]),
    form(">", "]", &[Glyph::Cloud]),
    form("[/", "\\]", &[Glyph::Triangle]),
    form("[/", "/]", &[]),
    form("[\\", "\\]", &[]),
    form("[\\", "/]", &[]),
];

/// Index into [`FORMS`] of the form that writes `glyph`.
pub(super) fn form_of_glyph(glyph: Glyph) -> usize {
    FORMS
        .iter()
        .position(|f| {
            f.glyphs
                .iter()
                .any(|x| discriminant(x) == discriminant(&glyph))
        })
        .unwrap_or(0)
}

/// Index into [`FORMS`] of the form that writes `element`.
pub(super) fn form_of(element: &Element) -> usize {
    match &element.kind {
        ElementKind::Shape { shape } => form_of_glyph(shapes::glyph(shape)),
        _ => 0,
    }
}

/// The shape a node written with `form` becomes in a diagram of `kind`.
///
/// The form's first glyph is looked up among the kind's shapes, then among the free shapes; failing
/// both, the kind's first shape that is not a container is used.
pub(super) fn default_shape(kind: DiagramKind, form: usize) -> &'static ShapeDef {
    let glyph = FORMS[form].glyphs.first().copied().unwrap_or(Glyph::Rect);
    let same = |d: &&ShapeDef| discriminant(&d.glyph) == discriminant(&glyph);
    shapes::for_kind(kind)
        .find(same)
        .or_else(|| shapes::for_kind(DiagramKind::Free).find(same))
        .or_else(|| shapes::for_kind(kind).find(|d| !d.glyph.is_container()))
        .unwrap_or(&shapes::SHAPES[0])
}

/// The shape a new subgraph becomes: the kind's own container shape, or the free container.
pub(super) fn container_shape(kind: DiagramKind) -> &'static ShapeDef {
    shapes::for_kind(kind)
        .find(|d| d.glyph.is_container())
        .or_else(|| shapes::def("free_container"))
        .unwrap_or(&shapes::SHAPES[0])
}

/// Whether the writer emits `element` as a node: shapes and free text.
pub(super) fn emitted(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Shape { .. } | ElementKind::Text)
}

/// Whether the emitted element `element` is written as a subgraph.
pub(super) fn is_holder(element: &Element) -> bool {
    shapes::holds_others(element)
}

/// Ids of the emitted elements written as subgraphs.
pub(super) fn holders(diagram: &Diagram) -> HashSet<ElementId> {
    diagram
        .elements
        .iter()
        .filter(|e| emitted(e) && is_holder(e))
        .map(|e| e.id)
        .collect()
}

/// The nearest element in `holders` up the owner chain of `id`, looking through groups.
pub(super) fn holder_of(
    diagram: &Diagram,
    id: ElementId,
    holders: &HashSet<ElementId>,
) -> Option<ElementId> {
    let mut cur = diagram.get(id)?.owner;
    // Owner chains are acyclic; the bound only stops a corrupted file from hanging the export.
    for _ in 0..64 {
        let element_id = cur?;
        if holders.contains(&element_id) {
            return Some(element_id);
        }
        cur = diagram.get(element_id)?.owner;
    }
    None
}

/// One line between two emitted elements, oriented the way it is written.
pub(super) struct Edge {
    pub(super) line: ElementId,
    pub(super) from: ElementId,
    pub(super) to: ElementId,
    /// The line runs from `to` to `from` in the model: only its `a` end has a head.
    pub(super) reversed: bool,
    /// A head at `from`.
    pub(super) tail: bool,
    /// A head at `to`.
    pub(super) head: bool,
    pub(super) dashed: bool,
    pub(super) label: String,
}

/// The lines whose two ends are emitted elements, in element order.
pub(super) fn edges(diagram: &Diagram, ids: &HashMap<ElementId, String>) -> Vec<Edge> {
    diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            let (source, target) = (line.a.element?, line.line_end.element?);
            if !ids.contains_key(&source) || !ids.contains_key(&target) {
                return None;
            }
            let decorated = |end: &cardinal_core::LineEnd| end.arrow || !end.marker.is_none();
            let (ha, hb) = (decorated(&line.a), decorated(&line.line_end));
            let reversed = ha && !hb;
            let (from, to) = if reversed {
                (target, source)
            } else {
                (source, target)
            };
            Some(Edge {
                line: element.id,
                from,
                to,
                reversed,
                tail: ha && hb,
                head: ha || hb,
                dashed: line.dashed,
                label: element.text.clone(),
            })
        })
        .collect()
}

/// Whether the first statement of `text`, past front matter and comments, is `flowchart` or `graph`.
pub(crate) fn is_flowchart(text: &str) -> bool {
    let mut in_front = false;
    for (i, line) in text.lines().enumerate() {
        let text = line.trim();
        if text == "---" && (i == 0 || in_front) {
            in_front = !in_front;
            continue;
        }
        if in_front || text.is_empty() || text.starts_with("%%") {
            continue;
        }
        let word = text
            .split(|c: char| c.is_whitespace() || c == ';')
            .next()
            .unwrap_or("");
        return matches!(word, "flowchart" | "graph");
    }
    false
}

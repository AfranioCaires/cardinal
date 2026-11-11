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
#[cfg(test)]
mod tests;
/// The `flowchart` writer.
mod write;

pub use apply::apply_flowchart;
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

/// Index into [`FORMS`] of the form that writes `g`.
pub(super) fn form_of_glyph(g: Glyph) -> usize {
    FORMS
        .iter()
        .position(|f| f.glyphs.iter().any(|x| discriminant(x) == discriminant(&g)))
        .unwrap_or(0)
}

/// Index into [`FORMS`] of the form that writes `e`.
pub(super) fn form_of(e: &Element) -> usize {
    match &e.kind {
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

/// Whether the writer emits `e` as a node: shapes and free text.
pub(super) fn emitted(e: &Element) -> bool {
    matches!(e.kind, ElementKind::Shape { .. } | ElementKind::Text)
}

/// Whether the emitted element `e` is written as a subgraph.
pub(super) fn is_holder(e: &Element) -> bool {
    e.container || shapes::is_container(e)
}

/// Ids of the emitted elements written as subgraphs.
pub(super) fn holders(d: &Diagram) -> HashSet<ElementId> {
    d.elements
        .iter()
        .filter(|e| emitted(e) && is_holder(e))
        .map(|e| e.id)
        .collect()
}

/// The nearest element in `holders` up the owner chain of `id`, looking through groups.
pub(super) fn holder_of(
    d: &Diagram,
    id: ElementId,
    holders: &HashSet<ElementId>,
) -> Option<ElementId> {
    let mut cur = d.get(id)?.owner;
    // Owner chains are acyclic; the bound only stops a corrupted file from hanging the export.
    for _ in 0..64 {
        let o = cur?;
        if holders.contains(&o) {
            return Some(o);
        }
        cur = d.get(o)?.owner;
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
pub(super) fn edges(d: &Diagram, ids: &HashMap<ElementId, String>) -> Vec<Edge> {
    d.elements
        .iter()
        .filter_map(|e| {
            let l = e.line()?;
            let (a, b) = (l.a.element?, l.b.element?);
            if !ids.contains_key(&a) || !ids.contains_key(&b) {
                return None;
            }
            let decorated = |end: &cardinal_core::LineEnd| end.arrow || !end.marker.is_none();
            let (ha, hb) = (decorated(&l.a), decorated(&l.b));
            let reversed = ha && !hb;
            let (from, to) = if reversed { (b, a) } else { (a, b) };
            Some(Edge {
                line: e.id,
                from,
                to,
                reversed,
                tail: ha && hb,
                head: ha || hb,
                dashed: l.dashed,
                label: e.text.clone(),
            })
        })
        .collect()
}

/// Whether the first statement of `text`, past front matter and comments, is `flowchart` or `graph`.
pub(crate) fn is_flowchart(text: &str) -> bool {
    let mut in_front = false;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t == "---" && (i == 0 || in_front) {
            in_front = !in_front;
            continue;
        }
        if in_front || t.is_empty() || t.starts_with("%%") {
            continue;
        }
        let word = t
            .split(|c: char| c.is_whitespace() || c == ';')
            .next()
            .unwrap_or("");
        return matches!(word, "flowchart" | "graph");
    }
    false
}

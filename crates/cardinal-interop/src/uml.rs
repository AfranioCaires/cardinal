use std::collections::HashMap;

use cardinal_core::shapes::{self, Glyph};
use cardinal_core::uml::Relation;
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind};

use crate::util::{ident_map, mermaid_title, one_line, plain_quote, plantuml_title};

/// Class diagrams: classifiers with their compartments and the seven class relationships.
mod class;
/// Sequence diagrams: lifelines left to right, messages top to bottom, combined fragments as blocks.
mod sequence;
/// State machines: states, pseudo-states and transitions, in the syntax Mermaid and PlantUML share.
mod state;
/// Use case diagrams: actors, use cases grouped by system boundary, and their relationships.
mod use_case;

/// Mermaid source for a UML diagram, or `None` for non-UML kinds.
pub(crate) fn mermaid(diagram: &Diagram) -> Option<String> {
    match diagram.kind {
        DiagramKind::Class => Some(class::mermaid(diagram)),
        DiagramKind::Sequence => Some(sequence::mermaid(diagram)),
        DiagramKind::State => Some(state::write(diagram, Dialect::Mermaid)),
        DiagramKind::UseCase => Some(use_case::mermaid(diagram)),
        _ => None,
    }
}

/// PlantUML source for a UML diagram, or `None` for non-UML kinds.
pub(crate) fn plantuml(diagram: &Diagram) -> Option<String> {
    match diagram.kind {
        DiagramKind::Class => Some(class::plantuml(diagram)),
        DiagramKind::UseCase => Some(use_case::plantuml(diagram)),
        DiagramKind::Sequence => Some(sequence::plantuml(diagram)),
        DiagramKind::State => Some(state::write(diagram, Dialect::PlantUml)),
        _ => None,
    }
}

/// Target text format, for the writers whose output differs only in a few keywords.
#[derive(Clone, Copy, PartialEq)]
enum Dialect {
    Mermaid,
    PlantUml,
}

impl Dialect {
    /// The opening lines: title, then the diagram keyword (`classDiagram`, `stateDiagram-v2`, ...).
    /// PlantUML always opens with `@startuml` and takes no keyword.
    fn header(self, diagram: &Diagram, keyword: &str) -> String {
        let title = diagram.name.trim();
        match self {
            Dialect::Mermaid => format!("{}{keyword}\n", mermaid_title(diagram)),
            Dialect::PlantUml => format!("@startuml\n{}", plantuml_title(title)),
        }
    }

    /// The closing line, if the format has one.
    fn footer(self) -> &'static str {
        match self {
            Dialect::Mermaid => "",
            Dialect::PlantUml => "@enduml\n",
        }
    }
}

/// Catalogue id of a shape element, or `None` for other kinds.
fn shape_id(element: &Element) -> Option<&str> {
    match &element.kind {
        ElementKind::Shape { shape } => Some(shape),
        _ => None,
    }
}

/// The glyph of `element` when it is a shape of the kind of `diagram`, which is the diagram being written.
fn glyph_in(diagram: &Diagram, element: &Element) -> Option<Glyph> {
    shapes::def(shape_id(element)?)
        .filter(|s| s.kind == diagram.kind)
        .map(|s| s.glyph)
}

/// Shapes of `diagram`'s own kind drawn with a glyph `keep` accepts, in list order.
fn shapes_drawn<'a>(
    diagram: &'a Diagram,
    keep: impl Fn(Glyph) -> bool + 'a,
) -> impl Iterator<Item = &'a Element> {
    diagram
        .elements
        .iter()
        .filter(move |e| glyph_in(diagram, e).is_some_and(&keep))
}

/// A line with both ends attached, as `(line, a, b)`.
struct Link<'a> {
    line: &'a Element,
    a: ElementId,
    element_id: ElementId,
}

impl<'a> Link<'a> {
    /// Every attached line of `diagram`, in list order.
    fn all(diagram: &'a Diagram) -> impl Iterator<Item = Link<'a>> {
        diagram.elements.iter().filter_map(|element| {
            let line = element.line()?;
            Some(Link {
                line: element,
                a: line.a.element?,
                element_id: line.line_end.element?,
            })
        })
    }

    /// The UML relationship the line shows, among those its diagram kind offers.
    fn relation(&self, diagram: &Diagram) -> Option<Relation> {
        Relation::of(self.line, Relation::for_kind(diagram.kind))
    }

    /// The line text on one line, or `None` when blank. Include and extend stereotypes are left out, since
    /// the arrow already says it.
    fn text(&self) -> Option<String> {
        let text = safe_line(&self.line.text);
        let stereotype = Relation::ALL
            .iter()
            .any(|r| r.stereotype() == Some(text.as_str()));
        (!text.is_empty() && !stereotype).then_some(text)
    }
}

/// The text of `text` on a single line, quotes made safe.
fn safe_line(text: &str) -> String {
    plain_quote(&one_line(text))
}

/// Unique identifiers for `elements`, derived from `name` of each.
fn idents<'a>(
    elements: impl Iterator<Item = &'a Element>,
    name: impl Fn(&'a Element) -> &'a str,
) -> HashMap<ElementId, String> {
    ident_map(elements.map(|e| (e.id, name(e))))
}

/// A relationship line between two named nodes in the arrow syntax Mermaid class diagrams and PlantUML share,
/// such as `Order "1" *-- "1..*" Item : holds`.
///
/// The whole of a composition or aggregation and the parent of a generalization or realization go on the left,
/// so the decoration reads as in UML.
fn relation_line(rel: Option<Relation>, from: &str, to: &str, link: &Link) -> String {
    let (from_label, to_label) = link.line.line().map_or(("", ""), |l| {
        (l.a.label.as_str(), l.line_end.label.as_str())
    });
    let (left, arrow, right, l_label, r_label) = match rel {
        Some(Relation::Generalization) => (to, "<|--", from, to_label, from_label),
        Some(Relation::Realization) => (to, "<|..", from, to_label, from_label),
        Some(Relation::Composition) => (to, "*--", from, to_label, from_label),
        Some(Relation::Aggregation) => (to, "o--", from, to_label, from_label),
        Some(Relation::DirectedAssociation) => (from, "-->", to, from_label, to_label),
        Some(Relation::Dependency | Relation::Include | Relation::Extend) => {
            (from, "..>", to, from_label, to_label)
        }
        _ => (from, "--", to, from_label, to_label),
    };
    let quoted = |s: &str| (!s.trim().is_empty()).then(|| format!("\"{}\"", plain_quote(s.trim())));
    let parts: Vec<String> = [
        Some(left.to_string()),
        quoted(l_label),
        Some(arrow.to_string()),
        quoted(r_label),
        Some(right.to_string()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let text = match rel.and_then(|r| r.stereotype()) {
        Some(st) => Some(st.replace('«', "<<").replace('»', ">>")),
        None => link.text(),
    };
    match text {
        Some(label) => format!("{} : {label}", parts.join(" ")),
        None => parts.join(" "),
    }
}

#[cfg(test)]
mod tests;

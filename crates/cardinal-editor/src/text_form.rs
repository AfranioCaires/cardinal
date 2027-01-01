//! The text forms the Text panel shows a diagram in and reads it back from: Cardinal's own text format, Mermaid and
//! Eraser's diagram-as-code.

use cardinal_core::{Diagram, DiagramKind};

/// Whether diagrams of `kind` are shown as Mermaid only, having no text-format form.
pub fn mermaid_only(kind: DiagramKind) -> bool {
    !kind.is_relational()
}

/// Kinds that Mermaid can only draw as a generic flowchart. Applying that text back would drop what the flowchart
/// cannot say (C4 levels, BPMN gateway and task types, device types), so they stay read-only until each has its own
/// text form.
pub fn lacks_text_form(kind: DiagramKind) -> bool {
    use DiagramKind::*;
    matches!(
        kind,
        C4 | Bpmn | Wireframe | Network | Dfd | EventStorming | OrgChart | Tree | MindMap
    )
}

/// Whether the text can be applied back to diagrams of `kind`; the UML kinds are written but not read, document
/// diagrams show their JSON Schema, and [`lacks_text_form`] kinds are read-only.
pub fn writable(kind: DiagramKind) -> bool {
    !kind.is_uml() && kind != DiagramKind::Document && !lacks_text_form(kind)
}

/// The text format the Text panel shows a diagram in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextLanguage {
    /// Cardinal's own text format.
    Model,
    Mermaid,
    /// Eraser's diagram-as-code.
    Eraser,
}

/// Whether Eraser's diagram-as-code can say everything a diagram of `kind` holds.
pub fn eraser_capable(kind: DiagramKind) -> bool {
    use DiagramKind::*;
    matches!(kind, SystemDesign | Flowchart | Logical | Sequence | Bpmn)
}

/// The formats the Text panel offers for diagrams of `kind`, the first being the one it starts with.
pub fn languages(kind: DiagramKind) -> Vec<TextLanguage> {
    let mut offered = if mermaid_only(kind) {
        vec![TextLanguage::Mermaid]
    } else {
        vec![TextLanguage::Model, TextLanguage::Mermaid]
    };
    if eraser_capable(kind) {
        offered.push(TextLanguage::Eraser);
    }
    offered
}

/// `diagram` written in `language`; a document diagram is shown as its JSON Schema.
pub fn print(diagram: &Diagram, language: TextLanguage) -> String {
    match (diagram.kind, language) {
        (DiagramKind::Document, _) => cardinal_interop::nosql::json_schema(diagram),
        (_, TextLanguage::Eraser) => cardinal_interop::eraser(diagram),
        (_, TextLanguage::Mermaid) => cardinal_interop::mermaid(diagram),
        (_, TextLanguage::Model) => cardinal_interop::dsl::print(diagram),
    }
}

/// Reads `text` in `language` over `diagram`, keeping the layout and properties it does not mention, or the reasons it
/// cannot. `None` when diagrams of that kind cannot be written from that language.
pub fn apply(
    text: &str,
    diagram: &Diagram,
    language: TextLanguage,
) -> Option<Result<Diagram, Vec<String>>> {
    if language != TextLanguage::Eraser && !writable(diagram.kind) {
        return None;
    }
    let read = match language {
        TextLanguage::Eraser => {
            cardinal_interop::apply_eraser(text, diagram).map(|read| read.diagram)
        }
        TextLanguage::Mermaid => cardinal_interop::apply_mermaid(text, diagram),
        TextLanguage::Model => cardinal_interop::dsl::apply(text, diagram),
    };
    Some(read.map_err(|errors| errors.iter().map(ToString::to_string).collect()))
}

#[cfg(test)]
mod tests {
    use cardinal_core::{edit, ElementKind, Point};

    use super::*;

    #[test]
    fn a_conceptual_model_round_trips_through_its_text() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "c");
        let entity = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        diagram.get_mut(entity).unwrap().text = "Cliente".into();
        assert_eq!(languages(diagram.kind)[0], TextLanguage::Model);
        let text = print(&diagram, TextLanguage::Model);
        assert!(text.contains("Cliente"));
        let renamed = text.replace("Cliente", "Pedido");
        let read = apply(&renamed, &diagram, TextLanguage::Model)
            .unwrap()
            .unwrap();
        assert!(read.elements.iter().any(|e| e.text == "Pedido"));
        assert!(apply("not a model {{{", &diagram, TextLanguage::Model)
            .unwrap()
            .is_err());
        let mind = Diagram::new(DiagramKind::MindMap, "m");
        assert!(apply("", &mind, TextLanguage::Mermaid).is_none());
    }
}

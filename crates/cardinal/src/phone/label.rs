//! Where a shape draws its text, so the field to type it lies over that place.

use cardinal_core::{Diagram, Element, Rect};

use crate::render::scene::{self, Align, Paint, Prim, TextPrim};
use crate::theme::Tokens;

/// The label of a shape, as it is drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Label {
    /// The area its lines are aligned in, as tall as one line. It is the first line when the text goes on down from
    /// there, and the middle of the text otherwise.
    pub(super) line: Rect,
    /// Whether the text goes on down from its first line instead of staying centered.
    pub(super) down: bool,
    pub(super) align: Align,
    pub(super) bold: bool,
    pub(super) size: f32,
}

/// The label `element` of `diagram` draws, found by drawing it alone with a text of one line and one of two. `None` when
/// it draws none.
pub(super) fn label_of(diagram: &Diagram, element: &Element, tokens: &Tokens) -> Option<Label> {
    const PROBE: &str = "x";
    let lines = |text: &str| -> Vec<TextPrim> {
        let mut alone = Diagram::new(diagram.kind, "");
        let mut element = element.clone();
        element.set_text(text.to_string());
        alone.elements.push(element);
        scene::build(&alone, &Paint::plain(tokens.palette()))
            .into_iter()
            .filter_map(|prim| match prim {
                Prim::Text(line) if line.text == PROBE => Some(line),
                _ => None,
            })
            .collect()
    };
    let one = lines(PROBE).into_iter().next()?;
    let two = lines(&format!("{PROBE}\n{PROBE}"));
    let same = |line: &TextPrim| (line.rect.center().y - one.rect.center().y).abs() < 0.5;
    Some(Label {
        line: one.rect,
        down: two.len() > 1 && two.first().is_some_and(same),
        align: one.align,
        bold: one.bold,
        size: one.size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, DiagramKind, ElementKind, Point};

    fn label(kind: DiagramKind, make: impl FnOnce(&mut Diagram)) -> (Label, Rect) {
        let mut diagram = Diagram::new(kind, "t");
        make(&mut diagram);
        let element = diagram.elements.first().unwrap();
        let label = label_of(&diagram, element, &Tokens::light()).unwrap();
        (label, element.bounds)
    }

    fn shape(id: &'static str) -> impl FnOnce(&mut Diagram) {
        move |diagram| {
            let def = cardinal_core::shapes::def(id).unwrap();
            edit::create_shape(diagram, def, Point::new(200.0, 200.0));
        }
    }

    #[test]
    fn a_box_has_its_label_in_the_middle_and_a_package_at_its_top_left() {
        let (label, bounds) = self::label(DiagramKind::Flowchart, shape("flow_process"));
        assert!(!label.down && label.align == Align::Center);
        assert!(label.line.center().distance(bounds.center()) < 2.0);

        let (label, bounds) = self::label(DiagramKind::Class, shape("uml_package"));
        assert!(label.align == Align::Left && label.bold);
        assert!(label.line.center().y < bounds.center().y);
    }

    #[test]
    fn the_name_of_an_entity_is_bold() {
        let (label, _) = label(DiagramKind::Conceptual, |diagram| {
            edit::create(diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        });
        assert!(label.bold && !label.down);
    }
}

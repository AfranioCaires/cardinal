//! Code blocks: source code drawn on the canvas, optionally tied to the element it explains.
use crate::extra::{self, set_or_remove};
use crate::model::{Diagram, ElementId, ElementKind};
use crate::{Point, Rect};

/// Size of a new code block.
const SIZE: (f32, f32) = (320.0, 132.0);

/// Adds a code block centered on `at` holding `code`, and returns its id. When `target` is given, a dashed line ties
/// the block to that element.
pub fn add_code_block(
    diagram: &mut Diagram,
    at: Point,
    code: &str,
    language: &str,
    target: Option<ElementId>,
) -> ElementId {
    let (w, h) = SIZE;
    let id = diagram.add(
        ElementKind::Text,
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        code,
    );
    if let Some(block) = diagram.get_mut(id) {
        block.extra.insert(extra::CODE.into(), "1".into());
        set_or_remove(&mut block.extra, extra::CODE_LANG, language.to_string());
    }
    let tie = target.filter(|t| diagram.get(*t).is_some_and(|e| !e.kind.is_line()));
    if let Some(target) = tie {
        let line = super::add_line(diagram, id, target, true);
        if let Some(ElementKind::Line(line)) = diagram.get_mut(line).map(|e| &mut e.kind) {
            line.dashed = true;
            line.line_end.arrow = false;
        }
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiagramKind;

    #[test]
    fn a_code_block_is_a_text_element_marked_as_code() {
        let mut diagram = Diagram::new(DiagramKind::Free, "x");
        let id = add_code_block(
            &mut diagram,
            Point::new(100.0, 100.0),
            "fn main() {}",
            "rust",
            None,
        );
        let block = diagram.get(id).unwrap();
        assert!(extra::is_code(&block.extra));
        assert_eq!(block.text, "fn main() {}");
        assert_eq!(
            block.extra.get(extra::CODE_LANG).map(String::as_str),
            Some("rust")
        );
        assert!(extra::code_numbers(&block.extra));
    }

    #[test]
    fn a_linked_code_block_is_tied_to_its_element_by_a_dashed_line() {
        let mut diagram = Diagram::new(DiagramKind::Free, "x");
        let node = diagram.add(
            ElementKind::Text,
            Rect::new(0.0, 0.0, 80.0, 40.0),
            "service",
        );
        let block = add_code_block(&mut diagram, Point::new(300.0, 0.0), "", "", Some(node));
        let tied = diagram
            .elements
            .iter()
            .filter_map(|e| e.line())
            .any(|line| {
                line.dashed && line.a.element == Some(block) && line.line_end.element == Some(node)
            });
        assert!(tied);
    }
}

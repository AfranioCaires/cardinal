//! Tests for TikZ escaping and element output.

use super::*;

#[test]
fn escapes_and_numbers() {
    assert_eq!(
        latex_escape("a_b & 50% #1 {x}"),
        "a\\_b \\& 50\\% \\#1 \\{x\\}"
    );
    assert_eq!(n(3.0), "3");
    assert_eq!(n(2.25), "2.3");
}

#[test]
fn identifier_circle_is_filled() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    edit::attach_attribute(
        &mut diagram,
        Some(element_id),
        Point::new(300.0, 100.0),
        true,
    );
    let text = tikz(&diagram);
    assert!(text.contains("fill=black"), "{text}");
    assert!(text.starts_with("% Generated") && text.trim_end().ends_with("\\end{tikzpicture}"));
}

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
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let e = edit::create(&mut d, ElementKind::Entity, Point::new(100.0, 100.0));
    edit::attach_attribute(&mut d, Some(e), Point::new(300.0, 100.0), true);
    let s = tikz(&d);
    assert!(s.contains("fill=black"), "{s}");
    assert!(s.starts_with("% Generated") && s.trim_end().ends_with("\\end{tikzpicture}"));
}

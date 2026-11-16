//! Round-trip test for the XML writer.

use super::*;

#[test]
fn escapes_and_reads_back() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let id = diagram.add(
        ElementKind::Entity,
        Rect::new(10.0, 20.0, 120.0, 58.0),
        "A & <B> \"C\"",
    );
    diagram.get_mut(id).unwrap().notes = "line 1\nline 2".into();
    let text = to_xml(&diagram);
    let back = crate::open_xml(&text, "t").unwrap().diagram;
    let element = back.get(id).unwrap();
    assert_eq!(element.text, "A & <B> \"C\"");
    assert_eq!(element.notes, "line 1\nline 2");
    assert_eq!(element.bounds, Rect::new(10.0, 20.0, 120.0, 58.0));
}

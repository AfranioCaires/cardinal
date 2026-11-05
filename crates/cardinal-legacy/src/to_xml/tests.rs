//! Round-trip test for the XML writer.

use super::*;

#[test]
fn escapes_and_reads_back() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let id = d.add(
        ElementKind::Entity,
        Rect::new(10.0, 20.0, 120.0, 58.0),
        "A & <B> \"C\"",
    );
    d.get_mut(id).unwrap().notes = "line 1\nline 2".into();
    let x = to_xml(&d);
    let back = crate::open_xml(&x, "t").unwrap().diagram;
    let e = back.get(id).unwrap();
    assert_eq!(e.text, "A & <B> \"C\"");
    assert_eq!(e.notes, "line 1\nline 2");
    assert_eq!(e.bounds, Rect::new(10.0, 20.0, 120.0, 58.0));
}

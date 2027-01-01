use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind};

use super::*;

/// The eight bytes every PNG file starts with, and enough after them to be sniffed as one.
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

#[test]
fn images_are_read_by_their_bytes_or_name_and_refused_otherwise() {
    let (_, size) = read(PNG, "x.bin", (960.0, 480.0)).unwrap();
    assert_eq!(size, (480.0, 240.0));
    assert!(read(b"hello", "notes.txt", (10.0, 10.0)).is_none());
    assert!(read(PNG, "x.png", (0.0, 10.0)).is_none());
}

#[test]
fn inserted_images_step_apart_and_are_selected() {
    let diagram = Diagram::new(DiagramKind::Free, "Quadro");
    let mut doc = Document::from_project(1, Project::single(diagram));
    let pictures = vec![
        read(PNG, "a.png", (100.0, 50.0)).unwrap(),
        read(PNG, "b.png", (100.0, 50.0)).unwrap(),
    ];
    let made = insert(&mut doc, pictures, Point::new(0.0, 0.0));
    assert_eq!(made.len(), 2);
    assert_eq!(doc.selection, made);
    let first = doc.diagram.get(made[0]).unwrap().bounds;
    let second = doc.diagram.get(made[1]).unwrap().bounds;
    assert_eq!((second.x - first.x, second.y - first.y), (STEP, STEP));
    assert!(doc.undo().is_some());
    assert!(doc.diagram.get(made[0]).is_none());
}

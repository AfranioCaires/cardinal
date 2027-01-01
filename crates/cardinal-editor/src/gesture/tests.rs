use super::*;
use cardinal_core::DiagramKind;

fn shape() -> ElementKind {
    ElementKind::Shape {
        shape: "sketch_rectangle".into(),
    }
}

fn document(kind: DiagramKind, boxes: &[(ElementKind, Rect)]) -> (Document, Vec<ElementId>) {
    let mut diagram = Diagram::new(kind, "d");
    let ids = boxes
        .iter()
        .map(|(kind, bounds)| diagram.add(kind.clone(), *bounds, ""))
        .collect();
    (Document::new(1, diagram), ids)
}

fn bounds(doc: &Document, id: ElementId) -> Rect {
    doc.diagram.get(id).map(|e| e.bounds).unwrap_or_default()
}

#[test]
fn a_move_snaps_the_selection_to_the_top_of_a_shape_nearby_unless_free() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[
            (shape(), Rect::new(0.0, 0.0, 40.0, 40.0)),
            (shape(), Rect::new(200.0, 0.0, 40.0, 40.0)),
        ],
    );
    doc.select(vec![ids[0]]);
    let start = Point::new(20.0, 20.0);
    let pointer = Point::new(23.0, 24.0);
    let snapped = move_step(&doc, start, Point::default(), pointer, false);
    assert_eq!((snapped.dx, snapped.dy), (3.0, 0.0));
    assert!(!snapped.guides.is_empty());
    let free = move_step(&doc, start, Point::default(), pointer, true);
    assert_eq!((free.dx, free.dy), (3.0, 4.0));
    apply_move(&mut doc, snapped.dx, snapped.dy, false);
    finish_move(&mut doc);
    assert_eq!(bounds(&doc, ids[0]), Rect::new(3.0, 0.0, 40.0, 40.0));
    assert!(doc.dirty);
}

#[test]
fn a_move_takes_one_undo_step_however_many_steps_it_makes() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[(shape(), Rect::new(0.0, 0.0, 40.0, 40.0))],
    );
    doc.select(vec![ids[0]]);
    apply_move(&mut doc, 10.0, 0.0, false);
    apply_move(&mut doc, 10.0, 0.0, true);
    doc.undo();
    assert_eq!(bounds(&doc, ids[0]), Rect::new(0.0, 0.0, 40.0, 40.0));
}

#[test]
fn dragging_the_bottom_right_corner_grows_the_shape_and_keeps_the_top_left() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[(shape(), Rect::new(0.0, 0.0, 100.0, 50.0))],
    );
    let orig = bounds(&doc, ids[0]);
    resize_step(
        &mut doc,
        ids[0],
        (4, orig),
        (Point::new(100.0, 50.0), Point::new(130.0, 70.0)),
        false,
        false,
    );
    assert_eq!(bounds(&doc, ids[0]), Rect::new(0.0, 0.0, 130.0, 70.0));
}

#[test]
fn a_band_selects_what_it_covers_and_a_tiny_one_is_a_click() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[
            (shape(), Rect::new(0.0, 0.0, 40.0, 40.0)),
            (shape(), Rect::new(100.0, 0.0, 40.0, 40.0)),
        ],
    );
    assert!(!finish_band(
        &mut doc,
        Point::new(-5.0, -5.0),
        Point::new(-4.0, -4.0),
        false
    ));
    assert!(doc.selection.is_empty());
    assert!(finish_band(
        &mut doc,
        Point::new(-10.0, -10.0),
        Point::new(60.0, 60.0),
        false
    ));
    assert_eq!(doc.selection, vec![ids[0]]);
    finish_band(
        &mut doc,
        Point::new(90.0, -10.0),
        Point::new(150.0, 60.0),
        true,
    );
    assert_eq!(doc.selection, vec![ids[0], ids[1]]);
}

#[test]
fn releasing_a_link_on_another_entity_links_them_and_selects_the_relationship() {
    let (mut doc, ids) = document(
        DiagramKind::Conceptual,
        &[
            (ElementKind::Entity, Rect::new(0.0, 0.0, 100.0, 50.0)),
            (ElementKind::Entity, Rect::new(300.0, 0.0, 100.0, 50.0)),
        ],
    );
    let end = finish_link(&mut doc, ids[0], Point::new(350.0, 25.0), false);
    let LinkEnd::Linked { selected, to_self } = end else {
        panic!("not linked: {end:?}");
    };
    assert!(!to_self);
    let relationship = selected.and_then(|id| doc.diagram.get(id));
    assert!(relationship.is_some_and(|e| matches!(e.kind, ElementKind::Relationship)));
    assert_eq!(doc.selection, selected.into_iter().collect::<Vec<_>>());
}

#[test]
fn releasing_a_link_on_empty_canvas_or_back_on_its_source_makes_nothing() {
    let (mut doc, ids) = document(
        DiagramKind::Conceptual,
        &[(ElementKind::Entity, Rect::new(0.0, 0.0, 100.0, 50.0))],
    );
    let count = doc.diagram.elements.len();
    assert_eq!(
        finish_link(&mut doc, ids[0], Point::new(500.0, 500.0), false),
        LinkEnd::NoTarget
    );
    assert_eq!(
        finish_link(&mut doc, ids[0], Point::new(50.0, 25.0), false),
        LinkEnd::Ignored
    );
    assert_eq!(doc.diagram.elements.len(), count);
}

#[test]
fn the_eraser_removes_what_its_trail_crossed_as_one_undo_step() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[
            (shape(), Rect::new(0.0, 0.0, 40.0, 40.0)),
            (shape(), Rect::new(100.0, 0.0, 40.0, 40.0)),
            (shape(), Rect::new(0.0, 200.0, 40.0, 40.0)),
        ],
    );
    let mut pts = vec![Point::new(20.0, 20.0)];
    let mut doomed = Vec::new();
    catch_at(&doc, Point::new(20.0, 20.0), &mut doomed);
    assert!(extend_erase(
        &doc,
        &mut pts,
        &mut doomed,
        Point::new(120.0, 20.0)
    ));
    assert_eq!(doomed, vec![ids[0], ids[1]]);
    assert!(finish_erase(&mut doc, &doomed));
    let left: Vec<ElementId> = doc.diagram.elements.iter().map(|e| e.id).collect();
    assert_eq!(left, vec![ids[2]]);
    doc.undo();
    assert_eq!(doc.diagram.elements.len(), 3);
}

#[test]
fn the_lasso_takes_what_it_surrounds() {
    let (mut doc, ids) = document(
        DiagramKind::Excalidraw,
        &[
            (shape(), Rect::new(10.0, 10.0, 20.0, 20.0)),
            (shape(), Rect::new(200.0, 10.0, 20.0, 20.0)),
        ],
    );
    let loop_ = [
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 100.0),
        Point::new(0.0, 100.0),
    ];
    assert_eq!(surrounded(&doc.diagram, &loop_), vec![ids[0]]);
    assert!(finish_lasso(&mut doc, &loop_, false));
    assert_eq!(doc.selection, vec![ids[0]]);
}

#[test]
fn a_pen_stroke_skips_points_closer_than_two_pixels_and_becomes_a_freehand_line() {
    let (mut doc, _) = document(DiagramKind::Excalidraw, &[]);
    let mut pts = vec![Point::new(0.0, 0.0)];
    assert_eq!(extend_trail(&mut pts, Point::new(1.0, 0.0), 1.0), None);
    assert_eq!(
        extend_trail(&mut pts, Point::new(10.0, 0.0), 1.0),
        Some(10.0)
    );
    assert!(finish_stroke(&mut doc, pts));
    let line = doc.diagram.elements.first();
    assert!(line.is_some_and(|e| e.extra.contains_key(extra::FREEHAND)));
}

#[test]
fn the_knob_turns_in_whole_degrees_or_steps_of_fifteen() {
    let center = Point::new(0.0, 0.0);
    assert_eq!(rotation(center, Point::new(10.0, 0.0), false), 90.0);
    assert_eq!(rotation(center, Point::new(10.0, -1.0), true), 90.0);
    assert_eq!(rotation(center, Point::new(0.0, -10.0), false), 0.0);
}

#[test]
fn a_short_drag_of_the_line_tool_draws_nothing() {
    let (mut doc, _) = document(DiagramKind::Excalidraw, &[]);
    assert!(!finish_draw(
        &mut doc,
        (Point::new(0.0, 0.0), None),
        Point::new(2.0, 0.0),
        true
    ));
    assert!(doc.diagram.elements.is_empty());
    assert!(finish_draw(
        &mut doc,
        (Point::new(0.0, 0.0), None),
        Point::new(80.0, 0.0),
        true
    ));
    assert_eq!(doc.selection.len(), 1);
}

//! Router tests.

use super::*;
use crate::geom::Rect;

fn table(diagram: &mut Diagram, x: f32, y: f32) -> ElementId {
    diagram.add(
        ElementKind::Table(Table {
            fields: vec![Field {
                name: "id".into(),
                data_type: "int".into(),
                ..Field::default()
            }],
            ..Table::default()
        }),
        Rect::new(x, y, 120.0, 60.0),
        "T",
    )
}

fn link(diagram: &mut Diagram, source: ElementId, target: ElementId) -> ElementId {
    diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(source),
                arrow: false,
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(target),
                arrow: false,
                ..Default::default()
            },
            ..Line::default()
        }),
        Rect::default(),
        "",
    )
}

#[test]
fn a_clear_line_stays_straight() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let target = table(&mut diagram, 300.0, 0.0);
    let line = link(&mut diagram, source, target);
    let pts = lookup(&diagram, diagram.get(line).unwrap()).unwrap();
    assert_eq!(pts.len(), 2);
}

#[test]
fn a_blocked_line_goes_around_through_a_corridor() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let _mid = table(&mut diagram, 250.0, 0.0);
    let target = table(&mut diagram, 500.0, 0.0);
    let line = link(&mut diagram, source, target);
    let pts = lookup(&diagram, diagram.get(line).unwrap()).unwrap();
    assert!(pts.len() > 2, "{pts:?}");
    let blocker = Rect::new(250.0, 0.0, 120.0, 60.0);
    assert!(
        pts.windows(2).all(|s| !hits(s[0], s[1], &blocker)),
        "{pts:?}"
    );
    assert!(pts
        .windows(2)
        .all(|s| (s[0].x - s[1].x).abs() < 0.01 || (s[0].y - s[1].y).abs() < 0.01));
}

#[test]
fn ends_on_one_side_get_their_own_slots() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let upper = table(&mut diagram, 400.0, -200.0);
    let lower = table(&mut diagram, 400.0, 200.0);
    let l1 = link(&mut diagram, source, upper);
    let l2 = link(&mut diagram, source, lower);
    let p1 = lookup(&diagram, diagram.get(l1).unwrap()).unwrap();
    let p2 = lookup(&diagram, diagram.get(l2).unwrap()).unwrap();
    assert!(p1[0].y < p2[0].y, "{p1:?} {p2:?}");
}

#[test]
fn hand_drawn_and_conceptual_lines_are_left_alone() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let target = table(&mut diagram, 300.0, 0.0);
    let line_id = link(&mut diagram, source, target);
    if let ElementKind::Line(line) = &mut diagram.get_mut(line_id).unwrap().kind {
        line.smart = false;
    }
    assert!(lookup(&diagram, diagram.get(line_id).unwrap()).is_none());
    diagram.kind = DiagramKind::Conceptual;
    assert!(lookup(&diagram, diagram.get(line_id).unwrap()).is_none());
}

fn boxed(diagram: &mut Diagram, x: f32, y: f32) -> ElementId {
    diagram.add(
        ElementKind::Shape {
            shape: "rect".into(),
        },
        Rect::new(x, y, 100.0, 60.0),
        "",
    )
}

fn elbow(diagram: &mut Diagram, source: ElementId, target: ElementId) -> ElementId {
    let id = link(diagram, source, target);
    if let Some(line) = diagram.get_mut(id).and_then(|e| e.line_mut()) {
        line.smart = true;
        line.path = LinePath::Orthogonal;
    }
    id
}

#[test]
fn elbow_lines_on_free_boards_go_around_a_shape_in_the_way() {
    let mut diagram = Diagram::new(DiagramKind::Free, "t");
    let source = boxed(&mut diagram, 0.0, 0.0);
    let middle = boxed(&mut diagram, 250.0, 0.0);
    let target = boxed(&mut diagram, 500.0, 0.0);
    let line = elbow(&mut diagram, source, target);
    let pts = lookup(&diagram, diagram.get(line).unwrap()).expect("blocked elbow lines are routed");
    let wall = diagram.get(middle).unwrap().bounds;
    assert!(pts.len() > 2);
    assert_eq!(crossings(&pts, &[wall]), 0);
}

#[test]
fn elbow_lines_with_a_clear_way_and_tree_kinds_are_left_alone() {
    let mut free = Diagram::new(DiagramKind::Free, "t");
    let source = boxed(&mut free, 0.0, 0.0);
    let target = boxed(&mut free, 500.0, 0.0);
    let line = elbow(&mut free, source, target);
    assert!(lookup(&free, free.get(line).unwrap()).is_none());
    let mut diagram = Diagram::new(DiagramKind::OrgChart, "t");
    let source = boxed(&mut diagram, 0.0, 0.0);
    boxed(&mut diagram, 250.0, 0.0);
    let target = boxed(&mut diagram, 500.0, 0.0);
    let line = elbow(&mut diagram, source, target);
    assert!(lookup(&diagram, diagram.get(line).unwrap()).is_none());
}

#[test]
fn an_unrouted_line_takes_its_plain_way_through_what_blocks_it() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let _mid = table(&mut diagram, 250.0, 0.0);
    let target = table(&mut diagram, 500.0, 0.0);
    let line = link(&mut diagram, source, target);
    let element = diagram.get(line).unwrap();
    assert!(crate::layout::route(&diagram, element).len() > 2);
    assert!(unrouted(|| lookup(&diagram, element)).is_none());
    assert_eq!(
        unrouted(|| crate::layout::route(&diagram, element)).len(),
        2
    );
    assert!(lookup(&diagram, element).is_some());
}

#[test]
fn routes_pinned_by_with_routes_are_computed_once_a_line_asks() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let _mid = table(&mut diagram, 250.0, 0.0);
    let target = table(&mut diagram, 500.0, 0.0);
    let line = link(&mut diagram, source, target);
    let element = diagram.get(line).unwrap();
    let held = || PINNED.with(|p| p.borrow().as_ref().map(|(_, routes)| routes.is_some()));
    with_routes(&diagram, || {
        assert_eq!(held(), Some(false));
        let first = lookup(&diagram, element);
        assert_eq!(held(), Some(true));
        assert_eq!(first, lookup(&diagram, element));
    });
    assert_eq!(held(), None);
}

//! Router tests.

use super::*;
use crate::geom::Rect;

fn table(d: &mut Diagram, x: f32, y: f32) -> ElementId {
    d.add(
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

fn link(d: &mut Diagram, a: ElementId, b: ElementId) -> ElementId {
    d.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(a),
                arrow: false,
                ..Default::default()
            },
            b: LineEnd {
                element: Some(b),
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
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = table(&mut d, 0.0, 0.0);
    let b = table(&mut d, 300.0, 0.0);
    let l = link(&mut d, a, b);
    let pts = lookup(&d, d.get(l).unwrap()).unwrap();
    assert_eq!(pts.len(), 2);
}

#[test]
fn a_blocked_line_goes_around_through_a_corridor() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = table(&mut d, 0.0, 0.0);
    let _mid = table(&mut d, 250.0, 0.0);
    let b = table(&mut d, 500.0, 0.0);
    let l = link(&mut d, a, b);
    let pts = lookup(&d, d.get(l).unwrap()).unwrap();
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
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = table(&mut d, 0.0, 0.0);
    let b = table(&mut d, 400.0, -200.0);
    let c = table(&mut d, 400.0, 200.0);
    let l1 = link(&mut d, a, b);
    let l2 = link(&mut d, a, c);
    let p1 = lookup(&d, d.get(l1).unwrap()).unwrap();
    let p2 = lookup(&d, d.get(l2).unwrap()).unwrap();
    assert!(p1[0].y < p2[0].y, "{p1:?} {p2:?}");
}

#[test]
fn hand_drawn_and_conceptual_lines_are_left_alone() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = table(&mut d, 0.0, 0.0);
    let b = table(&mut d, 300.0, 0.0);
    let l = link(&mut d, a, b);
    if let ElementKind::Line(x) = &mut d.get_mut(l).unwrap().kind {
        x.smart = false;
    }
    assert!(lookup(&d, d.get(l).unwrap()).is_none());
    d.kind = DiagramKind::Conceptual;
    assert!(lookup(&d, d.get(l).unwrap()).is_none());
}

fn boxed(d: &mut Diagram, x: f32, y: f32) -> ElementId {
    d.add(
        ElementKind::Shape {
            shape: "rect".into(),
        },
        Rect::new(x, y, 100.0, 60.0),
        "",
    )
}

fn elbow(d: &mut Diagram, a: ElementId, b: ElementId) -> ElementId {
    let id = link(d, a, b);
    if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
        l.smart = true;
        l.path = LinePath::Orthogonal;
    }
    id
}

#[test]
fn elbow_lines_on_free_boards_go_around_a_shape_in_the_way() {
    let mut d = Diagram::new(DiagramKind::Free, "t");
    let a = boxed(&mut d, 0.0, 0.0);
    let middle = boxed(&mut d, 250.0, 0.0);
    let b = boxed(&mut d, 500.0, 0.0);
    let line = elbow(&mut d, a, b);
    let pts = lookup(&d, d.get(line).unwrap()).expect("blocked elbow lines are routed");
    let wall = d.get(middle).unwrap().bounds;
    assert!(pts.len() > 2);
    assert_eq!(crossings(&pts, &[wall]), 0);
}

#[test]
fn elbow_lines_with_a_clear_way_and_tree_kinds_are_left_alone() {
    let mut d = Diagram::new(DiagramKind::Free, "t");
    let a = boxed(&mut d, 0.0, 0.0);
    let b = boxed(&mut d, 500.0, 0.0);
    let line = elbow(&mut d, a, b);
    assert!(lookup(&d, d.get(line).unwrap()).is_none());
    let mut d = Diagram::new(DiagramKind::OrgChart, "t");
    let a = boxed(&mut d, 0.0, 0.0);
    boxed(&mut d, 250.0, 0.0);
    let b = boxed(&mut d, 500.0, 0.0);
    let line = elbow(&mut d, a, b);
    assert!(lookup(&d, d.get(line).unwrap()).is_none());
}

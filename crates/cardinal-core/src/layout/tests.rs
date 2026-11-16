//! Layout, routing and hit-testing tests.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

#[test]
fn clips_to_rect_border() {
    let outline = Outline::Rect(Rect::new(0.0, 0.0, 100.0, 50.0));
    let point = clip(&outline, Point::new(50.0, 25.0), Point::new(300.0, 25.0));
    assert!((point.x - 100.0).abs() < 0.01 && (point.y - 25.0).abs() < 0.01);
}

#[test]
fn clips_to_diamond() {
    let outline = Outline::Diamond(Rect::new(0.0, 0.0, 100.0, 50.0));
    let point = clip(&outline, Point::new(50.0, 25.0), Point::new(50.0, -100.0));
    assert!((point.y - 0.0).abs() < 0.01);
}

#[test]
fn routes_entity_relationship_border_to_border() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let entity = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
    let relationship = diagram.add(
        ElementKind::Relationship,
        Rect::new(300.0, 5.0, 100.0, 50.0),
        "R",
    );
    let line = diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(entity),
                arrow: false,
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(relationship),
                arrow: false,
                ..Default::default()
            },
            ..Line::default()
        }),
        Rect::default(),
        "",
    );
    let pts = route(&diagram, diagram.get(line).unwrap());
    assert!((pts[0].x - 120.0).abs() < 0.5, "{pts:?}");
    assert!((pts[1].x - 300.0).abs() < 0.5, "{pts:?}");
    move_elements(&mut diagram, &[entity], 10.0, 0.0);
    let pts = route(&diagram, diagram.get(line).unwrap());
    assert!((pts[0].x - 130.0).abs() < 0.5);
    assert_eq!(
        hit(&diagram, Point::new(200.0, 30.0), 4.0),
        Some(Hit::Element(line))
    );
    assert_eq!(
        hit(&diagram, Point::new(40.0, 30.0), 4.0),
        Some(Hit::Element(entity))
    );
}

#[test]
fn self_relationship_lines_do_not_overlap() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let entity = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
    let relationship = diagram.add(
        ElementKind::Relationship,
        Rect::new(300.0, 5.0, 100.0, 50.0),
        "R",
    );
    let mk = |d: &mut Diagram| {
        d.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(entity),
                    arrow: false,
                    ..Default::default()
                },
                line_end: LineEnd {
                    element: Some(relationship),
                    arrow: false,
                    ..Default::default()
                },
                ..Line::default()
            }),
            Rect::default(),
            "",
        )
    };
    let l1 = mk(&mut diagram);
    let l2 = mk(&mut diagram);
    let p1 = route(&diagram, diagram.get(l1).unwrap());
    let p2 = route(&diagram, diagram.get(l2).unwrap());
    assert!((p1[0].y - p2[0].y).abs() > 10.0);
}

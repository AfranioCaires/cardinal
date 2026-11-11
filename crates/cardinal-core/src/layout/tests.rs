//! Layout, routing and hit-testing tests.

use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

#[test]
fn clips_to_rect_border() {
    let o = Outline::Rect(Rect::new(0.0, 0.0, 100.0, 50.0));
    let p = clip(&o, Point::new(50.0, 25.0), Point::new(300.0, 25.0));
    assert!((p.x - 100.0).abs() < 0.01 && (p.y - 25.0).abs() < 0.01);
}

#[test]
fn clips_to_diamond() {
    let o = Outline::Diamond(Rect::new(0.0, 0.0, 100.0, 50.0));
    let p = clip(&o, Point::new(50.0, 25.0), Point::new(50.0, -100.0));
    assert!((p.y - 0.0).abs() < 0.01);
}

#[test]
fn routes_entity_relationship_border_to_border() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
    let r = d.add(
        ElementKind::Relationship,
        Rect::new(300.0, 5.0, 100.0, 50.0),
        "R",
    );
    let l = d.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(a),
                arrow: false,
                ..Default::default()
            },
            b: LineEnd {
                element: Some(r),
                arrow: false,
                ..Default::default()
            },
            ..Line::default()
        }),
        Rect::default(),
        "",
    );
    let pts = route(&d, d.get(l).unwrap());
    assert!((pts[0].x - 120.0).abs() < 0.5, "{pts:?}");
    assert!((pts[1].x - 300.0).abs() < 0.5, "{pts:?}");
    move_elements(&mut d, &[a], 10.0, 0.0);
    let pts = route(&d, d.get(l).unwrap());
    assert!((pts[0].x - 130.0).abs() < 0.5);
    assert_eq!(hit(&d, Point::new(200.0, 30.0), 4.0), Some(Hit::Element(l)));
    assert_eq!(hit(&d, Point::new(40.0, 30.0), 4.0), Some(Hit::Element(a)));
}

#[test]
fn self_relationship_lines_do_not_overlap() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
    let r = d.add(
        ElementKind::Relationship,
        Rect::new(300.0, 5.0, 100.0, 50.0),
        "R",
    );
    let mk = |d: &mut Diagram| {
        d.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(a),
                    arrow: false,
                    ..Default::default()
                },
                b: LineEnd {
                    element: Some(r),
                    arrow: false,
                    ..Default::default()
                },
                ..Line::default()
            }),
            Rect::default(),
            "",
        )
    };
    let l1 = mk(&mut d);
    let l2 = mk(&mut d);
    let p1 = route(&d, d.get(l1).unwrap());
    let p2 = route(&d, d.get(l2).unwrap());
    assert!((p1[0].y - p2[0].y).abs() > 10.0);
}

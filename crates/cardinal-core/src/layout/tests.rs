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
    crate::route::with_routes(&diagram, || {
        assert_eq!(route(&diagram, diagram.get(l1).unwrap()), p1);
        assert_eq!(route(&diagram, diagram.get(l2).unwrap()), p2);
    });
}

#[test]
fn an_elbow_line_leaves_along_the_flow_of_a_diagram_laid_out_from_text() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let shape = || ElementKind::Shape {
        shape: "flow_process".into(),
    };
    let source = diagram.add(shape(), Rect::new(0.0, 0.0, 100.0, 50.0), "A");
    let target = diagram.add(shape(), Rect::new(300.0, 80.0, 100.0, 50.0), "B");
    let line = diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(source),
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(target),
                arrow: true,
                ..Default::default()
            },
            path: LinePath::Orthogonal,
            ..Line::default()
        }),
        Rect::default(),
        "",
    );
    let sideways = route(&diagram, diagram.get(line).unwrap());
    assert!((sideways[0].y - sideways[1].y).abs() < 0.5, "{sideways:?}");
    crate::extra::set_flow_direction(&mut diagram.extra, Some(crate::extra::FlowDirection::Down));
    let down = route(&diagram, diagram.get(line).unwrap());
    assert!((down[0].x - down[1].x).abs() < 0.5, "{down:?}");
    assert!((down[0].y - 50.0).abs() < 0.5, "{down:?}");
}

fn joined(diagram: &mut Diagram, source: ElementId, target: ElementId) -> ElementId {
    diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(source),
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(target),
                ..Default::default()
            },
            ..Line::default()
        }),
        Rect::default(),
        "",
    )
}

#[test]
fn a_move_carries_lines_between_moved_shapes_and_reshapes_lines_to_shapes_that_stay() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let shape = |d: &mut Diagram, x: f32| {
        d.add(
            ElementKind::Shape {
                shape: "rect".into(),
            },
            Rect::new(x, 0.0, 100.0, 60.0),
            "",
        )
    };
    let (first, second, still) = (
        shape(&mut diagram, 0.0),
        shape(&mut diagram, 200.0),
        shape(&mut diagram, 400.0),
    );
    let inside = joined(&mut diagram, first, second);
    let outward = joined(&mut diagram, second, still);
    let away = joined(&mut diagram, still, still);
    let reach = move_reach(&diagram, &[first, second]);
    assert_eq!(reach.carried, [first, second, inside].into_iter().collect());
    assert_eq!(reach.reshaped, [outward].into_iter().collect());
    assert!(!reach.carried.contains(&away) && !reach.reshaped.contains(&away));
}

#[test]
fn a_move_inside_a_container_leaves_the_container_and_the_other_members_as_they_are() {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "t");
    let shape = |d: &mut Diagram, rect: Rect| {
        d.add(
            ElementKind::Shape {
                shape: "rect".into(),
            },
            rect,
            "",
        )
    };
    let zone = shape(&mut diagram, Rect::new(0.0, 0.0, 600.0, 400.0));
    let (member, other) = (
        shape(&mut diagram, Rect::new(20.0, 20.0, 100.0, 60.0)),
        shape(&mut diagram, Rect::new(300.0, 20.0, 100.0, 60.0)),
    );
    diagram.get_mut(zone).unwrap().container = true;
    diagram.adopt(&[member, other]);
    assert_eq!(diagram.get(member).unwrap().owner, Some(zone));
    let reach = move_reach(&diagram, &[member]);
    assert_eq!(reach.carried, [member].into_iter().collect());
    assert!(reach.reshaped.is_empty());
}

#[test]
fn a_move_reshapes_the_group_around_a_moved_member() {
    let mut diagram = Diagram::new(DiagramKind::Free, "t");
    let shape = |d: &mut Diagram, x: f32| {
        d.add(
            ElementKind::Shape {
                shape: "rect".into(),
            },
            Rect::new(x, 0.0, 100.0, 60.0),
            "",
        )
    };
    let (member, other) = (shape(&mut diagram, 0.0), shape(&mut diagram, 200.0));
    let group = diagram.group(&[member, other]).unwrap();
    let reach = move_reach(&diagram, &[member]);
    assert_eq!(reach.carried, [member].into_iter().collect());
    assert_eq!(reach.reshaped, [group].into_iter().collect());
    let whole = move_reach(&diagram, &[group]);
    assert_eq!(whole.carried, [group, member, other].into_iter().collect());
    assert!(whole.reshaped.is_empty());
}

const FINGER: Reach = Reach {
    shape: 12.0,
    line: 20.0,
};

fn boxed(diagram: &mut Diagram, y: f32) -> ElementId {
    let shape = ElementKind::Shape {
        shape: "rect".into(),
    };
    diagram.add(shape, Rect::new(0.0, y, 100.0, 60.0), "")
}

#[test]
fn a_finger_reaches_a_box_just_outside_its_edge() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Reach");
    let top = boxed(&mut diagram, 0.0);
    let hit = |x, y| hit_within(&diagram, Point::new(x, y), FINGER);
    assert_eq!(hit(108.0, 30.0), Some(Hit::Element(top)));
    assert_eq!(hit(130.0, 30.0), None);
    assert_eq!(hit(50.0, 55.0), Some(Hit::Element(top)));
}

#[test]
fn a_finger_between_two_close_boxes_picks_the_line_that_joins_them() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Reach");
    let top = boxed(&mut diagram, 0.0);
    let below = boxed(&mut diagram, 80.0);
    let line = crate::edit::connect(&mut diagram, top, below).unwrap()[0];
    let hit = |x, y| hit_within(&diagram, Point::new(x, y), FINGER);
    assert_eq!(hit(54.0, 70.0), Some(Hit::Element(line)));
    assert_eq!(
        hit(80.0, 64.0),
        Some(Hit::Element(top)),
        "the box is nearer"
    );
    assert_eq!(hit(50.0, 55.0), Some(Hit::Element(top)), "inside the box");
}

#[test]
fn a_finger_picks_a_line_by_its_text_and_from_inside_a_container() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Reach");
    let top = boxed(&mut diagram, 0.0);
    let below = boxed(&mut diagram, 200.0);
    let line = crate::edit::connect(&mut diagram, top, below).unwrap()[0];
    diagram.get_mut(line).unwrap().text = "Approved today".into();
    let zone = diagram.add(
        ElementKind::Shape {
            shape: "uml_system".into(),
        },
        Rect::new(-50.0, -50.0, 400.0, 400.0),
        "",
    );
    let hit = |x, y| hit_within(&diagram, Point::new(x, y), FINGER);
    assert_eq!(hit(140.0, 130.0), Some(Hit::Element(line)), "on its text");
    assert_eq!(
        hit(35.0, 100.0),
        Some(Hit::Element(line)),
        "beside its path"
    );
    assert_eq!(hit(250.0, 130.0), Some(Hit::Element(zone)));
}

#[test]
fn a_line_keeps_the_course_it_is_given() {
    let mut line = Line {
        points: vec![Point::default(); 4],
        ..Line::default()
    };
    for course in Course::ALL {
        line.set_course(course);
        assert_eq!(line.course(), course);
    }
    assert_eq!(line.points.len(), 2);
}

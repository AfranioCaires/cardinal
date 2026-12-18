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

/// Three tables in a row and a line from the first to the last, routed around the middle one.
fn blocked() -> (Diagram, [ElementId; 3], ElementId) {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let source = table(&mut diagram, 0.0, 0.0);
    let middle = table(&mut diagram, 250.0, 0.0);
    let target = table(&mut diagram, 500.0, 0.0);
    let line = link(&mut diagram, source, target);
    (diagram, [source, middle, target], line)
}

fn line_of(diagram: &Diagram, line: ElementId) -> Option<Vec<Point>> {
    lookup(diagram, diagram.get(line).unwrap())
}

/// The routes of `diagram` computed on a thread of their own, with nothing remembered.
fn routed_elsewhere(diagram: &Diagram, line: ElementId) -> Option<Vec<Point>> {
    let diagram = diagram.clone();
    std::thread::spawn(move || line_of(&diagram, line))
        .join()
        .unwrap()
}

#[test]
fn deferred_routing_runs_on_another_thread_and_lands_identical() {
    let (diagram, _, line) = blocked();
    let asked = deferred(|| line_of(&diagram, line));
    assert_eq!(
        asked, None,
        "nothing was known, so the line takes its plain route"
    );
    let job = next_job().expect("the routing was asked for");
    assert!(next_job().is_none(), "one routing runs at a time");
    let routed = std::thread::spawn(move || job.run()).join().unwrap();
    assert!(settle(routed, Some(&diagram)));
    assert_eq!(settled(), 1);
    assert!(idle());
    let landed = deferred(|| line_of(&diagram, line));
    assert!(landed.as_ref().is_some_and(|pts| pts.len() > 2));
    assert_eq!(landed, routed_elsewhere(&diagram, line));
}

#[test]
fn routing_for_a_diagram_that_changed_since_is_discarded() {
    let (mut diagram, [source, ..], line) = blocked();
    deferred(|| line_of(&diagram, line));
    let job = next_job().unwrap();
    crate::layout::move_elements(&mut diagram, &[source], 0.0, 40.0);
    assert!(!settle(job.run(), Some(&diagram)));
    let (other, _, other_line) = blocked();
    deferred(|| line_of(&other, other_line));
    let gone = next_job().unwrap();
    assert!(!settle(gone.run(), None), "the diagram it was for is gone");
    assert_eq!(settled(), 0);
    deferred(|| line_of(&diagram, line));
    let again = next_job().expect("the changed diagram is asked for again");
    assert!(settle(again.run(), Some(&diagram)));
    assert_eq!(
        deferred(|| line_of(&diagram, line)),
        routed_elsewhere(&diagram, line)
    );
}

#[test]
fn while_routing_runs_only_the_latest_diagram_waits() {
    let (mut diagram, [source, ..], line) = blocked();
    deferred(|| line_of(&diagram, line));
    let running = next_job().unwrap();
    for _ in 0..3 {
        crate::layout::move_elements(&mut diagram, &[source], 0.0, 10.0);
        deferred(|| line_of(&diagram, line));
    }
    assert!(next_job().is_none());
    assert!(!settle(running.run(), Some(&diagram)));
    let latest = next_job().expect("the latest diagram waited");
    assert!(next_job().is_none(), "the ones before it gave way");
    assert!(settle(latest.run(), Some(&diagram)));
    assert!(idle());
}

#[test]
fn while_routing_runs_lines_keep_their_route_moved_with_both_ends() {
    let (mut diagram, [source, middle, target], line) = blocked();
    let before = line_of(&diagram, line).unwrap();
    crate::layout::move_elements(&mut diagram, &[source, middle, target], 30.0, 20.0);
    let moved: Vec<Point> = before.iter().map(|p| p.offset(30.0, 20.0)).collect();
    let shown = deferred(|| line_of(&diagram, line)).unwrap();
    for (shown, moved) in shown.iter().zip(&moved) {
        assert!((shown.x - moved.x).abs() < 0.01 && (shown.y - moved.y).abs() < 0.01);
    }
    assert_eq!(shown.len(), moved.len());
    crate::layout::move_elements(&mut diagram, &[source], 0.0, 15.0);
    assert_eq!(
        deferred(|| line_of(&diagram, line)),
        None,
        "one end moved alone, so the line takes its plain route"
    );
}

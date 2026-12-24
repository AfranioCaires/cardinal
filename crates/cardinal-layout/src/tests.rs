//! Tests for the shared layout helpers.

use super::*;
use crate::logical::fit_screen;
use cardinal_core::geom::{Point, Rect};
use cardinal_core::layout;
use cardinal_core::model::*;

#[test]
fn tall_strips_are_repacked_like_a_screen() {
    let sizes = vec![(160.0, 400.0); 40];
    let strip: Vec<Point> = (0..40).map(|i| Point::new(0.0, i as f32 * 470.0)).collect();
    let pts = fit_screen(strip, &sizes);
    let right = pts.iter().map(|p| p.x + 160.0).fold(0.0, f32::max);
    let bottom = pts.iter().map(|p| p.y + 400.0).fold(0.0, f32::max);
    let aspect = right / bottom;
    assert!((1.0..2.6).contains(&aspect), "aspect {aspect}");
    assert_eq!(pts[1].y, pts[0].y);
    for i in 0..40 {
        for j in i + 1..40 {
            let apart =
                (pts[i].x - pts[j].x).abs() >= 160.0 || (pts[i].y - pts[j].y).abs() >= 400.0;
            assert!(apart, "{i} and {j} overlap");
        }
    }
}

#[test]
fn screen_shaped_layouts_are_kept() {
    let sizes = vec![(100.0, 60.0); 12];
    let grid: Vec<Point> = (0..12)
        .map(|i| Point::new((i % 4) as f32 * 140.0, (i / 4) as f32 * 130.0))
        .collect();
    assert_eq!(fit_screen(grid.clone(), &sizes), grid);
}

use cardinal_core::edit;
use cardinal_core::uml::{set_message_height, Relation};

fn overlaps(diagram: &Diagram) -> Vec<(String, String)> {
    let rects: Vec<(&Element, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| is_node(e))
        .map(|e| (e, layout::drawn_bounds(e)))
        .collect();
    let mut out = Vec::new();
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            if rects[i].1.intersects(&rects[j].1) {
                out.push((rects[i].0.text.clone(), rects[j].0.text.clone()));
            }
        }
    }
    out
}

fn logical_chain() -> (Diagram, ElementId, ElementId, ElementId) {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let parent = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let child = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let grandchild = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    for table in [parent, child, grandchild] {
        edit::add_field(&mut diagram, table, true, false);
    }
    edit::connect_tables(&mut diagram, child, parent).unwrap();
    edit::connect_tables(&mut diagram, grandchild, child).unwrap();
    (diagram, parent, child, grandchild)
}

#[test]
fn logical_parents_left_of_children() {
    let (mut model, parent, child, grandchild) = logical_chain();
    let vertical = LayoutOptions { horizontal: false };
    let mut diagram = model.clone();
    layout_logical(&mut diagram, &vertical);
    let y = |id| diagram.get(id).unwrap().bounds.y;
    assert!(y(parent) < y(child) && y(child) < y(grandchild));
    layout_logical(&mut model, &LayoutOptions::default());
    let x = |id| model.get(id).unwrap().bounds.x;
    assert!(x(parent) < x(child) && x(child) < x(grandchild));
    assert!(overlaps(&model).is_empty());
    for line in model.elements.iter().filter(|e| e.kind.is_line()) {
        assert_eq!(line.line().unwrap().points.len(), 2);
        let points = layout::route(&model, line);
        let pa = layout::drawn_bounds(model.get(line.line().unwrap().a.element.unwrap()).unwrap());
        assert!(
            (points[0].y - pa.y).abs() < 0.5
                || (points[0].y - pa.bottom()).abs() < 0.5
                || (points[0].x - pa.x).abs() < 0.5
                || (points[0].x - pa.right()).abs() < 0.5
        );
    }
    let before = model.clone();
    layout_logical(&mut model, &LayoutOptions::default());
    assert_eq!(before, model, "deterministic and idempotent");
}

#[test]
fn tidy_removes_overlaps_and_keeps_order() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let left = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    let right = edit::create(&mut diagram, ElementKind::Entity, Point::new(130.0, 105.0));
    let below = edit::create(&mut diagram, ElementKind::Entity, Point::new(103.0, 300.0));
    edit::connect_conceptual(&mut diagram, left, right).unwrap();
    assert!(!overlaps(&diagram).is_empty());
    let (ca, cc) = (
        diagram.get(left).unwrap().bounds,
        diagram.get(below).unwrap().bounds,
    );
    tidy(&mut diagram, &[]);
    assert!(overlaps(&diagram).is_empty(), "{:?}", overlaps(&diagram));
    let x = |id| diagram.get(id).unwrap().bounds.x;
    let y = |id| diagram.get(id).unwrap().bounds.y;
    assert!(x(left) < x(right));
    assert!(y(left) < y(below));
    assert_eq!(
        diagram.get(left).unwrap().bounds,
        ca,
        "nodes clear of others stay put"
    );
    assert_eq!(
        diagram.get(below).unwrap().bounds,
        cc,
        "nodes clear of others stay put"
    );
    assert_eq!(x(right) % 10.0, 0.0, "a pushed node lands on the grid");
}

#[test]
fn tidy_selection_only_moves_selected() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let fixed = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    let selected = edit::create(&mut diagram, ElementKind::Entity, Point::new(110.0, 100.0));
    let ra = diagram.get(fixed).unwrap().bounds;
    tidy(&mut diagram, &[selected]);
    assert_eq!(diagram.get(fixed).unwrap().bounds, ra);
    assert!(!diagram
        .get(fixed)
        .unwrap()
        .bounds
        .intersects(&diagram.get(selected).unwrap().bounds));
}

#[test]
fn tidy_keeps_shapes_inside_the_shape_holding_them() {
    let mut diagram = Diagram::new(DiagramKind::Free, "t");
    let frame = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let inner = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    let outside = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
    diagram.get_mut(frame).unwrap().bounds = Rect::new(100.0, 100.0, 400.0, 300.0);
    diagram.get_mut(inner).unwrap().bounds = Rect::new(150.0, 150.0, 120.0, 60.0);
    diagram.get_mut(outside).unwrap().bounds = Rect::new(480.0, 120.0, 120.0, 60.0);
    let held = diagram.get(inner).unwrap().bounds;
    tidy(&mut diagram, &[]);
    let (frame_bounds, inner_bounds) = (
        diagram.get(frame).unwrap().bounds,
        diagram.get(inner).unwrap().bounds,
    );
    assert_eq!(inner_bounds, held, "the held shape is not pushed out");
    assert!(
        inner_bounds.x >= frame_bounds.x
            && inner_bounds.right() <= frame_bounds.right()
            && inner_bounds.y >= frame_bounds.y
            && inner_bounds.bottom() <= frame_bounds.bottom()
    );
    let rect = diagram.get(outside).unwrap().bounds;
    assert!(
        !rect.intersects(&frame_bounds),
        "the shape straddling the frame is moved clear of it"
    );
}

#[test]
fn trees_put_each_level_in_a_column_and_center_parents_on_their_children() {
    let mut diagram = Diagram::new(DiagramKind::OrgChart, "t");
    let def = cardinal_core::shapes::def("org_person").unwrap();
    let at = |d: &mut Diagram, x: f32, y: f32| edit::create_shape(d, def, Point::new(x, y));
    let boss = at(&mut diagram, 500.0, 500.0);
    let first = at(&mut diagram, 0.0, 0.0);
    let second = at(&mut diagram, 0.0, 300.0);
    let third = at(&mut diagram, 0.0, 600.0);
    for kid in [first, second, third] {
        edit::connect_shapes(&mut diagram, boss, kid).unwrap();
    }
    let lone = at(&mut diagram, 900.0, 900.0);
    let before = |diagram: &Diagram| {
        diagram
            .elements
            .iter()
            .filter(|e| !e.kind.is_line())
            .map(|e| (e.bounds.x, e.bounds.y))
            .fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)))
    };
    let corner = before(&diagram);
    layout_tree(&mut diagram);
    let bounds = |id| diagram.get(id).unwrap().bounds;
    assert!([first, second, third]
        .iter()
        .all(|k| bounds(*k).x > bounds(boss).right()));
    assert_eq!(bounds(first).x, bounds(third).x);
    assert!(
        bounds(first).y < bounds(second).y && bounds(second).y < bounds(third).y,
        "children keep their order"
    );
    assert!((bounds(boss).center().y - bounds(second).center().y).abs() <= 10.0);
    assert!(
        bounds(lone).y > bounds(third).bottom(),
        "a second tree goes after the first"
    );
    let moved = before(&diagram);
    assert!(
        (moved.0 - corner.0).abs() <= 10.0 && (moved.1 - corner.1).abs() <= 10.0,
        "the drawing keeps its corner, up to the grid"
    );

    diagram
        .extra
        .insert(cardinal_core::extra::TREE_DIRECTION.into(), "down".into());
    layout_tree(&mut diagram);
    let bounds = |id| diagram.get(id).unwrap().bounds;
    assert!([first, second, third]
        .iter()
        .all(|k| bounds(*k).y > bounds(boss).bottom()));
    assert!(bounds(first).x < bounds(second).x && bounds(second).x < bounds(third).x);
}

#[test]
fn mind_maps_grow_both_ways_around_a_fixed_central_topic() {
    use cardinal_core::mind::add_topic;
    let mut diagram = Diagram::new(DiagramKind::MindMap, "t");
    let root = cardinal_core::edit::create_shape(
        &mut diagram,
        cardinal_core::shapes::def("mind_root").unwrap(),
        Point::new(400.0, 300.0),
    );
    let first = add_topic(&mut diagram, root).unwrap();
    let second = add_topic(&mut diagram, root).unwrap();
    let a1 = add_topic(&mut diagram, first).unwrap();
    let a2 = add_topic(&mut diagram, first).unwrap();
    let start = diagram.get(root).unwrap().bounds;
    layout_mind(&mut diagram);
    let bounds = |d: &Diagram, id| d.get(id).unwrap().bounds;
    assert_eq!(bounds(&diagram, root), start, "the central topic stays put");
    assert!(
        bounds(&diagram, first).x > start.right() && bounds(&diagram, second).right() < start.x
    );
    assert!(
        bounds(&diagram, a1).x > bounds(&diagram, first).right()
            && bounds(&diagram, a1).bottom() <= bounds(&diagram, a2).y
    );
    let once = diagram.clone();
    layout_mind(&mut diagram);
    assert_eq!(diagram, once, "laying out again changes nothing");

    diagram
        .extra
        .insert(cardinal_core::extra::MIND_LAYOUT.into(), "right".into());
    layout_mind(&mut diagram);
    assert!(bounds(&diagram, second).x > start.right());
}

#[test]
fn nodes_placed_by_hand_stay_where_they_were_dropped() {
    let mut diagram = Diagram::new(DiagramKind::OrgChart, "t");
    let def = cardinal_core::shapes::def("org_person").unwrap();
    let boss = edit::create_shape(&mut diagram, def, Point::new(0.0, 0.0));
    let kid = edit::create_shape(&mut diagram, def, Point::new(300.0, 0.0));
    edit::connect_shapes(&mut diagram, boss, kid).unwrap();
    keep_arranged(&mut diagram);
    assert!(arranges_itself(&diagram));
    layout::move_elements(&mut diagram, &[kid], 0.0, 400.0);
    placed_by_hand(&mut diagram);
    let dropped = diagram.get(kid).unwrap().bounds;
    keep_arranged(&mut diagram);
    assert!(!arranges_itself(&diagram));
    assert_eq!(diagram.get(kid).unwrap().bounds, dropped);
    // Other diagram kinds never lay themselves out, so nothing is recorded for them.
    let mut free = Diagram::new(DiagramKind::Free, "f");
    placed_by_hand(&mut free);
    assert!(free.extra.is_empty());
}

#[test]
fn every_kind_that_is_laid_out_has_an_engine() {
    use cardinal_core::kinds::Layout;
    for kind in DiagramKind::ALL {
        if kind.spec().layout != Layout::ByHand {
            assert_ne!(crate::engine(kind), crate::Engine::Tidy, "{kind:?}");
        }
    }
}

#[test]
fn a_flowchart_is_laid_out_along_its_direction_from_where_it_was() {
    use cardinal_core::extra::{set_flow_direction, FlowDirection};
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "f");
    let shape = |name: &str| ElementKind::Shape { shape: name.into() };
    let start = diagram.add(
        shape("flow_terminator"),
        Rect::new(300.0, 500.0, 120.0, 58.0),
        "Start",
    );
    let step = diagram.add(
        shape("flow_process"),
        Rect::new(100.0, 100.0, 120.0, 58.0),
        "Step",
    );
    let end = diagram.add(
        shape("flow_terminator"),
        Rect::new(500.0, 120.0, 120.0, 58.0),
        "End",
    );
    cardinal_core::edit::add_line(&mut diagram, start, step, true);
    cardinal_core::edit::add_line(&mut diagram, step, end, true);
    set_flow_direction(&mut diagram.extra, Some(FlowDirection::Down));
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |id| diagram.get(id).unwrap().bounds;
    assert!(at(start).bottom() < at(step).y && at(step).bottom() < at(end).y);
    assert_eq!(at(start).center().x, at(end).center().x);
    let first = [at(start), at(step), at(end)]
        .into_iter()
        .reduce(|a, b| a.union(&b))
        .unwrap();
    assert_eq!((first.x, first.y), (100.0, 100.0));
    set_flow_direction(&mut diagram.extra, Some(FlowDirection::Left));
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |id| diagram.get(id).unwrap().bounds;
    assert!(at(start).x > at(step).right() && at(step).x > at(end).right());
}

#[test]
fn a_container_holds_its_members_after_layout() {
    let mut diagram = Diagram::new(DiagramKind::C4, "c");
    let shape = |name: &str| ElementKind::Shape { shape: name.into() };
    let boundary = diagram.add(
        shape("free_rectangle"),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        "System",
    );
    let api = diagram.add(
        shape("free_rectangle"),
        Rect::new(600.0, 600.0, 120.0, 60.0),
        "API",
    );
    let db = diagram.add(
        shape("free_rectangle"),
        Rect::new(900.0, 50.0, 120.0, 60.0),
        "DB",
    );
    let user = diagram.add(
        shape("free_rectangle"),
        Rect::new(50.0, 400.0, 120.0, 60.0),
        "User",
    );
    for id in [api, db] {
        diagram.get_mut(id).unwrap().owner = Some(boundary);
    }
    diagram.get_mut(boundary).unwrap().container = true;
    cardinal_core::edit::add_line(&mut diagram, user, api, true);
    cardinal_core::edit::add_line(&mut diagram, api, db, true);
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |id| diagram.get(id).unwrap().bounds;
    for id in [api, db] {
        assert_eq!(at(boundary).union(&at(id)), at(boundary));
    }
    assert!(!at(boundary).intersects(&at(user)));
}

#[test]
fn without_a_direction_the_layout_keeps_the_way_the_drawing_ran() {
    let mut diagram = Diagram::new(DiagramKind::Dfd, "d");
    let shape = || ElementKind::Shape {
        shape: "free_rectangle".into(),
    };
    let ids: Vec<ElementId> = [0.0, 250.0, 500.0]
        .into_iter()
        .map(|x| diagram.add(shape(), Rect::new(x, (x / 5.0).round(), 100.0, 50.0), "N"))
        .collect();
    for pair in ids.windows(2) {
        cardinal_core::edit::add_line(&mut diagram, pair[0], pair[1], true);
    }
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |i: usize| diagram.get(ids[i]).unwrap().bounds;
    assert!(at(0).right() < at(1).x && at(1).right() < at(2).x);
    assert_eq!(at(0).y, at(2).y);
}

#[test]
fn layers_leave_room_for_a_long_connection_label() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "f");
    let shape = || ElementKind::Shape {
        shape: "flow_process".into(),
    };
    let from = diagram.add(shape(), Rect::new(0.0, 0.0, 120.0, 58.0), "A");
    let to = diagram.add(shape(), Rect::new(300.0, 0.0, 120.0, 58.0), "B");
    let line = cardinal_core::edit::add_line(&mut diagram, from, to, true);
    diagram.get_mut(line).unwrap().text = "a rather long connection label".into();
    arrange(&mut diagram, &LayoutOptions::default());
    let gap = diagram.get(to).unwrap().bounds.x - diagram.get(from).unwrap().bounds.right();
    let label = "a rather long connection label".len() as f32 * 12.0 * 0.6;
    assert!(gap >= label, "{gap} < {label}");
}

#[test]
fn bpmn_lanes_stack_in_their_pool_and_objects_follow_the_flow_inside_their_lane() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "b");
    let shape = |name: &str| ElementKind::Shape { shape: name.into() };
    let pool = diagram.add(
        shape("bpmn_pool"),
        Rect::new(0.0, 0.0, 600.0, 300.0),
        "Shop",
    );
    let sales = diagram.add(
        shape("bpmn_lane"),
        Rect::new(30.0, 0.0, 570.0, 150.0),
        "Sales",
    );
    let stock = diagram.add(
        shape("bpmn_lane"),
        Rect::new(30.0, 150.0, 570.0, 150.0),
        "Stock",
    );
    let start = diagram.add(shape("bpmn_start"), Rect::new(500.0, 200.0, 36.0, 36.0), "");
    let order = diagram.add(
        shape("bpmn_task"),
        Rect::new(60.0, 220.0, 120.0, 70.0),
        "Order",
    );
    let pick = diagram.add(
        shape("bpmn_task"),
        Rect::new(300.0, 20.0, 120.0, 70.0),
        "Pick",
    );
    for (id, owner) in [
        (sales, pool),
        (stock, pool),
        (start, sales),
        (order, sales),
        (pick, stock),
    ] {
        diagram.get_mut(id).unwrap().owner = Some(owner);
    }
    cardinal_core::edit::add_line(&mut diagram, start, order, true);
    cardinal_core::edit::add_line(&mut diagram, order, pick, true);
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |id| diagram.get(id).unwrap().bounds;
    for (id, lane) in [(start, sales), (order, sales), (pick, stock)] {
        assert_eq!(at(lane).union(&at(id)), at(lane), "{id:?}");
    }
    assert_eq!(at(sales).bottom(), at(stock).y);
    assert_eq!(at(pool).union(&at(sales)).union(&at(stock)), at(pool));
    assert!(at(start).right() < at(order).x && at(order).right() < at(pick).x);
}

#[test]
fn a_bpmn_record_sits_under_its_step_and_a_dead_end_under_its_gateway() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "b");
    let shape = |name: &str| ElementKind::Shape { shape: name.into() };
    let check = diagram.add(
        shape("bpmn_task"),
        Rect::new(0.0, 0.0, 120.0, 70.0),
        "Check",
    );
    let record = diagram.add(
        shape("bpmn_data_object"),
        Rect::new(400.0, 0.0, 40.0, 50.0),
        "Order",
    );
    let gate = diagram.add(shape("bpmn_gateway"), Rect::new(200.0, 0.0, 50.0, 50.0), "");
    let pay = diagram.add(
        shape("bpmn_task"),
        Rect::new(300.0, 0.0, 120.0, 70.0),
        "Pay",
    );
    let stop = diagram.add(shape("bpmn_end"), Rect::new(600.0, 300.0, 36.0, 36.0), "");
    let ship = diagram.add(
        shape("bpmn_task"),
        Rect::new(500.0, 0.0, 120.0, 70.0),
        "Ship",
    );
    for (from, to) in [
        (check, record),
        (check, gate),
        (gate, pay),
        (gate, stop),
        (pay, ship),
    ] {
        cardinal_core::edit::add_line(&mut diagram, from, to, true);
    }
    arrange(&mut diagram, &LayoutOptions::default());
    let at = |id| diagram.get(id).unwrap().bounds;
    let under = |top: ElementId, below: ElementId| {
        (at(top).center().x - at(below).center().x).abs() < 0.5 && at(below).y > at(top).bottom()
    };
    assert!(under(check, record));
    assert!(under(gate, stop));
    assert!(at(gate).right() < at(pay).x && at(pay).right() < at(ship).x);
}

fn shape(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let def = cardinal_core::shapes::def(id).unwrap();
    let element = edit::create_shape(diagram, def, Point::new(x, y));
    diagram.get_mut(element).unwrap().text = text.into();
    element
}

fn relate(diagram: &mut Diagram, from: ElementId, to: ElementId, relation: Relation) {
    let line = edit::add_line(diagram, from, to, true);
    relation.apply(diagram.get_mut(line).unwrap());
}

/// Arranges a copy twice and checks that the result is the same and stable.
fn arranged_stably(diagram: &Diagram) -> Diagram {
    let mut first = diagram.clone();
    arrange(&mut first, &LayoutOptions::default());
    let mut again = diagram.clone();
    arrange(&mut again, &LayoutOptions::default());
    assert_eq!(first, again, "deterministic");
    let mut twice = first.clone();
    arrange(&mut twice, &LayoutOptions::default());
    assert_eq!(first, twice, "idempotent");
    first
}

#[test]
fn class_parents_and_wholes_go_above_without_overlaps() {
    let mut diagram = Diagram::new(DiagramKind::Class, "c");
    let checking = shape(&mut diagram, "uml_class", 0.0, 0.0, "Checking");
    let savings = shape(&mut diagram, "uml_class", 10.0, 0.0, "Savings");
    let account = shape(&mut diagram, "uml_class", 0.0, 500.0, "Account");
    let entry = shape(&mut diagram, "uml_class", 5.0, 5.0, "Entry");
    let auditable = shape(&mut diagram, "uml_interface", 0.0, 900.0, "Auditable");
    relate(&mut diagram, checking, account, Relation::Generalization);
    relate(&mut diagram, savings, account, Relation::Generalization);
    relate(&mut diagram, account, auditable, Relation::Realization);
    relate(&mut diagram, entry, account, Relation::Composition);
    // Against the hierarchy, which must win.
    relate(
        &mut diagram,
        checking,
        auditable,
        Relation::DirectedAssociation,
    );
    let diagram = arranged_stably(&diagram);
    let at = |id| diagram.get(id).unwrap().bounds;
    assert!(at(auditable).bottom() < at(account).y);
    for child in [checking, savings, entry] {
        assert!(at(account).bottom() < at(child).y);
    }
    assert!(overlaps(&diagram).is_empty());
}

#[test]
fn use_cases_stay_in_their_boundary() {
    let mut diagram = Diagram::new(DiagramKind::UseCase, "u");
    let system = shape(&mut diagram, "uml_system", 300.0, 200.0, "Shop");
    let order = shape(&mut diagram, "uml_use_case", 300.0, 150.0, "Order");
    let pay = shape(&mut diagram, "uml_use_case", 300.0, 180.0, "Pay");
    let actor = shape(&mut diagram, "uml_actor", 20.0, 200.0, "Customer");
    edit::add_line(&mut diagram, actor, order, true);
    relate(&mut diagram, order, pay, Relation::Include);
    let diagram = arranged_stably(&diagram);
    let at = |id| diagram.get(id).unwrap().bounds;
    for id in [order, pay] {
        assert_eq!(at(system).union(&at(id)), at(system));
        assert_eq!(diagram.get(id).unwrap().owner, None);
    }
    assert!(!at(system).intersects(&at(actor)));
    assert!(at(actor).right() < at(order).x && at(order).right() < at(pay).x);
}

#[test]
fn composite_states_hold_their_states() {
    let mut diagram = Diagram::new(DiagramKind::State, "s");
    let idle = shape(&mut diagram, "uml_state", 0.0, 0.0, "Idle");
    let busy = shape(&mut diagram, "uml_state", 500.0, 0.0, "Busy");
    diagram.get_mut(busy).unwrap().bounds = Rect::new(400.0, 0.0, 400.0, 300.0);
    let load = shape(&mut diagram, "uml_state", 500.0, 80.0, "Load");
    let save = shape(&mut diagram, "uml_state", 520.0, 100.0, "Save");
    relate(&mut diagram, idle, busy, Relation::Transition);
    relate(&mut diagram, load, save, Relation::Transition);
    let diagram = arranged_stably(&diagram);
    let at = |id| diagram.get(id).unwrap().bounds;
    assert_eq!(at(busy).union(&at(load)).union(&at(save)), at(busy));
    assert!(!at(load).intersects(&at(save)));
    assert!(!at(busy).intersects(&at(idle)));
}

#[test]
fn swimlanes_stay_side_by_side_with_the_flow_going_down_across_them() {
    let mut diagram = Diagram::new(DiagramKind::Activity, "a");
    let sales = shape(&mut diagram, "activity_lane", 300.0, 290.0, "Sales");
    let stock = shape(&mut diagram, "activity_lane", 900.0, 290.0, "Stock");
    let order = shape(&mut diagram, "activity_action", 300.0, 400.0, "Order");
    let pick = shape(&mut diagram, "activity_action", 900.0, 100.0, "Pick");
    let bill = shape(&mut diagram, "activity_action", 310.0, 110.0, "Bill");
    for (id, lane) in [(order, sales), (pick, stock), (bill, sales)] {
        diagram.get_mut(id).unwrap().owner = Some(lane);
    }
    edit::add_line(&mut diagram, order, pick, true);
    edit::add_line(&mut diagram, pick, bill, true);
    let diagram = arranged_stably(&diagram);
    let at = |id| diagram.get(id).unwrap().bounds;
    assert_eq!(at(sales).right(), at(stock).x);
    assert_eq!(
        (at(sales).y, at(sales).h),
        (at(stock).y, at(stock).h),
        "lanes line up"
    );
    for (id, lane) in [(order, sales), (pick, stock), (bill, sales)] {
        assert_eq!(at(lane).union(&at(id)), at(lane));
    }
    assert!(at(order).bottom() < at(pick).y && at(pick).bottom() < at(bill).y);
}

#[test]
fn sequence_lifelines_are_evenly_spaced_and_messages_keep_their_order() {
    let mut diagram = Diagram::new(DiagramKind::Sequence, "q");
    let user = shape(&mut diagram, "uml_lifeline", 100.0, 200.0, "User");
    let app = shape(&mut diagram, "uml_lifeline", 130.0, 230.0, "App");
    let database = shape(&mut diagram, "uml_lifeline", 900.0, 180.0, "Database");
    let message = |diagram: &mut Diagram, from, to, y| {
        let line = edit::add_line(diagram, from, to, true);
        set_message_height(diagram.get_mut(line).unwrap(), y);
        line
    };
    let second = message(&mut diagram, app, database, 205.0);
    let first = message(&mut diagram, user, app, 200.0);
    let third = message(&mut diagram, database, app, 300.0);
    let diagram = arranged_stably(&diagram);
    let at = |id| diagram.get(id).unwrap().bounds;
    assert_eq!(at(user).y, at(app).y);
    assert_eq!(at(app).y, at(database).y);
    assert_eq!(
        at(app).center().x - at(user).center().x,
        at(database).center().x - at(app).center().x
    );
    assert!(overlaps(&diagram).is_empty());
    let heights: Vec<f32> = [first, second, third]
        .iter()
        .map(|id| layout::route(&diagram, diagram.get(*id).unwrap())[0].y)
        .collect();
    assert!(
        heights[1] - heights[0] >= 40.0 && heights[2] - heights[1] >= 40.0,
        "{heights:?}"
    );
    assert!(heights[2] < at(database).bottom());
}

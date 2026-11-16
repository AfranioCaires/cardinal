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
    for a in 0..40 {
        for b in a + 1..40 {
            let apart =
                (pts[a].x - pts[b].x).abs() >= 160.0 || (pts[a].y - pts[b].y).abs() >= 400.0;
            assert!(apart, "{a} and {b} overlap");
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
    let a = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let b = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let element_id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    for t in [a, b, element_id] {
        edit::add_field(&mut diagram, t, true, false);
    }
    edit::connect_tables(&mut diagram, b, a).unwrap();
    edit::connect_tables(&mut diagram, element_id, b).unwrap();
    (diagram, a, b, element_id)
}

#[test]
fn logical_parents_left_of_children() {
    let (mut d, a, b, element_id) = logical_chain();
    let vertical = LayoutOptions { horizontal: false };
    let mut diagram = d.clone();
    layout_logical(&mut diagram, &vertical);
    let y = |id| diagram.get(id).unwrap().bounds.y;
    assert!(y(a) < y(b) && y(b) < y(element_id));
    layout_logical(&mut d, &LayoutOptions::default());
    let x = |id| d.get(id).unwrap().bounds.x;
    assert!(x(a) < x(b) && x(b) < x(element_id));
    assert!(overlaps(&d).is_empty());
    for e in d.elements.iter().filter(|e| e.kind.is_line()) {
        assert_eq!(e.line().unwrap().points.len(), 2);
        let r = layout::route(&d, e);
        let pa = layout::drawn_bounds(d.get(e.line().unwrap().a.element.unwrap()).unwrap());
        assert!(
            (r[0].y - pa.y).abs() < 0.5
                || (r[0].y - pa.bottom()).abs() < 0.5
                || (r[0].x - pa.x).abs() < 0.5
                || (r[0].x - pa.right()).abs() < 0.5
        );
    }
    let before = d.clone();
    layout_logical(&mut d, &LayoutOptions::default());
    assert_eq!(before, d, "deterministic and idempotent");
}

#[test]
fn tidy_removes_overlaps_and_keeps_order() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    let b = edit::create(&mut diagram, ElementKind::Entity, Point::new(130.0, 105.0));
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(103.0, 300.0));
    edit::connect_conceptual(&mut diagram, a, b).unwrap();
    assert!(!overlaps(&diagram).is_empty());
    let (ca, cc) = (
        diagram.get(a).unwrap().bounds,
        diagram.get(element_id).unwrap().bounds,
    );
    tidy(&mut diagram, &[]);
    assert!(overlaps(&diagram).is_empty(), "{:?}", overlaps(&diagram));
    let x = |id| diagram.get(id).unwrap().bounds.x;
    let y = |id| diagram.get(id).unwrap().bounds.y;
    assert!(x(a) < x(b));
    assert!(y(a) < y(element_id));
    assert_eq!(
        diagram.get(a).unwrap().bounds,
        ca,
        "nodes clear of others stay put"
    );
    assert_eq!(
        diagram.get(element_id).unwrap().bounds,
        cc,
        "nodes clear of others stay put"
    );
    assert_eq!(x(b) % 10.0, 0.0, "a pushed node lands on the grid");
}

#[test]
fn tidy_selection_only_moves_selected() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut diagram, ElementKind::Entity, Point::new(100.0, 100.0));
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(110.0, 100.0));
    let ra = diagram.get(a).unwrap().bounds;
    tidy(&mut diagram, &[element_id]);
    assert_eq!(diagram.get(a).unwrap().bounds, ra);
    assert!(!diagram
        .get(a)
        .unwrap()
        .bounds
        .intersects(&diagram.get(element_id).unwrap().bounds));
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
    let (f, i) = (
        diagram.get(frame).unwrap().bounds,
        diagram.get(inner).unwrap().bounds,
    );
    assert_eq!(i, held, "the held shape is not pushed out");
    assert!(i.x >= f.x && i.right() <= f.right() && i.y >= f.y && i.bottom() <= f.bottom());
    let rect = diagram.get(outside).unwrap().bounds;
    assert!(
        !rect.intersects(&f),
        "the shape straddling the frame is moved clear of it"
    );
}

#[test]
fn trees_put_each_level_in_a_column_and_center_parents_on_their_children() {
    let mut diagram = Diagram::new(DiagramKind::OrgChart, "t");
    let def = cardinal_core::shapes::def("org_person").unwrap();
    let at = |d: &mut Diagram, x: f32, y: f32| edit::create_shape(d, def, Point::new(x, y));
    let boss = at(&mut diagram, 500.0, 500.0);
    let a = at(&mut diagram, 0.0, 0.0);
    let b = at(&mut diagram, 0.0, 300.0);
    let element_id = at(&mut diagram, 0.0, 600.0);
    for kid in [a, b, element_id] {
        edit::connect_shapes(&mut diagram, boss, kid).unwrap();
    }
    let lone = at(&mut diagram, 900.0, 900.0);
    let before = |d: &Diagram| {
        d.elements
            .iter()
            .filter(|e| !e.kind.is_line())
            .map(|e| (e.bounds.x, e.bounds.y))
            .fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)))
    };
    let corner = before(&diagram);
    layout_tree(&mut diagram);
    let r = |id| diagram.get(id).unwrap().bounds;
    assert!([a, b, element_id].iter().all(|k| r(*k).x > r(boss).right()));
    assert_eq!(r(a).x, r(element_id).x);
    assert!(
        r(a).y < r(b).y && r(b).y < r(element_id).y,
        "children keep their order"
    );
    assert!((r(boss).center().y - r(b).center().y).abs() <= 10.0);
    assert!(
        r(lone).y > r(element_id).bottom(),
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
    let r = |id| diagram.get(id).unwrap().bounds;
    assert!([a, b, element_id]
        .iter()
        .all(|k| r(*k).y > r(boss).bottom()));
    assert!(r(a).x < r(b).x && r(b).x < r(element_id).x);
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
    let a = add_topic(&mut diagram, root).unwrap();
    let element_id = add_topic(&mut diagram, root).unwrap();
    let a1 = add_topic(&mut diagram, a).unwrap();
    let a2 = add_topic(&mut diagram, a).unwrap();
    let start = diagram.get(root).unwrap().bounds;
    layout_mind(&mut diagram);
    let r = |d: &Diagram, id| d.get(id).unwrap().bounds;
    assert_eq!(r(&diagram, root), start, "the central topic stays put");
    assert!(r(&diagram, a).x > start.right() && r(&diagram, element_id).right() < start.x);
    assert!(
        r(&diagram, a1).x > r(&diagram, a).right() && r(&diagram, a1).bottom() <= r(&diagram, a2).y
    );
    let once = diagram.clone();
    layout_mind(&mut diagram);
    assert_eq!(diagram, once, "laying out again changes nothing");

    diagram
        .extra
        .insert(cardinal_core::extra::MIND_LAYOUT.into(), "right".into());
    layout_mind(&mut diagram);
    assert!(r(&diagram, element_id).x > start.right());
}

#[test]
fn nodes_placed_by_hand_stay_where_they_were_dropped() {
    let mut d = Diagram::new(DiagramKind::OrgChart, "t");
    let def = cardinal_core::shapes::def("org_person").unwrap();
    let boss = edit::create_shape(&mut d, def, Point::new(0.0, 0.0));
    let kid = edit::create_shape(&mut d, def, Point::new(300.0, 0.0));
    edit::connect_shapes(&mut d, boss, kid).unwrap();
    keep_arranged(&mut d);
    assert!(arranges_itself(&d));
    layout::move_elements(&mut d, &[kid], 0.0, 400.0);
    placed_by_hand(&mut d);
    let dropped = d.get(kid).unwrap().bounds;
    keep_arranged(&mut d);
    assert!(!arranges_itself(&d));
    assert_eq!(d.get(kid).unwrap().bounds, dropped);
    // Other diagram kinds never lay themselves out, so nothing is recorded for them.
    let mut free = Diagram::new(DiagramKind::Free, "f");
    placed_by_hand(&mut free);
    assert!(free.extra.is_empty());
}

#[test]
fn every_kind_that_is_laid_out_has_an_engine() {
    use cardinal_core::kinds::Layout;
    for kind in DiagramKind::ALL {
        let laid_out = kind.spec().layout != Layout::ByHand;
        assert_eq!(
            laid_out,
            crate::engine(kind) != crate::Engine::Tidy,
            "{kind:?}"
        );
    }
}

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

fn overlaps(d: &Diagram) -> Vec<(String, String)> {
    let rects: Vec<(&Element, Rect)> = d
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
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = edit::create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let b = edit::create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let c = edit::create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    for t in [a, b, c] {
        edit::add_field(&mut d, t, true, false);
    }
    edit::connect_tables(&mut d, b, a).unwrap();
    edit::connect_tables(&mut d, c, b).unwrap();
    (d, a, b, c)
}

#[test]
fn logical_parents_left_of_children() {
    let (mut d, a, b, c) = logical_chain();
    let vertical = LayoutOptions { horizontal: false };
    let mut v = d.clone();
    layout_logical(&mut v, &vertical);
    let y = |id| v.get(id).unwrap().bounds.y;
    assert!(y(a) < y(b) && y(b) < y(c));
    layout_logical(&mut d, &LayoutOptions::default());
    let x = |id| d.get(id).unwrap().bounds.x;
    assert!(x(a) < x(b) && x(b) < x(c));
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
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut d, ElementKind::Entity, Point::new(100.0, 100.0));
    let b = edit::create(&mut d, ElementKind::Entity, Point::new(130.0, 105.0));
    let c = edit::create(&mut d, ElementKind::Entity, Point::new(103.0, 300.0));
    edit::connect_conceptual(&mut d, a, b).unwrap();
    assert!(!overlaps(&d).is_empty());
    let (ca, cc) = (d.get(a).unwrap().bounds, d.get(c).unwrap().bounds);
    tidy(&mut d, &[]);
    assert!(overlaps(&d).is_empty(), "{:?}", overlaps(&d));
    let x = |id| d.get(id).unwrap().bounds.x;
    let y = |id| d.get(id).unwrap().bounds.y;
    assert!(x(a) < x(b));
    assert!(y(a) < y(c));
    assert_eq!(
        d.get(a).unwrap().bounds,
        ca,
        "nodes clear of others stay put"
    );
    assert_eq!(
        d.get(c).unwrap().bounds,
        cc,
        "nodes clear of others stay put"
    );
    assert_eq!(x(b) % 10.0, 0.0, "a pushed node lands on the grid");
}

#[test]
fn tidy_selection_only_moves_selected() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut d, ElementKind::Entity, Point::new(100.0, 100.0));
    let b = edit::create(&mut d, ElementKind::Entity, Point::new(110.0, 100.0));
    let ra = d.get(a).unwrap().bounds;
    tidy(&mut d, &[b]);
    assert_eq!(d.get(a).unwrap().bounds, ra);
    assert!(!d
        .get(a)
        .unwrap()
        .bounds
        .intersects(&d.get(b).unwrap().bounds));
}

#[test]
fn tidy_keeps_shapes_inside_the_shape_holding_them() {
    let mut d = Diagram::new(DiagramKind::Free, "t");
    let frame = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let inner = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    let outside = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
    d.get_mut(frame).unwrap().bounds = Rect::new(100.0, 100.0, 400.0, 300.0);
    d.get_mut(inner).unwrap().bounds = Rect::new(150.0, 150.0, 120.0, 60.0);
    d.get_mut(outside).unwrap().bounds = Rect::new(480.0, 120.0, 120.0, 60.0);
    let held = d.get(inner).unwrap().bounds;
    tidy(&mut d, &[]);
    let (f, i) = (d.get(frame).unwrap().bounds, d.get(inner).unwrap().bounds);
    assert_eq!(i, held, "the held shape is not pushed out");
    assert!(i.x >= f.x && i.right() <= f.right() && i.y >= f.y && i.bottom() <= f.bottom());
    let o = d.get(outside).unwrap().bounds;
    assert!(
        !o.intersects(&f),
        "the shape straddling the frame is moved clear of it"
    );
}

#[test]
fn trees_put_each_level_in_a_column_and_center_parents_on_their_children() {
    let mut d = Diagram::new(DiagramKind::OrgChart, "t");
    let def = cardinal_core::shapes::def("org_person").unwrap();
    let at = |d: &mut Diagram, x: f32, y: f32| edit::create_shape(d, def, Point::new(x, y));
    let boss = at(&mut d, 500.0, 500.0);
    let a = at(&mut d, 0.0, 0.0);
    let b = at(&mut d, 0.0, 300.0);
    let c = at(&mut d, 0.0, 600.0);
    for kid in [a, b, c] {
        edit::connect_shapes(&mut d, boss, kid).unwrap();
    }
    let lone = at(&mut d, 900.0, 900.0);
    let before = |d: &Diagram| {
        d.elements
            .iter()
            .filter(|e| !e.kind.is_line())
            .map(|e| (e.bounds.x, e.bounds.y))
            .fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)))
    };
    let corner = before(&d);
    layout_tree(&mut d);
    let r = |id| d.get(id).unwrap().bounds;
    assert!([a, b, c].iter().all(|k| r(*k).x > r(boss).right()));
    assert_eq!(r(a).x, r(c).x);
    assert!(
        r(a).y < r(b).y && r(b).y < r(c).y,
        "children keep their order"
    );
    assert!((r(boss).center().y - r(b).center().y).abs() <= 10.0);
    assert!(
        r(lone).y > r(c).bottom(),
        "a second tree goes after the first"
    );
    let moved = before(&d);
    assert!(
        (moved.0 - corner.0).abs() <= 10.0 && (moved.1 - corner.1).abs() <= 10.0,
        "the drawing keeps its corner, up to the grid"
    );

    d.extra
        .insert(cardinal_core::extra::TREE_DIRECTION.into(), "down".into());
    layout_tree(&mut d);
    let r = |id| d.get(id).unwrap().bounds;
    assert!([a, b, c].iter().all(|k| r(*k).y > r(boss).bottom()));
    assert!(r(a).x < r(b).x && r(b).x < r(c).x);
}

#[test]
fn mind_maps_grow_both_ways_around_a_fixed_central_topic() {
    use cardinal_core::mind::add_topic;
    let mut d = Diagram::new(DiagramKind::MindMap, "t");
    let root = cardinal_core::edit::create_shape(
        &mut d,
        cardinal_core::shapes::def("mind_root").unwrap(),
        Point::new(400.0, 300.0),
    );
    let a = add_topic(&mut d, root).unwrap();
    let b = add_topic(&mut d, root).unwrap();
    let a1 = add_topic(&mut d, a).unwrap();
    let a2 = add_topic(&mut d, a).unwrap();
    let start = d.get(root).unwrap().bounds;
    layout_mind(&mut d);
    let r = |d: &Diagram, id| d.get(id).unwrap().bounds;
    assert_eq!(r(&d, root), start, "the central topic stays put");
    assert!(r(&d, a).x > start.right() && r(&d, b).right() < start.x);
    assert!(r(&d, a1).x > r(&d, a).right() && r(&d, a1).bottom() <= r(&d, a2).y);
    let once = d.clone();
    layout_mind(&mut d);
    assert_eq!(d, once, "laying out again changes nothing");

    d.extra
        .insert(cardinal_core::extra::MIND_LAYOUT.into(), "right".into());
    layout_mind(&mut d);
    assert!(r(&d, b).x > start.right());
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

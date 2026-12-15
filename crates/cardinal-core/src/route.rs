//! Obstacle-aware orthogonal routing of foreign-key lines between logical tables, and of elbow lines on free boards.
//!
//! Logical diagrams use it for smart lines (see [`crate::model::Line`]) that have at most two
//! stored points and connect two different tables. The kinds routed [`Routing::AroundShapes`] use it for
//! smart elbow lines between two shapes, and only when their straight path is blocked. A line
//! first tries a straight segment between the table centers. If it crosses another
//! table, `candidates` generates Z-shaped and L-shaped paths through free corridors
//! between shapes and the one with fewest crossings (then shortest, with each bend
//! costing [`BEND`] units) wins. `lanes` then separates routes that share a corridor
//! and gives every table side evenly spaced attachment slots.
//!
//! Routing a whole diagram is expensive, so `routes_for` keeps the last four results in
//! a thread-local cache keyed by a fingerprint of everything that influences routes
//! (ids, drawn bounds and line ends), which makes unchanged frames free.
//! [`with_routes`] pins one result for the duration of a closure so a multi-line
//! operation does not recompute it per line. For every diagram kind it also remembers
//! each line's route while the closure runs, since the diagram can't change meanwhile.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::geom::{Point, Rect};
use crate::kinds::Routing;
use crate::layout::drawn_bounds;
use crate::model::*;

/// Clearance kept between a route and other tables.
pub(super) const MARGIN: f32 = 10.0;
/// Preferred spacing between parallel route segments sharing a corridor.
pub(super) const LANE: f32 = 7.0;
/// Minimum straight run out of a table before a route may turn.
pub(super) const STUB: f32 = 18.0;
/// Corridors considered per axis, nearest to the midpoint first.
pub(super) const NEAR: usize = 24;
/// How far beyond the two endpoint tables an obstacle can still matter.
pub(super) const REACH: f32 = 600.0;
/// Length penalty charged per bend when ranking candidate routes.
pub(super) const BEND: f32 = 40.0;

pub(super) type Routes = Rc<HashMap<ElementId, Vec<Point>>>;

thread_local! {
    static CACHE: RefCell<Vec<(u64, Routes)>> = const { RefCell::new(Vec::new()) };
    /// The diagram a [`with_routes`] call is running on, and its routes once a line has asked for them.
    static PINNED: RefCell<Option<(usize, Option<Routes>)>> = const { RefCell::new(None) };
    /// Set while [`unrouted`] runs.
    static UNROUTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MEMO: RefCell<Option<(usize, HashMap<ElementId, Vec<Point>>)>> = const { RefCell::new(None) };
}

/// The route of `le` remembered by the [`with_routes`] call running on `diagram`, or else `compute`'s, remembered.
///
/// Only elements of `diagram` itself are remembered, so a preview line that borrows an id is never mixed up with it.
pub(crate) fn memo(
    diagram: &Diagram,
    le: &Element,
    compute: impl FnOnce() -> Vec<Point>,
) -> Vec<Point> {
    let here = diagram as *const Diagram as usize;
    let own = diagram.get(le.id).is_some_and(|e| std::ptr::eq(e, le));
    let pinned = own && MEMO.with(|m| m.borrow().as_ref().is_some_and(|(at, _)| *at == here));
    if !pinned {
        return compute();
    }
    if let Some(hit) = MEMO.with(|m| {
        m.borrow()
            .as_ref()
            .and_then(|(_, r)| r.get(&le.id).cloned())
    }) {
        return hit;
    }
    let pts = compute();
    MEMO.with(|m| {
        if let Some((_, routes)) = m.borrow_mut().as_mut() {
            routes.insert(le.id, pts.clone());
        }
    });
    pts
}
fn ends(line: &Line) -> Option<(ElementId, ElementId)> {
    let (source, target) = (line.a.element?, line.line_end.element?);
    (line.smart && line.points.len() <= 2 && source != target).then_some((source, target))
}

/// Whether diagrams of `kind` are routed here at all.
fn routed(kind: DiagramKind) -> bool {
    kind.spec().routing != Routing::None
}

fn compute(diagram: &Diagram) -> HashMap<ElementId, Vec<Point>> {
    let elbows = diagram.kind.spec().routing == Routing::AroundShapes;
    let shapes: Vec<(ElementId, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| e.is_top_box())
        .map(|e| (e.id, drawn_bounds(e)))
        .collect();
    let rect: HashMap<ElementId, Rect> = shapes.iter().copied().collect();
    let tables: HashSet<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .map(|e| e.id)
        .collect();
    let corr = Corridors::new(&shapes.iter().map(|s| s.1).collect::<Vec<_>>());
    let mut routes: Vec<Route> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            let (source, target) = ends(line)?;
            let fits = if elbows {
                line.path == LinePath::Orthogonal
            } else {
                tables.contains(&source) && tables.contains(&target)
            };
            if !fits {
                return None;
            }
            let (ra, rb) = (rect.get(&source)?, rect.get(&target)?);
            let area = ra.union(rb).inflate(REACH);
            let around = |r: &Rect| elbows && (r.contains(ra.center()) || r.contains(rb.center()));
            let others: Vec<Rect> = shapes
                .iter()
                .filter(|(id, r)| {
                    *id != source && *id != target && r.intersects(&area) && !around(r)
                })
                .map(|(_, r)| r.inflate(MARGIN))
                .collect();
            let mut route = if elbows {
                plan_elbow(ra, rb, &others, &corr, &area)?
            } else {
                plan(ra, rb, &others, &corr, &area)
            };
            (route.line, route.a, route.element_id) = (element.id, source, target);
            Some(route)
        })
        .collect();
    spread_lanes(&mut routes);
    slot_ends(&mut routes, &rect);
    routes.into_iter().map(|r| (r.line, r.pts)).collect()
}

/// A hash of everything [`compute`] reads, so remembered routes are dropped when any of it changes.
fn fingerprint(diagram: &Diagram) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u64| hash = (hash.rotate_left(5) ^ v).wrapping_mul(0x5851_f42d_4c95_7f2d);
    mix(diagram.kind as u64);
    for element in &diagram.elements {
        mix(element.id.0 as u64);
        match &element.kind {
            // Labels are placed after routing, never routed around.
            ElementKind::Cardinality(_) => {}
            ElementKind::Line(line) => {
                mix(line.a.element.map_or(u64::MAX, |x| x.0 as u64));
                mix(line.line_end.element.map_or(u64::MAX, |x| x.0 as u64));
                mix(line.points.len() as u64 * 4
                    + line.smart as u64 * 2
                    + (line.path == LinePath::Orthogonal) as u64);
            }
            _ => {
                mix(element.is_top_box() as u64 | (element.table().is_some() as u64) << 1);
                let bounds = drawn_bounds(element);
                mix(((bounds.x.to_bits() as u64) << 32) | bounds.y.to_bits() as u64);
                mix(((bounds.w.to_bits() as u64) << 32) | bounds.h.to_bits() as u64);
            }
        }
    }
    hash
}

/// The route the router chose for the line `le`, or `None` when the router leaves that line alone.
pub fn lookup(diagram: &Diagram, le: &Element) -> Option<Vec<Point>> {
    if !routed(diagram.kind) {
        return None;
    }
    ends(le.line()?)?;
    let here = diagram as *const Diagram as usize;
    if UNROUTED.get() {
        return None;
    }
    let pinned = PINNED.with(|p| p.borrow().as_ref().is_some_and(|(at, _)| *at == here));
    let routes = if pinned {
        let held = PINNED.with(|p| p.borrow().as_ref().and_then(|(_, r)| r.clone()));
        held.unwrap_or_else(|| {
            let routes = routes_for(diagram);
            PINNED.with(|p| {
                if let Some((_, held)) = p.borrow_mut().as_mut() {
                    *held = Some(routes.clone());
                }
            });
            routes
        })
    } else {
        routes_for(diagram)
    };
    routes.get(&le.id).cloned()
}

/// Runs `run` with every line taking its plain route, as if the router left it alone.
///
/// For a gesture that changes the diagram on every frame and only shows lines until it ends: routing the whole
/// diagram again on each frame costs far more than drawing the lines it moves.
pub fn unrouted<R>(run: impl FnOnce() -> R) -> R {
    let before = UNROUTED.replace(true);
    let out = run();
    UNROUTED.set(before);
    out
}

/// Runs `run` with the routes of `diagram` computed at most once, when a [`crate::layout::route`] call inside first
/// needs them, and shared by every later one.
///
/// Call sites that route many lines in a row (hit testing, painting) should wrap
/// the loop. Nesting is allowed and the previous pin is restored afterwards.
pub fn with_routes<R>(diagram: &Diagram, run: impl FnOnce() -> R) -> R {
    let here = diagram as *const Diagram as usize;
    let nested = MEMO.with(|m| m.borrow().as_ref().is_some_and(|(at, _)| *at == here));
    if nested {
        return run();
    }
    let memo_before = MEMO.with(|m| m.replace(Some((here, HashMap::new()))));
    let pin_before = routed(diagram.kind).then(|| PINNED.with(|p| p.replace(Some((here, None)))));
    let out = run();
    if let Some(before) = pin_before {
        PINNED.with(|p| *p.borrow_mut() = before);
    }
    MEMO.with(|m| *m.borrow_mut() = memo_before);
    out
}

fn routes_for(diagram: &Diagram) -> Routes {
    let key = fingerprint(diagram);
    CACHE.with(|cache| {
        let mut ref_mut = cache.borrow_mut();
        if let Some(i) = ref_mut.iter().position(|(k, _)| *k == key) {
            let hit = ref_mut.remove(i);
            ref_mut.push(hit.clone());
            return hit.1;
        }
        let routes: Routes = Rc::new(compute(diagram));
        ref_mut.push((key, routes.clone()));
        if ref_mut.len() > 4 {
            ref_mut.remove(0);
        }
        routes
    })
}

mod candidates;
mod geometry;
mod lanes;

use candidates::*;
use geometry::*;
use lanes::*;

#[cfg(test)]
mod tests;

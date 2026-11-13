//! Obstacle-aware orthogonal routing of foreign-key lines between logical tables, and of elbow lines on free boards.
//!
//! Logical diagrams use it for smart lines (see [`crate::model::Line`]) that have at most two
//! stored points and connect two different tables. The kinds of [`avoids_shapes`] use it for
//! smart elbow lines between two shapes, and only when their straight path is blocked. A line
//! first tries a straight segment between the table centers. If it crosses another
//! table, `candidates` generates Z-shaped and L-shaped paths through free corridors
//! between shapes and the one with fewest crossings (then shortest, with each bend
//! costing [`BEND`] units) wins. `lanes` then separates routes that share a corridor
//! and gives every table side evenly spaced attachment slots.
//!
//! Routing a whole diagram is expensive, so `routes_for` keeps the last four results in
//! a thread-local cache keyed by a fingerprint of everything that influences routes
//! (ids, bounds, line ends and table field names), which makes unchanged frames free.
//! [`with_routes`] pins one result for the duration of a closure so a multi-line
//! operation does not recompute it per line. For every diagram kind it also remembers
//! each line's route while the closure runs, since the diagram can't change meanwhile.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::geom::{Point, Rect};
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
    static PINNED: RefCell<Option<(usize, Routes)>> = const { RefCell::new(None) };
    static MEMO: RefCell<Option<(usize, HashMap<ElementId, Vec<Point>>)>> = const { RefCell::new(None) };
}

/// The route of `le` remembered by the [`with_routes`] call running on `d`, or else `compute`'s, remembered.
///
/// Only elements of `d` itself are remembered, so a preview line that borrows an id is never mixed up with it.
pub(crate) fn memo(d: &Diagram, le: &Element, compute: impl FnOnce() -> Vec<Point>) -> Vec<Point> {
    let here = d as *const Diagram as usize;
    let own = d.get(le.id).is_some_and(|e| std::ptr::eq(e, le));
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
        if let Some((_, r)) = m.borrow_mut().as_mut() {
            r.insert(le.id, pts.clone());
        }
    });
    pts
}
fn shape(e: &Element) -> bool {
    !matches!(
        e.kind,
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group
    ) && e.parent.is_none()
}

fn ends(l: &Line) -> Option<(ElementId, ElementId)> {
    let (a, b) = (l.a.element?, l.b.element?);
    (l.smart && l.points.len() <= 2 && a != b).then_some((a, b))
}

/// The kinds whose elbow lines go around the shapes in their way. Tree-like kinds keep their own elbows.
pub fn avoids_shapes(kind: DiagramKind) -> bool {
    matches!(
        kind,
        DiagramKind::Free
            | DiagramKind::Excalidraw
            | DiagramKind::Flowchart
            | DiagramKind::Activity
            | DiagramKind::SystemDesign
            | DiagramKind::Network
            | DiagramKind::State
            | DiagramKind::Class
            | DiagramKind::Dfd
    )
}

/// Whether diagrams of `kind` are routed here at all.
fn routed(kind: DiagramKind) -> bool {
    kind == DiagramKind::Logical || avoids_shapes(kind)
}

fn compute(d: &Diagram) -> HashMap<ElementId, Vec<Point>> {
    let elbows = d.kind != DiagramKind::Logical;
    let shapes: Vec<(ElementId, Rect)> = d
        .elements
        .iter()
        .filter(|e| shape(e))
        .map(|e| (e.id, drawn_bounds(e)))
        .collect();
    let rect: HashMap<ElementId, Rect> = shapes.iter().copied().collect();
    let tables: HashSet<ElementId> = d
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .map(|e| e.id)
        .collect();
    let corr = Corridors::new(&shapes.iter().map(|s| s.1).collect::<Vec<_>>());
    let mut routes: Vec<Route> = d
        .elements
        .iter()
        .filter_map(|e| {
            let l = e.line()?;
            let (a, b) = ends(l)?;
            let fits = if elbows {
                l.path == LinePath::Orthogonal
            } else {
                tables.contains(&a) && tables.contains(&b)
            };
            if !fits {
                return None;
            }
            let (ra, rb) = (rect.get(&a)?, rect.get(&b)?);
            let area = ra.union(rb).inflate(REACH);
            let around = |r: &Rect| elbows && (r.contains(ra.center()) || r.contains(rb.center()));
            let others: Vec<Rect> = shapes
                .iter()
                .filter(|(id, r)| *id != a && *id != b && r.intersects(&area) && !around(r))
                .map(|(_, r)| r.inflate(MARGIN))
                .collect();
            let mut r = if elbows {
                plan_elbow(ra, rb, &others, &corr, &area)?
            } else {
                plan(ra, rb, &others, &corr, &area)
            };
            (r.line, r.a, r.b) = (e.id, a, b);
            Some(r)
        })
        .collect();
    spread_lanes(&mut routes);
    slot_ends(&mut routes, &rect);
    routes.into_iter().map(|r| (r.line, r.pts)).collect()
}

fn fingerprint(d: &Diagram) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u64| h = (h.rotate_left(5) ^ v).wrapping_mul(0x5851_f42d_4c95_7f2d);
    for e in &d.elements {
        mix(e.id.0 as u64);
        match &e.kind {
            ElementKind::Cardinality(_) => {}
            ElementKind::Line(l) => {
                mix(l.a.element.map_or(u64::MAX, |x| x.0 as u64));
                mix(l.b.element.map_or(u64::MAX, |x| x.0 as u64));
                mix(l.points.len() as u64 * 4
                    + l.smart as u64 * 2
                    + (l.path == LinePath::Orthogonal) as u64);
            }
            kind => {
                let b = e.bounds;
                mix(((b.x.to_bits() as u64) << 32) | b.y.to_bits() as u64);
                mix(((b.w.to_bits() as u64) << 32) | b.h.to_bits() as u64);
                mix(e.parent.map_or(u64::MAX, |x| x.0 as u64));
                if let ElementKind::Table(t) = kind {
                    mix(e.text.len() as u64);
                    for f in &t.fields {
                        mix((f.name.len() + f.data_type.len() * 131 + f.separator as usize) as u64);
                    }
                }
            }
        }
    }
    h
}

/// The route the router chose for the line `le`, or `None` when the router leaves that line alone.
pub fn lookup(d: &Diagram, le: &Element) -> Option<Vec<Point>> {
    if !routed(d.kind) {
        return None;
    }
    ends(le.line()?)?;
    let here = d as *const Diagram as usize;
    let pinned = PINNED.with(|p| {
        p.borrow()
            .as_ref()
            .filter(|(at, _)| *at == here)
            .map(|(_, r)| r.clone())
    });
    pinned.unwrap_or_else(|| routes_for(d)).get(&le.id).cloned()
}

/// Runs `f` with the routes of `d` computed once and shared by every [`crate::layout::route`] call inside.
///
/// Call sites that route many lines in a row (hit testing, painting) should wrap
/// the loop. Nesting is allowed and the previous pin is restored afterwards.
pub fn with_routes<R>(d: &Diagram, f: impl FnOnce() -> R) -> R {
    let here = d as *const Diagram as usize;
    let nested = MEMO.with(|m| m.borrow().as_ref().is_some_and(|(at, _)| *at == here));
    if nested {
        return f();
    }
    let memo_before = MEMO.with(|m| m.replace(Some((here, HashMap::new()))));
    let pin_before =
        routed(d.kind).then(|| PINNED.with(|p| p.replace(Some((here, routes_for(d))))));
    let out = f();
    if let Some(before) = pin_before {
        PINNED.with(|p| *p.borrow_mut() = before);
    }
    MEMO.with(|m| *m.borrow_mut() = memo_before);
    out
}

fn routes_for(d: &Diagram) -> Routes {
    let key = fingerprint(d);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(i) = c.iter().position(|(k, _)| *k == key) {
            let hit = c.remove(i);
            c.push(hit.clone());
            return hit.1;
        }
        let r: Routes = Rc::new(compute(d));
        c.push((key, r.clone()));
        if c.len() > 4 {
            c.remove(0);
        }
        r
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

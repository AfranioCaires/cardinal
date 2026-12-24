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
//! (ids, drawn bounds and line ends), which makes unchanged frames free. Under [`deferred`] a
//! diagram that is not in the cache is not routed on the spot: its routing is handed out by
//! [`next_job`] to run on another thread, and the lines are drawn as they were meanwhile.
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
    static CACHE: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
    /// Set while [`deferred`] runs.
    static DEFERRED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The routing asked for by [`deferred`] lookups and not started yet: only the latest one is kept.
    static ASKED: RefCell<Option<RouteJob>> = const { RefCell::new(None) };
    /// The fingerprint of the routing [`next_job`] handed out, until it is [`settle`]d.
    static RUNNING: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// The routes shown in place of the ones being computed, and the fingerprint they stand in for.
    static PROVISIONAL: RefCell<Option<(u64, Routes)>> = const { RefCell::new(None) };
    /// How many routings [`settle`] accepted.
    static SETTLED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The diagram a [`with_routes`] call is running on, and its routes once a line has asked for them.
    static PINNED: RefCell<Option<(usize, Option<Routes>)>> = const { RefCell::new(None) };
    /// Set while [`unrouted`] runs.
    static UNROUTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MEMO: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// The lines joining each pair of elements, lower id first, in paint order.
pub(crate) type Twins = HashMap<(ElementId, ElementId), Vec<ElementId>>;

/// What a [`with_routes`] call has already computed about its diagram.
struct Memo {
    diagram: usize,
    routes: HashMap<ElementId, Vec<Point>>,
    twins: Option<Rc<Twins>>,
}

/// The [`Twins`] of `diagram`, built by `build` once per [`with_routes`] call running on it, or `None` outside one.
pub(crate) fn twins(diagram: &Diagram, build: impl FnOnce() -> Twins) -> Option<Rc<Twins>> {
    let here = diagram as *const Diagram as usize;
    MEMO.with(|m| {
        let mut held = m.borrow_mut();
        let memo = held.as_mut().filter(|memo| memo.diagram == here)?;
        Some(memo.twins.get_or_insert_with(|| Rc::new(build())).clone())
    })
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
    let pinned = own && MEMO.with(|m| m.borrow().as_ref().is_some_and(|m| m.diagram == here));
    if !pinned {
        return compute();
    }
    if let Some(hit) = MEMO.with(|m| {
        m.borrow()
            .as_ref()
            .and_then(|m| m.routes.get(&le.id).cloned())
    }) {
        return hit;
    }
    let pts = compute();
    MEMO.with(|m| {
        if let Some(memo) = m.borrow_mut().as_mut() {
            memo.routes.insert(le.id, pts.clone());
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

/// What routing reads of a diagram: the shapes lines go around, and the routed lines with their two ends.
#[derive(Clone, Debug)]
struct Input {
    elbows: bool,
    shapes: Vec<(ElementId, Rect)>,
    /// Each routed line with the shapes it leaves and reaches.
    lines: Vec<(ElementId, ElementId, ElementId)>,
}

fn gather(diagram: &Diagram) -> Input {
    let elbows = diagram.kind.spec().routing == Routing::AroundShapes;
    let shapes: Vec<(ElementId, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| e.is_top_box())
        .map(|e| (e.id, drawn_bounds(e)))
        .collect();
    let tables: HashSet<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .map(|e| e.id)
        .collect();
    let lines = diagram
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
            fits.then_some((element.id, source, target))
        })
        .collect();
    Input {
        elbows,
        shapes,
        lines,
    }
}

impl Input {
    fn run(&self) -> HashMap<ElementId, Vec<Point>> {
        let elbows = self.elbows;
        let shapes = &self.shapes;
        let rect: HashMap<ElementId, Rect> = shapes.iter().copied().collect();
        let corr = Corridors::new(&shapes.iter().map(|s| s.1).collect::<Vec<_>>());
        let mut routes: Vec<Route> = self
            .lines
            .iter()
            .filter_map(|&(id, source, target)| {
                let (ra, rb) = (rect.get(&source)?, rect.get(&target)?);
                let area = ra.union(rb).inflate(REACH);
                let around =
                    |r: &Rect| elbows && (r.contains(ra.center()) || r.contains(rb.center()));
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
                (route.line, route.a, route.element_id) = (id, source, target);
                Some(route)
            })
            .collect();
        spread_lanes(&mut routes);
        slot_ends(&mut routes, &rect);
        routes.into_iter().map(|r| (r.line, r.pts)).collect()
    }

    /// Routes from `known`, which were computed when the shapes stood at `was`, for the lines whose two ends did not
    /// move or moved together. The others are left out, so they take their plain route until the routing arrives.
    fn provisional(&self, known: &Known) -> HashMap<ElementId, Vec<Point>> {
        let now: HashMap<ElementId, Rect> = self.shapes.iter().copied().collect();
        let shift = |id: ElementId| {
            let (before, after) = (known.was.get(&id)?, now.get(&id)?);
            (before.w == after.w && before.h == after.h)
                .then(|| Point::new(after.x - before.x, after.y - before.y))
        };
        self.lines
            .iter()
            .filter_map(|&(id, source, target)| {
                let pts = known.routes.get(&id)?;
                let (a, b) = (shift(source)?, shift(target)?);
                let together = (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
                together.then(|| (id, pts.iter().map(|p| p.offset(a.x, a.y)).collect()))
            })
            .collect()
    }
}

/// The routing of a diagram, gathered on the thread that owns it so that it can run on another one.
#[derive(Debug)]
pub struct RouteJob {
    key: u64,
    input: Input,
}

impl RouteJob {
    /// Routes the diagram as it was when the job was gathered.
    pub fn run(self) -> Routed {
        Routed {
            key: self.key,
            routes: self.input.run(),
            was: self.input.shapes.into_iter().collect(),
        }
    }
}

/// The result of a [`RouteJob`], for [`settle`] on the thread that asked for it.
#[derive(Debug)]
pub struct Routed {
    key: u64,
    routes: HashMap<ElementId, Vec<Point>>,
    was: HashMap<ElementId, Rect>,
}

/// Routes remembered for one fingerprint, with the bounds of the shapes they were computed for.
struct Known {
    key: u64,
    routes: Routes,
    was: Rc<HashMap<ElementId, Rect>>,
}

/// A hash of everything [`gather`] reads, so remembered routes are dropped when any of it changes.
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
    let nested = MEMO.with(|m| m.borrow().as_ref().is_some_and(|m| m.diagram == here));
    if nested {
        return run();
    }
    let memo_before = MEMO.with(|m| {
        m.replace(Some(Memo {
            diagram: here,
            routes: HashMap::new(),
            twins: None,
        }))
    });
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
    if let Some(hit) = cached(key) {
        return hit;
    }
    if DEFERRED.get() {
        return stand_in(diagram, key);
    }
    let input = gather(diagram);
    let routes: Routes = Rc::new(input.run());
    remember(Known {
        key,
        routes: routes.clone(),
        was: Rc::new(input.shapes.into_iter().collect()),
    });
    routes
}

fn cached(key: u64) -> Option<Routes> {
    CACHE.with(|cache| {
        let mut ref_mut = cache.borrow_mut();
        let i = ref_mut.iter().position(|known| known.key == key)?;
        let hit = ref_mut.remove(i);
        let routes = hit.routes.clone();
        ref_mut.push(hit);
        Some(routes)
    })
}

fn remember(known: Known) {
    CACHE.with(|cache| {
        let mut ref_mut = cache.borrow_mut();
        ref_mut.retain(|k| k.key != known.key);
        ref_mut.push(known);
        if ref_mut.len() > 4 {
            ref_mut.remove(0);
        }
    })
}

/// The routes shown for the diagram with fingerprint `key` until its routing arrives, which is asked for here unless
/// it already was.
fn stand_in(diagram: &Diagram, key: u64) -> Routes {
    let asked = ASKED.with(|a| a.borrow().as_ref().map(|job| job.key));
    let pending = RUNNING.get() == Some(key) || asked == Some(key);
    let held = PROVISIONAL.with(|p| {
        p.borrow()
            .as_ref()
            .filter(|(at, _)| *at == key)
            .map(|(_, routes)| routes.clone())
    });
    if let Some(held) = held.filter(|_| pending) {
        return held;
    }
    let input = gather(diagram);
    let routes: Routes = Rc::new(
        CACHE
            .with(|cache| cache.borrow().last().map(|known| input.provisional(known)))
            .unwrap_or_default(),
    );
    PROVISIONAL.with(|p| *p.borrow_mut() = Some((key, routes.clone())));
    if !pending {
        ASKED.with(|a| *a.borrow_mut() = Some(RouteJob { key, input }));
    }
    routes
}

/// Runs `run` with the routing of a diagram that is not known yet asked for instead of computed: lines take the
/// routes they had, moved along with their two ends, or else their plain route, until [`settle`] brings the routing.
///
/// The caller must hand the routing to another thread with [`next_job`], and must key what it keeps of what `run`
/// drew on [`settled`] as well, to draw it again once the routing arrives.
pub fn deferred<R>(run: impl FnOnce() -> R) -> R {
    let before = DEFERRED.replace(true);
    let out = run();
    DEFERRED.set(before);
    out
}

/// The routing [`deferred`] asked for last, unless one is running: at most one runs at a time, and the ones asked for
/// meanwhile give way to the latest.
pub fn next_job() -> Option<RouteJob> {
    if RUNNING.get().is_some() {
        return None;
    }
    let job = ASKED.with(|a| a.borrow_mut().take())?;
    RUNNING.set(Some(job.key));
    Some(job)
}

/// Takes the routing that [`next_job`] handed out back, keeping it only when `diagram` (the one it was asked for,
/// `None` when that is gone) has not changed since. Returns whether it was kept.
pub fn settle(routed: Routed, diagram: Option<&Diagram>) -> bool {
    if RUNNING.get() == Some(routed.key) {
        RUNNING.set(None);
    }
    if diagram.is_none_or(|diagram| fingerprint(diagram) != routed.key) {
        return false;
    }
    remember(Known {
        key: routed.key,
        routes: Rc::new(routed.routes),
        was: Rc::new(routed.was),
    });
    SETTLED.set(SETTLED.get() + 1);
    true
}

/// How many routings [`settle`] kept: what was drawn under [`deferred`] before it changes is out of date.
pub fn settled() -> u64 {
    SETTLED.get()
}

/// Whether no routing is asked for or running.
pub fn idle() -> bool {
    RUNNING.get().is_none() && ASKED.with(|a| a.borrow().is_none())
}

mod candidates;
mod geometry;
mod lanes;

use candidates::*;
use geometry::*;
use lanes::*;

#[cfg(test)]
mod tests;

//! The layered layout of nodes nested in containers, along a flow in any of four directions: what text imports
//! place new elements with, and what [`crate::arrange`] runs on graph-like kinds such as flowcharts, state machines
//! and class diagrams. Activity diagrams with swimlanes keep their lanes side by side.

use std::collections::{BTreeMap, HashMap, HashSet};

use cardinal_core::extra::{flow_direction, FlowDirection};
use cardinal_core::shapes::Glyph;
use cardinal_core::{layout, Diagram, DiagramKind, ElementId, ElementKind, Marker, Point, Rect};

use crate::sugiyama::{self, Params};

/// Margin between a container's border and what it holds.
const PAD: f32 = 20.0;
/// Extra room above a container's members for its title.
const TITLE: f32 = 24.0;
/// Gap between layers when no connection label needs more.
const LAYER_GAP: f32 = 60.0;
/// Font size of a connection's label, for the room it takes.
const LABEL_SIZE: f32 = 12.0;
/// Room kept between a connection's labels, and between them and the shapes.
const LABEL_MARGIN: f32 = 12.0;
/// Narrowest a swimlane is made.
const MIN_LANE: f32 = 200.0;
/// Height of a swimlane's header strip, as the editor draws it.
const LANE_STRIP: f32 = 26.0;

/// The layered layout's parameters for a flow running in `direction`, with `layer_gap` between layers. The layout
/// runs top to bottom and `Placer::block` turns it sideways itself, so only the reversal is passed on.
fn params(direction: FlowDirection, layer_gap: f32) -> Params {
    Params {
        h_gap: 40.0,
        v_gap: layer_gap,
        comp_gap: 60.0,
        align_top: false,
        horizontal: false,
        reversed: direction.is_reversed(),
    }
}

/// The gap between layers that fits, along the flow, the labels of each line that touches `fresh` elements: its own
/// in the middle and those at its ends.
fn layer_gap(diagram: &Diagram, fresh: &HashSet<ElementId>, direction: FlowDirection) -> f32 {
    let along = |text: &str| {
        let text = text.trim();
        if text.is_empty() {
            return 0.0;
        }
        // Characters are estimated at 0.6 of the font size and lines at 1.33, as `edit::text_size` does.
        let lines = text.lines().count() as f32;
        let widest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
        LABEL_MARGIN
            + if direction.is_vertical() {
                lines * LABEL_SIZE * 1.33
            } else {
                widest * LABEL_SIZE * 0.6
            }
    };
    diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            let touches = [line.a.element, line.line_end.element]
                .iter()
                .any(|end| end.is_some_and(|id| fresh.contains(&id)));
            touches.then(|| along(&e.text) + along(&line.a.label) + along(&line.line_end.label))
        })
        .map(|labels| labels + LABEL_MARGIN)
        .fold(LAYER_GAP, f32::max)
}

/// Positions the `fresh` elements with the layered layout, each edge running in `direction`.
///
/// Fresh members of one container are laid out together and the container is sized around them;
/// a new container is then laid out as one block among its siblings, an edge into or out of it
/// counting as the container's own, so groups never overlap and their members stay inside. Blocks
/// at the top level go at `origin`; blocks inside an existing container go below its content and
/// the container grows to hold them. Lines of fresh elements are reset to straight segments for the router.
pub fn place(
    diagram: &mut Diagram,
    fresh: &HashSet<ElementId>,
    pairs: &[(ElementId, ElementId)],
    direction: FlowDirection,
    origin: Point,
) {
    if fresh.is_empty() {
        return;
    }
    let mut kids: HashMap<Option<ElementId>, Vec<ElementId>> = HashMap::new();
    for element in diagram.elements.iter().filter(|e| fresh.contains(&e.id)) {
        kids.entry(element.owner).or_default().push(element.id);
    }
    let placer = Placer {
        kids: &kids,
        pairs,
        direction,
        layer_gap: layer_gap(diagram, fresh, direction),
    };
    let mut roots: Vec<Option<ElementId>> = kids
        .keys()
        .filter(|o| o.is_none_or(|o| !fresh.contains(&o)))
        .copied()
        .collect();
    roots.sort();
    for root in roots {
        let items = &kids[&root];
        let size = placer.block(diagram, items);
        let at = match root.and_then(|r| diagram.get(r)) {
            Some(container) => Point::new(container.bounds.x + PAD, container.bounds.bottom()),
            None => origin,
        };
        placer.shift_all(diagram, items, at.x, at.y);
        if let Some(element) = root.and_then(|r| diagram.get_mut(r)) {
            let inner = Rect::new(at.x, at.y, size.0, size.1).inflate(PAD);
            element.bounds = element.bounds.union(&inner);
        }
    }
    straighten(diagram, |from, to| {
        fresh.contains(&from) || fresh.contains(&to)
    });
}

/// Resets the lines between elements whose ends pass `moved` to one straight segment, for the router.
pub fn straighten(diagram: &mut Diagram, moved: impl Fn(ElementId, ElementId) -> bool) {
    let ends: Vec<(ElementId, Point, Point)> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let line = element.line()?;
            let (from, to) = (line.a.element?, line.line_end.element?);
            if !moved(from, to) {
                return None;
            }
            Some((
                element.id,
                layout::anchor(diagram.get(from)?),
                layout::anchor(diagram.get(to)?),
            ))
        })
        .collect();
    for (id, from, to) in ends {
        if let Some(line) = diagram.get_mut(id).and_then(|e| e.line_mut()) {
            line.points = vec![from, to];
        }
    }
}

/// The ownership tree of the fresh elements and the edges between them.
struct Placer<'a> {
    kids: &'a HashMap<Option<ElementId>, Vec<ElementId>>,
    pairs: &'a [(ElementId, ElementId)],
    direction: FlowDirection,
    layer_gap: f32,
}

impl Placer<'_> {
    /// Lays out `items` from the origin, sizing fresh containers around their own fresh members first.
    ///
    /// Returns the width and height of the block.
    fn block(&self, diagram: &mut Diagram, items: &[ElementId]) -> (f32, f32) {
        for &container in items {
            let Some(inner) = self.kids.get(&Some(container)) else {
                continue;
            };
            let (w, h) = self.block(diagram, inner);
            self.shift_all(diagram, inner, PAD, PAD + TITLE);
            if let Some(element) = diagram.get_mut(container) {
                element.bounds = Rect::new(0.0, 0.0, w + 2.0 * PAD, h + 2.0 * PAD + TITLE);
            }
        }
        let set: HashSet<ElementId> = items.iter().copied().collect();
        let index: HashMap<ElementId, usize> =
            items.iter().enumerate().map(|(i, e)| (*e, i)).collect();
        let edges: Vec<(usize, usize)> = self
            .pairs
            .iter()
            .filter_map(|(a, b)| Some((rep(diagram, *a, &set)?, rep(diagram, *b, &set)?)))
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (index[&a], index[&b]))
            .collect();
        let flip = |(w, h): (f32, f32)| [(h, w), (w, h)][self.direction.is_vertical() as usize];
        let extents: Vec<Rect> = items
            .iter()
            .map(|id| diagram.get(*id).map_or(Rect::default(), extent))
            .collect();
        let sizes: Vec<(f32, f32)> = extents.iter().map(|r| flip((r.w, r.h))).collect();
        let at = sugiyama::layout(&sizes, &edges, &params(self.direction, self.layer_gap));
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for ((id, rect), at) in items.iter().zip(&extents).zip(&at) {
            let (x, y) = flip((at.x.round(), at.y.round()));
            self.shift_all(diagram, &[*id], x - rect.x, y - rect.y);
            w = w.max(x + rect.w);
            h = h.max(y + rect.h);
        }
        (w, h)
    }

    /// Moves `ids` and all their fresh descendants by `(dx, dy)`.
    fn shift_all(&self, diagram: &mut Diagram, ids: &[ElementId], dx: f32, dy: f32) {
        for &id in ids {
            if let Some(element) = diagram.get_mut(id) {
                element.bounds = element.bounds.translate(dx, dy);
            }
            if let Some(inner) = self.kids.get(&Some(id)) {
                self.shift_all(diagram, inner, dx, dy);
            }
        }
    }
}

/// What `element` covers as drawn: its box, and the caption a device or a service writes under it.
fn extent(element: &cardinal_core::Element) -> Rect {
    let caption = match &element.kind {
        ElementKind::Shape { shape } => {
            cardinal_core::shapes::def(shape).and_then(|def| def.glyph.caption(element.bounds))
        }
        _ => None,
    };
    caption.map_or(element.bounds, |c| element.bounds.union(&c))
}

/// The element of `set` that is `id` or holds it, if any.
fn rep(diagram: &Diagram, id: ElementId, set: &HashSet<ElementId>) -> Option<ElementId> {
    diagram.owner_path(id).into_iter().find(|p| set.contains(p))
}

/// Lays every node of `diagram` out along its flow direction, from the top-left corner its drawing had, nesting each
/// container's members inside it. A node drawn wholly inside another is its member even when it has no owner.
/// Anchored legends go back beside the result.
pub(crate) fn layout_layered(diagram: &mut Diagram) {
    let nodes: HashSet<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| crate::is_node(e) && !matches!(e.kind, ElementKind::Legend { .. }))
        .map(|e| e.id)
        .collect();
    let Some(start) = diagram
        .elements
        .iter()
        .filter(|e| nodes.contains(&e.id))
        .map(|e| e.bounds)
        .reduce(|a, b| a.union(&b))
    else {
        return;
    };
    let origin = Point::new(start.x, start.y);
    let held = hold_by_geometry(diagram, &nodes);
    let pairs = pairs(diagram);
    // A drawing's own run says nothing about hierarchies and use cases, which have a conventional way to go.
    let direction = flow_direction(&diagram.extra).unwrap_or_else(|| match diagram.kind {
        DiagramKind::Class | DiagramKind::Wbs => FlowDirection::Down,
        DiagramKind::UseCase => FlowDirection::Right,
        _ => drawn_direction(diagram, &pairs),
    });
    let lanes = lanes(diagram, &nodes);
    if lanes.is_empty() {
        place(diagram, &nodes, &pairs, direction, origin);
    } else {
        place_in_lanes(diagram, &nodes, &lanes, &pairs, origin);
    }
    for id in held {
        if let Some(element) = diagram.get_mut(id) {
            element.owner = None;
        }
    }
    let legends: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Legend { .. }))
        .map(|e| e.id)
        .collect();
    for legend in legends {
        cardinal_core::edit::arrange_legend(diagram, legend);
    }
}

/// Gives each ownerless node drawn wholly inside another that node as owner, and returns the nodes it did that to.
fn hold_by_geometry(diagram: &mut Diagram, nodes: &HashSet<ElementId>) -> Vec<ElementId> {
    let boxes: Vec<(ElementId, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| nodes.contains(&e.id))
        .map(|e| (e.id, e.bounds))
        .collect();
    let mut held = Vec::new();
    for (&(id, _), host) in boxes.iter().zip(crate::tidy::hosts(&boxes)) {
        let Some(host) = host.filter(|h| !diagram.owner_path(*h).contains(&id)) else {
            continue;
        };
        if let Some(element) = diagram.get_mut(id).filter(|e| e.owner.is_none()) {
            element.owner = Some(host);
            held.push(id);
        }
    }
    held
}

/// The connections of `diagram` as `(above, below)` pairs: from source to target, except that in class diagrams the
/// general and the whole go above the specific and the part.
fn pairs(diagram: &Diagram) -> Vec<(ElementId, ElementId)> {
    let mut hierarchy = Vec::new();
    let mut others = Vec::new();
    for line in diagram.elements.iter().filter_map(|e| e.line()) {
        let (Some(from), Some(to)) = (line.a.element, line.line_end.element) else {
            continue;
        };
        if diagram.kind != DiagramKind::Class {
            others.push((from, to));
        } else if line.line_end.marker != Marker::None {
            hierarchy.push((to, from));
        } else if line.a.marker != Marker::None {
            hierarchy.push((from, to));
        } else {
            others.push((from, to));
        }
    }
    // An association against the hierarchy would close a cycle that the layering might break at an inheritance.
    let mut below: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
    for &(above, under) in &hierarchy {
        below.entry(above).or_default().push(under);
    }
    let reaches = |from: ElementId, to: ElementId| {
        let mut seen = HashSet::new();
        let mut next = vec![from];
        while let Some(id) = next.pop() {
            if id == to {
                return true;
            }
            if seen.insert(id) {
                next.extend(below.get(&id).into_iter().flatten());
            }
        }
        false
    };
    let others: Vec<(ElementId, ElementId)> = others
        .into_iter()
        .map(|(from, to)| {
            if !hierarchy.is_empty() && reaches(to, from) {
                (to, from)
            } else {
                (from, to)
            }
        })
        .collect();
    hierarchy.into_iter().chain(others).collect()
}

/// The swimlanes of an activity diagram, left to right.
fn lanes(diagram: &Diagram, nodes: &HashSet<ElementId>) -> Vec<ElementId> {
    if diagram.kind != DiagramKind::Activity {
        return Vec::new();
    }
    let mut lanes: Vec<(f32, ElementId)> = diagram
        .elements
        .iter()
        .filter(|e| nodes.contains(&e.id) && e.glyph() == Some(Glyph::Lane))
        .map(|e| (e.bounds.x, e.id))
        .collect();
    lanes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    lanes.into_iter().map(|l| l.1).collect()
}

/// Lays an activity diagram out top to bottom across its swimlanes: one row per layer of the whole flow, each node
/// in the column of its lane. Nodes outside every lane get a column after the last one.
fn place_in_lanes(
    diagram: &mut Diagram,
    nodes: &HashSet<ElementId>,
    lanes: &[ElementId],
    pairs: &[(ElementId, ElementId)],
    origin: Point,
) {
    let mut units = Vec::new();
    let mut columns = Vec::new();
    for element in diagram.elements.iter().filter(|e| nodes.contains(&e.id)) {
        let column = match element.owner {
            None if lanes.contains(&element.id) => continue,
            None => lanes.len(),
            Some(owner) => match lanes.iter().position(|l| *l == owner) {
                Some(column) => column,
                None => continue,
            },
        };
        units.push((element.id, element.bounds));
        columns.push(column);
    }
    let set: HashSet<ElementId> = units.iter().map(|u| u.0).collect();
    let index: HashMap<ElementId, usize> =
        units.iter().enumerate().map(|(i, u)| (u.0, i)).collect();
    let edges: Vec<(usize, usize)> = pairs
        .iter()
        .filter_map(|(a, b)| {
            let from = index.get(&rep(diagram, *a, &set)?)?;
            let to = index.get(&rep(diagram, *b, &set)?)?;
            Some((*from, *to))
        })
        .filter(|(a, b)| a != b)
        .collect();
    let ranks = sugiyama::ranks(units.len(), &edges);
    let mut cells: BTreeMap<(usize, usize), Vec<(ElementId, Rect)>> = BTreeMap::new();
    let mut heights: BTreeMap<usize, f32> = BTreeMap::new();
    for ((unit, column), rank) in units.iter().zip(&columns).zip(&ranks) {
        cells.entry((*column, *rank)).or_default().push(*unit);
        let height = heights.entry(*rank).or_default();
        *height = height.max(unit.1.h);
    }
    for cell in cells.values_mut() {
        cell.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.0.cmp(&b.0)));
    }
    let gap = layer_gap(diagram, nodes, FlowDirection::Down);
    let top = origin.y + LANE_STRIP + PAD;
    let mut rows: BTreeMap<usize, f32> = BTreeMap::new();
    let mut y = top;
    for (rank, height) in &heights {
        rows.insert(*rank, y);
        y += height + gap;
    }
    let bottom = if heights.is_empty() { top } else { y - gap } + PAD;

    let row_width =
        |cell: &[(ElementId, Rect)]| cell.iter().map(|u| u.1.w + PAD).sum::<f32>() - PAD;
    let mut x = origin.x;
    for column in 0..=lanes.len() {
        let inside = || cells.range((column, 0)..=(column, usize::MAX));
        let widest = inside().map(|(_, c)| row_width(c)).fold(0.0, f32::max);
        let width = (widest + 2.0 * PAD).max(MIN_LANE);
        let moves: Vec<(ElementId, f32, f32)> = inside()
            .flat_map(|((_, rank), cell)| {
                let mut at = x + (width - row_width(cell)) / 2.0;
                let y = rows.get(rank).copied().unwrap_or(top);
                cell.iter()
                    .map(|(id, rect)| {
                        let moved = (*id, (at - rect.x).round(), y - rect.y);
                        at += rect.w + PAD;
                        moved
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        for (id, dx, dy) in moves {
            let mut group: Vec<ElementId> = nodes
                .iter()
                .filter(|n| diagram.owner_path(**n).contains(&id))
                .copied()
                .collect();
            group.sort();
            for member in group {
                if let Some(element) = diagram.get_mut(member) {
                    element.bounds = element.bounds.translate(dx, dy);
                }
            }
        }
        if let Some(element) = lanes.get(column).and_then(|l| diagram.get_mut(*l)) {
            element.bounds = Rect::new(x, origin.y, width, bottom - origin.y);
        }
        x += width;
    }
    straighten(diagram, |from, to| {
        nodes.contains(&from) || nodes.contains(&to)
    });
}

/// The way the connections `pairs` of `diagram` mostly run as drawn, from source to target: down when there are none.
fn drawn_direction(diagram: &Diagram, pairs: &[(ElementId, ElementId)]) -> FlowDirection {
    let (dx, dy) = pairs
        .iter()
        .filter_map(|(from, to)| {
            let (from, to) = (
                diagram.get(*from)?.bounds.center(),
                diagram.get(*to)?.bounds.center(),
            );
            Some((to.x - from.x, to.y - from.y))
        })
        .fold((0.0f32, 0.0f32), |(x, y), (dx, dy)| (x + dx, y + dy));
    match (dx.abs() > dy.abs(), dx > 0.0, dy < 0.0) {
        (true, true, _) => FlowDirection::Right,
        (true, false, _) => FlowDirection::Left,
        (false, _, true) => FlowDirection::Up,
        (false, _, false) => FlowDirection::Down,
    }
}

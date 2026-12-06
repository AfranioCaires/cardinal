use std::collections::{HashMap, HashSet};

use cardinal_core::extra::FlowDirection;
use cardinal_core::{layout, Diagram, ElementId, Point, Rect};
use cardinal_layout::sugiyama::{self, Params};

/// Margin between a container's border and what it holds.
const PAD: f32 = 20.0;
/// Extra room above a container's members for its title.
const TITLE: f32 = 24.0;
/// Gap between the existing drawing and the block of new elements.
const GAP: f32 = 80.0;

/// The layered layout's parameters for a flow running in `direction`. The layout runs top to bottom and
/// [`Placer::block`] turns it sideways itself, so only the reversal is passed on.
fn params(direction: FlowDirection) -> Params {
    Params {
        h_gap: 40.0,
        v_gap: 60.0,
        comp_gap: 60.0,
        align_top: false,
        horizontal: false,
        reversed: direction.is_reversed(),
    }
}

/// The direction a Mermaid direction word names: `TB` (or `TD`), `BT`, `LR` or `RL`.
pub(crate) fn mermaid_direction(word: &str) -> Option<FlowDirection> {
    match word.trim() {
        "TB" | "TD" => Some(FlowDirection::Down),
        "BT" => Some(FlowDirection::Up),
        "LR" => Some(FlowDirection::Right),
        "RL" => Some(FlowDirection::Left),
        _ => None,
    }
}

/// Top-left corner for the new elements: below everything already in `diagram`.
pub(crate) fn origin(diagram: &Diagram) -> Point {
    diagram.extent().map_or(Point::new(40.0, 40.0), |r| {
        Point::new(r.x, r.bottom() + GAP)
    })
}

/// Positions the `fresh` elements with the layered layout, each edge running in `direction`.
///
/// Fresh members of one container are laid out together and the container is sized around them;
/// a new container is then laid out as one block among its siblings, an edge into or out of it
/// counting as the container's own, so groups never overlap and their members stay inside. Blocks
/// at the top level go at `origin`; blocks inside an existing container go below its content and
/// the container grows to hold them. Lines of fresh elements are reset to straight segments for the router.
pub(crate) fn arrange(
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
pub(crate) fn straighten(diagram: &mut Diagram, moved: impl Fn(ElementId, ElementId) -> bool) {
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
        let sizes: Vec<(f32, f32)> = items
            .iter()
            .map(|id| {
                diagram
                    .get(*id)
                    .map_or((0.0, 0.0), |e| flip((e.bounds.w, e.bounds.h)))
            })
            .collect();
        let at = sugiyama::layout(&sizes, &edges, &params(self.direction));
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for (i, id) in items.iter().enumerate() {
            let (x, y) = flip((at[i].x, at[i].y));
            let Some(rect) = diagram.get(*id).map(|e| e.bounds) else {
                continue;
            };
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

/// The element of `set` that is `id` or holds it, if any.
fn rep(diagram: &Diagram, id: ElementId, set: &HashSet<ElementId>) -> Option<ElementId> {
    diagram.owner_path(id).into_iter().find(|p| set.contains(p))
}

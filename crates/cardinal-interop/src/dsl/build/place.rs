//! Initial placement for elements created from text.

use super::*;

/// True when `r`, grown by `margin`, overlaps none of `occupied`.
fn free(occupied: &[Rect], r: Rect, margin: f32) -> bool {
    let rect = r.inflate(margin);
    !occupied.iter().any(|o| o.intersects(&rect))
}

/// Gives the elements in `new_ids` a position, leaving every other element where it is.
///
/// New shapes are laid out in rows below the existing content, wrapping at 1300 units (conceptual) or 1400 units (logical),
/// with room reserved for each shape's attributes.
pub fn place_new(d: &mut Diagram, new_ids: &[ElementId]) {
    let new: HashSet<ElementId> = new_ids.iter().copied().collect();
    let is_shape = |k: &ElementKind| {
        !matches!(
            k,
            ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Attribute(_)
        )
    };
    let mut occupied: Vec<Rect> = d
        .elements
        .iter()
        .filter(|e| !new.contains(&e.id) && !e.kind.is_connector())
        .map(layout::drawn_bounds)
        .collect();
    let origin = occupied
        .iter()
        .copied()
        .reduce(|a, b| a.union(&b))
        .map(|r| Point::new(r.x.max(40.0), r.bottom() + 80.0))
        .unwrap_or(Point::new(40.0, 40.0));
    let logical = d.kind == DiagramKind::Logical;
    let shelf_w = if logical { 1400.0 } else { 1300.0 };
    let mut attr_count: HashMap<ElementId, usize> = HashMap::new();
    fn count(diagram: &Diagram, id: ElementId, seen: &mut HashSet<ElementId>) -> usize {
        graph::attr_tree(diagram, id, seen)
            .iter()
            .map(|a| 1 + count_children(a))
            .sum()
    }
    fn count_children(attr_node: &graph::AttrNode) -> usize {
        attr_node
            .children
            .iter()
            .map(|c| 1 + count_children(c))
            .sum()
    }
    for e in d
        .elements
        .iter()
        .filter(|e| new.contains(&e.id) && is_shape(&e.kind))
    {
        let mut seen = HashSet::new();
        attr_count.insert(e.id, count(d, e.id, &mut seen));
    }
    let shapes: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| new.contains(&e.id) && is_shape(&e.kind))
        .map(|e| e.id)
        .collect();
    let mut placed: HashSet<ElementId> = d
        .elements
        .iter()
        .filter(|e| !new.contains(&e.id))
        .map(|e| e.id)
        .collect();
    let (mut x, mut y, mut row_h) = (origin.x, origin.y, 0.0f32);
    for id in shapes {
        let Some(e) = d.get(id) else { continue };
        let bounds = layout::drawn_bounds(e);
        let n_attr = attr_count.get(&id).copied().unwrap_or(0);
        let (fw, fh) = (
            bounds.w + if n_attr > 0 { 190.0 } else { 0.0 },
            bounds.h.max(n_attr as f32 * 20.0),
        );
        let mut spot: Option<Point> = None;
        match &e.kind {
            ElementKind::Relationship => {
                let ends: Vec<Point> = graph::legs(d, id)
                    .iter()
                    .filter(|l| placed.contains(&l.entity))
                    .filter_map(|l| d.get(l.entity))
                    .map(|x| layout::drawn_bounds(x).center())
                    .collect();
                if ends.len() >= 2 {
                    let c = Point::new(
                        ends.iter().map(|p| p.x).sum::<f32>() / ends.len() as f32,
                        ends.iter().map(|p| p.y).sum::<f32>() / ends.len() as f32,
                    );
                    let r = Rect::new(
                        c.x - bounds.w / 2.0,
                        c.y - bounds.h / 2.0,
                        bounds.w,
                        bounds.h,
                    );
                    if free(&occupied, r, 12.0) {
                        spot = Some(Point::new(r.x, r.y));
                    }
                }
            }
            ElementKind::Specialization(_) | ElementKind::Union(_) => {
                if let Some(g) = d
                    .triangle_general(id)
                    .filter(|g| placed.contains(g))
                    .and_then(|g| d.get(g))
                {
                    let gb = layout::drawn_bounds(g);
                    let r = Rect::new(
                        gb.center().x - bounds.w / 2.0,
                        gb.bottom() + 36.0,
                        bounds.w,
                        bounds.h,
                    );
                    if free(&occupied, r, 6.0) {
                        spot = Some(Point::new(r.x, r.y));
                    }
                }
            }
            _ => {}
        }
        let at = match spot {
            Some(p) => p,
            None => {
                let mut guard = 0;
                loop {
                    if x > origin.x && x + fw > origin.x + shelf_w {
                        x = origin.x;
                        y += row_h + 60.0;
                        row_h = 0.0;
                    }
                    let r = Rect::new(x, y, fw, fh);
                    if free(&occupied, r, 20.0) || guard > 2000 {
                        break;
                    }
                    x += 40.0;
                    guard += 1;
                }
                let p = Point::new(x, y);
                x += fw + 60.0;
                row_h = row_h.max(fh);
                p
            }
        };
        let Some(e) = d.get_mut(id) else { continue };
        e.bounds.x = at.x.round();
        e.bounds.y = at.y.round();
        let rb = layout::drawn_bounds(e);
        occupied.push(rb);
        placed.insert(id);
    }
    let attrs: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| new.contains(&e.id) && matches!(e.kind, ElementKind::Attribute(_)))
        .map(|e| e.id)
        .collect();
    for id in attrs {
        let owner = d
            .lines_of(id)
            .filter_map(|l| l.line())
            .find(|l| l.line_end.element == Some(id))
            .and_then(|l| l.a.element)
            .filter(|o| *o != id);
        let ob = owner.and_then(|o| d.get(o)).map(|o| {
            (
                layout::drawn_bounds(o),
                matches!(o.kind, ElementKind::Attribute(_)),
            )
        });
        let Some(e) = d.get(id) else { continue };
        let (w, h) = (e.bounds.w, e.bounds.h.max(14.0));
        let (sx, sy) = match ob {
            Some((b, false)) => (b.right() + 28.0, b.y - 4.0),
            Some((b, true)) => (b.right() + 18.0, b.y + 18.0),
            None => {
                let point = Point::new(x, y);
                x += w + 60.0;
                (point.x, point.y)
            }
        };
        let mut rect = Rect::new(sx.round(), sy.round(), w, h);
        for _ in 0..200 {
            if free(&occupied, rect, 3.0) {
                break;
            }
            rect.y += 20.0;
        }
        occupied.push(rect);
        let Some(element) = d.get_mut(id) else {
            continue;
        };
        element.bounds = rect;
        if let ElementKind::Attribute(attribute) = &mut element.kind {
            attribute.direction = 0;
        }
    }
    let lines: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| {
            e.line().is_some_and(|l| l.points.len() <= 2)
                && (new.contains(&e.id)
                    || e.line().is_some_and(|l| {
                        [l.a.element, l.line_end.element]
                            .iter()
                            .flatten()
                            .any(|x| new.contains(x))
                    }))
        })
        .map(|e| e.id)
        .collect();
    for id in lines {
        let (a, b) = {
            let Some(l) = d.get(id).and_then(|e| e.line()) else {
                continue;
            };
            (
                l.a.element.and_then(|x| d.get(x)).map(layout::anchor),
                l.line_end
                    .element
                    .and_then(|x| d.get(x))
                    .map(layout::anchor),
            )
        };
        if let (Some(a), Some(point)) = (a, b) {
            if let Some(line) = d.get_mut(id).and_then(|e| e.line_mut()) {
                line.points = vec![a, point];
            }
        }
    }
}

//! Detection of lines drawn over attribute text.
//!
//! [`text_hits`] routes every line between non-attribute elements and reports the owners of attributes it crosses, together with the side their attributes should move to. It feeds the retry loop of [`super::layout_conceptual`].

use cardinal_core::geom::{Point, Rect};

use super::*;

/// The first non-attribute element reachable from attribute `a` through other attributes, or `None` for a detached attribute.
pub(super) fn attribute_owner(d: &Diagram, a: ElementId) -> Option<ElementId> {
    let mut seen = vec![a];
    let mut i = 0;
    while i < seen.len() {
        for n in d.neighbors(seen[i]) {
            let Some(e) = d.get(n) else { continue };
            if !matches!(e.kind, ElementKind::Attribute(_)) {
                return Some(n);
            }
            if !seen.contains(&n) {
                seen.push(n);
            }
        }
        i += 1;
    }
    None
}

/// True when the segment `p`-`q` intersects `r` (Liang-Barsky clipping).
pub(super) fn crosses(p: Point, q: Point, r: &Rect) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    for (pp, qq) in [
        (-dx, p.x - r.x),
        (dx, r.right() - p.x),
        (-dy, p.y - r.y),
        (dy, r.bottom() - p.y),
    ] {
        if pp.abs() < 1e-6 {
            if qq < 0.0 {
                return false;
            }
            continue;
        }
        let t = qq / pp;
        if pp < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Owners whose attributes sit under a line, each paired with `true` when the attribute should move to the other
/// side: left when it is on the right, or with `horizontal` layouts over the owner when it is under it.
pub(super) fn text_hits(d: &Diagram, horizontal: bool) -> Vec<(ElementId, bool)> {
    let attrs: Vec<(&Element, Rect)> = d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        .map(|e| (e, cardinal_core::layout::drawn_bounds(e).inflate(2.0)))
        .collect();
    let mut out: Vec<(ElementId, bool)> = Vec::new();
    for le in &d.elements {
        let Some(l) = le.line() else { continue };
        let ends = [l.a.element, l.b.element];
        let core_line = ends.iter().all(|x| {
            x.and_then(|id| d.get(id))
                .is_some_and(|e| !matches!(e.kind, ElementKind::Attribute(_)))
        });
        if !core_line {
            continue;
        }
        let pts = cardinal_core::layout::route(d, le);
        for (a, r) in &attrs {
            if ends.contains(&Some(a.id)) {
                continue;
            }
            let hit = pts.windows(2).any(|w| crosses(w[0], w[1], r));
            if !hit {
                continue;
            }
            let Some(owner) = attribute_owner(d, a.id) else {
                continue;
            };
            let Some(o) = d.get(owner) else { continue };
            let (ac, oc) = (a.bounds.center(), o.bounds.center());
            let left = if horizontal { ac.y > oc.y } else { ac.x > oc.x };
            if !out.iter().any(|(x, _)| *x == owner) {
                out.push((owner, left));
            }
        }
    }
    out
}

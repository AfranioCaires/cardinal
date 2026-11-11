use crate::edit::create_shape;
use crate::geom::{Point, Rect};
use crate::model::*;
use crate::shapes;

/// A shape linked to a zoomed-into element, copied into the diagram one level below.
pub struct Neighbor {
    /// The copy in the diagram below.
    pub copy: ElementId,
    /// Whether the link ran from the neighbor to the element, rather than from the element to it.
    pub source: bool,
    /// The text of the link.
    pub label: String,
}

/// Copies into `out` the shapes of `d` linked to element `id` that `keep` accepts, with their text, extras and size:
/// sources stacked down the left of `frame` and targets down its right, `gap` away from it.
pub fn copy_neighbors(
    d: &Diagram,
    id: ElementId,
    out: &mut Diagram,
    frame: Rect,
    gap: f32,
    keep: impl Fn(&Element) -> bool,
) -> Vec<Neighbor> {
    let links: Vec<(ElementId, bool, String)> = d
        .elements
        .iter()
        .filter_map(|l| l.line().map(|x| (l, x)))
        .filter_map(|(l, x)| {
            let (a, b) = (x.a.element?, x.b.element?);
            let other = [(a, true), (b, false)][(a == id) as usize];
            (a == id || b == id).then(|| (other.0, other.1, l.text.clone()))
        })
        .collect();
    let mut column = [0usize; 2];
    let mut copied = Vec::new();
    for (other, source, label) in links {
        let Some(src) = d.get(other).filter(|o| keep(o)) else {
            continue;
        };
        let def = match &src.kind {
            ElementKind::Shape { shape } => shapes::def(shape),
            _ => None,
        };
        let Some(def) = def else { continue };
        let side = (!source) as usize;
        let x = [
            frame.x - gap - src.bounds.w / 2.0,
            frame.right() + gap + src.bounds.w / 2.0,
        ][side];
        let y = frame.y + 60.0 + column[side] as f32 * (src.bounds.h + 40.0);
        column[side] += 1;
        let copy = create_shape(out, def, Point::new(x, y));
        if let Some(c) = out.get_mut(copy) {
            c.set_text(src.text.clone());
            c.extra = src.extra.clone();
            c.bounds.w = src.bounds.w;
            c.bounds.h = src.bounds.h;
            c.bounds.x = x - src.bounds.w / 2.0;
        }
        copied.push(Neighbor {
            copy,
            source,
            label,
        });
    }
    copied
}

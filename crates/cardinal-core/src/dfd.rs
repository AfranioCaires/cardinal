use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::{DFD_NOTATION, DFD_PARENT, NUMBER};
use crate::geom::{Point, Rect};
use crate::model::*;
use crate::shapes::{self, Dfd, Glyph, ShapeDef};

/// The data flow element `e` is, when it is one.
pub fn part_of(e: &Element) -> Option<Dfd> {
    match &e.kind {
        ElementKind::Shape { shape } => match shapes::glyph(shape) {
            Glyph::Dfd(k) => Some(k),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `e` is a process, in either notation.
pub fn is_process(e: &Element) -> bool {
    matches!(part_of(e), Some(Dfd::Process | Dfd::Bubble))
}

/// Whether data flow diagram `d` uses Yourdon and DeMarco notation rather than Gane and Sarson.
pub fn yourdon(d: &Diagram) -> bool {
    d.extra.get(DFD_NOTATION).is_some_and(|v| v == "yourdon")
}

/// The number of process or store `e`, possibly empty.
pub fn number(e: &Element) -> &str {
    e.extra.get(NUMBER).map_or("", |n| n.trim())
}

/// Shape `def` as diagram `d` draws it: a process becomes a circle under Yourdon notation and a rounded box under
/// Gane and Sarson; every other shape stays as it is.
pub fn in_notation<'a>(d: &Diagram, def: &'a ShapeDef) -> &'a ShapeDef {
    let process = matches!(def.glyph, Glyph::Dfd(Dfd::Process | Dfd::Bubble));
    if d.kind != DiagramKind::Dfd || !process {
        return def;
    }
    let id = ["dfd_process", "dfd_bubble"][yourdon(d) as usize];
    shapes::def(id).unwrap_or(def)
}

/// The start of the numbers of the processes of `d`: empty at level 1, else the exploded process's number and a dot.
fn prefix(d: &Diagram) -> String {
    let parent = d.extra.get(DFD_PARENT).map_or("", |p| p.trim());
    let parent = parent.strip_suffix(".0").unwrap_or(parent);
    [String::new(), format!("{parent}.")][!parent.is_empty() as usize].clone()
}

/// The number process `n` of `d` gets: `n.0` at level 1, `1.n` in the diagram exploding process 1.
fn process_number(d: &Diagram, n: usize) -> String {
    let p = prefix(d);
    if p.is_empty() {
        return format!("{n}.0");
    }
    format!("{p}{n}")
}

/// The place in its diagram of process number `s`, read back from it: 3 for `3.0` at level 1 or `1.3` below process 1.
fn process_index(d: &Diagram, s: &str) -> Option<usize> {
    let p = prefix(d);
    let rest = if p.is_empty() {
        s.strip_suffix(".0")?
    } else {
        s.strip_prefix(p.as_str())?
    };
    rest.parse().ok()
}

/// The number the next new element `part` of `d` gets: one past the highest process or store number in use.
pub fn next_number(d: &Diagram, part: Dfd) -> Option<String> {
    let store = part == Dfd::Store;
    if !store && !matches!(part, Dfd::Process | Dfd::Bubble) {
        return None;
    }
    let used = d.elements.iter().filter_map(|e| {
        let n = number(e);
        if store {
            (part_of(e) == Some(Dfd::Store))
                .then(|| n.strip_prefix('D')?.parse::<usize>().ok())
                .flatten()
        } else {
            is_process(e).then(|| process_index(d, n)).flatten()
        }
    });
    let next = used.max().unwrap_or(0) + 1;
    if store {
        return Some(format!("D{next}"));
    }
    Some(process_number(d, next))
}

/// Numbers new element `id` of `d` when it is a process or a data store.
pub fn number_new(d: &mut Diagram, id: ElementId) {
    let Some(part) = d.get(id).and_then(part_of) else {
        return;
    };
    let Some(n) = next_number(d, part) else {
        return;
    };
    if let Some(e) = d.get_mut(id) {
        e.extra.insert(NUMBER.into(), n);
    }
}

/// Numbers the processes of `d` again in reading order, left to right in columns and top to bottom within one.
pub fn renumber(d: &mut Diagram) {
    let mut order: Vec<(i32, f32, ElementId)> = d
        .elements
        .iter()
        .filter(|e| is_process(e))
        .map(|e| {
            let c = e.bounds.center();
            ((c.x / 80.0).floor() as i32, c.y, e.id)
        })
        .collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (i, (_, _, id)) in order.into_iter().enumerate() {
        let n = process_number(d, i + 1);
        if let Some(e) = d.get_mut(id) {
            e.extra.insert(NUMBER.into(), n);
        }
    }
}

/// Switches `d` to Yourdon notation when `yourdon` holds, else to Gane and Sarson, redrawing its processes as
/// circles or rounded boxes of the new notation's size around the same centers.
pub fn set_notation(d: &mut Diagram, yourdon: bool) {
    if yourdon {
        d.extra.insert(DFD_NOTATION.into(), "yourdon".into());
    } else {
        d.extra.remove(DFD_NOTATION);
    }
    let Some(def) = shapes::def(["dfd_process", "dfd_bubble"][yourdon as usize]) else {
        return;
    };
    for e in d.elements.iter_mut().filter(|e| is_process(e)) {
        let c = e.bounds.center();
        let (w, h) = def.size;
        e.kind = ElementKind::Shape {
            shape: def.id.into(),
        };
        e.bounds = Rect::new((c.x - w / 2.0).round(), (c.y - h / 2.0).round(), w, h);
    }
}

/// Space between the first process of an exploded diagram and the neighbors drawn around it.
const AROUND: f32 = 160.0;

/// A new data flow diagram one level below process `id` of `d`: the entities and stores linked to the process copied
/// around a first subprocess and linked to it the same way, sources on the left and targets on the right, so the
/// level below starts balanced with the one above. Returns `None` when `id` is not a process.
pub fn explode(d: &Diagram, id: ElementId) -> Option<Diagram> {
    let e = d.get(id).filter(|e| is_process(e))?;
    let parent = number(e);
    let parent = parent.strip_suffix(".0").unwrap_or(parent).to_string();
    let title = e.text.lines().next().unwrap_or("").trim();
    let level = tr!("core.dfd.level", number = parent.clone());
    let mut out = Diagram::new(DiagramKind::Dfd, &format!("{title} · {level}"));
    out.extra.insert(DFD_PARENT.into(), parent);
    if let Some(n) = d.extra.get(DFD_NOTATION) {
        out.extra.insert(DFD_NOTATION.into(), n.clone());
    }
    let def = shapes::def("dfd_process").expect("the process shape is defined");
    let first = create_shape(&mut out, def, Point::new(500.0, 160.0));
    if let Some(p) = out.get_mut(first) {
        p.set_text(e.text.clone());
    }
    let frame = out.get(first).map(|p| p.bounds)?;
    let keep = |o: &Element| matches!(part_of(o), Some(Dfd::Entity | Dfd::Store));
    for n in crate::zoom::copy_neighbors(
        d,
        id,
        &mut out,
        Rect::new(frame.x, 40.0, frame.w, frame.h),
        AROUND,
        keep,
    ) {
        let (a, b) = [(first, n.copy), (n.copy, first)][n.source as usize];
        let line = connect_shapes(&mut out, a, b)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(l) = line.and_then(|l| out.get_mut(l)) {
            l.text = n.label;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(d: &mut Diagram, id: &str, x: f32) -> ElementId {
        create_shape(d, shapes::def(id).unwrap(), Point::new(x, 0.0))
    }

    #[test]
    fn processes_and_stores_number_themselves_and_explode_balanced() {
        let mut d = Diagram::new(DiagramKind::Dfd, "t");
        let customer = add(&mut d, "dfd_entity", 0.0);
        let take = add(&mut d, "dfd_process", 300.0);
        let orders = add(&mut d, "dfd_store", 600.0);
        let bill = add(&mut d, "dfd_process", 900.0);
        assert_eq!(number(d.get(take).unwrap()), "1.0");
        assert_eq!(number(d.get(bill).unwrap()), "2.0");
        assert_eq!(number(d.get(orders).unwrap()), "D1");
        assert_eq!(number(d.get(customer).unwrap()), "");
        let l = connect_shapes(&mut d, customer, take).unwrap()[0];
        d.get_mut(l).unwrap().text = "order".into();
        connect_shapes(&mut d, take, orders).unwrap();

        let below = explode(&d, take).unwrap();
        assert_eq!(below.extra.get(DFD_PARENT).map(String::as_str), Some("1"));
        let first = below.elements.iter().find(|e| is_process(e)).unwrap();
        assert_eq!(number(first), "1.1");
        assert_eq!(next_number(&below, Dfd::Process).as_deref(), Some("1.2"));
        let flows: Vec<_> = below
            .elements
            .iter()
            .filter(|e| e.line().is_some())
            .collect();
        assert_eq!(flows.len(), 2);
        assert!(flows.iter().any(|f| f.text == "order"));
        assert!(explode(&d, customer).is_none());
    }

    #[test]
    fn yourdon_draws_processes_as_circles_and_renumbering_reads_left_to_right() {
        let mut d = Diagram::new(DiagramKind::Dfd, "t");
        let right = add(&mut d, "dfd_process", 600.0);
        let left = add(&mut d, "dfd_process", 0.0);
        set_notation(&mut d, true);
        assert!(yourdon(&d));
        assert_eq!(part_of(d.get(left).unwrap()), Some(Dfd::Bubble));
        let new = add(&mut d, "dfd_process", 300.0);
        assert_eq!(part_of(d.get(new).unwrap()), Some(Dfd::Bubble));
        renumber(&mut d);
        let n = |id| number(d.get(id).unwrap()).to_string();
        assert_eq!([n(left), n(new), n(right)], ["1.0", "2.0", "3.0"]);
        set_notation(&mut d, false);
        assert_eq!(part_of(d.get(new).unwrap()), Some(Dfd::Process));
    }
}

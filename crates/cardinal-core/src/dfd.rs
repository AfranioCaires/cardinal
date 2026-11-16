use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::{DFD_NOTATION, DFD_PARENT, NUMBER};
use crate::geom::{Point, Rect};
use crate::model::*;
use crate::shapes::{self, Dfd, Glyph, ShapeDef};

/// The data flow element `element` is, when it is one.
pub fn part_of(element: &Element) -> Option<Dfd> {
    match element.glyph()? {
        Glyph::Dfd(k) => Some(k),
        _ => None,
    }
}

/// Whether `element` is a process, in either notation.
pub fn is_process(element: &Element) -> bool {
    matches!(part_of(element), Some(Dfd::Process | Dfd::Bubble))
}

/// Whether data flow diagram `diagram` uses Yourdon and DeMarco notation rather than Gane and Sarson.
pub fn yourdon(diagram: &Diagram) -> bool {
    diagram
        .extra
        .get(DFD_NOTATION)
        .is_some_and(|v| v == "yourdon")
}

/// The number of process or store `element`, possibly empty.
pub fn number(element: &Element) -> &str {
    element.extra.get(NUMBER).map_or("", |n| n.trim())
}

/// Shape `def` as diagram `diagram` draws it: a process becomes a circle under Yourdon notation and a rounded box under
/// Gane and Sarson; every other shape stays as it is.
pub fn in_notation<'a>(diagram: &Diagram, def: &'a ShapeDef) -> &'a ShapeDef {
    let process = matches!(def.glyph, Glyph::Dfd(Dfd::Process | Dfd::Bubble));
    if diagram.kind != DiagramKind::Dfd || !process {
        return def;
    }
    let id = ["dfd_process", "dfd_bubble"][yourdon(diagram) as usize];
    shapes::def(id).unwrap_or(def)
}

/// The start of the numbers of the processes of `diagram`: empty at level 1, else the exploded process's number and a
/// dot.
fn prefix(diagram: &Diagram) -> String {
    let parent = diagram.extra.get(DFD_PARENT).map_or("", |p| p.trim());
    let parent = parent.strip_suffix(".0").unwrap_or(parent);
    [String::new(), format!("{parent}.")][!parent.is_empty() as usize].clone()
}

/// The number process `index` of `diagram` gets: `index.0` at level 1, `1.index` in the diagram exploding process 1.
fn process_number(diagram: &Diagram, index: usize) -> String {
    let text = prefix(diagram);
    if text.is_empty() {
        return format!("{index}.0");
    }
    format!("{text}{index}")
}

/// The place in its diagram of process number `label`, read back from it: 3 for `3.0` at level 1 or `1.3` below process 1.
fn process_index(diagram: &Diagram, label: &str) -> Option<usize> {
    let text = prefix(diagram);
    let rest = if text.is_empty() {
        label.strip_suffix(".0")?
    } else {
        label.strip_prefix(text.as_str())?
    };
    rest.parse().ok()
}

/// The number the next new element `part` of `diagram` gets: one past the highest process or store number in use.
pub fn next_number(diagram: &Diagram, part: Dfd) -> Option<String> {
    let store = part == Dfd::Store;
    if !store && !matches!(part, Dfd::Process | Dfd::Bubble) {
        return None;
    }
    let used = diagram.elements.iter().filter_map(|element| {
        let text = number(element);
        if store {
            (part_of(element) == Some(Dfd::Store))
                .then(|| text.strip_prefix('D')?.parse::<usize>().ok())
                .flatten()
        } else {
            is_process(element)
                .then(|| process_index(diagram, text))
                .flatten()
        }
    });
    let next = used.max().unwrap_or(0) + 1;
    if store {
        return Some(format!("D{next}"));
    }
    Some(process_number(diagram, next))
}

/// Numbers new element `id` of `diagram` when it is a process or a data store.
pub fn number_new(diagram: &mut Diagram, id: ElementId) {
    let Some(part) = diagram.get(id).and_then(part_of) else {
        return;
    };
    let Some(text) = next_number(diagram, part) else {
        return;
    };
    if let Some(element) = diagram.get_mut(id) {
        element.extra.insert(NUMBER.into(), text);
    }
}

/// Numbers the processes of `diagram` again in reading order, left to right in columns and top to bottom within one.
pub fn renumber(diagram: &mut Diagram) {
    let mut order: Vec<(i32, f32, ElementId)> = diagram
        .elements
        .iter()
        .filter(|e| is_process(e))
        .map(|element| {
            let point = element.bounds.center();
            ((point.x / 80.0).floor() as i32, point.y, element.id)
        })
        .collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (i, (_, _, id)) in order.into_iter().enumerate() {
        let text = process_number(diagram, i + 1);
        if let Some(element) = diagram.get_mut(id) {
            element.extra.insert(NUMBER.into(), text);
        }
    }
}

/// Switches `diagram` to Yourdon notation when `yourdon` holds, else to Gane and Sarson, redrawing its processes as
/// circles or rounded boxes of the new notation's size around the same centers.
pub fn set_notation(diagram: &mut Diagram, yourdon: bool) {
    if yourdon {
        diagram.extra.insert(DFD_NOTATION.into(), "yourdon".into());
    } else {
        diagram.extra.remove(DFD_NOTATION);
    }
    let Some(def) = shapes::def(["dfd_process", "dfd_bubble"][yourdon as usize]) else {
        return;
    };
    for element in diagram.elements.iter_mut().filter(|e| is_process(e)) {
        let point = element.bounds.center();
        let (w, h) = def.size;
        element.kind = ElementKind::Shape {
            shape: def.id.into(),
        };
        element.bounds = Rect::new(
            (point.x - w / 2.0).round(),
            (point.y - h / 2.0).round(),
            w,
            h,
        );
    }
}

/// Space between the first process of an exploded diagram and the neighbors drawn around it.
const AROUND: f32 = 160.0;

/// A new data flow diagram one level below process `id` of `diagram`: the entities and stores linked to the process
/// copied around a first subprocess and linked to it the same way, sources on the left and targets on the right, so the
/// level below starts balanced with the one above. Returns `None` when `id` is not a process.
pub fn explode(diagram: &Diagram, id: ElementId) -> Option<Diagram> {
    let element = diagram.get(id).filter(|e| is_process(e))?;
    let parent = number(element);
    let parent = parent.strip_suffix(".0").unwrap_or(parent).to_string();
    let title = element.text.lines().next().unwrap_or("").trim();
    let level = tr!("core.dfd.level", number = parent);
    let mut out = Diagram::new(DiagramKind::Dfd, format!("{title} · {level}"));
    out.extra.insert(DFD_PARENT.into(), parent);
    if let Some(text) = diagram.extra.get(DFD_NOTATION) {
        out.extra.insert(DFD_NOTATION.into(), text.clone());
    }
    let def = shapes::def("dfd_process")?;
    let first = create_shape(&mut out, def, Point::new(500.0, 160.0));
    if let Some(process) = out.get_mut(first) {
        process.set_text(element.text.clone());
    }
    let frame = out.get(first).map(|p| p.bounds)?;
    let keep = |o: &Element| matches!(part_of(o), Some(Dfd::Entity | Dfd::Store));
    for neighbor in crate::zoom::copy_neighbors(
        diagram,
        id,
        &mut out,
        Rect::new(frame.x, 40.0, frame.w, frame.h),
        AROUND,
        keep,
    ) {
        let (source, target) =
            [(first, neighbor.copy), (neighbor.copy, first)][neighbor.source as usize];
        let line = connect_shapes(&mut out, source, target)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(element) = line.and_then(|l| out.get_mut(l)) {
            element.text = neighbor.label;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(diagram: &mut Diagram, id: &str, x: f32) -> ElementId {
        create_shape(diagram, shapes::def(id).unwrap(), Point::new(x, 0.0))
    }

    #[test]
    fn processes_and_stores_number_themselves_and_explode_balanced() {
        let mut diagram = Diagram::new(DiagramKind::Dfd, "t");
        let customer = add(&mut diagram, "dfd_entity", 0.0);
        let take = add(&mut diagram, "dfd_process", 300.0);
        let orders = add(&mut diagram, "dfd_store", 600.0);
        let bill = add(&mut diagram, "dfd_process", 900.0);
        assert_eq!(number(diagram.get(take).unwrap()), "1.0");
        assert_eq!(number(diagram.get(bill).unwrap()), "2.0");
        assert_eq!(number(diagram.get(orders).unwrap()), "D1");
        assert_eq!(number(diagram.get(customer).unwrap()), "");
        let element_id = connect_shapes(&mut diagram, customer, take).unwrap()[0];
        diagram.get_mut(element_id).unwrap().text = "order".into();
        connect_shapes(&mut diagram, take, orders).unwrap();

        let below = explode(&diagram, take).unwrap();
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
        assert!(explode(&diagram, customer).is_none());
    }

    #[test]
    fn yourdon_draws_processes_as_circles_and_renumbering_reads_left_to_right() {
        let mut diagram = Diagram::new(DiagramKind::Dfd, "t");
        let right = add(&mut diagram, "dfd_process", 600.0);
        let left = add(&mut diagram, "dfd_process", 0.0);
        set_notation(&mut diagram, true);
        assert!(yourdon(&diagram));
        assert_eq!(part_of(diagram.get(left).unwrap()), Some(Dfd::Bubble));
        let new = add(&mut diagram, "dfd_process", 300.0);
        assert_eq!(part_of(diagram.get(new).unwrap()), Some(Dfd::Bubble));
        renumber(&mut diagram);
        let label_of = |id| number(diagram.get(id).unwrap()).to_string();
        assert_eq!(
            [label_of(left), label_of(new), label_of(right)],
            ["1.0", "2.0", "3.0"]
        );
        set_notation(&mut diagram, false);
        assert_eq!(part_of(diagram.get(new).unwrap()), Some(Dfd::Process));
    }
}

use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::{BOUNDARY_OF, TECH};
use crate::geom::{Point, Rect};
use crate::model::*;
use crate::shapes::{self, Glyph, C4};

/// The C4 element `e` is, when it is one.
pub fn kind_of(e: &Element) -> Option<C4> {
    match &e.kind {
        ElementKind::Shape { shape } => match shapes::glyph(shape) {
            Glyph::C4(k) => Some(k),
            _ => None,
        },
        _ => None,
    }
}

/// The name of C4 element `e`: the first line of its text.
pub fn name(e: &Element) -> &str {
    e.text.lines().next().unwrap_or("").trim()
}

/// The description of C4 element `e`: the lines of its text after the name, joined.
pub fn description(e: &Element) -> String {
    e.text
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The technology of C4 element `e`, possibly empty.
pub fn tech(e: &Element) -> &str {
    e.extra.get(TECH).map_or("", |t| t.trim())
}

/// The bracketed type line under the name of C4 element `e`, such as `[Container: React]`.
pub fn type_line(e: &Element) -> String {
    let Some(k) = kind_of(e) else {
        return String::new();
    };
    let word = match k {
        C4::Person => tr!("core.c4.person"),
        C4::System => tr!("core.c4.system"),
        C4::External => tr!("core.c4.external"),
        C4::Container | C4::Database => tr!("core.c4.container"),
        C4::Component => tr!("core.c4.component"),
        C4::Boundary if e.extra.get(BOUNDARY_OF).is_some_and(|v| v == "container") => {
            tr!("core.c4.container")
        }
        C4::Boundary => tr!("core.c4.system"),
    };
    let t = tech(e);
    if t.is_empty() {
        return format!("[{word}]");
    }
    format!("[{word}: {t}]")
}

/// The level a diagram zoomed in from element kind `k` shows, or `None` when `k` has nothing inside to show.
pub fn level_below(k: C4) -> Option<&'static str> {
    match k {
        C4::System => Some(tr!("core.c4.level_containers")),
        C4::Container | C4::Database => Some(tr!("core.c4.level_components")),
        _ => None,
    }
}

/// Space between the boundary of a zoomed-in diagram and the neighbors drawn around it.
const AROUND: f32 = 180.0;

/// A new C4 diagram one level below element `id` of `d`: a boundary named after the element holding nothing yet,
/// with the people and systems linked to the element copied around it and linked to the boundary the same way,
/// sources on the left and targets on the right. Returns the diagram and the boundary, or `None` when the element
/// has no level below.
pub fn zoom_in(d: &Diagram, id: ElementId) -> Option<(Diagram, ElementId)> {
    let e = d.get(id)?;
    let level = level_below(kind_of(e)?)?;
    let mut out = Diagram::new(DiagramKind::C4, &format!("{} · {level}", name(e)));
    let frame = Rect::new(300.0, 40.0, 520.0, 340.0);
    let def = shapes::def("c4_boundary").expect("the C4 boundary is defined");
    let boundary = create_shape(&mut out, def, frame.center());
    if let Some(b) = out.get_mut(boundary) {
        b.bounds = frame;
        b.container = true;
        b.set_text(name(e).to_string());
        b.extra.insert(BOUNDARY_OF.into(), boundary_kind(e).into());
    }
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
    for (other, source, label) in links {
        let Some(src) = d.get(other).filter(|o| kind_of(o).is_some()) else {
            continue;
        };
        let def = match &src.kind {
            ElementKind::Shape { shape } => shapes::def(shape),
            _ => None,
        };
        let Some(def) = def else { continue };
        let side = (!source) as usize;
        let x = [
            frame.x - AROUND - src.bounds.w / 2.0,
            frame.right() + AROUND + src.bounds.w / 2.0,
        ][side];
        let y = frame.y + 60.0 + column[side] as f32 * (src.bounds.h + 40.0);
        column[side] += 1;
        let copy = create_shape(&mut out, def, Point::new(x, y));
        if let Some(c) = out.get_mut(copy) {
            c.set_text(src.text.clone());
            c.extra = src.extra.clone();
            c.bounds.w = src.bounds.w;
            c.bounds.h = src.bounds.h;
            c.bounds.x = x - src.bounds.w / 2.0;
        }
        let (a, b) = [(boundary, copy), (copy, boundary)][source as usize];
        let line = connect_shapes(&mut out, a, b)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(l) = line.and_then(|l| out.get_mut(l)) {
            l.text = label;
        }
    }
    Some((out, boundary))
}

/// What a boundary drawn around element `e` stands for: `container` or `system`.
fn boundary_kind(e: &Element) -> &'static str {
    match kind_of(e) {
        Some(C4::Container | C4::Database) => "container",
        _ => "system",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_into_a_system_frames_it_and_keeps_its_neighbors() {
        let mut d = Diagram::new(DiagramKind::C4, "t");
        let def = |id| shapes::def(id).unwrap();
        let user = create_shape(&mut d, def("c4_person"), Point::new(0.0, 0.0));
        let shop = create_shape(&mut d, def("c4_system"), Point::new(300.0, 0.0));
        let pay = create_shape(&mut d, def("c4_external"), Point::new(600.0, 0.0));
        d.get_mut(shop)
            .unwrap()
            .set_text("Shop\nSells things".into());
        let l = connect_shapes(&mut d, user, shop).unwrap()[0];
        d.get_mut(l).unwrap().text = "uses".into();
        connect_shapes(&mut d, shop, pay).unwrap();
        assert_eq!(name(d.get(shop).unwrap()), "Shop");
        assert_eq!(description(d.get(shop).unwrap()), "Sells things");

        let (inner, boundary) = zoom_in(&d, shop).unwrap();
        assert_eq!(inner.get(boundary).unwrap().text, "Shop");
        let people: Vec<_> = inner
            .elements
            .iter()
            .filter(|e| kind_of(e) == Some(C4::Person))
            .collect();
        assert_eq!(people.len(), 1);
        assert!(people[0].bounds.right() < inner.get(boundary).unwrap().bounds.x);
        let lines: Vec<_> = inner
            .elements
            .iter()
            .filter_map(|e| e.line().map(|l| (e, l)))
            .collect();
        assert_eq!(lines.len(), 2);
        assert!(lines
            .iter()
            .any(|(e, l)| e.text == "uses" && l.b.element == Some(boundary)));
        assert!(zoom_in(&d, user).is_none(), "a person has no level below");
    }
}
